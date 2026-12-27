//! Deferred icons, as the IntelliJ Platform resolves them in Jewel 0.45
//! (`DeferredIconDescriptor`, `InPlaceDeferredIconResolver` and `DefaultDeferredIconRenderer`).
//!
//! A deferred icon takes time to work out, such as an icon read from a file's contents. Until it
//! is ready it draws its placeholder, or nothing and no space when it has none. Its first draw
//! starts the work, once: further draws while it runs start nothing. When the work is done, the
//! icon draws the result from then on and asks the window for one more draw.
//!
//! Ruwel runs the work on a thread of its own on desktop. The web has no threads, so there the first
//! draw queues the work and wakes the window, and the next `Icons::poll` runs it in place.
//!
//! Every window that draws the icon while it is not ready waits for it, and the end of the work
//! wakes all of them, whichever window started it. A draw decides by what it read: if it read the
//! placeholder, it waits, even when the result lands during that draw. A window that closes while it
//! waits is woken harmlessly. If the work panics, the icon keeps its placeholder, as the platform's
//! does when its evaluator throws.
use super::layers::IconLayer;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Evaluator = Box<dyn FnOnce() -> Vec<IconLayer> + Send>;

struct Inner {
    id: u64,
    placeholder: Option<Vec<IconLayer>>,
    resolved: Mutex<Option<Vec<IconLayer>>>,
    evaluator: Mutex<Option<Evaluator>>,
    /// The windows waiting for the result: each one's ready flag and waker.
    observers: Mutex<Vec<(Arc<AtomicBool>, rune::Waker)>>,
}

/// A deferred icon (`deferredIconDescriptor(placeholder) { ... }`). Clones share the icon, its work
/// and its result. Draw it with `IconLayer::deferred`.
#[derive(Clone)]
pub struct DeferredIcon(Arc<Inner>);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl DeferredIcon {
    /// An icon whose layers `evaluate` works out, showing `placeholder` until then.
    pub fn new(placeholder: Option<Vec<IconLayer>>, evaluate: impl FnOnce() -> Vec<IconLayer> + Send + 'static) -> DeferredIcon {
        DeferredIcon(Arc::new(Inner {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            placeholder,
            resolved: Mutex::new(None),
            evaluator: Mutex::new(Some(Box::new(evaluate))),
            observers: Mutex::new(Vec::new()),
        }))
    }

    /// Whether the work is done.
    pub fn is_done(&self) -> bool { self.0.resolved.lock().is_ok_and(|r| r.is_some()) }

    /// The layers it draws now: the result once it is done, else the placeholder.
    pub fn current(&self) -> Option<Vec<IconLayer>> { self.read().0 }

    /// What it draws now and whether that is the result, read under one lock, so a result that
    /// lands just after is not missed by a draw that read the placeholder.
    pub fn read(&self) -> (Option<Vec<IconLayer>>, bool) {
        match self.0.resolved.lock().ok().and_then(|r| r.clone()) {
            Some(result) => (Some(result), true),
            None => (self.0.placeholder.clone(), false),
        }
    }

    /// Takes the work, the first time only.
    pub(crate) fn take_work(&self) -> Option<Evaluator> { self.0.evaluator.lock().ok()?.take() }

    /// Does the work now, on this thread, unless it has already started. For a test or a snapshot,
    /// which must not depend on when a worker thread finishes.
    pub fn finish_now(&self) {
        if let Some(work) = self.take_work() { self.finish(work()) }
    }

    /// Whether the work has not been taken yet.
    fn has_work(&self) -> bool { self.0.evaluator.lock().is_ok_and(|e| e.is_some()) }

    /// Stores the result of the work and tells every window that waits for it.
    pub(crate) fn finish(&self, layers: Vec<IconLayer>) {
        if let Ok(mut r) = self.0.resolved.lock() { *r = Some(layers) }
        let waiting = self.0.observers.lock().map(|mut o| std::mem::take(&mut *o)).unwrap_or_default();
        for (ready, waker) in waiting { ready.store(true, Ordering::SeqCst); waker() }
    }

    /// Asks to be told when the result is ready: `ready` is set and `waker` called. A window that
    /// asks again is told once. If the result is already there, it is told now. The list is
    /// locked while it checks, so a result that lands meanwhile still reaches it.
    pub(crate) fn observe(&self, ready: &Arc<AtomicBool>, waker: &rune::Waker) {
        let Ok(mut observers) = self.0.observers.lock() else { return };
        if self.is_done() { ready.store(true, Ordering::SeqCst); waker(); return }
        if !observers.iter().any(|(r, _)| Arc::ptr_eq(r, ready)) { observers.push((ready.clone(), waker.clone())) }
    }
}

impl std::fmt::Debug for DeferredIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Its id only: an animation is keyed by its frames' text, which must not change when the
        // work completes.
        write!(f, "DeferredIcon({})", self.0.id)
    }
}

impl PartialEq for DeferredIcon {
    fn eq(&self, other: &DeferredIcon) -> bool { Arc::ptr_eq(&self.0, &other.0) }
}

/// Runs deferred work and tells the icons when a result is ready. `in_place` runs the work in
/// `run_pending` instead of on a thread: always on the web, and in tests of the web's path.
#[derive(Clone)]
pub(crate) struct Resolver { pub done: Arc<AtomicBool>, pub waker: rune::Waker, pub in_place: bool }

impl Resolver {
    /// Waits for the icon's result, and starts its work if no window has started it yet: on a
    /// thread on desktop, or queued in `pending` for the next poll on the web. Every window that
    /// draws the icon waits for it, so each one hears when the shared work is done.
    pub(crate) fn start(&self, icon: &DeferredIcon, pending: &std::cell::RefCell<Vec<DeferredIcon>>) {
        icon.observe(&self.done, &self.waker);
        if self.in_place {
            // Queued once, and the window woken so that a poll comes to run it.
            if icon.has_work() && !pending.borrow().contains(icon) {
                pending.borrow_mut().push(icon.clone());
                (self.waker)();
            }
            return;
        }
        let Some(work) = icon.take_work() else { return };
        let icon = icon.clone();
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || icon.finish(work()));
        #[cfg(target_arch = "wasm32")]
        icon.finish(work());
    }

    /// Runs the queued work in place (the web), and reports whether any result arrived since the
    /// last call.
    pub(crate) fn run_pending(&self, pending: &std::cell::RefCell<Vec<DeferredIcon>>) -> bool {
        // Taken out first, so that the work runs with the queue free.
        let queued: Vec<DeferredIcon> = pending.borrow_mut().drain(..).collect();
        for icon in queued {
            if let Some(work) = icon.take_work() { icon.finish(work()) }
        }
        self.done.swap(false, Ordering::SeqCst)
    }
}
