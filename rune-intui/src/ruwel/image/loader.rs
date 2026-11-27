//! [`ImageLoader`]: runs requests through the interceptor chain and the engine. Mirrors Coil
//! 3.2.0's `RealImageLoader.execute`.
//!
//! Requests run on the loader's workers (`dispatch.rs`, #645): `enqueue` and `load_into` return at
//! once, and `execute` waits for its result on a native task thread.
use super::components::ComponentRegistry;
use super::dispatch::{self, DEFAULT_MAX_WORKERS, Dispatcher, RequestHandle, Ticket, WakerRegistration};
use super::intercept::{Chain, Interceptor};
use super::listener::{EventListener, EventListenerFactory, NoEvents, SharedListener};
use super::memory::MemoryCache;
use super::request::{ImageData, ImageRequest};
use super::result::{ErrorResult, ImageResult, LoadError};
use super::slot::ImageSlot;
use std::sync::Arc;

struct Inner {
    components: ComponentRegistry,
    interceptors: Vec<Arc<dyn Interceptor>>,
    memory_cache: Option<Arc<dyn MemoryCache>>,
    listeners: Arc<dyn EventListenerFactory>,
    dispatcher: Arc<Dispatcher>,
}

/// Loads images. One loader serves the whole app; clones share it. Coil's `ImageLoader`.
#[derive(Clone)]
pub struct ImageLoader(Arc<Inner>);

/// Builds an [`ImageLoader`]. Coil's `ImageLoader.Builder`.
pub struct ImageLoaderBuilder {
    components: ComponentRegistry,
    interceptors: Vec<Arc<dyn Interceptor>>,
    memory_cache: Option<Arc<dyn MemoryCache>>,
    listeners: Arc<dyn EventListenerFactory>,
    max_workers: usize,
}

impl ImageLoaderBuilder {
    /// How many requests run at once, each on one of Rune's task threads. The default is
    /// [`DEFAULT_MAX_WORKERS`].
    pub fn max_workers(mut self, n: usize) -> Self {
        self.max_workers = n.max(1);
        self
    }
    /// The mappers, keyers, fetcher factories and decoder factories.
    pub fn components(mut self, components: ComponentRegistry) -> Self {
        self.components = components;
        self
    }
    /// Adds an interceptor. Interceptors run in the order they were added, before the engine.
    pub fn interceptor(mut self, interceptor: impl Interceptor + 'static) -> Self {
        self.interceptors.push(Arc::new(interceptor));
        self
    }
    /// The memory cache. #627 adds Ruwel's own cache and makes it the default.
    pub fn memory_cache(mut self, cache: Arc<dyn MemoryCache>) -> Self {
        self.memory_cache = Some(cache);
        self
    }
    /// One listener for every request.
    pub fn event_listener(mut self, listener: Arc<dyn EventListener>) -> Self {
        self.listeners = Arc::new(SharedListener(listener));
        self
    }
    /// A factory that makes one listener for each request.
    pub fn event_listener_factory(mut self, factory: impl EventListenerFactory + 'static) -> Self {
        self.listeners = Arc::new(factory);
        self
    }
    pub fn build(self) -> ImageLoader {
        let dispatcher = Dispatcher::new(self.max_workers, self.listeners.clone());
        ImageLoader(Arc::new(Inner { components: self.components, interceptors: self.interceptors, memory_cache: self.memory_cache, listeners: self.listeners, dispatcher }))
    }
}

/// What [`ImageLoader::load_into`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadStart {
    /// The slot already had an equal request. Nothing started.
    Unchanged,
    /// The request was queued under this generation of the slot.
    Started { generation: u64, handle: RequestHandle },
}

impl LoadStart {
    /// The new generation, if a request started.
    pub fn generation(&self) -> Option<u64> {
        match self {
            LoadStart::Unchanged => None,
            LoadStart::Started { generation, .. } => Some(*generation),
        }
    }
    /// The new request's handle, if a request started.
    pub fn handle(&self) -> Option<&RequestHandle> {
        match self {
            LoadStart::Unchanged => None,
            LoadStart::Started { handle, .. } => Some(handle),
        }
    }
}

impl ImageLoader {
    /// A loader with no components, no interceptors, no memory cache and no listener.
    pub fn builder() -> ImageLoaderBuilder {
        ImageLoaderBuilder {
            components: ComponentRegistry::new(),
            interceptors: Vec::new(),
            memory_cache: None,
            listeners: Arc::new(SharedListener(Arc::new(NoEvents))),
            max_workers: DEFAULT_MAX_WORKERS,
        }
    }

    /// A builder that starts from this loader's settings. Coil's `newBuilder`. The new loader has
    /// its own queue and workers.
    pub fn new_builder(&self) -> ImageLoaderBuilder {
        ImageLoaderBuilder {
            components: self.0.components.clone(),
            interceptors: self.0.interceptors.clone(),
            memory_cache: self.0.memory_cache.clone(),
            listeners: self.0.listeners.clone(),
            max_workers: self.0.dispatcher.max_workers(),
        }
    }

    pub fn components(&self) -> &ComponentRegistry { &self.0.components }
    pub fn memory_cache(&self) -> Option<&Arc<dyn MemoryCache>> { self.0.memory_cache.as_ref() }

    /// How many requests run at once.
    pub fn max_workers(&self) -> usize { self.0.dispatcher.max_workers() }

    /// The most workers that ever ran at once. Never more than [`max_workers`](Self::max_workers).
    pub fn peak_workers(&self) -> usize { self.0.dispatcher.peak_workers() }

