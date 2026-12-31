//! Size resolution (#628): the source's size from its header, and the square that Rune's
//! `ImageCache::load_scaled` needs for a request's size, [`Scale`], [`Precision`] and maximum size.
//!
//! The math follows Coil 3.2.0's desktop decoders. For a raster that is
//! `Bitmap.makeFromImage` (`coil-core/src/nonAndroidMain/kotlin/coil3/util/utils.nonAndroid.kt`)
//! with `DecodeUtils.computeDstSize` and `computeSizeMultiplier`
//! (`coil-core/src/commonMain/kotlin/coil3/decode/DecodeUtils.kt`). For an SVG it is
//! `SvgDecoder.decode` (`coil-svg/src/commonMain/kotlin/coil3/svg/SvgDecoder.kt`).
//!
//! Rune decodes to a square: `load_scaled(bytes, side, 1.0)` fits the source into `side` × `side`
//! pixels and keeps its aspect ratio. So Ruwel computes Coil's output size and asks Rune for a
//! square whose side is the longer side of that size. Two differences from Coil follow from
//! Rune, and `docs/image-loading.md` records them: Rune never scales a raster up, and it rounds
//! the shorter side where Coil truncates it.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::request::{Dimension, ExtraKey, Precision, Scale, Size};
use super::result::LoadError;

/// The largest image a request decodes, by default. Coil's `maxBitmapSize` (`imageRequests.kt`).
pub const DEFAULT_MAX_SIZE: Size = Size::new(4096, 4096);

/// The request extra that holds the maximum decoded size. Coil's `maxBitmapSize` extra. Set it
/// with [`ImageRequest::max_size`](super::ImageRequest::max_size).
pub const MAX_SIZE: ExtraKey<Size> = ExtraKey::new("ruwel.max_size", || DEFAULT_MAX_SIZE);

/// The request extra that turns animation on. Off by default, as Coil on desktop shows only the
/// first frame. Set it with [`ImageRequest::animate`](super::ImageRequest::animate).
pub const ANIMATE: ExtraKey<bool> = ExtraKey::new("ruwel.animate", || false);

/// The side Coil uses for an SVG with no size of its own (`SvgDecoder.kt`, `SVG_DEFAULT_SIZE`).
pub const SVG_DEFAULT_SIZE: u32 = 512;

/// The largest side Rune rasterizes an SVG at (`rune-image`, `svg.rs`, `MAX_SVG_SIDE`).
pub const RUNE_MAX_SVG_SIDE: u32 = 4096;

/// The largest square `load_scaled` takes (`rune-image`, `lib.rs`, `MAX_SIDE`).
pub const RUNE_MAX_SIDE: u32 = 8192;

/// What kind of source the header describes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SourceKind {
    /// A raster image. Its size is after EXIF orientation.
    Raster,
    /// An SVG, with the size Coil uses for it: the view box when there is one, else the
    /// document's width and height. `None` when the document has no usable size.
    Svg { size: Option<[f32; 2]> },
}

/// The source's size and kind, read from its header on the fetch thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceInfo {
    /// The width in pixels: upright for a raster, rounded for an SVG.
    pub width: u32,
    /// The height in pixels: upright for a raster, rounded for an SVG.
    pub height: u32,
    pub kind: SourceKind,
    /// True for an animated GIF, WebP or APNG with more than one frame.
    pub animated: bool,
}

impl SourceInfo {
    /// A raster of `width` × `height` pixels.
    pub fn raster(width: u32, height: u32) -> SourceInfo { SourceInfo { width, height, kind: SourceKind::Raster, animated: false } }
    pub fn is_svg(&self) -> bool { matches!(self.kind, SourceKind::Svg { .. }) }
}

/// How the loader decodes one source for one request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The size that Coil's desktop decoder gives, before Rune's limits.
    pub coil: (u32, u32),
    /// The side of the square to pass to `load_scaled`, in pixels, at a scale of 1.
    pub square: u32,
    /// The size that Rune gives for that square.
    pub loaded: (u32, u32),
    /// True to load with `ImageCache::load`, which plays an animation. Only for a request with
    /// animation on, whose source fits the target and the maximum size.
    pub full_load: bool,
    /// True when the source is animated and the result shows its first frame only.
    pub still_frame: bool,
    /// True when the result is smaller than the source. Always true for an SVG, as in Coil: a
    /// larger request can rasterize it again.
    pub is_sampled: bool,
}

