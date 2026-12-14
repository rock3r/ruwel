//! Size resolution tests (#628). Each expected size is Coil 3.2.0's arithmetic, worked out by hand
//! from its desktop decoders:
//!
//! - rasters: `Bitmap.makeFromImage` (`coil-core/src/nonAndroidMain/kotlin/coil3/util/utils.nonAndroid.kt`),
//!   with `DecodeUtils.computeDstSize` and `computeSizeMultiplier`
//!   (`coil-core/src/commonMain/kotlin/coil3/decode/DecodeUtils.kt`). The multiplier is the smaller
//!   (fit) or larger (fill) of the two side ratios, clamped to 1 for inexact precision, and each side
//!   is `(multiplier * side).toInt()`, which truncates;
//! - SVGs: `SvgDecoder.decode` (`coil-svg/src/commonMain/kotlin/coil3/svg/SvgDecoder.kt`), with the
//!   view box as the size, 512 for an SVG with no size, and no clamp for precision.
//!
//! Where Rune's result differs from Coil's, the test checks the difference that
//! `docs/image-loading.md` records: Rune never scales a raster up, and it rounds the shorter side.
use super::*;
use crate::ruwel::image::sizing::{self, SourceInfo, SourceKind, coil_raster_size, coil_svg_size, plan, read_header};
use rune::{Image, ImageCache};
use std::sync::Arc;

const FIT: Scale = Scale::Fit;
const FILL: Scale = Scale::Fill;
const EXACT: Precision = Precision::Exact;
const INEXACT: Precision = Precision::Inexact;
const MAX: Size = DEFAULT_MAX_SIZE;

fn cache() -> Arc<ImageCache> { Arc::new(ImageCache::new(Arc::new(|| {}))) }

/// A solid PNG of `w` × `h` pixels.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 40, 40, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

/// A JPEG of `w` × `h` pixels as stored, with an EXIF orientation of 6 (turn 90° clockwise), as a
/// phone writes a portrait photo. Upright, it is `h` × `w`.
fn rotated_jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut jpeg = Vec::new();
    let img = image::RgbImage::from_pixel(w, h, image::Rgb([40, 160, 40]));
    img.write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg).unwrap();
    // APP1 "Exif": a big-endian TIFF header and one IFD entry, Orientation (0x0112) = 6.
    let tiff: [u8; 26] = [b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0];
    let mut app1 = vec![0xFF, 0xE1, 0, (2 + 6 + tiff.len()) as u8];
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    let mut out = jpeg[..2].to_vec();
    out.extend(app1);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// A GIF of `w` × `h` pixels with `frames` frames.
fn gif(w: u32, h: u32, frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut out);
        encoder.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        for i in 0..frames {
            let shade = (i * 120 % 256) as u8;
            let buffer = image::RgbaImage::from_pixel(w, h, image::Rgba([shade, 80, 200, 255]));
            encoder.encode_frame(image::Frame::from_parts(buffer, 0, 0, image::Delay::from_numer_denom_ms(100, 1))).unwrap();
        }
    }
    out
}

