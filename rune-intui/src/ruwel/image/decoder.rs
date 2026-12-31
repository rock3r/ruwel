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
//! A request with transformations (#709) goes through none of these. The decoder gets the pixels at the
//! same size (`decode_rgba_scaled`, or `svg_rgba` for an SVG), runs the transformations, and
//! gives Rune the result: an animated source gives its first frame.
//!
//! On native, the decoder then waits on the worker until Rune has decoded the image, so a result
//! is ready to draw. On the web nothing may wait, so the result's image can still be pending; Rune
//! wakes the cache's waker when it is ready.
use super::ImageLoader;
use super::components::{DecodeResult, Decoder, DecoderFactory, ImageSource, SourceFetchResult};
use super::request::{Options, Size};
use super::result::LoadError;
use super::sizing::{self, ANIMATE, MAX_SIZE};
use super::transform::{self, Bitmap, Transformation};
use rune::{Image, ImageCache, ImageError, ImageLimits};
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};

/// Rune's limits with a larger source: it decodes a PNG or JPEG over 8192 px a side scaled (a
/// row at a time, or at a reduced DCT scale), up to 32768 px a side and 16384 × 16384 pixels.
const LARGE_SOURCE: ImageLimits = ImageLimits::new().with_max_source_side(32_768).with_max_source_pixels(16_384 * 16_384);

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

impl RuneDecoder {
    /// Loads the source to fit a `side` square, with the request's transformations.
    fn load_scaled(&self, side: u32) -> Result<Image, LoadError> {
        if self.options.transformations.is_empty() {
            let image = self.cache.load_scaled_with_limits(self.bytes.clone(), side as f32, 1.0, LARGE_SOURCE);
            return wait(&image, &self.options.cancel).map(|()| image);
        }
        // Unlike `load_scaled`, Rune's decode to pixels fails above this side.
        self.load_transformed(side.min(sizing::RUNE_MAX_SIDE))
    }

    /// Decodes the source in a task, which also runs the transformations. A cancel lets the task go: it stops before its
    /// next step.
    #[cfg(not(target_arch = "wasm32"))]
    fn load_transformed(&self, side: u32) -> Result<Image, LoadError> {
        let failed = |e: &dyn std::fmt::Display| LoadError::Decode(e.to_string());
        let cancel = &self.options.cancel;
        let (pixels, stop) = (Pixels::of(self, side), cancel.clone());
        let me = std::thread::current();
        let mut task = rune::task::spawn_reply("image", Some(Arc::new(move || me.unpark())), move || rune::task::block_on(pixels.get(move || !stop.is_cancelled())))
            .map_err(|e| failed(&e))?;
        let Bitmap { width, height, rgba } = cancel
            .unparked_on_cancel(|| loop {
                // Both can come before the thread parks: then `park` returns at once.
                if cancel.is_cancelled() { return Err(LoadError::Cancelled) }
                match task.take() {
                    Some(Ok(Some(pixels))) => return pixels.map_err(|e| failed(&e)),
                    // It stopped for a cancel.
                    Some(Ok(None)) => return Err(LoadError::Cancelled),
                    Some(Err(e)) => return Err(failed(&e)),
                    None => std::thread::park(),
                }
            })?;
        let image = self.cache.rgba_keyed(self.transformed_key(side), width, height, rgba);
        wait(&image, cancel).map(|()| image)
    }

    /// Nothing may wait for the browser's decoder, so the image is pending until its pixels are there. Rune takes them only
    /// encoded, as a PNG.
    #[cfg(target_arch = "wasm32")]
    fn load_transformed(&self, side: u32) -> Result<Image, LoadError> {
        let (image, slot) = self.cache.reserve_keyed(self.transformed_key(side));
        if let Some(slot) = slot {
            let pixels = Pixels::of(self, side);
            js_sys::futures::spawn_local(async move {
                let Some(pixels) = pixels.get(|| slot.is_wanted()).await else { return };
                match pixels.and_then(|b| rune::encode_png_rgba8(b.width, b.height, &b.rgba)) {
                    Ok(png) => slot.load(png),
                    Err(e) => slot.fail(e),
                }
            });
        }
        wait(&image, &self.options.cancel).map(|()| image)
    }

    /// Rune's key for the source, decoded to fit a `side` square and transformed.
    fn transformed_key(&self, side: u32) -> rune::ImageId {
        let Options { transformations, size, .. } = &self.options;
        let hash = Sha256::new().chain_update(side.to_le_bytes()).chain_update(Sha256::digest(&self.bytes));
        hash.chain_update(transform::rune_key(transformations, *size)).finalize().into()
    }
}

/// The transformed pixels of a source, to get in a task.
struct Pixels {
    bytes: Arc<[u8]>,
    side: u32,
    transformations: Vec<Arc<dyn Transformation>>,
    size: Size,
}

impl Pixels {
    fn of(decoder: &RuneDecoder, side: u32) -> Self {
        let Options { transformations, size, .. } = &decoder.options;
        Pixels { bytes: decoder.bytes.clone(), side, transformations: transformations.clone(), size: *size }
    }

    /// Decodes the source and runs the transformations. None when `wanted` says that nothing needs the pixels any more.
    async fn get(self, wanted: impl Fn() -> bool) -> Option<Result<Bitmap, ImageError>> {
        if !wanted() { return None }
        let decoded = if sizing::sniff_svg(&self.bytes) {
            rune::image::svg_rgba(&self.bytes, self.side)
        } else {
            rune::decode_rgba_scaled(self.bytes, self.side, LARGE_SOURCE).await
        };
        if !wanted() { return None }
        Some(decoded.map(|(width, height, rgba)| transform::run(&self.transformations, Bitmap { width, height, rgba }, self.size)))
    }
}

