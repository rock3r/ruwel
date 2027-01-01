//! Behaviour tests for the image pipeline (#626). The dispatcher's tests (#645) are in
//! `dispatch_tests.rs`.
//!
//! Each test records the events a request fires and compares them with the order Coil 3.2.0 gives.
//! Coil's sources are cited at tag 3.2.0 (commit ddc32e4f), under
//! `coil-core/src/commonMain/kotlin/coil3/`:
//!
//! - `RealImageLoader.kt:107-110`: null data fails before any start event.
//! - `RealImageLoader.kt:120-124`: the target's start, then `onStart`, then the request listener.
//! - `RealImageLoader.kt:126-130`: `resolveSizeStart` and `resolveSizeEnd`.
//! - `RealImageLoader.kt:132-143`: the interceptor chain, with `EngineInterceptor` last
//!   (`RealImageLoader.kt:54-60`).
//! - `RealImageLoader.kt:145-149`, `175-206`: the target's result, then `onSuccess` or `onError`,
//!   then the request listener.
//! - `intercept/EngineInterceptor.kt:60-63`: `mapStart` and `mapEnd`.
//! - `memory/MemoryCacheService.kt:40-48`: `keyStart` and `keyEnd`, skipped for a request's own key.
//! - `intercept/EngineInterceptor.kt:65-72`: a memory cache hit returns without fetching.
//! - `intercept/EngineInterceptor.kt:118-123`: a request's own factories go first.
//! - `intercept/EngineInterceptor.kt:161-182`: `fetchStart`, then `fetchEnd` with a null result for
//!   a fetcher that declines, then the next factory. `fetchEnd` does not fire when `fetch` throws.
//! - `intercept/EngineInterceptor.kt:133-140`: an `ImageFetchResult` skips the decoders.
//! - `intercept/EngineInterceptor.kt:196-210`: the same loop for decoders.
//! - `ComponentRegistry.kt:86-92`: a factory that declines (`create` returns null) fires nothing.
use super::*;
use rune::{Image, ImageCache};

#[path = "async_image_tests.rs"]
mod async_image_tests;
#[path = "dispatch_tests.rs"]
mod dispatch;
#[path = "occurrences_tests.rs"]
mod occurrences;
#[path = "sizing_tests.rs"]
mod sizing_tests;
#[path = "memory_tests.rs"]
mod memory;
#[path = "disk_tests.rs"]
mod disk;
#[path = "fetch_tests.rs"]
mod fetch;
#[path = "flight_tests.rs"]
mod flight;
#[path = "http_tests.rs"]
mod http;
#[path = "source_tests.rs"]
mod source;
#[path = "transform_tests.rs"]
mod transform;
#[path = "crossfade_tests.rs"]
mod crossfade_tests;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// `load_into`, then waits until the request ended, so that a test reads the slot after it.
fn load(loader: &ImageLoader, slot: &ImageSlot, request: ImageRequest) -> LoadStart {
    let start = loader.load_into(slot, request);
    if let Some(handle) = start.handle() {
        handle.wait();
    }
    start
}

/// Lets this process open more files. macOS allows 256 by default, and the tests that run at the same
/// time open more: each has its own server, connections and disk store. Call it before opening any.
fn allow_many_open_files() {
    #[cfg(unix)]
    {
        use rustix::process::{Resource, getrlimit, setrlimit};
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let mut limit = getrlimit(Resource::Nofile);
            let wanted = limit.maximum.map_or(4096, |most| most.min(4096));
            if limit.current.is_some_and(|now| now < wanted) {
                limit.current = Some(wanted);
                setrlimit(Resource::Nofile, limit).expect("the limit of open files goes up to the hard limit");
            }
        });
    }
}

/// A tiny image. Each colour is a different image.
fn image(colour: u8) -> Image {
    let cache = ImageCache::new(Arc::new(|| {}));
    cache.rgba(1, 1, vec![colour, colour, colour, 255])
}

/// Records events as short strings, in order.
#[derive(Default)]
struct Recorder(Mutex<Vec<String>>);

impl Recorder {
    fn push(&self, event: impl Into<String>) { self.0.lock().unwrap().push(event.into()); }
    fn take(&self) -> Vec<String> { std::mem::take(&mut *self.0.lock().unwrap()) }
}

