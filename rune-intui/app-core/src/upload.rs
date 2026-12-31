//! Sends a file to the app's own server, with progress, cancel and an honest result. See `docs/uploads.md`, which also has the
//! protocol for the server.
use bytes::Bytes;
use http_body::{Body, Frame, SizeHint};
use reqwest::{Client, Response, StatusCode, Url, header::{self, HeaderMap, HeaderName, HeaderValue}};
use std::{
    convert::Infallible, error::Error, fmt, io, mem,
    net::IpAddr,
    pin::Pin,
    sync::{Arc, OnceLock, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, mpsc::{self, RecvTimeoutError}},
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::runtime::{Builder, Handle, Runtime};

/// How often [`Uploader::send`] calls the app back.
const LOOK: Duration = Duration::from_millis(50);
/// The part of the file that goes to the system at once.
const PART: usize = 64 * 1024;
/// How long the reference can take after the confirmation.
const REFERENCE: Duration = Duration::from_secs(2);
/// The most that is read of an answer.
const MOST_ANSWER: usize = 1024;
/// The most characters of a reference.
const MOST_REFERENCE: usize = 100;
/// The longest wait that a server can ask for.
const MOST_WAIT: Duration = Duration::from_secs(24 * 60 * 60);
/// The header with the id, which the server sends back.
const ID: HeaderName = HeaderName::from_static("upload-id");

/// The id of one upload, which the app makes before the first try. The server keeps one file for each id, so another try
/// can't become a second report.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UploadId(String);

impl UploadId {
    /// A new random one, which nobody can guess.
    pub fn random() -> io::Result<Self> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Self(format!("{:032x}", u128::from_be_bytes(bytes))))
    }
    /// One that the app kept, if the text is one.
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| Self(text.to_owned()))
    }
    pub fn as_str(&self) -> &str { &self.0 }
}

/// Why an address can't take uploads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadAddress {
    NotAnAddress,
    /// Only `https` hides the file on its way. `http` is for a server on this computer: `localhost` or a loopback IP.
    NotHttps,
    /// It has a user, a password, a query or a fragment. A key goes in [`Uploader::header`].
    MoreThanAPath,
}
impl fmt::Display for BadAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAnAddress => "the address for uploads is not a URL",
            Self::NotHttps => "the address for uploads must start with https",
            Self::MoreThanAPath => "the address for uploads can have only a host, a port and a path",
        })
    }
}
impl Error for BadAddress {}

/// The server has the whole file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// What the server calls the file, for the user to quote. It is only text: don't open it.
    pub reference: Option<String>,
}

/// Why the server doesn't have the file, as far as the app knows. After [`Cancelled`](Self::Cancelled) and
/// [`TryLater`](Self::TryLater) it can have it all the same, when only its answer was lost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadError {
    Cancelled,
    /// The network or the server fails now. Another try with the same id can work.
    TryLater {
        why: Delay,
        /// The least time to wait, if the server says one. At most a day.
        after: Option<Duration>,
    },
    /// The server doesn't want the file, with this HTTP status. The same file will fail again.
    Refused(u16),
    /// It answers with this good status, but doesn't confirm the id. So it is no server for uploads.
    NotConfirmed(u16),
    /// The file has more bytes than [`Uploader::max_bytes`]. Nothing was sent.
    TooLarge { max: u64 },
}
impl fmt::Display for UploadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("the upload was cancelled"),
            Self::TryLater { why, .. } => write!(f, "the upload failed: {why}"),
            Self::Refused(status) => write!(f, "the server refused the upload, with status {status}"),
            Self::NotConfirmed(status) => write!(f, "the server did not confirm the upload, with status {status}"),
            Self::TooLarge { max } => write!(f, "the file has more than {max} bytes"),
        }
    }
}
impl Error for UploadError {}

/// Why the server doesn't have the file yet.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Delay {
    /// The server answered with this HTTP status, which can be another one later.
    Status(u16),
    /// The network, the system or the client failed. In English, or in the words of the system.
    Other(String),
}
impl fmt::Display for Delay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(status) => write!(f, "the server answered with status {status}"),
            Self::Other(why) => f.write_str(why),
        }
    }
}

/// Sends files to one address. A clone is cheap.
#[derive(Clone, Debug)]
pub struct Uploader { address: Url, headers: HeaderMap, max_bytes: u64, patience: Duration, client: Arc<OnceLock<Result<Client, String>>> }

impl Uploader {
    /// The address must come from the app itself, such as a constant. Never take it from the data that goes up or from what a
    /// server says: the file then goes to whoever wrote that.
    pub fn new(address: &str) -> Result<Self, BadAddress> {
        let address = Url::parse(address).map_err(|_| BadAddress::NotAnAddress)?;
        if !(address.scheme() == "https" || address.scheme() == "http" && is_this_computer(&address)) { return Err(BadAddress::NotHttps) }
        let more = !address.username().is_empty() || address.password().is_some() || address.query().is_some() || address.fragment().is_some();
        if more { return Err(BadAddress::MoreThanAPath) }
        Ok(Self { address, headers: HeaderMap::new(), max_bytes: 32 << 20, patience: Duration::from_secs(60), client: Arc::default() })
    }

