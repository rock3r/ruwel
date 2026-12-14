//! Behaviour tests for merging equal requests (#629). A fetcher that waits until the test opens
//! its gate holds the requests in flight.
use super::super::*;
use super::{PixelDecoderFactory, Recorder, RequestEvents, image};
use rune::{Image, ImageCache};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// Long enough for what must not happen.
fn pause() { std::thread::sleep(Duration::from_millis(100)) }

/// What the fetcher does.
#[derive(Default)]
struct Gate {
    open: AtomicBool,
    fetches: AtomicUsize,
    /// Fetches that run now, and the most that ever did.
    now: AtomicUsize,
    most: AtomicUsize,
    /// Fetches that a cancel stopped.
    stopped: AtomicUsize,
    vary: Mutex<Vary>,
    fail: AtomicBool,
    panic: AtomicBool,
    /// The images it made.
    images: Mutex<Vec<Image>>,
}

#[derive(Clone)]
struct GateFetchers(Arc<Gate>, Option<&'static str>);
struct GateFetcher(Arc<Gate>, Options, bool);
impl FetcherFactory for GateFetchers {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let gated = matches!(data, ImageData::Url(url) if url.starts_with("gate:") || url.starts_with("http:")) || matches!(data, ImageData::Custom(_));
        gated.then(|| Box::new(GateFetcher(self.0.clone(), options.clone(), matches!(data, ImageData::Url(url) if url.starts_with("http://open.test")))) as Box<dyn Fetcher>)
    }
    fn identity(&self) -> Option<String> { self.1.map(str::to_owned) }
}
impl Fetcher for GateFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let gate = &self.0;
        gate.fetches.fetch_add(1, SeqCst);
        let now = gate.now.fetch_add(1, SeqCst) + 1;
        gate.most.fetch_max(now, SeqCst);
        let _ends = Ends(gate);
        while !gate.open.load(SeqCst) && !self.2 {
            if self.1.cancel.is_cancelled() {
                gate.stopped.fetch_add(1, SeqCst);
                return Err(LoadError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!gate.panic.swap(false, SeqCst), "the test asked for a panic");
        if gate.fail.load(SeqCst) {
            return Err(LoadError::Fetch("no".into()));
        }
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(vec![1].into()), mime_type: None, data_source: DataSource::Network, vary: gate.vary.lock().unwrap().clone() })))
    }
}

struct Ends<'a>(&'a Gate);
impl Drop for Ends<'_> {
    fn drop(&mut self) { self.0.now.fetch_sub(1, SeqCst); }
}

/// Decodes a new image each time.
#[derive(Clone)]
struct GateDecoders(Arc<Gate>);
struct GateDecoder(Arc<Gate>);
impl DecoderFactory for GateDecoders {
    fn create(&self, _: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> { Some(Box::new(GateDecoder(self.0.clone()))) }
}
impl Decoder for GateDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> {
        let mut images = self.0.images.lock().unwrap();
        let colour = images.len() as u8;
        images.push(image(colour));
        Ok(Some(DecodeResult::new(images.last().unwrap().clone(), false)))
    }
}

impl Gate {
    fn loader(self: &Arc<Self>) -> ImageLoader {
        let components = ComponentRegistry::new().add_fetcher_factory(GateFetchers(self.clone(), None)).add_decoder_factory(GateDecoders(self.clone()));
        ImageLoader::builder().components(components).build()
    }
    fn open(&self) { self.open.store(true, SeqCst) }
    fn fetches(&self) -> usize { self.fetches.load(SeqCst) }
}

fn a() -> ImageRequest { ImageRequest::new("gate:a") }

/// Loads each request into a slot of its own.
fn start(loader: &ImageLoader, requests: impl IntoIterator<Item = ImageRequest>) -> Vec<ImageSlot> {
    requests
        .into_iter()
        .map(|request| {
            let slot = ImageSlot::new();
            loader.load_into(&slot, request);
            slot
        })
        .collect()
}
/// Waits until the work in flight is for these numbers of requests.
fn in_flight(loader: &ImageLoader, want: &[usize]) { eventually(&format!("{want:?} in flight"), || loader.in_flight().iter().map(|f| f.requests).collect::<Vec<_>>() == want) }
fn wait(slots: &[ImageSlot]) { slots.iter().for_each(|slot| slot.request_handle().unwrap().wait()) }
fn loaded(slot: &ImageSlot) -> Image {
    match slot.state() {
        ImageState::Success { image, .. } => image,
        other => panic!("{other:?}"),
    }
}

