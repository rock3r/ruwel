//! [`ImageRequest`] and the values it carries: data, size, scale, precision, cache keys, cache
//! policies, extras and a listener. Mirrors Coil 3.2.0's `coil3.request.ImageRequest`.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::components::{DecoderFactory, FetcherFactory, Vary};
use super::listener::RequestListener;
use super::memory::MemoryCacheKey;
use super::transform::Transformation;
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
#[derive(Clone)]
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
    /// The same image at several widths: each source's width in pixels and its URL (#637). The
    /// loader loads the narrowest source at least as wide as the request's size, as Rune's
    /// `url_set` picks, or the widest when none is wide enough or the width is undefined. Of
    /// equal widths, the first in the list. Coil has none: an app maps the data itself there.
    Widths(Arc<[(u32, String)]>),
}

/// Errors and logs have this text, so a URL comes without the parts that can be a secret.
impl fmt::Debug for ImageData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageData::Null => f.write_str("Null"),
            ImageData::Url(url) => f.debug_tuple("Url").field(&without_secrets(url)).finish(),
            ImageData::Path(path) => f.debug_tuple("Path").field(path).finish(),
            ImageData::Bytes(bytes) => write!(f, "Bytes({} bytes)", bytes.len()),
            ImageData::Resource(name) => f.debug_tuple("Resource").field(name).finish(),
            ImageData::Custom(data) => f.debug_tuple("Custom").field(data).finish(),
            ImageData::Widths(sources) => f.debug_tuple("Widths").field(&sources.iter().map(|(w, url)| (w, without_secrets(url))).collect::<Vec<_>>()).finish(),
        }
    }
}

/// `url` for an error or a log: with no user name, password, query, fragment or `data:` content,
/// any of which can be a secret. A `…` stands for what is left out. A cache key is often a URL too.
pub(super) fn without_secrets(url: &str) -> String {
    if let Some((kind, _)) = url.split_once(',').filter(|(kind, _)| kind.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:"))) {
        return format!("{kind},…");
    }
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let (shown, rest) = url.split_at(end);
    let mut shown = shown.to_owned();
    if let Some(start) = shown.find("://").map(|i| i + 3) {
        let authority = shown[start..].find('/').map_or(shown.len(), |i| start + i);
        if let Some(at) = shown[start..authority].rfind('@') {
            shown.replace_range(start..start + at, "…");
        }
    }
    if let Some(mark) = rest.chars().next() {
        shown.push(mark);
        shown.push('…');
    }
    shown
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
            (ImageData::Widths(a), ImageData::Widths(b)) => a == b,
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
    /// unbounded constraint. The view fills it in (#647) at the request's first layout, and keeps
    /// it when the element's size or the window's scale changes, as Coil's `AsyncImage` does.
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

/// The headers whose values are private by default: they put a request in a partition of its own.
pub const DEFAULT_PRIVATE_HEADERS: [&str; 3] = ["authorization", "cookie", "proxy-authorization"];

/// Whether the browser sends its cookies with a request on the web. `fetch`'s `credentials`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WebCredentials {
    /// Never.
    #[default]
    Omit,
    /// Only to the page's own origin.
    SameOrigin,
    /// To every origin. The server must allow it, and the browser may still hold back a cookie.
    Include,
}

/// What keeps one user's results away from another's: every cache keys by it. It has three parts:
/// the app's own [`partition`](ImageRequest::partition), a hash of the private headers' values, and
/// the [`web_credentials`](ImageRequest::web_credentials). Two partitions are equal when all three
/// are. Only a request's builder methods make one with more than the app's part, so a request that
/// sends cookies cannot lose what keeps its result apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Partition {
    app: Option<Arc<str>>,
    private_headers: Option<Arc<str>>,
    web_credentials: WebCredentials,
}

impl Partition {
    /// True for a request that has none of the parts, whose results every such request shares.
    pub fn is_shared(&self) -> bool { *self == Partition::default() }
    /// The app's own part.
    pub fn app(&self) -> Option<&str> { self.app.as_deref() }
    /// Whether the request sends the browser's cookies.
    pub fn web_credentials(&self) -> WebCredentials { self.web_credentials }
    /// False when the request sends the browser's cookies and the app gave no partition. An empty one
    /// names no session: it is what an app gives before the user signs in.
    pub(super) fn names_its_session(&self) -> bool { self.web_credentials == WebCredentials::Omit || self.app.as_ref().is_some_and(|p| !p.is_empty()) }
    /// The partition as one string, for the disk cache's key. The length before the app's part keeps
    /// two partitions from giving the same string.
    pub(super) fn encoded(&self) -> String {
        let app = self.app.as_ref().map(|app| format!("app:{}:{app}", app.len()));
        let headers = self.private_headers.as_ref().map(|hash| format!("private-headers:sha256:{hash}"));
        let credentials = match self.web_credentials {
            WebCredentials::Omit => None,
            WebCredentials::SameOrigin => Some("web-credentials:same-origin".to_string()),
            WebCredentials::Include => Some("web-credentials:include".to_string()),
        };
        [app, headers, credentials].into_iter().flatten().collect::<Vec<_>>().join("+")
    }
}

