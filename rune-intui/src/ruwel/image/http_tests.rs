//! Behaviour tests for the network fetcher (#631), through a loader: the tests of #646's
//! prototype, and what the fetcher adds. The servers are threads of the test, on 127.0.0.1.
//!
//! The limits are 1 s for a connection and a read, and 3 s in all. A worker that a cancel frees
//! must be free within the read limit and 100 ms (#646).
use super::super::http::DnsSettings;
use super::super::*;
use super::Recorder;
use rune::ImageCache;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

#[path = "http_disk_tests.rs"]
mod disk_cache;

const SECOND: Duration = Duration::from_secs(1);
/// #646's limit on how long a cancelled request keeps its worker.
const WORKER_FREE: Duration = Duration::from_millis(1100);

// --- Servers --------------------------------------------------------------------------------

trait Io: Read + Write + Send {}
impl<T: Read + Write + Send> Io for T {}

#[derive(Clone, Debug)]
struct Received {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Received {
    fn header(&self, name: &str) -> Option<&str> { self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()) }

    fn read(io: &mut dyn Io) -> Option<Received> {
        let (mut head, mut byte) = (Vec::new(), [0]);
        while !head.ends_with(b"\r\n\r\n") {
            io.read_exact(&mut byte).ok()?;
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).ok()?;
        let mut lines = head.lines();
        let mut first = lines.next()?.split(' ').map(str::to_owned);
        let headers = lines.filter_map(|l| l.split_once(": ")).map(|(n, v)| (n.to_ascii_lowercase(), v.to_owned())).collect();
        let mut received = Received { method: first.next()?, target: first.next()?, headers, body: Vec::new() };
        received.body = vec![0; received.header("content-length").map_or(0, |n| n.parse().unwrap())];
        io.read_exact(&mut received.body).ok()?;
        Some(received)
    }
}

type Handler = dyn Fn(&Received, &mut dyn Io) + Send + Sync;

/// An HTTP and HTTPS server on one port, which tells them apart by the first byte. It is also a
/// proxy: a `CONNECT` gets a tunnel to the server itself.
struct Server {
    port: u16,
    /// Every request it got.
    received: Arc<Mutex<Vec<Received>>>,
    /// The connections that are open now.
    open: Arc<AtomicUsize>,
}

impl Server {
    fn new(handler: impl Fn(&Received, &mut dyn Io) + Send + Sync + 'static) -> Server { Server::proxy(None, handler) }

    /// With `auth`, a request must have this `Proxy-Authorization`.
    fn proxy(auth: Option<&'static str>, handler: impl Fn(&Received, &mut dyn Io) + Send + Sync + 'static) -> Server {
        super::allow_many_open_files();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let server = Server { port: listener.local_addr().unwrap().port(), received: Arc::default(), open: Arc::default() };
        let (received, open, handler) = (server.received.clone(), server.open.clone(), Arc::new(handler) as Arc<Handler>);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (received, open, handler) = (received.clone(), open.clone(), handler.clone());
                std::thread::spawn(move || {
                    open.fetch_add(1, SeqCst);
                    serve(stream, auth, &received, &*handler);
                    open.fetch_sub(1, SeqCst);
                });
            }
        });
        server
    }

    /// Accepts connections and says nothing.
    fn silent() -> Server {
        super::allow_many_open_files();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let server = Server { port: listener.local_addr().unwrap().port(), received: Arc::default(), open: Arc::default() };
        let open = server.open.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let open = open.clone();
                open.fetch_add(1, SeqCst);
                std::thread::spawn(move || {
                    until_closed(&mut stream);
                    open.fetch_sub(1, SeqCst);
                });
            }
        });
        server
    }

    fn url(&self, path: &str) -> String { format!("http://127.0.0.1:{}{path}", self.port) }
    fn https(&self, path: &str) -> String { format!("https://127.0.0.1:{}{path}", self.port) }
    /// The same server under another host name.
    fn localhost(&self, path: &str) -> String { format!("http://localhost:{}{path}", self.port) }
    fn take(&self) -> Vec<Received> { std::mem::take(&mut *self.received.lock().unwrap()) }
    fn targets(&self) -> Vec<String> { self.take().into_iter().map(|r| r.target).collect() }
}

fn serve(stream: TcpStream, auth: Option<&str>, received: &Mutex<Vec<Received>>, handler: &Handler) {
    let mut first = [0];
    if stream.peek(&mut first).is_err() {
        return;
    }
    let mut io: Box<dyn Io> = Box::new(stream);
    let mut tls = first[0] == 22;
    loop {
        if tls {
            io = Box::new(rustls::StreamOwned::new(rustls::ServerConnection::new(tls_config().clone()).unwrap(), io));
        }
        let Some(request) = Received::read(&mut *io) else { return };
        received.lock().unwrap().push(request.clone());
        if auth.is_some() && request.header("proxy-authorization") != auth && !tls {
            return respond(&mut *io, "407 Proxy Authentication Required", "", b"");
        }
        if request.method != "CONNECT" {
            return handler(&request, &mut *io);
        }
        io.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        tls = true;
    }
}

/// Writes a whole response. `headers` holds full lines.
fn respond(io: &mut dyn Io, status: &str, headers: &str, body: &[u8]) {
    let _ = write!(io, "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n", body.len());
    let _ = io.write_all(body);
    let _ = io.flush();
}

