//! The disk cache under the network fetcher (#633), through a loader with no memory cache, so every
//! request reaches the disk. First the cases of Coil 3.2.0's `CacheControlCacheStrategyTest` under
//! their names there, run against a local server, then Ruwel's own.
use super::*;
use std::collections::VecDeque;
use std::sync::atomic::AtomicI64;

/// Friday, November 8, 2024 8:00:00 AM UTC, as in Coil's tests.
const NOW: i64 = 1_731_052_800_000;
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// The server's replies, in order: a status, header lines and a body.
type Script = Arc<Mutex<VecDeque<(&'static str, String, Vec<u8>)>>>;

/// A server that answers each request with the next reply of its script, a loader with a disk
/// cache and no memory cache, unless the test asks for one, and a clock.
struct Rig {
    server: Server,
    script: Script,
    now: Arc<AtomicI64>,
    disk: DiskStore,
    loader: ImageLoader,
    events: Arc<Recorder>,
}

impl Rig {
    fn new(policy: HttpCachePolicy) -> Rig { Rig::with(policy, |c| c) }

    fn with(policy: HttpCachePolicy, components: impl FnOnce(ComponentRegistry) -> ComponentRegistry) -> Rig { Rig::build(policy, components, false) }

    /// A rig whose loader has a memory cache too.
    fn with_memory_cache() -> Rig { Rig::build(HttpCachePolicy::Default, |c| c, true) }

    fn build(policy: HttpCachePolicy, components: impl FnOnce(ComponentRegistry) -> ComponentRegistry, memory_cache: bool) -> Rig {
        let script: Script = Arc::default();
        let next = script.clone();
        let server = Server::new(move |_, io| {
            let (status, headers, body) = next.lock().unwrap().pop_front().expect("a reply in the script");
            respond(io, status, &headers, &body);
        });
        let now = Arc::new(AtomicI64::new(NOW));
        let clock = now.clone();
        let mut settings = http().cache_policy(policy);
        settings.clock = Arc::new(move || clock.load(SeqCst));
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ruwel-http-disk-{}-{}", std::process::id(), NEXT.fetch_add(1, SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        let disk = DiskStore::open(dir, 1 << 30).unwrap();
        let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
        let events = Arc::new(Recorder::default());
        let builder = ImageLoader::builder().components(components(ComponentRegistry::new().add_decoder_factory(decoder)));
        let builder = if memory_cache { builder } else { builder.no_memory_cache() };
        let loader = builder.http(settings).disk_cache(disk.clone()).event_listener(events.clone()).build();
        Rig { server, script, now, disk, loader, events }
    }

    /// Adds a reply: a status, header lines such as `("ETag", "x")`, and a PNG of `colour`.
    fn reply(&self, status: &'static str, headers: &[(&str, &str)], colour: Option<[u8; 3]>) {
        let lines = headers.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect::<String>() + "content-type: image/png\r\n";
        self.script.lock().unwrap().push_back((status, lines, colour.map(png).unwrap_or_default()));
    }

    fn url(&self) -> String { self.server.url("/image.png") }

    /// Loads the image: its data source and colour.
    fn load(&self, request: ImageRequest) -> (DataSource, [u8; 3]) {
        let result = send(&self.loader, request).unwrap();
        (result.data_source, colour(&result))
    }
    fn get(&self) -> (DataSource, [u8; 3]) { self.load(ImageRequest::new(self.url())) }

    /// The stored response for `key`.
    fn stored(&self, key: &str) -> Option<HttpMetadata> { HttpMetadata::decode(self.disk.get(key).unwrap()?.metadata()) }

    /// How many requests reached the server.
    fn requests(&self) -> Vec<Received> { self.server.received.lock().unwrap().clone() }
}

fn network(colour: [u8; 3]) -> (DataSource, [u8; 3]) { (DataSource::Network, colour) }
fn disk(colour: [u8; 3]) -> (DataSource, [u8; 3]) { (DataSource::Disk, colour) }

// --- Coil 3.2.0's CacheControlCacheStrategyTest -----------------------------------------------

#[test]
fn empty_metadata_is_always_returned() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    let mut editor = rig.disk.edit(&rig.url()).unwrap();
    editor.write_all(&png(RED)).unwrap();
    editor.commit(b"").unwrap();
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.requests().len(), 0);
}

