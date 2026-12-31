//! The dispatcher: runs requests off the UI thread, cancels them, and wakes every window when a
//! result lands (#645).
//!
//! - A queue of jobs, and at most `max_workers` worker tasks on `rune::task::spawn`. A worker takes
//!   jobs until the queue is empty, then ends. A new worker starts only while fewer than
//!   `max_workers` run, so a burst of requests never takes more of Rune's task threads than that.
//!   Rune's pool starts a new thread whenever every thread is busy (`rune-core/src/task/pool.rs`),
//!   so the limit is the dispatcher's job.
//! - A worker takes only a job that can run now. A job whose host has no room (#631) stays in the
//!   queue, and a worker never waits for another job.
//! - A request that waits for an equal one (#629) gives its worker's place and its host's place to
//!   other jobs, and takes them again before it goes on (`aside`).
//! - A cancelled job that is still queued becomes a cancel notice at the front of the queue. A
//!   worker fires its cancel events and moves on; the pipeline never runs.
//! - A memory cache hit on the fast path (#627) is in its slot before the job starts. Its job only
//!   fires the hit's events, so no user code runs in the view.
//! - Each window registers its waker. A worker calls every registered waker after it writes a
//!   slot.
//!
//! Coil 3.2.0 runs a request in a coroutine (`RealImageLoader.kt:64-72`). Its `Disposable`
//! (`request/Disposable.kt`) cancels the job, and a cancel fires `onCancel` on the event listener
//! and then on the request's listener (`RealImageLoader.kt:151-154`, `208-217`).
use super::listener::EventListenerFactory;
use super::request::ImageRequest;
use super::result::{ErrorResult, ImageResult, LoadError};
use super::slot::{ImageSlot, WeakSlot};
use super::ImageLoader;
use rune::Waker;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
#[cfg(not(target_arch = "wasm32"))]
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};

/// The default number of workers: 6 for the network, as [`HttpSettings`](super::HttpSettings)
/// allows, and 2 that stay free for local images. Rune limits the decodes that run at once on its
/// own (`DECODERS`, 4).
pub const DEFAULT_MAX_WORKERS: usize = 8;

/// How many requests for `http(s)` URLs run at once: in all, and for each host (#631).
#[derive(Clone, Copy)]
pub(super) struct NetworkLimits {
    pub(super) in_flight: usize,
    pub(super) per_host: usize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// A flag that says a request was cancelled. Fetchers and decoders that run for a long time read
/// it from [`Options::cancel`](super::Options::cancel) and stop early. Clones share the flag.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<CancelState>);

#[derive(Default)]
struct CancelState {
    cancelled: AtomicBool,
    on_cancel: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    /// The threads that wait in [`CancelToken::unparked_on_cancel`].
    parked: Mutex<Vec<std::thread::Thread>>,
}

impl CancelToken {
    pub fn new() -> Self { Self::default() }
    pub fn is_cancelled(&self) -> bool { self.0.cancelled.load(Ordering::Acquire) }
    pub(super) fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        let calls = std::mem::take(&mut *lock(&self.0.on_cancel));
        calls.into_iter().for_each(|call| call());
        for thread in lock(&self.0.parked).iter() {
            thread.unpark();
        }
    }
    /// Runs `call` when the request is cancelled, or at once if it was. It runs under the
    /// request's lock, so it must be short.
    pub(super) fn on_cancel(&self, call: impl FnOnce() + Send + 'static) {
        let mut calls = lock(&self.0.on_cancel);
        // `cancel` sets the flag before it takes the calls, so this call is not lost.
        if self.is_cancelled() {
            drop(calls);
            call();
        } else {
            calls.push(Box::new(call));
        }
    }
    /// Runs `wait` with the calling thread unparked by a cancel, for a wait that parks it, such
    /// as the decoder's wait for Rune's pixels.
    pub fn unparked_on_cancel<R>(&self, wait: impl FnOnce() -> R) -> R {
        /// Takes the thread off the list however `wait` ends, a panic included.
        struct Registered<'a>(&'a Mutex<Vec<std::thread::Thread>>, std::thread::ThreadId);
        impl Drop for Registered<'_> {
            fn drop(&mut self) { lock(self.0).retain(|t| t.id() != self.1); }
        }
        let me = std::thread::current();
        lock(&self.0.parked).push(me.clone());
        let _registered = Registered(&self.0.parked, me.id());
        wait()
    }
}

