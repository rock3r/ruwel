//! Icons: which file an icon request draws, the same layout as the Jewel oracle's
//! `IconsFixture.kt`. A light row and a dark row, each with five cells:
//!
//! | key suffix   | request                                       | file it should draw (2x / 1x)                |
//! | ------------ | --------------------------------------------- | -------------------------------------------- |
//! | `settings16` | `settings.svg` at 16 pt                       | `settings.svg` (`_dark` in the dark row)     |
//! | `settings20` | `settings.svg` at 20 pt                       | `settings.svg`, scaled                       |
//! | `sized20`    | `settings.svg` at 20 pt, size variant         | `settings@20x20.svg`                         |
//! | `add20`      | `add.svg` at 20 pt, size variant              | `add@20x20.svg`                              |
//! | `bitmap`     | `resumeScaled.png` at 16 pt                   | `resumeScaled@2x.png` / `resumeScaled.png`   |
//!
//! The `reference` scene draws the expected file of every cell directly, without resolution
//! (the explicit expected result #11 asks for).
//! `tests/icons_render.rs` compares the two scenes at 1x and 2x.
//!
//! Two more rows, light and dark, draw `settings.svg` through one SVG patcher each (see `PATCHED`).
//! Then checkbox and radio icons through Int UI's theme icon data (see `THEMED`), layout modifiers
//! (`laid_out`), paint modifiers (`painted_cells`), layered icons (`layered_cells`,
//! `layered_cells_2`), shapes and badges, light and dark (`shape_cells`), stroked icons, light
//! and dark (`stroke_cells`), icons named by key, light and dark (`KEY_CELLS`), and the first frame
//! of animated icons (`animation_cells`). The last row also has the modifiers that choose an image's
//! file (`file_cells`).

use super::Spec;
use rune::{Cx, El, col, el, row};
use ruwel::icons::theme_data::INT_UI_LIGHT;
use ruwel::icons::{AllIconsKeys, AnimationFrame, Bundle, IconKey};
use ruwel::theme::palette;
use ruwel::{BlendMode, HasIx, Horizontal, Tint, IconAlign, IconHints, IconLayer, IconLayout, IconShape, IconScale, IconUnit, Vertical, Icons, Ix, SizeVariantPolicy, SvgPatcher, Theme, ThemeIconData};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Draw the expected files directly instead of resolving the requests.
    pub reference: bool,
    /// Draw only the showcase's added stroke next to the plain icon and a one-unit stroke.
    pub showcase_stroke: bool,
    /// Draw only the theme switch row (see `theme_switch`).
    pub theme_switch: bool,
}

impl Default for State {
    fn default() -> Self {
        // Headless frames have no waker to repaint after decoding, so each draw waits instead.
        State { ix: Ix::default(), icons: Icons::with_app_sources(Arc::new(|| {}), vec![Box::new(PROBE)]).blocking(), reference: false, showcase_stroke: false, theme_switch: false }
    }
}

/// An icon with a stroke version of its 20 pt size, which no platform icon has. Each file is a
/// different shape: a square, a flat bar and an upright bar.
const PROBE: Bundle = Bundle::new(&[
    ("icon_sizes/probe.svg", include_bytes!("../../../../assets/icon_sizes/probe.svg")),
    ("icon_sizes/probe@20x20.svg", include_bytes!("../../../../assets/icon_sizes/probe@20x20.svg")),
    ("icon_sizes/probe@20x20_stroke.svg", include_bytes!("../../../../assets/icon_sizes/probe@20x20_stroke.svg")),
]);

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const SETTINGS: &str = "expui/general/settings.svg";
const ADD: &str = "expui/general/add.svg";
const BITMAP: &str = "expui/remoteServers/resumeScaled.png";

/// One cell: (key suffix, path, size, size variant).
pub const CELLS: [(&str, &str, f32, bool); 5] = [
    ("settings16", SETTINGS, 16.0, false),
    ("settings20", SETTINGS, 20.0, false),
    ("sized20", SETTINGS, 20.0, true),
    ("add20", ADD, 20.0, true),
    ("bitmap", BITMAP, 16.0, false),
];