/// The leader fires Coil's events. The other request fires them too, but for the fetch and the
/// decode, which it did not do.
#[test]
fn equal_requests_share_one_fetch_and_fire_their_own_events() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let recorders: [Arc<Recorder>; 2] = Default::default();
    let events: Arc<Events> = Arc::default();
    let loader = loader.new_builder().event_listener(events.clone()).build();
    let slots = start(&loader, recorders.iter().map(|r| a().listener(Arc::new(RequestEvents(r.clone())))));
    in_flight(&loader, &[2]);
    assert_eq!(loader.in_flight()[0].data, ImageData::Url("gate:a".into()));
    gate.open();
    wait(&slots);
    assert_eq!(gate.fetches(), 1);
    assert_eq!(loaded(&slots[0]).id(), loaded(&slots[1]).id());
    for slot in &slots {
        assert!(matches!(slot.state(), ImageState::Success { data_source: DataSource::Network, .. }));
    }
    for recorder in &recorders {
        assert_eq!(recorder.take(), ["request.onStart", "request.onSuccess"]);
    }
    let events = events.0.lock().unwrap();
    for (event, count) in [("onStart", 2), ("keyEnd", 2), ("fetchStart", 1), ("fetchEnd", 1), ("decodeStart", 1), ("decodeEnd", 1), ("onSuccess", 2)] {
        assert_eq!(events.iter().filter(|e| **e == event).count(), count, "{event}");
    }
    assert!(loader.in_flight().is_empty());
}

