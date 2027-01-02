//! Behaviour tests for the dispatcher, cancellation and window delivery (#645).
//!
//! Coil 3.2.0 cancels a request's coroutine through its `Disposable` (`request/Disposable.kt`). A
//! cancel fires `onCancel` on the event listener, then on the request's listener, and fires no
//! success or error event (`RealImageLoader.kt:151-154`, `208-217`). A cancel after the result
//! changes nothing (`OneShotDisposable.dispose`). `shutdown` cancels the loader's scope
//! (`RealImageLoader.kt:166-171`).
//!
//! The tests hold requests in a fetcher with a gate, so that they can cancel a request while it is
//! queued, while it runs, and after its result.
use super::*;
use rune::{El, Env, Runtime, col, text};
use std::sync::Condvar;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// How long a test waits before it fails. A panic in a worker prints a backtrace, which can take more than
/// 5 s on a slow computer.
const PATIENCE: Duration = Duration::from_secs(60);

/// Waits for `done`, up to [`PATIENCE`].
pub(super) fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Holds every fetch until the test opens it, or until the request is cancelled. Counts the
/// fetches that run at once.
#[derive(Default)]
pub(super) struct Gate {
    pub(super) state: Mutex<GateState>,
    changed: Condvar,
    pub(super) active: AtomicUsize,
    peak: AtomicUsize,
    pub(super) fetches: AtomicUsize,
}

#[derive(Default)]
pub(super) struct GateState {
    pub(super) open: bool,
    started: usize,
    /// When true, a fetch ignores a cancel and keeps waiting for the gate.
    pub(super) ignore_cancel: bool,
}

impl Gate {
    pub(super) fn open() -> Arc<Gate> {
        let gate = Arc::new(Gate::default());
        gate.state.lock().unwrap().open = true;
        gate
    }
    pub(super) fn release(&self) {
        self.state.lock().unwrap().open = true;
        self.changed.notify_all();
    }
    pub(super) fn wait_started(&self, n: usize) {
        let end = Instant::now() + PATIENCE;
        let mut state = self.state.lock().unwrap();
        while state.started < n {
            assert!(Instant::now() < end, "timed out waiting for {n} fetches to start");
            state = self.changed.wait_timeout(state, Duration::from_millis(10)).unwrap().0;
        }
    }
}

/// Fetches a URL as an image whose colour is the URL's length, through the gate.
pub(super) struct GateFactory(pub(super) Arc<Gate>);
struct GateFetcher {
    gate: Arc<Gate>,
    colour: u8,
    cancel: CancelToken,
}
impl FetcherFactory for GateFactory {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        Some(Box::new(GateFetcher { gate: self.0.clone(), colour: url.len() as u8, cancel: options.cancel.clone() }))
    }
}
impl Fetcher for GateFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let gate = &self.gate;
        let now = gate.active.fetch_add(1, Ordering::SeqCst) + 1;
        gate.peak.fetch_max(now, Ordering::SeqCst);
        gate.fetches.fetch_add(1, Ordering::SeqCst);
        {
            let mut state = gate.state.lock().unwrap();
            state.started += 1;
            gate.changed.notify_all();
            while !state.open && (state.ignore_cancel || !self.cancel.is_cancelled()) {
                state = gate.changed.wait_timeout(state, Duration::from_millis(1)).unwrap().0;
            }
        }
        gate.active.fetch_sub(1, Ordering::SeqCst);
        Ok(Some(FetchResult::Image { image: image(self.colour), is_sampled: false, data_source: DataSource::Network }))
    }
}

/// A loader whose fetches pass through `gate`, with a recorder and a memory cache.
pub(super) struct Rig {
    pub(super) gate: Arc<Gate>,
    events: Arc<Recorder>,
    pub(super) cache: Arc<MapCache>,
    pub(super) loader: ImageLoader,
}

impl Rig {
    pub(super) fn new(max_workers: usize) -> Rig { Rig::with_gate(Arc::new(Gate::default()), max_workers) }
    pub(super) fn with_gate(gate: Arc<Gate>, max_workers: usize) -> Rig {
        let events: Arc<Recorder> = Arc::default();
        let cache: Arc<MapCache> = Arc::default();
        let loader = ImageLoader::builder()
            .components(ComponentRegistry::new().add_keyer(UrlKeyer).add_fetcher_factory(GateFactory(gate.clone())))
            .memory_cache(cache.clone())
            .event_listener(events.clone())
            .max_workers(max_workers)
            .build();
        Rig { gate, events, cache, loader }
    }
    /// A request whose own listener writes into `events`.
    fn request(url: &str, events: &Arc<Recorder>) -> ImageRequest { ImageRequest::new(url).listener(Arc::new(RequestEvents(events.clone()))) }
}

