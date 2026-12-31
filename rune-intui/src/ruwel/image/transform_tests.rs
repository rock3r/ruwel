//! Pixel transformation tests (#709). The Coil fixtures in `tests/data/coil-transformations` hold
//! what Coil 3.2.0 gives for the same transformations; `coil-oracle` makes them:
//!
//! ```sh
//! ./jewel-oracle/gradlew -q --console=plain -p coil-oracle run \
//!   --args="$PWD/rune-intui/tests/data/coil-transformations"
//! ```
use super::*;

/// The same arithmetic as `coil-oracle/src/main/kotlin/Main.kt`.
struct Grayscale;
impl Transformation for Grayscale {
    fn cache_key(&self) -> String { "grayscale".into() }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        for p in input.rgba.as_chunks_mut::<4>().0 {
            let y = ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8;
            p[..3].fill(y);
        }
        input
    }
}

/// The same arithmetic as `coil-oracle/src/main/kotlin/Main.kt`.
struct Blur;
impl Transformation for Blur {
    fn cache_key(&self) -> String { "blur".into() }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        let (w, h) = (input.width as i32, input.height as i32);
        for (dx, dy) in [(1, 0), (0, 1)] {
            let from = input.rgba.clone();
            for (i, out) in input.rgba.iter_mut().enumerate() {
                let (x, y, c) = (i as i32 / 4 % w, i as i32 / 4 / w, i % 4);
                let at = |k: i32| ((y + k * dy).clamp(0, h - 1) * w + (x + k * dx).clamp(0, w - 1)) as usize * 4 + c;
                let sum: u32 = (-3..=3).map(|k| from[at(k)] as u32).sum();
                *out = ((sum + 3) / 7) as u8;
            }
        }
        input
    }
}

/// Keeps the top `.0` rows.
struct Crop(u32);
impl Transformation for Crop {
    fn cache_key(&self) -> String { format!("crop:{}", self.0) }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        input.height = input.height.min(self.0);
        input.rgba.truncate((input.width * input.height * 4) as usize);
        input
    }
}

/// Writes the target size's width into every red value.
struct TargetWidth;
impl Transformation for TargetWidth {
    fn cache_key(&self) -> String { "target".into() }
    fn transform(&self, mut input: Bitmap, size: Size) -> Bitmap {
        let Dimension::Pixels(width) = size.width else { panic!("no width") };
        input.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[0] = width as u8);
        input
    }
}

fn list(transformations: &[&'static str]) -> Vec<Arc<dyn Transformation>> {
    let one = |name: &&str| -> Arc<dyn Transformation> {
        match *name {
            "grayscale" => Arc::new(Grayscale),
            "blur" => Arc::new(Blur),
            "target" => Arc::new(TargetWidth),
            crop => Arc::new(Crop(crop.parse().unwrap())),
        }
    };
    transformations.iter().map(one).collect()
}

struct Rig {
    loader: ImageLoader,
    events: Arc<Recorder>,
    cache: Arc<RealMemoryCache>,
    images: Arc<ImageCache>,
}

impl Rig {
    fn new() -> Rig {
        let (events, cache, images) = (Arc::<Recorder>::default(), Arc::<RealMemoryCache>::default(), Arc::new(ImageCache::new(Arc::new(|| {}))));
        let components = ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(images.clone()));
        let loader = ImageLoader::builder().components(components).memory_cache(cache.clone()).event_listener(events.clone()).build();
        Rig { loader, events, cache, images }
    }
    fn load(&self, request: ImageRequest) -> SuccessResult {
        match self.loader.execute(request) {
            ImageResult::Success(s) => s,
            ImageResult::Error(e) => panic!("expected success: {:?}", e.error),
        }
    }
}