#[derive(Default)]
struct Events(Mutex<Vec<&'static str>>);
impl EventListener for Events {
    fn on_start(&self, _: &ImageRequest) { self.0.lock().unwrap().push("onStart") }
    fn key_end(&self, _: &ImageRequest, _: Option<&str>) { self.0.lock().unwrap().push("keyEnd") }
    fn fetch_start(&self, _: &ImageRequest, _: &dyn Fetcher, _: &Options) { self.0.lock().unwrap().push("fetchStart") }
    fn fetch_end(&self, _: &ImageRequest, _: &dyn Fetcher, _: &Options, _: Option<&FetchResult>) { self.0.lock().unwrap().push("fetchEnd") }
    fn decode_start(&self, _: &ImageRequest, _: &dyn Decoder, _: &Options) { self.0.lock().unwrap().push("decodeStart") }
    fn decode_end(&self, _: &ImageRequest, _: &dyn Decoder, _: &Options, _: Option<&DecodeResult>) { self.0.lock().unwrap().push("decodeEnd") }
    fn on_success(&self, _: &ImageRequest, _: &SuccessResult) { self.0.lock().unwrap().push("onSuccess") }
}

/// Requests that differ in an input that can change the result do not merge, and neither do
/// requests that are not safe or that no cache may keep.
#[test]
fn requests_merge_only_when_they_are_safe_and_equal() {
    const OPTION: ExtraKey<u32> = ExtraKey::new("test.option", || 0);
    let cases = |gate: &Arc<Gate>| {
        let fetcher = |id| Arc::new(GateFetchers(gate.clone(), id)) as Arc<dyn FetcherFactory>;
        let decoder: Arc<dyn DecoderFactory> = Arc::new(PixelDecoderFactory(image(9)));
        let own = fetcher(None);
        let sized = |side| a().size(SizeSpec::Fixed(Size::new(side, side)));
        let custom = || ImageRequest::new(ImageData::Custom(Arc::new(1u8)));
        let vary = |f: &dyn Fn(ImageRequest) -> ImageRequest| (a(), f(a()));
        let off = CachePolicy::Disabled;
        vec![
            ("equal", (a(), a()), true),
            ("listener", vary(&|r| r.listener(Arc::new(RequestEvents(Arc::default())))), true),
            ("placeholder", vary(&|r| r.placeholder_memory_cache_key(MemoryCacheKey::new("p"))), true),
            ("size from layout", (sized(8), a().size(SizeSpec::FromLayout(Size::new(8, 8)))), true),
            ("equal extras", (a().extra(&OPTION, 1), a().extra(&OPTION, 1)), true),
            ("equal fetchers", (a().fetcher_factory(fetcher(Some("f"))), a().fetcher_factory(fetcher(Some("f")))), true),
            ("own key", (a().fetcher_factory(own.clone()).memory_cache_key("k"), a().fetcher_factory(own.clone()).memory_cache_key("k")), true),
            ("data", vary(&|r| r.with_data("gate:b")), false),
            ("size", (sized(8), sized(9)), false),
            ("scale", vary(&|r| r.scale(Scale::Fill)), false),
            ("precision", vary(&|r| r.precision(Precision::Inexact)), false),
            ("animation", vary(&|r| r.animate(true)), false),
            ("extra", (a().extra(&OPTION, 1), a().extra(&OPTION, 2)), false),
            ("header", vary(&|r| r.header("accept", "image/png")), false),
            ("partition", vary(&|r| r.partition("b")), false),
            ("key", vary(&|r| r.memory_cache_key("k")), false),
            ("key extra", vary(&|r| r.memory_cache_key_extra("v", "2")), false),
            ("disk key", vary(&|r| r.disk_cache_key("k")), false),
            ("memory policy", vary(&|r| r.memory_cache_policy(CachePolicy::WriteOnly)), false),
            ("disk policy", vary(&|r| r.disk_cache_policy(off)), false),
            ("network policy", vary(&|r| r.network_cache_policy(CachePolicy::ReadOnly)), false),
            ("fetchers", (a().fetcher_factory(fetcher(Some("f"))), a().fetcher_factory(fetcher(Some("g")))), false),
            ("fetcher with no identity", (a().fetcher_factory(own.clone()), a().fetcher_factory(own.clone())), false),
            ("decoder with no identity", (a().decoder_factory(decoder.clone()), a().decoder_factory(decoder.clone())), false),
            ("POST", (a().method("POST"), a().method("POST")), false),
            ("POST with a key", (a().method("POST").memory_cache_key("k"), a().method("POST").memory_cache_key("k")), false),
            ("body", (a().body(vec![1]), a().body(vec![1])), false),
            ("no keyer", (custom(), custom()), false),
        ]
    };
    for i in 0..cases(&Arc::default()).len() {
        let gate: Arc<Gate> = Arc::default();
        let (what, (first, second), merges): (&str, _, bool) = cases(&gate).swap_remove(i);
        let loader = gate.loader();
        let mut slots = start(&loader, [first]);
        eventually(what, || gate.fetches() == 1);
        slots.extend(start(&loader, [second]));
        if merges {
            eventually(what, || loader.in_flight().first().is_some_and(|f| f.requests == 2));
        } else {
            eventually(what, || gate.fetches() == 2);
        }
        gate.open();
        wait(&slots);
        assert_eq!(gate.fetches(), if merges { 1 } else { 2 }, "{what}");
        slots.iter().for_each(|slot| drop(loaded(slot)));
    }
}

/// At the same time, and one after the other.
#[test]
fn two_users_share_nothing() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let user = |name: &str| a().header("Authorization", name);
    let slots = start(&loader, [user("ann"), user("bob")]);
    eventually("two fetches", || gate.fetches() == 2);
    gate.open();
    wait(&slots);
    assert_ne!(loaded(&slots[0]).id(), loaded(&slots[1]).id());
    let cy = start(&loader, [user("cy")]);
    wait(&cy);
    assert_eq!(gate.fetches(), 3);
    let ann = start(&loader, [user("ann")]);
    wait(&ann);
    assert_eq!(gate.fetches(), 3);
    assert_eq!(loaded(&ann[0]).id(), loaded(&slots[0]).id());
}

/// Whichever of the two it is, the other one gets the image of the same fetch.
#[test]
fn one_cancel_leaves_the_other_request() {
    for cancelled in 0..2 {
        let gate: Arc<Gate> = Arc::default();
        let loader = gate.loader();
        let recorder: Arc<Recorder> = Arc::default();
        let mut slots = start(&loader, [a().listener(Arc::new(RequestEvents(recorder.clone())))]);
        in_flight(&loader, &[1]);
        slots.extend(start(&loader, [a().listener(Arc::new(RequestEvents(recorder.clone())))]));
        in_flight(&loader, &[2]);
        slots[cancelled].cancel();
        assert!(matches!(slots[cancelled].state(), ImageState::Cancelled));
        in_flight(&loader, &[1]);
        // An equal request can still join.
        let third = start(&loader, [a()]);
        in_flight(&loader, &[2]);
        gate.open();
        wait(&slots);
        wait(&third);
        loaded(&slots[1 - cancelled]);
        loaded(&third[0]);
        assert!(matches!(slots[cancelled].state(), ImageState::Cancelled));
        assert_eq!((gate.fetches(), gate.stopped.load(SeqCst)), (1, 0));
        eventually("the cancel event", || recorder.0.lock().unwrap().iter().filter(|e| *e == "request.onCancel").count() == 1);
    }
}

