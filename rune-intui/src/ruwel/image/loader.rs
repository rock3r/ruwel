//! [`ImageLoader`]: runs requests through the interceptor chain and the engine. Mirrors Coil
//! 3.2.0's `RealImageLoader.execute`.
//!
//! Requests run on the loader's workers (`dispatch.rs`, #645): `enqueue` and `load_into` return at
//! once, and `execute` waits for its result on a native task thread. `load_into` shows a memory
//! cache hit at once on a narrow fast path (#627, `fast_hit`).
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::components::ComponentRegistry;
use super::dispatch::{self, DEFAULT_MAX_WORKERS, Dispatcher, NetworkLimits, RequestHandle, Ticket, WakerRegistration};
use super::flight::{Flights, InFlight};
use super::intercept::{self, Chain, Interceptor};
use super::listener::{EventListener, EventListenerFactory, NoEvents, SharedListener};
use super::memory::{self, MemoryCache, RealMemoryCache, TryGet};
use super::request::{CachePolicy, ImageData, ImageRequest, Options, SizeSpec};
use super::result::{ErrorResult, ImageResult, LoadError, SuccessResult};
use super::slot::ImageSlot;
use std::sync::Arc;

struct Inner {
    components: ComponentRegistry,
    interceptors: Vec<Arc<dyn Interceptor>>,
    memory_cache: Option<Arc<dyn MemoryCache>>,
    listeners: Arc<dyn EventListenerFactory>,
    dispatcher: Arc<Dispatcher>,
    flights: Arc<Flights>,
    #[cfg(not(target_arch = "wasm32"))]
    http: Arc<super::http::HttpClient>,
    #[cfg(not(target_arch = "wasm32"))]
    disk_cache: Option<super::DiskStore>,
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
    #[cfg(not(target_arch = "wasm32"))]
    http: super::HttpSettings,
    #[cfg(not(target_arch = "wasm32"))]
    disk_cache: Option<super::DiskStore>,
}