#[test]
fn no_store_is_never_cached_or_returned() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    for _ in 0..2 {
        rig.reply("200 OK", &[("Cache-Control", "no-store")], Some(RED));
        assert_eq!(rig.get(), network(RED));
    }
    assert_eq!(rig.requests().len(), 2);
    assert!(rig.disk.is_empty());
}

#[test]
fn etag_is_verified_304() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    let headers = [("Cache-Control", "no-cache"), ("ETag", "fake_etag")];
    rig.reply("200 OK", &headers, Some(RED));
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.stored(&rig.url()).unwrap().headers.get("etag"), Some("fake_etag"));
    // No body: it comes from the disk.
    rig.reply("304 Not Modified", &headers, None);
    assert_eq!(rig.get(), network(RED));
    let requests = rig.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].header("if-none-match"), Some("fake_etag"));
}

#[test]
fn etag_is_verified_different() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "no-cache"), ("ETag", "first_etag")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.stored(&rig.url()).unwrap().headers.get("etag"), Some("first_etag"));
    rig.reply("200 OK", &[("Cache-Control", "no-cache"), ("ETag", "second_etag")], Some(BLUE));
    assert_eq!(rig.get(), network(BLUE));
    assert_eq!(rig.requests()[1].header("if-none-match"), Some("first_etag"));
    assert_eq!(rig.stored(&rig.url()).unwrap().headers.get("etag"), Some("second_etag"));
    // The new body is stored too.
    rig.reply("304 Not Modified", &[], None);
    assert_eq!(rig.get(), network(BLUE));
}

/// Coil's issue 1256.
#[test]
fn http_not_modified_response_combines_headers_with_cached_response() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "no-cache"), ("Cache-Header", "none"), ("ETag", "fake_etag")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.reply("304 Not Modified", &[("Response-Header", "none")], None);
    assert_eq!(rig.get(), network(RED));
    let stored = rig.stored(&rig.url()).unwrap();
    for (name, value) in [("cache-control", "no-cache"), ("cache-header", "none"), ("etag", "fake_etag"), ("response-header", "none")] {
        assert_eq!(stored.headers.get(name), Some(value), "{name}");
    }
}

/// Coil's issue 1838: a stored header that is not ASCII.
#[test]
fn http_not_modified_response_combines_headers_with_cached_response_with_non_ascii_cached_headers() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    let disposition = "inline; filename=\"alimentación.webp\"";
    rig.reply("200 OK", &[("Cache-Control", "no-cache"), ("ETag", "fake_etag"), ("Content-Disposition", disposition)], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.reply("304 Not Modified", &[("Response-Header", "none")], None);
    assert_eq!(rig.get(), network(RED));
    let stored = rig.stored(&rig.url()).unwrap();
    assert_eq!(stored.headers.get("response-header"), Some("none"));
    assert!(stored.headers.get("content-disposition").is_some());
}

#[test]
fn unexpired_max_age_is_returned_from_cache() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.requests().len(), 1);
}

#[test]
fn expired_max_age_is_not_returned_from_cache() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.now.fetch_add(65_000, SeqCst);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60")], Some(BLUE));
    assert_eq!(rig.get(), network(BLUE));
    assert_eq!(rig.requests().len(), 2);
}

#[test]
fn expired_header_is_not_returned_from_cache() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.now.store(1_723_436_400_000, SeqCst);
    let headers = [("Cache-Control", "public"), ("Expires", "Fri, 9 Aug 2024 12:00:00 GMT")];
    rig.reply("200 OK", &headers, Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.reply("200 OK", &headers, Some(BLUE));
    assert_eq!(rig.get(), network(BLUE));
    assert_eq!(rig.requests().len(), 2);
}