impl fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "CancelToken({})", self.is_cancelled()) }
}

/// Where a request is. One state machine for each request; every change goes through
/// [`Ticket::phase`]'s lock, in the order phase, then slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Queued,
    Running,
    /// The slot has the result; the success or error events still run. A cancel changes nothing
    /// now, but the request has not ended yet: Coil's job ends after its listeners.
    Delivering,
    Done,
    Cancelled,
}

/// What a handle and its job share.
pub(super) struct Ticket {
    phase: Mutex<Phase>,
    ended: Condvar,
    pub(super) token: CancelToken,
    /// The slot and generation the result goes to, if any.
    target: Option<(WeakSlot, u64)>,
    dispatcher: Weak<Dispatcher>,
    id: u64,
}

impl Ticket {
    /// The target slot and generation, while the app still holds the slot.
    ///
    /// Take it before the phase lock, and drop it only after the lock is released. While it is
    /// held, it can be the slot's last strong reference: dropping it then runs `SlotInner::drop`,
    /// which cancels the slot's request and takes a phase lock, perhaps this one.
    fn slot(&self) -> Option<(ImageSlot, u64)> { self.target.as_ref().and_then(|(s, g)| s.upgrade().map(|s| (s, *g))) }
    fn end(&self, phase: &mut MutexGuard<'_, Phase>, to: Phase) {
        **phase = to;
        self.ended.notify_all();
    }
}

/// Cancels a request, and tells whether it ended. Coil's `Disposable`. Clones share the request.
/// Dropping a handle does not cancel the request.
#[derive(Clone)]
pub struct RequestHandle(pub(super) Arc<Ticket>);

impl RequestHandle {
    /// Cancels the request. Coil's `Disposable.dispose`.
    ///
    /// - Queued: the request never runs. Its slot reports `Cancelled` at once, and a worker fires
    ///   the cancel events.
    /// - Running: its slot reports `Cancelled` at once. The worker sees the cancel at the next step,
    ///   drops the result and fires the cancel events.
    /// - Ended: nothing changes.
    pub fn cancel(&self) { cancel(&self.0) }

    /// True once the request was cancelled.
    pub fn is_cancelled(&self) -> bool { *lock(&self.0.phase) == Phase::Cancelled }

    /// True once the request ended or was cancelled. Coil's `Disposable.isDisposed`.
    pub fn is_disposed(&self) -> bool { matches!(*lock(&self.0.phase), Phase::Done | Phase::Cancelled) }

    /// The slot generation the request runs for, if it runs for a slot.
    pub fn generation(&self) -> Option<u64> { self.0.target.as_ref().map(|(_, g)| *g) }

    /// Blocks until the request ended or was cancelled. Not on the web, where the browser's thread
    /// must never wait, and not on the UI thread. Not on a worker either, for example in a fetcher:
    /// the request may wait for that worker's own. Use [`ImageLoader::execute`] there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(&self) {
        let mut phase = lock(&self.0.phase);
        while matches!(*phase, Phase::Queued | Phase::Running | Phase::Delivering) {
            phase = self.0.ended.wait(phase).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl fmt::Debug for RequestHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestHandle").field("id", &self.0.id).field("phase", &*lock(&self.0.phase)).finish()
    }
}

impl PartialEq for RequestHandle {
    fn eq(&self, other: &Self) -> bool { Arc::ptr_eq(&self.0, &other.0) }
}

