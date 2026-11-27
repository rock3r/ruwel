//! Image loading with Coil 3's pipeline (#625). Jewel's Markdown images use Coil 3.2.0, so Ruwel's
//! loader follows Coil 3.2.0's order of steps and events.
//!
//! - [`ImageRequest`]: what to load, at what size, with which cache keys and policies.
//! - [`ImageLoader`]: runs a request through the [`Interceptor`] chain and the engine.
//! - [`ComponentRegistry`]: mappers, keyers, fetcher factories and decoder factories.
//! - [`EventListener`]: hears every step of every request.
//! - [`ImageSlot`]: where a result lands, in place of Coil's `Target`.
//!
//! The pipeline runs on the calling thread. #645 adds the dispatcher and cancellation, #627 the
//! memory cache, #628 size resolution and #630 the fetchers. See `docs/image-loading.md`.
mod components;
mod intercept;
mod listener;
mod loader;
mod memory;
mod request;
mod result;
mod slot;
#[cfg(test)]
mod tests;

pub use components::{ComponentRegistry, DecodeResult, Decoder, DecoderFactory, FetchResult, Fetcher, FetcherFactory, ImageSource, Keyer, Mapper, SourceFetchResult};
pub use intercept::{Chain, Interceptor};
pub use listener::{EventListener, EventListenerFactory, NoEvents, RequestListener};
pub use loader::{ImageLoader, ImageLoaderBuilder, LoadStart};
pub use memory::{MemoryCache, MemoryCacheKey, MemoryCacheValue};
pub use request::{CachePolicy, Dimension, DynValue, ExtraKey, Extras, ImageData, ImageRequest, Options, Precision, Scale, Size, SizeSpec};
pub use result::{DataSource, ErrorResult, ImageResult, LoadError, SuccessResult};
pub use slot::{ImageSlot, ImageState, SlotSnapshot};