/// Cancelled before a worker takes it: the slot reports `Cancelled` at once, the pipeline never
/// runs, and a worker fires only the cancel events.
#[test]
fn a_cancel_before_dispatch_never_runs_the_request() {
    let rig = Rig::new(1);
    // The only worker is busy with another request.
    let busy = rig.loader.enqueue(ImageRequest::new("https://example.com/busy.png"));
    rig.gate.wait_started(1);

    let slot = ImageSlot::new();
    let mine: Arc<Recorder> = Arc::default();
    let start = rig.loader.load_into(&slot, Rig::request("https://example.com/a.png", &mine));
    let handle = start.handle().unwrap().clone();
    assert!(matches!(slot.state(), ImageState::Empty), "queued: nothing ran yet");
    handle.cancel();
    assert!(matches!(slot.state(), ImageState::Cancelled), "at once, while the worker is still busy");
    assert!(handle.is_cancelled() && handle.is_disposed());

    rig.gate.release();
    busy.wait();
    eventually("the cancel events", || mine.0.lock().unwrap().len() == 1);
    assert_eq!(mine.take(), ["request.onCancel"], "no start event: the request never ran");
    let all = rig.events.take();
    assert_eq!(all.iter().filter(|e| *e == "onCancel").count(), 1, "{all:?}");
    assert_eq!(rig.gate.fetches.load(Ordering::SeqCst), 1, "only the busy request fetched");
    assert!(matches!(slot.state(), ImageState::Cancelled));
}

/// A view asks for the same request on every run. After a cancel, such as when its row scrolls
/// away, the equal request starts again instead of leaving the slot `Cancelled`.
#[test]
fn an_equal_request_after_a_cancel_starts_again() {
    let rig = Rig::new(1);
    let slot = ImageSlot::new();
    let request = ImageRequest::new("https://example.com/a.png");
    let first = rig.loader.load_into(&slot, request.clone());
    assert!(first.handle().is_some());
    rig.gate.wait_started(1);
    slot.cancel();
    assert!(matches!(slot.state(), ImageState::Cancelled));

    let again = rig.loader.load_into(&slot, request.clone());
    assert!(again.handle().is_some(), "the equal request starts again after the cancel");
    rig.gate.release();
    eventually("the second load succeeds", || matches!(slot.state(), ImageState::Success { .. }));
    assert_eq!(rig.loader.load_into(&slot, request), LoadStart::Unchanged, "an equal request that was not cancelled starts nothing");
}

/// Cancelled while it runs: the slot reports `Cancelled` at once; the worker stops at the next
/// step, drops the result, writes no cache, and fires the cancel events and no success event.
#[test]
fn a_cancel_while_running_drops_the_result() {
    let rig = Rig::new(1);
    let slot = ImageSlot::new();
    let start = rig.loader.load_into(&slot, Rig::request("https://example.com/a.png", &rig.events));
    rig.gate.wait_started(1);
    assert!(matches!(slot.state(), ImageState::Loading { .. }));
    let revision = slot.revision();

    start.handle().unwrap().cancel();
    assert!(matches!(slot.state(), ImageState::Cancelled), "at once, while the fetch still runs");
    assert_eq!(slot.revision(), revision + 1);

    eventually("the cancel events", || rig.events.0.lock().unwrap().last().is_some_and(|e| e == "request.onCancel"));
    let events = rig.events.take();
    assert!(!events.iter().any(|e| e.starts_with("onSuccess") || e.starts_with("onError") || e.starts_with("request.onSuccess")), "{events:?}");
    assert_eq!(events[events.len() - 2..], ["onCancel", "request.onCancel"]);
    assert!(matches!(slot.state(), ImageState::Cancelled));
    assert!(rig.cache.keys().is_empty(), "a cancelled request writes no cache");
}

/// Cancelled after its result: nothing changes and no event fires (`OneShotDisposable.dispose`).
#[test]
fn a_cancel_after_the_result_changes_nothing() {
    let rig = Rig::with_gate(Gate::open(), 1);
    let slot = ImageSlot::new();
    let handle = rig.loader.load_into(&slot, Rig::request("https://example.com/a.png", &rig.events)).handle().unwrap().clone();
    // The request ends after its success events, as Coil's job ends after its listeners.
    handle.wait();
    assert_eq!(rig.events.0.lock().unwrap().last().map(String::as_str), Some("request.onSuccess"));
    rig.events.take();
    let revision = slot.revision();

    handle.cancel();
    slot.cancel();
    assert!(matches!(slot.state(), ImageState::Success { .. }));
    assert_eq!(slot.revision(), revision);
    assert!(!handle.is_cancelled() && handle.is_disposed());
    std::thread::sleep(Duration::from_millis(20));
    assert!(rig.events.take().is_empty());
}