#[test]
fn when_every_request_cancels_the_work_stops() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let slots = start(&loader, [a(), a(), a()]);
    in_flight(&loader, &[3]);
    slots.iter().for_each(ImageSlot::cancel);
    assert!(loader.in_flight().is_empty());
    eventually("the fetch to stop", || gate.stopped.load(SeqCst) == 1);
    // A request after that starts again.
    let again = start(&loader, [a()]);
    eventually("a new fetch", || gate.fetches() == 2);
    loader.shutdown();
    eventually("the fetch to stop", || gate.stopped.load(SeqCst) == 2);
    assert!(loader.in_flight().is_empty());
    drop(again);
}

#[test]
fn equal_requests_share_an_error() {
    let gate: Arc<Gate> = Arc::default();
    gate.fail.store(true, SeqCst);
    let loader = gate.loader();
    let slots = start(&loader, [a(), a()]);
    in_flight(&loader, &[2]);
    gate.open();
    wait(&slots);
    assert_eq!(gate.fetches(), 1);
    for slot in &slots {
        assert!(matches!(slot.state(), ImageState::Error { error: LoadError::Fetch(message) } if message == "no"));
    }
    assert!(loader.in_flight().is_empty());
}

/// A response that varies on everything, or on a header that Ruwel cannot see, goes to the first
/// request only. The others fetch on their own.
#[test]
fn a_response_that_cannot_be_reused_is_not_shared() {
    for (vary, fetches) in [("*", 3), ("cookie", 3), ("accept", 1)] {
        let gate: Arc<Gate> = Arc::default();
        *gate.vary.lock().unwrap() = Vary::parse(vary);
        let loader = gate.loader();
        let slots = start(&loader, [a(), a(), a()]);
        in_flight(&loader, &[3]);
        gate.open();
        wait(&slots);
        assert_eq!(gate.fetches(), fetches, "{vary}");
        let ids: std::collections::HashSet<_> = slots.iter().map(|slot| loaded(slot).id()).collect();
        assert_eq!(ids.len(), fetches, "{vary}");
    }
}

/// A fetcher that panics ends its own request. A request that waited fetches on its own.
#[test]
fn a_panic_does_not_hold_the_other_requests() {
    let gate: Arc<Gate> = Arc::default();
    gate.panic.store(true, SeqCst);
    let loader = gate.loader();
    let _first = start(&loader, [a()]);
    in_flight(&loader, &[1]);
    let second = start(&loader, [a()]);
    in_flight(&loader, &[2]);
    gate.open();
    wait(&second);
    loaded(&second[0]);
    assert_eq!(gate.fetches(), 2);
    assert!(loader.in_flight().is_empty());
}

/// A fetcher that loads the same request again, in this loader or through another one, would wait
/// for itself if it merged.
#[test]
fn a_request_inside_another_does_not_merge() {
    struct Nested {
        depth: Arc<AtomicUsize>,
        other: Option<ImageLoader>,
    }
    struct NestedFetcher(Arc<AtomicUsize>, ImageLoader);
    impl FetcherFactory for Nested {
        fn create(&self, _: &ImageData, _: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>> {
            Some(Box::new(NestedFetcher(self.depth.clone(), self.other.clone().unwrap_or_else(|| loader.clone()))))
        }
    }
    impl Fetcher for NestedFetcher {
        fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
            let image = match self.0.fetch_add(1, SeqCst) {
                0 => match self.1.execute(a()) {
                    ImageResult::Success(s) => s.image,
                    ImageResult::Error(e) => return Err(e.error),
                },
                _ => image(1),
            };
            Ok(Some(FetchResult::Image { image, is_sampled: false, data_source: DataSource::Memory }))
        }
    }
    let depth: Arc<AtomicUsize> = Arc::default();
    let loader = |other| ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(Nested { depth: depth.clone(), other })).build();
    for other in [None, Some(loader(None))] {
        depth.store(0, SeqCst);
        let slots = start(&loader(other), [a()]);
        eventually("the image", || slots[0].request_handle().unwrap().is_disposed());
        loaded(&slots[0]);
        assert_eq!(depth.load(SeqCst), 2);
    }
}