impl EventListener for Recorder {
    fn on_start(&self, _: &ImageRequest) { self.push("onStart"); }
    fn resolve_size_start(&self, _: &ImageRequest, _: &SizeSpec) { self.push("resolveSizeStart"); }
    fn resolve_size_end(&self, _: &ImageRequest, _: Size) { self.push("resolveSizeEnd"); }
    fn map_start(&self, _: &ImageRequest, _: &ImageData) { self.push("mapStart"); }
    fn map_end(&self, _: &ImageRequest, _: &ImageData) { self.push("mapEnd"); }
    fn key_start(&self, _: &ImageRequest, _: &ImageData) { self.push("keyStart"); }
    fn key_end(&self, _: &ImageRequest, _: Option<&str>) { self.push("keyEnd"); }
    fn fetch_start(&self, _: &ImageRequest, f: &dyn Fetcher, _: &Options) { self.push(format!("fetchStart({})", short(f.name()))); }
    fn fetch_end(&self, _: &ImageRequest, f: &dyn Fetcher, _: &Options, r: Option<&FetchResult>) {
        self.push(format!("fetchEnd({}, {})", short(f.name()), if r.is_some() { "result" } else { "null" }));
    }
    fn decode_start(&self, _: &ImageRequest, d: &dyn Decoder, _: &Options) { self.push(format!("decodeStart({})", short(d.name()))); }
    fn decode_end(&self, _: &ImageRequest, d: &dyn Decoder, _: &Options, r: Option<&DecodeResult>) {
        self.push(format!("decodeEnd({}, {})", short(d.name()), if r.is_some() { "result" } else { "null" }));
    }
    fn transform_start(&self, _: &ImageRequest) { self.push("transformStart"); }
    fn transform_end(&self, _: &ImageRequest, _: &Image) { self.push("transformEnd"); }
    fn on_success(&self, _: &ImageRequest, r: &SuccessResult) { self.push(format!("onSuccess({:?})", r.data_source)); }
    fn on_error(&self, _: &ImageRequest, r: &ErrorResult) { self.push(format!("onError({:?})", r.error)); }
    fn on_cancel(&self, _: &ImageRequest) { self.push("onCancel"); }
}

/// The request listener writes into the same recorder, with a prefix.
struct RequestEvents(Arc<Recorder>);
impl RequestListener for RequestEvents {
    fn on_start(&self, _: &ImageRequest) { self.0.push("request.onStart"); }
    fn on_success(&self, _: &ImageRequest, _: &SuccessResult) { self.0.push("request.onSuccess"); }
    fn on_error(&self, _: &ImageRequest, _: &ErrorResult) { self.0.push("request.onError"); }
    fn on_cancel(&self, _: &ImageRequest) { self.0.push("request.onCancel"); }
}

/// The last part of a type name: `a::b::BytesFetcher` is `BytesFetcher`.
fn short(name: &str) -> &str { name.rsplit("::").next().unwrap_or(name) }

/// The bench's memory cache: Ruwel's own, with the default limit.
type MapCache = RealMemoryCache;

/// Keys URLs by the URL.
struct UrlKeyer;
impl Keyer for UrlKeyer {
    fn key(&self, data: &ImageData, _: &Options) -> Option<String> {
        match data {
            ImageData::Url(u) => Some(u.clone()),
            _ => None,
        }
    }
}

/// Fetches any URL as fixed bytes, and counts its fetches. `fail` makes it fail.
#[derive(Clone)]
struct BytesFetcherFactory {
    fetches: Arc<AtomicUsize>,
    fail: bool,
}
struct BytesFetcher {
    fetches: Arc<AtomicUsize>,
    fail: bool,
}
impl FetcherFactory for BytesFetcherFactory {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        matches!(data, ImageData::Url(_)).then(|| Box::new(BytesFetcher { fetches: self.fetches.clone(), fail: self.fail }) as Box<dyn Fetcher>)
    }
}
impl Fetcher for BytesFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            return Err(LoadError::Fetch("404".into()));
        }
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(vec![1, 2, 3].into()), mime_type: None, data_source: DataSource::Network, vary: Vary::None })))
    }
}

/// Decodes anything into one image.
struct PixelDecoderFactory(Image);
struct PixelDecoder(Image);
impl DecoderFactory for PixelDecoderFactory {
    fn create(&self, _: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> { Some(Box::new(PixelDecoder(self.0.clone()))) }
}
impl Decoder for PixelDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> { Ok(Some(DecodeResult::new(self.0.clone(), false))) }
}

/// A test bench: a loader with a URL keyer, a counting fetcher, a decoder, a memory cache and a
/// recorder.
struct Bench {
    events: Arc<Recorder>,
    fetches: Arc<AtomicUsize>,
    cache: Arc<MapCache>,
    image: Image,
}

impl Bench {
    fn new() -> Self {
        Bench { events: Arc::default(), fetches: Arc::default(), cache: Arc::default(), image: image(10) }
    }

    fn components(&self, fail: bool) -> ComponentRegistry {
        ComponentRegistry::new()
            .add_keyer(UrlKeyer)
            .add_fetcher_factory(BytesFetcherFactory { fetches: self.fetches.clone(), fail })
            .add_decoder_factory(PixelDecoderFactory(self.image.clone()))
    }

    fn builder(&self, components: ComponentRegistry) -> ImageLoaderBuilder {
        ImageLoader::builder().components(components).memory_cache(self.cache.clone()).event_listener(self.events.clone())
    }

    fn loader(&self) -> ImageLoader { self.builder(self.components(false)).build() }

    fn request(&self, url: &str) -> ImageRequest { ImageRequest::new(url).listener(Arc::new(RequestEvents(self.events.clone()))) }
}