/// What a job does.
enum Work {
    /// Run the pipeline.
    Run(ImageRequest),
    /// The request was cancelled while queued: fire its cancel events only.
    Notice(ImageRequest),
    /// A result already in its slot, a fast-path memory cache hit or the error of a request with
    /// no data: fire its events only.
    Events(Box<ImageResult>),
}

struct Job {
    ticket: Arc<Ticket>,
    work: Work,
    /// `execute`'s caller waits here for the result.
    reply: Option<Sender<ImageResult>>,
    /// The dispatchers whose workers wait for this job, through `execute`s from one worker to the
    /// next: the chain of the thread that queued it, for a job `execute` waits for; else none.
    chain: Vec<usize>,
    /// The host that the job loads from, which limits when it runs. `None` for a job that uses no
    /// network.
    host: Option<String>,
    loader: ImageLoader,
}

/// The host that `request` counts against. None on the web, where the browser limits its own
/// connections.
fn host(request: &ImageRequest) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return super::http::host(request);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = request;
        None
    }
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    /// Workers that run now.
    workers: usize,
    /// The most workers that ever ran at once.
    peak_workers: usize,
    /// The requests that run now, so that `shutdown` can cancel them.
    running: Vec<Arc<Ticket>>,
    /// How many running jobs load from each host.
    hosts: HashMap<String, usize>,
    /// The requests that wait aside.
    aside: usize,
    /// Those that want their place back, with the host they load from.
    returning: VecDeque<(u64, Option<String>)>,
    shut_down: bool,
    next_id: u64,
}

impl Queue {
    /// Takes the first job that can run now.
    fn take(&mut self, limits: NetworkLimits) -> Option<Job> {
        let index = self.jobs.iter().position(|job| self.has_room(&job.host, limits))?;
        let job = self.jobs.remove(index)?;
        self.occupy(&job.host);
        Some(job)
    }
    fn has_room(&self, host: &Option<String>, limits: NetworkLimits) -> bool {
        let room = || self.hosts.values().sum::<usize>() < limits.in_flight;
        host.as_ref().is_none_or(|h| self.hosts.get(h).is_none_or(|n| *n < limits.per_host) && room())
    }
    /// A worker starts to run, or goes on.
    fn start(&mut self) {
        self.workers += 1;
        self.peak_workers = self.peak_workers.max(self.workers);
    }
    /// A job that loads from `host` runs.
    fn occupy(&mut self, host: &Option<String>) {
        if let Some(host) = host {
            *self.hosts.entry(host.clone()).or_default() += 1;
        }
    }
    /// A job that loaded from `host` ended.
    fn release(&mut self, host: Option<String>) {
        if let Some(Entry::Occupied(mut entry)) = host.map(|h| self.hosts.entry(h)) {
            *entry.get_mut() -= 1;
            if *entry.get() == 0 {
                entry.remove();
            }
        }
    }
}

/// The queue, the worker count and the registered wakers of one loader.
pub(super) struct Dispatcher {
    queue: Mutex<Queue>,
    max_workers: usize,
    limits: NetworkLimits,
    /// A request aside got its place back.
    returned: Condvar,
    wakers: Mutex<Vec<(u64, Waker)>>,
    next_waker: Mutex<u64>,
    /// The loader's listener factory, for cancel notices.
    listeners: Arc<dyn EventListenerFactory>,
    /// Tests set it to act as if Rune had no task thread to give.
    #[cfg(test)]
    pub(super) fail_spawn: std::sync::atomic::AtomicBool,
}