/// Nor does one that an interceptor runs, with an equal request in flight already: it would give
/// up the place that the request around it holds.
#[test]
fn a_request_inside_an_interceptor_does_not_merge() {
    struct Nested;
    impl Interceptor for Nested {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            if chain.request() != &a() {
                chain.loader().execute(a());
            }
            chain.proceed()
        }
    }
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader().new_builder().interceptor(Nested).build();
    let mut slots = start(&loader, [a()]);
    in_flight(&loader, &[1]);
    slots.extend(start(&loader, [ImageRequest::new("gate:b")]));
    eventually("the inner request", || gate.fetches() == 2);
    assert_eq!(loader.in_flight().iter().map(|f| f.requests).collect::<Vec<_>>(), [1]);
    gate.open();
    wait(&slots);
    loaded(&slots[1]);
    assert_eq!(gate.fetches(), 3);
}

/// A request whose memory cache key changed while an equal one is in flight, as for a file that
/// changed with its modification time in the key, does not take the old version's image.
#[test]
fn a_request_with_another_cache_key_does_not_merge() {
    struct Version(Arc<AtomicUsize>);
    impl Keyer for Version {
        fn key(&self, data: &ImageData, _: &Options) -> Option<String> { Some(format!("{data:?}#{}", self.0.load(SeqCst))) }
    }
    let gate: Arc<Gate> = Arc::default();
    let version: Arc<AtomicUsize> = Arc::default();
    let components = ComponentRegistry::new().add_keyer(Version(version.clone())).add_fetcher_factory(GateFetchers(gate.clone(), None)).add_decoder_factory(GateDecoders(gate.clone()));
    let loader = ImageLoader::builder().components(components).build();
    let mut slots = start(&loader, [a()]);
    in_flight(&loader, &[1]);
    version.store(1, SeqCst);
    slots.extend(start(&loader, [a()]));
    eventually("the second fetch", || gate.fetches() == 2);
    gate.open();
    wait(&slots);
    slots.iter().for_each(|slot| { loaded(slot); });
    assert_eq!(gate.fetches(), 2);
}

/// The same URL and headers: the slot shows nothing of the old user's, at once.
#[test]
fn a_change_of_partition_clears_the_slot() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let user = |name: &str| a().header("accept", "image/png").partition(name);
    let nothing = |slot: &ImageSlot| {
        let snapshot = slot.snapshot();
        let empty = matches!(snapshot.state, ImageState::Empty | ImageState::Loading { placeholder: None });
        empty && snapshot.last_good.is_none() && snapshot.cache_hold.is_none()
    };
    // An image, with a placeholder that only the old user has.
    gate.open();
    let slots = start(&loader, [user("ann")]);
    wait(&slots);
    loaded(&slots[0]);
    gate.open.store(false, SeqCst);
    let key = MemoryCacheKey::new("gate:a");
    loader.load_into(&slots[0], user("bob").placeholder_memory_cache_key(key));
    assert!(nothing(&slots[0]));
    in_flight(&loader, &[1]);
    assert!(nothing(&slots[0]));
    // An error.
    gate.fail.store(true, SeqCst);
    gate.open();
    wait(&slots);
    assert!(matches!(slots[0].state(), ImageState::Error { .. }));
    gate.open.store(false, SeqCst);
    loader.load_into(&slots[0], user("cy"));
    assert!(nothing(&slots[0]));
    // A request of the old user's that is still in flight changes nothing later.
    in_flight(&loader, &[1]);
    loader.load_into(&slots[0], user("dee"));
    pause();
    assert!(nothing(&slots[0]));
    gate.open();
    wait(&slots);
}