/// Starts a response whose length is not known.
fn start(io: &mut dyn Io) { let _ = io.write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\nx").and_then(|()| io.flush()); }

/// Waits until the client closes the connection.
fn until_closed(io: &mut dyn Io) {
    let mut buffer = [0; 512];
    while io.read(&mut buffer).is_ok_and(|n| n > 0) {}
}

/// The test certificate authority, in PEM, and the server's TLS settings.
fn tls() -> &'static (String, Arc<rustls::ServerConfig>) {
    static TLS: OnceLock<(String, Arc<rustls::ServerConfig>)> = OnceLock::new();
    TLS.get_or_init(|| {
        use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose};
        let params = |names: &[&str]| {
            let mut params = CertificateParams::new(names.iter().map(|n| n.to_string()).collect::<Vec<_>>()).unwrap();
            // macOS refuses a server certificate that is valid for more than 825 days.
            let now = rcgen::date_time_ymd(1970, 1, 1) + SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
            (params.not_before, params.not_after) = (now - SECOND * 86400, now + SECOND * 86400);
            params
        };
        let mut authority = params(&[]);
        // A name of its own. With rcgen's one name for both, the server's certificate names itself as
        // its issuer. Windows then checks its signature with its own key, and refuses it.
        authority.distinguished_name.push(rcgen::DnType::CommonName, "Ruwel test authority");
        authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        authority.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        let key = KeyPair::generate().unwrap();
        let pem = authority.self_signed(&key).unwrap().pem();
        let mut server = params(&["localhost", "127.0.0.1", "image.test"]);
        server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let server_key = KeyPair::generate().unwrap();
        let certificate = server.signed_by(&server_key, &Issuer::new(authority, key)).unwrap();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![certificate.der().clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(server_key.serialize_der().into())).unwrap();
        (pem, Arc::new(config))
    })
}
fn tls_config() -> &'static Arc<rustls::ServerConfig> { &tls().1 }

type Answer = fn(&[u8]) -> Vec<u8>;

/// A name server that answers each query with `answer`, if it has one.
fn name_server(answer: Option<Answer>) -> SocketAddr {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = socket.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut query = [0; 512];
        while let Ok((n, from)) = socket.recv_from(&mut query) {
            if let Some(answer) = answer {
                let _ = socket.send_to(&answer(&query[..n]), from);
            }
        }
    });
    address
}

/// "No such name".
fn no_such_name(query: &[u8]) -> Vec<u8> {
    let mut answer = query.to_vec();
    answer[2] |= 0x80;
    answer[3] = 0x83;
    answer
}

// --- Loaders --------------------------------------------------------------------------------

fn png(colour: [u8; 3]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb(colour)).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A server that answers every request with a red PNG.
fn red() -> Server { Server::new(|_, io| respond(io, "200 OK", "content-type: image/png\r\n", &png([255, 0, 0]))) }

/// The tests' limits, with no proxy.
/// Its limits are far longer than a request takes, also when the disk or the memory of the machine is so busy that a new
/// thread starts seconds late (#914).
fn http() -> HttpSettings { HttpSettings::new().connect_timeout(SECOND * 10).read_timeout(SECOND * 10).total_timeout(SECOND * 30).no_proxy() }
/// For the tests of the limits themselves.
fn short_limits() -> HttpSettings { http().connect_timeout(SECOND).read_timeout(SECOND).total_timeout(SECOND * 3) }

fn loader_with(settings: HttpSettings, events: &Arc<Recorder>) -> ImageLoader {
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).event_listener(events.clone()).http(settings).build()
}
fn loader(settings: HttpSettings) -> ImageLoader { loader_with(settings, &Arc::default()) }

fn get(loader: &ImageLoader, url: impl Into<String>) -> Result<SuccessResult, LoadError> { send(loader, ImageRequest::new(url.into())) }
fn send(loader: &ImageLoader, request: ImageRequest) -> Result<SuccessResult, LoadError> {
    match loader.execute(request) {
        ImageResult::Success(s) => Ok(s),
        ImageResult::Error(e) => Err(e.error),
    }
}

fn colour(result: &SuccessResult) -> [u8; 3] { result.image.to_rgba().unwrap().2[..3].try_into().unwrap() }

/// How late a sleep of 100 ms wakes up at worst, on a thread of its own and on the HTTP client's
/// runtime, which runs every request's timers: a thread that wakes late is a slow machine, a runtime
/// that wakes late is work that blocks it.
struct Lateness {
    thread: Arc<Mutex<Duration>>,
    runtime: Arc<Mutex<Duration>>,
}

impl Lateness {
    const TICK: Duration = Duration::from_millis(100);

    fn watch() -> Lateness {
        let note = |worst: &Mutex<Duration>, asleep: Instant| {
            let mut worst = worst.lock().unwrap();
            *worst = (*worst).max(asleep.elapsed().saturating_sub(Self::TICK));
        };
        let (thread, runtime) = (Arc::new(Mutex::new(Duration::ZERO)), Arc::new(Mutex::new(Duration::ZERO)));
        let weak = Arc::downgrade(&thread);
        std::thread::spawn(move || {
            while let Some(worst) = weak.upgrade() {
                let asleep = Instant::now();
                std::thread::sleep(Self::TICK);
                note(&worst, asleep);
            }
        });
        let weak = Arc::downgrade(&runtime);
        super::super::http::runtime().unwrap().spawn(async move {
            while let Some(worst) = weak.upgrade() {
                let asleep = Instant::now();
                tokio::time::sleep(Self::TICK).await;
                note(&worst, asleep);
            }
        });
        Lateness { thread, runtime }
    }