thread_local! {
    /// On a dispatcher worker, the dispatchers whose requests wait for the one it runs, through
    /// `execute`s, and its own last; empty elsewhere. `execute` runs
    /// in place on a dispatcher in the chain, so that it never waits for a worker that waits for
    /// it, and queues on any other, which keeps that dispatcher's worker limit (#682).
    static CHAIN: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    /// On a worker, the host whose place its job holds.
    static HOST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The most requests that wait aside: each keeps one of Rune's task threads. More of them wait in
/// their place.
const MAX_ASIDE: usize = 64;

/// The calling thread's [`CHAIN`].
fn chain() -> Vec<usize> { CHAIN.with(|c| c.borrow().clone()) }

/// True on a worker that runs a request which another request waits for.
pub(super) fn is_nested() -> bool { CHAIN.with(|c| c.borrow().len() > 1) }

impl Dispatcher {
    pub(super) fn new(max_workers: usize, limits: NetworkLimits, listeners: Arc<dyn EventListenerFactory>) -> Arc<Self> {
        Arc::new(Dispatcher {
            queue: Mutex::default(),
            max_workers: max_workers.max(1),
            limits,
            returned: Condvar::new(),
            wakers: Mutex::default(),
            next_waker: Mutex::new(0),
            listeners,
            #[cfg(test)]
            fail_spawn: Default::default(),
        })
    }

    pub(super) fn max_workers(&self) -> usize { self.max_workers }
    pub(super) fn peak_workers(&self) -> usize { lock(&self.queue).peak_workers }
    pub(super) fn is_shut_down(&self) -> bool { lock(&self.queue).shut_down }

    /// Queues `request`, and starts a worker if fewer than the limit run.
    pub(super) fn enqueue(
        self: &Arc<Self>,
        loader: &ImageLoader,
        request: ImageRequest,
        target: Option<(&ImageSlot, u64)>,
        reply: Option<Sender<ImageResult>>,
    ) -> RequestHandle {
        let mut q = lock(&self.queue);
        q.next_id += 1;
        // After `shutdown`, a request is cancelled at once, as in a cancelled Coil scope: it is
        // queued as a notice, so a worker fires its cancel events.
        let shut_down = q.shut_down;
        let ticket = Arc::new(Ticket {
            phase: Mutex::new(if shut_down { Phase::Cancelled } else { Phase::Queued }),
            ended: Condvar::new(),
            token: CancelToken::new(),
            target: target.map(|(slot, g)| (slot.downgrade(), g)),
            dispatcher: Arc::downgrade(self),
            id: q.next_id,
        });
        let mut wrote = false;
        let work = if shut_down {
            ticket.token.cancel();
            if let Some((slot, g)) = target {
                wrote = slot.cancelled(g);
            }
            Work::Notice(request)
        } else {
            Work::Run(request)
        };
        let host = match &work {
            Work::Run(request) => host(request),
            _ => None,
        };
        // Only a job someone waits for (`execute`) carries the caller's chain: a job a worker only
        // queues makes no worker wait, so it must keep every dispatcher's limit (#700 review).
        let chain = if reply.is_some() { chain() } else { Vec::new() };
        q.jobs.push_back(Job { ticket: ticket.clone(), work, reply, chain, host, loader: loader.clone() });
        // `start_worker` releases the queue lock, so the wake runs outside it.
        self.start_worker(q, loader);
        if wrote {
            self.wake_all();
        }
        RequestHandle(ticket)
    }

    /// Queues the events of a fast-path hit that `slot` already shows under `generation`. The
    /// request is delivering: a cancel changes nothing now.
    pub(super) fn enqueue_events(self: &Arc<Self>, loader: &ImageLoader, result: ImageResult, slot: &ImageSlot, generation: u64) -> RequestHandle {
        let mut q = lock(&self.queue);
        q.next_id += 1;
        let ticket = Arc::new(Ticket {
            phase: Mutex::new(Phase::Delivering),
            ended: Condvar::new(),
            token: CancelToken::new(),
            target: Some((slot.downgrade(), generation)),
            dispatcher: Arc::downgrade(self),
            id: q.next_id,
        });
        q.jobs.push_back(Job { ticket: ticket.clone(), work: Work::Events(Box::new(result)), reply: None, chain: Vec::new(), host: None, loader: loader.clone() });
        self.start_worker(q, loader);
        RequestHandle(ticket)
    }

    /// Starts one more worker, if fewer than the limit run and a job waits.
    fn start_worker(self: &Arc<Self>, mut q: MutexGuard<'_, Queue>, loader: &ImageLoader) {
        // Every running worker is busy: a worker ends as soon as it finds no job that can run.
        if q.workers >= self.max_workers {
            return;
        }
        q.start();
        drop(q);
        let (me, loader) = (self.clone(), loader.clone());
        #[cfg(test)]
        let spawned = if self.fail_spawn.load(Ordering::SeqCst) {
            Err(std::io::Error::other("test: no task thread"))
        } else {
            rune::task::spawn("ruwel image loader", move || me.work(&loader))
        };
        #[cfg(not(test))]
        let spawned = rune::task::spawn("ruwel image loader", move || me.work(&loader));
        if spawned.is_err() {
            // No thread to give. Another worker takes the job if one runs; otherwise the job ends
            // with an error, so that nobody waits for it for ever, and the windows show it.
            let mut q = lock(&self.queue);
            q.workers -= 1;
            if q.workers == 0 {
                let jobs: Vec<Job> = q.jobs.drain(..).collect();
                drop(q);
                let mut wrote = false;
                for job in jobs {
                    wrote |= fail_unstarted(&*self.listeners, job);
                }
                if wrote {
                    self.wake_all();
                }
            }
        }
    }

    /// A worker: takes jobs until none can run. The worker whose job gives a host room again
    /// takes the next job for it.
    fn work(self: &Arc<Self>, loader: &ImageLoader) {
        loop {
            let mut job = {
                let mut q = lock(&self.queue);
                // The worker gives its place back, to a request that returns if there is one.
                q.workers -= 1;
                self.admit(&mut q);
                let free = q.workers < self.max_workers;
                match free.then(|| q.take(self.limits)).flatten() {
                    Some(job) => {
                        q.start();
                        if matches!(job.work, Work::Run(_)) {
                            q.running.push(job.ticket.clone());
                        }
                        job
                    }
                    None => break,
                }
            };
            let ticket = job.ticket.clone();
            HOST.set(job.host.take());
            let mut chain = std::mem::take(&mut job.chain);
            chain.push(self.id());
            CHAIN.with(|c| *c.borrow_mut() = chain);
            run_job_caught(self, loader, job);
            CHAIN.with(|c| c.borrow_mut().clear());
            let mut q = lock(&self.queue);
            q.running.retain(|t| !Arc::ptr_eq(t, &ticket));
            q.release(HOST.take());
        }
    }

    /// Gives free places to the requests that return from aside, in their order.
    fn admit(&self, q: &mut Queue) {
        while q.workers < self.max_workers
            && let Some(i) = q.returning.iter().position(|(_, host)| q.has_room(host, self.limits))
        {
            let (_, host) = q.returning.remove(i).expect("found");
            q.start();
            q.occupy(&host);
            self.returned.notify_all();
        }
    }

    /// Runs `wait` on a worker, for a request that waits for another one. Until it returns, other
    /// jobs get the worker's place and its host's place. Then the request takes a worker's place
    /// again, and its host's only when `wait` gives `None`: it has to load the image itself.
    pub(super) fn aside<T>(self: &Arc<Self>, loader: &ImageLoader, wait: impl FnOnce() -> Option<T>) -> Option<T> {
        let mut q = lock(&self.queue);
        if q.aside >= MAX_ASIDE {
            drop(q);
            return wait();
        }
        q.aside += 1;
        q.workers -= 1;
        let host = HOST.take();
        q.release(host.clone());
        self.admit(&mut q);
        if !q.jobs.is_empty() {
            self.start_worker(q, loader);
        } else {
            drop(q);
        }
        let result = wait();
        let host = host.filter(|_| result.is_none());
        HOST.set(host.clone());
        let mut q = lock(&self.queue);
        q.next_id += 1;
        let id = q.next_id;
        q.returning.push_back((id, host));
        self.admit(&mut q);
        while q.returning.iter().any(|(i, _)| *i == id) {
            q = self.returned.wait(q).unwrap_or_else(|e| e.into_inner());
        }
        q.aside -= 1;
        result
    }

    /// This dispatcher's place in a [`CHAIN`].
    fn id(&self) -> usize { std::ptr::from_ref(self) as usize }

    /// True on a worker in whose chain this dispatcher is: on its own worker, or on one that its
    /// worker waits for.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn in_chain(&self) -> bool { CHAIN.with(|c| c.borrow().contains(&self.id())) }

    /// Runs `request` in place, on the calling thread, for `execute` on a worker, and for a request
    /// with no data on any thread. It still counts as a running request: `shutdown` cancels it, and
    /// after `shutdown` it does not start.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn run_in_place(self: &Arc<Self>, loader: &ImageLoader, request: ImageRequest) -> ImageResult {
        let ticket = {
            let mut q = lock(&self.queue);
            if q.shut_down {
                drop(q);
                fire_cancel(&*self.listeners, &request);
                return cancelled(request);
            }
            q.next_id += 1;
            let ticket = Arc::new(Ticket {
                phase: Mutex::new(Phase::Running),
                ended: Condvar::new(),
                token: CancelToken::new(),
                target: None,
                dispatcher: Arc::downgrade(self),
                id: q.next_id,
            });
            q.running.push(ticket.clone());
            ticket
        };
        let inside = self.in_chain();
        CHAIN.with(|c| c.borrow_mut().push(self.id()));
        let result = catch_unwind(AssertUnwindSafe(|| loader.run(request.clone(), &ticket)));
        CHAIN.with(|c| c.borrow_mut().pop());
        // A panic goes on to this loader's request that this one is inside. With none, it ends here.
        let result = result.or_else(|panic| if inside { Err(panic) } else { Ok(panicked(loader, request, &ticket)) });
        lock(&self.queue).running.retain(|t| !Arc::ptr_eq(t, &ticket));
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }

    /// Cancels every queued and running request. Later requests are cancelled at once.
    pub(super) fn shutdown(&self) {
        let tickets: Vec<Arc<Ticket>> = {
            let mut q = lock(&self.queue);
            q.shut_down = true;
            q.jobs.iter().filter(|j| matches!(j.work, Work::Run(_))).map(|j| j.ticket.clone()).chain(q.running.iter().cloned()).collect()
        };
        for ticket in tickets {
            cancel(&ticket);
        }
    }

    pub(super) fn register_waker(self: &Arc<Self>, waker: Waker) -> WakerRegistration {
        let id = {
            let mut next = lock(&self.next_waker);
            *next += 1;
            *next
        };
        lock(&self.wakers).push((id, waker));
        WakerRegistration { dispatcher: Arc::downgrade(self), id, window: super::async_image::Window::new() }
    }

    pub(super) fn waker_count(&self) -> usize { lock(&self.wakers).len() }

    /// Calls every registered waker, outside the lock.
    pub(super) fn wake_all(&self) {
        let wakers: Vec<Waker> = lock(&self.wakers).iter().map(|(_, w)| w.clone()).collect();
        for wake in wakers {
            wake();
        }
    }
}

