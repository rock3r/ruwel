//! Icon layout: how big an icon is drawn and where, from its margin and scale modifiers. This is
//! the arithmetic of the IntelliJ Platform's new icon pipeline at 263.7307.200 (`LayerLayout`,
//! `CompoundSize`, `DefaultScale`, `Scaling.resolve` and `IconUnit.asPixels` in `platform/icons-impl`),
//! which Jewel's standalone `Icon` uses too.
//!
//! Sizes are worked out in device pixels and rounded as Kotlin's `roundToInt` does, step by step,
//! so that an icon lands on the same pixels as in the platform:
//!
//! 1. The icon's own size, in points, is its SVG size (16 when it has none).
//! 2. The layer's scale modifier and margins give the space the icon takes (`consumedSpace`).
//! 3. A scale passed to the whole icon (Jewel's `Icon(scale = ...)`) multiplies that space, and
//!    becomes the context scale that every later measurement is multiplied by.
//! 4. The image is placed at its margins, at its own size times the layer's scale.

/// A length: display points, multiplied by the display density, or device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconUnit { Dp(f64), Px(i32) }

impl IconUnit {
    /// `IconUnit.asFractionalPixels`.
    fn fractional(self, s: Scaling) -> f32 {
        match self {
            IconUnit::Px(v) => s.context * v as f32,
            IconUnit::Dp(v) => (s.density as f64 * s.context as f64 * v) as f32,
        }
    }
    /// `IconUnit.asPixels`.
    fn pixels(self, s: Scaling) -> i32 { round(self.fractional(s)) }
}

/// How a layer's or an icon's size changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconScale {
    /// `factor(x)`: the size times `x`.
    Factor(f64),
    /// `fitArea(width, height, relative)`: the largest size that fits the area, keeping the
    /// icon's proportions. With `relative`, the area follows the context scale.
    FitArea { width: IconUnit, height: IconUnit, relative: bool },
    /// `fillArea(width, height, relative)`, as the platform computes it (see `factor`).
    FillArea { width: IconUnit, height: IconUnit, relative: bool },
}

impl IconScale {
    /// `IconScale.toFactor`. Fill area divides the icon's size by the area's, the inverse of
    /// fit area, exactly as `DefaultFillAreaScale` does at the pinned revision
    /// (docs/JEWEL_FINDINGS.md).
    fn factor(self, density: f32, width: i32, height: i32, context: f32) -> f32 {
        match self {
            IconScale::Factor(f) => f as f32,
            IconScale::FitArea { width: w, height: h, relative } | IconScale::FillArea { width: w, height: h, relative } => {
                if width <= 0 || height <= 0 { return 0.0 }
                let s = Scaling { density, context: if relative { context } else { 1.0 } };
                let (rw, rh) = (w.fractional(s), h.fractional(s));
                if matches!(self, IconScale::FitArea { .. }) { (rw / width as f32).min(rh / height as f32) }
                else { (width as f32 / rw).max(height as f32 / rh) }
            }
        }
    }

    fn relative(self) -> bool {
        match self { IconScale::Factor(_) => true, IconScale::FitArea { relative, .. } | IconScale::FillArea { relative, .. } => relative }
    }
}

/// Where an icon sits in a slot larger than itself (`IconAlign`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vertical { Top, Center, Bottom }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizontal { Left, Center, Right }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconAlign { pub vertical: Vertical, pub horizontal: Horizontal }

/// The density of the display and the context scale (`DefaultScalingContext`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scaling { density: f32, context: f32 }

/// Kotlin's `Float.roundToInt`: half rounds up (`Math.round`).
fn round(v: f32) -> i32 { (v + 0.5).floor() as i32 }

/// The layout modifiers of one icon layer: its margins and its scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconLayout {
    /// Left, top, right and bottom margins.
    pub margin: Option<[IconUnit; 4]>,
    pub scale: Option<IconScale>,
    /// Used only inside a slot (see [`IconLayout::place_in`]). A single icon has none, so its
    /// align changes nothing, as in the platform and Jewel; layered icons (#32) give slots.
    pub align: Option<IconAlign>,
    /// `alpha(...)`: multiplies the icon's coverage. 1 when unset.
    pub alpha: Option<f32>,
    /// `colorFilter(ColorFilter.tint(color, blendMode))`.
    pub tint: Option<super::paint::Tint>,
}

/// Where an icon is drawn, in device pixels: the size of the whole icon, and the image's box in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed { pub width: i32, pub height: i32, pub image: [i32; 4] }

