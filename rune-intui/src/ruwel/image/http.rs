//! The network fetcher on native (#631): `http(s)` images, through `reqwest`'s async client on a
//! shared runtime of two threads, with `hickory-resolver` for DNS. #646 chose this client.
//!
//! A worker hands its request to the runtime and waits. A cancel drops the request there,
//! which closes its socket and frees the worker. The dispatcher starts a request only when its
//! host has room ([`HttpSettings::max_per_host`]), so a worker never waits for a host.
//!
//! It follows Coil 3.2.0's `NetworkFetcher` (`coil-network-core/.../NetworkFetcher.kt`) for the
//! status, the MIME type and the disk cache (#633): a stored response answers when the loader's
//! [`HttpCachePolicy`] says so, and a new one is stored when it says so.
use super::components::{FetchResult, Fetcher, FetcherFactory, ImageSource, SourceFetchResult, Vary};
use super::fetch::{mime_type_from_url, scheme};
use super::http_cache::{CacheRead, CacheWrite, HttpCachePolicy, HttpHeaders, HttpMetadata, request_headers};
use super::memory::VaryHashes;
use super::{DiskStore, ImageLoader};
use super::request::{ImageData, ImageRequest, Options};
use super::result::{DataSource, LoadError};
use hickory_resolver::TokioResolver;
use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, StatusCode, Url};
use std::error::Error;
use std::io::Write;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The most redirects one request follows, as in `reqwest`.
const MAX_REDIRECTS: usize = 10;
/// How long the DNS resolver keeps the system's name servers before it reads them again, so that
/// it works after the computer changes network.
const DNS_SETTINGS_LIFE: Duration = Duration::from_secs(30);
/// How many lookups the system makes at once. Nothing can stop such a lookup, and each one keeps
/// a thread until the system gives up.
static SYSTEM_LOOKUPS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

/// Where the proxy comes from.
#[derive(Clone)]
enum Proxy {
    /// `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY`, else the system's proxy on macOS and Windows.
    Environment,
    None,
    Url { url: String, bypass: String },
}

/// How a loader uses the network. Set it with
/// [`ImageLoaderBuilder::http`](super::ImageLoaderBuilder::http).
#[derive(Clone)]
pub struct HttpSettings {
    connect_timeout: Duration,
    read_timeout: Duration,
    total_timeout: Duration,
    max_response_bytes: u64,
    pub(super) max_in_flight: usize,
    pub(super) max_per_host: usize,
    proxy: Proxy,
    certificates: Vec<Vec<u8>>,
    cache_policy: HttpCachePolicy,
    pub(super) dns: DnsSettings,
    /// The time in milliseconds since 1970, which tests set.
    pub(super) clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

/// The parts of DNS that tests replace.
#[derive(Clone)]
pub(super) struct DnsSettings {
    /// A name server to ask in place of the system's.
    pub(super) name_server: Option<SocketAddr>,
    /// The system's own lookup.
    pub(super) system: fn(&str) -> std::io::Result<Vec<SocketAddr>>,
}

impl Default for HttpSettings {
    fn default() -> Self {
        HttpSettings {
            connect_timeout: Duration::from_secs(10),
            read_timeout: Duration::from_secs(10),
            total_timeout: Duration::from_secs(60),
            max_response_bytes: 64 << 20,
            max_in_flight: 6,
            max_per_host: 4,
            proxy: Proxy::Environment,
            certificates: Vec::new(),
            cache_policy: HttpCachePolicy::Default,
            dns: DnsSettings { name_server: None, system: |host| Ok((host, 0).to_socket_addrs()?.collect()) },
            clock: Arc::new(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)),
        }
    }
}