/// The file a cell should draw, written out by hand from IntelliJ's resolution rules.
pub fn expected(suffix: &str, dark: bool, scale: f32) -> &'static str {
    let hidpi = scale != 1.0;
    match (suffix, dark, hidpi) {
        ("settings16" | "settings20", false, _) => "expui/general/settings.svg",
        ("settings16" | "settings20", true, _) => "expui/general/settings_dark.svg",
        ("sized20", false, _) => "expui/general/settings@20x20.svg",
        ("sized20", true, _) => "expui/general/settings@20x20_dark.svg",
        ("add20", false, _) => "expui/general/add@20x20.svg",
        ("add20", true, _) => "expui/general/add@20x20_dark.svg",
        ("bitmap", false, true) => "expui/remoteServers/resumeScaled@2x.png",
        ("bitmap", false, false) => "expui/remoteServers/resumeScaled.png",
        ("bitmap", true, true) => "expui/remoteServers/resumeScaled@2x_dark.png",
        ("bitmap", true, false) => "expui/remoteServers/resumeScaled_dark.png",
        _ => unreachable!("unknown cell {suffix}"),
    }
}

fn cells(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(CELLS.iter().map(|&(suffix, path, size, sized)| {
        // Keys are 'static: leak the handful of names once per process.
        let key: &'static str = Box::leak(format!("{theme}_{suffix}").into_boxed_str());
        let icon = if s.reference {
            // The expected file itself, at the cell's size, as a plain light request: its name
            // already carries `_dark`, `@2x` or `@20x20`, and those files have no further variant.
            s.icons.icon(expected(suffix, dark, scale), false, size, scale)
        } else if sized {
            s.icons.icon_sized(path, dark, size, scale)
        } else {
            s.icons.icon(path, dark, size, scale)
        };
        row().size(24.0, 24.0).center().child(icon.key(key).role("image").label(key))
    }))
}

/// The patched cells (#30): `settings.svg` at 16 pt with one patcher each, in a light and a dark
/// row. Both themes' files paint the icon with a `fill` on a `<path>` (`#6C707E` light, `#CED0D6`
/// dark) under a root `<svg fill="none">`. Jewel applies these operations, so it is the oracle.
pub const PATCHED: [&str; 5] = ["replace", "unless", "alpha", "remove", "add"];

pub fn patcher(cell: &str) -> SvgPatcher {
    let p = SvgPatcher::new();
    match cell {
        // Matches only the light file's colour: the dark row stays as it is.
        "replace" => p.replace_if_matches("fill", "#6c707e", "#3574F0"),
        // Every fill but the root's `none`.
        "unless" => p.replace_unless_matches("fill", "none", "#DB3B4B"),
        // A colour with alpha: written as `fill="#3574f0" fill-opacity="0.5019608"`.
        "alpha" => p.replace_unless_matches("fill", "none", "#3574F080"),
        // Removes every fill, then adds one to every element that has none: the root and the path
        // both end up blue. (Black, the default after a plain remove, would make the parity check
        // measure anti-aliasing contrast rather than the patch.)
        "remove" => p.remove("fill").add("fill", "#3574F0"),
        // A stroke on the root, which the path inherits.
        "add" => p.add("stroke", "#DB3B4B").add("stroke-width", "1"),
        _ => unreachable!("unknown patched cell {cell}"),
    }
}

fn patched(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(PATCHED.iter().map(|&cell| {
        let key: &'static str = Box::leak(format!("{theme}_patch_{cell}").into_boxed_str());
        let icon = s.icons.icon_patched(SETTINGS, dark, 16.0, scale, &patcher(cell));
        row().size(24.0, 24.0).center().child(icon.key(key).role("image").label(key))
    }))
}

/// The showcase's added stroke (`showcase::icons::added_stroke`) between the plain icon and the
/// fixture's one-unit stroke, light, at 16 pt. Not a parity scene: `tests/icons_render.rs` uses it.
fn showcase_stroke(s: &State, scale: f32) -> El {
    let t = Theme::light();
    let cells = [SvgPatcher::new(), ruwel::showcase::icons::added_stroke(), patcher("add")];
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .children(cells.iter().map(|p| row().size(24.0, 24.0).center().child(s.icons.icon_patched(SETTINGS, false, 16.0, scale, p))))
}