/// A small SVG in the memory cache, or in flight, does not answer a larger request.
#[test]
fn a_larger_svg_has_the_pixels_of_a_cold_load() {
    // 256 px of its own: Rune reads an SVG's pixels back at no more than that.
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='256' height='256'><defs><pattern id='p' width='4' height='4' patternUnits='userSpaceOnUse'><rect width='2' height='2' fill='red'/><circle cx='3' cy='3' r='1' fill='blue'/></pattern></defs><rect width='256' height='256' fill='url(%23p)'/></svg>";
    let loader = || {
        let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
        ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).build()
    };
    let request = |side| ImageRequest::new(format!("data:image/svg+xml,{svg}")).size(SizeSpec::Fixed(Size::new(side, side)));
    let pixels = |slot: &ImageSlot| loaded(slot).to_rgba().unwrap();
    let cold = start(&loader(), [request(256)]);
    wait(&cold);
    assert_eq!((pixels(&cold[0]).0, loaded(&cold[0]).size()), (256, Some([256, 256])));
    let warm = loader();
    let small = start(&warm, [request(32)]);
    wait(&small);
    assert_eq!(loaded(&small[0]).size(), Some([32, 32]));
    let large = start(&warm, [request(256)]);
    wait(&large);
    assert!(pixels(&large[0]) == pixels(&cold[0]));
    let both = start(&loader(), [request(32), request(256)]);
    wait(&both);
    assert!(pixels(&both[0]) == pixels(&small[0]) && pixels(&both[1]) == pixels(&cold[0]));
}

/// Requests that wait for an equal one take no place on their host, in the network or among the
/// workers: every other request still loads.
#[test]
fn requests_that_wait_take_no_place() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let stalls = start(&loader, (0..40).map(|_| ImageRequest::new("http://stalls.test/a")));
    in_flight(&loader, &[40]);
    // The host's other places are free too.
    let same_host = start(&loader, (0..3).map(|i| ImageRequest::new(format!("http://stalls.test/b{i}"))));
    eventually("the host's other fetches", || gate.fetches() == 4);
    let others = start(&loader, (0..20).map(|i| ImageRequest::new(format!("http://open.test/{i}"))));
    eventually("the other host", || others.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. })));
    assert!(stalls.iter().all(|slot| matches!(slot.state(), ImageState::Loading { .. })));
    gate.open();
    wait(&stalls);
    wait(&same_host);
    assert_eq!(gate.fetches(), 1 + 3 + 20);
    let first = loaded(&stalls[0]).id();
    assert!(stalls.iter().all(|slot| loaded(slot).id() == first));
    assert!(loader.peak_workers() <= loader.max_workers());
}

/// The same with no network and two workers.
#[test]
fn requests_that_wait_take_no_worker() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader().new_builder().max_workers(2).build();
    let stalls = start(&loader, (0..40).map(|_| a()));
    in_flight(&loader, &[40]);
    let others = start(&loader, (0..5).map(|i| ImageRequest::new(format!("data:,{i}"))));
    eventually("the other images", || others.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. })));
    gate.open();
    wait(&stalls);
    assert_eq!((gate.fetches(), loader.peak_workers()), (1, 2));
}

/// When they cannot share the result after all, they fetch within the limits, also next to new
/// requests.
#[test]
fn requests_that_waited_fetch_within_the_limits() {
    let gate: Arc<Gate> = Arc::default();
    *gate.vary.lock().unwrap() = Vary::Any;
    let loader = gate.loader();
    let slots = start(&loader, (0..20).map(|_| ImageRequest::new("http://stalls.test/a")));
    in_flight(&loader, &[20]);
    gate.open();
    let more = start(&loader, (0..20).map(|i| ImageRequest::new(format!("http://stalls.test/b{i}"))));
    wait(&slots);
    wait(&more);
    assert_eq!(gate.fetches(), 40);
    assert!(gate.most.load(SeqCst) <= 4, "{} at once", gate.most.load(SeqCst));
    assert!(loader.peak_workers() <= loader.max_workers());
}

/// Cancelling requests that wait gives nothing back twice: the limits still hold after it, and
/// the loader goes on.
#[test]
fn cancelled_requests_that_wait_leave_the_places_right() {
    let gate: Arc<Gate> = Arc::default();
    let loader = gate.loader();
    let slots = start(&loader, (0..20).map(|_| ImageRequest::new("http://stalls.test/a")));
    in_flight(&loader, &[20]);
    slots.iter().for_each(ImageSlot::cancel);
    eventually("the fetch to stop", || gate.stopped.load(SeqCst) == 1);
    let more = start(&loader, (0..20).map(|i| ImageRequest::new(format!("http://stalls.test/b{i}"))));
    eventually("four fetches", || gate.fetches() == 5);
    pause();
    assert_eq!(gate.fetches(), 5);
    gate.open();
    wait(&more);
    assert_eq!(gate.most.load(SeqCst), 4);
}
