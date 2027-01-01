//! What a request ends with: [`ImageResult`], [`DataSource`] and [`LoadError`]. Mirrors Coil
//! 3.2.0's `SuccessResult`, `ErrorResult` and `DataSource`.
use super::memory::{MemoryCacheKey, MemoryCacheValue};
use std::sync::Arc;
use super::request::ImageRequest;
use rune::Image;
use std::fmt;

/// Where an image came from. Coil's `DataSource`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataSource {
    /// The loader's memory cache.
    MemoryCache,
    /// Data that was already in memory, such as bytes.
    Memory,
    /// The disk, or a disk cache.
    Disk,
    /// The network.
    Network,
}

/// Why a request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoadError {
    /// The request had no data (Coil's `NullRequestDataException`).
    NullData,
    /// No fetcher factory made a fetcher that returned a result for this data. Coil's "Unable to
    /// create a fetcher that supports" (`EngineInterceptor.kt:164`).
    NoFetcher(String),
    /// No decoder factory made a decoder that returned a result. Coil's "Unable to create a decoder
    /// that supports" (`EngineInterceptor.kt:198`).
    NoDecoder(String),
    /// A fetcher failed.
    Fetch(String),
    /// The server answered with this status, which is not 2xx (#631). Coil's `HttpException`.
    HttpStatus(u16),
    /// The request's network policy forbids the network (#631).
    NetworkDisabled,
    /// The file or resource does not exist (#630). [`LoadError::is_not_found`] is true for it.
    NotFound(String),
    /// A decoder failed.
    Decode(String),
    /// The request has transformations, but the fetcher or the decoder that made the image did not
    /// run them (#709).
    Transform(String),
    /// An interceptor broke a rule of the chain, such as setting the data to null.
    Interceptor(String),
    /// The request was cancelled, or the loader shut down. Only `execute` returns it; Coil throws a
    /// `CancellationException` there instead. A slot reports `ImageState::Cancelled`.
    Cancelled,
    /// The request's list of widths ([`ImageData::Widths`]) is empty (#637).
    ///
    /// [`ImageData::Widths`]: super::ImageData::Widths
    NoWidths,
    /// The request sends the browser's cookies, and the app gave it no partition (#637). See
    /// [`ImageRequest::web_credentials`].
    CredentialsWithoutPartition,
    /// The dispatcher had no task thread to run the request on, or the app's code, such as a decoder,
    /// panicked while the request ran.
    Dispatch(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NullData => write!(f, "the request has no data"),
            LoadError::NoFetcher(data) => write!(f, "unable to create a fetcher that supports {data}"),
            LoadError::NoDecoder(data) => write!(f, "unable to create a decoder that supports {data}"),
            LoadError::Fetch(m) => write!(f, "fetch failed: {m}"),
            LoadError::HttpStatus(status) => write!(f, "the server answered with status {status}"),
            LoadError::NetworkDisabled => write!(f, "the request does not allow the network"),
            LoadError::NotFound(what) => write!(f, "not found: {what}"),
            LoadError::Decode(m) => write!(f, "decode failed: {m}"),
            LoadError::Transform(m) => write!(f, "transform failed: {m}"),
            LoadError::Interceptor(m) => write!(f, "interceptor error: {m}"),
            LoadError::Cancelled => write!(f, "the request was cancelled"),
            LoadError::NoWidths => write!(f, "the request's list of widths is empty"),
            LoadError::CredentialsWithoutPartition => write!(f, "a request with web_credentials needs a partition that names the session"),
            LoadError::Dispatch(m) => write!(f, "dispatch failed: {m}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl LoadError {
    /// True when the data does not exist: a missing file or resource. Coil throws a
    /// `FileNotFoundException` there.
    pub fn is_not_found(&self) -> bool { matches!(self, LoadError::NotFound(_)) }
}

/// A request that loaded. Coil's `SuccessResult`.
#[derive(Clone, Debug)]
pub struct SuccessResult {
    pub image: Image,
    /// The request as the last interceptor saw it.
    pub request: ImageRequest,
    pub data_source: DataSource,
    /// The key the image is stored under in the memory cache, if it is stored.
    pub memory_cache_key: Option<MemoryCacheKey>,
    pub disk_cache_key: Option<String>,
    /// True when the image is smaller than the source.
    pub is_sampled: bool,
    /// True when the placeholder came from the memory cache.
    pub is_placeholder_cached: bool,
    /// The source's size in pixels, upright, when the decoder read it (#628). `None` for a memory
    /// cache hit and for a fetcher's own image.
    pub source_size: Option<[u32; 2]>,
    /// True when the source is animated and the image is its first frame only: animation was off,
    /// the source did not fit the target and the maximum size (#628), or the request has
    /// transformations (#709).
    pub is_still_frame: bool,
    /// The memory cache's value for this image, when the cache has it. While the result, or a
    /// slot that shows it, holds this, the cache's weak level still finds the image after the
    /// strong level evicts it (#627).
    pub cache_hold: Option<Arc<MemoryCacheValue>>,
}

/// A request that failed. Coil's `ErrorResult`. The error image is the view's choice (#634).
#[derive(Clone, Debug)]
pub struct ErrorResult {
    pub request: ImageRequest,
    pub error: LoadError,
}

/// The end of a request. Coil's `ImageResult`.
#[derive(Clone, Debug)]
pub enum ImageResult {
    Success(SuccessResult),
    Error(ErrorResult),
}

impl ImageResult {
    /// The request as the last interceptor saw it.
    pub fn request(&self) -> &ImageRequest {
        match self {
            ImageResult::Success(s) => &s.request,
            ImageResult::Error(e) => &e.request,
        }
    }
    /// The image, on success.
    pub fn image(&self) -> Option<&Image> {
        match self {
            ImageResult::Success(s) => Some(&s.image),
            ImageResult::Error(_) => None,
        }
    }
    /// The error, on failure.
    pub fn error(&self) -> Option<&LoadError> {
        match self {
            ImageResult::Success(_) => None,
            ImageResult::Error(e) => Some(&e.error),
        }
    }
}