/// A new request for a slot cancels the old one. The old request's late result is dropped: the
/// slot keeps the new generation's image.
#[test]
fn a_result_for_an_old_generation_is_dropped() {
    let rig = Rig::new(2);
    rig.gate.state.lock().unwrap().ignore_cancel = true;
    let slot = ImageSlot::new();
    let old = rig.loader.load_into(&slot, ImageRequest::new("https://example.com/old.png")).handle().unwrap().clone();
    rig.gate.wait_started(1);

    let new = rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a-new-one.png")).handle().unwrap().clone();
    assert!(old.is_cancelled(), "the slot's new request cancels its old one");
    rig.gate.wait_started(2);
    rig.gate.release();
    new.wait();
    eventually("the old request's late end", || rig.gate.active.load(Ordering::SeqCst) == 0);
    std::thread::sleep(Duration::from_millis(20));

    let snapshot = slot.snapshot();
    assert_eq!(snapshot.generation, 2);
    let ImageState::Success { image: shown, .. } = snapshot.state else { panic!("expected success, got {:?}", snapshot.state) };
    assert_eq!(shown.id(), image("https://example.com/a-new-one.png".len() as u8).id());
}

/// The state a test window's view reads.
struct WindowState {
    slot: ImageSlot,
    seen: u64,
    runs: Arc<AtomicUsize>,
    saw_success: Arc<AtomicBool>,
}

fn window_view(s: &WindowState, _: &mut rune::Cx<WindowState>) -> El {
    s.runs.fetch_add(1, Ordering::SeqCst);
    let done = s.slot.try_snapshot().is_some_and(|r| matches!(r.state, ImageState::Success { .. }));
    s.saw_success.store(done, Ordering::SeqCst);
    col().child(text(if done { "done" } else { "loading" }))
}

/// A headless Rune window with its own waker, as a native window host runs one: the waker marks
/// the window woken, and a woken window that is shown polls and runs its views again. A hidden
/// window runs nothing until it is shown (#625, "Rune facts").
struct Window {
    rt: Runtime<WindowState>,
    woken: Arc<AtomicBool>,
    shown: bool,
    runs: Arc<AtomicUsize>,
    saw_success: Arc<AtomicBool>,
    registration: Option<WakerRegistration>,
}