/// Coil's `Dimension.toPx`: an undefined side is unbounded, positive for fit and negative for
/// fill, so that it never limits the multiplier.
fn to_px(d: Dimension, scale: Scale) -> i64 {
    match (d, scale) {
        (Dimension::Pixels(px), _) => i64::from(px),
        (Dimension::Undefined, Scale::Fit) => i64::from(i32::MAX),
        (Dimension::Undefined, Scale::Fill) => i64::from(i32::MIN),
    }
}

/// Coil's `DecodeUtils.computeDstSize`.
pub fn compute_dst_size(src: (u32, u32), target: Size, scale: Scale, max: Size) -> (i64, i64) {
    let (mut w, mut h) = if target.is_original() { (i64::from(src.0), i64::from(src.1)) } else { (to_px(target.width, scale), to_px(target.height, scale)) };
    let min_or_max = |v: i64| v == i64::from(i32::MIN) || v == i64::from(i32::MAX);
    if let Dimension::Pixels(m) = max.width
        && !min_or_max(w)
    {
        w = w.min(i64::from(m));
    }
    if let Dimension::Pixels(m) = max.height
        && !min_or_max(h)
    {
        h = h.min(i64::from(m));
    }
    (w, h)
}

/// Coil's `DecodeUtils.computeSizeMultiplier`.
pub fn compute_size_multiplier(src: (f64, f64), dst: (f64, f64), scale: Scale) -> f64 {
    let (wp, hp) = (dst.0 / src.0, dst.1 / src.1);
    match scale {
        Scale::Fill => wp.max(hp),
        Scale::Fit => wp.min(hp),
    }
}

/// The size Coil's desktop decoder gives for a raster: `Bitmap.makeFromImage`. It scales up for
/// exact precision, and truncates.
pub fn coil_raster_size(src: (u32, u32), target: Size, scale: Scale, precision: Precision, max: Size) -> (u32, u32) {
    let dst = compute_dst_size(src, target, scale, max);
    let mut m = compute_size_multiplier((f64::from(src.0), f64::from(src.1)), (dst.0 as f64, dst.1 as f64), scale);
    if precision == Precision::Inexact {
        m = m.min(1.0);
    }
    ((m * f64::from(src.0)) as u32, (m * f64::from(src.1)) as u32)
}

/// The size Coil's `SvgDecoder` gives. It ignores precision, so it scales up, and truncates. An
/// SVG with no size takes the destination size, from a source of 512 × 512.
pub fn coil_svg_size(svg: Option<[f32; 2]>, target: Size, scale: Scale, max: Size) -> (u32, u32) {
    let side = |v: f32| if v > 0.0 { v.round() as u32 } else { SVG_DEFAULT_SIZE };
    let (sw, sh) = svg.map_or((0.0, 0.0), |[w, h]| (w, h));
    let dst = compute_dst_size((side(sw), side(sh)), target, scale, max);
    if sw > 0.0 && sh > 0.0 {
        // Coil does this step in `Float`.
        let m = compute_size_multiplier((f64::from(sw), f64::from(sh)), (dst.0 as f32 as f64, dst.1 as f32 as f64), scale) as f32;
        ((m * sw) as u32, (m * sh) as u32)
    } else {
        (dst.0.clamp(0, i64::from(u32::MAX)) as u32, dst.1.clamp(0, i64::from(u32::MAX)) as u32)
    }
}

/// The size Rune gives when it fits `src` into a `square` (`rune-image`, `mips.rs`,
/// `scaled_dimensions`, and `svg.rs`, `svg_rgba_with_size`). A raster never grows; an SVG grows
/// up to 4096 px.
pub fn rune_size(src: &SourceInfo, square: u32) -> (u32, u32) {
    match src.kind {
        SourceKind::Raster => {
            let (w, h) = rune::image::scaled_dimensions(src.width, src.height, square.min(RUNE_MAX_SIDE));
            (w, h)
        }
        SourceKind::Svg { size } => {
            let [w, h] = size.unwrap_or([SVG_DEFAULT_SIZE as f32; 2]);
            let px = square.min(RUNE_MAX_SVG_SIDE);
            let k = px as f32 / w.max(h);
            (((w * k).round() as u32).clamp(1, px), ((h * k).round() as u32).clamp(1, px))
        }
    }
}