    /// Queues `request` and returns at once. Coil's `enqueue`. The handle cancels it.
    pub fn enqueue(&self, request: ImageRequest) -> RequestHandle { self.0.dispatcher.enqueue(self, request, None, None) }

    /// Runs `request` on a worker and waits for its result. Coil's `execute`. Call it from a task
    /// thread, never from the UI thread. Called from a worker (an interceptor or a fetcher), it
    /// runs in place, so that it never waits for a worker that it holds itself. A cancelled request
    /// ends with [`LoadError::Cancelled`]. Not on the web, where nothing may block.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn execute(&self, request: ImageRequest) -> ImageResult {
        if dispatch::on_worker() {
            return self.0.dispatcher.run_in_place(self, request);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let keep = request.clone();
        self.0.dispatcher.enqueue(self, request, None, Some(tx));
        rx.recv().unwrap_or_else(|_| dispatch::cancelled(keep))
    }

    /// Queues `request` for `slot`, unless the slot already has an equal request, and returns at
    /// once. A new request cancels the slot's old one. A worker writes the loading state and then
    /// the result into the slot, as a Coil `Target` gets them, and wakes every registered window.
    pub fn load_into(&self, slot: &ImageSlot, request: ImageRequest) -> LoadStart {
        let retry = !self.is_shut_down();
        let started = slot.begin_with(&request, retry, |generation| self.0.dispatcher.enqueue(self, request.clone(), Some((slot, generation)), None));
        match started {
            None => LoadStart::Unchanged,
            Some((generation, handle)) => LoadStart::Started { generation, handle },
        }
    }

    /// Registers a window's waker. A worker calls every registered waker after it changes a slot,
    /// so every window runs its views again. A Rune waker wakes one window, so each window
    /// registers its own, in its `AppSpec::setup`. Dropping the registration removes the waker.
    pub fn register_waker(&self, waker: rune::Waker) -> WakerRegistration { self.0.dispatcher.register_waker(waker) }

    /// How many wakers are registered.
    pub fn registered_wakers(&self) -> usize { self.0.dispatcher.waker_count() }

    /// Cancels every queued and running request. Requests made later are cancelled at once.
    /// Coil's `shutdown`.
    pub fn shutdown(&self) { self.0.dispatcher.shutdown() }

    /// True after [`shutdown`](Self::shutdown).
    pub fn is_shut_down(&self) -> bool { self.0.dispatcher.is_shut_down() }

    pub(super) fn wake_windows(&self) { self.0.dispatcher.wake_all() }

    /// Acts from now on as if Rune had no task thread to give.
    #[cfg(test)]
    pub(super) fn fail_spawns_for_test(&self) { self.0.dispatcher.fail_spawn.store(true, std::sync::atomic::Ordering::SeqCst) }

    /// Coil's `RealImageLoader.execute` (`RealImageLoader.kt:92-164`), on a worker.
    pub(super) fn run(&self, request: ImageRequest, ticket: &Ticket) -> ImageResult {
        let listener = self.0.listeners.create(&request);
        let listener: &dyn EventListener = &*listener;

        // Fail before starting if the data is null (`RealImageLoader.kt:107-110`).
        if matches!(request.data, ImageData::Null) {
            let result = ErrorResult { request, error: LoadError::NullData };
            return self.finish(ImageResult::Error(result), ticket, listener);
        }

        // The placeholder, then the start events (`RealImageLoader.kt:120-124`).
        let placeholder = match (&request.placeholder_memory_cache_key, self.memory_cache()) {
            (Some(key), Some(cache)) => cache.get(key).map(|v| v.image),
            _ => None,
        };
        let is_placeholder_cached = placeholder.is_some();
        if dispatch::start(ticket, placeholder) {
            self.wake_windows();
        }
        listener.on_start(&request);
        if let Some(l) = &request.listener {
            l.on_start(&request);
        }

        // Resolve the size (`RealImageLoader.kt:126-130`).
        listener.resolve_size_start(&request, &request.size);
        let size = request.size.resolve();
        listener.resolve_size_end(&request, size);

        // The interceptor chain, with the engine at its end (`RealImageLoader.kt:132-143`).
        let chain = Chain { loader: self, interceptors: &self.0.interceptors, index: 0, request, size, listener, is_placeholder_cached, cancel: &ticket.token };
        self.finish(chain.proceed(), ticket, listener)
    }

    /// Hands the result to the slot, then fires the success or error events
    /// (`RealImageLoader.kt:145-149`, `175-206`). A cancelled request fires the cancel events
    /// instead (`RealImageLoader.kt:151-154`, `208-217`), and its result is dropped.
    fn finish(&self, result: ImageResult, ticket: &Ticket, listener: &dyn EventListener) -> ImageResult {
        if !dispatch::complete(self, ticket, &result) {
            let request = result.request().clone();
            listener.on_cancel(&request);
            if let Some(l) = &request.listener {
                l.on_cancel(&request);
            }
            return dispatch::cancelled(request);
        }
        fire_result(&result, listener);
        dispatch::delivered(ticket);
        result
    }
}

/// Fires the success or error events (`RealImageLoader.kt:188-189`, `204-205`).
fn fire_result(result: &ImageResult, listener: &dyn EventListener) {
    match result {
        ImageResult::Success(s) => {
            listener.on_success(&s.request, s);
            if let Some(l) = &s.request.listener {
                l.on_success(&s.request, s);
            }
        }
        ImageResult::Error(e) => {
            listener.on_error(&e.request, e);
            if let Some(l) = &e.request.listener {
                l.on_error(&e.request, e);
            }
        }
    }
}