#[test]
fn expired0_is_not_returned_from_cache() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.now.store(1_723_436_400_000, SeqCst);
    let headers = [("Cache-Control", "public"), ("Expires", "0")];
    rig.reply("200 OK", &headers, Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.reply("200 OK", &headers, Some(BLUE));
    assert_eq!(rig.get(), network(BLUE));
    assert_eq!(rig.requests().len(), 2);
}

#[test]
fn unexpired_header_is_returned_from_cache() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.now.store(1_623_436_400_000, SeqCst);
    rig.reply("200 OK", &[("Cache-Control", "public"), ("Expires", "Fri, 9 Aug 2024 12:00:00 GMT")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.requests().len(), 1);
}

/// Coil's issue 2935: a `Last-Modified` that does not parse does not stop a fresh response.
#[test]
fn headers_are_parsed_lazily() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.now.store(1_744_290_920_000, SeqCst);
    let headers = [("Cache-Control", "max-age=2592000, s-maxage=2592000, public"), ("Date", "Thu, 10 Apr 2025 13:15:20 GMT"), ("Last-Modified", "Thu, 1 Jan 2000 00:00:00 GMT")];
    rig.reply("200 OK", &headers, Some(RED));
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.get(), disk(RED));
}

// --- The default policy -----------------------------------------------------------------------

/// `CacheStrategy.DEFAULT` uses a stored response whatever its headers say.
#[test]
fn the_default_policy_always_uses_the_stored_response() {
    let rig = Rig::new(HttpCachePolicy::Default);
    rig.reply("200 OK", &[("Cache-Control", "no-store, max-age=0"), ("Expires", "0")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.now.fetch_add(86_400_000, SeqCst);
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.requests().len(), 1);
}

/// With the network off, a stored response still loads, and nothing else does.
#[test]
fn a_stored_response_loads_without_the_network() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    // Stale, but `only-if-cached, max-stale` takes it, as in Coil.
    rig.now.fetch_add(3_600_000, SeqCst);
    let offline = ImageRequest::new(rig.url()).network_cache_policy(CachePolicy::Disabled);
    assert_eq!(rig.load(offline), disk(RED));
    let other = ImageRequest::new(rig.server.url("/other.png")).network_cache_policy(CachePolicy::Disabled);
    assert!(matches!(send(&rig.loader, other), Err(LoadError::NetworkDisabled)));
    assert_eq!(rig.requests().len(), 1);
}

/// The disk policy: a request that may not read the disk asks the server, and one that may not
/// write it leaves the disk as it was.
#[test]
fn the_disk_policy_limits_reads_and_writes() {
    let rig = Rig::new(HttpCachePolicy::Default);
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).disk_cache_policy(CachePolicy::ReadOnly)), network(RED));
    assert!(rig.disk.is_empty());
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.get(), network(BLUE));
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).disk_cache_policy(CachePolicy::WriteOnly)), network(RED));
    assert_eq!(rig.requests()[2].header("cache-control"), Some("no-cache"));
    assert_eq!(rig.get(), disk(RED));
}

// --- Statuses ---------------------------------------------------------------------------------

/// Coil 3.2.0 fails a status that is not 2xx or 304 before the strategy sees it, so nothing is
/// stored, and a stored response stays.
#[test]
fn a_status_that_is_not_2xx_is_never_stored() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    for status in ["404 Not Found", "500 Internal Server Error", "301 Moved Permanently"] {
        rig.reply(status, &[("Cache-Control", "max-age=60")], Some(RED));
        assert!(send(&rig.loader, ImageRequest::new(rig.url())).is_err(), "{status}");
    }
    assert!(rig.disk.is_empty());
    rig.reply("200 OK", &[("Cache-Control", "no-cache"), ("ETag", "e")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.reply("503 Service Unavailable", &[], None);
    assert!(matches!(send(&rig.loader, ImageRequest::new(rig.url())), Err(LoadError::HttpStatus(503))));
    rig.reply("304 Not Modified", &[], None);
    assert_eq!(rig.get(), network(RED));
}

/// A 304 that answers a validation loads the stored body, from the network as Coil reports it.
#[test]
fn a_validated_response_reports_the_network() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60"), ("Last-Modified", "Fri, 8 Nov 2024 07:00:00 GMT")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    rig.now.fetch_add(65_000, SeqCst);
    rig.reply("304 Not Modified", &[("Cache-Control", "max-age=60")], None);
    assert_eq!(rig.get(), network(RED));
    assert_eq!(rig.requests()[1].header("if-modified-since"), Some("Fri, 8 Nov 2024 07:00:00 GMT"));
    // The 304 made it fresh again.
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.requests().len(), 2);
}