impl HttpSettings {
    pub fn new() -> Self { Self::default() }
    /// The limit on DNS, the connection and TLS together. 10 s by default.
    pub fn connect_timeout(mut self, limit: Duration) -> Self {
        self.connect_timeout = limit;
        self
    }
    /// The limit on each wait for data. 10 s by default.
    pub fn read_timeout(mut self, limit: Duration) -> Self {
        self.read_timeout = limit;
        self
    }
    /// The limit on the whole request, with its redirects. 60 s by default.
    pub fn total_timeout(mut self, limit: Duration) -> Self {
        self.total_timeout = limit;
        self
    }
    /// The largest response body, after decompression. 64 MiB by default.
    pub fn max_response_bytes(mut self, bytes: u64) -> Self {
        self.max_response_bytes = bytes;
        self
    }
    /// How many `http(s)` requests run at once. 6 by default. Keep it under the loader's
    /// [`max_workers`](super::ImageLoaderBuilder::max_workers), so that local images do not wait
    /// for the network.
    pub fn max_in_flight(mut self, n: usize) -> Self {
        self.max_in_flight = n.max(1);
        self
    }
    /// How many requests to one host run at once. 4 by default.
    pub fn max_per_host(mut self, n: usize) -> Self {
        self.max_per_host = n.max(1);
        self
    }
    /// Sends every request through the proxy at `url`, such as `http://user:password@proxy:8080`,
    /// in place of the environment's proxy.
    pub fn proxy(mut self, url: impl Into<String>) -> Self {
        self.proxy = Proxy::Url { url: url.into(), bypass: String::new() };
        self
    }
    /// The hosts that do not use [`proxy`](Self::proxy), in the form of `NO_PROXY`:
    /// `localhost,.example.com,10.0.0.0/8`. Call it after `proxy`.
    pub fn proxy_bypass(mut self, hosts: impl Into<String>) -> Self {
        if let Proxy::Url { bypass, .. } = &mut self.proxy {
            *bypass = hosts.into();
        }
        self
    }
    /// Uses no proxy, whatever the environment says.
    pub fn no_proxy(mut self) -> Self {
        self.proxy = Proxy::None;
        self
    }
    /// When a response in the loader's [disk cache](super::ImageLoaderBuilder::disk_cache) answers
    /// a request. [`HttpCachePolicy::Default`] by default. Coil gives it to `NetworkFetcher.Factory`.
    pub fn cache_policy(mut self, policy: HttpCachePolicy) -> Self {
        self.cache_policy = policy;
        self
    }
    /// Trusts a certificate authority of the app's, in PEM, on top of the platform's.
    pub fn certificate_authority(mut self, pem: impl Into<Vec<u8>>) -> Self {
        self.certificates.push(pem.into());
        self
    }
}

/// The host that `request` loads from, when the dispatcher counts it against the network limits:
/// an `http(s)` URL that the network policy allows.
///
/// The dispatcher calls it before the request runs, so it does not see a URL that a mapper or an
/// interceptor makes.
pub(super) fn host(request: &ImageRequest) -> Option<String> {
    let ImageData::Url(url) = &request.data else { return None };
    if !is_http(url) || !request.network_cache_policy.read_enabled() {
        return None;
    }
    Url::parse(url).ok()?.host_str().map(str::to_owned)
}

fn is_http(url: &str) -> bool { scheme(url).is_some_and(|s| s.eq_ignore_ascii_case("http") || s.eq_ignore_ascii_case("https")) }

/// A loader's HTTP client. It connects to nothing, and reads no certificates, until its first
/// request.
pub(super) struct HttpClient {
    pub(super) settings: HttpSettings,
    client: OnceLock<Result<reqwest::Client, LoadError>>,
}

/// What a request got.
struct Response {
    status: u16,
    headers: HttpHeaders,
    /// When the last request on the way went out and its response came, in milliseconds since 1970.
    sent: i64,
    received: i64,
    bytes: Vec<u8>,
    vary: Vary,
}

impl HttpClient {
    pub(super) fn new(settings: HttpSettings) -> Self { HttpClient { settings, client: OnceLock::new() } }