impl Window {
    fn new(loader: &ImageLoader, slot: &ImageSlot, shown: bool) -> Window {
        let (runs, saw_success, woken) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let state = WindowState { slot: slot.clone(), seen: slot.revision(), runs: runs.clone(), saw_success: saw_success.clone() };
        let mut rt = crate::ruwel::fonts::runtime(state, window_view, (200.0, 100.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let flag = woken.clone();
        let registration = Some(loader.register_waker(Arc::new(move || flag.store(true, Ordering::SeqCst))));
        Window { rt, woken, shown, runs, saw_success, registration }
    }
    /// The host's event loop: a woken window that is shown polls the slot's revision, and runs its
    /// views again when it moved.
    fn pump(&mut self) {
        if !self.shown || !self.woken.swap(false, Ordering::SeqCst) {
            return;
        }
        self.rt.update_if(|s, _| {
            let revision = s.slot.revision();
            std::mem::replace(&mut s.seen, revision) != revision
        });
        self.rt.frame(1.0 / 60.0);
    }
    fn runs(&self) -> usize { self.runs.load(Ordering::SeqCst) }
}

/// A finished request wakes every registered window. Two idle windows both run their views again
/// and show the result.
#[test]
fn a_result_wakes_every_registered_window() {
    let rig = Rig::with_gate(Gate::open(), 2);
    let slot = ImageSlot::new();
    let mut windows = [Window::new(&rig.loader, &slot, true), Window::new(&rig.loader, &slot, true)];
    assert_eq!(rig.loader.registered_wakers(), 2);
    assert_eq!(windows.each_ref().map(Window::runs), [1, 1], "each window ran its views once, and is idle");

    rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png")).handle().unwrap().wait();
    for w in &mut windows {
        assert!(w.woken.load(Ordering::SeqCst), "every window's waker was called");
        w.pump();
        assert!(w.saw_success.load(Ordering::SeqCst));
        assert!(w.runs() >= 2);
    }
}

/// A hidden window is woken but runs its views only when it is shown. Dropping a window's
/// registration removes its waker.
#[test]
fn a_hidden_window_runs_its_views_only_when_shown() {
    let rig = Rig::with_gate(Gate::open(), 2);
    let slot = ImageSlot::new();
    let mut shown = Window::new(&rig.loader, &slot, true);
    let mut hidden = Window::new(&rig.loader, &slot, false);

    rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png")).handle().unwrap().wait();
    shown.pump();
    hidden.pump();
    assert!(shown.saw_success.load(Ordering::SeqCst));
    assert_eq!(hidden.runs(), 1, "hidden: woken, but no view runs");
    assert!(!hidden.saw_success.load(Ordering::SeqCst));

    hidden.shown = true;
    hidden.pump();
    assert!(hidden.runs() >= 2 && hidden.saw_success.load(Ordering::SeqCst), "shown: it catches up");

    // Dropping the registration removes the waker: the next result does not wake that window.
    shown.registration = None;
    assert_eq!(rig.loader.registered_wakers(), 1);
    shown.woken.store(false, Ordering::SeqCst);
    rig.loader.load_into(&slot, ImageRequest::new("https://example.com/b.png")).handle().unwrap().wait();
    assert!(!shown.woken.load(Ordering::SeqCst));
    assert!(hidden.woken.load(Ordering::SeqCst));
}

/// `shutdown` cancels the running and the queued requests, and every request after it.
#[test]
fn shutdown_cancels_queued_and_running_requests() {
    let rig = Rig::new(1);
    let running = rig.loader.enqueue(Rig::request("https://example.com/running.png", &rig.events));
    rig.gate.wait_started(1);
    let queued = rig.loader.enqueue(Rig::request("https://example.com/queued.png", &rig.events));
    let slot = ImageSlot::new();
    let in_slot = rig.loader.load_into(&slot, Rig::request("https://example.com/slot.png", &rig.events)).handle().unwrap().clone();

    rig.loader.shutdown();
    assert!(rig.loader.is_shut_down());
    assert!(running.is_cancelled() && queued.is_cancelled() && in_slot.is_cancelled());
    assert!(matches!(slot.state(), ImageState::Cancelled));
    eventually("three cancel events", || rig.events.0.lock().unwrap().iter().filter(|e| *e == "request.onCancel").count() == 3);
    let events = rig.events.take();
    assert!(!events.iter().any(|e| e.starts_with("onSuccess")), "{events:?}");
    assert_eq!(rig.gate.fetches.load(Ordering::SeqCst), 1, "the queued requests never fetched");

    // After shutdown, a request is cancelled at once.
    let later = rig.loader.enqueue(ImageRequest::new("https://example.com/later.png"));
    assert!(later.is_cancelled());
    assert_eq!(rig.loader.execute(ImageRequest::new("https://example.com/later.png")).error(), Some(&LoadError::Cancelled));
}

/// 1000 requests never use more workers, or run more fetches at once, than the limit. Listeners run
/// on the workers, never on the thread that queued the request.
#[test]
fn a_thousand_requests_never_use_more_workers_than_the_limit() {
    struct Threads(Mutex<std::collections::HashSet<std::thread::ThreadId>>);
    impl EventListener for Threads {
        fn on_success(&self, _: &ImageRequest, _: &SuccessResult) { self.0.lock().unwrap().insert(std::thread::current().id()); }
    }
    let gate = Gate::open();
    let threads = Arc::new(Threads(Mutex::default()));
    let loader = ImageLoader::builder()
        .components(ComponentRegistry::new().add_fetcher_factory(GateFactory(gate.clone())))
        .event_listener(threads.clone())
        .max_workers(4)
        .build();
    let handles: Vec<RequestHandle> = (0..1000).map(|i| loader.enqueue(ImageRequest::new(format!("https://example.com/{i}.png")))).collect();
    for h in &handles {
        h.wait();
    }
    assert!(handles.iter().all(|h| h.is_disposed() && !h.is_cancelled()));
    assert_eq!(gate.fetches.load(Ordering::SeqCst), 1000);
    assert!(gate.peak.load(Ordering::SeqCst) <= 4, "fetches at once: {}", gate.peak.load(Ordering::SeqCst));
    assert!((1..=4).contains(&loader.peak_workers()), "workers at once: {}", loader.peak_workers());
    let threads = threads.0.lock().unwrap();
    assert!(!threads.contains(&std::thread::current().id()), "listeners run on the workers");
}

/// `execute` waits for a worker. Called from a worker (here, an interceptor), it runs in place, so
/// one worker is enough and nothing deadlocks.
#[test]
fn execute_from_a_worker_runs_in_place() {
    struct Nested;
    impl Interceptor for Nested {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            if let ImageData::Url(url) = &chain.request().data
                && url.ends_with("outer.png")
            {
                let inner = chain.loader().execute(ImageRequest::new("https://example.com/inner.png"));
                assert!(inner.image().is_some());
            }
            chain.proceed()
        }
    }
    let gate = Gate::open();
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(GateFactory(gate.clone()))).interceptor(Nested).max_workers(1).build();
    let result = loader.execute(ImageRequest::new("https://example.com/outer.png"));
    assert!(result.image().is_some());
    assert_eq!(gate.fetches.load(Ordering::SeqCst), 2);
}