// --- Keys -------------------------------------------------------------------------------------

/// A stored response answers only a request with the same values of the headers it varies on.
#[test]
fn a_stored_response_answers_only_its_varied_headers() {
    let rig = Rig::new(HttpCachePolicy::Default);
    let request = |language: &str| ImageRequest::new(rig.url()).header("Accept-Language", language);
    rig.reply("200 OK", &[("Vary", "Accept-Language")], Some(RED));
    assert_eq!(rig.load(request("it")), network(RED));
    assert_eq!(rig.load(request("it")), disk(RED));
    rig.reply("200 OK", &[("Vary", "Accept-Language")], Some(BLUE));
    assert_eq!(rig.load(request("x-secret-language")), network(BLUE));
    let stored = rig.stored(&rig.url()).unwrap();
    assert!(!stored.vary.is_empty());
    assert!(!String::from_utf8_lossy(&stored.encode()).contains("x-secret-language"), "a hash, never the value");
    // `Vary: *` is never stored.
    rig.reply("200 OK", &[("Vary", "*")], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.server.url("/any.png"))), network(RED));
    assert!(rig.stored(&rig.server.url("/any.png")).is_none());
}

/// A 304 that adds a `Vary` header: the entry it updates answers only the request's value of it.
#[test]
fn a_304_that_adds_a_vary_header_keys_the_entry_by_it() {
    let rig = Rig::new(HttpCachePolicy::CacheControl);
    let request = |language: &str| ImageRequest::new(rig.url()).header("Accept-Language", language);
    rig.reply("200 OK", &[("Cache-Control", "max-age=60"), ("ETag", "\"red\"")], Some(RED));
    assert_eq!(rig.load(request("it")), network(RED));
    rig.now.fetch_add(65_000, SeqCst);
    rig.reply("304 Not Modified", &[("Cache-Control", "max-age=60"), ("Vary", "Accept-Language")], None);
    assert_eq!(rig.load(request("it")), network(RED));
    assert_eq!(rig.load(request("it")), disk(RED));
    rig.reply("200 OK", &[("Vary", "Accept-Language")], Some(BLUE));
    assert_eq!(rig.load(request("en")), network(BLUE), "another language asks the server");
    assert_eq!(rig.requests().len(), 3);
    // A 304 with `Vary: *` is not stored: the next load asks the server again.
    rig.now.fetch_add(65_000, SeqCst);
    rig.reply("304 Not Modified", &[("Cache-Control", "max-age=60"), ("Vary", "*")], None);
    assert_eq!(rig.load(request("en")), network(BLUE));
    rig.reply("304 Not Modified", &[("Cache-Control", "max-age=60")], None);
    assert_eq!(rig.load(request("en")), network(BLUE));
    assert_eq!(rig.requests().len(), 5);
}

/// Two users of one URL: each private header gets its own partition, so its own entry.
#[test]
fn two_users_of_one_url_never_share_a_stored_response() {
    let rig = Rig::new(HttpCachePolicy::Default);
    let user = |token: &str| ImageRequest::new(rig.url()).header("Authorization", token);
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(user("alice")), network(RED));
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.load(user("bob")), network(BLUE));
    assert_eq!(rig.load(user("alice")), disk(RED));
    assert_eq!(rig.load(user("bob")), disk(BLUE));
    assert_eq!(rig.disk.len(), 2);
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.get(), network(RED), "no user, no partition");
}

