//! The interceptor chain and the engine at its end. Mirrors Coil 3.2.0's `Interceptor`,
//! `RealInterceptorChain` and `EngineInterceptor`.
//!
//! The chain runs the loader's interceptors in the order they were added. The engine runs after
//! the last one, so an interceptor wraps everything the engine does, memory cache hits included.
use super::ImageLoader;
use super::components::{DecodeResult, FetchResult, ImageSource, SourceFetchResult};
use super::listener::EventListener;
use super::memory::{MemoryCacheKey, MemoryCacheValue};
use super::request::{ImageData, ImageRequest, Options, Size};
use super::result::{DataSource, ErrorResult, ImageResult, LoadError, SuccessResult};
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

    // Map (`EngineInterceptor.kt:60-63`).
    listener.map_start(&request, &request.data);
    let mapped = loader.components().map(&request.data, &options);
    listener.map_end(&request, &mapped);

    // Key and read the memory cache (`EngineInterceptor.kt:65-72`).
    let cache_key = memory_cache_key(loader, &request, &mapped, &options, listener);
    let cached = match (&cache_key, loader.memory_cache()) {
        (Some(key), Some(cache)) if request.memory_cache_policy.read_enabled() => cache.get(key),
        _ => None,
    };
    if let Some(value) = cached {
        return ImageResult::Success(SuccessResult {
            image: value.image,
            request,
            data_source: DataSource::MemoryCache,
            memory_cache_key: cache_key,
            disk_cache_key: value.disk_cache_key,
            is_sampled: value.is_sampled,
            is_placeholder_cached,
            source_size: None,
            is_still_frame: false,
        });
    }

    // Fetch and decode (`EngineInterceptor.kt:74-77`).
    let executed = match execute(loader, &request, &mapped, &options, listener) {
        Ok(e) => e,
        Err(error) => return ImageResult::Error(ErrorResult { request, error }),
    };
    // A cancelled request writes nothing to the memory cache.
    if cancel.is_cancelled() {
        return cancelled(request);
    }

    // Write the memory cache (`MemoryCacheService.kt:198-218`).
    let stored = match (&cache_key, loader.memory_cache()) {
        (Some(key), Some(cache)) if request.memory_cache_policy.write_enabled() => {
            let value = MemoryCacheValue { image: executed.image.clone(), is_sampled: executed.is_sampled, disk_cache_key: executed.disk_cache_key.clone() };
            cache.set(key.clone(), value);
            true
        }
        _ => false,
    };
    ImageResult::Success(SuccessResult {
        image: executed.image,
        request,
        data_source: executed.data_source,
        memory_cache_key: cache_key.filter(|_| stored),
        disk_cache_key: executed.disk_cache_key,
        is_sampled: executed.is_sampled,
        is_placeholder_cached,
        source_size: executed.source_size,
        is_still_frame: executed.is_still_frame,
    })
}

/// The request's own key, or the keyers' key, with the key extras and the request's partition. A
/// request's own key skips the keyers and their events (`MemoryCacheService.kt:34-61`). Coil has
/// no partition; Ruwel adds it to every key, so requests in different partitions never share an
/// entry (#625, "Request identity and isolation").
fn memory_cache_key(loader: &ImageLoader, request: &ImageRequest, mapped: &ImageData, options: &Options, listener: &dyn EventListener) -> Option<MemoryCacheKey> {
    let extras = request.memory_cache_key_extras.clone();
    let partition = request.partition.clone();
    if let Some(key) = &request.memory_cache_key {
        return Some(MemoryCacheKey { key: key.clone(), extras, partition });
    }
    listener.key_start(request, mapped);
    let key = loader.components().key(mapped, options);
    listener.key_end(request, key.as_deref());
    key.map(|key| MemoryCacheKey { key, extras, partition })
}

/// The fetched and decoded image. Coil's `ExecuteResult`.
struct Executed {
    image: Image,
    is_sampled: bool,
    data_source: DataSource,
    disk_cache_key: Option<String>,
    source_size: Option<[u32; 2]>,
    is_still_frame: bool,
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
        FetchResult::Image { image, is_sampled, data_source } => Ok(Executed { image, is_sampled, data_source, disk_cache_key: None, source_size: None, is_still_frame: false }),
        FetchResult::Source(source) => decode(loader, components, request, mapped, &source, options, listener),
    }
    // #642 adds transformations here (`EngineInterceptor.kt:147-149`).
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
        if let Some(result) = result {
            break result;
        }
    };
    // Coil takes the disk cache key from a file source (`EngineInterceptor.kt:217`). #630 adds files.
    let disk_cache_key = match &source.source {
        ImageSource::Bytes(_) => None,
    };
    let DecodeResult { image, is_sampled, source_size, is_still_frame } = decoded;
    Ok(Executed { image, is_sampled, data_source: source.data_source, disk_cache_key, source_size, is_still_frame })
}