    /// Adds a header to each upload, such as a key for the server. Anyone who has the app can read a key in it.
    ///
    /// # Panics
    ///
    /// If HTTP doesn't allow the name or the value.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        let mut value = HeaderValue::from_str(value).expect("a header has only visible ASCII");
        value.set_sensitive(true);
        self.headers.insert(HeaderName::from_bytes(name.as_bytes()).expect("a header has a name of HTTP"), value);
        self
    }

    /// The name of the server, to tell the user where a file goes.
    pub fn host(&self) -> &str { self.address.host_str().unwrap_or_default() }

    /// The largest file. 32 MB at first.
    pub fn max_bytes(mut self, max: u64) -> Self { self.max_bytes = max; self }

    /// How long nothing can happen before the upload fails: no part of the file goes out, or no whole answer comes after the last
    /// one. A minute at first. A slow upload that goes on has no limit.
    pub fn patience(mut self, patience: Duration) -> Self { self.patience = patience; self }

    /// Sends the file and waits for the answer. **Call it on a thread of its own**, such as in the work of a task (`tasks`).
    ///
    /// `go_on` gets how many bytes went out, about 20 times a second, and returns false to cancel. It also runs before anything goes
    /// out. All bytes are out before the server has them, so only the [`Receipt`] means that the file was sent.
    pub fn send(&self, id: &UploadId, content_type: &str, file: impl Into<Vec<u8>>, mut go_on: impl FnMut(u64) -> bool) -> Result<Receipt, UploadError> {
        let file = Bytes::from(file.into());
        if file.len() as u64 > self.max_bytes { return Err(UploadError::TooLarge { max: self.max_bytes }) }
        if !go_on(0) { return Err(UploadError::Cancelled) }
        let later = |why: String| UploadError::TryLater { why: Delay::Other(why), after: None };
        let client = self.client.get_or_init(|| client(&self.address)).clone().map_err(later)?;
        let mut address = self.address.clone();
        address.path_segments_mut().expect("http has a path").pop_if_empty().push(id.as_str());
        let sent = Arc::<AtomicU64>::default();
        let content_type = HeaderValue::from_str(content_type).unwrap_or(HeaderValue::from_static("application/octet-stream"));
        let request = client.put(address).headers(self.headers.clone()).header(header::CONTENT_TYPE, content_type).header(ID, id.as_str())
            // The client leaves it out for an empty file.
            .header(header::CONTENT_LENGTH, file.len())
            .body(reqwest::Body::wrap(Counted { left: file, sent: sent.clone() }));

        let (tell, answer) = mpsc::channel();
        let (wanted, confirmed) = (id.clone(), Arc::<AtomicBool>::default());
        let confirm = confirmed.clone();
        let work = runtime().map_err(later)?.spawn(async move {
            let _ = tell.send(match request.send().await { Ok(response) => read(response, &wanted, &confirm).await, Err(error) => Err(later(reason(error))) });
        });
        let (mut last, mut since, mut has_it) = (0, Instant::now(), false);
        let result = loop {
            match answer.recv_timeout(LOOK) {
                Ok(result) => break result,
                Err(RecvTimeoutError::Disconnected) => break Err(later("the HTTP client stopped".to_owned())),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if confirmed.load(Relaxed) && !mem::replace(&mut has_it, true) { since = Instant::now() }
            let now = sent.load(Relaxed);
            if now != last { (last, since) = (now, Instant::now()) }
            let goes_on = go_on(now);
            // The server has the file, so nothing after this can fail. Only the reference is still on its way.
            if has_it { if goes_on && since.elapsed() < REFERENCE { continue } else { break Ok(Receipt { reference: None }) } }
            if !goes_on { break Err(UploadError::Cancelled) }
            if since.elapsed() >= self.patience { break Err(later(format!("nothing happened for {:?}", self.patience))) }
        };
        // It closes the connection of an upload that didn't end.
        work.abort();
        result
    }
}

fn is_this_computer(address: &Url) -> bool {
    let host = address.host_str().unwrap_or_default();
    host == "localhost" || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The certificates and the proxy are those of the system, as for the images of the library.
fn client(address: &Url) -> Result<Client, String> {
    let builder = Client::builder()
        // Another host must not get the file.
        .redirect(reqwest::redirect::Policy::none())
        .referer(false).no_gzip()
        .connect_timeout(Duration::from_secs(10))
        // A connection that the server closed in the meantime would fail the next upload.
        .pool_max_idle_per_host(0);
    // A proxy is another computer, and `http` hides nothing from it.
    let builder = if address.scheme() == "http" { builder.no_proxy() } else { builder };
    builder.build().map_err(reason)
}

/// Two threads, so that a call that blocks one, such as the check of a certificate on macOS, leaves the others going.
fn runtime() -> Result<&'static Handle, String> {
    static RUNTIME: OnceLock<io::Result<Runtime>> = OnceLock::new();
    let start = || Builder::new_multi_thread().worker_threads(2).thread_name("upload").enable_all().build();
    RUNTIME.get_or_init(start).as_ref().map(Runtime::handle).map_err(|error| format!("no thread for the upload: {error}"))
}