fn png(image: &image::RgbaImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A 40 × 20 PNG with a different colour in every pixel.
fn source() -> Vec<u8> { png(&image::RgbaImage::from_fn(40, 20, |x, y| image::Rgba([x as u8 * 6, y as u8 * 12, 90, 255]))) }

fn request(bytes: &[u8], transformations: &[&'static str]) -> ImageRequest { ImageRequest::new(bytes.to_vec()).transformations(list(transformations)) }

/// Grayscale and blur match Coil 3.2.0's, for an opaque PNG and a JPEG, also turned by its EXIF
/// orientation. The two decoders themselves differ by at most 2 levels.
#[test]
fn opaque_images_match_coil() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/coil-transformations");
    let rig = Rig::new();
    for (source, file) in [("png", "source-png.png"), ("jpeg", "source-jpeg.jpg"), ("jpeg-exif", "source-jpeg-exif.jpg")] {
        let bytes = std::fs::read(dir.join(file)).unwrap();
        for name in ["grayscale", "blur"] {
            let coil = image::load_from_memory(&std::fs::read(dir.join(format!("coil-{source}-{name}.png"))).unwrap()).unwrap().into_rgba8();
            let (w, h, rgba) = rig.load(request(&bytes, &[name])).image.to_rgba().unwrap();
            assert_eq!((w, h), coil.dimensions(), "{source} {name}");
            let most = rgba.iter().zip(coil.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(most <= 2, "{source} {name}: {most} levels");
        }
    }
}

/// A source with an ICC profile is converted to sRGB first, so the transformation sees the pixels
/// that Ruwel draws. Coil 3.2.0 gives it the unconverted pixels (docs/image-loading.md).
#[test]
fn an_icc_source_transforms_the_srgb_pixels() {
    use image::ImageEncoder;
    let pixels = image::RgbaImage::from_fn(32, 16, |x, y| image::Rgba([x as u8 * 8, 255 - y as u8 * 15, 40, 255]));
    let mut p3 = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut p3);
    encoder.set_icc_profile(moxcms::ColorProfile::new_display_p3().encode().unwrap()).unwrap();
    encoder.write_image(&pixels, 32, 16, image::ExtendedColorType::Rgba8).unwrap();

    let rig = Rig::new();
    let (width, height, rgba) = rig.load(request(&p3, &[])).image.to_rgba().unwrap();
    assert_ne!(&rgba, pixels.as_raw(), "the profile changes the pixels");
    let want = Grayscale.transform(Bitmap { width, height, rgba }, Size::ORIGINAL).rgba;
    assert_eq!(rig.load(request(&p3, &["grayscale"])).image.to_rgba().unwrap().2, want);
}

/// A translucent image transforms the decoder's own pixels, not pixels read back from the
/// premultiplied image.
#[test]
fn a_translucent_image_transforms_the_decoders_pixels() {
    let pixels = image::RgbaImage::from_fn(32, 16, |x, y| image::Rgba([x as u8 * 8, y as u8 * 15, 200, x as u8 * 8 + 1]));
    let want = Grayscale.transform(Bitmap { width: 32, height: 16, rgba: pixels.as_raw().clone() }, Size::ORIGINAL);
    let rig = Rig::new();
    let want = rig.images.rgba(32, 16, want.rgba);
    want.wait().unwrap();
    assert_eq!(rig.load(request(&png(&pixels), &["grayscale"])).image.to_rgba(), want.to_rgba());
}

/// An SVG is transformed at the size it is drawn at. The result has the size of its document, and the image has only its pixels'.
#[test]
fn an_svg_is_transformed_at_its_drawn_size() {
    for (view_box, document) in [("", [16, 8]), (r#" viewBox="0 0 160 80""#, [160, 80])] {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="8"{view_box}><rect width="160" height="80" fill="#f00"/></svg>"##);
        let result = Rig::new().load(request(svg.as_bytes(), &["grayscale"]).size(SizeSpec::Fixed(Size::new(64, 64))));
        assert_eq!((result.source_size, result.image.size()), (Some(document), Some([64, 32])), "{view_box}");
        assert_eq!(&result.image.to_rgba().unwrap().2[..4], &[53, 53, 53, 255], "{view_box}");
    }
}

/// Changes nothing, and counts its runs. While `open` is false, it waits.
struct Waits { open: Arc<(Mutex<bool>, std::sync::Condvar)>, runs: Arc<AtomicUsize> }
impl Transformation for Waits {
    fn cache_key(&self) -> String { "waits".into() }
    fn transform(&self, input: Bitmap, _: Size) -> Bitmap {
        self.runs.fetch_add(1, Ordering::SeqCst);
        drop(self.open.1.wait_while(self.open.0.lock().unwrap(), |open| !*open).unwrap());
        input
    }
}

/// A source over 8192 pixels a side is scaled to 8192, as without a transformation, though the request allows more.
#[test]
fn a_large_source_is_scaled_to_runes_limit() {
    let mut large = std::io::Cursor::new(Vec::new());
    image::GrayImage::from_pixel(12_000, 3_000, image::Luma([90])).write_to(&mut large, image::ImageFormat::Png).unwrap();
    let sized = |names: &[&'static str]| request(large.get_ref(), names).size(SizeSpec::Fixed(Size::ORIGINAL)).max_size(Size::new(20_000, 20_000));
    for names in [&[][..], &["9000"]] {
        assert_eq!(Rig::new().load(sized(names)).image.size(), Some([8192, 2048]), "{names:?}");
    }
}

/// A cancelled request frees its worker at once, while its transformation runs.
#[test]
fn a_cancel_during_a_transformation_frees_the_worker() {
    let (open, runs) = (Arc::<(Mutex<bool>, std::sync::Condvar)>::default(), Arc::<AtomicUsize>::default());
    let components = ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {})))));
    let loader = ImageLoader::builder().max_workers(1).components(components).build();
    let slot = ImageSlot::new();
    let waits: Arc<dyn Transformation> = Arc::new(Waits { open: open.clone(), runs: runs.clone() });
    let start = loader.load_into(&slot, ImageRequest::new(source()).transformations([waits]));
    super::dispatch::eventually("the transformation", || runs.load(Ordering::SeqCst) == 1);
    start.handle().expect("it runs").cancel();
    let next = ImageSlot::new();
    let _next = loader.load_into(&next, ImageRequest::new(source()));
    let free = (0..100).any(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); matches!(next.state(), ImageState::Success { .. }) });
    // First, so that a failure leaves no thread that waits.
    *open.0.lock().unwrap() = true;
    open.1.notify_all();
    assert!(free, "the worker takes the next request while the transformation still runs");
}