/// `execute` of a request with no data needs no worker: it returns while every worker is busy, as
/// in Coil (oracle `CoilNullDataTest`, #770).
#[test]
fn execute_with_no_data_returns_while_every_worker_is_busy() {
    let rig = Rig::new(1);
    let busy = rig.loader.enqueue(ImageRequest::new("https://example.com/a.png"));
    rig.gate.wait_started(1);
    let (tx, rx) = std::sync::mpsc::channel();
    let loader = rig.loader.clone();
    let caller = std::thread::spawn(move || {
        let _ = tx.send(loader.execute(ImageRequest::null()));
    });
    let result = rx.recv_timeout(Duration::from_secs(1));
    rig.gate.release();
    busy.wait();
    let _ = caller.join();
    assert_eq!(result.expect("a result while the worker is busy").error(), Some(&LoadError::NullData));
}

/// A panic in the listener of a request with no data ends that request only, with an error, as on a
/// worker. The caller goes on: the app's own thread, or another loader's worker.
#[test]
fn a_panic_in_execute_with_no_data_does_not_reach_the_caller() {
    struct Panics;
    impl EventListener for Panics {
        fn on_error(&self, _: &ImageRequest, _: &ErrorResult) { panic!("the test asked for a panic") }
    }
    /// Runs a request with no data on another loader, inside its own request.
    struct Asks(ImageLoader, Arc<Mutex<Option<ImageResult>>>);
    impl Interceptor for Asks {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            *self.1.lock().unwrap() = Some(self.0.execute(ImageRequest::null()));
            chain.proceed()
        }
    }
    let panicked = |result: Option<ImageResult>| matches!(result.as_ref().and_then(|r| r.error()), Some(LoadError::Dispatch(_)));
    let listener = ImageLoader::builder().event_listener(Arc::new(Panics)).build();
    let factory = ImageLoader::builder()
        .event_listener_factory(|_: &ImageRequest| -> Arc<dyn EventListener> { panic!("the test asked for a panic") })
        .build();
    for (name, loader) in [("listener", listener), ("factory", factory)] {
        let caller = loader.clone();
        let result = std::thread::spawn(move || caller.execute(ImageRequest::null())).join();
        assert!(panicked(result.ok()), "{name}, from a thread of the app");

        let inner = Arc::new(Mutex::new(None));
        let components = ComponentRegistry::new().add_fetcher_factory(GateFactory(Gate::open()));
        let outer = ImageLoader::builder().components(components).interceptor(Asks(loader, inner.clone())).build();
        let result = outer.execute(ImageRequest::new("https://example.com/a.png"));
        assert!(matches!(result, ImageResult::Success(_)), "{name}: the request around it goes on");
        assert!(panicked(inner.lock().unwrap().take()), "{name}, from another loader's worker");
    }
}

/// Dropping the last clone of a slot cancels its request.
#[test]
fn dropping_a_slot_cancels_its_request() {
    let rig = Rig::new(1);
    let slot = ImageSlot::new();
    let handle = rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png")).handle().unwrap().clone();
    rig.gate.wait_started(1);
    drop(slot);
    assert!(handle.is_cancelled());
    handle.wait();
}