impl ImageLoaderBuilder {
    /// How many requests run at once, each on one of Rune's task threads. The default is
    /// [`DEFAULT_MAX_WORKERS`].
    pub fn max_workers(mut self, n: usize) -> Self {
        self.max_workers = n.max(1);
        self
    }
    /// How the loader uses the network: limits, proxy and certificates.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn http(mut self, settings: super::HttpSettings) -> Self {
        self.http = settings;
        self
    }
    /// The disk cache for `http(s)` responses. A loader has none by default. Coil's
    /// `ImageLoader.Builder.diskCache`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn disk_cache(mut self, store: super::DiskStore) -> Self {
        self.disk_cache = Some(store);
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
    /// The memory cache. The default is a [`RealMemoryCache`] of
    /// [`DEFAULT_MEMORY_CACHE_BYTES`](super::DEFAULT_MEMORY_CACHE_BYTES).
    pub fn memory_cache(mut self, cache: Arc<dyn MemoryCache>) -> Self {
        self.memory_cache = Some(cache);
        self
    }
    /// A [`RealMemoryCache`] whose strong level holds at most `bytes`.
    pub fn memory_cache_bytes(self, bytes: u64) -> Self { self.memory_cache(Arc::new(RealMemoryCache::new(bytes))) }
    /// No memory cache. Coil's `memoryCache(null)`.
    pub fn no_memory_cache(mut self) -> Self {
        self.memory_cache = None;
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
        #[cfg(not(target_arch = "wasm32"))]
        let limits = NetworkLimits { in_flight: self.http.max_in_flight, per_host: self.http.max_per_host };
        #[cfg(target_arch = "wasm32")]
        let limits = NetworkLimits { in_flight: usize::MAX, per_host: usize::MAX };
        let dispatcher = Dispatcher::new(self.max_workers, limits, self.listeners.clone());
        ImageLoader(Arc::new(Inner { components: self.components, interceptors: self.interceptors, memory_cache: self.memory_cache, listeners: self.listeners, dispatcher, flights: Arc::default(), #[cfg(not(target_arch = "wasm32"))] http: Arc::new(super::http::HttpClient::new(self.http)), #[cfg(not(target_arch = "wasm32"))] disk_cache: self.disk_cache }))
    }
}

/// What [`ImageLoader::load_into`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadStart {
    /// The slot already had an equal request. Nothing started.
    Unchanged,
    /// The request started under this generation of the slot. With `memory_cache_hit`, the slot
    /// already shows the image from the memory cache, and the handle only fires its events.
    Started { generation: u64, handle: RequestHandle, memory_cache_hit: bool },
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
    /// A loader with no components, no interceptors and no listener, and a memory cache of
    /// [`DEFAULT_MEMORY_CACHE_BYTES`](super::DEFAULT_MEMORY_CACHE_BYTES).
    pub fn builder() -> ImageLoaderBuilder {
        ImageLoaderBuilder {
            components: ComponentRegistry::new(),
            interceptors: Vec::new(),
            memory_cache: Some(Arc::new(RealMemoryCache::default())),
            listeners: Arc::new(SharedListener(Arc::new(NoEvents))),
            max_workers: DEFAULT_MAX_WORKERS,
            #[cfg(not(target_arch = "wasm32"))]
            http: super::HttpSettings::default(),
            #[cfg(not(target_arch = "wasm32"))]
            disk_cache: None,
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
            #[cfg(not(target_arch = "wasm32"))]
            http: self.0.http.settings.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            disk_cache: self.0.disk_cache.clone(),
        }
    }

    pub fn components(&self) -> &ComponentRegistry { &self.0.components }
    pub fn memory_cache(&self) -> Option<&Arc<dyn MemoryCache>> { self.0.memory_cache.as_ref() }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn disk_cache(&self) -> Option<&super::DiskStore> { self.0.disk_cache.as_ref() }

    /// The fetches and decodes that run now, with how many equal requests each one is for.
    pub fn in_flight(&self) -> Vec<InFlight> { self.0.flights.list() }
    pub(super) fn dispatcher(&self) -> &Arc<Dispatcher> { &self.0.dispatcher }
    pub(super) fn flights(&self) -> &Arc<Flights> { &self.0.flights }

    /// How many requests run at once.
    pub fn max_workers(&self) -> usize { self.0.dispatcher.max_workers() }

    /// The most workers that ever ran at once. Never more than [`max_workers`](Self::max_workers).
    pub fn peak_workers(&self) -> usize { self.0.dispatcher.peak_workers() }

    /// Queues `request` and returns at once. Coil's `enqueue`. The handle cancels it.
    pub fn enqueue(&self, request: ImageRequest) -> RequestHandle { self.0.dispatcher.enqueue(self, request, None, None) }

    /// Fills the memory cache before a view needs the image: runs `request` without a slot, as
    /// Coil's preloading recipe enqueues a request without a target. A view that later makes an
    /// equal request (data, size, scale and partition) finds the image in the memory cache, on the
    /// fast path when it can take it. The handle cancels it.
    pub fn preload(&self, request: ImageRequest) -> RequestHandle { self.enqueue(request) }

    /// Fills the disk cache before a view needs the image, as Coil's recipe does: runs `request`
    /// without a slot, with the memory cache off, so that it neither reads nor fills it, and with a
    /// [`BlackholeDecoderFactory`](super::BlackholeDecoderFactory), so that it fetches but skips the
    /// decode. It drops the request's transformations, which would have nothing to transform; the
    /// disk key does not depend on them. A view that later makes the request loads it from the
    /// disk. The handle cancels it.
    pub fn preload_to_disk(&self, request: ImageRequest) -> RequestHandle {
        let request = request.memory_cache_policy(CachePolicy::Disabled).decoder_factory(Arc::new(super::BlackholeDecoderFactory));
        self.enqueue(request.transformations([]))
    }

    /// Runs `request` on a worker and waits for its result. Coil's `execute`. Call it from a task
    /// thread, never from the UI thread. Called from one of this loader's workers (an interceptor
    /// or a fetcher), or from a worker that one of them waits for, it runs in place, so that it
    /// never waits for a worker that waits for it; from another loader's worker, it queues as any
    /// request does. A request with no data runs in place too, as it needs no worker (#770). A
    /// cancelled request ends with [`LoadError::Cancelled`]. Not on the web, where nothing may block.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn execute(&self, request: ImageRequest) -> ImageResult {
        if self.0.dispatcher.in_chain() || matches!(request.data, ImageData::Null) {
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
    ///
    /// A memory cache hit on the fast path is in the slot when this returns: see
    /// [`fast_hit`](Self::fast_hit). So is the error of a request with no data, which needs no
    /// worker in Coil either (#770).
    pub fn load_into(&self, slot: &ImageSlot, request: ImageRequest) -> LoadStart {
        let retry = !self.is_shut_down();
        let (mut wrote, mut memory_cache_hit) = (false, false);
        let started = slot.begin_with(&request, retry, |generation| {
            let ready = if retry && matches!(request.data, ImageData::Null) {
                Some(null_data(request.clone()))
            } else {
                self.fast_hit(&request).map(ImageResult::Success)
            };
            let Some(result) = ready else {
                return self.0.dispatcher.enqueue(self, request.clone(), Some((slot, generation)), None);
            };
            wrote = slot.finish(generation, &result);
            memory_cache_hit = wrote && matches!(result, ImageResult::Success(_));
            self.0.dispatcher.enqueue_events(self, result, slot, generation)
        });
        match started {
            None => LoadStart::Unchanged,
            Some((generation, handle)) => {
                if wrote {
                    self.wake_windows();
                }
                LoadStart::Started { generation, handle, memory_cache_hit }
            }
        }
    }

    /// The fast path (#625, "Memory cache hits in the first frame"): a memory cache hit that a view
    /// can show at once, because finding it runs no user code, does no I/O and never waits. It
    /// applies only when all of these hold:
    /// - the data is not null, and the loader has no interceptors and no mappers, and has not shut
    ///   down;
    /// - the size is fixed or original, and the memory cache policy allows reads;
    /// - the request has no private headers, no placeholder key, a partition from the app if it
    ///   sends cookies, and may use the memory cache;
    /// - the key needs no keyer of the app's, no file system call and no hash: the request gives
    ///   its own memory cache key, or the app added no keyer and the data is a URL, a resource or
    ///   an absolute file path without its modification time (not bytes or a `data:` URL);
    /// - the cache's lock is free: the view only tries it;
    /// - the value has no varied headers, and is valid for the request's size and partition.
    ///
    /// Every other request goes to the queue.
    pub fn fast_hit(&self, request: &ImageRequest) -> Option<SuccessResult> {
        // Only a fixed or original size takes the fast path, as #625 asks.
        let (SizeSpec::Original | SizeSpec::Fixed(_)) = request.size else { return None };
        let size = request.size.resolve();
        let ready = !matches!(request.data, ImageData::Null)
            && self.0.interceptors.is_empty()
            && !self.0.components.has_mappers()
            && !self.is_shut_down()
            && request.memory_cache_policy.read_enabled()
            && !request.has_private_headers()
            && request.full_partition().names_its_session()
            && request.placeholder_memory_cache_key.is_none()
            && intercept::may_use_memory_cache(request);
        if !ready {
            return None;
        }
        let base = match &request.memory_cache_key {
            Some(key) => key.clone(),
            None if !self.0.components.has_keyers() => super::fetch::local_key(&request.data, &request.extras, false)?,
            None => return None,
        };
        let key = intercept::full_key(request, base, size);
        let TryGet::Hit(value) = self.memory_cache()?.try_get(&key) else { return None };
        if !value.vary.is_empty() || !memory::is_valid(request, &key, &value, size, request.scale) {
            return None;
        }
        Some(intercept::hit(request.clone(), Some(key), value, false))
    }

    /// Fires the events of a result that its slot already shows, on a worker: the events a queued
    /// request fires, in Coil's order, so a listener cannot tell the two apart. The error of a
    /// request with no data comes before every other event; a hit fires them all.
    pub(super) fn replay(&self, result: ImageResult) {
        let request = result.request().clone();
        let listener = self.0.listeners.create(&request);
        if matches!(result, ImageResult::Error(_)) {
            return fire_result(&result, &*listener);
        }
        listener.on_start(&request);
        if let Some(l) = &request.listener {
            l.on_start(&request);
        }
        listener.resolve_size_start(&request, &request.size);
        listener.resolve_size_end(&request, request.size.resolve());
        listener.map_start(&request, &request.data);
        listener.map_end(&request, &request.data);
        if request.memory_cache_key.is_none() {
            let options = Options::new(&request, request.size.resolve());
            listener.key_start(&request, &request.data);
            let key = self.0.components.key(&request.data, &options);
            listener.key_end(&request, key.as_deref());
        }
        fire_result(&result, &*listener);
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

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn http(&self) -> Arc<super::http::HttpClient> { self.0.http.clone() }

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
            return self.finish(null_data(request), ticket, listener);
        }

        // The placeholder, then the start events (`RealImageLoader.kt:120-124`).
        // The placeholder key is read in the request's own partition, so another user's image never
        // shows while this request loads (#627). One that sends cookies and names no session gets none.
        let placeholder = match (&request.placeholder_memory_cache_key, self.memory_cache()) {
            (Some(key), Some(cache)) if request.full_partition().names_its_session() => {
                let key = super::MemoryCacheKey { partition: request.full_partition().clone(), ..key.clone() };
                cache.get(&key).map(|v| v.image.clone())
            }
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

    /// Ends a request that panicked with `result`, and fires its error events.
    pub(super) fn fail(&self, result: ImageResult, ticket: &Ticket) -> ImageResult {
        let listener = self.0.listeners.create(result.request());
        self.finish(result, ticket, &*listener)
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

/// The result of a request with no data.
fn null_data(request: ImageRequest) -> ImageResult { ImageResult::Error(ErrorResult { request, error: LoadError::NullData }) }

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