/// Coil's order on a memory cache miss: start, size, map, key, fetch, decode, success. The
/// request listener follows each `EventListener` call of the same name.
const MISS: &[&str] = &[
    "onStart",
    "request.onStart",
    "resolveSizeStart",
    "resolveSizeEnd",
    "mapStart",
    "mapEnd",
    "keyStart",
    "keyEnd",
    "fetchStart(BytesFetcher)",
    "fetchEnd(BytesFetcher, result)",
    "decodeStart(PixelDecoder)",
    "decodeEnd(PixelDecoder, result)",
    "onSuccess(Network)",
    "request.onSuccess",
];

#[test]
fn a_miss_fires_coils_events_in_order_and_writes_the_memory_cache() {
    let bench = Bench::new();
    let result = bench.loader().execute(bench.request("https://example.com/a.png"));
    assert_eq!(bench.events.take(), MISS);
    let ImageResult::Success(success) = result else { panic!("expected success") };
    assert_eq!(success.image.id(), bench.image.id());
    assert_eq!(success.memory_cache_key, Some(MemoryCacheKey::new("https://example.com/a.png")));
    assert!(bench.cache.get(&MemoryCacheKey::new("https://example.com/a.png")).is_some());
}

/// Coil's order on a memory cache hit: map and key, then success, with no fetch or decode
/// (`EngineInterceptor.kt:65-72`).
#[test]
fn a_hit_fires_coils_events_in_order_and_fetches_nothing() {
    let bench = Bench::new();
    let loader = bench.loader();
    loader.execute(bench.request("https://example.com/a.png"));
    bench.events.take();
    let result = loader.execute(bench.request("https://example.com/a.png"));
    assert_eq!(
        bench.events.take(),
        ["onStart", "request.onStart", "resolveSizeStart", "resolveSizeEnd", "mapStart", "mapEnd", "keyStart", "keyEnd", "onSuccess(MemoryCache)", "request.onSuccess"]
    );
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 1);
    let ImageResult::Success(success) = result else { panic!("expected success") };
    assert_eq!(success.data_source, DataSource::MemoryCache);
    assert_eq!(success.image.id(), bench.image.id());
}

/// A fetcher that throws fires `fetchStart` but no `fetchEnd`, then the error events
/// (`EngineInterceptor.kt:168-171`, `96-101`; `RealImageLoader.kt:192-206`).
#[test]
fn an_error_fires_coils_events_in_order() {
    let bench = Bench::new();
    let loader = bench.builder(bench.components(true)).build();
    let result = loader.execute(bench.request("https://example.com/missing.png"));
    assert_eq!(
        bench.events.take(),
        [
            "onStart",
            "request.onStart",
            "resolveSizeStart",
            "resolveSizeEnd",
            "mapStart",
            "mapEnd",
            "keyStart",
            "keyEnd",
            "fetchStart(BytesFetcher)",
            "onError(Fetch(\"404\"))",
            "request.onError",
        ]
    );
    assert_eq!(result.error(), Some(&LoadError::Fetch("404".into())));
    assert!(bench.cache.keys().is_empty(), "an error writes nothing to the memory cache");
}

/// Null data fails before the start events (`RealImageLoader.kt:107-110`).
#[test]
fn null_data_fails_before_any_start_event() {
    let bench = Bench::new();
    let result = bench.loader().execute(ImageRequest::null().listener(Arc::new(RequestEvents(bench.events.clone()))));
    assert_eq!(bench.events.take(), ["onError(NullData)", "request.onError"]);
    assert_eq!(result.error(), Some(&LoadError::NullData));
}

/// A request's own memory cache key skips the keyers and their events
/// (`MemoryCacheService.kt:40-43`).
#[test]
fn a_requests_own_memory_cache_key_fires_no_key_events() {
    let bench = Bench::new();
    let result = bench.loader().execute(bench.request("https://example.com/a.png").memory_cache_key("mine").memory_cache_key_extra("v", "2"));
    let events = bench.events.take();
    assert!(!events.iter().any(|e| e.starts_with("key")), "{events:?}");
    let ImageResult::Success(success) = result else { panic!("expected success") };
    let key = success.memory_cache_key.expect("stored");
    assert_eq!((key.key.as_str(), key.extras.get("v").map(String::as_str)), ("mine", Some("2")));
}

/// A factory that never makes a fetcher.
struct DecliningFactory(Arc<AtomicUsize>);
impl FetcherFactory for DecliningFactory {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        None
    }
}

/// A factory whose fetcher declines when it runs.
struct LateDecliningFactory;
struct LateDecliner;
impl FetcherFactory for LateDecliningFactory {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(LateDecliner)) }
}
impl Fetcher for LateDecliner {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> { Ok(None) }
}