/// The themed cells (#28): checkbox and radio icons by the path each theme's laf folder gives them,
/// read and recoloured through the theme's icon data, as Jewel's classic `Icon(key)` does.
pub const THEMED: [&str; 5] = ["checkBox", "checkBoxSelected", "checkBoxSelectedFocused", "checkBoxDisabled", "radioSelected"];

/// The path a themed cell asks for: the light theme's `intellij/` folder or the dark theme's `darcula/`.
pub fn themed_path(file: &str, dark: bool) -> String {
    format!("com/intellij/ide/ui/laf/icons/{}/{file}.svg", if dark { "darcula" } else { "intellij" })
}

fn themed(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    let hints = IconHints::int_ui(dark);
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(THEMED.iter().map(|&file| {
        let key: &'static str = Box::leak(format!("{theme}_theme_{file}").into_boxed_str());
        let icon = s.icons.icon_themed(&themed_path(file, dark), &hints, 24.0, scale);
        row().size(24.0, 24.0).center().child(icon.key(key).role("image").label(key))
    }))
}

/// Int UI light with one change: the unchecked box is filled with Red4 instead of Gray14.
const RED_BOX: ThemeIconData = ThemeIconData {
    overrides: INT_UI_LIGHT.overrides,
    color_palette: &[("Checkbox.Background.Default", "Red4"), ("Checkbox.Border.Default", "Gray8")],
};

/// A theme switch on a cached icon: the same request for `checkBox.svg` under Int UI light, then
/// under [`RED_BOX`], then under Int UI light again, all through one icon cache. Not a parity scene:
/// `tests/icons_render.rs` uses it.
fn theme_switch(s: &State, scale: f32) -> El {
    let t = Theme::light();
    let path = themed_path("checkBox", false);
    let hints = [IconHints::int_ui(false), IconHints::new(false, &RED_BOX, &palette::LIGHT), IconHints::int_ui(false)];
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .children(hints.iter().map(|h| row().size(24.0, 24.0).center().child(s.icons.icon_themed(&path, h, 24.0, scale))))
}

/// The layout cells (#67): `settings.svg` through one layout modifier each, in a 32 pt box, at its
/// top-left corner as Jewel's `Icon` sits in its `Box`. The last cell scales the whole icon.
pub fn laid_out() -> [(&'static str, IconLayout, Option<IconScale>); 6] {
    use IconUnit::{Dp, Px};
    [
        ("margin", IconLayout::new().margin(Dp(2.0), Dp(1.0), Dp(3.0), Px(4)), None),
        ("factor", IconLayout::new().scale(IconScale::Factor(1.25)), None),
        ("fit", IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(20.0), relative: true, upscale: true, downscale: true }), None),
        ("fill", IconLayout::new().scale(IconScale::FillArea { width: Dp(24.0), height: Dp(20.0), relative: true }), None),
        ("icon_scale", IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0)), Some(IconScale::Factor(1.5))),
        // The layer's slot is its own space, which its margins fill on every side: bottom-right
        // lands where the margins already put it, and nothing moves (see `layered_cells`).
        ("align", IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0))
            .align(IconAlign { vertical: Vertical::Bottom, horizontal: Horizontal::Right }), None),
    ]
}