/// A window's registration with the loader. Each window registers its own waker, because a Rune
/// waker wakes one window only. Dropping the registration removes the waker, and lets go of what the
/// window's presentations show.
#[must_use = "dropping the registration removes the waker"]
pub struct WakerRegistration {
    dispatcher: Weak<Dispatcher>,
    id: u64,
    window: super::async_image::Window,
}

impl WakerRegistration {
    pub(super) fn window(&self) -> &super::async_image::Window { &self.window }
}

impl Drop for WakerRegistration {
    fn drop(&mut self) {
        if let Some(d) = self.dispatcher.upgrade() {
            lock(&d.wakers).retain(|(id, _)| *id != self.id);
        }
    }
}

impl fmt::Debug for WakerRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "WakerRegistration({})", self.id) }
}

/// Runs one job on a worker. A panic in the app's code, such as a decoder or a listener, ends that
/// request only, with an error. The worker goes on, and gives the job's places back.
fn run_job_caught(dispatcher: &Arc<Dispatcher>, loader: &ImageLoader, job: Job) {
    let (ticket, reply) = (job.ticket.clone(), job.reply.clone());
    let request = match &job.work {
        Work::Run(request) => Some(request.clone()),
        Work::Notice(_) | Work::Events(_) => None,
    };
    if catch_unwind(AssertUnwindSafe(|| run_job(dispatcher, loader, job))).is_ok() {
        return;
    }
    match request {
        Some(request) => {
            let result = panicked(loader, request, &ticket);
            if let Some(reply) = reply {
                let _ = reply.send(result);
            }
        }
        None => end_panicked(&ticket),
    }
}