/// A factory that declines fires no events, and the next factory tries
/// (`ComponentRegistry.kt:86-92`).
#[test]
fn a_factory_that_declines_is_skipped_without_events() {
    let bench = Bench::new();
    let asked = Arc::new(AtomicUsize::new(0));
    let components = ComponentRegistry::new()
        .add_fetcher_factory(DecliningFactory(asked.clone()))
        .add_fetcher_factory(BytesFetcherFactory { fetches: bench.fetches.clone(), fail: false })
        .add_decoder_factory(PixelDecoderFactory(bench.image.clone()));
    let result = bench.builder(components).build().execute(ImageRequest::new("https://example.com/a.png"));
    assert!(result.image().is_some());
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    let fetches: Vec<_> = bench.events.take().into_iter().filter(|e| e.starts_with("fetch")).collect();
    assert_eq!(fetches, ["fetchStart(BytesFetcher)", "fetchEnd(BytesFetcher, result)"]);
}

/// A fetcher that declines when it runs fires `fetchStart` and `fetchEnd` with no result, and the
/// next factory's fetcher runs (`EngineInterceptor.kt:161-182`).
#[test]
fn a_fetcher_that_declines_when_run_passes_to_the_next_factory() {
    let bench = Bench::new();
    let components = ComponentRegistry::new()
        .add_fetcher_factory(LateDecliningFactory)
        .add_fetcher_factory(BytesFetcherFactory { fetches: bench.fetches.clone(), fail: false })
        .add_decoder_factory(PixelDecoderFactory(bench.image.clone()));
    let result = bench.builder(components).build().execute(ImageRequest::new("https://example.com/a.png"));
    assert!(result.image().is_some());
    let fetches: Vec<_> = bench.events.take().into_iter().filter(|e| e.starts_with("fetch")).collect();
    assert_eq!(fetches, ["fetchStart(LateDecliner)", "fetchEnd(LateDecliner, null)", "fetchStart(BytesFetcher)", "fetchEnd(BytesFetcher, result)"]);
}

/// When every fetcher declines, the request fails as Coil's `checkNotNull` does
/// (`EngineInterceptor.kt:163-164`).
#[test]
fn no_fetcher_that_returns_a_result_is_an_error() {
    let bench = Bench::new();
    let components = ComponentRegistry::new().add_fetcher_factory(LateDecliningFactory);
    let result = bench.builder(components).build().execute(ImageRequest::new("app:a.png"));
    assert!(matches!(result.error(), Some(LoadError::NoFetcher(_))), "{result:?}");
}

/// A decoder that declines when it runs passes to the next decoder factory
/// (`EngineInterceptor.kt:196-210`).
#[test]
fn a_decoder_that_declines_when_run_passes_to_the_next_factory() {
    struct LateDecliningDecoders;
    struct DecliningDecoder;
    impl DecoderFactory for LateDecliningDecoders {
        fn create(&self, _: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> { Some(Box::new(DecliningDecoder)) }
    }
    impl Decoder for DecliningDecoder {
        fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> { Ok(None) }
    }
    let bench = Bench::new();
    let components = ComponentRegistry::new()
        .add_fetcher_factory(BytesFetcherFactory { fetches: bench.fetches.clone(), fail: false })
        .add_decoder_factory(LateDecliningDecoders)
        .add_decoder_factory(PixelDecoderFactory(bench.image.clone()));
    let result = bench.builder(components).build().execute(ImageRequest::new("https://example.com/a.png"));
    assert!(result.image().is_some());
    let decodes: Vec<_> = bench.events.take().into_iter().filter(|e| e.starts_with("decode")).collect();
    assert_eq!(decodes, ["decodeStart(DecliningDecoder)", "decodeEnd(DecliningDecoder, null)", "decodeStart(PixelDecoder)", "decodeEnd(PixelDecoder, result)"]);
}

/// A fetcher that returns an already decoded image.
struct DecodedFactory(Image);
struct DecodedFetcher(Image);
impl FetcherFactory for DecodedFactory {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(DecodedFetcher(self.0.clone()))) }
    fn identity(&self) -> Option<String> { Some("decoded".into()) }
}
impl Fetcher for DecodedFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        Ok(Some(FetchResult::Image { image: self.0.clone(), is_sampled: false, data_source: DataSource::Memory }))
    }
}

/// A request's own fetcher factory goes before the loader's (`EngineInterceptor.kt:118-123`).
#[test]
fn a_requests_own_fetcher_factory_goes_first() {
    let bench = Bench::new();
    let own = image(20);
    let result = bench.loader().execute(ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(DecodedFactory(own.clone()))));
    assert_eq!(result.image().map(Image::id), Some(own.id()));
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 0, "the loader's fetcher never ran");
    let fetches: Vec<_> = bench.events.take().into_iter().filter(|e| e.starts_with("fetch")).collect();
    assert_eq!(fetches, ["fetchStart(DecodedFetcher)", "fetchEnd(DecodedFetcher, result)"]);
}

/// A request's own decoder factory goes before the loader's.
#[test]
fn a_requests_own_decoder_factory_goes_first() {
    let bench = Bench::new();
    let own = image(30);
    let result = bench.loader().execute(ImageRequest::new("https://example.com/a.png").decoder_factory(Arc::new(PixelDecoderFactory(own.clone()))));
    assert_eq!(result.image().map(Image::id), Some(own.id()));
}

