//! Icon layout: how big an icon is drawn and where, from its margin and scale modifiers. This is
//! the arithmetic of the IntelliJ Platform's new icon pipeline as Jewel 0.45 builds it
//! (`LayerLayout`, `LayerMeasure`, `DefaultScale`, `Scaling.resolve` and `IconUnit.asPixels` in
//! `platform/icons-impl`), which Jewel's standalone `Icon` uses too.
//!
//! Sizes are worked out in device pixels and rounded as Kotlin's `roundToInt` does, step by step,
//! so that an icon lands on the same pixels as in the platform:
//!
//! 1. The icon's own size, in points, is its SVG size (16 when it has none).
//! 2. The layer's scale gives its box, and its margins are added around it. A factor and a fit
//!    give a box as big as the scaled content. A fill gives a box as big as its area, centres the
//!    content in it and cuts what reaches past it.
//! 3. A factor passed to the whole icon (Jewel's `Icon(scale = ...)`) becomes the context scale
//!    that every measurement is multiplied by.
//! 4. The image is placed at its margins, at the size step 2 gave it.

/// A length: display points, multiplied by the display density, or device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconUnit { Dp(f64), Px(i32) }

impl IconUnit {
    /// `IconUnit.asFractionalPixels`.
    pub(super) fn fractional(self, s: Scaling) -> f32 {
        match self {
            IconUnit::Px(v) => s.context * v as f32,
            IconUnit::Dp(v) => (s.density as f64 * s.context as f64 * v) as f32,
        }
    }
    /// `IconUnit.asPixels`.
    pub(super) fn pixels(self, s: Scaling) -> i32 { round(self.fractional(s)) }
}

/// How a layer's or an icon's size changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconScale {
    /// `factor(x)`: the size times `x`.
    Factor(f64),
    /// `fitArea(width, height, relative)`: the largest size that fits the area, keeping the
    /// icon's proportions. With `relative`, the area follows the context scale.
    FitArea { width: IconUnit, height: IconUnit, relative: bool },
    /// `fillArea(width, height, relative)`: the smallest size that covers the area, keeping the
    /// icon's proportions. The layer takes the area, and what reaches past it is cut.
    FillArea { width: IconUnit, height: IconUnit, relative: bool },
}

impl IconScale {
    /// `IconScale.toFactor`. An area that is not relative ignores the context scale, but keeps the
    /// scale of the whole icon.
    pub(super) fn factor(self, s: Scaling, width: i32, height: i32) -> f32 {
        let (w, h, fit) = match self {
            IconScale::Factor(f) => return f as f32,
            IconScale::FitArea { width, height, .. } => (width, height, true),
            IconScale::FillArea { width, height, .. } => (width, height, false),
        };
        if width <= 0 || height <= 0 { return 0.0 }
        let area = self.area_scaling(s);
        let (fw, fh) = (w.fractional(area) / width as f32, h.fractional(area) / height as f32);
        if fit { fw.min(fh) } else { fw.max(fh) }
    }

    /// The scaling an area is measured in.
    pub(super) fn area_scaling(self, s: Scaling) -> Scaling { if self.absolute() { Scaling { context: s.icon, ..s } } else { s } }

    /// Whether this is an area with `relative = false`.
    pub(super) fn absolute(self) -> bool {
        matches!(self, IconScale::FitArea { relative: false, .. } | IconScale::FillArea { relative: false, .. })
    }
}

/// Where an icon sits in a slot larger than itself (`IconAlign`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vertical { Top, Center, Bottom }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizontal { Left, Center, Right }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconAlign { pub vertical: Vertical, pub horizontal: Horizontal }

/// The density of the display, the context scale, and the part of it that is the scale of the whole
/// icon (`DefaultScalingContext`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scaling { pub(super) density: f32, pub(super) context: f32, pub(super) icon: f32 }

impl Scaling {
    /// `ScalingContext.nested`: inside a layer scaled by `factor`.
    pub(super) fn nested(self, factor: f32) -> Scaling { Scaling { context: self.context * factor, ..self } }
}

/// Kotlin's `Float.roundToInt`: half rounds up (`Math.round`).
pub(super) fn round(v: f32) -> i32 { (v + 0.5).floor() as i32 }

