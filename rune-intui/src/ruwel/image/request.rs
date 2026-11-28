//! [`ImageRequest`] and the values it carries: data, size, scale, precision, cache keys, cache
//! policies, extras and a listener. Mirrors Coil 3.2.0's `coil3.request.ImageRequest`.
use super::components::{DecoderFactory, FetcherFactory};
use super::listener::RequestListener;
use super::memory::MemoryCacheKey;
use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// A value of any type that can be compared, printed and shared between threads. Custom request
/// data and extras use it, so that two requests can be compared for equality.
///
/// Every `T: PartialEq + Debug + Send + Sync + 'static` is a `DynValue`.
pub trait DynValue: Any + Send + Sync + fmt::Debug {
    /// `self` as [`Any`], to downcast it.
    fn as_any(&self) -> &dyn Any;
    /// True when `other` has the same type as `self` and is equal to it.
    fn dyn_eq(&self, other: &dyn DynValue) -> bool;
}

impl<T: PartialEq + fmt::Debug + Send + Sync + 'static> DynValue for T {
    fn as_any(&self) -> &dyn Any { self }
    fn dyn_eq(&self, other: &dyn DynValue) -> bool { other.as_any().downcast_ref::<T>() == Some(self) }
}

/// What to load. Coil's data is `Any`; Ruwel names the common kinds and keeps [`Custom`] for the
/// rest.
///
/// [`Custom`]: ImageData::Custom
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ImageData {
    /// No data. The request fails at once with [`LoadError::NullData`], as Coil's
    /// `NullRequestData` does (`RealImageLoader.kt:108-110`).
    ///
    /// [`LoadError::NullData`]: super::LoadError::NullData
    Null,
    /// A URL: `http(s)`, `file`, `data:` or an app scheme. A mapper can turn it into something else.
    Url(String),
    /// A file path.
    Path(PathBuf),
    /// Encoded image bytes.
    Bytes(Arc<[u8]>),
    /// An app resource, by its name.
    Resource(String),
    /// Data of the app's own type. A mapper, keyer or fetcher factory downcasts it with
    /// [`DynValue::as_any`].
    Custom(Arc<dyn DynValue>),
}

impl PartialEq for ImageData {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ImageData::Null, ImageData::Null) => true,
            (ImageData::Url(a), ImageData::Url(b)) => a == b,
            (ImageData::Path(a), ImageData::Path(b)) => a == b,
            (ImageData::Bytes(a), ImageData::Bytes(b)) => Arc::ptr_eq(a, b) || a == b,
            (ImageData::Resource(a), ImageData::Resource(b)) => a == b,
            (ImageData::Custom(a), ImageData::Custom(b)) => Arc::ptr_eq(a, b) || a.dyn_eq(&**b),
            _ => false,
        }
    }
}

impl From<&str> for ImageData {
    fn from(url: &str) -> Self { ImageData::Url(url.to_owned()) }
}
impl From<String> for ImageData {
    fn from(url: String) -> Self { ImageData::Url(url) }
}
impl From<PathBuf> for ImageData {
    fn from(path: PathBuf) -> Self { ImageData::Path(path) }
}
impl From<Arc<[u8]>> for ImageData {
    fn from(bytes: Arc<[u8]>) -> Self { ImageData::Bytes(bytes) }
}
impl From<Vec<u8>> for ImageData {
    fn from(bytes: Vec<u8>) -> Self { ImageData::Bytes(bytes.into()) }
}

/// One side of a [`Size`]: a number of pixels, or undefined (the source's own size). Coil's
/// `Dimension`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dimension {
    /// A size in physical pixels.
    Pixels(u32),
    /// No limit: the source's own size on this side.
    Undefined,
}

/// A target size in physical pixels. Coil's `Size`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: Dimension,
    pub height: Dimension,
}

impl Size {
    /// The source's own size on both sides. Coil's `Size.ORIGINAL`.
    pub const ORIGINAL: Size = Size { width: Dimension::Undefined, height: Dimension::Undefined };

    /// A size of `width` × `height` pixels.
    pub const fn new(width: u32, height: u32) -> Size {
        Size { width: Dimension::Pixels(width), height: Dimension::Pixels(height) }
    }

    /// True for [`Size::ORIGINAL`].
    pub fn is_original(&self) -> bool { *self == Size::ORIGINAL }
}