    fn client(&self) -> Result<reqwest::Client, LoadError> {
        let build = || {
            let s = &self.settings;
            let mut b = reqwest::Client::builder()
                .user_agent(concat!("ruwel/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(s.connect_timeout)
                .read_timeout(s.read_timeout)
                // `send` follows them, to drop private headers.
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(Arc::new(SharedDns(Arc::new(Dns { settings: s.dns.clone(), resolver: Mutex::default() }))));
            b = match &s.proxy {
                Proxy::Environment => b,
                Proxy::None => b.no_proxy(),
                Proxy::Url { url, bypass } => b.proxy(reqwest::Proxy::all(url).map_err(error)?.no_proxy(reqwest::NoProxy::from_string(bypass))),
            };
            for pem in &s.certificates {
                b = b.tls_certs_merge([reqwest::Certificate::from_pem(pem).map_err(error)?]);
            }
            b.build().map_err(error)
        };
        self.client.get_or_init(build).clone()
    }

    /// Sends `options`' request to `url` with `request_headers` on the runtime, and waits for it on
    /// this thread.
    fn fetch(&self, url: &str, options: &Options, request_headers: &HttpHeaders) -> Result<Response, LoadError> {
        let client = self.client()?;
        let method = Method::from_bytes(options.method.as_bytes()).map_err(|_| LoadError::Fetch(format!("{:?} is no HTTP method", options.method)))?;
        let url = Url::parse(url).map_err(|e| LoadError::Fetch(format!("the URL is not valid: {e}")))?;
        let mut headers = HeaderMap::new();
        for (name, value) in request_headers.iter() {
            let valid = HeaderName::from_bytes(name.as_bytes()).ok().zip(HeaderValue::from_str(value).ok());
            let (key, mut value) = valid.ok_or_else(|| LoadError::Fetch(format!("the header {name:?} is not valid")))?;
            value.set_sensitive(options.private_headers.iter().any(|p| p.eq_ignore_ascii_case(name)));
            headers.append(key, value);
        }
        let body = options.body.as_ref().map(|b| b.to_vec());
        let private = options.private_headers.clone();
        let (total, max_bytes) = (self.settings.total_timeout, self.settings.max_response_bytes);
        let late = move || LoadError::Fetch(format!("no answer within {total:?}"));
        let clock = self.settings.clock.clone();
        let work = async move { tokio::time::timeout(total, send(client, method, url, headers, private, body, max_bytes, clock)).await.unwrap_or_else(|_| Err(late())) };
        let (result_tx, result_rx) = mpsc::channel();
        let stop = Arc::new(tokio::sync::Notify::new());
        let cancel = stop.clone();
        options.cancel.on_cancel(move || cancel.notify_one());
        let stopped = stop.clone();
        runtime()?.spawn(async move {
            let result = tokio::select! {
                result = work => result,
                () = stopped.notified() => Err(LoadError::Cancelled),
            };
            let _ = result_tx.send(result);
        });
        // The total limit holds here too: a call that blocks a runtime thread also holds that
        // thread's timers. Something did so for 5.9 s on the CI machine; macOS's certificate check,
        // which can ask the network, is the suspect.
        match result_rx.recv_timeout(total) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                stop.notify_one();
                Err(late())
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(LoadError::Fetch("the HTTP client stopped".into())),
        }
    }
}

/// The threads that every loader's requests run on. There are two, so that a request that blocks
/// one leaves the others' timers going: see the total limit in [`HttpClient::fetch`].
pub(super) fn runtime() -> Result<&'static tokio::runtime::Handle, LoadError> {
    static RUNTIME: OnceLock<std::io::Result<tokio::runtime::Runtime>> = OnceLock::new();
    let start = || tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("ruwel http").enable_all().build();
    RUNTIME.get_or_init(start).as_ref().map(|r| r.handle()).map_err(|e| LoadError::Fetch(format!("no thread for the HTTP client: {e}")))
}