/// The app's key and the partition are separate parts of an entry's key, whatever text they have.
#[test]
fn a_disk_cache_key_and_a_partition_are_separate_parts() {
    let rig = Rig::new(HttpCachePolicy::Default);
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).disk_cache_key("avatar").partition("alice")), network(RED));
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).disk_cache_key("avatar\0partition-v2=app:5:alice")), network(BLUE));
}

/// The disk keeps a response's headers but for its cookies, which nothing reads from there.
#[test]
fn a_responses_cookies_are_not_stored() {
    let rig = Rig::new(HttpCachePolicy::Default);
    rig.reply("200 OK", &[("Set-Cookie", "session=1"), ("ETag", "v1")], Some(RED));
    assert_eq!(rig.get(), network(RED));
    let stored = rig.stored(&rig.url()).expect("stored");
    assert_eq!((stored.headers.get("set-cookie"), stored.headers.get("etag")), (None, Some("v1")));
}

/// A request with another method or a body has no disk entry, unless it gives its own key.
#[test]
fn only_a_plain_get_is_stored_without_its_own_key() {
    let rig = Rig::new(HttpCachePolicy::Default);
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).method("POST").body(b"q".to_vec())), network(RED));
    assert!(rig.disk.is_empty());
    rig.reply("200 OK", &[], Some(BLUE));
    let keyed = || ImageRequest::new(rig.url()).method("POST").body(b"q".to_vec()).disk_cache_key("search q");
    assert_eq!(rig.load(keyed()), network(BLUE));
    assert_eq!(rig.load(keyed()), disk(BLUE));
}

/// A request's own fetcher that picks its bytes by an option of its own.
struct Variant(&'static str);

impl FetcherFactory for Variant {
    fn create(&self, data: &ImageData, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        HttpFetcherFactory.create(data, &options.clone().with_header("X-Variant", self.0), loader)
    }
    fn identity(&self) -> Option<String> { Some(format!("variant={}", self.0)) }
}

/// Two requests for one URL whose own fetchers select different bytes, with the disk warm: each
/// gets its own bytes, because the key holds the fetcher's identity.
#[test]
fn fetchers_that_select_different_bytes_keep_their_own_entries() {
    let rig = Rig::new(HttpCachePolicy::Default);
    let request = |variant: &'static str| ImageRequest::new(rig.url()).fetcher_factory(Arc::new(Variant(variant)));
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(request("small")), network(RED));
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.load(request("large")), network(BLUE));
    assert_eq!(rig.load(request("small")), disk(RED));
    assert_eq!(rig.load(request("large")), disk(BLUE));
    assert_eq!(rig.requests().iter().map(|r| r.header("x-variant").unwrap().to_owned()).collect::<Vec<_>>(), ["small", "large"]);
}

/// A fetcher of the app that sends every request as Bob.
struct AsBob;
impl FetcherFactory for AsBob {
    fn create(&self, data: &ImageData, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        HttpFetcherFactory.create(data, &options.clone().with_header("Authorization", "bob"), loader)
    }
}

/// What a fetcher loads as another user never answers the request it ran for: Alice's memory cache
/// does not get Bob's image, and the disk keeps it as Bob's.
#[test]
fn a_fetcher_that_changes_the_user_fills_only_that_users_cache() {
    let rig = Rig::build(HttpCachePolicy::Default, |c| c.add_fetcher_factory(AsBob), true);
    let user = |name: &str| ImageRequest::new(rig.url()).header("Authorization", name);
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.load(user("alice")), network(BLUE));
    assert_eq!(rig.requests()[0].header("authorization"), Some("bob"));
    assert_eq!(rig.load(user("alice")), disk(BLUE), "not from Alice's memory cache");

    let plain = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))))));
    let plain = plain.disk_cache(rig.disk.clone()).no_memory_cache().build();
    assert_eq!(send(&plain, user("bob")).unwrap().data_source, DataSource::Disk, "Bob's entry");
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(colour(&send(&plain, user("alice")).unwrap()), RED, "no entry for Alice");
}

