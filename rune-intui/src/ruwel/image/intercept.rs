//! The interceptor chain and the engine at its end. Mirrors Coil 3.2.0's `Interceptor`,
//! `RealInterceptorChain` and `EngineInterceptor`.
//!
//! The chain runs the loader's interceptors in the order they were added. The engine runs after
//! the last one, so an interceptor wraps everything the engine does, memory cache hits included.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::ImageLoader;
use super::components::{DecodeResult, FetchResult, ImageSource, SourceFetchResult, UNSEEN_HEADERS, Vary};
use super::listener::EventListener;
use super::memory::{self, EXTRA_ANIMATED, EXTRA_DECODER, EXTRA_FETCHER, MemoryCacheKey, MemoryCacheValue, VaryHashes};
use super::request::{ImageData, ImageRequest, Options, Size};
use super::result::{DataSource, ErrorResult, ImageResult, LoadError, SuccessResult};
use super::transform;
use rune::Image;
use std::sync::Arc;

/// Watches, changes or answers requests. Coil's `Interceptor`.
///
/// An interceptor calls [`Chain::proceed`] to run the rest of the chain, or returns its own
/// result without it. It can change the request with [`Chain::with_request`] and the size with
/// [`Chain::with_size`] first.
pub trait Interceptor: Send + Sync {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult;
}

/// One interceptor's view of the request. Coil's `Interceptor.Chain`.
pub struct Chain<'a> {
    pub(crate) loader: &'a ImageLoader,
    pub(crate) interceptors: &'a [Arc<dyn Interceptor>],
    pub(crate) index: usize,
    pub(crate) request: ImageRequest,
    pub(crate) size: Size,
    pub(crate) listener: &'a dyn EventListener,
    pub(crate) is_placeholder_cached: bool,
    pub(crate) cancel: &'a super::CancelToken,
}

impl<'a> Chain<'a> {
    /// The request as it is now.
    pub fn request(&self) -> &ImageRequest { &self.request }
    /// The resolved size.
    pub fn size(&self) -> Size { self.size }
    /// The loader that runs the request.
    pub fn loader(&self) -> &ImageLoader { self.loader }
    /// The request's event listener.
    pub fn event_listener(&self) -> &dyn EventListener { self.listener }
    /// True once the request was cancelled. An interceptor that waits or loops checks it.
    pub fn is_cancelled(&self) -> bool { self.cancel.is_cancelled() }

    /// The chain with `request` in place of the current request.
    pub fn with_request(mut self, request: ImageRequest) -> Self {
        self.request = request;
        self
    }
    /// The chain with `size` in place of the resolved size.
    pub fn with_size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Runs the next interceptor, or the engine after the last one (`RealInterceptorChain.kt:28-34`).
    pub fn proceed(self) -> ImageResult {
        // Coil checks that an interceptor did not set the data to null (`RealInterceptorChain.kt:40-42`).
        if matches!(self.request.data, ImageData::Null) {
            let error = LoadError::Interceptor("an interceptor cannot set the request's data to null".into());
            return ImageResult::Error(ErrorResult { request: self.request, error });
        }
        match self.interceptors.get(self.index) {
            Some(interceptor) => {
                let next = Chain { index: self.index + 1, ..self };
                interceptor.intercept(next)
            }
            None => engine(self),
        }
    }
}