impl Decoder for RuneDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> {
        let o = &self.options;
        let max = o.extras.get(&MAX_SIZE);
        let is_transformed = !o.transformations.is_empty();
        let info = match sizing::read_header(&self.bytes, self.mime.as_deref()) {
            Ok(info) => info,
            // A format the header reader does not know, such as AVIF or ICNS: Rune may still
            // decode it. Fit it into the maximum size.
            Err(error) if !sizing::sniff_svg(&self.bytes) => {
                let side = [max.width, max.height].into_iter().filter_map(|d| match d {
                    super::Dimension::Pixels(px) => Some(px),
                    super::Dimension::Undefined => None,
                });
                let side = side.min().unwrap_or(sizing::RUNE_MAX_SIDE);
                let image = self.load_scaled(side).map_err(|e| if matches!(e, LoadError::Cancelled) { e } else { error })?;
                let is_sampled = may_be_sampled(image.size(), side);
                return Ok(Some(DecodeResult { image, is_sampled, source_size: None, is_still_frame: false, is_animated: false, source: None, is_transformed }));
            }
            Err(error) => return Err(error),
        };
        let plan = sizing::plan(&info, o.size, o.scale, o.precision, max, o.extras.get(&ANIMATE) && !is_transformed);
        let image = if plan.full_load {
            let image = self.cache.load(self.bytes.clone());
            wait(&image, &o.cancel)?;
            image
        } else {
            self.load_scaled(plan.square)?
        };
        Ok(Some(DecodeResult { image, is_sampled: plan.is_sampled, source_size: Some([info.width, info.height]), is_still_frame: plan.still_frame, is_animated: plan.full_load, source: Some(info), is_transformed }))
    }
    fn name(&self) -> &'static str { "RuneDecoder" }
}

/// Whether a decode, fitted into a `side` square, of a source the header reader does not know
/// may have come out smaller than the source (#688). The source's size is unknown, so a decode
/// whose longest side reached `side` counts as sampled, and so does one whose size is not known
/// yet (a pending image on the web). A sampled value never answers a later request that a fresh
/// decode answers with more pixels: a wrong guess costs a decode, never a smaller image.
fn may_be_sampled(decoded: Option<[u32; 2]>, side: u32) -> bool {
    decoded.is_none_or(|[w, h]| w.max(h) >= side)
}

/// Waits for Rune to decode `image`, unless the request is cancelled first: then it returns at
/// once and lets the image go, so its worker takes the next request and Rune skips the decode if
/// it has not started (#638).
///
/// The thread parks. A cancel unparks it, and so does the decoded image, as it wakes a window that
/// shows it. Rune wakes nothing for an image that fails, so the thread also looks every
/// [`FAILURE_POLL`].
#[cfg(not(target_arch = "wasm32"))]
fn wait(image: &Image, cancel: &super::CancelToken) -> Result<(), LoadError> {
    let me = std::thread::current();
    let wake = rune::live::Wake::new(Arc::new(move || me.unpark()));
    let _subscribed = image.pixels().source.subscribe(&wake);
    cancel.unparked_on_cancel(|| {
        // Both can come before the thread parks: then `park_timeout` returns at once.
        while !image.is_ready() {
            if cancel.is_cancelled() { return Err(LoadError::Cancelled) }
            std::thread::park_timeout(FAILURE_POLL);
        }
        image.wait().map(|_| ()).map_err(|e| LoadError::Decode(e.to_string()))
    })
}

/// How long an image that Rune can't decode can go unnoticed.
#[cfg(not(target_arch = "wasm32"))]
const FAILURE_POLL: std::time::Duration = std::time::Duration::from_millis(20);

#[cfg(target_arch = "wasm32")]
fn wait(image: &Image, _: &super::CancelToken) -> Result<(), LoadError> {
    match image.error() {
        Some(e) => Err(LoadError::Decode(e.to_string())),
        None => Ok(()),
    }
}

/// Skips the decode: every source becomes one shared empty image, a transparent pixel. Coil's
/// `BlackholeDecoder.Factory`, whose default image is a transparent `ColorImage`.
/// [`ImageLoader::preload_to_disk`] uses it, as Coil's recipe for a preload to the disk cache does.
pub struct BlackholeDecoderFactory;

impl DecoderFactory for BlackholeDecoderFactory {
    fn create(&self, _: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> { Some(Box::new(BlackholeDecoder)) }
}

/// The decoder of [`BlackholeDecoderFactory`]. Coil's `BlackholeDecoder`.
pub struct BlackholeDecoder;

impl Decoder for BlackholeDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> {
        static EMPTY: OnceLock<Image> = OnceLock::new();
        let image = EMPTY.get_or_init(|| ImageCache::new(Arc::new(|| {})).rgba(1, 1, vec![0; 4]));
        Ok(Some(DecodeResult::new(image.clone(), false)))
    }
    fn name(&self) -> &'static str { "BlackholeDecoder" }
}

#[cfg(test)]
mod tests {
    use super::may_be_sampled;

    /// A decode of a source with an unknown size counts as sampled once it reaches the side it was
    /// fitted into, or while its size is unknown (#688).
    #[test]
    fn an_unknown_source_is_sampled_once_its_decode_reaches_the_side() {
        assert!(!may_be_sampled(Some([40, 20]), 64));
        assert!(may_be_sampled(Some([64, 32]), 64));
        assert!(may_be_sampled(Some([20, 64]), 64));
        assert!(may_be_sampled(None, 64));
    }
}
