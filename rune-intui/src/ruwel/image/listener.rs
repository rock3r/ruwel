//! [`EventListener`], which sees every step of every request, and [`RequestListener`], which sees
//! one request's start and end. Mirrors Coil 3.2.0's `EventListener` and `ImageRequest.Listener`.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::components::{DecodeResult, Decoder, FetchResult, Fetcher};
use super::request::{ImageData, ImageRequest, Options, Size, SizeSpec};
use super::result::{ErrorResult, SuccessResult};
use rune::Image;
use std::sync::Arc;

/// Hears one request's start, success, error and cancel. Coil's `ImageRequest.Listener`. It runs
/// right after the [`EventListener`]'s method of the same name, as in Coil
/// (`RealImageLoader.kt:123-124`, `188-189`, `204-205`, `215-216`).
pub trait RequestListener: Send + Sync {
    fn on_start(&self, _request: &ImageRequest) {}
    fn on_success(&self, _request: &ImageRequest, _result: &SuccessResult) {}
    fn on_error(&self, _request: &ImageRequest, _result: &ErrorResult) {}
    fn on_cancel(&self, _request: &ImageRequest) {}
}

/// Hears every step of a request, in Coil's order. Every method does nothing by default. Coil's
/// `EventListener`.
///
/// The order for a request that loads:
///
/// `on_start`, `resolve_size_start`, `resolve_size_end`, `map_start`, `map_end`, `key_start`,
/// `key_end`, then on a memory cache miss `fetch_start`, `fetch_end`, `decode_start`,
/// `decode_end`, and last `on_success` or `on_error`.
///
/// - A request with its own memory cache key fires no key events.
/// - A fetcher that declines when it runs still fires `fetch_start` and `fetch_end` (with `None`),
///   and the next factory's fetcher follows. A factory that declines fires nothing. Decoders work
///   the same way.
/// - A fetcher that returns a decoded image fires no decode events.
/// - A step that fails fires no end event for that step; `on_error` follows.
/// - A request with no data fires only `on_error`.
/// - A request with transformations fires `transform_start` and `transform_end` after
///   `decode_end`, as Coil does. Rune transforms the pixels while it decodes them (#709), so the
///   time between the two means nothing. On the web the image can still be pending.
/// - A cancelled request fires `on_cancel` in place of `on_success` or `on_error`. A request
///   cancelled while queued fires only `on_cancel`.
///
/// Listeners must be `Send + Sync`: they run on the loader's workers.
pub trait EventListener: Send + Sync {
    fn on_start(&self, _request: &ImageRequest) {}
    fn resolve_size_start(&self, _request: &ImageRequest, _size: &SizeSpec) {}
    fn resolve_size_end(&self, _request: &ImageRequest, _size: Size) {}
    fn map_start(&self, _request: &ImageRequest, _input: &ImageData) {}
    fn map_end(&self, _request: &ImageRequest, _output: &ImageData) {}
    fn key_start(&self, _request: &ImageRequest, _input: &ImageData) {}
    fn key_end(&self, _request: &ImageRequest, _output: Option<&str>) {}
    fn fetch_start(&self, _request: &ImageRequest, _fetcher: &dyn Fetcher, _options: &Options) {}
    fn fetch_end(&self, _request: &ImageRequest, _fetcher: &dyn Fetcher, _options: &Options, _result: Option<&FetchResult>) {}
    fn decode_start(&self, _request: &ImageRequest, _decoder: &dyn Decoder, _options: &Options) {}
    fn decode_end(&self, _request: &ImageRequest, _decoder: &dyn Decoder, _options: &Options, _result: Option<&DecodeResult>) {}
    fn transform_start(&self, _request: &ImageRequest) {}
    fn transform_end(&self, _request: &ImageRequest, _output: &Image) {}
    fn on_success(&self, _request: &ImageRequest, _result: &SuccessResult) {}
    fn on_error(&self, _request: &ImageRequest, _result: &ErrorResult) {}
    fn on_cancel(&self, _request: &ImageRequest) {}
}

/// The listener that hears nothing. Coil's `EventListener.NONE`.
pub struct NoEvents;
impl EventListener for NoEvents {}

/// Makes one [`EventListener`] for each request. Coil's `EventListener.Factory`.
pub trait EventListenerFactory: Send + Sync {
    fn create(&self, request: &ImageRequest) -> Arc<dyn EventListener>;
}

impl<F: Fn(&ImageRequest) -> Arc<dyn EventListener> + Send + Sync> EventListenerFactory for F {
    fn create(&self, request: &ImageRequest) -> Arc<dyn EventListener> { self(request) }
}

/// A factory that hands every request the same listener. Coil's `ImageLoader.Builder.eventListener`.
pub(crate) struct SharedListener(pub(crate) Arc<dyn EventListener>);
impl EventListenerFactory for SharedListener {
    fn create(&self, _request: &ImageRequest) -> Arc<dyn EventListener> { self.0.clone() }
}