/// Sends a request and follows its redirects. A redirect to another origin (scheme, host or port)
/// drops the private headers. `reqwest`'s own redirects drop only the standard ones.
#[allow(clippy::too_many_arguments)]
async fn send(
    client: reqwest::Client, mut method: Method, url: Url, headers: HeaderMap, private: Vec<String>, mut body: Option<Vec<u8>>, max_bytes: u64,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
) -> Result<Response, LoadError> {
    // `build` turns a user and password in the URL into an `Authorization` header.
    let first = client.request(Method::GET, url).headers(headers).build().map_err(error)?;
    let (mut url, mut headers) = (first.url().clone(), first.headers().clone());
    // What every response on the way varies on: a redirect can choose the image by a header.
    let mut vary = String::new();
    for _ in 0..=MAX_REDIRECTS {
        let mut request = reqwest::Request::new(method.clone(), url.clone());
        *request.headers_mut() = headers.clone();
        *request.body_mut() = body.clone().map(Into::into);
        let sent = clock();
        let response = client.execute(request).await.map_err(error)?;
        vary += &joined(&response, header::VARY);
        vary += ",";
        let status = response.status();
        let location = response.headers().get(header::LOCATION).and_then(|l| l.to_str().ok());
        let redirect = matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308);
        let (true, Some(location)) = (redirect, location) else { return read(response, Vary::parse(&vary), max_bytes, sent, clock()).await };
        let next = url.join(location).map_err(|e| LoadError::Fetch(format!("a redirect to a URL that is not valid: {e}")))?;
        if !is_http(next.as_str()) {
            return Err(LoadError::Fetch(format!("a redirect to a {}: URL", next.scheme())));
        }
        if next.origin() != url.origin() {
            for name in private.iter().map(String::as_str).chain(super::request::DEFAULT_PRIVATE_HEADERS) {
                headers.remove(name);
            }
        }
        // As browsers do: a POST becomes a GET, except on 307 and 308.
        if status == StatusCode::SEE_OTHER && method != Method::HEAD || method == Method::POST && matches!(status.as_u16(), 301 | 302) {
            method = Method::GET;
            body = None;
            for name in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::CONTENT_ENCODING] {
                headers.remove(name);
            }
        }
        url = next;
    }
    Err(LoadError::Fetch(format!("more than {MAX_REDIRECTS} redirects")))
}

/// The values of a response's header, with commas.
fn joined(response: &reqwest::Response, name: HeaderName) -> String { response.headers().get_all(name).iter().filter_map(|v| v.to_str().ok()).collect::<Vec<_>>().join(",") }

/// Reads a response's body, up to `max_bytes`. A 304 answers a request that validates a stored
/// response, as Coil's `NetworkFetcher.executeNetworkRequest` lets it through.
async fn read(mut response: reqwest::Response, vary: Vary, max_bytes: u64, sent: i64, received: i64) -> Result<Response, LoadError> {
    let status = response.status().as_u16();
    if !response.status().is_success() && status != NOT_MODIFIED {
        return Err(LoadError::HttpStatus(status));
    }
    let too_large = || LoadError::Fetch(format!("the response is larger than {max_bytes} bytes"));
    if response.content_length().is_some_and(|n| n > max_bytes) {
        return Err(too_large());
    }
    let headers = HttpHeaders::from(response.headers());
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(error)? {
        if (bytes.len() + chunk.len()) as u64 > max_bytes {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Response { status, headers, sent, received, bytes, vary })
}

/// `e` and its causes, without the URL: it can hold a password.
fn error(e: reqwest::Error) -> LoadError {
    let e = e.without_url();
    let mut message = e.to_string();
    let mut source = e.source();
    while let Some(s) = source {
        message += &format!(": {s}");
        source = s.source();
    }
    LoadError::Fetch(message)
}

/// DNS through hickory, whose lookups stop when they are dropped.
struct Dns {
    settings: DnsSettings,
    resolver: Mutex<Option<(Instant, Arc<TokioResolver>)>>,
}

impl Dns {
    fn resolver(&self) -> Result<Arc<TokioResolver>, Box<dyn Error + Send + Sync>> {
        let mut resolver = self.resolver.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((made, resolver)) = &*resolver
            && made.elapsed() < DNS_SETTINGS_LIFE
        {
            return Ok(resolver.clone());
        }
        let builder = match self.settings.name_server {
            None => TokioResolver::builder_tokio()?,
            Some(address) => {
                use hickory_resolver::config::{NameServerConfig, ResolverConfig};
                let mut server = NameServerConfig::udp(address.ip());
                server.connections[0].port = address.port();
                TokioResolver::builder_with_config(ResolverConfig::from_parts(None, vec![], vec![server]), Default::default())
            }
        };
        let new = Arc::new(builder.build()?);
        *resolver = Some((Instant::now(), new.clone()));
        Ok(new)
    }

    /// Asks hickory first. A name that the name servers do not know goes to the system's lookup,
    /// which also knows `.local` names and the names of a VPN. A name server that does not answer
    /// does not: the system would wait for it too.
    async fn lookup(&self, host: String) -> Result<Vec<SocketAddr>, Box<dyn Error + Send + Sync>> {
        // Without the system's name servers there is only the system's lookup.
        if let Ok(resolver) = self.resolver() {
            match resolver.lookup_ip(host.as_str()).await {
                Ok(ips) => return Ok(ips.iter().map(|ip| SocketAddr::new(ip, 0)).collect()),
                Err(e) if !e.is_no_records_found() => return Err(e.into()),
                Err(_) => {}
            }
        }
        let permit = SYSTEM_LOOKUPS.acquire().await?;
        let system = self.settings.system;
        let lookup = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            system(&host)
        });
        Ok(lookup.await??)
    }
}