/// A partition with only the app's part.
impl<S: Into<String>> From<S> for Partition {
    fn from(app: S) -> Self { Partition { app: Some(app.into().into()), ..Partition::default() } }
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
    /// What separates users' results. The builder methods keep it up to date (#627).
    partition: Partition,
    /// The HTTP method, in upper case. `GET` by default.
    pub method: String,
    /// The request headers, with lower-case names, in the order they were added.
    headers: Vec<(String, String)>,
    /// Header names, in lower case, whose values the app marks as private, on top of
    /// [`DEFAULT_PRIVATE_HEADERS`].
    private_headers: Vec<String>,
    /// The HTTP request body, if any.
    pub body: Option<Arc<[u8]>>,
    /// A fetcher factory that goes first, for this request only.
    pub fetcher_factory: Option<Arc<dyn FetcherFactory>>,
    /// A decoder factory that goes first, for this request only.
    pub decoder_factory: Option<Arc<dyn DecoderFactory>>,
    /// Changes to the decoded pixels, in the order they run. Two lists are equal when their cache
    /// keys are.
    pub transformations: Vec<Arc<dyn Transformation>>,
    /// Values that components read.
    pub extras: Extras,
    /// A listener for this request only. Not part of equality.
    pub listener: Option<Arc<dyn RequestListener>>,
    /// How long `async_image` fades a loaded image in, in milliseconds, as Coil's `crossfade`;
    /// 0, the default, shows it at once. Not part of equality: it changes how the image shows,
    /// not what loads.
    pub crossfade_millis: u32,
    /// Whether `async_image` shows the image it showed before while a new request loads, and
    /// fades from it, as Coil's `useExistingImageAsPlaceholder`. Off by default. Not part of
    /// equality.
    pub use_existing_image_as_placeholder: bool,
}

