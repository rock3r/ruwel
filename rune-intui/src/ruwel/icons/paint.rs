//! Icon paint: the alpha and tint modifiers of the new icon API (`AlphaIconModifier`,
//! `ColorFilterModifier` with `ColorFilter.tint(color, blendMode)` at 263.7307.200).
//!
//! Jewel draws an icon layer through a Compose `ColorFilter.tint(color, blendMode)` and the layer's
//! alpha, which Skia applies to the rasterized icon: the tint colour is the source, each icon pixel
//! the destination, and the result is multiplied by the alpha. Ruwel does the same to the icon's
//! pixels, with the formulas of Skia's raster pipeline (`SkRasterPipeline_opts.h`), on premultiplied
//! sRGB values in 0..1.

/// The blend modes the platform's tint accepts (`com.intellij.platform.icons.design.BlendMode`),
/// which Jewel maps one to one onto Compose's and Skia's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendMode { SrcIn, Hue, Saturation, Luminosity, Color, Multiply }

/// A tint: the colour, as straight-alpha sRGB, and how it blends with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tint { pub color: [u8; 4], pub mode: BlendMode }

impl Tint {
    /// A tint from a Rune colour, in straight sRGB bytes as the painter takes it.
    pub fn color(color: rune::Color, mode: BlendMode) -> Tint {
        let h = color.hex();
        let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
        Tint { color: [b(1), b(3), b(5), b(7)], mode }
    }
    /// A tint from a `#RRGGBB` or `#RRGGBBAA` colour.
    pub fn hex(color: &str, mode: BlendMode) -> Option<Tint> {
        let d = color.strip_prefix('#')?;
        let b = |i: usize| u8::from_str_radix(d.get(i..i + 2)?, 16).ok();
        let color = match d.len() { 6 => [b(0)?, b(2)?, b(4)?, 255], 8 => [b(0)?, b(2)?, b(4)?, b(6)?], _ => return None };
        Some(Tint { color, mode })
    }
}

fn lum(c: [f32; 3]) -> f32 { c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11 }
fn sat(c: [f32; 3]) -> f32 { c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) }

/// Skia's `set_sat`: the colour's channels stretched to saturation `s`, keeping their order.
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (mn, mx) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let range = mx - mn;
    c.map(|x| if range == 0.0 { 0.0 } else { (x - mn) * s / range })
}

/// Skia's `set_lum`: the colour moved to luminosity `l`.
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    c.map(|x| x + d)
}

/// Skia's `clip_color`: brings channels back into 0..a around the luminosity.
fn clip_color(c: [f32; 3], a: f32) -> [f32; 3] {
    let (mn, mx, l) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]), lum(c));
    c.map(|x| {
        let mut x = x;
        if mn < 0.0 && l - mn != 0.0 { x = l + (x - l) * l / (l - mn); }
        if mx > a && mx - l != 0.0 { x = l + (x - l) * (a - l) / (mx - l); }
        x.max(0.0)
    })
}

/// One premultiplied pixel `d` (0..1, alpha last) blended with the premultiplied source `s`.
fn blend(mode: BlendMode, s: [f32; 4], d: [f32; 4]) -> [f32; 4] {
    let (sa, da) = (s[3], d[3]);
    let (sc, dc) = ([s[0], s[1], s[2]], [d[0], d[1], d[2]]);
    let a = sa + da - sa * da;
    // The non-separable modes: Skia's `hue`, `saturation`, `color` and `luminosity` stages.
    let non_sep = |m: [f32; 3]| -> [f32; 4] {
        let m = clip_color(m, sa * da);
        let ch = |i: usize| sc[i] * (1.0 - da) + dc[i] * (1.0 - sa) + m[i];
        [ch(0), ch(1), ch(2), a]
    };
    match mode {
        BlendMode::SrcIn => [s[0] * da, s[1] * da, s[2] * da, sa * da],
        BlendMode::Multiply => {
            let ch = |i: usize| sc[i] * (1.0 - da) + dc[i] * (1.0 - sa) + sc[i] * dc[i];
            [ch(0), ch(1), ch(2), a]
        }
        BlendMode::Hue => non_sep(set_lum(set_sat(sc.map(|x| x * sa), sat(dc) * sa), lum(dc) * sa)),
        BlendMode::Saturation => non_sep(set_lum(set_sat(dc.map(|x| x * sa), sat(sc) * da), lum(dc) * sa)),
        BlendMode::Color => non_sep(set_lum(sc.map(|x| x * da), lum(dc) * sa)),
        BlendMode::Luminosity => non_sep(set_lum(dc.map(|x| x * sa), lum(sc) * da)),
    }
}