/// [`Dns`], as `reqwest` calls it.
struct SharedDns(Arc<Dns>);

impl reqwest::dns::Resolve for SharedDns {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let dns = self.0.clone();
        Box::pin(async move { Ok(Box::new(dns.lookup(name.as_str().to_owned()).await?.into_iter()) as reqwest::dns::Addrs) })
    }
}

/// Coil's `NetworkFetcher.getMimeType`: the URL's extension wins over a missing or `text/plain`
/// content type.
pub(super) fn mime_type(url: &str, content_type: Option<&str>) -> Option<String> {
    let guess = match content_type {
        None => mime_type_from_url(url),
        Some(t) if t.starts_with("text/plain") => mime_type_from_url(url),
        Some(_) => None,
    };
    guess.or_else(|| content_type.map(|t| t.split(';').next().unwrap_or(t).trim())).map(str::to_owned)
}

const NOT_MODIFIED: u16 = 304;

/// Loads `http(s)` URLs from the network, with the loader's [`HttpSettings`], and through its disk
/// cache if it has one. Coil's `NetworkFetcher`. A response from the disk has the data source
/// [`DataSource::Disk`], and one from the network, also a 304 that validates a stored one,
/// [`DataSource::Network`]. A status other than 2xx or 304 fails with [`LoadError::HttpStatus`].
pub struct HttpFetcherFactory;

impl FetcherFactory for HttpFetcherFactory {
    fn create(&self, data: &ImageData, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let fetcher = HttpFetcher { url: url.clone(), options: options.clone(), client: loader.http(), disk: loader.disk_cache().cloned() };
        is_http(url).then(|| Box::new(fetcher) as Box<dyn Fetcher>)
    }
}

/// Loads one `http(s)` URL.
pub struct HttpFetcher {
    url: String,
    options: Options,
    client: Arc<HttpClient>,
    disk: Option<DiskStore>,
}

/// The key of a response in the disk cache (#625): the request's disk cache key or else the URL,
/// the partition, and the identity of the request's own fetcher. `None` for a request that the disk
/// cache does not keep: one with another method than `GET` or with a body, unless it has its own
/// disk cache key, and one with its own fetcher that declares no identity.
pub(super) fn disk_key(url: &str, options: &Options) -> Option<String> {
    let plain = options.method.eq_ignore_ascii_case("GET") && options.body.is_none();
    let mut key = options.disk_cache_key.clone().or_else(|| plain.then(|| url.to_owned()))?;
    if let Some(partition) = &options.partition {
        key += "\0partition=";
        key += partition;
    }
    if let Some(identity) = &options.own_fetcher {
        key += "\0fetcher=";
        key += identity.as_deref()?;
    }
    Some(key)
}

/// Stores `body` and `metadata` under `key`.
fn store(disk: &DiskStore, key: &str, body: &[u8], metadata: &HttpMetadata) -> std::io::Result<()> {
    let mut editor = disk.edit(key)?;
    editor.write_all(body)?;
    editor.commit(&metadata.encode())
}

