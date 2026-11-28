//! [`RuneDecoder`]: decodes fetched bytes with Rune's `ImageCache` at the size the request needs
//! (#628). Coil's desktop decoders are `SkiaImageDecoder` and `SvgDecoder`.
//!
//! On the fetch thread, the decoder reads the source's size from its header (`sizing.rs`), plans
//! the decode, and asks Rune for it:
//!
//! - every SVG goes through `ImageCache::load_scaled`, which rasterizes up to 4096 px.
//!   `ImageCache::svg` and `load_mime` clamp at 1024 px, so the decoder does not use them;
//! - a raster goes through `load_scaled` too, which decodes only the first frame of an animation;
//! - a request with animation on whose animated source fits the target and the maximum size
//!   goes through `ImageCache::load`, which keeps every frame.
//!
//! On native, the decoder then waits on the worker until Rune has decoded the image, so a result
//! is ready to draw. On the web nothing may wait, so the result's image can still be pending; Rune
//! wakes the cache's waker when it is ready.
use super::ImageLoader;
use super::components::{DecodeResult, Decoder, DecoderFactory, ImageSource, SourceFetchResult};
use super::request::Options;
use super::result::LoadError;
use super::sizing::{self, ANIMATE, MAX_SIZE};
use rune::{Image, ImageCache};
use std::sync::Arc;

/// Makes a [`RuneDecoder`] for any bytes. Add it to the loader's components, after any decoder
/// that should go first:
///
/// ```ignore
/// let cache = Arc::new(ImageCache::new(waker));
/// let components = ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(cache));
/// ```
#[derive(Clone)]
pub struct RuneDecoderFactory {
    cache: Arc<ImageCache>,
}

impl RuneDecoderFactory {
    /// A factory that decodes through `cache`. Build the cache with the window's waker, so that a
    /// pending image on the web wakes the window.
    pub fn new(cache: Arc<ImageCache>) -> Self { RuneDecoderFactory { cache } }
}

impl DecoderFactory for RuneDecoderFactory {
    fn create(&self, result: &SourceFetchResult, options: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> {
        let ImageSource::Bytes(bytes) = &result.source;
        Some(Box::new(RuneDecoder { cache: self.cache.clone(), bytes: bytes.clone(), mime: result.mime_type.clone(), options: options.clone() }))
    }
    fn identity(&self) -> Option<String> { Some("ruwel.rune_decoder".into()) }
}

/// Decodes one source with Rune at the planned size.
pub struct RuneDecoder {
    cache: Arc<ImageCache>,
    bytes: Arc<[u8]>,
    mime: Option<String>,
    options: Options,
}

impl Decoder for RuneDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> {
        let o = &self.options;
        let max = o.extras.get(&MAX_SIZE);
        let info = match sizing::read_header(&self.bytes, self.mime.as_deref()) {
            Ok(info) => info,
            // A format the header reader does not know, such as AVIF or ICNS: Rune may still
            // decode it. Fit it into the maximum size, with no source size to report.
            Err(error) if !sizing::sniff_svg(&self.bytes) => {
                let side = [max.width, max.height].into_iter().filter_map(|d| match d {
                    super::Dimension::Pixels(px) => Some(px),
                    super::Dimension::Undefined => None,
                });
                let side = side.min().unwrap_or(sizing::RUNE_MAX_SIDE);
                let image = self.cache.load_scaled(self.bytes.clone(), side as f32, 1.0);
                wait(&image).map_err(|_| error)?;
                return Ok(Some(DecodeResult { image, is_sampled: false, source_size: None, is_still_frame: false, is_animated: false, source: None }));
            }
            Err(error) => return Err(error),
        };
        let plan = sizing::plan(&info, o.size, o.scale, o.precision, max, o.extras.get(&ANIMATE));
        let image = if plan.full_load { self.cache.load(self.bytes.clone()) } else { self.cache.load_scaled(self.bytes.clone(), plan.square as f32, 1.0) };
        wait(&image)?;
        Ok(Some(DecodeResult { image, is_sampled: plan.is_sampled, source_size: Some([info.width, info.height]), is_still_frame: plan.still_frame, is_animated: plan.full_load, source: Some(info) }))
    }
    fn name(&self) -> &'static str { "RuneDecoder" }
}

#[cfg(not(target_arch = "wasm32"))]
fn wait(image: &Image) -> Result<(), LoadError> { image.wait().map(|_| ()).map_err(|e| LoadError::Decode(e.to_string())) }

#[cfg(target_arch = "wasm32")]
fn wait(image: &Image) -> Result<(), LoadError> {
    match image.error() {
        Some(e) => Err(LoadError::Decode(e.to_string())),
        None => Ok(()),
    }
}