/// How to decode `src` for a request with this size, scale, precision, maximum size and animation
/// setting.
pub fn plan(src: &SourceInfo, target: Size, scale: Scale, precision: Precision, max: Size, animate: bool) -> Plan {
    let coil = match src.kind {
        SourceKind::Raster => coil_raster_size((src.width, src.height), target, scale, precision, max),
        SourceKind::Svg { size } => coil_svg_size(size, target, scale, max),
    };
    let square = coil.0.max(coil.1).max(1);
    let longest = src.width.max(src.height);
    let fits_max = |side: u32, max: Dimension| matches!(max, Dimension::Undefined) || matches!(max, Dimension::Pixels(m) if side <= m);
    // A full load decodes every frame at the source's size, so only when no scaling is needed.
    let full_load = animate && src.animated && !src.is_svg() && square >= longest && fits_max(src.width, max.width) && fits_max(src.height, max.height);
    let loaded = if full_load { (src.width, src.height) } else { rune_size(src, square) };
    let is_sampled = src.is_svg() || loaded.0 < src.width || loaded.1 < src.height;
    Plan { coil, square, loaded, full_load, still_frame: src.animated && !full_load, is_sampled }
}

/// True for SVG bytes, by Rune's rule (`rune-image`, `lib.rs`, `is_svg`): gzip (SVGZ), or markup
/// after an optional byte order mark and white space. No raster format starts with `<`.
pub fn sniff_svg(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return true;
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<')
}

/// True when `mime` names an SVG.
pub fn is_svg_mime(mime: Option<&str>) -> bool {
    mime.is_some_and(|m| m.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("image/svg+xml"))
}

/// Reads the source's size from its header. A raster's size is after EXIF orientation. An SVG's
/// size is its view box, or else its width and height, as Coil's `SvgDecoder` reads it with
/// `useViewBoundsAsIntrinsicSize`, its default.
pub fn read_header(bytes: &[u8], mime: Option<&str>) -> Result<SourceInfo, LoadError> {
    if is_svg_mime(mime) || sniff_svg(bytes) {
        let size = svg_size(bytes)?;
        let side = |v: f32| if v > 0.0 { v.round().max(1.0) as u32 } else { SVG_DEFAULT_SIZE };
        let (w, h) = size.map_or((SVG_DEFAULT_SIZE, SVG_DEFAULT_SIZE), |[w, h]| (side(w), side(h)));
        return Ok(SourceInfo { width: w, height: h, kind: SourceKind::Svg { size }, animated: false });
    }
    if let Some(png) = icns_png(bytes) {
        // Rune decodes an ICNS as its largest PNG representation, a still image (#688).
        return raster_header(png).map(|info| SourceInfo { animated: false, ..info });
    }
    raster_header(bytes)
}

/// The largest PNG representation in an ICNS container, the one Rune decodes
/// (`icns_png_with_limits` in rune-image's `decode.rs`), or `None` when `bytes` is not an ICNS
/// container or holds no PNG. Rune also skips a representation over its size limits; the decode
/// then fails either way.
fn icns_png(bytes: &[u8]) -> Option<&[u8]> {
    let be = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
    if !bytes.starts_with(b"icns") || be(4)? != bytes.len() {
        return None;
    }
    let (mut pos, mut best, mut area) = (8, None, 0u64);
    while pos < bytes.len() {
        let size = be(pos + 4)?;
        let end = pos.checked_add(size).filter(|end| size >= 8 && *end <= bytes.len())?;
        let chunk = &bytes[pos + 8..end];
        if chunk.starts_with(b"\x89PNG\r\n\x1a\n") && chunk.len() >= 24 {
            let side = |at: usize| u64::from(u32::from_be_bytes(chunk[at..at + 4].try_into().unwrap()));
            if side(16) * side(20) > area {
                (best, area) = (Some(chunk), side(16) * side(20));
            }
        }
        pos = end;
    }
    best
}

