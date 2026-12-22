//! Extension points for apps, without class loaders or Swing, after the platform's in Jewel 0.45:
//!
//! - **Locations.** The platform's `ImageResourceLocation` says where an image comes from. In Ruwel
//!   that is a path read from the [`IconSource`](super::IconSource)s of [`Icons`](super::Icons). A
//!   source may read any path its own way, such as `app:logo` from a database; a path without an
//!   extension is read as it is, with no variant files.
//! - **Loaders.** The platform's `ImageResourceLoader` turns a location into an image. An
//!   [`IconLoader`] decodes a format other than SVG and PNG; `Icons::with_loader` adds one, and
//!   loaders are tried in order before the built-in SVG and PNG decoders.
//! - **Layers and renderers.** The platform renders each kind of layer with its `IconLayerRenderer`,
//!   which paints through a `LayerPaintingContext`. A [`CustomLayer`] is a layer with its own
//!   renderer: it gives its size, which the icon lays out like any other layer, and paints into a
//!   [`LayerCanvas`] with the same calls as `LayerPaintingContext`.
//!
//! A custom layer and a shape are painted on the CPU, with the whole icon in one raster.
use super::layout::IconLayout;
use super::{IconUnit, Icons};
use resvg::tiny_skia as sk;
use std::sync::Arc;

/// Decodes icon files of a format Ruwel does not read itself (`ImageResourceLoader`).
pub trait IconLoader {
    /// Whether this loader decodes the file at `path`, usually by its extension.
    fn reads(&self, path: &str) -> bool;
    /// The file's own size in points, if it has one. Without one an image is 16 points square, as
    /// a bitmap is (`BaseImageIconLayerRenderer`).
    fn size(&self, _bytes: &[u8]) -> Option<(f32, f32)> { None }
    /// The image as straight-alpha sRGB RGBA8: width, height and pixels. `px` is the device-pixel
    /// size of the longer side the icon is drawn at; a bitmap may ignore it and is then scaled.
    fn decode(&self, bytes: &[u8], px: u32) -> Option<(u32, u32, Vec<u8>)>;
}

/// A layer with its own renderer (`IconLayer` with an `IconLayerRenderer`). It is laid out like a
/// shape: its size, after its layout modifiers, is the space it takes, and it paints into the box it
/// is placed in. No tint or stroke from a parent layout reaches it.
pub trait CustomLayer: Send + Sync {
    /// What this layer looks like, as text. Icons are cached by it, so two layers with the same id
    /// must paint the same.
    fn id(&self) -> String;
    /// Its own size, before any modifier.
    fn size(&self) -> (IconUnit, IconUnit);
    /// Paints the layer. `rect` is its box in device pixels from the icon's top-left corner, and
    /// `scale` is device pixels per point.
    fn paint(&self, canvas: &mut LayerCanvas, rect: [i32; 4], scale: f32);
}

/// A shared [`CustomLayer`], compared and printed by its id.
#[derive(Clone)]
pub struct Custom(pub Arc<dyn CustomLayer>);

impl Custom {
    pub fn new(layer: impl CustomLayer + 'static) -> Custom { Custom(Arc::new(layer)) }
}
impl std::fmt::Debug for Custom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Custom({:?})", self.0.id()) }
}
impl PartialEq for Custom {
    fn eq(&self, other: &Custom) -> bool { Arc::ptr_eq(&self.0, &other.0) || self.0.id() == other.0.id() }
}

/// How a circle or rectangle is drawn (`DrawMode`): filled, or cleared to transparent. The platform
/// also has a stroke mode, which none of its layers use; Ruwel leaves it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawMode { Fill, Clear }

/// The canvas a layered icon is painted on (`LayerPaintingContext`): one raster the size of the
/// icon, in device pixels, which the window shows through where it is clear.
pub struct LayerCanvas<'a> {
    pub(super) pixmap: &'a mut sk::Pixmap,
    pub(super) icons: &'a Icons,
    pub(super) dark: bool,
    pub(super) scale: f32,
    /// The layer's alpha, which multiplies every drawing call (a nested icon's and a fade's).
    /// The scale of the layouts and nested icons around the layer, which picks an image's size variant.
    pub(super) context: f32,
    pub(super) alpha: f32,
    /// What the drawing calls are cut at (`withClip`), if they are.
    pub(super) clip: Option<sk::Mask>,
}