/// Applies `tint`, then `alpha`, to straight-alpha sRGB RGBA8 pixels, as Skia does when Jewel draws
/// the icon with `ColorFilter.tint` and the layer's alpha.
pub fn paint(rgba: &mut [u8], tint: Option<Tint>, alpha: f32) {
    let f = |v: u8| v as f32 / 255.0;
    let s = tint.map(|t| { let a = f(t.color[3]); [f(t.color[0]) * a, f(t.color[1]) * a, f(t.color[2]) * a, a] });
    for p in rgba.as_chunks_mut::<4>().0 {
        let da = f(p[3]);
        let mut c = [f(p[0]) * da, f(p[1]) * da, f(p[2]) * da, da];
        if let (Some(t), Some(s)) = (tint, s) { c = blend(t.mode, s, c); }
        let c = c.map(|v| v.clamp(0.0, 1.0) * alpha.clamp(0.0, 1.0));
        let out = if c[3] <= 0.0 { [0.0; 4] } else { [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]] };
        for i in 0..4 { p[i] = (out[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8; }
    }
}

/// Jewel's `Modifier.disabledAppearance` (`DisabledAppearance.kt`): the gray filter for a disabled
/// control's content, applied to straight-alpha sRGB RGBA8 pixels. It ports the runtime shader
/// Jewel gives Skia, with its uniforms as Jewel computes them from the theme's
/// `DisabledAppearanceValues`: brightness b^3 / 10000, contrast c / 100 and alpha a / 100.
pub fn disabled_appearance(rgba: &mut [u8], brightness: i32, contrast: i32, alpha: i32) {
    let b = ((brightness as f64).powi(3) / 10000.0) as f32;
    let c = contrast as f32 / 100.0;
    let alpha_scale = alpha as f32 / 100.0;
    for p in rgba.as_chunks_mut::<4>().0 {
        let [r, g, bl, a] = p.map(|v| v as f32 / 255.0);
        let mut gray = r * 0.30 + g * 0.59 + bl * 0.11;
        gray = if b >= 0.0 { (gray + b) / (1.0 + b) } else { gray / (1.0 - b) };
        gray = if c >= 0.0 {
            if gray >= 0.5 { gray + (1.0 - gray) * c } else { gray - gray * c }
        } else {
            0.5 + (gray - 0.5) * (c + 1.0)
        };
        let gray = (gray.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let a = ((a * alpha_scale).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        *p = if a == 0 { [0; 4] } else { [gray, gray, gray, a] };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disabled(pixel: [u8; 4], values: (i32, i32, i32)) -> [u8; 4] {
        let mut p = pixel.to_vec();
        disabled_appearance(&mut p, values.0, values.1, values.2);
        [p[0], p[1], p[2], p[3]]
    }

    /// Worked through Jewel's shader by hand. Light (33, -35, 100): brightness 3.5937 and contrast
    /// -0.35, so black becomes 0.5 + (0.7823 - 0.5) * 0.65 = 0.6835, gray 174, and white 0.825,
    /// gray 210. Dark (-70, -70, 100): brightness -34.3, so white becomes 0.5 + (0.0283 - 0.5) * 0.3
    /// = 0.3585, gray 91. Alpha is kept, and a transparent pixel stays transparent.
    #[test]
    fn disabled_appearance_follows_jewels_shader() {
        let light = (33, -35, 100);
        assert_eq!(disabled([0, 0, 0, 255], light), [174, 174, 174, 255]);
        assert_eq!(disabled([255, 255, 255, 128], light), [210, 210, 210, 128]);
        assert_eq!(disabled([255, 255, 255, 255], (-70, -70, 100)), [91, 91, 91, 255]);
        assert_eq!(disabled([10, 20, 30, 0], light), [0, 0, 0, 0]);
        assert_eq!(disabled([0, 0, 0, 200], (0, 0, 50)), [0, 0, 0, 100]);
    }

    fn one(pixel: [u8; 4], tint: Option<Tint>, alpha: f32) -> [u8; 4] {
        let mut p = pixel.to_vec();
        paint(&mut p, tint, alpha);
        [p[0], p[1], p[2], p[3]]
    }
    fn t(c: &str, m: BlendMode) -> Option<Tint> { Tint::hex(c, m) }

    #[test]
    fn src_in_paints_the_tint_with_the_icons_coverage() {
        assert_eq!(one([0x6c, 0x70, 0x7e, 255], t("#DB3B4B", BlendMode::SrcIn), 1.0), [0xdb, 0x3b, 0x4b, 255]);
        assert_eq!(one([0x6c, 0x70, 0x7e, 128], t("#DB3B4B", BlendMode::SrcIn), 1.0), [0xdb, 0x3b, 0x4b, 128]);
        assert_eq!(one([0, 0, 0, 0], t("#DB3B4B", BlendMode::SrcIn), 1.0), [0, 0, 0, 0]);
    }

    #[test]
    fn multiply_darkens_by_the_tint() {
        // White times the tint is the tint; grey 0x80 times 0x80 is 0x40.
        assert_eq!(one([255, 255, 255, 255], t("#3574F0", BlendMode::Multiply), 1.0), [0x35, 0x74, 0xf0, 255]);
        assert_eq!(one([128, 128, 128, 255], t("#808080", BlendMode::Multiply), 1.0), [64, 64, 64, 255]);
    }

    #[test]
    fn color_keeps_the_icons_luminosity_and_takes_the_tints_hue_and_saturation() {
        let grey = [0x6c, 0x70, 0x7e, 255];
        let out = one(grey, t("#DB3B4B", BlendMode::Color), 1.0);
        let l = |c: [u8; 4]| lum([c[0] as f32, c[1] as f32, c[2] as f32]);
        assert!((l(out) - l(grey)).abs() < 1.0, "{out:?} keeps the luminosity");
        assert!(out[0] > out[1] && out[0] > out[2], "{out:?} turns red");
    }

    #[test]
    fn luminosity_takes_the_tints_luminosity() {
        let out = one([0x6c, 0x70, 0x7e, 255], t("#FFFFFF", BlendMode::Luminosity), 1.0);
        assert!(out.iter().take(3).all(|&c| c > 0xf0), "{out:?} is nearly white");
    }

    #[test]
    fn hue_and_saturation_leave_a_grey_icon_grey() {
        // A grey has no saturation, so Hue (the icon's saturation) and Saturation of a grey tint keep it grey.
        let grey = [0x80, 0x80, 0x80, 255];
        assert_eq!(one(grey, t("#DB3B4B", BlendMode::Hue), 1.0), grey);
        assert_eq!(one([0xdb, 0x3b, 0x4b, 255], t("#808080", BlendMode::Saturation), 1.0)[..3].iter().collect::<std::collections::HashSet<_>>().len(), 1);
    }

    #[test]
    fn alpha_multiplies_the_coverage_after_the_tint() {
        assert_eq!(one([0x6c, 0x70, 0x7e, 255], None, 0.5), [0x6c, 0x70, 0x7e, 128]);
        assert_eq!(one([0x6c, 0x70, 0x7e, 255], t("#DB3B4B", BlendMode::SrcIn), 0.5), [0xdb, 0x3b, 0x4b, 128]);
    }

    #[test]
    fn hex_parses_the_tint() {
        assert_eq!(Tint::hex("#3574F0", BlendMode::SrcIn), Some(Tint { color: [0x35, 0x74, 0xf0, 255], mode: BlendMode::SrcIn }));
        assert_eq!(Tint::hex("#3574F080", BlendMode::Hue).map(|t| t.color[3]), Some(0x80));
        assert_eq!(Tint::hex("3574F0", BlendMode::Hue), None);
    }
}