/// A cancelled request frees its worker at once, while its source decodes.
#[test]
fn a_cancel_during_a_transformed_decode_frees_the_worker() {
    // Few bytes to read, and many pixels to decode.
    let mut slow = std::io::Cursor::new(Vec::new());
    image::GrayImage::from_pixel(8000, 8000, image::Luma([90])).write_to(&mut slow, image::ImageFormat::Png).unwrap();
    let slow = slow.into_inner();
    let events = Arc::<Recorder>::default();
    let components = ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {})))));
    let loader = ImageLoader::builder().max_workers(1).components(components).event_listener(events.clone()).build();
    let slot = ImageSlot::new();
    // The same decode, which begins first: while it runs, so does the request's.
    let other = ImageCache::new(Arc::new(|| {}));
    let twin = other.load(slow.clone());
    let start = loader.load_into(&slot, request(&slow, &["grayscale"]));
    super::dispatch::eventually("the decode starts", || events.take().iter().any(|e| e.starts_with("decodeStart")));
    start.handle().expect("it runs").cancel();
    loader.execute(ImageRequest::new("https://example.com/next").fetcher_factory(Arc::new(DecodedFactory(image(5)))));
    assert!(!twin.is_ready(), "the worker takes the next request while the source still decodes");
}

/// Transformations run in the list's order, each on the one before's result, at the request's size.
#[test]
fn transformations_run_in_order_with_the_target_size() {
    let rig = Rig::new();
    let at = |names: &[&'static str]| {
        let result = rig.load(request(&source(), names).size(SizeSpec::Fixed(Size::new(33, 33))));
        (result.image.size().unwrap(), result.image.to_rgba().unwrap().2[..4].to_vec())
    };
    let (_, target_last) = at(&["grayscale", "target"]);
    assert_eq!(target_last[0], 33);
    assert_ne!(target_last[0], target_last[1]);
    let (_, gray_last) = at(&["target", "grayscale"]);
    assert_eq!(gray_last[0], gray_last[1]);
    assert_eq!(at(&["5"]).0, [33, 5]);
}