/// Ends a request whose code panicked, and returns its error. It fires the error events, unless the
/// request's result events had started.
fn panicked(loader: &ImageLoader, request: ImageRequest, ticket: &Ticket) -> ImageResult {
    let result = ImageResult::Error(ErrorResult { request, error: LoadError::Dispatch("the request's code panicked".into()) });
    let running = matches!(*lock(&ticket.phase), Phase::Running | Phase::Cancelled);
    // Its listeners can panic too.
    let failed = running.then(|| catch_unwind(AssertUnwindSafe(|| loader.fail(result.clone(), ticket))));
    end_panicked(ticket);
    failed.and_then(Result::ok).unwrap_or(result)
}

fn end_panicked(ticket: &Ticket) {
    let mut phase = lock(&ticket.phase);
    if *phase != Phase::Cancelled {
        ticket.end(&mut phase, Phase::Done);
    }
}

/// Runs one job on a worker.
fn run_job(dispatcher: &Arc<Dispatcher>, loader: &ImageLoader, job: Job) {
    let Job { ticket, work, reply, .. } = job;
    match work {
        Work::Notice(request) => {
            fire_cancel(&*dispatcher.listeners, &request);
            if let Some(reply) = reply {
                let _ = reply.send(cancelled(request));
            }
        }
        Work::Events(result) => {
            loader.replay(*result);
            delivered(&ticket);
        }
        Work::Run(request) => {
            {
                let mut phase = lock(&ticket.phase);
                if *phase != Phase::Queued {
                    // Cancelled after the pop: `cancel` found no queued job to turn into a notice,
                    // so this worker fires the cancel events.
                    drop(phase);
                    fire_cancel(&*dispatcher.listeners, &request);
                    if let Some(reply) = reply {
                        let _ = reply.send(cancelled(request));
                    }
                    return;
                }
                *phase = Phase::Running;
            }
            // The worker keeps the slot weakly while it runs, so that the app can drop it.
            let result = loader.run(request, &ticket);
            if let Some(reply) = reply {
                let _ = reply.send(result);
            }
        }
    }
}

