//! Image loading with Coil 3's pipeline (#625). Jewel's Markdown images use Coil 3.2.0, so Ruwel's
//! loader follows Coil 3.2.0's order of steps and events.
//!
//! - [`ImageRequest`]: what to load, at what size, with which cache keys and policies.
//! - [`ImageLoader`]: runs a request through the [`Interceptor`] chain and the engine.
//! - [`ComponentRegistry`]: mappers, keyers, fetcher factories and decoder factories.
//! - [`EventListener`]: hears every step of every request.
//! - [`Transformation`]: changes a decoded image's pixels.
//! - [`ImageSlot`]: where a result lands, in place of Coil's `Target`.
//! - [`async_image`](fn@async_image): the element that shows it (#634).
//!
//! Requests run on the loader's workers, off the UI thread (#645). A worker writes each result into
//! its slot and wakes every registered window. The [`RuneDecoder`] decodes each image at the size
//! its request needs ([`sizing`], #628). The memory cache (#627) keeps decoded images by key and
//! partition. The fetchers for files, bytes, `data:` URLs and resources (#630) need no network;
//! `HttpFetcher` (#631) loads `http(s)` URLs on native, and `WebFetcher` (#637) on the web.
//! See `docs/image-loading.md`.
mod async_image;
mod components;
mod decoder;
#[cfg(not(target_arch = "wasm32"))]
mod disk;
mod dispatch;
mod fetch;
mod flight;
#[cfg(not(target_arch = "wasm32"))]
mod http;
#[cfg(not(target_arch = "wasm32"))]
mod http_cache;
mod intercept;
mod listener;
mod loader;
mod memory;
mod occurrences;
mod request;
mod result;
#[cfg(all(target_arch = "wasm32", feature = "web-checks"))]
pub mod web_check;
#[cfg(target_arch = "wasm32")]
mod web_fetch;
pub mod sizing;
mod slot;
mod source;
mod transform;
#[cfg(test)]
mod tests;

pub use async_image::{AsyncImage, ContentScale, ImagePresentation, ImageSlots, async_image};
#[cfg(debug_assertions)]
pub(crate) use async_image::lint as async_image_lint;
pub use components::{ComponentRegistry, DecodeResult, Decoder, DecoderFactory, FetchResult, Fetcher, FetcherFactory, ImageSource, Keyer, Mapper, SourceFetchResult, UNSEEN_HEADERS, Vary};
pub use decoder::{BlackholeDecoder, BlackholeDecoderFactory, RuneDecoder, RuneDecoderFactory};
#[cfg(not(target_arch = "wasm32"))]
pub use disk::{DiskEditor, DiskSnapshot, DiskStore};
pub use fetch::{
    ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY, BytesFetcher, BytesFetcherFactory, DataUrlFetcher, DataUrlFetcherFactory, FileFetcher, FileFetcherFactory, ResourceFetcher, ResourceFetcherFactory,
    decode_data_url, mime_type_from_extension, mime_type_from_url,
};
#[cfg(not(target_arch = "wasm32"))]
pub use http::{HttpFetcher, HttpFetcherFactory, HttpSettings};
#[cfg(target_arch = "wasm32")]
pub use web_fetch::{WebFetcher, WebFetcherFactory};
#[cfg(not(target_arch = "wasm32"))]
pub use http_cache::{CacheRead, CacheWrite, HttpCachePolicy, HttpHeaders, HttpMetadata, request_headers};
pub use flight::InFlight;
pub use dispatch::{CancelToken, DEFAULT_MAX_WORKERS, RequestHandle, WakerRegistration};
pub use intercept::{Chain, Interceptor};
pub use listener::{EventListener, EventListenerFactory, NoEvents, RequestListener};
pub use loader::{ImageLoader, ImageLoaderBuilder, LoadStart};
pub use memory::{
    DEFAULT_MEMORY_CACHE_BYTES, EXTRA_ANIMATED, EXTRA_DECODER, EXTRA_FETCHER, EXTRA_SIZE, MemoryCache, MemoryCacheKey, MemoryCacheStats, MemoryCacheValue, RealMemoryCache, TryGet,
    VaryHashes, is_valid, size_text, value_bytes,
};
pub use occurrences::{MarkdownImageState, MarkdownImages};
pub use source::{DefaultImageSourceResolver, ImageSourceResolver, ResolveCapability};
pub use request::{DEFAULT_CROSSFADE_MILLIS, DEFAULT_PRIVATE_HEADERS, CachePolicy, Dimension, DynValue, ExtraKey, Extras, ImageData, ImageRequest, Options, Partition, Precision, Scale, Size, SizeSpec, WebCredentials};
pub use result::{DataSource, ErrorResult, ImageResult, LoadError, SuccessResult};
pub use sizing::{ANIMATE, DEFAULT_MAX_SIZE, MAX_SIZE};
pub use slot::{ImageSlot, ImageState, SlotSnapshot};
pub use transform::{Bitmap, Transformation};