/// How a request gets its target size. Coil's `SizeResolver`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SizeSpec {
    /// The source's own size. Coil's default outside a view, and Jewel's Markdown images use it.
    #[default]
    Original,
    /// A fixed size.
    Fixed(Size),
    /// The size of the element that draws the image, in physical pixels, as layout gave it. Coil's
    /// `ConstraintsSizeResolver`. A side with no limit is [`Dimension::Undefined`], as Coil maps an
    /// unbounded constraint. The view fills it in (#647): a new layout size is a new request.
    FromLayout(Size),
}

impl SizeSpec {
    /// The size this spec resolves to. Every spec here resolves at once, on the calling thread.
    pub fn resolve(&self) -> Size {
        match self {
            SizeSpec::Original => Size::ORIGINAL,
            SizeSpec::Fixed(size) | SizeSpec::FromLayout(size) => *size,
        }
    }
}

/// How the image fits its target size when the aspect ratios differ. Coil's `Scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Scale {
    /// Both sides fill the target or more.
    Fill,
    /// Both sides fit inside the target. Coil's default.
    #[default]
    Fit,
}

/// Whether the decoded size must match the target exactly. Coil's `Precision`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Precision {
    /// The image must have the target size. Coil's default.
    #[default]
    Exact,
    /// A larger or smaller image is good enough.
    Inexact,
}

/// Whether a cache can be read and written. Coil's `CachePolicy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CachePolicy {
    #[default]
    Enabled,
    ReadOnly,
    WriteOnly,
    Disabled,
}

impl CachePolicy {
    pub fn read_enabled(self) -> bool { matches!(self, CachePolicy::Enabled | CachePolicy::ReadOnly) }
    pub fn write_enabled(self) -> bool { matches!(self, CachePolicy::Enabled | CachePolicy::WriteOnly) }
}

/// The key of one extra value, with its default. Coil's `Extras.Key<T>`.
///
/// Two keys are the same key when their names are equal, so give each key a unique name, such as
/// `"my_app.tint"`.
pub struct ExtraKey<T> {
    name: &'static str,
    default: fn() -> T,
}

impl<T> ExtraKey<T> {
    /// A key called `name`. A request without a value for it reads `default()`.
    pub const fn new(name: &'static str, default: fn() -> T) -> Self { ExtraKey { name, default } }
    /// The key's name.
    pub fn name(&self) -> &'static str { self.name }
}

/// Values that components read from a request, such as an option for one fetcher. Coil's
/// `Extras`. Equal extras have equal names and equal values.
#[derive(Clone, Default, Debug)]
pub struct Extras(BTreeMap<&'static str, Arc<dyn DynValue>>);

impl Extras {
    /// The value for `key`, or its default.
    pub fn get<T: Clone + 'static>(&self, key: &ExtraKey<T>) -> T {
        self.0.get(key.name).and_then(|v| v.as_any().downcast_ref::<T>()).cloned().unwrap_or_else(key.default)
    }
    /// Sets the value for `key`.
    pub fn set<T: DynValue>(&mut self, key: &ExtraKey<T>, value: T) { self.0.insert(key.name, Arc::new(value)); }
    /// True when no value is set.
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
}

impl PartialEq for Extras {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|((ka, va), (kb, vb))| ka == kb && va.dyn_eq(&**vb))
    }
}

/// A request to load one image. Build it with [`ImageRequest::new`] and the builder methods; read
/// it through its fields. Each builder method has the name of the field it sets.
///
/// Two requests are equal (`==`) when they would load the same image: every field but the
/// [`listener`](ImageRequest::listener) takes part. A request's own fetcher or decoder factory is
/// equal to another when both are the same `Arc`, or when both declare the same
/// [`identity`](FetcherFactory::identity). An [`ImageSlot`](super::ImageSlot) uses this equality:
/// an equal request starts nothing.
#[derive(Clone)]
#[non_exhaustive]
pub struct ImageRequest {
    /// What to load.
    pub data: ImageData,
    /// How the target size resolves.
    pub size: SizeSpec,
    /// How the image fits the target size.
    pub scale: Scale,
    /// Whether the decoded size must match the target.
    pub precision: Precision,
    /// The memory cache key, instead of the keyers' key.
    pub memory_cache_key: Option<String>,
    /// Extra parts of the memory cache key.
    pub memory_cache_key_extras: BTreeMap<String, String>,
    /// The disk cache key, instead of the URL.
    pub disk_cache_key: Option<String>,
    /// The memory cache key of an image to show while this request loads.
    pub placeholder_memory_cache_key: Option<MemoryCacheKey>,
    /// Whether the memory cache is read and written.
    pub memory_cache_policy: CachePolicy,
    /// Whether the disk cache is read and written.
    pub disk_cache_policy: CachePolicy,
    /// Whether the network is read, and whether its responses are stored.
    pub network_cache_policy: CachePolicy,
    /// The partition that separates users' results.
    pub partition: Option<String>,
    /// A fetcher factory that goes first, for this request only.
    pub fetcher_factory: Option<Arc<dyn FetcherFactory>>,
    /// A decoder factory that goes first, for this request only.
    pub decoder_factory: Option<Arc<dyn DecoderFactory>>,
    /// Values that components read.
    pub extras: Extras,
    /// A listener for this request only. Not part of equality.
    pub listener: Option<Arc<dyn RequestListener>>,
}