/// Ends a running request: writes the slot and wakes the windows, unless the request was
/// cancelled. Returns false for a cancelled request; the caller then fires the cancel events in
/// place of the result's.
pub(super) fn complete(loader: &ImageLoader, ticket: &Ticket, result: &ImageResult) -> bool {
    let slot = ticket.slot();
    let wrote = {
        let mut phase = lock(&ticket.phase);
        if *phase == Phase::Cancelled {
            return false;
        }
        let wrote = slot.as_ref().is_some_and(|(slot, g)| slot.finish(*g, result));
        *phase = Phase::Delivering;
        wrote
    };
    drop(slot);
    if wrote {
        loader.wake_windows();
    }
    true
}

/// The success or error events ran: the request ended.
pub(super) fn delivered(ticket: &Ticket) {
    let mut phase = lock(&ticket.phase);
    ticket.end(&mut phase, Phase::Done);
}

/// The worker saw the cancel; it reports it the way every cancel ends.
pub(super) fn cancelled(request: ImageRequest) -> ImageResult { ImageResult::Error(ErrorResult { request, error: LoadError::Cancelled }) }

/// Fires the cancel events: the event listener first, then the request's listener
/// (`RealImageLoader.kt:208-217`).
pub(super) fn fire_cancel(listeners: &dyn EventListenerFactory, request: &ImageRequest) {
    listeners.create(request).on_cancel(request);
    if let Some(l) = &request.listener {
        l.on_cancel(request);
    }
}