fn layout_row(s: &State, scale: f32) -> El {
    let t = Theme::light();
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(laid_out().into_iter().map(|(cell, layout, icon_scale)| {
        let key: &'static str = Box::leak(format!("light_layout_{cell}").into_boxed_str());
        let icon = s.icons.icon_laid_out(SETTINGS, false, &layout, icon_scale, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

const CLASS: &str = "expui/nodes/class.svg";

/// The paint cells (#68): `class.svg` faded to half, then tinted red in each blend mode.
pub fn painted_cells() -> [(&'static str, IconLayout); 7] {
    let red = |mode| IconLayout::new().tint(Tint::hex("#DB3B4B", mode).expect("valid hex"));
    [
        ("alpha", IconLayout::new().alpha(0.5)),
        ("src_in", red(BlendMode::SrcIn)),
        ("hue", red(BlendMode::Hue)),
        ("saturation", red(BlendMode::Saturation)),
        ("luminosity", red(BlendMode::Luminosity)),
        ("color", red(BlendMode::Color)),
        ("multiply", red(BlendMode::Multiply)),
    ]
}

fn paint_row(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(painted_cells().into_iter().map(|(cell, layout)| {
        let key: &'static str = Box::leak(format!("{theme}_paint_{cell}").into_boxed_str());
        let icon = s.icons.icon_laid_out(CLASS, dark, &layout, None, scale);
        el().size(24.0, 24.0).child(icon.key(key).role("image").label(key))
    }))
}

/// The layered cells (#73): icons of several layers, each in a 32 pt box at its top-left corner.
/// `half` is an image at half its size, so the slots it sits in are larger than it.
pub fn layered_cells() -> Vec<(&'static str, Vec<IconLayer>)> {
    use IconUnit::Dp;
    let plain = IconLayout::new;
    let half = || IconLayout::new().scale(IconScale::Factor(0.5));
    let at = |vertical, horizontal| IconAlign { vertical, horizontal };
    vec![
        // Two top-level layers: the icon is as big as settings.svg, and the half-size class.svg
        // aligns in that 16 pt slot.
        ("stack", vec![IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Right)))]),
        // One layer whose space is wider than its image: centring moves it by 4 pt.
        ("fit_center", vec![IconLayer::image(SETTINGS, IconLayout::new()
            .scale(IconScale::FitArea { width: Dp(24.0), height: Dp(16.0), relative: true, upscale: true, downscale: true })
            .align(at(Vertical::Center, Horizontal::Center)))]),
        // 16 + 1 + 8 pt wide; the last child sits at the bottom of its row-high slot.
        ("row", vec![IconLayer::row(plain(), vec![
            IconLayer::image(SETTINGS, plain()), IconLayer::spacer(plain()), IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Left))),
        ])]),
        // 16 pt wide, 8 + 16 high; the first child is centred in its column-wide slot.
        ("column", vec![IconLayer::column(plain(), vec![
            IconLayer::image(CLASS, half().align(at(Vertical::Top, Horizontal::Center))), IconLayer::image(SETTINGS, plain()),
        ])]),
        // A box with margins, its children aligned in the box.
        ("box", vec![IconLayer::boxed(IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0)), vec![
            IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, half().align(at(Vertical::Top, Horizontal::Right))),
        ])]),
        // A nested icon scaled by 1.5, which scales its own layers and their slots with it.
        ("nested", vec![IconLayer::icon(IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(0.0), Dp(0.0)).scale(IconScale::Factor(1.5)), vec![
            IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Right))),
        ])]),
    ]
}

/// The second layered row (#73): a scaled row, a tint passed down from a row, a scale passed to a
/// whole layered icon, and areas that only shrink or only grow the image (#803). Each cell is (key suffix, layers, scale of the whole icon).
pub fn layered_cells_2() -> Vec<(&'static str, Vec<IconLayer>, Option<IconScale>)> {
    let plain = IconLayout::new;
    let half = || IconLayout::new().scale(IconScale::Factor(0.5));
    let at = |vertical, horizontal| IconAlign { vertical, horizontal };
    let red = Tint::hex("#DB3B4B", BlendMode::SrcIn).expect("valid hex");
    let blue = Tint::hex("#3574F0", BlendMode::SrcIn).expect("valid hex");
    let fit = |points, upscale, downscale| {
        let area = IconScale::FitArea { width: IconUnit::Dp(points), height: IconUnit::Dp(points), relative: true, upscale, downscale };
        vec![IconLayer::image(SETTINGS, IconLayout::new().scale(area))]
    };
    vec![
        // A row scaled by 0.5: its children draw at half size, but the second one moves by the
        // first one's full 16 pt, as the platform measures at the row's own scaling.
        ("scaled_row", vec![IconLayer::row(half(), vec![IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, plain())])], None),
        // A red tint on a column reaches settings.svg; class.svg sets its own blue one.
        ("tinted_column", vec![IconLayer::column(IconLayout::new().tint(red), vec![
            IconLayer::image(CLASS, half().align(at(Vertical::Top, Horizontal::Center)).tint(blue)), IconLayer::image(SETTINGS, plain()),
        ])], None),
        // Two top-level layers under a scale of 1.5 for the whole icon: slots grow with it.
        ("icon_scale", vec![IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Right)))],
            Some(IconScale::Factor(1.5))),
        // The image is 16 pt. An area of 24 pt that may not enlarge it leaves it so, and so does one
        // of 8 pt that may not shrink it. The third may enlarge it, to 24 pt.
        ("fit_at_most", fit(24.0, false, true), None),
        ("fit_at_least", fit(8.0, true, false), None),
        ("fit_grown", fit(24.0, true, false), None),
    ]
}