/// Requests that differ in a transformation, in the transformations' order or in anything that
/// decides the decode never share an image. Equal requests do, also when the transformation
/// changes the image's size, and also through the fast path and with a key of their own.
#[test]
fn only_equal_requests_share_an_image() {
    let bytes = source();
    let fixed = |w, h| SizeSpec::Fixed(Size::new(w, h));
    let base = || request(&bytes, &["grayscale", "blur"]).size(fixed(20, 20));
    let requests = [
        request(&bytes, &[]).size(fixed(20, 20)),
        request(&bytes, &["grayscale"]).size(fixed(20, 20)),
        base(),
        request(&bytes, &["blur", "grayscale"]).size(fixed(20, 20)),
        request(&bytes, &["5"]).size(fixed(20, 20)),
        request(&bytes, &["6"]).size(fixed(20, 20)),
        base().size(fixed(20, 10)),
        base().scale(Scale::Fill),
        base().precision(Precision::Inexact),
        base().max_size(Size::new(8, 8)),
    ];
    for own_key in [false, true] {
        let rig = Rig::new();
        let keyed = |r: &ImageRequest| if own_key { r.clone().memory_cache_key("own") } else { r.clone() };
        let first: Vec<SuccessResult> = requests.iter().map(|r| rig.load(keyed(r))).collect();
        for (i, a) in first.iter().enumerate() {
            assert_eq!(a.data_source, DataSource::Memory, "request {i} loads (own key: {own_key})");
            let again = rig.load(keyed(&requests[i]));
            assert_eq!((again.data_source, again.image.id()), (DataSource::MemoryCache, a.image.id()), "request {i} again");
            for (j, b) in requests.iter().enumerate().filter(|(j, _)| *j != i) {
                assert!(requests[i] != *b, "requests {i} and {j}");
                assert_ne!(a.memory_cache_key, first[j].memory_cache_key, "requests {i} and {j}");
            }
        }
        // Different pixels are different images, whatever the cache does.
        for (i, j) in [(0, 1), (1, 2), (2, 3), (4, 5), (2, 7), (2, 9)] {
            assert_ne!(first[i].image.id(), first[j].image.id(), "requests {i} and {j}");
        }
        assert_eq!(rig.cache.keys().len(), requests.len());
    }

    let rig = Rig::new();
    let quick = || ImageRequest::new(bytes.clone()).memory_cache_key("quick").transformations(list(&["5"])).size(fixed(20, 20));
    rig.load(quick());
    assert!(rig.loader.fast_hit(&quick()).is_some());
    assert!(rig.loader.fast_hit(&quick().transformations(list(&["6"]))).is_none());
    assert!(rig.loader.fast_hit(&quick().size(fixed(20, 10))).is_none());
}