fn cancel(ticket: &Arc<Ticket>) {
    let slot = ticket.slot();
    let mut phase = lock(&ticket.phase);
    let was = *phase;
    if !matches!(was, Phase::Queued | Phase::Running) {
        drop(phase);
        return;
    }
    ticket.token.cancel();
    ticket.end(&mut phase, Phase::Cancelled);
    let wrote = slot.as_ref().is_some_and(|(s, g)| s.cancelled(*g));
    drop(phase);
    // Before the queue lock: dropping the slot can cancel another request, which takes it.
    drop(slot);
    let Some(dispatcher) = ticket.dispatcher.upgrade() else { return };
    if was == Phase::Queued {
        // The job becomes a notice at the front of the queue: a worker fires the cancel events
        // next, and the pipeline never runs.
        let mut q = lock(&dispatcher.queue);
        if let Some(i) = q.jobs.iter().position(|j| Arc::ptr_eq(&j.ticket, ticket)) {
            let mut job = q.jobs.remove(i).expect("found");
            job.work = match job.work {
                Work::Run(r) | Work::Notice(r) => Work::Notice(r),
                events @ Work::Events(_) => events,
            };
            // A job that waited for its host can have no free worker. Any other queued job has one,
            // since a worker ends only when no job can run.
            let waited = job.host.take().map(|_| job.loader.clone());
            q.jobs.push_front(job);
            if let Some(loader) = waited {
                dispatcher.start_worker(q, &loader);
            }
        }
    }
    if wrote {
        dispatcher.wake_all();
    }
}

/// A job that no worker can run: it ends with an error, or a cancel notice with its cancel events
/// (#682). Returns whether it changed its slot.
fn fail_unstarted(listeners: &dyn EventListenerFactory, job: Job) -> bool {
    let Job { ticket, work, reply, .. } = job;
    let request = match work {
        Work::Run(r) => r,
        // Cancelled already, its slot too: it ends as every cancel does.
        Work::Notice(request) => {
            fire_cancel(listeners, &request);
            if let Some(reply) = reply {
                let _ = reply.send(cancelled(request));
            }
            return false;
        }
        // The slot already shows the result; only its events are lost.
        Work::Events(_) => {
            delivered(&ticket);
            return false;
        }
    };
    let error = LoadError::Dispatch("no task thread to run the request".into());
    let result = ImageResult::Error(ErrorResult { request, error });
    let slot = ticket.slot();
    let mut phase = lock(&ticket.phase);
    let mut wrote = false;
    if matches!(*phase, Phase::Queued | Phase::Running) {
        if let Some((slot, g)) = &slot {
            wrote = slot.finish(*g, &result);
        }
        ticket.end(&mut phase, Phase::Done);
    }
    drop(phase);
    drop(slot);
    if let Some(reply) = reply {
        let _ = reply.send(result);
    }
    wrote
}

/// Shows the loading state, unless the request was cancelled. Returns whether the slot changed.
pub(super) fn start(ticket: &Ticket, placeholder: Option<rune::Image>) -> bool {
    let slot = ticket.slot();
    let phase = lock(&ticket.phase);
    let wrote = *phase != Phase::Cancelled && slot.as_ref().is_some_and(|(slot, g)| slot.start(*g, placeholder));
    drop(phase);
    drop(slot);
    wrote
}