/// The layout modifiers of one icon layer: its margins and its scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconLayout {
    /// Left, top, right and bottom margins.
    pub margin: Option<[IconUnit; 4]>,
    pub scale: Option<IconScale>,
    /// Where the image sits in its slot. The icon gives each top-level layer a slot the size of
    /// the whole icon, so a single layer moves only where its own space is larger than its box
    /// (uneven margins centred); see `icons::layers`.
    pub align: Option<IconAlign>,
    /// `alpha(...)`: multiplies the icon's coverage. 1 when unset.
    pub alpha: Option<f32>,
    /// `colorFilter(ColorFilter.tint(color, blendMode))`.
    pub tint: Option<super::paint::Tint>,
    /// `cutoutMargin(size)`: an image or a shape first clears the layers below it this far around
    /// itself (see `icons::layers`).
    pub cutout: Option<IconUnit>,
    /// `stroke(color)`: draws the image as a one-colour outline (see `icons::stroke`). Straight-alpha
    /// sRGB.
    pub stroke: Option<[u8; 4]>,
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
    /// `cutoutMargin(size)`.
    pub fn cutout(mut self, size: IconUnit) -> IconLayout { self.cutout = Some(size); self }
    /// `stroke(color)`.
    pub fn stroke(mut self, color: [u8; 4]) -> IconLayout { self.stroke = Some(color); self }
    /// Whether the icon's pixels are painted (tinted or faded) before drawing.
    pub fn painted(&self) -> bool { self.tint.is_some() || self.alpha.is_some_and(|a| a != 1.0) }

    pub(super) fn margins(&self) -> [IconUnit; 4] { self.margin.unwrap_or([IconUnit::Dp(0.0); 4]) }

    /// The icon's size and the image's box, for an image `w` x `h` points on a display of
    /// `density`, with `icon_scale` passed to the whole icon: a one-layer icon, laid out as
    /// `icons::layers::compose` lays out any icon.
    pub fn place(&self, w: f64, h: f64, density: f32, icon_scale: Option<IconScale>) -> Placed {
        let c = super::layers::compose(&[super::layers::IconLayer::image("", *self)], density, icon_scale, &|_| (w, h));
        Placed { width: c.width, height: c.height, image: c.drawn[0].rect }
    }
}

#[cfg(test)]
mod tests {
    use super::super::layers::IconLayer;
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
    fn fit_area_takes_the_size_of_the_image_scaled_to_fit() {
        let fit = IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(20.0), relative: true });
        // The 32 px image grows by min(48/32, 40/32) to 40 px, and the layer takes that.
        assert_eq!(fit.place(16.0, 16.0, 2.0, None), Placed { width: 40, height: 40, image: [0, 0, 40, 40] });
    }

    #[test]
    fn fill_area_covers_the_area_and_centres_the_image_in_it() {
        let fill = IconLayout::new().scale(IconScale::FillArea { width: Dp(24.0), height: Dp(20.0), relative: true });
        // max(48/32, 40/32) = 1.5: a 48 px image in a 48 x 40 px box, 4 px past the top and bottom.
        assert_eq!(fill.place(16.0, 16.0, 2.0, None), Placed { width: 48, height: 40, image: [0, -4, 48, 48] });
    }

    const BOTTOM_RIGHT: IconAlign = IconAlign { vertical: Vertical::Bottom, horizontal: Horizontal::Right };

    #[test]
    fn bottom_right_moves_nothing_when_the_margins_fill_the_slot() {
        // The single layer's slot is its own space, margins included: bottom-right lands where the
        // margins already put the image (icons::layers covers the cases where align does move it).
        let plain = IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0));
        assert_eq!(plain.align(BOTTOM_RIGHT).place(16.0, 16.0, 2.0, None), plain.place(16.0, 16.0, 2.0, None));
    }

    #[test]
    fn an_absolute_area_keeps_the_icon_scale_but_not_a_parents() {
        let fit = |relative| IconLayout::new().scale(IconScale::FitArea { width: Dp(20.0), height: Dp(20.0), relative });
        // The scale of the whole icon reaches both.
        let icon = Some(IconScale::Factor(2.0));
        assert_eq!(fit(false).place(16.0, 16.0, 1.0, icon).image[2], 40);
        assert_eq!(fit(true).place(16.0, 16.0, 1.0, icon).image[2], 40);
        // The scale of a parent layer reaches only the relative one.
        let inside = |relative| {
            let row = IconLayer::row(IconLayout::new().scale(IconScale::Factor(0.5)), vec![IconLayer::image("", fit(relative))]);
            let c = super::super::layers::compose(&[row], 1.0, None, &|_| (16.0, 16.0));
            (c.width, c.drawn[0].rect[2])
        };
        assert_eq!(inside(false), (20, 20));
        assert_eq!(inside(true), (10, 10));
    }
}