/// A fetcher that returns a decoded image skips the decoders: no decode events
/// (`EngineInterceptor.kt:133-140`).
#[test]
fn a_fetcher_that_returns_a_decoded_image_fires_no_decode_event() {
    let bench = Bench::new();
    let decoded = image(40);
    let components = ComponentRegistry::new().add_keyer(UrlKeyer).add_fetcher_factory(DecodedFactory(decoded.clone())).add_decoder_factory(PixelDecoderFactory(bench.image.clone()));
    let result = bench.builder(components).build().execute(ImageRequest::new("https://example.com/a.png"));
    assert_eq!(
        bench.events.take(),
        [
            "onStart",
            "resolveSizeStart",
            "resolveSizeEnd",
            "mapStart",
            "mapEnd",
            "keyStart",
            "keyEnd",
            "fetchStart(DecodedFetcher)",
            "fetchEnd(DecodedFetcher, result)",
            "onSuccess(Memory)",
        ]
    );
    assert_eq!(result.image().map(Image::id), Some(decoded.id()));
}

/// Answers every request with its own image, without calling `proceed`.
struct Answering(Image, Arc<Recorder>);
impl Interceptor for Answering {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult {
        self.1.push("intercept");
        ImageResult::Success(SuccessResult {
            image: self.0.clone(),
            request: chain.request().clone(),
            data_source: DataSource::Memory,
            memory_cache_key: None,
            disk_cache_key: None,
            is_sampled: false,
            is_placeholder_cached: false,
            source_size: None,
            is_still_frame: false,
            cache_hold: None,
        })
    }
}

/// An interceptor that answers without loading: no map, key, fetch or decode
/// (`RealImageLoader.kt:132-143`).
#[test]
fn an_interceptor_can_answer_without_loading() {
    let bench = Bench::new();
    let answer = image(50);
    let loader = bench.builder(bench.components(false)).interceptor(Answering(answer.clone(), bench.events.clone())).build();
    let result = loader.execute(ImageRequest::new("https://example.com/a.png"));
    assert_eq!(bench.events.take(), ["onStart", "resolveSizeStart", "resolveSizeEnd", "intercept", "onSuccess(Memory)"]);
    assert_eq!(result.image().map(Image::id), Some(answer.id()));
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 0);
}

/// Records what the rest of the chain returned, around `proceed`.
struct Around(Arc<Recorder>);
impl Interceptor for Around {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult {
        self.0.push("intercept.before");
        let result = chain.proceed();
        let source = match &result {
            ImageResult::Success(s) => format!("{:?}", s.data_source),
            ImageResult::Error(_) => "error".into(),
        };
        self.0.push(format!("intercept.after({source})"));
        result
    }
}

/// Interceptors wrap the engine, so they see memory cache hits too (`RealImageLoader.kt:54-60`,
/// `EngineInterceptor.kt:65-72`).
#[test]
fn interceptors_wrap_the_engine_and_see_memory_cache_hits() {
    let bench = Bench::new();
    let loader = bench.builder(bench.components(false)).interceptor(Around(bench.events.clone())).build();
    loader.execute(ImageRequest::new("https://example.com/a.png"));
    let first = bench.events.take();
    assert_eq!(first[3], "intercept.before");
    assert_eq!(first[4], "mapStart");
    assert_eq!(first[first.len() - 2], "intercept.after(Network)");
    loader.execute(ImageRequest::new("https://example.com/a.png"));
    assert_eq!(
        bench.events.take(),
        ["onStart", "resolveSizeStart", "resolveSizeEnd", "intercept.before", "mapStart", "mapEnd", "keyStart", "keyEnd", "intercept.after(MemoryCache)", "onSuccess(MemoryCache)"]
    );
}

/// Rewrites URLs before the engine runs.
struct Rewrite;
impl Interceptor for Rewrite {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult {
        let request = chain.request().clone().with_data("https://example.com/b.png");
        chain.with_request(request).proceed()
    }
}

/// An interceptor's changed request is what the engine keys and caches.
#[test]
fn an_interceptor_can_change_the_request() {
    let bench = Bench::new();
    let loader = bench.builder(bench.components(false)).interceptor(Rewrite).build();
    let result = loader.execute(ImageRequest::new("https://example.com/a.png"));
    let ImageResult::Success(success) = result else { panic!("expected success") };
    assert_eq!(success.memory_cache_key, Some(MemoryCacheKey::new("https://example.com/b.png")));
}

/// Maps resource names to URLs.
struct ResourceMapper;
impl Mapper for ResourceMapper {
    fn map(&self, data: &ImageData, _: &Options) -> Option<ImageData> {
        match data {
            ImageData::Resource(name) => Some(ImageData::Url(format!("res://{name}"))),
            _ => None,
        }
    }
}

/// The engine maps before it keys, so the key is the mapped data's (`EngineInterceptor.kt:60-67`).
#[test]
fn mappers_run_before_keyers() {
    let bench = Bench::new();
    let loader = bench.builder(bench.components(false).add_mapper(ResourceMapper)).build();
    let result = loader.execute(ImageRequest::new(ImageData::Resource("cat".into())));
    let ImageResult::Success(success) = result else { panic!("expected success") };
    assert_eq!(success.memory_cache_key, Some(MemoryCacheKey::new("res://cat")));
}