/// The app can drop a slot at any moment, also while a worker holds it for a moment to write it.
/// No worker may then wait on itself: every request ends (Codex review of #681).
#[test]
fn dropping_a_slot_while_a_worker_writes_it_never_deadlocks() {
    let (done, finished) = std::sync::mpsc::channel();
    // On a thread of its own, so that a deadlock fails the test instead of hanging it.
    std::thread::spawn(move || {
        let rig = Rig::with_gate(Gate::open(), 4);
        let mut handles = Vec::new();
        for i in 0..2000 {
            let slot = ImageSlot::new();
            handles.push(rig.loader.load_into(&slot, ImageRequest::new(format!("https://example.com/{i}.png"))).handle().unwrap().clone());
            // Give the worker a moment, so that some drops land while it writes the slot.
            for _ in 0..(i % 50) {
                std::hint::spin_loop();
            }
            drop(slot);
        }
        eventually("every request to end", || handles.iter().all(RequestHandle::is_disposed));
        let _ = done.send(());
    });
    finished.recv_timeout(Duration::from_secs(30)).expect("a worker or the app deadlocked dropping a slot");
}

/// Two threads that call `load_into` on one slot at once: the slot's handle is always its newest
/// generation's, and that request is never the one cancelled (Codex review of #681).
#[test]
fn concurrent_load_into_keeps_the_newest_request() {
    let rig = Rig::new(4);
    rig.gate.state.lock().unwrap().ignore_cancel = false;
    for round in 0..300 {
        let slot = ImageSlot::new();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let threads: Vec<_> = (0..2)
            .map(|t| {
                let (loader, slot, barrier) = (rig.loader.clone(), slot.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    loader.load_into(&slot, ImageRequest::new(format!("https://example.com/{round}-{t}.png")));
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let handle = slot.request_handle().expect("a handle");
        assert_eq!(handle.generation(), Some(slot.generation()), "round {round}: the handle is the newest generation's");
        assert!(!handle.is_cancelled(), "round {round}: the newest request was cancelled");
        slot.cancel();
    }
}

/// `execute` from a worker runs in place, but `shutdown` still cancels it, and after `shutdown`
/// it does not start (Codex review of #681).
#[test]
fn shutdown_cancels_an_execute_that_runs_in_place() {
    struct Nested(Arc<Mutex<Option<ImageResult>>>);
    impl Interceptor for Nested {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            if let ImageData::Url(url) = &chain.request().data
                && url.ends_with("outer.png")
            {
                let inner = chain.loader().execute(ImageRequest::new("https://example.com/inner.png"));
                *self.0.lock().unwrap() = Some(inner);
            }
            chain.proceed()
        }
    }
    let gate = Arc::new(Gate::default());
    let inner = Arc::new(Mutex::new(None));
    let loader = ImageLoader::builder()
        .components(ComponentRegistry::new().add_fetcher_factory(GateFactory(gate.clone())))
        .interceptor(Nested(inner.clone()))
        .max_workers(1)
        .build();
    let outer = loader.enqueue(ImageRequest::new("https://example.com/outer.png"));
    gate.wait_started(1);
    loader.shutdown();
    assert!(outer.is_cancelled());
    eventually("the in-place request to end", || inner.lock().unwrap().is_some());
    let inner = inner.lock().unwrap().take().unwrap();
    assert_eq!(inner.error(), Some(&LoadError::Cancelled), "shutdown cancels the in-place request");
    assert_eq!(gate.fetches.load(Ordering::SeqCst), 1, "the outer request never fetched");
}

/// After `shutdown`, `load_into` cancels at once, and the windows are woken to show it (Codex
/// review of #681).
#[test]
fn a_request_after_shutdown_wakes_the_windows() {
    let rig = Rig::new(1);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    let _registration = rig.loader.register_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    rig.loader.shutdown();
    let slot = ImageSlot::new();
    rig.loader.load_into(&slot, ImageRequest::new("https://example.com/late.png"));
    assert!(matches!(slot.state(), ImageState::Cancelled));
    assert!(wakes.load(Ordering::SeqCst) >= 1, "the windows were not woken");
}

/// A retry of a cancelled request that still waits in the queue is the slot's request: an equal
/// request does not cancel it and start another one (Codex review of #681).
#[test]
fn an_equal_request_does_not_replace_a_queued_retry() {
    let rig = Rig::new(1);
    let busy = rig.loader.enqueue(ImageRequest::new("https://example.com/busy.png"));
    rig.gate.wait_started(1);
    let slot = ImageSlot::new();
    let request = || ImageRequest::new("https://example.com/a.png");
    rig.loader.load_into(&slot, request());
    slot.cancel();
    let retry = rig.loader.load_into(&slot, request());
    let retry = retry.handle().expect("the cancelled request starts again").clone();
    assert!(matches!(slot.state(), ImageState::Cancelled), "queued: no worker has started it yet");
    assert_eq!(rig.loader.load_into(&slot, request()), LoadStart::Unchanged, "the queued retry stays");
    assert!(!retry.is_cancelled());
    rig.gate.release();
    busy.wait();
    retry.wait();
    assert!(matches!(slot.state(), ImageState::Success { .. }));
}

/// After `shutdown`, an equal request changes nothing: a view that loads on every run does not
/// cancel, wake and load again for ever (Codex review of #681).
#[test]
fn an_equal_request_after_shutdown_changes_nothing() {
    let rig = Rig::new(1);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    let _registration = rig.loader.register_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    rig.loader.shutdown();
    let slot = ImageSlot::new();
    rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png"));
    let (revision, woken) = (slot.revision(), wakes.load(Ordering::SeqCst));
    for _ in 0..3 {
        assert_eq!(rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png")), LoadStart::Unchanged);
    }
    assert_eq!((slot.revision(), wakes.load(Ordering::SeqCst)), (revision, woken), "no new generation and no wake");
}

/// When Rune has no task thread to give, a request ends with an error in its slot, and the windows
/// are woken to show it (Codex review of #681).
#[test]
fn a_request_with_no_task_thread_fails_and_wakes_the_windows() {
    let rig = Rig::new(1);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    let _registration = rig.loader.register_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    rig.loader.fail_spawns_for_test();
    let slot = ImageSlot::new();
    let handle = rig.loader.load_into(&slot, ImageRequest::new("https://example.com/a.png")).handle().unwrap().clone();
    assert!(handle.is_disposed() && !handle.is_cancelled());
    assert!(matches!(slot.state(), ImageState::Error { error: LoadError::Dispatch(_) }), "{:?}", slot.state());
    assert!(wakes.load(Ordering::SeqCst) >= 1, "the windows were not woken");
}

/// With no task thread to give, a request cancelled before it runs (here, after `shutdown`) still
/// ends as a cancel: its listeners get `onCancel`, and `execute` returns `Cancelled` (#682).
#[test]
fn a_cancel_with_no_task_thread_fires_its_cancel_events() {
    let rig = Rig::new(1);
    rig.loader.shutdown();
    rig.loader.fail_spawns_for_test();
    let result = rig.loader.execute(Rig::request("https://example.com/late.png", &rig.events));
    assert_eq!(result.error(), Some(&LoadError::Cancelled));
    assert_eq!(rig.events.take(), ["onCancel", "request.onCancel"]);
}

/// `execute` from a worker of another loader (an interceptor of B that loads through A) queues on
/// A and keeps to A's worker limit, where only a worker of A itself runs it in place (#682).
#[test]
fn execute_from_another_loader_s_worker_keeps_to_its_limit() {
    struct Through(ImageLoader);
    impl Interceptor for Through {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            if let ImageData::Url(url) = &chain.request().data {
                let _ = self.0.execute(ImageRequest::new(url.replace("b.example", "a.example")));
            }
            chain.proceed()
        }
    }
    let a = Rig::new(1);
    let b = ImageLoader::builder()
        .components(ComponentRegistry::new().add_fetcher_factory(GateFactory(Gate::open())))
        .interceptor(Through(a.loader.clone()))
        .max_workers(4)
        .build();
    let handles: Vec<RequestHandle> = (0..4).map(|i| b.enqueue(ImageRequest::new(format!("https://b.example/{i}.png")))).collect();
    // A's one worker holds the first of B's loads; the others wait in A's queue.
    a.gate.wait_started(1);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(a.gate.active.load(Ordering::SeqCst), 1, "A runs one fetch at once, as its limit says");
    a.gate.release();
    for h in &handles {
        h.wait();
    }
    assert_eq!(a.loader.peak_workers(), 1);
    assert_eq!(a.gate.fetches.load(Ordering::SeqCst), 4);
}

/// Two loaders that load through each other never deadlock: a request that A's worker waits for on
/// B runs in place when it comes back to A, since A's worker is already waiting in its chain (#682).
#[test]
fn loaders_that_load_through_each_other_never_deadlock() {
    struct Back(Arc<Mutex<Option<ImageLoader>>>);
    impl Interceptor for Back {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            // hop on A loads back on B, and back on B loads end on A. The lock is let go before
            // the load, which comes back to this interceptor.
            let other = self.0.lock().unwrap().clone();
            if let ImageData::Url(url) = &chain.request().data
                && let Some(other) = other
            {
                let next = if url.ends_with("/hop.png") { Some(url.replace("/hop.png", "/back.png")) }
                    else if url.ends_with("/back.png") { Some(url.replace("/back.png", "/end.png")) } else { None };
                if let Some(next) = next {
                    assert!(other.execute(ImageRequest::new(next)).image().is_some());
                }
            }
            chain.proceed()
        }
    }
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (to_b, to_a) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(None)));
        let build = |other: &Arc<Mutex<Option<ImageLoader>>>| ImageLoader::builder()
            .components(ComponentRegistry::new().add_fetcher_factory(GateFactory(Gate::open())))
            .interceptor(Back(other.clone()))
            .max_workers(1)
            .build();
        let (a, b) = (build(&to_b), build(&to_a));
        *to_b.lock().unwrap() = Some(b.clone());
        *to_a.lock().unwrap() = Some(a.clone());
        // A's worker waits for back on B, whose worker waits for end on A.
        let result = a.execute(ImageRequest::new("https://example.com/x/hop.png"));
        let _ = done.send(result.image().is_some());
        *to_b.lock().unwrap() = None;
        *to_a.lock().unwrap() = None;
    });
    assert_eq!(finished.recv_timeout(Duration::from_secs(10)), Ok(true), "the loaders deadlocked");
}

