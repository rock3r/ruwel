//! The components registry: mappers, keyers, fetcher factories and decoder factories, in the order
//! they were added. Mirrors Coil 3.2.0's `coil3.ComponentRegistry`.
//!
//! Each component checks the data itself and returns `None` when it does not apply. Coil filters
//! by the data's class first; Rust has no such class, so the check is the component's own.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::ImageLoader;
use super::request::{Dimension, ImageData, Options};
use super::result::{DataSource, LoadError};
use rune::Image;
use std::any::type_name;
use std::sync::Arc;

/// Turns one kind of data into another, such as a resource name into a file path. Coil's `Mapper`.
pub trait Mapper: Send + Sync {
    /// The new data, or `None` to leave `data` as it is.
    fn map(&self, data: &ImageData, options: &Options) -> Option<ImageData>;
}

/// Makes the memory cache key for data. Coil's `Keyer`.
pub trait Keyer: Send + Sync {
    /// The key, or `None` when this keyer does not handle `data`.
    fn key(&self, data: &ImageData, options: &Options) -> Option<String>;
}

/// Where the encoded bytes of a fetch result are. Coil's `ImageSource`. The file fetcher reads
/// the file into memory on the worker, so a file source is bytes too (#630).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ImageSource {
    /// The bytes, in memory.
    Bytes(Arc<[u8]>),
}

/// Encoded bytes that a decoder turns into an image. Coil's `SourceFetchResult`.
#[derive(Clone, Debug)]
pub struct SourceFetchResult {
    pub source: ImageSource,
    /// The MIME type, if the fetcher knows it. `image/svg+xml` marks a vector source, which the
    /// memory cache does not reuse for a larger exact request.
    pub mime_type: Option<String>,
    pub data_source: DataSource,
    /// The response's `Vary` header. The memory cache keeps hashes of the varied request headers'
    /// values, never the values (#627).
    pub vary: Vary,
}

/// A response's `Vary` header.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Vary {
    /// No `Vary` header.
    #[default]
    None,
    /// `Vary` with these header names.
    Headers(Vec<String>),
    /// `Vary: *`. The response is never reused.
    Any,
}

impl Vary {
    /// Parses a `Vary` header's value.
    pub fn parse(value: &str) -> Vary {
        let names: Vec<String> = value.split(',').map(|n| n.trim().to_ascii_lowercase()).filter(|n| !n.is_empty()).collect();
        if names.iter().any(|n| n == "*") {
            Vary::Any
        } else if names.is_empty() {
            Vary::None
        } else {
            Vary::Headers(names)
        }
    }
}

/// Request headers that the browser can set without Ruwel seeing their values. A response that
/// varies on one of them is never reused (#625, "Request identity and isolation").
pub const UNSEEN_HEADERS: [&str; 1] = ["cookie"];

/// What a fetcher returns. Coil's `FetchResult`.
#[derive(Clone, Debug)]
pub enum FetchResult {
    /// Encoded bytes. The decoders run next.
    Source(SourceFetchResult),
    /// An image that is already decoded. The loader skips the decoders, as Coil does for an
    /// `ImageFetchResult` (`EngineInterceptor.kt:133-140`).
    Image {
        image: Image,
        /// True when the image is smaller than the source.
        is_sampled: bool,
        data_source: DataSource,
    },
}

/// Gets the data for one request. Coil's `Fetcher`.
pub trait Fetcher: Send {
    /// The result, `Ok(None)` to decline so that the next factory tries, or an error that ends the
    /// request.
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError>;
    /// A name for event listeners and logs. The default is the type's name.
    fn name(&self) -> &'static str { type_name::<Self>() }
}

