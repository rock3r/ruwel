//! Stroke icons: the `stroke(color)` modifier of the new icon API, which draws an icon as a
//! one-colour outline. This follows the IntelliJ Platform at 263.7307.200 (`StrokePatcher.kt` in
//! `platform/icons-impl`, the stroke rules of `ImageDescriptor.kt` in `platform/util/ui`, and
//! Jewel's `PathImageResourceLocation` and `ComposeImageResourceProvider`).
//!
//! A stroked icon is read and patched differently:
//!
//! 1. **File.** It first tries its hand-drawn stroke variant, `run_stroke.svg` for `run.svg`. Without
//!    one it reads the base file. Either way it reads light artwork, even in the dark theme: the
//!    stroke palette describes the light files.
//! 2. **Patch.** After any patcher of the icon's own, a stroke variant, drawn in white, has its white
//!    replaced by the stroke colour ([`authored`]). A base file is reduced to an outline instead
//!    ([`palette`]): its background tints become transparent and its foreground tints become the
//!    stroke colour. Colours outside both sets are left as they are.

use super::patch::SvgPatcher;

/// The suffix of a hand-drawn stroke variant (`AUTHORED_STROKE_VARIANT_SUFFIX`).
pub const SUFFIX: &str = "_stroke";

/// The background tints of the design palette: a stroked icon makes these transparent.
const BACKGROUND: [&str; 9] = ["#ebecf0", "#e7effd", "#dff2e0", "#f2fcf3", "#ffe8e8", "#fff5f5", "#fff8e3", "#fff4eb", "#eee0ff"];

/// The foreground tints of the design palette: a stroked icon paints these in the stroke colour.
const FOREGROUND: [&str; 14] = [
    "#000000", "#ffffff", "#818594", "#6c707e", "#3574f0", "#5fb865", "#e35252", "#eb7171", "#e3ae4d", "#fcc75b",
    "#f28c35", "#955ae0", "#a8adbd", "#ced0d6",
];

/// Foreground colours an SVG may write as a keyword, which a colour comparison does not match
/// with their hex spelling.
const FOREGROUND_KEYWORDS: [&str; 2] = ["black", "white"];

/// The colour as the platform's `Color.toHex()` writes it: lowercase `#rrggbb`, with two more
/// digits of alpha only when the colour is not opaque.
pub fn hex(color: [u8; 4]) -> String {
    let [r, g, b, a] = color;
    if a == 0xFF { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

/// `strokeSvgPatcher(stroke)`: reduces a base icon to an outline in `color`.
pub fn palette(color: [u8; 4]) -> SvgPatcher {
    let target = hex(color);
    let mut p = SvgPatcher::new();
    for c in BACKGROUND {
        p = p.replace_if_matches("fill", c, "transparent").replace_if_matches("stroke", c, "transparent");
    }
    for c in FOREGROUND.iter().chain(&FOREGROUND_KEYWORDS) {
        p = p.replace_if_matches("fill", c, &target).replace_if_matches("stroke", c, &target);
    }
    p
}

/// `authoredStrokeSvgPatcher(stroke)`: recolours a hand-drawn stroke variant, which is drawn in
/// white. Opaque white patches nothing, so the variant keeps any opacity it was drawn with.
pub fn authored(color: [u8; 4]) -> SvgPatcher {
    let target = hex(color);
    if target == "#ffffff" { return SvgPatcher::new() }
    ["white", "#ffffff"].into_iter().fold(SvgPatcher::new(), |p, c| {
        p.replace_if_matches("fill", c, &target).replace_if_matches("stroke", c, &target)
    })
}

/// Whether `path` is a hand-drawn stroke variant (`run_stroke.svg`).
pub fn is_variant(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, _)| stem.ends_with(SUFFIX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: [u8; 4] = [0x35, 0x74, 0xF0, 0xFF];

    fn patched(p: &SvgPatcher, svg: &str) -> String { String::from_utf8(p.apply(svg.as_bytes()).unwrap()).unwrap() }

    #[test]
    fn hex_is_lowercase_and_drops_opaque_alpha() {
        assert_eq!(hex(BLUE), "#3574f0");
        assert_eq!(hex([0xFF, 0xFF, 0xFF, 0x80]), "#ffffff80");
    }

    #[test]
    fn the_palette_drops_background_tints_and_recolours_foreground_ones() {
        // run.svg: a light green fill (background) and a dark green stroke outside both sets.
        let svg = r##"<svg><path fill="#F2FCF3" stroke="#208A3C"/><path fill="#6C707E"/><path stroke="black"/><path fill="red"/></svg>"##;
        let out = patched(&palette(BLUE), svg);
        assert!(out.contains(r##"fill="transparent" stroke="#208A3C""##), "{out}");
        assert!(out.contains(r##"<path fill="#3574f0"/>"##), "{out}");
        assert!(out.contains(r##"<path stroke="#3574f0"/>"##), "a keyword is matched by name: {out}");
        assert!(out.contains(r##"fill="red""##), "a colour outside both sets stays: {out}");
    }

    #[test]
    fn an_authored_variant_has_its_white_recoloured_unless_the_stroke_is_white() {
        let svg = r##"<svg><path stroke="white"/><path fill="#FFFFFF" fill-opacity="0.5"/></svg>"##;
        let out = patched(&authored(BLUE), svg);
        assert!(out.contains(r##"<path stroke="#3574f0"/>"##), "{out}");
        assert!(out.contains(r##"fill="#3574f0""##), "{out}");
        assert_eq!(patched(&authored([0xFF; 4]), svg), svg, "opaque white patches nothing");
    }

    #[test]
    fn recognises_stroke_variants() {
        assert!(is_variant("expui/run/run_stroke.svg"));
        assert!(!is_variant("expui/run/run.svg"));
    }
}