/// Coil's crossfade length, which [`ImageRequest::crossfade`] turns on.
pub const DEFAULT_CROSSFADE_MILLIS: u32 = 200;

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
            partition: Partition::default(),
            method: "GET".into(),
            headers: Vec::new(),
            private_headers: Vec::new(),
            body: None,
            fetcher_factory: None,
            decoder_factory: None,
            transformations: Vec::new(),
            extras: Extras::default(),
            listener: None,
            crossfade_millis: 0,
            use_existing_image_as_placeholder: false,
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
    /// Fades the loaded image in over [`DEFAULT_CROSSFADE_MILLIS`], or shows it at once.
    pub fn crossfade(self, on: bool) -> Self { self.crossfade_millis(if on { DEFAULT_CROSSFADE_MILLIS } else { 0 }) }
    /// Fades the loaded image in over `millis`; 0 shows it at once.
    pub fn crossfade_millis(mut self, millis: u32) -> Self {
        self.crossfade_millis = millis;
        self
    }
    /// Shows the image shown before while this request loads, and fades from it.
    pub fn use_existing_image_as_placeholder(mut self, on: bool) -> Self {
        self.use_existing_image_as_placeholder = on;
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
    /// a session identity. A request with private headers also gets a partition from a hash of
    /// their values (see [`header`](Self::header)).
    pub fn partition(mut self, partition: impl Into<String>) -> Self {
        self.partition.app = Some(partition.into().into());
        self
    }
    /// All that separates this request's results from other users': see [`Partition`].
    pub fn full_partition(&self) -> &Partition { &self.partition }
    /// Sends the browser's cookies with this request on the web. By default, none are sent.
    ///
    /// Ruwel cannot see those cookies, so the request also needs a [`partition`](Self::partition)
    /// from the app that names the session. Without one it fails on every platform, with
    /// [`LoadError::CredentialsWithoutPartition`](super::LoadError::CredentialsWithoutPartition).
    /// Otherwise this changes nothing outside the web, where there is no browser to hold cookies.
    pub fn web_credentials(mut self, credentials: WebCredentials) -> Self {
        self.partition.web_credentials = credentials;
        self
    }
    /// The HTTP method, such as `POST`. Only `GET` requests with no body use the caches, unless the
    /// request gives its own cache keys.
    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = method.into().to_ascii_uppercase();
        self
    }
    /// Adds a request header. A header whose name is in [`DEFAULT_PRIVATE_HEADERS`], or that
    /// [`private_header`](Self::private_header) marks, puts the request in a partition of its own:
    /// one from a SHA-256 hash of the private values. The request keeps the value; the partition
    /// and the caches keep only the hash.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into().to_ascii_lowercase(), value.into()));
        self.refresh_private_headers();
        self
    }
    /// Marks the header `name` as private, so its value takes part in the partition.
    pub fn private_header(mut self, name: impl Into<String>) -> Self {
        let name = name.into().to_ascii_lowercase();
        if !self.private_headers.contains(&name) {
            self.private_headers.push(name);
        }
        self.refresh_private_headers();
        self
    }
    /// The HTTP request body.
    pub fn body(mut self, body: impl Into<Arc<[u8]>>) -> Self {
        self.body = Some(body.into());
        self
    }
    /// The request headers, with lower-case names.
    pub fn headers(&self) -> &[(String, String)] { &self.headers }
    /// The value of the header `name`, if the request has it. The last one wins.
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers.iter().rev().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
    /// True when `name` is a private header for this request.
    pub fn is_private_header(&self, name: &str) -> bool {
        is_private(name, &self.private_headers)
    }
    /// True when the request has a private header.
    pub fn has_private_headers(&self) -> bool { self.headers.iter().any(|(n, _)| self.is_private_header(n)) }
    /// True for a `GET` with no body. Only such a request uses the caches by default (#625,
    /// "Request identity and isolation").
    pub fn is_safe(&self) -> bool { self.method == "GET" && self.body.is_none() }

    fn refresh_private_headers(&mut self) {
        self.partition.private_headers = hash_private_headers(&self.headers, |n| self.is_private_header(n));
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
    /// Changes the decoded pixels, in order. Coil's `ImageRequest.Builder.transformations`. An
    /// animated source gives its first frame, whatever [`animate`](Self::animate) says.
    pub fn transformations(mut self, transformations: impl IntoIterator<Item = Arc<dyn Transformation>>) -> Self {
        self.transformations = transformations.into_iter().collect();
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
    /// Adds a file's modification time and length to its memory cache key, so that an edited
    /// file loads again. Off by default, as Coil's `addLastModifiedToFileCacheKey`. Stored as the
    /// [`ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY`](super::ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY) extra.
    pub fn add_last_modified_to_file_cache_key(self, enable: bool) -> Self { self.extra(&super::ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY, enable) }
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
            && self.method == other.method
            && self.headers == other.headers
            && self.private_headers == other.private_headers
            && self.body == other.body
            && same_factory(&self.fetcher_factory, &other.fetcher_factory, |f| f.identity())
            && same_factory(&self.decoder_factory, &other.decoder_factory, |f| f.identity())
            && self.transformations == other.transformations
            && self.extras == other.extras
    }
}

fn is_private(name: &str, marked: &[String]) -> bool { DEFAULT_PRIVATE_HEADERS.iter().copied().chain(marked.iter().map(String::as_str)).any(|p| p.eq_ignore_ascii_case(name)) }

/// The private headers' part of the partition.
///
/// The hash covers each private header's name, and all its values in the order they were added. A
/// length goes before each text, so that no value can look like the next header.
/// Names are sorted, so the order of different headers does not matter; the order of one
/// header's values does, because it decides which value is effective.
fn hash_private_headers(headers: &[(String, String)], is_private: impl Fn(&str) -> bool) -> Option<Arc<str>> {
    let mut names: Vec<&str> = headers.iter().map(|(n, _)| n.as_str()).filter(|n| is_private(n)).collect();
    names.sort_unstable();
    names.dedup();
    let mut private = String::new();
    for name in names {
        for (_, value) in headers.iter().filter(|(n, _)| n == name) {
            private += &format!("{}:{name}{}:{value}", name.len(), value.len());
        }
    }
    (!private.is_empty()).then(|| super::memory::sha256_hex(private.as_bytes()).into())
}

impl fmt::Debug for ImageRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageRequest")
            .field("data", &self.data)
            .field("size", &self.size)
            .field("scale", &self.scale)
            .field("precision", &self.precision)
            .field("memory_cache_key", &self.memory_cache_key.as_deref().map(without_secrets))
            .field("partition", &self.partition)
            .field("method", &self.method)
            .field("header_names", &self.headers.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>())
            .field("has_fetcher_factory", &self.fetcher_factory.is_some())
            .field("has_decoder_factory", &self.decoder_factory.is_some())
            .field("transformations", &self.transformations)
            .finish_non_exhaustive()
    }
}