/// Makes a [`Fetcher`] for data it supports. Coil's `Fetcher.Factory`.
pub trait FetcherFactory: Send + Sync {
    /// A fetcher for `data`, or `None` to decline so that the next factory tries.
    fn create(&self, data: &ImageData, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>>;
    /// A stable identity for a request's own factory. Two requests whose factories declare the same
    /// identity are equal. Without one, only the same `Arc` is equal.
    fn identity(&self) -> Option<String> { None }
}

/// The image a decoder made. Coil's `DecodeResult`.
#[derive(Clone, Debug)]
pub struct DecodeResult {
    pub image: Image,
    /// True when the image is smaller than the source.
    pub is_sampled: bool,
    /// The source's size in pixels, upright, when the decoder read it (#628).
    pub source_size: Option<[u32; 2]>,
    /// True when the source is animated and the image is its first frame only (#628).
    pub is_still_frame: bool,
    /// True when the image plays an animation. The memory cache keeps such an image in its weak
    /// level only, so that a hit never resumes it mid-play (#641).
    pub is_animated: bool,
    /// The source the decoder planned from, when it read one. The memory cache plans a fresh
    /// decode from it, to check that a cached value answers a later request as a fresh decode would
    /// (#627).
    pub source: Option<super::sizing::SourceInfo>,
    /// True when the decoder ran the request's transformations ([`Options::transformations`]). A
    /// request with transformations fails when they did not run (#709).
    pub is_transformed: bool,
}

impl DecodeResult {
    /// A result with no source size, that is not a still frame of an animation.
    pub fn new(image: Image, is_sampled: bool) -> Self { DecodeResult { image, is_sampled, source_size: None, is_still_frame: false, is_animated: false, source: None, is_transformed: false } }
}

/// Turns encoded bytes into an image. Coil's `Decoder`.
pub trait Decoder: Send {
    /// The image, `Ok(None)` to decline so that the next factory tries, or an error that ends the
    /// request.
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError>;
    /// A name for event listeners and logs. The default is the type's name.
    fn name(&self) -> &'static str { type_name::<Self>() }
}

/// Makes a [`Decoder`] for a fetch result it supports. Coil's `Decoder.Factory`.
pub trait DecoderFactory: Send + Sync {
    /// A decoder for `result`, or `None` to decline so that the next factory tries.
    fn create(&self, result: &SourceFetchResult, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Decoder>>;
    /// A stable identity for a request's own factory. See [`FetcherFactory::identity`].
    fn identity(&self) -> Option<String> { None }
}

/// The default keyers' key, after the app's keyers: see [`super::fetch::local_key`]. Custom data
/// has no default key.
pub(crate) fn default_key(data: &ImageData, options: &Options) -> Option<String> { super::fetch::local_key(data, &options.extras, true) }

/// The loader's components, in the order they were added. Coil's `ComponentRegistry`.
///
/// The loader's [interceptors](super::Interceptor) live on the loader, not here.
#[derive(Clone, Default)]
pub struct ComponentRegistry {
    mappers: Vec<Arc<dyn Mapper>>,
    keyers: Vec<Arc<dyn Keyer>>,
    fetcher_factories: Vec<Arc<dyn FetcherFactory>>,
    decoder_factories: Vec<Arc<dyn DecoderFactory>>,
}

impl ComponentRegistry {
    pub fn new() -> Self { Self::default() }

    pub fn add_mapper(mut self, mapper: impl Mapper + 'static) -> Self {
        self.mappers.push(Arc::new(mapper));
        self
    }
    pub fn add_keyer(mut self, keyer: impl Keyer + 'static) -> Self {
        self.keyers.push(Arc::new(keyer));
        self
    }
    pub fn add_fetcher_factory(mut self, factory: impl FetcherFactory + 'static) -> Self {
        self.fetcher_factories.push(Arc::new(factory));
        self
    }
    pub fn add_decoder_factory(mut self, factory: impl DecoderFactory + 'static) -> Self {
        self.decoder_factories.push(Arc::new(factory));
        self
    }