/// A request that a worker of A only queues on B, waiting for nothing, carries no chain: when B's
/// worker then calls `A.execute`, it queues on A and keeps to A's limit, while A's worker is still
/// busy (the review of #700).
#[test]
fn a_request_queued_without_waiting_keeps_the_other_loader_s_limit() {
    struct Hand(Arc<Mutex<Option<ImageLoader>>>);
    impl Interceptor for Hand {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            let other = self.0.lock().unwrap().clone();
            if let (ImageData::Url(url), Some(other)) = (&chain.request().data, other) {
                // A's start queues hop on B and goes on; B's hop loads inner through A and waits.
                if url.ends_with("/start.png") { other.enqueue(ImageRequest::new("https://example.com/hop.png")); }
                if url.ends_with("/hop.png") { let _ = other.execute(ImageRequest::new("https://example.com/inner.png")); }
            }
            chain.proceed()
        }
    }
    let gate = Arc::new(Gate::default());
    let (to_b, to_a) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(None)));
    let a = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(GateFactory(gate.clone())))
        .interceptor(Hand(to_b.clone())).max_workers(1).build();
    let b = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(GateFactory(Gate::open())))
        .interceptor(Hand(to_a.clone())).max_workers(1).build();
    *to_b.lock().unwrap() = Some(b.clone());
    *to_a.lock().unwrap() = Some(a.clone());
    let start = a.enqueue(ImageRequest::new("https://example.com/start.png"));
    gate.wait_started(1);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(gate.active.load(Ordering::SeqCst), 1, "A runs one fetch at once, as its limit says");
    gate.release();
    start.wait();
    eventually("inner to load on A", || gate.fetches.load(Ordering::SeqCst) == 2);
    assert_eq!(a.peak_workers(), 1);
    *to_b.lock().unwrap() = None;
    *to_a.lock().unwrap() = None;
}