/// What components get with the data: the resolved size and the request's settings. Coil's
/// `coil3.request.Options`.
///
/// What the network gets is read-only, so it always fits the partition that the caches key by. A
/// fetcher that sends another header makes its options with [`with_header`](Self::with_header).
#[derive(Clone)]
pub struct Options {
    pub size: Size,
    pub scale: Scale,
    pub precision: Precision,
    pub disk_cache_key: Option<String>,
    pub memory_cache_policy: CachePolicy,
    pub disk_cache_policy: CachePolicy,
    pub network_cache_policy: CachePolicy,
    /// What separates users' results, and whether the browser sends its cookies.
    pub(super) partition: Partition,
    pub(super) method: String,
    pub(super) headers: Vec<(String, String)>,
    /// The names of the private headers among `headers`.
    pub(super) private_headers: Vec<String>,
    /// The names that the request marked as private, also of headers it does not have.
    pub(super) marked_private: Vec<String>,
    /// True when the partition is not the request's (see [`with_header`](Self::with_header)).
    pub(super) is_repartitioned: bool,
    pub(super) body: Option<Arc<[u8]>>,
    /// The request's own fetcher factory, with the identity it declares, if it has one. The disk
    /// cache keeps a response apart for each identity, and keeps none for a factory with no
    /// identity.
    pub(super) own_fetcher: Option<Option<String>>,
    /// The request's transformations. A decoder runs them and sets
    /// [`DecodeResult::is_transformed`](super::DecodeResult::is_transformed).
    pub transformations: Vec<Arc<dyn Transformation>>,
    pub extras: Extras,
    /// Set when the request is cancelled. A fetcher or decoder that runs for a long time reads it
    /// and stops early (#645). Coil cancels the coroutine instead.
    pub cancel: super::CancelToken,
}

/// The headers' names and not their values, and nothing of the body but its length.
impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("size", &self.size)
            .field("scale", &self.scale)
            .field("precision", &self.precision)
            .field("disk_cache_key", &self.disk_cache_key.as_deref().map(without_secrets))
            .field("partition", &self.partition)
            .field("method", &self.method)
            .field("header_names", &self.headers.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>())
            .field("body_bytes", &self.body.as_ref().map(|b| b.len()))
            .field("transformations", &self.transformations)
            .finish_non_exhaustive()
    }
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
            method: request.method.clone(),
            headers: request.headers.clone(),
            private_headers: request.headers.iter().map(|(n, _)| n).filter(|n| request.is_private_header(n)).cloned().collect(),
            marked_private: request.private_headers.clone(),
            is_repartitioned: false,
            body: request.body.clone(),
            own_fetcher: request.fetcher_factory.as_ref().map(|f| f.identity()),
            transformations: request.transformations.clone(),
            extras: request.extras.clone(),
            cancel: super::CancelToken::new(),
        }
    }
    /// What separates users' results, and whether the browser sends its cookies.
    pub fn partition(&self) -> &Partition { &self.partition }
    /// `vary` for a response to these options: [`Vary::Any`] when it answers another user than the
    /// loader's request.
    pub(super) fn response_vary(&self, vary: Vary) -> Vary { if self.is_repartitioned { Vary::Any } else { vary } }
    /// The HTTP method, for a fetcher that sends it.
    pub fn method(&self) -> &str { &self.method }
    /// The HTTP headers, with lower-case names.
    pub fn headers(&self) -> &[(String, String)] { &self.headers }
    /// True when `name` is private (see [`ImageRequest::private_header`]). A fetcher must not send
    /// such a header to another origin.
    pub fn is_private_header(&self, name: &str) -> bool { is_private(name, &self.marked_private) }
    /// The HTTP body.
    pub fn body(&self) -> Option<&Arc<[u8]>> { self.body.as_ref() }
    /// These options with `value` as the only value of the header `name`, for a fetcher that hands
    /// them to Ruwel's network fetcher.
    ///
    /// A private header changes the partition, so the response is another user's and not the answer
    /// to the loader's request. Its
    /// [`vary`](super::SourceFetchResult::vary) is [`Vary::Any`](super::Vary::Any), so neither the
    /// memory cache nor an equal request gets it. The disk cache keeps it in the new partition. A
    /// fetcher that builds its own result from it must pass that `vary` on.
    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Options {
        let name = name.to_ascii_lowercase();
        self.headers.retain(|(n, _)| *n != name);
        self.headers.push((name, value.into()));
        let hash = hash_private_headers(&self.headers, |n| self.is_private_header(n));
        self.is_repartitioned |= hash != self.partition.private_headers;
        self.partition.private_headers = hash;
        self.private_headers = self.headers.iter().map(|(n, _)| n).filter(|n| self.is_private_header(n)).cloned().collect();
        self
    }
}