/// An entry of a build from before [`Partition`] had parts, whose app named a partition as the
/// parts are written now, does not answer today's request.
#[test]
fn an_old_entry_never_answers_a_partition_of_today() {
    let rig = Rig::new(HttpCachePolicy::Default);
    let mut editor = rig.disk.edit(&format!("{}\0partition=app:3:bob", rig.url())).unwrap();
    editor.write_all(&png(RED)).unwrap();
    editor.commit(&[]).unwrap();
    rig.reply("200 OK", &[], Some(BLUE));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).partition("bob")), network(BLUE));
}

// --- Preloading to the disk (#636) -------------------------------------------------------------

/// A view after a disk preload loads from the disk. The preload leaves the memory cache empty.
#[test]
fn a_view_after_a_disk_preload_is_a_disk_result() {
    let rig = Rig::with_memory_cache();
    rig.reply("200 OK", &[], Some(RED));
    rig.loader.preload_to_disk(ImageRequest::new(rig.url())).wait();
    assert_eq!(rig.disk.len(), 1);
    assert_eq!(rig.loader.memory_cache().unwrap().size(), 0, "the preload fills no memory");
    assert_eq!(rig.get(), disk(RED));
    assert_eq!(rig.get(), (DataSource::MemoryCache, RED));
    assert_eq!(rig.requests().len(), 1);
}

/// A disk preload does not read the memory cache: with the image in memory and the disk empty, it
/// still fetches into the disk.
#[test]
fn a_disk_preload_fetches_into_the_disk_with_the_image_in_memory() {
    let rig = Rig::with_memory_cache();
    rig.reply("200 OK", &[], Some(RED));
    assert_eq!(rig.load(ImageRequest::new(rig.url()).disk_cache_policy(CachePolicy::Disabled)), network(RED));
    assert!(rig.disk.is_empty());
    rig.reply("200 OK", &[], Some(RED));
    rig.loader.preload_to_disk(ImageRequest::new(rig.url())).wait();
    assert_eq!(rig.requests().len(), 2);
    assert_eq!(rig.disk.len(), 1);
}

/// A disk preload fetches, then skips the decode: its only decoder is the blackhole one, which
/// reads nothing, as with Coil's recipe, whose listener sees `decodeStart(BlackholeDecoder)` too.
#[test]
fn a_disk_preload_starts_no_decode_of_the_image() {
    let rig = Rig::with_memory_cache();
    rig.reply("200 OK", &[], Some(RED));
    rig.loader.preload_to_disk(ImageRequest::new(rig.url())).wait();
    let events = rig.events.take();
    let decodes: Vec<&String> = events.iter().filter(|e| e.starts_with("decode")).collect();
    assert_eq!(decodes, ["decodeStart(BlackholeDecoder)", "decodeEnd(BlackholeDecoder, result)"], "{events:?}");
    assert!(events.contains(&"fetchEnd(HttpFetcher, result)".to_string()), "{events:?}");
    assert!(events.contains(&"onSuccess(Network)".to_string()), "{events:?}");
}

/// Swaps red and blue.
struct SwapRedBlue;
impl Transformation for SwapRedBlue {
    fn cache_key(&self) -> String { "swap-red-blue".into() }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        for p in input.rgba.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        input
    }
}

/// A disk preload of a request with transformations succeeds: it drops them, since it decodes
/// nothing to transform, and the disk key does not depend on them. The view that makes the
/// request then transforms the image it loads from the disk.
#[test]
fn a_disk_preload_with_transformations_succeeds() {
    let rig = Rig::with_memory_cache();
    let request = || ImageRequest::new(rig.url()).transformations([Arc::new(SwapRedBlue) as Arc<dyn Transformation>]);
    rig.reply("200 OK", &[], Some(RED));
    rig.loader.preload_to_disk(request()).wait();
    let events = rig.events.take();
    assert!(events.contains(&"onSuccess(Network)".to_string()), "{events:?}");
    assert!(!events.iter().any(|e| e.starts_with("onError") || e.starts_with("transform")), "{events:?}");
    assert_eq!(rig.load(request()), disk(BLUE));
    assert_eq!(rig.requests().len(), 1);
}