fn raster_header(bytes: &[u8]) -> Result<SourceInfo, LoadError> {
    use image::ImageDecoder;
    use image::metadata::Orientation;
    let error = |e: image::ImageError| LoadError::Decode(e.to_string());
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| LoadError::Decode(e.to_string()))?;
    let format = reader.format();
    let mut decoder = reader.into_decoder().map_err(error)?;
    let (w, h) = decoder.dimensions();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let turned = matches!(orientation, Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH);
    let (width, height) = if turned { (h, w) } else { (w, h) };
    drop(decoder);
    let animated = match format {
        Some(image::ImageFormat::Gif) => gif_frames(bytes) > 1,
        Some(image::ImageFormat::Png) => image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes)).and_then(|d| d.is_apng()).unwrap_or(false),
        Some(image::ImageFormat::WebP) => image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).is_ok_and(|d| d.has_animation()),
        _ => false,
    };
    if width == 0 || height == 0 {
        return Err(LoadError::Decode("the image has no pixels".into()));
    }
    Ok(SourceInfo { width, height, kind: SourceKind::Raster, animated })
}

/// Counts a GIF's image descriptors, up to two, by walking its blocks without decoding pixels.
fn gif_frames(bytes: &[u8]) -> usize {
    // Header (6), logical screen descriptor (7), then the global colour table.
    let Some(&flags) = bytes.get(10) else { return 0 };
    let mut i = 13 + if flags & 0x80 != 0 { 3 << ((flags & 7) + 1) } else { 0 };
    let skip_sub_blocks = |mut i: usize| -> Option<usize> {
        loop {
            let len = *bytes.get(i)? as usize;
            i += 1 + len;
            if len == 0 {
                return Some(i);
            }
        }
    };
    let mut frames = 0;
    while frames < 2 {
        match bytes.get(i) {
            Some(0x2C) => {
                frames += 1;
                let Some(&f) = bytes.get(i + 9) else { break };
                i += 10 + if f & 0x80 != 0 { 3 << ((f & 7) + 1) } else { 0 };
                i += 1; // LZW minimum code size
                match skip_sub_blocks(i) {
                    Some(n) => i = n,
                    None => break,
                }
            }
            Some(0x21) => match skip_sub_blocks(i + 2) {
                Some(n) => i = n,
                None => break,
            },
            _ => break,
        }
    }
    frames
}

/// The SVG's size as Coil reads it: the view box when there is one, else the document's width and
/// height. `None` when neither gives a positive size.
fn svg_size(bytes: &[u8]) -> Result<Option<[f32; 2]>, LoadError> {
    use resvg::usvg;
    let unzipped;
    let raw = if bytes.starts_with(&[0x1f, 0x8b]) {
        unzipped = usvg::decompress_svgz(bytes).map_err(|e| LoadError::Decode(e.to_string()))?;
        unzipped.as_slice()
    } else {
        bytes
    };
    let text = std::str::from_utf8(raw).map_err(|_| LoadError::Decode("the SVG is not UTF-8".into()))?;
    let options = usvg::roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = usvg::roxmltree::Document::parse_with_options(text, options).map_err(|e| LoadError::Decode(e.to_string()))?;
    let root = doc.root_element();
    if let Some(view_box) = root.attribute("viewBox") {
        let v: Vec<f32> = view_box.split(|c: char| c == ',' || c.is_ascii_whitespace()).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
        if let [_, _, w, h] = v[..]
            && w > 0.0
            && h > 0.0
        {
            return Ok(Some([w, h]));
        }
    }
    // No view box: the document's own size, with its units resolved. usvg gives 100 × 100 to a
    // document with no size at all, where Coil uses 512; only explicit sizes count here.
    if root.attribute("width").is_none() || root.attribute("height").is_none() {
        return Ok(None);
    }
    let tree = usvg::Tree::from_str(text, &usvg::Options::default()).map_err(|e| LoadError::Decode(e.to_string()))?;
    let size = tree.size();
    Ok(Some([size.width(), size.height()]).filter(|[w, h]| *w > 0.0 && *h > 0.0))
}