/// An SVG `width` × `height` with an optional view box, drawn with a pattern so that its pixels show
/// a stretch.
fn svg(size: Option<(u32, u32)>, view_box: Option<(u32, u32)>) -> Vec<u8> {
    let size = size.map_or(String::new(), |(w, h)| format!(r#" width="{w}" height="{h}""#));
    let vb = view_box.map_or(String::new(), |(w, h)| format!(r#" viewBox="0 0 {w} {h}""#));
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg"{size}{vb}><rect width="100%" height="100%" fill="#3574F0"/><circle cx="25%" cy="50%" r="20%" fill="#fff"/></svg>"##
    )
    .into_bytes()
}

fn options(size: Size, scale: Scale, precision: Precision) -> Options {
    let request = ImageRequest::new("t").scale(scale).precision(precision);
    Options::new(&request, size)
}

/// Decodes `bytes` through [`RuneDecoder`] with these options.
fn decode(bytes: &[u8], mime: Option<&str>, options: Options) -> DecodeResult {
    let source = SourceFetchResult { source: ImageSource::Bytes(bytes.into()), mime_type: mime.map(str::to_owned), data_source: DataSource::Memory, vary: Vary::None };
    let loader = ImageLoader::builder().build();
    let mut decoder = RuneDecoderFactory::new(cache()).create(&source, &options, &loader).unwrap();
    decoder.decode().unwrap().unwrap()
}

fn size_of(image: &Image) -> (u32, u32) {
    let [w, h] = image.wait().unwrap();
    (w, h)
}

#[test]
fn coil_fit_and_fill_exact_and_inexact_for_landscape_and_portrait_sources() {
    let t = Size::new(100, 100);
    // Landscape 400 × 200: fit multiplier 0.25, fill multiplier 0.5.
    assert_eq!(coil_raster_size((400, 200), t, FIT, EXACT, MAX), (100, 50));
    assert_eq!(coil_raster_size((400, 200), t, FILL, EXACT, MAX), (200, 100));
    assert_eq!(coil_raster_size((400, 200), t, FIT, INEXACT, MAX), (100, 50));
    assert_eq!(coil_raster_size((400, 200), t, FILL, INEXACT, MAX), (200, 100));
    // Portrait 200 × 400 mirrors it.
    assert_eq!(coil_raster_size((200, 400), t, FIT, EXACT, MAX), (50, 100));
    assert_eq!(coil_raster_size((200, 400), t, FILL, EXACT, MAX), (100, 200));
    // A target larger than the source: exact scales up (multiplier 2), inexact keeps the source.
    let big = Size::new(800, 800);
    assert_eq!(coil_raster_size((400, 200), big, FIT, EXACT, MAX), (800, 400));
    assert_eq!(coil_raster_size((400, 200), big, FIT, INEXACT, MAX), (400, 200));
    // An undefined side never limits: fit takes the height's multiplier 0.5.
    let tall = Size { width: Dimension::Undefined, height: Dimension::Pixels(100) };
    assert_eq!(coil_raster_size((400, 200), tall, FIT, EXACT, MAX), (200, 100));
    assert_eq!(coil_raster_size((400, 200), tall, FILL, EXACT, MAX), (200, 100));
}

#[test]
fn the_square_and_the_loaded_size_follow_coil_within_runes_limits() {
    let t = Size::new(100, 100);
    for (src, scale, square, loaded) in [((400, 200), FIT, 100, (100, 50)), ((400, 200), FILL, 200, (200, 100)), ((200, 400), FIT, 100, (50, 100)), ((200, 400), FILL, 200, (100, 200))] {
        for precision in [EXACT, INEXACT] {
            let p = plan(&SourceInfo::raster(src.0, src.1), t, scale, precision, MAX, false);
            assert_eq!((p.square, p.loaded, p.coil), (square, loaded, loaded), "{src:?} {scale:?} {precision:?}");
            assert!(p.is_sampled && !p.full_load && !p.still_frame);
        }
    }
}

/// Recorded difference: Coil's exact decode scales a raster up; Rune never does, so the image
/// loads at its source size and scales up when it draws.
#[test]
fn an_exact_request_larger_than_a_raster_loads_the_full_source() {
    let p = plan(&SourceInfo::raster(400, 200), Size::new(800, 800), FIT, EXACT, MAX, false);
    assert_eq!(p.coil, (800, 400));
    assert_eq!(p.square, 800);
    assert_eq!(p.loaded, (400, 200));
    assert!(!p.is_sampled);
    let image = decode(&png(400, 200), None, options(Size::new(800, 800), FIT, EXACT)).image;
    assert_eq!(size_of(&image), (400, 200));
}

/// Recorded difference: Coil truncates the shorter side, Rune rounds it.
#[test]
fn rune_rounds_the_shorter_side_where_coil_truncates() {
    let p = plan(&SourceInfo::raster(300, 200), Size::new(100, 100), FIT, EXACT, MAX, false);
    assert_eq!(p.coil, (100, 66)); // 200 / 3 = 66.67, truncated
    assert_eq!(p.loaded, (100, 67)); // rounded
    let image = decode(&png(300, 200), None, options(Size::new(100, 100), FIT, EXACT)).image;
    assert_eq!(size_of(&image), (100, 67));
}

#[test]
fn the_original_size_is_limited_by_the_maximum_size() {
    // Coil: the destination 8000 × 2000 clamps to 4096 × 2000; fit multiplier 0.512.
    let p = plan(&SourceInfo::raster(8000, 2000), Size::ORIGINAL, FIT, EXACT, MAX, false);
    assert_eq!((p.coil, p.square, p.loaded), ((4096, 1024), 4096, (4096, 1024)));
    // Under the maximum, the original size is the source size.
    let p = plan(&SourceInfo::raster(400, 200), Size::ORIGINAL, FIT, EXACT, MAX, false);
    assert_eq!((p.coil, p.loaded, p.is_sampled), ((400, 200), (400, 200), false));
    // A smaller maximum: 64 × 64 for a 400 × 200 source.
    let p = plan(&SourceInfo::raster(400, 200), Size::ORIGINAL, FIT, EXACT, Size::new(64, 64), false);
    assert_eq!((p.coil, p.loaded), ((64, 32), (64, 32)));
    let request = ImageRequest::new("t").max_size(Size::new(64, 64));
    let image = decode(&png(400, 200), None, Options::new(&request, Size::ORIGINAL)).image;
    assert_eq!(size_of(&image), (64, 32));
}

#[test]
fn an_exif_rotated_jpeg_reads_and_loads_upright() {
    let bytes = rotated_jpeg(40, 20);
    let info = read_header(&bytes, Some("image/jpeg")).unwrap();
    assert_eq!((info.width, info.height), (20, 40));
    // Upright 20 × 40 into 10 × 10: fit multiplier 0.25, so 5 × 10.
    let result = decode(&bytes, None, options(Size::new(10, 10), FIT, EXACT));
    assert_eq!(result.source_size, Some([20, 40]));
    assert_eq!(size_of(&result.image), (5, 10));
    // Fill: multiplier 0.5, so 10 × 20.
    let result = decode(&bytes, None, options(Size::new(10, 10), FILL, EXACT));
    assert_eq!(size_of(&result.image), (10, 20));
}

/// An ICNS container holding these PNG representations, smallest first.
fn icns(sides: &[(u32, u32)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (i, &(w, h)) in sides.iter().enumerate() {
        let png = png(w, h);
        body.extend_from_slice(if i == 0 { b"ic07" } else { b"ic10" });
        body.extend_from_slice(&(8 + png.len() as u32).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(8 + body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

/// The header reader reads an ICNS as the largest PNG in it, the one Rune decodes, so an ICNS is
/// planned like any raster: a decode under the maximum is sampled, an original-size decode is not
/// (#688).
#[test]
fn an_icns_is_planned_from_its_largest_png() {
    let bytes = icns(&[(16, 8), (40, 20)]);
    assert_eq!(read_header(&bytes, None).unwrap(), SourceInfo::raster(40, 20));
    let original = decode(&bytes, None, options(Size::ORIGINAL, FIT, EXACT));
    assert_eq!((size_of(&original.image), original.is_sampled, original.source_size), ((40, 20), false, Some([40, 20])));
    let small = decode(&bytes, None, options(Size::new(10, 10), FIT, EXACT));
    assert_eq!((size_of(&small.image), small.is_sampled), ((10, 5), true));
    // Not an ICNS: a wrong length, or no PNG in it.
    let mut short = bytes.clone();
    short.pop();
    assert!(read_header(&short, None).is_err());
    assert!(read_header(&icns(&[]), None).is_err());
}

#[test]
fn an_svg_uses_its_view_box_as_its_size_as_coil_does() {
    // Width 32, view box 16: Coil's size is 16 × 16, and so is the original-size raster.
    let bytes = svg(Some((32, 32)), Some((16, 16)));
    let info = read_header(&bytes, None).unwrap();
    assert_eq!(info.kind, SourceKind::Svg { size: Some([16.0, 16.0]) });
    let result = decode(&bytes, None, options(Size::ORIGINAL, FIT, EXACT));
    assert_eq!(size_of(&result.image), (16, 16));
    assert!(result.is_sampled, "Coil marks every rasterized SVG as sampled");
    // No view box: the document's width and height.
    assert_eq!(read_header(&svg(Some((30, 10)), None), None).unwrap().kind, SourceKind::Svg { size: Some([30.0, 10.0]) });
    // No size at all: Coil's default of 512.
    let p = plan(&read_header(&svg(None, None), None).unwrap(), Size::ORIGINAL, FIT, EXACT, MAX, false);
    assert_eq!((p.coil, p.loaded), ((512, 512), (512, 512)));
}

#[test]
fn an_svg_scales_up_for_any_precision_as_coils_svg_decoder_does() {
    let src = Some([16.0, 8.0]);
    assert_eq!(coil_svg_size(src, Size::new(256, 256), FIT, MAX), (256, 128));
    assert_eq!(coil_svg_size(src, Size::new(256, 256), FILL, MAX), (512, 256));
    let info = read_header(&svg(Some((16, 8)), None), None).unwrap();
    for precision in [EXACT, INEXACT] {
        let p = plan(&info, Size::new(256, 256), FIT, precision, MAX, false);
        assert_eq!((p.coil, p.square, p.loaded), ((256, 128), 256, (256, 128)));
    }
    let result = decode(&svg(Some((16, 8)), None), None, options(Size::new(256, 256), FIT, INEXACT));
    assert_eq!(size_of(&result.image), (256, 128));
}

/// A 2048 px wide SVG loads at 2048 px: through `load_scaled`, not `ImageCache::svg` or
/// `load_mime`, which clamp at 1024 px. With and without its MIME type, the pixels are the same
/// image: Rune shares handles by content and size.
#[test]
fn a_2048_px_svg_loads_in_full_with_and_without_its_mime_type() {
    let bytes = svg(Some((2048, 1024)), Some((2048, 1024)));
    let cache = cache();
    let loader = ImageLoader::builder().build();
    let run = |mime: Option<&str>| {
        let source = SourceFetchResult { source: ImageSource::Bytes(bytes.clone().into()), mime_type: mime.map(str::to_owned), data_source: DataSource::Memory, vary: Vary::None };
        let options = options(Size::ORIGINAL, FIT, EXACT);
        RuneDecoderFactory::new(cache.clone()).create(&source, &options, &loader).unwrap().decode().unwrap().unwrap().image
    };
    let with = run(Some("image/svg+xml; charset=utf-8"));
    let without = run(None);
    assert_eq!(size_of(&with), (2048, 1024));
    assert_eq!(with.id(), without.id());
    // What `load_mime` would give: clamped at 1024 px.
    let clamped = cache.load_mime(bytes.clone(), "image/svg+xml", 2048.0, 1.0);
    assert_eq!(size_of(&clamped), (1024, 512));
}

#[test]
fn a_gif_is_animated_only_with_more_than_one_frame() {
    assert!(read_header(&gif(8, 8, 2), None).unwrap().animated);
    assert!(!read_header(&gif(8, 8, 1), None).unwrap().animated);
    assert!(!read_header(&png(8, 8), None).unwrap().animated);
}

#[test]
fn an_animated_request_plays_only_when_the_source_fits_the_target_and_the_maximum() {
    let bytes = gif(64, 32, 3);
    // Fits: a full load, which keeps every frame.
    let request = ImageRequest::new("t").animate(true);
    let result = decode(&bytes, None, Options::new(&request, Size::ORIGINAL));
    assert!(!result.is_still_frame);
    assert_eq!(size_of(&result.image), (64, 32));
    // Over the maximum: a still first frame through `load_scaled`, and the result says so.
    let request = ImageRequest::new("t").animate(true).max_size(Size::new(32, 32));
    let p = plan(&read_header(&bytes, None).unwrap(), Size::ORIGINAL, FIT, EXACT, Size::new(32, 32), true);
    assert!(!p.full_load && p.still_frame);
    let result = decode(&bytes, None, Options::new(&request, Size::ORIGINAL));
    assert!(result.is_still_frame);
    assert_eq!(size_of(&result.image), (32, 16));
    // Smaller than the source: a still frame too.
    let request = ImageRequest::new("t").animate(true);
    assert!(decode(&bytes, None, Options::new(&request, Size::new(16, 16))).is_still_frame);
    // Animation off, Coil's desktop behaviour: always the first frame.
    assert!(decode(&bytes, None, options(Size::ORIGINAL, FIT, EXACT)).is_still_frame);
}

#[test]
fn a_full_load_and_a_scaled_load_are_different_images() {
    // The full load is `ImageCache::load`, which keeps the animation; the still one is not.
    let bytes = gif(64, 32, 3);
    let animated = decode(&bytes, None, Options::new(&ImageRequest::new("t").animate(true), Size::ORIGINAL)).image;
    let still = decode(&bytes, None, options(Size::ORIGINAL, FIT, EXACT)).image;
    assert_ne!(animated.id(), still.id());
}

#[test]
fn a_size_from_layout_resolves_to_the_layout_size() {
    let size = Size { width: Dimension::Pixels(300), height: Dimension::Undefined };
    assert_eq!(SizeSpec::FromLayout(size).resolve(), size);
    assert_ne!(ImageRequest::new("a").size(SizeSpec::FromLayout(Size::new(10, 10))), ImageRequest::new("a").size(SizeSpec::FromLayout(Size::new(20, 10))));
    assert_ne!(ImageRequest::new("a").animate(true), ImageRequest::new("a"));
    assert_ne!(ImageRequest::new("a").max_size(Size::new(8, 8)), ImageRequest::new("a"));
}

#[test]
fn bad_bytes_fail_with_a_decode_error() {
    let source = SourceFetchResult { source: ImageSource::Bytes(b"not an image".to_vec().into()), mime_type: None, data_source: DataSource::Memory, vary: Vary::None };
    let loader = ImageLoader::builder().build();
    let mut decoder = RuneDecoderFactory::new(cache()).create(&source, &options(Size::ORIGINAL, FIT, EXACT), &loader).unwrap();
    assert!(matches!(decoder.decode(), Err(LoadError::Decode(_))));
}

/// Bytes for every request, as a fetcher would give them.
struct BytesFetchers(Arc<[u8]>);
struct BytesFetcher(Arc<[u8]>);
impl FetcherFactory for BytesFetchers {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(BytesFetcher(self.0.clone()))) }
}
impl Fetcher for BytesFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(self.0.clone()), mime_type: None, data_source: DataSource::Memory, vary: Vary::None })))
    }
}