impl LayerCanvas<'_> {
    /// Cuts the drawing calls that follow at `rect`, or at nothing.
    pub(super) fn set_clip(&mut self, rect: Option<[i32; 4]>) {
        self.clip = rect.and_then(|[x, y, w, h]| {
            let mut mask = sk::Mask::new(self.pixmap.width(), self.pixmap.height())?;
            if let Some(r) = sk::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
                mask.fill_path(&sk::PathBuilder::from_rect(r), sk::FillRule::Winding, false, sk::Transform::identity());
            }
            Some(mask)
        });
    }

    /// The canvas size in device pixels.
    pub fn size(&self) -> (u32, u32) { (self.pixmap.width(), self.pixmap.height()) }

    /// `drawCircle`: a circle of `radius` device pixels centred at (`x`, `y`), antialiased, with
    /// `color` (straight-alpha sRGB).
    pub fn draw_circle(&mut self, color: [u8; 4], x: f32, y: f32, radius: f32, mode: DrawMode) {
        if let Some(path) = sk::PathBuilder::from_circle(x, y, radius) {
            self.pixmap.fill_path(&path, &paint(color, mode, self.alpha), sk::FillRule::Winding, sk::Transform::identity(), self.clip.as_ref());
        }
    }

    /// `drawRect`: the rectangle `[x, y, width, height]` in device pixels.
    pub fn draw_rect(&mut self, color: [u8; 4], [x, y, w, h]: [i32; 4], mode: DrawMode) {
        if let Some(rect) = sk::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            self.pixmap.fill_rect(rect, &paint(color, mode, self.alpha), sk::Transform::identity(), self.clip.as_ref());
        }
    }

    /// `drawImage`: an icon file, read from the icons' sources in the canvas's theme, drawn into
    /// `rect` with the tint, alpha and stroke of `layout`.
    pub fn draw_image(&mut self, path: &str, rect: [i32; 4], layout: &IconLayout) {
        self.icons.draw_into(self.pixmap, path, rect, layout, self.dark, self.scale, self.context, self.alpha, self.clip.as_ref());
    }

    /// `drawImage` with pixels the layer made itself: straight-alpha sRGB RGBA8 of `width` by
    /// `height`, drawn into `rect` with bilinear filtering when it is scaled, as Jewel draws.
    pub fn draw_pixels(&mut self, width: u32, height: u32, rgba: &[u8], rect: [i32; 4]) {
        draw_rgba(self.pixmap, width, height, rgba, rect, self.alpha, self.clip.as_ref());
    }
}

fn paint(color: [u8; 4], mode: DrawMode, alpha: f32) -> sk::Paint<'static> {
    let mut p = sk::Paint::default();
    p.set_color_rgba8(color[0], color[1], color[2], (color[3] as f32 * alpha).round() as u8);
    p.anti_alias = true;
    p.blend_mode = match mode { DrawMode::Fill => sk::BlendMode::SourceOver, DrawMode::Clear => sk::BlendMode::Clear };
    p
}

/// Draws straight-alpha RGBA8 pixels into `rect` of `canvas`.
pub(super) fn draw_rgba(canvas: &mut sk::Pixmap, iw: u32, ih: u32, rgba: &[u8], [x, y, w, h]: [i32; 4], alpha: f32, clip: Option<&sk::Mask>) {
    if w <= 0 || h <= 0 || rgba.len() != (iw * ih * 4) as usize { return }
    let Some(mut src) = sk::Pixmap::new(iw, ih) else { return };
    for (p, s) in src.pixels_mut().iter_mut().zip(rgba.as_chunks::<4>().0) {
        *p = sk::ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
    }
    let t = sk::Transform::from_row(w as f32 / iw as f32, 0.0, 0.0, h as f32 / ih as f32, x as f32, y as f32);
    let quality = if (iw, ih) == (w as u32, h as u32) { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear };
    canvas.draw_pixmap(0, 0, src.as_ref(), &sk::PixmapPaint { quality, opacity: alpha, ..Default::default() }, t, clip);
}