/// Two lists whose keys run together are still different.
#[test]
fn rune_keys_do_not_run_together() {
    struct Named(&'static str);
    impl Transformation for Named {
        fn cache_key(&self) -> String { self.0.into() }
        fn transform(&self, input: Bitmap, _: Size) -> Bitmap { input }
    }
    let key = |names: &[&'static str]| crate::ruwel::image::transform::rune_key(&names.iter().map(|n| Arc::new(Named(n)) as Arc<dyn Transformation>).collect::<Vec<_>>(), Size::ORIGINAL);
    assert_ne!(key(&["a", "b"]), key(&["a,1:b"]));
    assert_ne!(key(&["a", "b"]), key(&["b", "a"]));
}

/// An animated source gives its transformed first frame, also with animation on.
#[test]
fn an_animation_gives_its_first_frame() {
    let mut gif = Vec::new();
    {
        let delay = image::Delay::from_numer_denom_ms(100, 1);
        let frame = |c| image::Frame::from_parts(image::RgbaImage::from_pixel(8, 4, image::Rgba(c)), 0, 0, delay);
        image::codecs::gif::GifEncoder::new(&mut gif).encode_frames([frame([255, 0, 0, 255]), frame([0, 255, 0, 255])]).unwrap();
    }
    let rig = Rig::new();
    let load = || rig.load(request(&gif, &["grayscale"]).animate(true));
    let result = load();
    assert!(result.is_still_frame);
    assert_eq!(&result.image.to_rgba().unwrap().2[..4], &[53, 53, 53, 255]);
    assert_eq!(load().data_source, DataSource::MemoryCache);
}

/// `transformStart` and `transformEnd` fire once, after `decodeEnd`, as in Coil
/// (`EngineInterceptor.kt:147-149`), also when a decoder declines first.
#[test]
fn the_transform_events_fire_after_the_decode() {
    struct Declines;
    impl DecoderFactory for Declines {
        fn create(&self, _: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> { Some(Box::new(Declines)) }
    }
    impl Decoder for Declines {
        fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> { Ok(None) }
    }
    let rig = Rig::new();
    let events = || rig.events.take().into_iter().filter(|e| e.contains("code") || e.contains("transform")).collect::<Vec<_>>();
    let all = ["decodeStart(RuneDecoder)", "decodeEnd(RuneDecoder, result)", "transformStart", "transformEnd"];
    rig.load(request(&source(), &["grayscale"]));
    assert_eq!(events(), all);
    rig.load(request(&source(), &["grayscale"]));
    assert!(events().is_empty(), "a memory cache hit");
    rig.load(request(&source(), &[]));
    assert_eq!(events(), all[..2]);
    rig.load(request(&source(), &["grayscale"]).decoder_factory(Arc::new(Declines)));
    assert_eq!(events(), [&["decodeStart(Declines)", "decodeEnd(Declines, null)"], &all[..]].concat());
}

/// An image that cannot be transformed fails the request; it never shows untransformed.
#[test]
fn an_image_that_does_not_run_the_transformations_is_an_error() {
    let bench = Bench::new();
    let fails = |request: ImageRequest| {
        let ImageResult::Error(error) = bench.loader().execute(request.transformations(list(&["grayscale"]))) else { panic!("expected an error") };
        assert!(matches!(error.error, LoadError::Transform(_)), "{:?}", error.error);
        assert!(!bench.events.take().contains(&"transformEnd".to_string()));
    };
    fails(bench.request("https://example.com/a.png"));
    fails(bench.request("https://example.com/a.png").fetcher_factory(Arc::new(DecodedFactory(image(1)))));
}

/// A transformation that panics, or gives an image that Rune cannot show, fails the request. The
/// next transformation does not see that image, and the loader still decodes.
#[test]
fn a_broken_transformation_fails_the_request() {
    struct Broken(Option<(u32, u32, usize)>);
    impl Transformation for Broken {
        fn cache_key(&self) -> String { format!("broken:{:?}", self.0) }
        fn transform(&self, _: Bitmap, _: Size) -> Bitmap {
            let (width, height, bytes) = self.0.expect("bug");
            Bitmap { width, height, rgba: vec![0; bytes] }
        }
    }
    struct Unreached;
    impl Transformation for Unreached {
        fn cache_key(&self) -> String { "unreached".into() }
        fn transform(&self, _: Bitmap, _: Size) -> Bitmap { unreachable!("the bitmap is not valid") }
    }
    let rig = Rig::new();
    let outputs = [None, Some((0, 0, 0)), Some((0, 8, 0)), Some((8, 8, 0)), Some((8, 8, 260)), Some((8193, 1, 8193 * 4)), Some((u32::MAX, u32::MAX, 4))];
    for output in outputs {
        let transformations: [Arc<dyn Transformation>; 2] = [Arc::new(Broken(output)), Arc::new(Unreached)];
        let ImageResult::Error(error) = rig.loader.execute(ImageRequest::new(source()).transformations(transformations)) else { panic!("expected an error") };
        let LoadError::Decode(message) = &error.error else { panic!("{:?}", error.error) };
        assert!(!message.contains("not valid"), "{message}");
        rig.load(request(&source(), &["grayscale"]).memory_cache_policy(CachePolicy::Disabled));
    }
}