#[test]
fn the_loader_resolves_the_size_and_reports_the_source_size() {
    let components = ComponentRegistry::new().add_fetcher_factory(BytesFetchers(png(400, 200).into())).add_decoder_factory(RuneDecoderFactory::new(cache()));
    let loader = ImageLoader::builder().components(components).build();
    let ImageResult::Success(result) = loader.execute(ImageRequest::new("a").size(SizeSpec::FromLayout(Size::new(100, 100)))) else { panic!("expected success") };
    assert_eq!(result.source_size, Some([400, 200]));
    assert_eq!(result.image.size(), Some([100, 50]));
    assert!(result.is_sampled && !result.is_still_frame);
    // The default maximum does not limit a small original.
    let ImageResult::Success(result) = loader.execute(ImageRequest::new("a")) else { panic!("expected success") };
    assert_eq!(result.image.size(), Some([400, 200]));
    assert!(!result.is_sampled);
}

#[test]
fn the_svg_sniff_matches_runes_rule() {
    assert!(sizing::sniff_svg(b"\xef\xbb\xbf  <svg/>"));
    assert!(sizing::sniff_svg(&[0x1f, 0x8b, 0]));
    assert!(!sizing::sniff_svg(&png(1, 1)));
    assert!(sizing::is_svg_mime(Some("IMAGE/SVG+XML ; charset=utf-8")));
}