impl ImageRequest {
    /// A request for `data`, with Coil's defaults: the original size, [`Scale::Fit`],
    /// [`Precision::Exact`] and every cache enabled.
    pub fn new(data: impl Into<ImageData>) -> Self {
        ImageRequest {
            data: data.into(),
            size: SizeSpec::Original,
            scale: Scale::Fit,
            precision: Precision::Exact,
            memory_cache_key: None,
            memory_cache_key_extras: BTreeMap::new(),
            disk_cache_key: None,
            placeholder_memory_cache_key: None,
            memory_cache_policy: CachePolicy::Enabled,
            disk_cache_policy: CachePolicy::Enabled,
            network_cache_policy: CachePolicy::Enabled,
            partition: None,
            fetcher_factory: None,
            decoder_factory: None,
            extras: Extras::default(),
            listener: None,
        }
    }

    /// A request with no data. It fails at once with [`LoadError::NullData`](super::LoadError::NullData).
    pub fn null() -> Self { ImageRequest::new(ImageData::Null) }

    pub fn size(mut self, size: SizeSpec) -> Self {
        self.size = size;
        self
    }
    pub fn scale(mut self, scale: Scale) -> Self {
        self.scale = scale;
        self
    }
    pub fn precision(mut self, precision: Precision) -> Self {
        self.precision = precision;
        self
    }
    /// Uses `key` as the memory cache key. The loader then runs no keyer, and fires no key events,
    /// as in Coil (`MemoryCacheService.kt:41-43`).
    pub fn memory_cache_key(mut self, key: impl Into<String>) -> Self {
        self.memory_cache_key = Some(key.into());
        self
    }
    /// Adds an extra part to the memory cache key, such as a version of the image.
    pub fn memory_cache_key_extra(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.memory_cache_key_extras.insert(key.into(), value.into());
        self
    }
    /// The disk cache key. #632 and #633 use it.
    pub fn disk_cache_key(mut self, key: impl Into<String>) -> Self {
        self.disk_cache_key = Some(key.into());
        self
    }
    /// The memory cache key of an image to show while this request loads.
    pub fn placeholder_memory_cache_key(mut self, key: MemoryCacheKey) -> Self {
        self.placeholder_memory_cache_key = Some(key);
        self
    }
    pub fn memory_cache_policy(mut self, policy: CachePolicy) -> Self {
        self.memory_cache_policy = policy;
        self
    }
    pub fn disk_cache_policy(mut self, policy: CachePolicy) -> Self {
        self.disk_cache_policy = policy;
        self
    }
    pub fn network_cache_policy(mut self, policy: CachePolicy) -> Self {
        self.network_cache_policy = policy;
        self
    }
    /// The partition that keeps this request's results away from other users' results, such as
    /// a session identity. #627 also derives one from private headers.
    pub fn partition(mut self, partition: impl Into<String>) -> Self {
        self.partition = Some(partition.into());
        self
    }
    /// A fetcher factory that goes before the loader's own, for this request only. Coil's
    /// `ImageRequest.Builder.fetcherFactory` (`EngineInterceptor.kt:118-123`).
    pub fn fetcher_factory(mut self, factory: Arc<dyn FetcherFactory>) -> Self {
        self.fetcher_factory = Some(factory);
        self
    }
    /// A decoder factory that goes before the loader's own, for this request only.
    pub fn decoder_factory(mut self, factory: Arc<dyn DecoderFactory>) -> Self {
        self.decoder_factory = Some(factory);
        self
    }
    /// The largest size the image decodes to. Coil's `maxBitmapSize`, 4096 × 4096 by default
    /// ([`DEFAULT_MAX_SIZE`](super::DEFAULT_MAX_SIZE)). It limits the result, not the memory that
    /// a decode uses on its way. Stored as the [`MAX_SIZE`](super::MAX_SIZE) extra.
    pub fn max_size(self, size: Size) -> Self { self.extra(&super::MAX_SIZE, size) }
    /// Plays an animated GIF, WebP or APNG. Off by default, as Coil on desktop shows the first
    /// frame. The animation plays only when the source fits the target and the maximum size;
    /// otherwise the result is its first frame, and [`SuccessResult::is_still_frame`] says so.
    /// Stored as the [`ANIMATE`](super::ANIMATE) extra.
    ///
    /// [`SuccessResult::is_still_frame`]: super::SuccessResult::is_still_frame
    pub fn animate(self, animate: bool) -> Self { self.extra(&super::ANIMATE, animate) }
    /// Sets an extra value that components can read.
    pub fn extra<T: DynValue>(mut self, key: &ExtraKey<T>, value: T) -> Self {
        self.extras.set(key, value);
        self
    }
    /// A listener for this request's start, success, error and cancel. It is not part of the
    /// request's equality.
    pub fn listener(mut self, listener: Arc<dyn RequestListener>) -> Self {
        self.listener = Some(listener);
        self
    }
    /// Replaces the data. Interceptors use it to rewrite a request.
    pub fn with_data(mut self, data: impl Into<ImageData>) -> Self {
        self.data = data.into();
        self
    }
}