impl IconLayout {
    pub fn new() -> IconLayout { IconLayout::default() }
    /// `margin(left, top, right, bottom)`.
    pub fn margin(mut self, left: IconUnit, top: IconUnit, right: IconUnit, bottom: IconUnit) -> IconLayout {
        self.margin = Some([left, top, right, bottom]); self
    }
    /// `scale(...)`.
    pub fn scale(mut self, scale: IconScale) -> IconLayout { self.scale = Some(scale); self }
    /// `align(...)`.
    pub fn align(mut self, align: IconAlign) -> IconLayout { self.align = Some(align); self }
    /// `alpha(...)`.
    pub fn alpha(mut self, alpha: f32) -> IconLayout { self.alpha = Some(alpha); self }
    /// `colorFilter(ColorFilter.tint(color, blendMode))`.
    pub fn tint(mut self, tint: super::paint::Tint) -> IconLayout { self.tint = Some(tint); self }
    /// Whether the icon's pixels are painted (tinted or faded) before drawing.
    pub fn painted(&self) -> bool { self.tint.is_some() || self.alpha.is_some_and(|a| a != 1.0) }

    fn margins(&self) -> [IconUnit; 4] { self.margin.unwrap_or([IconUnit::Dp(0.0); 4]) }

    /// `LayerLayout.consumedSpace(scaling)` for an image `w` x `h` points.
    fn consumed(&self, w: f64, h: f64, s: Scaling) -> (i32, i32) {
        // The layer's own size, as `CompoundSize`s: a factor multiplies the rounded pixel size,
        // an area replaces it.
        let inner = Scaling { density: s.density, context: if self.scale.is_none_or(|sc| sc.relative()) { s.context } else { 1.0 } };
        let (iw, ih) = match self.scale {
            Some(IconScale::Factor(f)) => (
                round(IconUnit::Dp(w).pixels(inner) as f32 * f as f32),
                round(IconUnit::Dp(h).pixels(inner) as f32 * f as f32),
            ),
            Some(IconScale::FitArea { width, height, .. }) | Some(IconScale::FillArea { width, height, .. }) =>
                (width.pixels(inner), height.pixels(inner)),
            None => (IconUnit::Dp(w).pixels(inner), IconUnit::Dp(h).pixels(inner)),
        };
        let [l, t, r, b] = self.margins();
        (l.pixels(s) + iw.max(0) + r.pixels(s), t.pixels(s) + ih.max(0) + b.pixels(s))
    }

    /// The icon's size and the image's box, for an image `w` x `h` points on a display of
    /// `density`, with `icon_scale` passed to the whole icon (`Scaling.resolve`, then
    /// `LayerLayout.placement` in a context with no slot, as Jewel's `Icon` draws).
    pub fn place(&self, w: f64, h: f64, density: f32, icon_scale: Option<IconScale>) -> Placed {
        self.place_in(w, h, density, icon_scale, None)
    }

    /// Like [`IconLayout::place`], in a slot of `slot` device pixels. `LayerLayout.placement`
    /// applies align only when the painting context has a slot; Jewel's `Icon` paints a single
    /// icon in a context without one (`ComposeLayerPaintingContext(this, scaling = ...)`), so
    /// [`IconLayout::place`] passes none.
    pub fn place_in(&self, w: f64, h: f64, density: f32, icon_scale: Option<IconScale>, slot: Option<(i32, i32)>) -> Placed {
        let (ow, oh) = self.consumed(w, h, Scaling { density, context: 1.0 });
        let f = icon_scale.map_or(1.0, |sc| sc.factor(density, ow, oh, 1.0));
        let (width, height) = (round(ow as f32 * f), round(oh as f32 * f));
        let s = Scaling { density, context: f };
        let (dw, dh) = (IconUnit::Dp(w).pixels(s), IconUnit::Dp(h).pixels(s));
        let lf = self.scale.map_or(1.0, |sc| sc.factor(density, dw, dh, f));
        let [l, t, r, b] = self.margins();
        let (x, y, iw, ih) = (l.pixels(s), t.pixels(s), round(dw as f32 * lf), round(dh as f32 * lf));
        // `LayerLayout.placement`: integer offsets from the slot, then clamped at 0.
        let (mut dx, mut dy) = (0, 0);
        if let (Some(a), Some((sw, sh))) = (self.align, slot) {
            if sh > 0 {
                dy = match a.vertical { Vertical::Center => sh / 2 - ih / 2 - y, Vertical::Bottom => sh - y - b.pixels(s) - ih, Vertical::Top => 0 };
            }
            if sw > 0 {
                dx = match a.horizontal { Horizontal::Center => sw / 2 - iw / 2 - x, Horizontal::Right => sw - x - r.pixels(s) - iw, Horizontal::Left => 0 };
            }
        }
        Placed { width, height, image: [(x + dx).max(0), (y + dy).max(0), iw, ih] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IconUnit::{Dp, Px};

    #[test]
    fn rounding_is_kotlins_round_half_up() {
        assert_eq!(round(2.5), 3);
        assert_eq!(round(2.49), 2);
        assert_eq!(round(-0.5), 0);
    }

    #[test]
    fn a_plain_icon_is_its_svg_size_at_the_display_density() {
        let p = IconLayout::new().place(16.0, 16.0, 2.0, None);
        assert_eq!(p, Placed { width: 32, height: 32, image: [0, 0, 32, 32] });
        let p = IconLayout::new().place(16.0, 16.0, 1.25, None);
        assert_eq!(p, Placed { width: 20, height: 20, image: [0, 0, 20, 20] });
    }

    #[test]
    fn margins_add_space_and_move_the_image() {
        let m = IconLayout::new().margin(Dp(2.0), Dp(1.0), Dp(3.0), Px(4));
        // At 2x: left 4 px, top 2 px, right 6 px, bottom 4 px (pixels are not multiplied by density).
        assert_eq!(m.place(16.0, 16.0, 2.0, None), Placed { width: 42, height: 38, image: [4, 2, 32, 32] });
        // At 1.5x the 1 dp top margin is 1.5 px, which rounds up to 2.
        assert_eq!(m.place(16.0, 16.0, 1.5, None), Placed { width: 24 + 3 + 5, height: 2 + 24 + 4, image: [3, 2, 24, 24] });
    }

    #[test]
    fn a_layer_factor_scales_the_rounded_pixel_size() {
        let p = IconLayout::new().scale(IconScale::Factor(1.25)).place(16.0, 16.0, 2.0, None);
        assert_eq!(p, Placed { width: 40, height: 40, image: [0, 0, 40, 40] });
        // At 1.25x: 20 px, times 1.3 is 26.
        let p = IconLayout::new().scale(IconScale::Factor(1.3)).place(16.0, 16.0, 1.25, None);
        assert_eq!(p.image, [0, 0, 26, 26]);
    }

    #[test]
    fn an_icon_scale_multiplies_everything_including_the_margins() {
        let m = IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0));
        let p = m.place(16.0, 16.0, 2.0, Some(IconScale::Factor(1.5)));
        // Unscaled: 4 + 32 + 4 = 40 px; times 1.5 = 60. Margins at context 1.5: 6 px; image 48.
        assert_eq!(p, Placed { width: 60, height: 60, image: [6, 6, 48, 48] });
    }