/// The shape cells (#74): shapes alone, badges and a cutout over an icon, and a badge under a
/// scale for the whole icon. Each cell is (key suffix, layers, scale of the whole icon). The
/// colours are the shape's own, in both themes; the icons under them follow the theme.
pub fn shape_cells() -> Vec<(&'static str, Vec<IconLayer>, Option<IconScale>)> {
    use IconUnit::Dp;
    const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];
    const BLUE: [u8; 4] = [0x35, 0x74, 0xF0, 0xFF];
    const GREEN: [u8; 4] = [0x20, 0x8A, 0x3C, 0xFF];
    const ORANGE: [u8; 4] = [0xE0, 0x88, 0x55, 0xFF];
    let plain = IconLayout::new;
    let at = |vertical, horizontal| IconAlign { vertical, horizontal };
    vec![
        // A circle alone: the icon is 8 pt, the circle's diameter.
        ("circle", vec![IconLayer::shape(RED, IconShape::circle(Dp(4.0)), plain())], None),
        // A rectangle alone, at its margins.
        ("rect", vec![IconLayer::shape(BLUE, IconShape::rectangle(Dp(10.0), Dp(6.0)), IconLayout::new().margin(Dp(1.0), Dp(1.0), Dp(1.0), Dp(1.0)))], None),
        // The platform's default badge: a 2.8 pt circle at the top right, clearing 1.2 pt of the gear.
        ("badge", vec![IconLayer::image(SETTINGS, plain()), IconLayer::default_badge(RED)], None),
        // A translucent rectangle badge at the bottom left: the cutout clears the gear, and the
        // panel shows through the badge.
        ("badge_rect", vec![IconLayer::image(SETTINGS, plain()), IconLayer::badge([0x35, 0x74, 0xF0, 0xB3], IconShape::rectangle(Dp(6.0), Dp(4.0)),
            at(Vertical::Bottom, Horizontal::Left), Dp(1.0), plain())], None),
        // A circle centred over the gear with a fractional cutout.
        ("cutout", vec![IconLayer::image(SETTINGS, plain()), IconLayer::shape(GREEN, IconShape::circle(Dp(3.0)),
            IconLayout::new().align(at(Vertical::Center, Horizontal::Center)).cutout(Dp(1.5)))], None),
        // A default badge on class.svg, the whole icon scaled by 1.5: radius and cutout scale too.
        ("scaled_badge", vec![IconLayer::image(CLASS, plain()), IconLayer::default_badge(ORANGE)], Some(IconScale::Factor(1.5))),
    ]
}