/// Map, key, read the memory cache, and on a miss fetch, decode and write the memory cache
/// (`EngineInterceptor.kt:51-103`).
fn engine(chain: Chain<'_>) -> ImageResult {
    let Chain { loader, request, size, listener, is_placeholder_cached, cancel, .. } = chain;
    let mut options = Options::new(&request, size);
    options.cancel = cancel.clone();
    // Each step starts only if the request was not cancelled (#645). Coil's coroutine stops at its
    // next suspension point.
    let cancelled = |request: ImageRequest| ImageResult::Error(ErrorResult { request, error: LoadError::Cancelled });
    if cancel.is_cancelled() {
        return cancelled(request);
    }

    // Ruwel cannot see the browser's cookies, so the app must name their session (#637). This comes
    // before the memory cache and the merging, so no request gets past it.
    if !request.full_partition().names_its_session() {
        return ImageResult::Error(ErrorResult { request, error: LoadError::CredentialsWithoutPartition });
    }

    // An empty list of widths has no source to pick (#637).
    if matches!(&request.data, ImageData::Widths(widths) if widths.is_empty()) {
        return ImageResult::Error(ErrorResult { request, error: LoadError::NoWidths });
    }

    // Map (`EngineInterceptor.kt:60-63`).
    listener.map_start(&request, &request.data);
    let mapped = loader.components().map(&request.data, &options);
    listener.map_end(&request, &mapped);

    // Key and read the memory cache (`EngineInterceptor.kt:65-72`, `MemoryCacheService.kt:64-72`).
    let cache_key = memory_cache_key(loader, &request, &mapped, &options, listener);
    let cached = match (&cache_key, loader.memory_cache()) {
        (Some(key), Some(cache)) if request.memory_cache_policy.read_enabled() => {
            cache.get(key).filter(|value| memory::is_valid(&request, key, value, size, request.scale))
        }
        _ => None,
    };
    if let Some(value) = cached {
        return ImageResult::Success(hit(request, cache_key, value, is_placeholder_cached));
    }

    // Fetch and decode (`EngineInterceptor.kt:74-77`).
    // Equal requests share this work (#629), if they may use the caches.
    let work = |options: &Options| execute(loader, &request, &mapped, options, listener);
    let executed = match &cache_key {
        Some(key) if request.is_safe() => super::flight::run(loader, super::flight::execution_key(&request, &mapped, size, key), &options, work),
        _ => work(&options),
    };
    let executed = match executed {
        Ok(e) => e,
        Err(error) => return ImageResult::Error(ErrorResult { request, error }),
    };
    // A cancelled request writes nothing to the memory cache.
    if cancel.is_cancelled() {
        return cancelled(request);
    }

    // Write the memory cache (`MemoryCacheService.kt:198-218`).
    let reusable = executed.is_reusable().then(|| match &executed.vary {
        Vary::Headers(names) => VaryHashes::of(&request, names),
        _ => VaryHashes::default(),
    });
    let stored = match (&cache_key, loader.memory_cache(), reusable) {
        (Some(key), Some(cache), Some(vary)) if request.memory_cache_policy.write_enabled() => {
            let value = Arc::new(MemoryCacheValue {
                image: executed.image.clone(),
                is_sampled: executed.is_sampled,
                disk_cache_key: executed.disk_cache_key.clone(),
                is_vector: executed.is_vector,
                is_animated: executed.is_animated,
                vary,
                source_size: executed.source_size,
                is_still_frame: executed.is_still_frame,
                source: executed.source,
            });
            cache.set(key.clone(), value.clone());
            Some(value)
        }
        _ => None,
    };
    ImageResult::Success(SuccessResult {
        image: executed.image,
        request,
        data_source: executed.data_source,
        memory_cache_key: cache_key.filter(|_| stored.is_some()),
        disk_cache_key: executed.disk_cache_key,
        is_sampled: executed.is_sampled,
        is_placeholder_cached,
        source_size: executed.source_size,
        is_still_frame: executed.is_still_frame,
        cache_hold: stored,
    })
}

/// A memory cache hit's result. Coil's `MemoryCacheService.newResult`.
pub(super) fn hit(request: ImageRequest, key: Option<MemoryCacheKey>, value: Arc<MemoryCacheValue>, is_placeholder_cached: bool) -> SuccessResult {
    SuccessResult {
        image: value.image.clone(),
        request,
        data_source: DataSource::MemoryCache,
        memory_cache_key: key,
        disk_cache_key: value.disk_cache_key.clone(),
        is_sampled: value.is_sampled,
        is_placeholder_cached,
        source_size: value.source_size,
        is_still_frame: value.is_still_frame,
        cache_hold: Some(value),
    }
}