    #[test]
    fn fit_area_takes_the_area_and_scales_the_image_to_fit() {
        let fit = IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(20.0), relative: true });
        // The layer takes the whole 24 x 20 pt area; the 16 pt image grows by min(48/32, 40/32).
        assert_eq!(fit.place(16.0, 16.0, 2.0, None), Placed { width: 48, height: 40, image: [0, 0, 40, 40] });
    }

    #[test]
    fn fill_area_divides_as_the_platform_does() {
        let fill = IconLayout::new().scale(IconScale::FillArea { width: Dp(24.0), height: Dp(20.0), relative: true });
        // DefaultFillAreaScale: max(32/48, 32/40) = 0.8, so the 32 px image shrinks to 26 (25.6).
        assert_eq!(fill.place(16.0, 16.0, 2.0, None), Placed { width: 48, height: 40, image: [0, 0, 26, 26] });
    }

    const BOTTOM_RIGHT: IconAlign = IconAlign { vertical: Vertical::Bottom, horizontal: Horizontal::Right };

    #[test]
    fn align_changes_nothing_for_a_single_icon_as_in_jewel() {
        // Jewel's Icon paints a single icon without a slot, so LayerLayout.placement skips align.
        let plain = IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0));
        assert_eq!(plain.align(BOTTOM_RIGHT).place(16.0, 16.0, 2.0, None), plain.place(16.0, 16.0, 2.0, None));
    }

    #[test]
    fn in_a_slot_align_moves_the_image_with_integer_halves() {
        // For #32's layers: a 32 px image in a 41 x 41 slot. Centre uses integer division
        // (41 / 2 - 32 / 2 = 4), bottom-right keeps the far margin (41 - 0 - 0 - 32 = 9).
        let center = IconLayout::new().align(IconAlign { vertical: Vertical::Center, horizontal: Horizontal::Center });
        assert_eq!(center.place_in(16.0, 16.0, 2.0, None, Some((41, 41))).image, [4, 4, 32, 32]);
        let br = IconLayout::new().margin(Dp(0.0), Dp(0.0), Dp(1.0), Dp(1.0)).align(BOTTOM_RIGHT);
        assert_eq!(br.place_in(16.0, 16.0, 2.0, None, Some((41, 41))).image, [7, 7, 32, 32]);
    }

    #[test]
    fn an_absolute_area_ignores_the_icon_scale() {
        let abs = IconLayout::new().scale(IconScale::FitArea { width: Dp(20.0), height: Dp(20.0), relative: false });
        let rel = IconLayout::new().scale(IconScale::FitArea { width: Dp(20.0), height: Dp(20.0), relative: true });
        let icon = Some(IconScale::Factor(2.0));
        assert_eq!(abs.place(16.0, 16.0, 1.0, icon).image[2], 20, "the area stays 20 px");
        assert_eq!(rel.place(16.0, 16.0, 1.0, icon).image[2], 40, "the area grows with the icon scale");
    }
}