fn shape_row(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(shape_cells().into_iter().map(|(cell, layers, icon_scale)| {
        let key: &'static str = Box::leak(format!("{theme}_shapes_{cell}").into_boxed_str());
        let icon = s.icons.icon_layered(&layers, dark, icon_scale, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

/// The stroke cells (#29): icons drawn as one-colour outlines. Each cell is (key suffix, layers).
/// The dark row draws the same cells: a stroked icon reads light artwork in every theme.
pub fn stroke_cells() -> Vec<(&'static str, Vec<IconLayer>)> {
    const RUN: &str = "expui/run/run.svg";
    const STOP: &str = "expui/run/stop.svg";
    const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];
    const BLUE: [u8; 4] = [0x35, 0x74, 0xF0, 0xFF];
    const GREEN: [u8; 4] = [0x20, 0x8A, 0x3C, 0xFF];
    const ORANGE: [u8; 4] = [0xE0, 0x88, 0x55, 0xFF];
    let plain = IconLayout::new;
    vec![
        // run.svg has a hand-drawn run_stroke.svg, drawn in white: its white becomes blue.
        ("run", vec![IconLayer::image(RUN, plain().stroke(BLUE))]),
        // settings.svg has no stroke variant: its grey (a foreground tint) becomes red.
        ("settings", vec![IconLayer::image(SETTINGS, plain().stroke(RED))]),
        // class.svg: its light fill (a background tint) becomes transparent, its blue becomes green.
        ("class", vec![IconLayer::image(CLASS, plain().stroke(GREEN))]),
        // A white stroke leaves the hand-drawn variant exactly as it was drawn.
        ("run_white", vec![IconLayer::image(RUN, plain().stroke([0xFF; 4]))]),
        // A stroke on a row reaches both images: stop.svg's variant and settings.svg's outline.
        ("row", vec![IconLayer::row(plain().stroke(ORANGE), vec![IconLayer::image(STOP, plain()), IconLayer::image(SETTINGS, plain())])]),
        // A stroke and an alpha together: the outline, then faded.
        ("faded", vec![IconLayer::image(SETTINGS, plain().stroke(BLUE).alpha(0.5))]),
    ]
}

fn stroke_row(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(stroke_cells().into_iter().map(|(cell, layers)| {
        let key: &'static str = Box::leak(format!("{theme}_stroke_{cell}").into_boxed_str());
        let icon = s.icons.icon_layered(&layers, dark, None, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

fn layered_row(s: &State, scale: f32) -> El {
    let t = Theme::light();
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(layered_cells().into_iter().map(|(cell, layers)| {
        let key: &'static str = Box::leak(format!("light_layers_{cell}").into_boxed_str());
        let icon = s.icons.icon_layered(&layers, false, None, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

fn layered_row_2(s: &State, scale: f32) -> El {
    let t = Theme::light();
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(layered_cells_2().into_iter().map(|(cell, layers, icon_scale)| {
        let key: &'static str = Box::leak(format!("light_layers_{cell}").into_boxed_str());
        let icon = s.icons.icon_layered(&layers, false, icon_scale, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

/// The key cells (#34): platform icons named by `AllIconsKeys`, whose new-UI file differs from the
/// old-UI one. Jewel draws them with `iconKey(key)`, which reads the new-UI path.
pub const KEY_CELLS: [(&str, IconKey); 5] = [
    ("execute", AllIconsKeys::Actions::Execute),
    ("restore", AllIconsKeys::Debugger::RestoreLayout),
    ("gear", AllIconsKeys::General::GearPlain),
    ("suspend", AllIconsKeys::Actions::Suspend),
    ("external", AllIconsKeys::Ide::External_link_arrow),
];

fn key_row(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(KEY_CELLS.iter().map(|&(cell, key)| {
        let name: &'static str = Box::leak(format!("{theme}_key_{cell}").into_boxed_str());
        let icon = s.icons.icon_layered(&[IconLayer::key(key, IconLayout::new())], dark, None, scale);
        el().size(24.0, 24.0).child(icon.key(name).role("image").label(name))
    }))
}

/// The animation cells (#33). Jewel's animator reads the wall clock, so only the first draw is
/// the same on both sides: each first frame lasts an hour, so the moment of the capture does not
/// matter. Each cell is (key suffix, layers).
pub fn animation_cells() -> Vec<(&'static str, Vec<IconLayer>)> {
    const HOUR: u64 = 3_600_000;
    const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];
    let plain = IconLayout::new;
    let right = IconAlign { vertical: Vertical::Top, horizontal: Horizontal::Right };
    vec![
        // The layer takes the space of its largest frame, the row of frame 1. Frame 0 shows,
        // aligned right in that space.
        ("frames", vec![IconLayer::animation(plain(), vec![
            AnimationFrame::new(HOUR, vec![IconLayer::image(SETTINGS, plain().align(right))]),
            AnimationFrame::new(HOUR, vec![IconLayer::row(plain(), vec![IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, plain())])]),
        ])]),
        // A frame with a badge, painted on the CPU with its cutout.
        ("badge", vec![IconLayer::animation(plain(), vec![
            AnimationFrame::new(HOUR, vec![IconLayer::image(CLASS, plain()), IconLayer::default_badge(RED)]),
            AnimationFrame::new(HOUR, vec![IconLayer::image(SETTINGS, plain())]),
        ])]),
    ]
}

/// The file cells (#803): the modifiers that choose which file an image reads. Each cell is (key
/// suffix, layers, scale of the whole icon).
pub fn file_cells() -> Vec<(&'static str, Vec<IconLayer>, Option<IconScale>)> {
    let plain = IconLayout::new;
    vec![
        // At 20 pt, the policy of the row keeps settings@20x20.svg away.
        ("no_sizes", vec![IconLayer::row(plain().size_variants(SizeVariantPolicy::None), vec![IconLayer::image(SETTINGS, plain())])],
            Some(IconScale::Factor(1.25))),
        // At 24 pt there is no file of that size, so settings@20x20.svg is scaled up.
        ("fitting", vec![IconLayer::image(SETTINGS, plain().size_variants(SizeVariantPolicy::Fitting))], Some(IconScale::Factor(1.5))),
        // The dark file from the row in a light theme, and the light one from the image itself.
        ("forced", vec![IconLayer::row(plain().force_dark_variant(), vec![
            IconLayer::image(SETTINGS, plain()), IconLayer::image(SETTINGS, plain().force_light_variant()),
        ])], None),
        // At 20 pt, probe@20x20_stroke.svg.
        ("sized_stroke", vec![IconLayer::image("icon_sizes/probe.svg", plain().stroke([0x35, 0x74, 0xF0, 0xFF]))], Some(IconScale::Factor(1.25))),
    ]
}

fn animation_row(s: &State, scale: f32) -> El {
    let t = Theme::light();
    let animations = animation_cells().into_iter().map(|(cell, layers)| (format!("light_animation_{cell}"), layers, None));
    let files = file_cells().into_iter().map(|(cell, layers, icon_scale)| (format!("light_files_{cell}"), layers, icon_scale));
    row().h(56.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(animations.chain(files).map(|(key, layers, icon_scale)| {
        let key: &'static str = Box::leak(key.into_boxed_str());
        let icon = s.icons.icon_layered(&layers, false, icon_scale, scale);
        el().size(32.0, 32.0).child(icon.key(key).role("image").label(key))
    }))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    if s.theme_switch { return col().w_full().h_full().child(theme_switch(s, scale)); }
    if s.showcase_stroke { return col().w_full().h_full().child(showcase_stroke(s, scale)); }
    col().w_full().h_full()
        .child(cells(s, false, scale)).child(cells(s, true, scale))
        .child(patched(s, false, scale)).child(patched(s, true, scale))
        .child(themed(s, false, scale)).child(themed(s, true, scale))
        .child(layout_row(s, scale))
        .child(paint_row(s, false, scale)).child(paint_row(s, true, scale))
        .child(layered_row(s, scale)).child(layered_row_2(s, scale))
        .child(shape_row(s, false, scale)).child(shape_row(s, true, scale))
        .child(stroke_row(s, false, scale)).child(stroke_row(s, true, scale))
        .child(key_row(s, false, scale)).child(key_row(s, true, scale))
        .child(animation_row(s, scale))
}

impl Spec for State {
    const NAME: &'static str = "icons";
    const SIZE: (f32, f32) = (264.0, 928.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("reference", |s| s.reference = true),
        ("showcase-stroke", |s| s.showcase_stroke = true),
        ("theme-switch", |s| s.theme_switch = true),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