/// True when `request` may read and write the memory cache. A request that gives its own memory
/// cache key always may. Otherwise it must be a `GET` with no body, and each of its own factories
/// must declare an identity (#625, "Request identity and isolation").
pub(super) fn may_use_memory_cache(request: &ImageRequest) -> bool {
    if request.memory_cache_key.is_some() {
        return true;
    }
    let declared_fetcher = request.fetcher_factory.as_ref().is_none_or(|f| f.identity().is_some());
    let declared_decoder = request.decoder_factory.as_ref().is_none_or(|f| f.identity().is_some());
    request.is_safe() && declared_fetcher && declared_decoder
}

/// The full key for `base`: the request's key extras, its own factories' declared identities, its
/// animation setting, its transformations and its partition. `size` is the resolved size. The engine and the fast path both build keys here.
pub(super) fn full_key(request: &ImageRequest, base: String, size: Size) -> MemoryCacheKey {
    let mut extras = request.memory_cache_key_extras.clone();
    if let Some(id) = request.fetcher_factory.as_ref().and_then(|f| f.identity()) {
        extras.insert(EXTRA_FETCHER.into(), id);
    }
    if let Some(id) = request.decoder_factory.as_ref().and_then(|f| f.identity()) {
        extras.insert(EXTRA_DECODER.into(), id);
    }
    if request.extras.get(&super::sizing::ANIMATE) {
        extras.insert(EXTRA_ANIMATED.into(), "true".into());
    }
    transform::add_key_extras(&mut extras, request, size);
    MemoryCacheKey { key: base, extras, partition: request.full_partition().clone() }
}

/// The request's own key, or the keyers' key, with the key extras and the request's partition. A
/// request's own key skips the keyers and their events (`MemoryCacheService.kt:34-61`). Coil has
/// no partition; Ruwel adds it to every key, so requests in different partitions never share an
/// entry (#625, "Request identity and isolation").
///
/// A request that may not use the memory cache (see [`may_use_memory_cache`]) gets no key and
/// fires no key events.
fn memory_cache_key(loader: &ImageLoader, request: &ImageRequest, mapped: &ImageData, options: &Options, listener: &dyn EventListener) -> Option<MemoryCacheKey> {
    if !may_use_memory_cache(request) {
        return None;
    }
    if let Some(key) = &request.memory_cache_key {
        return Some(full_key(request, key.clone(), options.size));
    }
    listener.key_start(request, mapped);
    let key = loader.components().key(mapped, options);
    listener.key_end(request, key.as_deref());
    key.map(|key| full_key(request, key, options.size))
}

/// The fetched and decoded image. Coil's `ExecuteResult`.
#[derive(Clone)]
pub(super) struct Executed {
    image: Image,
    is_sampled: bool,
    data_source: DataSource,
    disk_cache_key: Option<String>,
    source_size: Option<[u32; 2]>,
    source: Option<super::sizing::SourceInfo>,
    is_still_frame: bool,
    /// True when the image plays an animation.
    is_animated: bool,
    /// True for a vector source.
    is_vector: bool,
    vary: Vary,
}

impl Executed {
    /// Whether an equal request may get this result. A response that varies on every header, or on
    /// one that Ruwel cannot see, is never reused (#625).
    pub(super) fn is_reusable(&self) -> bool {
        match &self.vary {
            Vary::None => true,
            Vary::Any => false,
            Vary::Headers(names) => !names.iter().any(|n| UNSEEN_HEADERS.iter().any(|u| n.trim().eq_ignore_ascii_case(u))),
        }
    }
}