/// #637: a list of widths loads the narrowest source at least as wide as the size, as Rune's
/// `url_set` picks, or the widest when none is wide enough or the width is undefined. The list is
/// sorted by width, and of equal widths the first comes first. A wider size later loads the wider
/// source, not the narrow one in the memory cache. An empty list fails with its own error.
#[test]
fn a_list_of_widths_loads_the_narrowest_source_wide_enough() {
    let bench = Bench::new();
    let loader = bench.loader();
    let widths: Arc<[(u32, String)]> =
        [(400, "w400"), (100, "w100-first"), (250, "w250"), (100, "w100-second")].map(|(w, u)| (w, format!("https://example.com/{u}.png"))).into();
    let load = |width: Dimension| {
        let size = SizeSpec::Fixed(Size { width, height: Dimension::Pixels(50) });
        match loader.execute(ImageRequest::new(ImageData::Widths(widths.clone())).size(size)) {
            ImageResult::Success(s) => s.memory_cache_key.map(|k| k.key.rsplit('/').next().unwrap_or_default().to_owned()),
            ImageResult::Error(e) => panic!("{:?}", e.error),
        }
    };
    assert_eq!(load(Dimension::Pixels(100)).as_deref(), Some("w100-first.png"));
    assert_eq!(load(Dimension::Pixels(250)).as_deref(), Some("w250.png"), "a wider size loads the wider source");
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 2, "the memory cache does not serve the narrow source");
    assert_eq!(load(Dimension::Pixels(101)).as_deref(), Some("w250.png"));
    assert_eq!(load(Dimension::Pixels(900)).as_deref(), Some("w400.png"));
    assert_eq!(load(Dimension::Undefined).as_deref(), Some("w400.png"));

    let empty = loader.execute(ImageRequest::new(ImageData::Widths(Arc::from([]))));
    assert_eq!(empty.error(), Some(&LoadError::NoWidths));
}

/// The memory cache policy decides reads and writes (`MemoryCacheService.kt:70`, `203-208`).
#[test]
fn the_memory_cache_policy_turns_reads_and_writes_off() {
    let bench = Bench::new();
    let loader = bench.loader();
    loader.execute(ImageRequest::new("https://example.com/a.png").memory_cache_policy(CachePolicy::ReadOnly));
    assert!(bench.cache.keys().is_empty(), "a read-only policy writes nothing");
    loader.execute(ImageRequest::new("https://example.com/a.png"));
    let again = loader.execute(ImageRequest::new("https://example.com/a.png").memory_cache_policy(CachePolicy::WriteOnly));
    let ImageResult::Success(success) = again else { panic!("expected success") };
    assert_eq!(success.data_source, DataSource::Network, "a write-only policy reads nothing");
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 3);
}

/// A factory makes one listener for each request.
#[test]
fn the_listener_factory_makes_one_listener_for_each_request() {
    let bench = Bench::new();
    let made = Arc::new(AtomicUsize::new(0));
    let counter = made.clone();
    let events = bench.events.clone();
    let loader = bench
        .builder(bench.components(false))
        .event_listener_factory(move |_: &ImageRequest| {
            counter.fetch_add(1, Ordering::SeqCst);
            events.clone() as Arc<dyn EventListener>
        })
        .build();
    loader.execute(ImageRequest::new("https://example.com/a.png"));
    loader.execute(ImageRequest::null());
    assert_eq!(made.load(Ordering::SeqCst), 2);
}

/// A placeholder from the memory cache shows in the slot while the request loads, and the result
/// says it was cached.
#[test]
fn a_cached_placeholder_shows_while_loading() {
    struct WatchSlot(ImageSlot, Arc<Mutex<Option<ImageState>>>);
    impl EventListener for WatchSlot {
        fn fetch_start(&self, _: &ImageRequest, _: &dyn Fetcher, _: &Options) { *self.1.lock().unwrap() = Some(self.0.state()); }
    }
    let bench = Bench::new();
    let thumb = image(60);
    bench.cache.set(MemoryCacheKey::new("thumb"), Arc::new(MemoryCacheValue::new(thumb.clone()).sampled(true)));
    let slot = ImageSlot::new();
    let seen = Arc::new(Mutex::new(None));
    let loader = bench.builder(bench.components(false)).event_listener(Arc::new(WatchSlot(slot.clone(), seen.clone()))).build();
    load(&loader, &slot, ImageRequest::new("https://example.com/a.png").placeholder_memory_cache_key(MemoryCacheKey::new("thumb")));
    let Some(ImageState::Loading { placeholder: Some(p) }) = seen.lock().unwrap().clone() else { panic!("expected a loading state with the placeholder") };
    assert_eq!(p.id(), thumb.id());
    let ImageState::Success { image, .. } = slot.state() else { panic!("expected success") };
    assert_eq!(image.id(), bench.image.id());
}