    /// The worst lateness of the thread and of the runtime since the last call.
    fn take(&self) -> (Duration, Duration) { (std::mem::take(&mut *self.thread.lock().unwrap()), std::mem::take(&mut *self.runtime.lock().unwrap())) }
}

/// When each step of a request began or ended, to tell where a slow one spent its time.
#[derive(Default)]
struct Timed(Mutex<Vec<(&'static str, Instant)>>);

impl Timed {
    fn mark(&self, event: &'static str) { self.0.lock().unwrap().push((event, Instant::now())); }
}

impl EventListener for Timed {
    fn on_start(&self, _: &ImageRequest) { self.mark("onStart"); }
    fn fetch_start(&self, _: &ImageRequest, _: &dyn Fetcher, _: &Options) { self.mark("fetchStart"); }
    fn fetch_end(&self, _: &ImageRequest, _: &dyn Fetcher, _: &Options, _: Option<&FetchResult>) { self.mark("fetchEnd"); }
    fn on_error(&self, _: &ImageRequest, _: &ErrorResult) { self.mark("onError"); }
}

fn fetch_error(result: Result<SuccessResult, LoadError>) -> String {
    match result.map(|r| r.data_source) {
        Err(LoadError::Fetch(message)) => message,
        other => panic!("expected a fetch error: {other:?}"),
    }
}

fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + SECOND * 60;
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

// --- Responses ------------------------------------------------------------------------------

#[test]
fn an_image_loads_from_the_network_and_then_from_the_memory_cache() {
    let server = red();
    let loader = loader(http());
    let first = get(&loader, server.url("/a.png?x=1")).unwrap();
    assert_eq!((first.data_source, colour(&first)), (DataSource::Network, [255, 0, 0]));
    assert_eq!(get(&loader, server.url("/a.png?x=1")).unwrap().data_source, DataSource::MemoryCache);
    let received = server.take();
    assert_eq!(received.len(), 1);
    assert_eq!((received[0].method.as_str(), received[0].target.as_str()), ("GET", "/a.png?x=1"));
    assert!(received[0].header("user-agent").unwrap().starts_with("ruwel/"));
}

/// Any status but 2xx is an error, as in Coil (`NetworkFetcher.kt`).
#[test]
fn an_error_status_fails_with_the_status() {
    let server = Server::new(|r, io| respond(io, &format!("{} Status", &r.target[1..]), "", &png([1, 2, 3])));
    let loader = loader(http());
    for status in [300, 304, 400, 404, 500, 503] {
        assert_eq!(get(&loader, server.url(&format!("/{status}"))).unwrap_err(), LoadError::HttpStatus(status));
    }
    assert!(get(&loader, server.url("/203")).is_ok());
}

#[test]
fn a_response_over_the_limit_is_an_error() {
    // A valid PNG of 1000 to 5000 bytes: Rune's decoder rejects bytes after the end of the image.
    let big = {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 30, 30);
        encoder.set_color(png::ColorType::Rgba);
        let noise: Vec<u8> = (0..30 * 30 * 4u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        encoder.write_header().unwrap().write_image_data(&noise).unwrap();
        assert!(out.len() > 1000 && out.len() < 5000, "{}", out.len());
        out
    };
    let server = Server::new(move |r, io| match r.target.as_str() {
        "/length" => respond(io, "200 OK", "", &big),
        _ => {
            start(io);
            let _ = io.write_all(&big);
        }
    });
    let small = loader(http().max_response_bytes(1000));
    for path in ["/length", "/stream"] {
        assert!(fetch_error(get(&small, server.url(path))).contains("larger than 1000 bytes"), "{path}");
    }
    assert!(get(&loader(http().max_response_bytes(5000)), server.url("/length")).is_ok());
}

/// The network policy forbids the network, and the memory cache still answers.
#[test]
fn a_forbidden_network_sends_nothing() {
    let server = red();
    let loader = loader(http());
    let request = || ImageRequest::new(server.url("/a")).network_cache_policy(CachePolicy::Disabled);
    assert_eq!(send(&loader, request()).unwrap_err(), LoadError::NetworkDisabled);
    assert_eq!(send(&loader, request().network_cache_policy(CachePolicy::WriteOnly)).unwrap_err(), LoadError::NetworkDisabled);
    assert!(server.take().is_empty());
    get(&loader, server.url("/a")).unwrap();
    assert_eq!(send(&loader, request()).unwrap().data_source, DataSource::MemoryCache);
}

/// Coil's `NetworkFetcher.getMimeType`: the URL's extension wins over a missing or `text/plain`
/// content type.
#[test]
fn the_mime_type_comes_from_the_response_and_then_from_the_url() {
    use super::super::fetch::mime_type;
    for (url, content_type, want) in [
        ("http://a/b.png", Some("image/svg+xml; charset=utf-8"), Some("image/svg+xml")),
        ("http://a/b.svg?x", Some("text/plain; charset=utf-8"), Some("image/svg+xml")),
        ("http://a/b.svg", None, Some("image/svg+xml")),
        ("http://a/b", Some("text/plain"), Some("text/plain")),
        ("http://a/b", None, None),
    ] {
        assert_eq!(mime_type(url, content_type).as_deref(), want, "{url} {content_type:?}");
    }
}

#[test]
fn a_request_sends_its_method_headers_and_body() {
    let server = red();
    let loader = loader(http());
    let request = ImageRequest::new(server.url("/a")).method("post").header("X-One", "1").header("X-One", "2").header("User-Agent", "mine").body(b"hello".to_vec());
    send(&loader, request).unwrap();
    let received = &server.take()[0];
    assert_eq!((received.method.as_str(), &received.body[..]), ("POST", &b"hello"[..]));
    assert_eq!(received.headers.iter().filter(|(n, _)| n == "x-one").map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    assert_eq!(received.header("user-agent"), Some("mine"));
}

#[test]
fn a_request_that_is_not_valid_fails() {
    let loader = loader(http());
    for url in ["http://", "https://a b/", "http://127.0.0.1:99999/"] {
        fetch_error(get(&loader, url));
    }
    let message = fetch_error(send(&loader, ImageRequest::new("http://127.0.0.1:1/").header("X-Key", "se\ncret")));
    assert!(message.contains("x-key") && !message.contains("cret"), "{message}");
    // Nothing listens on port 1. The error does not say the URL, which can hold a password.
    let message = fetch_error(get(&loader, "http://user:secret@127.0.0.1:1/"));
    assert!(!message.contains("secret"), "{message}");
}

// --- Redirects ------------------------------------------------------------------------------

/// A redirect to another host, port or scheme drops the private headers, and a redirect back
/// does not restore them. One to the same origin keeps them.
#[test]
fn a_redirect_to_another_origin_drops_private_headers() {
    let redirects = |r: &Received, io: &mut dyn Io| match r.target.strip_prefix("/to?") {
        Some(to) => respond(io, "302 Found", &format!("location: {to}\r\n"), b""),
        None => respond(io, "200 OK", "", &png([1, 2, 3])),
    };
    let (server, other) = (Server::new(redirects), Server::new(redirects));
    let loader = loader(http().certificate_authority(tls().0.clone()));
    let headers = |from: String, to: String| {
        let request = ImageRequest::new(format!("{from}/to?{to}")).header("Authorization", "a").header("Cookie", "c").header("X-Api-Key", "k").private_header("x-api-key").header("X-Plain", "p");
        send(&loader, request).unwrap();
        let last = [server.take(), other.take()].concat().into_iter().find(|r| r.target == "/end").unwrap();
        ["authorization", "cookie", "x-api-key", "x-plain"].into_iter().filter(|n| last.header(n).is_some()).collect::<Vec<_>>().join(" ")
    };
    let all = "authorization cookie x-api-key x-plain";
    assert_eq!(headers(server.url(""), server.url("/end")), all);
    assert_eq!(headers(server.url(""), "/end".into()), all, "a relative URL");
    for (from, to) in [
        (server.url(""), server.localhost("/end")),
        (server.url(""), other.url("/end")),
        (server.https(""), server.url("/end")),
        (server.url(""), server.https("/end")),
        (server.url(""), other.url(&format!("/to?{}", server.url("/end")))),
    ] {
        assert_eq!(headers(from.clone(), to.clone()), "x-plain", "{from} to {to}");
    }
}

/// A user and password in the URL are private too.
#[test]
fn a_password_in_the_url_stays_with_its_origin() {
    let other = red();
    let to = other.url("/end");
    let server = Server::new(move |r, io| match r.target.as_str() {
        "/same" => respond(io, "302 Found", "location: /end\r\n", b""),
        "/other" => respond(io, "302 Found", &format!("location: {to}\r\n"), b""),
        _ => respond(io, "200 OK", "", &png([1, 2, 3])),
    });
    let loader = loader(http());
    let url = |path: &str| server.url(path).replace("http://", "http://me:secret@");
    get(&loader, url("/same")).unwrap();
    assert!(server.take().iter().all(|r| r.header("authorization") == Some("Basic bWU6c2VjcmV0")));
    get(&loader, url("/other")).unwrap();
    assert_eq!(other.take()[0].header("authorization"), None);
}

/// As browsers do: 301, 302 and 303 turn a POST into a GET with no body; 307 and 308 keep it.
#[test]
fn a_redirect_changes_a_post_as_a_browser_does() {
    let server = Server::new(|r, io| match r.target.strip_prefix("/to/") {
        Some(status) => respond(io, &format!("{status} Moved"), "location: /end\r\n", b""),
        None => respond(io, "200 OK", "", &png([1, 2, 3])),
    });
    let loader = loader(http());
    for (status, method) in [(301, "GET"), (302, "GET"), (303, "GET"), (307, "POST"), (308, "POST")] {
        send(&loader, ImageRequest::new(server.url(&format!("/to/{status}"))).method("POST").header("Content-Type", "text/plain").body(b"hello".to_vec())).unwrap();
        let last = server.take().pop().unwrap();
        assert_eq!((last.method.as_str(), last.body.len(), last.header("content-type").is_some()), (method, if method == "POST" { 5 } else { 0 }, method == "POST"), "{status}");
    }
}

/// A redirect can choose the image by a request header, so its `Vary` counts as the image's does.
#[test]
fn a_redirects_vary_keeps_the_images_apart() {
    let server = Server::new(|r, io| match r.target.as_str() {
        "/language" => respond(io, "302 Found", &format!("location: /{}\r\nvary: Accept-Language\r\n", r.header("accept-language").unwrap()), b""),
        "/any" => respond(io, "302 Found", "location: /it\r\nvary: *\r\n", b""),
        path => respond(io, "200 OK", "vary: Accept\r\n", &png(if path == "/it" { [0, 255, 0] } else { [0, 0, 255] })),
    });
    let loader = loader(http());
    let load = |language: &str| {
        let result = send(&loader, ImageRequest::new(server.url("/language")).header("Accept-Language", language)).unwrap();
        (colour(&result), result.data_source)
    };
    assert_eq!(load("it"), ([0, 255, 0], DataSource::Network));
    assert_eq!(load("it"), ([0, 255, 0], DataSource::MemoryCache));
    assert_eq!(load("en"), ([0, 0, 255], DataSource::Network));
    for _ in 0..2 {
        assert_eq!(get(&loader, server.url("/any")).unwrap().data_source, DataSource::Network);
    }
}

#[test]
fn a_redirect_loop_or_a_redirect_to_a_file_fails() {
    let server = Server::new(|r, io| respond(io, "302 Found", if r.target == "/file" { "location: file:///etc/hosts\r\n" } else { "location: /again\r\n" }, b""));
    let loader = loader(http());
    assert!(fetch_error(get(&loader, server.url("/"))).contains("10 redirects"));
    assert_eq!(server.take().len(), 11);
    assert!(fetch_error(get(&loader, server.url("/file"))).contains("file: URL"));
}

// --- TLS and proxies ------------------------------------------------------------------------

#[test]
fn an_apps_certificate_authority_is_trusted_only_when_given() {
    let server = red();
    fetch_error(get(&loader(http()), server.https("/a")));
    let trusting = loader(http().certificate_authority(tls().0.clone()));
    assert!(get(&trusting, server.https("/a")).is_ok());
    fetch_error(get(&loader(http().certificate_authority("not a certificate")), server.https("/a")));
}

/// Needs the internet: `cargo test --lib -- --ignored platform_roots`.
#[test]
#[ignore]
fn platform_roots_stay_trusted_next_to_an_apps_own() {
    let trusting = loader(HttpSettings::new().certificate_authority(tls().0.clone()));
    // The page is no image: the decode fails, after the fetch.
    assert!(matches!(get(&trusting, "https://example.com/"), Err(LoadError::NoDecoder(_) | LoadError::Decode(_))));
}

/// `image.test` does not resolve, so only the proxy can load it.
#[test]
fn an_apps_proxy_gets_http_and_https_requests() {
    let proxy = Server::proxy(Some("Basic bWU6c2VjcmV0"), |_, io| respond(io, "200 OK", "", &png([9, 9, 9])));
    let settings = |user: &str| http().proxy(format!("http://{user}127.0.0.1:{}", proxy.port)).certificate_authority(tls().0.clone());
    let trusted = loader(settings("me:secret@"));
    get(&trusted, "http://image.test/a").unwrap();
    assert_eq!(proxy.targets(), ["http://image.test/a"]);
    get(&trusted, "https://image.test/b").unwrap();
    assert_eq!(proxy.targets(), ["image.test:443", "/b"]);
    for user in ["", "me:wrong@"] {
        let refused = loader(settings(user));
        assert_eq!(get(&refused, "http://image.test/a").unwrap_err(), LoadError::HttpStatus(407));
        let message = fetch_error(get(&refused, "https://image.test/b"));
        assert!(!message.contains("wrong"), "{message}");
    }
    let server = red();
    proxy.take();
    get(&loader(settings("").proxy_bypass("127.0.0.1,.example.com")), server.url("/a")).unwrap();
    assert!(proxy.take().is_empty(), "a bypassed host");
}

/// The environment's proxies are read in a process of their own, because tests share theirs.
#[test]
fn the_environments_proxies_are_used() {
    let proxy = Server::new(|_, io| respond(io, "200 OK", "", &png([9, 9, 9])));
    let server = red();
    let (good, dead) = (format!("http://127.0.0.1:{}", proxy.port), "http://127.0.0.1:1".to_owned());
    let load = |url: &str, env: &[(&str, &str)]| {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args([concat!(module_path!(), "::loads_the_url_in_the_environment").split_once("::").unwrap().1, "--exact", "--ignored"]);
        for name in ["http_proxy", "https_proxy", "all_proxy", "no_proxy"] {
            child.env_remove(name).env_remove(name.to_uppercase());
        }
        child.envs(env.iter().copied()).env("RUWEL_TEST_URL", url).env("RUWEL_TEST_CA", &tls().0);
        let out = child.output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("running 1 test"), "{text}");
        out.status.success()
    };
    assert!(load("http://image.test/a", &[("HTTP_PROXY", &good)]));
    assert!(load("http://image.test/b", &[("http_proxy", &good), ("HTTPS_PROXY", &dead)]));
    assert!(load("https://image.test/c", &[("HTTPS_PROXY", &good), ("HTTP_PROXY", &dead)]));
    assert_eq!(proxy.targets(), ["http://image.test/a", "http://image.test/b", "image.test:443", "/c"]);
    assert!(!load(&server.url("/d"), &[("HTTP_PROXY", &dead)]));
    assert!(load(&server.url("/e"), &[("HTTP_PROXY", &dead), ("NO_PROXY", "127.0.0.1")]));
}

/// The child process of the test above.
#[test]
#[ignore]
fn loads_the_url_in_the_environment() {
    let (Ok(url), Ok(authority)) = (std::env::var("RUWEL_TEST_URL"), std::env::var("RUWEL_TEST_CA")) else { return };
    get(&loader(HttpSettings::new().connect_timeout(SECOND).certificate_authority(authority)), url).unwrap();
}

// --- DNS ------------------------------------------------------------------------------------

/// A name that the name servers do not know, such as a `.local` one, goes to the system's lookup.
/// A name server that does not answer does not send it there: nothing could stop that lookup.
#[test]
fn an_unknown_name_goes_to_the_systems_lookup() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let system = |host: &str| {
        ASKED.fetch_add(1, SeqCst);
        if host == "cat.local" { Ok(vec![(Ipv4Addr::LOCALHOST, 0).into()]) } else { Err(std::io::ErrorKind::NotFound.into()) }
    };
    let dns = |mut settings: HttpSettings, answer| {
        settings.dns = DnsSettings { name_server: Some(name_server(answer)), system };
        loader(settings)
    };
    let server = red();
    let unknown = dns(http(), Some(no_such_name));
    get(&unknown, format!("http://cat.local:{}/a", server.port)).unwrap();
    fetch_error(get(&unknown, "http://dog.local/a"));
    assert_eq!(ASKED.swap(0, SeqCst), 2);
    let started = Instant::now();
    fetch_error(get(&dns(short_limits(), None), format!("http://cat.local:{}/b", server.port)));
    assert!(started.elapsed() < SECOND * 8, "{:?}", started.elapsed());
    assert_eq!(ASKED.load(SeqCst), 0);
}

// --- Limits, cancels and stalls -------------------------------------------------------------

#[test]
fn each_limit_stops_a_slow_server() {
    let server = Server::new(|r, io| match r.target.as_str() {
        "/head" => until_closed(io),
        "/body" => {
            start(io);
            until_closed(io);
        }
        // Never stalls for the read limit: a byte at each 400 ms from its start, for 2.4 s or for
        // ever. The times come from the start, not from the sleeps, so a busy machine that wakes
        // the server late does not make the body longer.
        path => {
            start(io);
            let begun = Instant::now();
            for n in 1..=if path == "/slow" { 6 } else { 100 } {
                std::thread::sleep((begun + Duration::from_millis(400) * n).saturating_duration_since(Instant::now()));
                if io.write_all(b"x").and_then(|()| io.flush()).is_err() {
                    return;
                }
            }
        }
    });
    let silent = Server::silent();
    let late = Lateness::watch();
    let times: Arc<Timed> = Arc::default();
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).event_listener(times.clone()).http(short_limits()).build();
    for (url, at_least) in [(server.url("/head"), 1), (server.url("/body"), 1), (silent.https("/tls"), 1), (server.url("/ever"), 3)] {
        // A machine with a busy disk or memory can hold up a request for seconds, also while its sleeps end on time (#914).
        // So a case runs up to five times. A limit that does not work fails each time.
        for attempt in 1..=5 {
            let started = Instant::now();
            times.0.lock().unwrap().clear();
            let error = fetch_error(get(&loader, url.clone()));
            let took = started.elapsed();
            let phases: Vec<_> = times.0.lock().unwrap().iter().map(|(event, at)| format!("{event} {:?}", at.duration_since(started))).collect();
            let late = late.take();
            let on_time = took > SECOND * at_least - Duration::from_millis(100) && took < SECOND * (at_least + 1);
            if attempt < 5 && !on_time { continue; }
            assert!(on_time, "{url}: {took:?}, {error:?}, {phases:?}, a 100 ms sleep woke up to {:?} late on a thread and {:?} on the client's runtime", late.0, late.1);
            break;
        }
    }
    // The body is no image, so it is the decoder that fails, after the whole body came.
    let mut attempt = 0;
    loop {
        attempt += 1;
        let started = Instant::now();
        let slow = get(&loader, server.url("/slow"));
        let late = late.take();
        let whole = matches!(slow, Err(LoadError::NoDecoder(_) | LoadError::Decode(_)));
        if attempt < 5 && !whole { continue; }
        assert!(whole, "/slow after {:?}: {slow:?}, a 100 ms sleep woke up to {:?} late on a thread and {:?} on the client's runtime", started.elapsed(), late.0, late.1);
        break;
    }
    eventually("every socket to close", || server.open.load(SeqCst) == 0 && silent.open.load(SeqCst) == 0);
}

/// A request that blocks a thread of the client's runtime does not hold up the limits of the
/// others.
#[test]
fn a_blocked_request_does_not_delay_the_limits_of_the_others() {
    let silent = Server::silent();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    super::super::http::runtime().unwrap().spawn(async move {
        started_tx.send(()).unwrap();
        std::thread::sleep(SECOND * 2);
    });
    started_rx.recv().unwrap();
    let limit = Duration::from_millis(300);
    for (name, settings) in [("total", http().total_timeout(limit)), ("read", http().read_timeout(limit))] {
        let started = Instant::now();
        let error = fetch_error(get(&loader(settings), silent.url("/a")));
        assert!(started.elapsed() < SECOND, "the {name} limit took {:?}: {error}", started.elapsed());
    }
}

/// A cancel during a stall in DNS, in the TLS handshake or in the body reaches the slot at once,
/// frees the worker and closes the socket. The limits of a frame and of 1.1 s are for the median of a
/// server's cancels: on a busy machine, one of them can wait for the processor (#854).
#[test]
fn a_cancel_frees_the_worker_and_closes_the_socket() {
    let body = Server::new(|_, io| {
        start(io);
        until_closed(io);
    });
    let silent = Server::silent();
    let mut settings = http();
    settings.dns.name_server = Some(name_server(None));
    let events: Arc<Recorder> = Arc::default();
    let loader = loader_with(settings, &events);
    for (url, open) in [("http://stall.test/".to_owned(), None), (silent.https("/"), Some(&silent.open)), (body.url("/"), Some(&body.open))] {
        let (mut took, mut freed): (Vec<Duration>, Vec<Duration>) = (0..20).map(|_| {
            let slot = ImageSlot::new();
            let handle = loader.load_into(&slot, ImageRequest::new(url.clone())).handle().unwrap().clone();
            eventually("the fetch", || events.0.lock().unwrap().iter().any(|e| e.starts_with("fetchStart")));
            if let Some(open) = open {
                let (begun, mut seen) = (Instant::now(), 0);
                while open.load(SeqCst) != 1 {
                    seen = seen.max(open.load(SeqCst));
                    // The events say how the fetch ended, if it did (#914).
                    assert!(begun.elapsed() < SECOND * 60, "{url}: no connection, at most {seen} open, {:?}, {:?}", slot.state(), events.0.lock().unwrap());
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            std::thread::sleep(Duration::from_millis(20));
            let cancelled = Instant::now();
            handle.cancel();
            assert!(matches!(slot.state(), ImageState::Cancelled));
            let took = cancelled.elapsed();
            eventually("the worker", || events.0.lock().unwrap().last().is_some_and(|e| e == "onCancel"));
            let freed = cancelled.elapsed();
            if let Some(open) = open {
                eventually("the socket to close", || open.load(SeqCst) == 0);
            }
            assert!(cancelled.elapsed() < SECOND * 10, "{url}: {:?}, as long as the limits of the request", cancelled.elapsed());
            assert!(!events.take().iter().any(|e| e.starts_with("fetchEnd")));
            (took, freed)
        }).unzip();
        took.sort();
        freed.sort();
        assert!(took[took.len() / 2] < Duration::from_millis(16), "{url}: {took:?}");
        assert!(freed[freed.len() / 2] < WORKER_FREE, "{url}: {freed:?}");
    }
}

/// While one host stalls, with more requests than the loader has workers, other hosts and local
/// images still load. A cancelled request that waits for the host ends at once.
#[test]
fn a_host_that_stalls_holds_up_no_other_host() {
    let stalls = Server::new(|r, io| if r.header("host").unwrap().starts_with("localhost") { respond(io, "200 OK", "", &png([1, 2, 3])) } else { until_closed(io) });
    let events: Arc<Recorder> = Arc::default();
    let loader = loader_with(http().read_timeout(SECOND * 30).total_timeout(SECOND * 30), &events);
    let stalled: Vec<RequestHandle> = (0..20).map(|i| loader.enqueue(ImageRequest::new(stalls.url(&format!("/{i}"))))).collect();
    eventually("the host's limit", || stalls.received.lock().unwrap().len() == 4);
    let started = Instant::now();
    for i in 0..5 {
        get(&loader, stalls.localhost(&format!("/{i}"))).unwrap();
        send(&loader, ImageRequest::new(png([i, 0, 0]))).unwrap();
    }
    assert!(started.elapsed() < SECOND * 20, "{:?}", started.elapsed());
    assert_eq!(stalls.received.lock().unwrap().len(), 4 + 5, "the host's other requests wait");
    // The last one is in the queue, and no worker is free to notice by chance.
    events.take();
    stalled[19].cancel();
    eventually("the cancel event", || events.take().contains(&"onCancel".to_owned()));
    loader.shutdown();
    eventually("the sockets to close", || stalls.open.load(SeqCst) == 0);
}

/// 60 requests to each of two hosts: at most 4 to one host and 6 in all run at once, and every
/// one of them loads.
#[test]
fn the_limits_on_a_host_and_in_all_hold() {
    #[derive(Default)]
    struct Count {
        now: [AtomicUsize; 3],
        most: [AtomicUsize; 3],
    }
    let count: Arc<Count> = Arc::default();
    let counter = count.clone();
    let server = Server::new(move |r, io| {
        let host = r.header("host").unwrap().starts_with("localhost") as usize;
        for i in [host, 2] {
            counter.most[i].fetch_max(counter.now[i].fetch_add(1, SeqCst) + 1, SeqCst);
        }
        std::thread::sleep(Duration::from_millis(10));
        for i in [host, 2] {
            counter.now[i].fetch_sub(1, SeqCst);
        }
        respond(io, "200 OK", "", &png([1, 2, 3]));
    });
    let loader = loader(http());
    let slots: Vec<ImageSlot> = (0..120)
        .map(|i| {
            let slot = ImageSlot::new();
            let url = if i % 2 == 0 { server.url(&format!("/{i}")) } else { server.localhost(&format!("/{i}")) };
            loader.load_into(&slot, ImageRequest::new(url));
            slot
        })
        .collect();
    eventually("every image", || slots.iter().all(|s| s.request_handle().is_some_and(|h| h.is_disposed())));
    let failed: Vec<_> = slots.iter().filter_map(|s| if let ImageState::Error { error } = s.state() { Some(format!("{error:?}")) } else { None }).collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!(slots.iter().all(|s| matches!(s.state(), ImageState::Success { .. })));
    let [a, b, all] = count.most.each_ref().map(|n| n.load(SeqCst));
    // How close a run gets to the limits depends on the timing.
    assert!(a <= 4 && b <= 4 && all <= 6, "{a} {b} {all}");
}

/// The dispatcher counts the request's own URL. A mapper runs later, on a worker, so the network
/// limits miss the URL that it makes: the loader's 8 workers are the limit. A redirect counts for
/// the host that it starts from, as in OkHttp, so the limit is 6 in all.
#[test]
fn a_mapped_url_and_a_redirect_have_a_limit_too() {
    struct AppUrl(String);
    impl Mapper for AppUrl {
        fn map(&self, data: &ImageData, _: &Options) -> Option<ImageData> {
            let ImageData::Url(url) = data else { return None };
            url.strip_prefix("app:").map(|path| ImageData::Url(format!("{}{path}", self.0)))
        }
    }
    // Each round has its own server: a cancel can free a worker that then starts another request, which must not count in
    // the next round.
    let stalls = || Server::new(|_, io| until_closed(io));
    let most = |stalls: Server, urls: &dyn Fn(usize) -> String, want: usize| {
        let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
        let components = ComponentRegistry::new().add_mapper(AppUrl(stalls.url("/"))).add_decoder_factory(decoder);
        let loader = ImageLoader::builder().components(components).http(http().read_timeout(SECOND * 30).total_timeout(SECOND * 30)).build();
        let handles: Vec<RequestHandle> = (0..20).map(|i| loader.enqueue(ImageRequest::new(urls(i)))).collect();
        eventually("the limit", || stalls.received.lock().unwrap().len() >= want);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(stalls.take().len(), want);
        handles.iter().for_each(RequestHandle::cancel);
        loader.shutdown();
        eventually("the sockets to close", || stalls.open.load(SeqCst) == 0);
    };
    most(stalls(), &|i| format!("app:{i}"), 8);
    // Two hosts that redirect to one.
    let stalls = stalls();
    let to = stalls.url("/");
    let redirect = Server::new(move |_, io| respond(io, "302 Found", &format!("location: {to}\r\n"), b""));
    most(stalls, &|i| if i % 2 == 0 { redirect.url(&format!("/{i}")) } else { redirect.localhost(&format!("/{i}")) }, 6);
}

/// Two slots with equal requests each get their own response when it has `Vary: *`.
#[test]
fn equal_requests_do_not_share_a_response_that_varies_on_everything() {
    let count = AtomicUsize::new(0);
    let server = Server::new(move |_, io| {
        let body = png(if count.fetch_add(1, SeqCst) == 0 { [255, 0, 0] } else { [0, 0, 255] });
        std::thread::sleep(Duration::from_millis(200));
        respond(io, "200 OK", "vary: *\r\n", &body);
    });
    let loader = loader(http());
    let slots = [ImageSlot::new(), ImageSlot::new()];
    for slot in &slots {
        loader.load_into(slot, ImageRequest::new(server.url("/a")));
    }
    let mut colours = slots.each_ref().map(|slot| {
        slot.request_handle().unwrap().wait();
        let ImageState::Success { image, .. } = slot.state() else { panic!("{:?}", slot.state()) };
        image.to_rgba().unwrap().2[..3].to_vec()
    });
    colours.sort();
    assert_eq!(colours, [vec![0, 0, 255], vec![255, 0, 0]]);
    assert_eq!(server.take().len(), 2);
}

/// A decoder that panics gives its place back: to its host, to the network and to the workers.
#[test]
fn a_panic_does_not_keep_a_place_on_its_host() {
    struct Panics(RuneDecoderFactory);
    impl DecoderFactory for Panics {
        fn create(&self, source: &SourceFetchResult, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Decoder>> {
            assert_ne!(source.mime_type.as_deref(), Some("image/panic"), "the test asked for a panic");
            self.0.create(source, options, loader)
        }
    }
    let server = Server::new(|r, io| {
        let kind = if r.target.starts_with("/panic") { "content-type: image/panic\r\n" } else { "" };
        respond(io, "200 OK", kind, &png([1, 2, 3]));
    });
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(Panics(decoder))).http(http()).build();
    // More than the 4 of a host, the 6 of the network and the 8 workers.
    for n in [5, 20] {
        let slots: Vec<ImageSlot> = (0..n)
            .map(|i| {
                let slot = ImageSlot::new();
                loader.load_into(&slot, ImageRequest::new(server.url(&format!("/panic{n}/{i}"))));
                slot
            })
            .collect();
        let after = ImageSlot::new();
        loader.load_into(&after, ImageRequest::new(server.url(&format!("/good{n}"))));
        eventually("the image after the panics", || matches!(after.state(), ImageState::Success { .. }));
        for slot in &slots {
            eventually("the error", || matches!(slot.state(), ImageState::Error { error: LoadError::Dispatch(_), .. }));
        }
    }
}
