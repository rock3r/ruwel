//! [`ImageLoader`]: runs requests through the interceptor chain and the engine. Mirrors Coil
//! 3.2.0's `RealImageLoader.execute`.
//!
//! Requests run on the calling thread. #645 adds the dispatcher, cancellation and delivery to
//! windows.
use super::components::ComponentRegistry;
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
}

impl ImageLoaderBuilder {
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
        ImageLoader(Arc::new(Inner { components: self.components, interceptors: self.interceptors, memory_cache: self.memory_cache, listeners: self.listeners }))
    }
}

/// What [`ImageLoader::load_into`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStart {
    /// The slot already had an equal request. Nothing ran.
    Unchanged,
    /// The request ran under this generation of the slot.
    Started { generation: u64 },
}

impl ImageLoader {
    /// A loader with no components, no interceptors, no memory cache and no listener.
    pub fn builder() -> ImageLoaderBuilder {
        ImageLoaderBuilder { components: ComponentRegistry::new(), interceptors: Vec::new(), memory_cache: None, listeners: Arc::new(SharedListener(Arc::new(NoEvents))) }
    }

    /// A builder that starts from this loader's settings. Coil's `newBuilder`.
    pub fn new_builder(&self) -> ImageLoaderBuilder {
        ImageLoaderBuilder {
            components: self.0.components.clone(),
            interceptors: self.0.interceptors.clone(),
            memory_cache: self.0.memory_cache.clone(),
            listeners: self.0.listeners.clone(),
        }
    }

    pub fn components(&self) -> &ComponentRegistry { &self.0.components }
    pub fn memory_cache(&self) -> Option<&Arc<dyn MemoryCache>> { self.0.memory_cache.as_ref() }

    /// Runs `request` on the calling thread and returns its result.
    pub fn execute(&self, request: ImageRequest) -> ImageResult { self.run(request, None) }

    /// Runs `request` for `slot`, unless the slot already has an equal request. The slot gets the
    /// loading state and then the result, as a Coil `Target` would.
    pub fn load_into(&self, slot: &ImageSlot, request: ImageRequest) -> LoadStart {
        match slot.begin(&request) {
            None => LoadStart::Unchanged,
            Some(generation) => {
                self.run(request, Some((slot, generation)));
                LoadStart::Started { generation }
            }
        }
    }

    /// Coil's `RealImageLoader.execute` (`RealImageLoader.kt:92-164`).
    fn run(&self, request: ImageRequest, target: Option<(&ImageSlot, u64)>) -> ImageResult {
        let listener = self.0.listeners.create(&request);
        let listener: &dyn EventListener = &*listener;

        // Fail before starting if the data is null (`RealImageLoader.kt:107-110`).
        if matches!(request.data, ImageData::Null) {
            let result = ErrorResult { request, error: LoadError::NullData };
            return finish(ImageResult::Error(result), target, listener);
        }

        // The placeholder, then the start events (`RealImageLoader.kt:120-124`).
        let placeholder = match (&request.placeholder_memory_cache_key, self.memory_cache()) {
            (Some(key), Some(cache)) => cache.get(key).map(|v| v.image),
            _ => None,
        };
        let is_placeholder_cached = placeholder.is_some();
        if let Some((slot, generation)) = target {
            slot.start(generation, placeholder);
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
        let chain = Chain { loader: self, interceptors: &self.0.interceptors, index: 0, request, size, listener, is_placeholder_cached };
        finish(chain.proceed(), target, listener)
    }
}

/// Hands the result to the slot, then fires the success or error events
/// (`RealImageLoader.kt:145-149`, `175-206`).
fn finish(result: ImageResult, target: Option<(&ImageSlot, u64)>, listener: &dyn EventListener) -> ImageResult {
    if let Some((slot, generation)) = target {
        slot.finish(generation, &result);
    }
    match &result {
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
    result
}