/// An equal request starts nothing: no events, no fetch, the same generation and revision.
#[test]
fn an_equal_request_starts_nothing() {
    let bench = Bench::new();
    let loader = bench.loader();
    let slot = ImageSlot::new();
    let request = ImageRequest::new("https://example.com/a.png").size(SizeSpec::Fixed(Size::new(64, 64)));
    assert_eq!(load(&loader, &slot, request.clone()).generation(), Some(1));
    bench.events.take();
    let revision = slot.revision();

    // An equal request built again, with a new listener, which is not part of equality.
    let again = ImageRequest::new("https://example.com/a.png").size(SizeSpec::Fixed(Size::new(64, 64))).listener(Arc::new(RequestEvents(bench.events.clone())));
    assert_eq!(load(&loader, &slot, again), LoadStart::Unchanged);
    assert!(bench.events.take().is_empty());
    assert_eq!(bench.fetches.load(Ordering::SeqCst), 1);
    assert_eq!((slot.generation(), slot.revision()), (1, revision));
}

/// A different request gets a new generation and runs.
#[test]
fn a_different_request_gets_a_new_generation() {
    let bench = Bench::new();
    let loader = bench.loader();
    let slot = ImageSlot::new();
    load(&loader, &slot, ImageRequest::new("https://example.com/a.png"));
    for (n, request) in [
        ImageRequest::new("https://example.com/b.png"),
        ImageRequest::new("https://example.com/b.png").size(SizeSpec::Fixed(Size::new(32, 32))),
        ImageRequest::new("https://example.com/b.png").size(SizeSpec::Fixed(Size::new(32, 32))).scale(Scale::Fill),
        ImageRequest::new("https://example.com/b.png").size(SizeSpec::Fixed(Size::new(32, 32))).scale(Scale::Fill).memory_cache_key_extra("v", "2"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(load(&loader, &slot, request).generation(), Some(n as u64 + 2));
    }
    assert!(matches!(slot.state(), ImageState::Success { .. }));
}

/// Two requests with their own factories are equal when the factories declare the same identity,
/// and different when they do not.
#[test]
fn own_factories_compare_by_declared_identity_or_by_arc() {
    let a = ImageRequest::new("x").fetcher_factory(Arc::new(DecodedFactory(image(1))));
    let b = ImageRequest::new("x").fetcher_factory(Arc::new(DecodedFactory(image(2))));
    assert_eq!(a, b, "both declare the identity \"decoded\"");
    let shared: Arc<dyn FetcherFactory> = Arc::new(LateDecliningFactory);
    let c = ImageRequest::new("x").fetcher_factory(shared.clone());
    assert_eq!(c, ImageRequest::new("x").fetcher_factory(shared));
    assert_ne!(c, ImageRequest::new("x").fetcher_factory(Arc::new(LateDecliningFactory)), "no identity, another Arc");
    assert_ne!(c, ImageRequest::new("x"));
}

/// Extras and custom data take part in equality by value.
#[test]
fn extras_and_custom_data_compare_by_value() {
    const TINT: ExtraKey<u32> = ExtraKey::new("test.tint", || 0);
    assert_eq!(ImageRequest::new("x").extra(&TINT, 3), ImageRequest::new("x").extra(&TINT, 3));
    assert_ne!(ImageRequest::new("x").extra(&TINT, 3), ImageRequest::new("x").extra(&TINT, 4));
    assert_eq!(ImageRequest::new("x").extra(&TINT, 3).extras.get(&TINT), 3);
    assert_eq!(ImageRequest::new("x").extras.get(&TINT), 0, "the default");
    let custom = |n: u8| ImageRequest::new(ImageData::Custom(Arc::new(n)));
    assert_eq!(custom(1), custom(1));
    assert_ne!(custom(1), custom(2));
}

/// A result for an older generation is dropped.
#[test]
fn a_result_for_an_older_generation_is_dropped() {
    let slot = ImageSlot::new();
    let old = slot.begin(&ImageRequest::new("a")).unwrap();
    let new = slot.begin(&ImageRequest::new("b")).unwrap();
    let stale = ImageResult::Success(SuccessResult {
        image: image(70),
        request: ImageRequest::new("a"),
        data_source: DataSource::Network,
        memory_cache_key: None,
        disk_cache_key: None,
        is_sampled: false,
        is_placeholder_cached: false,
        source_size: None,
        is_still_frame: false,
        cache_hold: None,
    });
    let revision = slot.revision();
    assert!(!slot.start(old, None));
    assert!(!slot.finish(old, &stale));
    assert!(matches!(slot.state(), ImageState::Empty));
    assert_eq!(slot.revision(), revision);
    assert!(slot.finish(new, &stale));
    assert_eq!(slot.revision(), revision + 1);
}

/// The last good image survives a new request in the same partition and an error, and a request
/// in another partition clears it at once.
#[test]
fn a_partition_change_clears_the_last_good_image() {
    let bench = Bench::new();
    let loader = bench.loader();
    let slot = ImageSlot::new();
    load(&loader, &slot, ImageRequest::new("https://example.com/a.png").partition("alice"));
    assert!(slot.snapshot().last_good.is_some());

    let failing = bench.builder(bench.components(true)).build();
    load(&failing, &slot, ImageRequest::new("https://example.com/b.png").partition("alice"));
    let snapshot = slot.snapshot();
    assert!(matches!(snapshot.state, ImageState::Error { .. }));
    assert!(snapshot.last_good.is_some(), "same partition: the last good image stays");

    slot.begin(&ImageRequest::new("https://example.com/a.png").partition("bob"));
    let snapshot = slot.snapshot();
    assert_eq!(snapshot.partition, "bob".into());
    assert!(snapshot.last_good.is_none());
    assert!(matches!(snapshot.state, ImageState::Empty));
}

/// Gives each request the signed-in user's partition, as an app's interceptor can.
pub(super) struct SignedIn(pub(super) Arc<Mutex<&'static str>>);
impl Interceptor for SignedIn {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult {
        let request = chain.request().clone().partition(*self.0.lock().unwrap());
        chain.with_request(request).proceed()
    }
}

/// An interceptor chose the image's partition, and the slot cannot know which one the next request
/// gets: that request clears the image at once.
#[test]
fn a_slot_starts_empty_after_an_interceptors_partition() {
    let bench = Bench::new();
    let loader = bench.builder(bench.components(false)).interceptor(SignedIn(Arc::new(Mutex::new("alice")))).build();
    let slot = ImageSlot::new();
    load(&loader, &slot, ImageRequest::new("https://example.com/a.png"));
    assert_eq!(slot.snapshot().partition, "alice".into());

    slot.begin(&ImageRequest::new("https://example.com/b.png"));
    let snapshot = slot.snapshot();
    assert!(snapshot.last_good.is_none());
    assert!(matches!(snapshot.state, ImageState::Empty), "{:?}", snapshot.state);
}

/// Errors and `Debug` texts name the image and the headers, without the URL's query, user name and
/// password and without the headers' values.
#[test]
fn errors_and_debug_texts_shorten_urls_and_headers() {
    let url = "https://ann:pass-hidden@example.com/a.png?sig=url-hidden#frag-hidden";
    let request = ImageRequest::new(url).header("Authorization", "header-hidden").header("X-Plain", "plain-hidden").body(*b"body-hidden").memory_cache_key(url).disk_cache_key(url);
    let error = ImageLoader::builder().build().execute(ImageRequest::new(url.replace("https", "app"))).error().unwrap().to_string();
    let widths = ImageData::Widths(Arc::from([(100, url.to_string())]));
    let texts = [error, format!("{request:?}"), format!("{:?}", Options::new(&request, Size::new(1, 1))), format!("{:?}", MemoryCacheKey::new(url)), format!("{widths:?}")];
    for text in &texts {
        assert!(!text.contains("hidden") && !text.contains(&format!("{:?}", b"body-hidden")[1..20]), "{text}");
        assert!(text.contains("example.com/a.png"), "still says which image: {text}");
    }
    assert!(texts[2].contains("authorization"), "the headers' names stay: {}", texts[2]);
}

/// One partition's cached image never answers another partition's request, for the keyers' key and
/// for a request's own key. Coil has no partitions; #625 puts the partition in every memory cache
/// key ("Request identity and isolation").
#[test]
fn the_memory_cache_never_answers_across_partitions() {
    let bench = Bench::new();
    let loader = bench.loader();
    for own_key in [false, true] {
        let request = |partition: &str| {
            let r = ImageRequest::new("https://example.com/me.png").partition(partition);
            if own_key { r.memory_cache_key("me") } else { r }
        };
        let fetches = bench.fetches.load(Ordering::SeqCst);
        loader.execute(request("alice"));
        let ImageResult::Success(bob) = loader.execute(request("bob")) else { panic!("expected success") };
        assert_eq!(bob.data_source, DataSource::Network, "own key: {own_key}");
        assert_eq!(bench.fetches.load(Ordering::SeqCst), fetches + 2, "own key: {own_key}");
        assert_eq!(bob.memory_cache_key.map(|k| k.partition), Some("bob".into()));
        let ImageResult::Success(alice) = loader.execute(request("alice")) else { panic!("expected success") };
        assert_eq!(alice.data_source, DataSource::MemoryCache, "the same partition still hits; own key: {own_key}");
    }
}

/// A slot with a null request ends in an error without a loading state, as Coil skips the
/// target's start (`RealImageLoader.kt:107-122`).
#[test]
fn a_null_request_skips_the_loading_state() {
    let bench = Bench::new();
    let slot = ImageSlot::new();
    load(&bench.loader(), &slot, ImageRequest::null());
    assert!(matches!(slot.state(), ImageState::Error { error: LoadError::NullData }));
    assert_eq!(slot.revision(), 2, "begin, then the error; no loading state");
}

/// `try_snapshot` never waits for the lock.
#[test]
fn try_snapshot_does_not_wait() {
    let slot = ImageSlot::new();
    let guard = slot.0.record.lock().unwrap();
    assert!(slot.try_snapshot().is_none());
    drop(guard);
    assert!(slot.try_snapshot().is_some());
}