    /// A copy with a request's own factories in front. Coil's `addFirst`
    /// (`EngineInterceptor.kt:118-123`).
    pub(crate) fn with_first(&self, fetcher: Option<&Arc<dyn FetcherFactory>>, decoder: Option<&Arc<dyn DecoderFactory>>) -> ComponentRegistry {
        let mut out = self.clone();
        if let Some(f) = fetcher {
            out.fetcher_factories.insert(0, f.clone());
        }
        if let Some(d) = decoder {
            out.decoder_factories.insert(0, d.clone());
        }
        out
    }

    /// Runs every mapper in order, each on the data the one before returned
    /// (`ComponentRegistry.kt:46-54`). A list of widths first becomes the URL of the source the
    /// size picks ([`ImageData::Widths`]).
    pub fn map(&self, data: &ImageData, options: &Options) -> ImageData {
        let mut mapped = pick_width(data, options).unwrap_or_else(|| data.clone());
        for mapper in &self.mappers {
            if let Some(next) = mapper.map(&mapped, options) {
                mapped = next;
            }
        }
        mapped
    }

    /// The first key a keyer gives, or `None` (`ComponentRegistry.kt:62-69`). After the app's
    /// keyers come the default ones, as Coil's `FileUriKeyer` and `UriKeyer` come after the user's
    /// (`RealImageLoader.kt:297-298`): see [`super::fetch::local_key`].
    pub fn key(&self, data: &ImageData, options: &Options) -> Option<String> {
        self.keyers.iter().find_map(|k| k.key(data, options)).or_else(|| default_key(data, options))
    }

    /// True when the app added a mapper. The fast path does not run user code in a view.
    pub(crate) fn has_mappers(&self) -> bool { !self.mappers.is_empty() }
    /// True when the app added a keyer.
    pub(crate) fn has_keyers(&self) -> bool { !self.keyers.is_empty() }

    /// The first fetcher a factory from `start` on makes, with that factory's index
    /// (`ComponentRegistry.kt:80-94`). After the app's factories come the built-in ones for
    /// files, bytes and `data:` URLs, as Coil adds its common fetchers after the user's
    /// (`RealImageLoader.kt:300-302`).
    pub fn new_fetcher(&self, data: &ImageData, options: &Options, loader: &ImageLoader, start: usize) -> Option<(Box<dyn Fetcher>, usize)> {
        let factories = self.fetcher_factories.iter().map(|f| &**f).chain(super::fetch::BUILT_IN_FETCHERS.iter().copied());
        factories.enumerate().skip(start).find_map(|(i, f)| f.create(data, options, loader).map(|f| (f, i)))
    }

    /// The first decoder a factory from `start` on makes, with that factory's index
    /// (`ComponentRegistry.kt:104-116`).
    pub fn new_decoder(&self, result: &SourceFetchResult, options: &Options, loader: &ImageLoader, start: usize) -> Option<(Box<dyn Decoder>, usize)> {
        (start..self.decoder_factories.len()).find_map(|i| self.decoder_factories[i].create(result, options, loader).map(|d| (d, i)))
    }
}

/// The URL a list of widths loads at `options.size` (#637): the narrowest source at least as wide
/// as the size, as Rune's `url_set` picks, or the widest when none is wide enough or the width is
/// undefined. Of equal widths, the first in the list. `None` for other data and for an empty list.
fn pick_width(data: &ImageData, options: &Options) -> Option<ImageData> {
    let ImageData::Widths(widths) = data else { return None };
    let mut sorted: Vec<&(u32, String)> = widths.iter().collect();
    // A stable sort keeps the first of equal widths first.
    sorted.sort_by_key(|(width, _)| *width);
    let widest = sorted.last()?;
    let (_, url) = match options.size.width {
        Dimension::Pixels(target) => sorted.iter().find(|(width, _)| *width >= target).unwrap_or(widest),
        Dimension::Undefined => widest,
    };
    Some(ImageData::Url(url.clone()))
}