/// Fetch, then decode unless the fetcher returned an image (`EngineInterceptor.kt:105-151`).
fn execute(loader: &ImageLoader, request: &ImageRequest, mapped: &ImageData, options: &Options, listener: &dyn EventListener) -> Result<Executed, LoadError> {
    let own = request.fetcher_factory.is_some() || request.decoder_factory.is_some();
    let with_own;
    let components = if own {
        with_own = loader.components().with_first(request.fetcher_factory.as_ref(), request.decoder_factory.as_ref());
        &with_own
    } else {
        loader.components()
    };

    // Fetch: try each factory's fetcher until one returns a result (`EngineInterceptor.kt:153-184`).
    let mut start = 0;
    let fetched = loop {
        let Some((mut fetcher, index)) = components.new_fetcher(mapped, options, loader, start) else {
            return Err(LoadError::NoFetcher(format!("{mapped:?}")));
        };
        start = index + 1;
        if options.cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        listener.fetch_start(request, &*fetcher, options);
        let result = fetcher.fetch()?;
        listener.fetch_end(request, &*fetcher, options, result.as_ref());
        if let Some(result) = result {
            break result;
        }
    };

    match fetched {
        // A fetcher's own image does not say whether it plays. With animation on, the cache treats
        // it as animated, so it never counts bytes it cannot see (#627).
        FetchResult::Image { image, is_sampled, data_source } => {
            if !request.transformations.is_empty() {
                return Err(LoadError::Transform("the fetcher returned a decoded image, and transformations run while one decodes".into()));
            }
            let is_animated = request.extras.get(&super::sizing::ANIMATE);
            Ok(Executed { image, is_sampled, data_source, disk_cache_key: None, source_size: None, is_still_frame: false, is_animated, is_vector: false, vary: Vary::None, source: None })
        }
        FetchResult::Source(source) => decode(loader, components, request, mapped, &source, options, listener),
    }
}

/// Try each factory's decoder until one returns an image (`EngineInterceptor.kt:186-219`).
fn decode(
    loader: &ImageLoader,
    components: &super::ComponentRegistry,
    request: &ImageRequest,
    mapped: &ImageData,
    source: &SourceFetchResult,
    options: &Options,
    listener: &dyn EventListener,
) -> Result<Executed, LoadError> {
    let mut start = 0;
    let decoded = loop {
        let Some((mut decoder, index)) = components.new_decoder(source, options, loader, start) else {
            return Err(LoadError::NoDecoder(format!("{mapped:?}")));
        };
        start = index + 1;
        if options.cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        listener.decode_start(request, &*decoder, options);
        let result = decoder.decode()?;
        listener.decode_end(request, &*decoder, options, result.as_ref());
        let Some(result) = result else { continue };
        // Coil transforms the image here (`EngineInterceptor.kt:147-149`). The decoder already has
        // (#709), so both events fire now, once, whatever decoders declined before.
        if !request.transformations.is_empty() {
            if !result.is_transformed {
                return Err(LoadError::Transform(format!("{} does not run transformations", decoder.name())));
            }
            listener.transform_start(request);
            listener.transform_end(request, &result.image);
        }
        break result;
    };
    // Coil takes the disk cache key from a file source (`EngineInterceptor.kt:217`). Its file
    // fetchers give none, and Ruwel's reads a file into bytes (#630). The disk cache (#632) adds it.
    let disk_cache_key = match &source.source {
        ImageSource::Bytes(_) => None,
    };
    let ImageSource::Bytes(bytes) = &source.source;
    let is_vector = super::sizing::is_svg_mime(source.mime_type.as_deref()) || super::sizing::sniff_svg(bytes);
    let DecodeResult { image, is_sampled, source_size, is_still_frame, is_animated, source: planned, .. } = decoded;
    Ok(Executed { image, is_sampled, data_source: source.data_source, disk_cache_key, source_size, is_still_frame, is_animated, is_vector, vary: source.vary.clone(), source: planned })
}