async fn read(mut response: Response, id: &UploadId, confirmed: &AtomicBool) -> Result<Receipt, UploadError> {
    let status = response.status();
    let late = |status: StatusCode| status == StatusCode::REQUEST_TIMEOUT || status == StatusCode::TOO_EARLY || status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
    if late(status) {
        let after = response.headers().get(header::RETRY_AFTER).and_then(|value| value.to_str().ok()?.trim().parse().ok());
        return Err(UploadError::TryLater { why: Delay::Status(status.as_u16()), after: after.map(|s| Duration::from_secs(s).min(MOST_WAIT)) })
    }
    if !status.is_success() { return Err(UploadError::Refused(status.as_u16())) }
    // A server for something else can say 200 to all.
    if response.headers().get(ID).is_none_or(|value| value.as_bytes() != id.as_str().as_bytes()) { return Err(UploadError::NotConfirmed(status.as_u16())) }
    // From here on the server has the file, also when the rest of the answer is of no use.
    confirmed.store(true, Relaxed);
    let mut text = vec![];
    loop {
        match response.chunk().await {
            Ok(Some(part)) => text.extend_from_slice(&part),
            Ok(None) => return Ok(Receipt { reference: reference(&text) }),
            Err(_) => return Ok(Receipt { reference: None }),
        }
        if text.len() > MOST_ANSWER { return Ok(Receipt { reference: None }) }
    }
}

/// One line that is safe to show: no control characters, and none that turn the direction of the text.
fn reference(text: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(text).ok()?.trim();
    let plain = |c: char| c.is_alphanumeric() || c == ' ' || c.is_ascii_punctuation();
    (!text.is_empty() && text.chars().count() <= MOST_REFERENCE && text.chars().all(plain)).then(|| text.to_owned())
}

/// The error and its causes, without the address.
fn reason(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause { text = format!("{text}: {error}"); cause = error.source() }
    text
}

/// The file, which counts what the client took of it.
struct Counted { left: Bytes, sent: Arc<AtomicU64> }

impl Body for Counted {
    type Data = Bytes;
    type Error = Infallible;
    fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if self.left.is_empty() { return Poll::Ready(None) }
        let size = self.left.len().min(PART);
        let part = self.left.split_to(size);
        self.sent.fetch_add(size as u64, Relaxed);
        Poll::Ready(Some(Ok(Frame::data(part))))
    }
    fn is_end_stream(&self) -> bool { self.left.is_empty() }
    fn size_hint(&self) -> SizeHint { SizeHint::with_exact(self.left.len() as u64) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_and_this_computer_take_uploads() {
        for good in ["https://example.com", "https://example.com:8443/reports/", "http://localhost:80/a", "http://127.0.0.1:9", "http://127.9.9.9", "http://[::1]:9/a"] {
            assert!(Uploader::new(good).is_ok(), "{good}");
        }
        use BadAddress::*;
        for (bad, why) in [
            ("reports", NotAnAddress), ("", NotAnAddress), ("http://example.com", NotHttps), ("ftp://localhost", NotHttps), ("file:///tmp", NotHttps),
            ("http://localhost.example.com", NotHttps), ("http://10.0.0.1", NotHttps), ("http://127.0.0.1.example.com", NotHttps), ("http://127.0.0.1@example.com", NotHttps),
            ("https://ann@example.com", MoreThanAPath), ("https://:secret@example.com", MoreThanAPath), ("https://example.com/?key=1", MoreThanAPath), ("https://example.com/#a", MoreThanAPath),
        ] { assert_eq!(Uploader::new(bad).unwrap_err(), why, "{bad}") }
    }

    #[test]
    fn a_key_is_not_in_the_debug_text() {
        let uploader = Uploader::new("https://example.com").unwrap().header("Authorization", "Bearer secret");
        assert!(!format!("{uploader:?}").contains("secret"));
    }

    #[test]
    fn an_id_is_random_and_comes_back_from_its_text() {
        let (one, other) = (UploadId::random().unwrap(), UploadId::random().unwrap());
        assert_ne!(one, other);
        assert_eq!(UploadId::parse(one.as_str()), Some(one));
        for bad in ["", "../../etc/passwd", "0123456789ABCDEF0123456789ABCDEF", "0123456789abcdef0123456789abcde", "0123456789abcdef0123456789abcde/"] { assert_eq!(UploadId::parse(bad), None, "{bad}") }
    }

    #[test]
    fn a_reference_is_one_safe_line() {
        assert_eq!(reference(b" NOTES-42\n").as_deref(), Some("NOTES-42"));
        assert_eq!(reference("Größe 1".as_bytes()).as_deref(), Some("Größe 1"));
        for bad in ["", " \n", "a\nb", "a\u{1b}[31m", "a\u{202e}b", "a\0b", &"a".repeat(101)] { assert_eq!(reference(bad.as_bytes()), None, "{bad:?}") }
        assert_eq!(reference(b"\xff"), None);
    }
}