impl HttpFetcher {
    fn result(&self, body: Vec<u8>, content_type: Option<&str>, data_source: DataSource, vary: Vary) -> Option<FetchResult> {
        let mime_type = mime_type(&self.url, content_type);
        Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(body.into()), mime_type, data_source, vary }))
    }
}

/// A response that varies on the headers of both `a` and `b`.
fn joined_vary(a: Vary, b: Vary) -> Vary {
    match (a, b) {
        (Vary::Any, _) | (_, Vary::Any) => Vary::Any,
        (Vary::None, other) | (other, Vary::None) => other,
        (Vary::Headers(mut a), Vary::Headers(b)) => {
            a.extend(b.into_iter().filter(|name| !a.contains(name)).collect::<Vec<_>>());
            Vary::Headers(a)
        }
    }
}

/// The `Vary` that a stored response's hashes stand for.
fn stored_vary(metadata: &HttpMetadata) -> Vary { if metadata.vary.is_empty() { Vary::None } else { Vary::Headers(metadata.vary.0.keys().cloned().collect()) } }

impl Fetcher for HttpFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let o = &self.options;
        let (disk_read, disk_write, network_read) = (o.disk_cache_policy.read_enabled(), o.disk_cache_policy.write_enabled(), o.network_cache_policy.read_enabled());
        let policy = self.client.settings.cache_policy;
        let disk = self.disk.as_ref().zip(disk_key(&self.url, o));
        let headers = o.headers.iter().fold(HttpHeaders::new(), |h, (name, value)| h.add(name, value.as_str()));
        let mut request = request_headers(headers, disk_read, disk_write, network_read);
        // The stored response, if the request may read it and it answers the request's `Vary`.
        let mut stored = None;
        if let Some((cache, key)) = disk.as_ref().filter(|_| disk_read)
            && let Ok(Some(mut snapshot)) = cache.get(key)
            && let Ok(body) = snapshot.body()
        {
            // An entry with no metadata was written by hand. Coil always uses it.
            if snapshot.metadata().is_empty() {
                return Ok(self.result(body, None, DataSource::Disk, Vary::None));
            }
            if let Some(metadata) = HttpMetadata::decode(snapshot.metadata()).filter(|m| m.vary.matches_headers(&o.headers)) {
                match policy.read(&metadata, &request, (self.client.settings.clock)()) {
                    CacheRead::Stored => return Ok(self.result(body, metadata.headers.get("content-type"), DataSource::Disk, stored_vary(&metadata))),
                    CacheRead::Fetch(validating) => request = validating,
                }
                stored = Some((metadata, body));
            }
        }
        if !network_read {
            return Err(LoadError::NetworkDisabled);
        }
        let response = self.client.fetch(&self.url, o, &request)?;
        let mut vary = response.vary.clone();
        let mut metadata = HttpMetadata { status: response.status, request_millis: response.sent, response_millis: response.received, headers: response.headers, vary: VaryHashes::default() };
        let mut body = response.bytes;
        if response.status == NOT_MODIFIED {
            let Some((old, old_body)) = &stored else { return Err(LoadError::HttpStatus(NOT_MODIFIED)) };
            body.clone_from(old_body);
            // A 304 may vary on more headers than the stored response: the entry varies on both.
            vary = joined_vary(stored_vary(old), vary);
        }
        if let Vary::Headers(names) = &vary {
            metadata.vary = VaryHashes::of_headers(&o.headers, names);
        }
        if let Some((cache, key)) = disk.as_ref().filter(|_| disk_write && vary != Vary::Any) {
            // A response that cannot be stored still loads, as in Coil.
            match policy.write(stored.as_ref().map(|(m, _)| m), &request, &metadata) {
                CacheWrite::Nothing => {}
                CacheWrite::Response => {
                    let _ = store(cache, key, &body, &metadata);
                }
                CacheWrite::Metadata(merged) => {
                    let _ = store(cache, key, &body, &merged);
                    metadata = merged;
                }
            }
        }
        let content_type = metadata.headers.get("content-type").or_else(|| stored.as_ref()?.0.headers.get("content-type"));
        Ok(self.result(body, content_type, DataSource::Network, vary))
    }
    fn name(&self) -> &'static str { "HttpFetcher" }
}
