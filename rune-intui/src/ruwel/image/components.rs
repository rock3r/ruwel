//! The components registry: mappers, keyers, fetcher factories and decoder factories, in the order
//! they were added. Mirrors Coil 3.2.0's `coil3.ComponentRegistry`.
//!
//! Each component checks the data itself and returns `None` when it does not apply. Coil filters
//! by the data's class first; Rust has no such class, so the check is the component's own.
use super::ImageLoader;
use super::request::{ImageData, Options};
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

/// Where the encoded bytes of a fetch result are. Coil's `ImageSource`. #630 adds files.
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
    /// The MIME type, if the fetcher knows it.
    pub mime_type: Option<String>,
    pub data_source: DataSource,
}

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
}

impl DecodeResult {
    /// A result with no source size, that is not a still frame of an animation.
    pub fn new(image: Image, is_sampled: bool) -> Self { DecodeResult { image, is_sampled, source_size: None, is_still_frame: false } }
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
    /// (`ComponentRegistry.kt:46-54`).
    pub fn map(&self, data: &ImageData, options: &Options) -> ImageData {
        let mut mapped = data.clone();
        for mapper in &self.mappers {
            if let Some(next) = mapper.map(&mapped, options) {
                mapped = next;
            }
        }
        mapped
    }

    /// The first key a keyer gives, or `None` (`ComponentRegistry.kt:62-69`).
    pub fn key(&self, data: &ImageData, options: &Options) -> Option<String> {
        self.keyers.iter().find_map(|k| k.key(data, options))
    }

    /// The first fetcher a factory from `start` on makes, with that factory's index
    /// (`ComponentRegistry.kt:80-94`).
    pub fn new_fetcher(&self, data: &ImageData, options: &Options, loader: &ImageLoader, start: usize) -> Option<(Box<dyn Fetcher>, usize)> {
        (start..self.fetcher_factories.len()).find_map(|i| self.fetcher_factories[i].create(data, options, loader).map(|f| (f, i)))
    }

    /// The first decoder a factory from `start` on makes, with that factory's index
    /// (`ComponentRegistry.kt:104-116`).
    pub fn new_decoder(&self, result: &SourceFetchResult, options: &Options, loader: &ImageLoader, start: usize) -> Option<(Box<dyn Decoder>, usize)> {
        (start..self.decoder_factories.len()).find_map(|i| self.decoder_factories[i].create(result, options, loader).map(|d| (d, i)))
    }
}