/// A PNG wider than Rune decodes whole (8192 px) loads at the requested size: Rune streams its
/// rows and scales them as they arrive (#640). Before, it failed with "Image size exceeds limit".
#[test]
fn a_png_wider_than_8192_px_loads_scaled() {
    let panorama = png(12_000, 64);
    let image = decode(&panorama, None, options(Size::new(1024, 1024), FIT, EXACT)).image;
    assert_eq!(size_of(&image), (1024, 5));
    // The original size is limited by the maximum, 4096 px, as Coil's is.
    let image = decode(&panorama, None, Options::new(&ImageRequest::new("t"), Size::ORIGINAL)).image;
    assert_eq!(size_of(&image), (4096, 22));
}

/// A JPEG over 8192 px a side loads at the size asked for: Rune decodes it at 1/8 of its size and
/// scales the rest of the way (#639). Before, it failed with "Image size exceeds limit".
#[test]
fn a_jpeg_wider_than_8192_px_loads_scaled() {
    let mut panorama = Vec::new();
    let img = image::RgbImage::from_pixel(12_000, 64, image::Rgb([40, 160, 40]));
    img.write_to(&mut std::io::Cursor::new(&mut panorama), image::ImageFormat::Jpeg).unwrap();
    let image = decode(&panorama, None, options(Size::new(1024, 1024), FIT, EXACT)).image;
    assert_eq!(size_of(&image), (1024, 5));
    // The original size is limited by the maximum, 4096 px, as Coil's is.
    let image = decode(&panorama, None, Options::new(&ImageRequest::new("t"), Size::ORIGINAL)).image;
    assert_eq!(size_of(&image), (4096, 22));
}