/// Two optional factories are equal when both are absent, both are the same `Arc`, or both
/// declare the same identity.
fn same_factory<F: ?Sized>(a: &Option<Arc<F>>, b: &Option<Arc<F>>, identity: impl Fn(&F) -> Option<String>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || matches!((identity(a), identity(b)), (Some(x), Some(y)) if x == y),
        _ => false,
    }
}

impl PartialEq for ImageRequest {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
            && self.size == other.size
            && self.scale == other.scale
            && self.precision == other.precision
            && self.memory_cache_key == other.memory_cache_key
            && self.memory_cache_key_extras == other.memory_cache_key_extras
            && self.disk_cache_key == other.disk_cache_key
            && self.placeholder_memory_cache_key == other.placeholder_memory_cache_key
            && self.memory_cache_policy == other.memory_cache_policy
            && self.disk_cache_policy == other.disk_cache_policy
            && self.network_cache_policy == other.network_cache_policy
            && self.partition == other.partition
            && same_factory(&self.fetcher_factory, &other.fetcher_factory, |f| f.identity())
            && same_factory(&self.decoder_factory, &other.decoder_factory, |f| f.identity())
            && self.extras == other.extras
    }
}

impl fmt::Debug for ImageRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageRequest")
            .field("data", &self.data)
            .field("size", &self.size)
            .field("scale", &self.scale)
            .field("precision", &self.precision)
            .field("memory_cache_key", &self.memory_cache_key)
            .field("partition", &self.partition)
            .field("has_fetcher_factory", &self.fetcher_factory.is_some())
            .field("has_decoder_factory", &self.decoder_factory.is_some())
            .finish_non_exhaustive()
    }
}

/// What components get with the data: the resolved size and the request's settings. Coil's
/// `coil3.request.Options`.
#[derive(Clone, Debug)]
pub struct Options {
    pub size: Size,
    pub scale: Scale,
    pub precision: Precision,
    pub disk_cache_key: Option<String>,
    pub memory_cache_policy: CachePolicy,
    pub disk_cache_policy: CachePolicy,
    pub network_cache_policy: CachePolicy,
    pub partition: Option<String>,
    pub extras: Extras,
    /// Set when the request is cancelled. A fetcher or decoder that runs for a long time reads it
    /// and stops early (#645). Coil cancels the coroutine instead.
    pub cancel: super::CancelToken,
}

impl Options {
    pub fn new(request: &ImageRequest, size: Size) -> Options {
        Options {
            size,
            scale: request.scale,
            precision: request.precision,
            disk_cache_key: request.disk_cache_key.clone(),
            memory_cache_policy: request.memory_cache_policy,
            disk_cache_policy: request.disk_cache_policy,
            network_cache_policy: request.network_cache_policy,
            partition: request.partition.clone(),
            extras: request.extras.clone(),
            cancel: super::CancelToken::new(),
        }
    }
}