/// A panic in user code ends its own request, with an error. The only worker takes the next one.
#[test]
fn a_panic_ends_its_request_and_not_the_worker() {
    struct Panics;
    impl Interceptor for Panics {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            assert_ne!(chain.request().data, ImageData::Url("panic".into()), "the test asked for a panic");
            chain.proceed()
        }
    }
    /// Panics in the success event of "listener", when its slot already has the image.
    struct PanicsToo;
    impl EventListener for PanicsToo {
        fn on_success(&self, r: &ImageRequest, _: &SuccessResult) {
            assert_ne!(r.data, ImageData::Url("listener".into()), "the test asked for a panic");
        }
    }
    let components = ComponentRegistry::new().add_fetcher_factory(GateFactory(Gate::open()));
    let loader = ImageLoader::builder().components(components).interceptor(Panics).event_listener(Arc::new(PanicsToo)).max_workers(1).build();
    let slots = [ImageSlot::new(), ImageSlot::new(), ImageSlot::new()];
    for (slot, url) in slots.iter().zip(["panic", "listener", "good"]) {
        loader.load_into(slot, ImageRequest::new(url));
    }
    for slot in &slots {
        eventually("every request to end", || slot.request_handle().unwrap().is_disposed());
    }
    assert!(matches!(slots[0].state(), ImageState::Error { error: LoadError::Dispatch(_), .. }));
    assert!(slots[1..].iter().all(|slot| matches!(slot.state(), ImageState::Success { .. })));
    let ImageResult::Error(error) = loader.execute(ImageRequest::new("panic")) else { panic!("expected an error") };
    assert!(matches!(error.error, LoadError::Dispatch(_)));
    assert_eq!(loader.peak_workers(), 1);
}
