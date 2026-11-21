//! Theme icon data: the path overrides and colour palettes a theme applies to icons, as Jewel's
//! `ThemeIconData` declares them and `StandalonePainterHintsProvider` applies them (at the revision
//! of the pinned icons JAR, 263.7307.200).
//!
//! For a request, [`IconHints`] does, in order:
//!
//! 1. **Path override.** A path the theme overrides is read from its replacement instead.
//! 2. **Palette.** The original path picks one of three palettes:
//!    - checkbox and radio icons (`check*` and `radio*` under `com/intellij/ide/ui/laf/icons/` or
//!      `themes/expUI/icons/dark/`) are patched **by key**: an element whose `id` is
//!      `<fillKey>_<strokeKey>` (or one key for both) gets the theme's colour for each key;
//!    - `treeCollapsed.svg` and `treeExpanded.svg` there are patched **by colour** with the
//!      `Tree.iconColor.*` entries;
//!    - other icons in those two folders are not patched;
//!    - every other icon is patched **by colour** with the `Objects.*` and `Actions.*` entries.
//!
//!    Patching by colour replaces the IntelliJ default colour each key names (`Actions.Red` is
//!    `#DB5860` in light, `#C75450` in dark) with the theme's value, in `fill` and `stroke`. A key
//!    that is itself a colour (`#6C707E`) is sent to the same palette but names no default, so it
//!    never applies, as in Jewel (docs/JEWEL_FINDINGS.md).
//!
//! A theme's values are names in its colour palette (`Gray14`) or hex colours (`#RRGGBBAA`).
use super::patch::{Attrs, kotlin_float, rewrite};
use super::super::theme::palette::{self, Palette};

/// What a theme declares for its icons: Jewel's `ThemeIconData`, without the selection palette,
/// which only the IntelliJ Platform's selected-row painting uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeIconData {
    /// Original path to replacement path. A leading `/` is ignored on both sides.
    pub overrides: &'static [(&'static str, &'static str)],
    /// Palette key (`Checkbox.Background.Default`, `Actions.Red`, `Tree.iconColor`) to a colour name
    /// in the theme's palette or a hex colour.
    pub color_palette: &'static [(&'static str, &'static str)],
}

/// `IntUiLightTheme.iconData`.
pub const INT_UI_LIGHT: ThemeIconData = ThemeIconData {
    overrides: &[
        ("/windows/minimize.svg", "/expui/windows/minimize.svg"),
        ("/windows/minimizeInactive.svg", "/expui/windows/minimizeInactive.svg"),
        ("/windows/maximize.svg", "/expui/windows/maximize.svg"),
        ("/windows/maximizeInactive.svg", "/expui/windows/maximizeInactive.svg"),
        ("/windows/closeActive.svg", "/expui/windows/closeActive.svg"),
        ("/windows/closeInactive.svg", "/expui/windows/closeInactive.svg"),
        ("/windows/restore.svg", "/expui/windows/restore.svg"),
        ("/windows/restoreInactive.svg", "/expui/windows/restoreInactive.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBox.svg", "/themes/expUI/icons/dark/checkBox.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxDisabled.svg", "/themes/expUI/icons/dark/checkBoxDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxFocused.svg", "/themes/expUI/icons/dark/checkBoxFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxIndeterminateSelected.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxIndeterminateSelectedDisabled.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxIndeterminateSelectedFocused.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelectedFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxSelected.svg", "/themes/expUI/icons/dark/checkBoxSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxSelectedDisabled.svg", "/themes/expUI/icons/dark/checkBoxSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/checkBoxSelectedFocused.svg", "/themes/expUI/icons/dark/checkBoxSelectedFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radio.svg", "/themes/expUI/icons/dark/radio.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radioDisabled.svg", "/themes/expUI/icons/dark/radioDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radioFocused.svg", "/themes/expUI/icons/dark/radioFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radioSelected.svg", "/themes/expUI/icons/dark/radioSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radioSelectedDisabled.svg", "/themes/expUI/icons/dark/radioSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/intellij/radioSelectedFocused.svg", "/themes/expUI/icons/dark/radioSelectedFocused.svg"),
    ],
    color_palette: &[
        ("Checkbox.Background.Default", "Gray14"),
        ("Checkbox.Border.Default", "Gray8"),
        ("Checkbox.Foreground.Selected", "Gray14"),
        ("Checkbox.Background.Selected", "Blue4"),
        ("Checkbox.Border.Selected", "Blue4"),
        ("Checkbox.Focus.Wide", "Blue4"),
        ("Checkbox.Foreground.Disabled", "Gray9"),
        ("Checkbox.Background.Disabled", "Gray13"),
        ("Checkbox.Border.Disabled", "Gray11"),
    ],
};

/// `IntUiDarkTheme.iconData`: the overrides only. The dark checkbox and radio files already have
/// the dark colours, so the theme declares no palette.
pub const INT_UI_DARK: ThemeIconData = ThemeIconData {
    overrides: &[
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBox.svg", "/themes/expUI/icons/dark/checkBox.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxDisabled.svg", "/themes/expUI/icons/dark/checkBoxDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxFocused.svg", "/themes/expUI/icons/dark/checkBoxFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxIndeterminateSelected.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxIndeterminateSelectedDisabled.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxIndeterminateSelectedFocused.svg", "/themes/expUI/icons/dark/checkBoxIndeterminateSelectedFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxSelected.svg", "/themes/expUI/icons/dark/checkBoxSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxSelectedDisabled.svg", "/themes/expUI/icons/dark/checkBoxSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/checkBoxSelectedFocused.svg", "/themes/expUI/icons/dark/checkBoxSelectedFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radio.svg", "/themes/expUI/icons/dark/radio.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radioDisabled.svg", "/themes/expUI/icons/dark/radioDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radioFocused.svg", "/themes/expUI/icons/dark/radioFocused.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radioSelected.svg", "/themes/expUI/icons/dark/radioSelected.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radioSelectedDisabled.svg", "/themes/expUI/icons/dark/radioSelectedDisabled.svg"),
        ("/com/intellij/ide/ui/laf/icons/darcula/radioSelectedFocused.svg", "/themes/expUI/icons/dark/radioSelectedFocused.svg"),
    ],
    color_palette: &[],
};

/// The IntelliJ default colour of each palette key, light and `.Dark`
/// (`StandalonePainterHintsProvider.intellijColorPalette`, from `UITheme.colorPalette`).
const INTELLIJ_COLORS: &[(&str, &str)] = &[
    ("Actions.Red", "#DB5860"), ("Actions.Red.Dark", "#C75450"),
    ("Actions.Yellow", "#EDA200"), ("Actions.Yellow.Dark", "#F0A732"),
    ("Actions.Green", "#59A869"), ("Actions.Green.Dark", "#499C54"),
    ("Actions.Blue", "#389FD6"), ("Actions.Blue.Dark", "#3592C4"),
    ("Actions.Grey", "#6E6E6E"), ("Actions.Grey.Dark", "#AFB1B3"),
    ("Actions.GreyInline", "#7F8B91"), ("Actions.GreyInline.Dark", "#7F8B91"),
    ("Objects.Grey", "#9AA7B0"), ("Objects.Blue", "#40B6E0"), ("Objects.Green", "#62B543"),
    ("Objects.Yellow", "#F4AF3D"), ("Objects.YellowDark", "#D9A343"), ("Objects.Purple", "#B99BF8"),
    ("Objects.Pink", "#F98B9E"), ("Objects.Red", "#F26522"), ("Objects.RedStatus", "#E05555"),
    ("Objects.GreenAndroid", "#3DDC84"), ("Objects.BlackText", "#231F20"),
    ("Checkbox.Background.Default", "#FFFFFF"), ("Checkbox.Background.Default.Dark", "#43494A"),
    ("Checkbox.Background.Disabled", "#F2F2F2"), ("Checkbox.Background.Disabled.Dark", "#3C3F41"),
    ("Checkbox.Border.Default", "#b0b0b0"), ("Checkbox.Border.Default.Dark", "#6B6B6B"),
    ("Checkbox.Border.Disabled", "#BDBDBD"), ("Checkbox.Border.Disabled.Dark", "#545556"),
    ("Checkbox.Focus.Thin.Default", "#7B9FC7"), ("Checkbox.Focus.Thin.Default.Dark", "#466D94"),
    ("Checkbox.Focus.Wide", "#97C3F3"), ("Checkbox.Focus.Wide.Dark", "#3D6185"),
    ("Checkbox.Foreground.Disabled", "#ABABAB"), ("Checkbox.Foreground.Disabled.Dark", "#606060"),
    ("Checkbox.Background.Selected", "#4F9EE3"), ("Checkbox.Background.Selected.Dark", "#43494A"),
    ("Checkbox.Border.Selected", "#4B97D9"), ("Checkbox.Border.Selected.Dark", "#6B6B6B"),
    ("Checkbox.Foreground.Selected", "#FEFEFE"), ("Checkbox.Foreground.Selected.Dark", "#A7A7A7"),
    ("Checkbox.Focus.Thin.Selected", "#ACCFF7"), ("Checkbox.Focus.Thin.Selected.Dark", "#466D94"),
    ("Tree.iconColor", "#808080"), ("Tree.iconColor.Dark", "#AFB1B3"),
];

/// The checkbox keys an element `id` may name.
const CHECKBOX_KEYS: [&str; 9] = [
    "Checkbox.Background.Default", "Checkbox.Border.Default", "Checkbox.Foreground.Selected",
    "Checkbox.Background.Selected", "Checkbox.Border.Selected", "Checkbox.Focus.Wide",
    "Checkbox.Foreground.Disabled", "Checkbox.Background.Disabled", "Checkbox.Border.Disabled",
];

/// An sRGB colour with straight alpha, 8 bits a channel, as Compose's `Color` compares them here.
type Rgba = [u8; 4];

/// Which palette an icon gets, from its original path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope { Checkbox, Toggle, Tree, Ui, None }

/// A theme's icon data, resolved against its colour palette and ready to apply: Jewel's
/// `StandalonePainterHintsProvider`. Two hints compare equal when they patch alike, so the icon
/// cache can tell a theme change from a redraw.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IconHints {
    dark: bool,
    overrides: Vec<(String, String)>,
    checkbox: Vec<(String, Rgba)>,
    /// The `toggle-*` colours the on/off button's `toggle*.svg` files name in `color-fill-key` and
    /// `color-stroke-key` attributes.
    toggle: Vec<(String, Rgba)>,
    tree: Vec<(Rgba, Rgba)>,
    ui: Vec<(Rgba, Rgba)>,
}

impl IconHints {
    /// The hints for a theme: whether it is dark, its icon data, and the palette its colour names
    /// refer to.
    pub fn new(dark: bool, data: &ThemeIconData, palette: &Palette) -> IconHints {
        let overrides = data.overrides.iter()
            .map(|(k, v)| (k.trim_start_matches('/').to_string(), v.trim_start_matches('/').to_string())).collect();
        let resolve = |value: &str| palette.named(value).map(|c| hex_rgba(&c.hex()).expect("a palette colour is #rrggbbaa"))
            .or_else(|| hex_rgba(value));
        let (mut checkbox, mut tree, mut ui) = (Vec::new(), Vec::new(), Vec::new());
        for &(key, value) in data.color_palette {
            // Checkbox keys work by element id. A dark theme may still use the old `.Dark` spelling.
            if key.starts_with("Checkbox.") {
                let key = if dark { key.strip_suffix(".Dark").unwrap_or(key) } else { key };
                if let (true, Some(c)) = (CHECKBOX_KEYS.contains(&key), resolve(value)) { set(&mut checkbox, key.to_string(), c) }
            }
            let map = if key.starts_with("Checkbox.") { continue }
                else if key.starts_with("Tree.iconColor.") { &mut tree }
                else if key.starts_with("Objects.") || key.starts_with("Actions.") || key.starts_with('#') { &mut ui }
                else { continue };
            // `resolveKeyColor`: only IntelliJ's default palette is searched, so a `#...` key is dropped here.
            if let (Some(from), Some(to)) = (intellij_color(key, dark), resolve(value)) { set(map, from, to) }
        }
        let toggle = if dark { DARK_TOGGLE } else { LIGHT_TOGGLE }.iter().map(|&(k, c)| (k.to_string(), c)).collect();
        IconHints { dark, overrides, checkbox, toggle, tree, ui }
    }

    /// Int UI's hints: [`INT_UI_LIGHT`] or [`INT_UI_DARK`] with Jewel's default palette.
    pub fn int_ui(dark: bool) -> IconHints {
        if dark { IconHints::new(true, &INT_UI_DARK, &palette::DARK) } else { IconHints::new(false, &INT_UI_LIGHT, &palette::LIGHT) }
    }

    /// Whether these hints are for a dark theme.
    pub fn is_dark(&self) -> bool { self.dark }

    /// The path a request reads: the theme's replacement when it overrides `path`.
    pub fn path<'a>(&'a self, path: &'a str) -> &'a str {
        let bare = path.trim_start_matches('/');
        self.overrides.iter().find(|(k, _)| k == bare).map_or(path, |(_, v)| v.as_str())
    }

    /// `svg` with the palette that the request for `path` (the original path, before any
    /// override) gets. None when nothing changes or `svg` is not UTF-8 XML.
    pub fn patch(&self, path: &str, svg: &[u8]) -> Option<Vec<u8>> {
        match scope(path) {
            Scope::Checkbox if !self.checkbox.is_empty() => rewrite(svg, |a| patch_by_key(a, &self.checkbox)),
            Scope::Toggle => rewrite(svg, |a| patch_by_color_key(a, &self.toggle)),
            Scope::Tree if !self.tree.is_empty() => rewrite(svg, |a| patch_by_colour(a, &self.tree)),
            Scope::Ui if !self.ui.is_empty() => rewrite(svg, |a| patch_by_colour(a, &self.ui)),
            _ => None,
        }
    }
}

fn set<K: PartialEq, V>(map: &mut Vec<(K, V)>, k: K, v: V) {
    match map.iter_mut().find(|(x, _)| *x == k) { Some(slot) => slot.1 = v, None => map.push((k, v)) }
}

/// `PalettePainterHintsProvider.getPaletteHint`.
fn scope(path: &str) -> Scope {
    if !path.contains("com/intellij/ide/ui/laf/icons/") && !path.contains("themes/expUI/icons/dark/") { return Scope::Ui }
    let file = path.rsplit('/').next().unwrap_or(path);
    match file {
        "treeCollapsed.svg" | "treeExpanded.svg" => Scope::Tree,
        f if f.starts_with("check") || f.starts_with("radio") => Scope::Checkbox,
        f if f.starts_with("toggle") => Scope::Toggle,
        _ => Scope::None,
    }
}

/// The IntelliJ default colour of `key` (`resolveKeyColor`): its `.Dark` entry in a dark theme when
/// there is one.
fn intellij_color(key: &str, dark: bool) -> Option<Rgba> {
    let dark_key = format!("{key}.Dark");
    let find = |k: &str| INTELLIJ_COLORS.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
    let hex = if dark { find(&dark_key).or_else(|| find(key)) } else { find(key) }?;
    hex_rgba(hex)
}

/// `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA` (Jewel's `fromRgbaHexStringOrNull`).
fn hex_rgba(v: &str) -> Option<Rgba> {
    let d = v.strip_prefix('#')?;
    if !d.chars().all(|c| c.is_ascii_hexdigit()) { return None }
    let full: String = match d.len() { 3 | 4 => d.chars().flat_map(|c| [c, c]).collect(), 6 | 8 => d.to_string(), _ => return None };
    let b = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?, if full.len() == 8 { b(6)? } else { 0xFF }])
}

/// `#rrggbb`, as Jewel writes a replacement (`toRgbaHexString(omitAlphaWhenFullyOpaque = true)` of the opaque colour).
fn rgb_hex(c: Rgba) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }

fn alpha(c: Rgba) -> f32 { c[3] as f32 / 255.0 }

/// `KeyBasedPaletteReplacement`: an element whose `id` names keys gets the theme's colour for
/// each, in `fill` and `stroke` it already carries, with the colour's alpha as the opacity.
fn patch_by_key(attrs: &mut Attrs, colors: &[(String, Rgba)]) {
    let Some(id) = attrs.get("id").filter(|id| !id.is_empty()).map(str::to_string) else { return };
    let parts: Vec<&str> = id.split('_').collect();
    let (fill, stroke) = if parts.len() == 2 { (parts[0], parts[1]) } else { (id.as_str(), id.as_str()) };
    let find = |k: &str| colors.iter().find(|(n, _)| n == k).map(|(_, c)| *c);
    for (name, key) in [("fill", fill), ("stroke", stroke)] {
        let Some(c) = find(key) else { continue };
        if attrs.get(name).is_none() { continue }
        attrs.set(name, rgb_hex(c));
        let opacity = format!("{name}-opacity");
        if c[3] != 0xFF { attrs.set(&opacity, kotlin_float(alpha(c))) } else { attrs.remove(&opacity) }
    }
}

/// `ColorKeyPaletteReplacement`: an element that names a colour in `color-fill-key` or
/// `color-stroke-key` gets it in the `fill` or `stroke` it already carries, with the colour's alpha
/// as the opacity, as [`patch_by_key`] writes it.
fn patch_by_color_key(attrs: &mut Attrs, colors: &[(String, Rgba)]) {
    let find = |k: &str| colors.iter().find(|(n, _)| n == k).map(|(_, c)| *c);
    for (name, key_attr) in [("fill", "color-fill-key"), ("stroke", "color-stroke-key")] {
        let Some(c) = attrs.get(key_attr).filter(|k| !k.is_empty()).and_then(find) else { continue };
        if attrs.get(name).is_none() { continue }
        attrs.set(name, rgb_hex(c));
        let opacity = format!("{name}-opacity");
        if c[3] != 0xFF { attrs.set(&opacity, kotlin_float(alpha(c))) } else { attrs.remove(&opacity) }
    }
}

/// The `toggle-*` colours of IntelliJ's light theme, which Int UI light inherits
/// (`StandalonePainterHintsProvider.lightToggleColors`, Jewel 0.43). Jewel's default light palette
/// names the same colours, so its theme adds nothing to them.
const LIGHT_TOGGLE: [(&str, Rgba); 13] = [
    ("toggle-on-bg", [0x38, 0x71, 0xE1, 0xFF]), ("toggle-off-bg", [0x00, 0x00, 0x00, 0x30]),
    ("toggle-off-border", [0xFF, 0xFF, 0xFF, 0x00]), ("toggle-on-border", [0x38, 0x71, 0xE1, 0xFF]),
    ("toggle-on-disabled-bg", [0xF7, 0xF8, 0xF9, 0xFF]), ("toggle-off-disabled-bg", [0xF7, 0xF8, 0xF9, 0xFF]),
    ("toggle-on-disabled-border", [0xDD, 0xDF, 0xE4, 0xFF]), ("toggle-off-disabled-border", [0xDD, 0xDF, 0xE4, 0xFF]),
    ("toggle-focus-border", [0x38, 0x71, 0xE1, 0xFF]), ("toggle-on-notch", [0xFF, 0xFF, 0xFF, 0xFF]),
    ("toggle-off-notch", [0xFF, 0xFF, 0xFF, 0xFF]), ("toggle-on-disabled-notch", [0xC3, 0xC5, 0xCB, 0xFF]),
    ("toggle-off-disabled-notch", [0xC3, 0xC5, 0xCB, 0xFF]),
];

/// The `toggle-*` colours of Int UI dark (`expUI_dark.theme.json`, Jewel's `darkToggleColors`),
/// which Jewel's default dark palette names too.
const DARK_TOGGLE: [(&str, Rgba); 13] = [
    ("toggle-on-bg", [0x38, 0x71, 0xE1, 0xFF]), ("toggle-off-bg", [0xFF, 0xFF, 0xFF, 0x3B]),
    ("toggle-off-border", [0x19, 0x1A, 0x1C, 0x00]), ("toggle-on-border", [0x38, 0x71, 0xE1, 0xFF]),
    ("toggle-on-disabled-bg", [0x19, 0x1A, 0x1C, 0x00]), ("toggle-off-disabled-bg", [0x19, 0x1A, 0x1C, 0x00]),
    ("toggle-on-disabled-border", [0x33, 0x35, 0x3B, 0xFF]), ("toggle-off-disabled-border", [0x33, 0x35, 0x3B, 0xFF]),
    ("toggle-focus-border", [0x38, 0x71, 0xE1, 0xFF]), ("toggle-on-notch", [0xFF, 0xFF, 0xFF, 0xFF]),
    ("toggle-off-notch", [0xD1, 0xD3, 0xD9, 0xFF]), ("toggle-on-disabled-notch", [0x5F, 0x62, 0x69, 0xFF]),
    ("toggle-off-disabled-notch", [0x5F, 0x62, 0x69, 0xFF]),
];

/// `ColorBasedPaletteReplacement`: a `fill` or `stroke` whose colour, with its opacity, is a key
/// of `map` becomes the mapped colour.
fn patch_by_colour(attrs: &mut Attrs, map: &[(Rgba, Rgba)]) {
    for name in ["fill", "stroke"] {
        let opacity = format!("{name}-opacity");
        let Some(color) = attrs.get(name).filter(|c| !c.is_empty()).map(str::to_string) else { continue };
        let a = attrs.get(&opacity).and_then(|o| o.parse::<f32>().ok()).unwrap_or(1.0);
        let Some(original) = jewel_svg_color(&color, a) else { continue };
        let Some(&(_, new)) = map.iter().find(|(from, _)| *from == original) else { continue };
        attrs.set(name, rgb_hex(new));
        if alpha(new) != a { attrs.set(&opacity, kotlin_float(alpha(new))) }
    }
}

/// How `ColorBasedPaletteReplacement` reads an SVG colour: `#` and 3, 4, 6 or 8 hex digits, with an
/// opacity other than 1 replacing the alpha. Its short forms read each digit as a whole channel
/// (`#fff` is 15, 15, 15), not doubled as CSS does; Ruwel reads them the same way
/// (docs/JEWEL_FINDINGS.md).
fn jewel_svg_color(raw: &str, opacity: f32) -> Option<Rgba> {
    let d = raw.strip_prefix('#')?.to_ascii_lowercase();
    if d.len() > 8 { return None }
    let over = (opacity != 1.0).then(|| (opacity * 255.0).round() as u8);
    let one = |i: usize| u8::from_str_radix(d.get(i..i + 1)?, 16).ok();
    let two = |i: usize| u8::from_str_radix(d.get(i..i + 2)?, 16).ok();
    Some(match d.len() {
        3 => [one(0)?, one(1)?, one(2)?, over.unwrap_or(0xFF)],
        4 => [one(0)?, one(1)?, one(2)?, match over { Some(o) => o, None => one(3)? }],
        6 => [two(0)?, two(2)?, two(4)?, over.unwrap_or(0xFF)],
        8 => [two(0)?, two(2)?, two(4)?, match over { Some(o) => o, None => two(6)? }],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(h: &IconHints, path: &str, svg: &str) -> String {
        h.patch(path, svg.as_bytes()).map_or_else(|| svg.to_string(), |b| String::from_utf8(b).unwrap())
    }

    const CHECKBOX: &str = "com/intellij/ide/ui/laf/icons/intellij/checkBoxSelected.svg";

    #[test]
    fn int_ui_light_overrides_the_checkbox_paths_and_dark_overrides_the_darcula_ones() {
        let (light, dark) = (IconHints::int_ui(false), IconHints::int_ui(true));
        assert_eq!(light.path(CHECKBOX), "themes/expUI/icons/dark/checkBoxSelected.svg");
        assert_eq!(light.path("/windows/closeActive.svg"), "expui/windows/closeActive.svg");
        assert_eq!(dark.path("com/intellij/ide/ui/laf/icons/darcula/radio.svg"), "themes/expUI/icons/dark/radio.svg");
        assert_eq!(dark.path(CHECKBOX), CHECKBOX, "dark has no override for the light checkbox path");
        assert_eq!(light.path("expui/general/settings.svg"), "expui/general/settings.svg");
    }

    #[test]
    fn checkbox_icons_are_patched_by_the_keys_in_their_ids() {
        let svg = r##"<svg><rect id="Checkbox.Background.Selected_Checkbox.Border.Selected" fill="#000" stroke="#000"/><path id="Checkbox.Foreground.Selected" stroke="white" stroke-opacity="0.5"/></svg>"##;
        let out = patch(&IconHints::int_ui(false), CHECKBOX, svg);
        // Blue4 and Gray14 of the light palette. An opaque colour drops the authored opacity.
        assert!(out.contains(r##"fill="#3574f0" stroke="#3574f0""##), "{out}");
        assert!(out.contains(r##"id="Checkbox.Foreground.Selected" stroke="#ffffff"/>"##), "{out}");
    }

    #[test]
    fn a_key_never_adds_an_attribute_and_unknown_keys_change_nothing() {
        let svg = r##"<svg><rect id="Checkbox.Background.Default" fill="#000"/><rect id="Something.Else" fill="#000"/></svg>"##;
        let out = patch(&IconHints::int_ui(false), CHECKBOX, svg);
        assert!(out.contains(r##"<rect id="Checkbox.Background.Default" fill="#ffffff"/>"##), "{out}");
        assert!(out.contains(r##"<rect id="Something.Else" fill="#000"/>"##), "{out}");
    }

    #[test]
    fn int_ui_dark_declares_no_palette_so_nothing_is_patched() {
        let svg = r##"<svg><rect id="Checkbox.Background.Default" fill="#000"/></svg>"##;
        assert!(IconHints::int_ui(true).patch(CHECKBOX, svg.as_bytes()).is_none());
    }

    const CUSTOM: ThemeIconData = ThemeIconData {
        overrides: &[],
        color_palette: &[("Actions.Red", "Blue4"), ("Tree.iconColor.Dark", "#00FF0080"), ("Objects.Grey", "#123456"), ("Unknown.Key", "#FFFFFF")],
    };

    #[test]
    fn other_icons_replace_the_intellij_default_of_each_key_by_colour() {
        let h = IconHints::new(false, &CUSTOM, &palette::LIGHT);
        // Actions.Red is #DB5860 in light: both spellings match, other colours do not.
        let out = patch(&h, "expui/general/add.svg", r##"<svg><path fill="#DB5860" stroke="#db5860"/><path fill="#DB5861"/><path fill="#9AA7B0" fill-opacity="0.5"/></svg>"##);
        assert!(out.contains(r##"<path fill="#3574f0" stroke="#3574f0"/>"##), "{out}");
        assert!(out.contains(r##"<path fill="#DB5861"/>"##), "{out}");
        // With its opacity, #9AA7B0 is no longer Objects.Grey.
        assert!(out.contains(r##"<path fill="#9AA7B0" fill-opacity="0.5"/>"##), "{out}");
    }

    #[test]
    fn dark_themes_match_the_dark_default_and_an_alpha_value_writes_the_opacity() {
        let h = IconHints::new(true, &CUSTOM, &palette::DARK);
        // Actions.Red is #C75450 in dark; Blue4 of the dark palette is #375FAD.
        let out = patch(&h, "expui/general/add.svg", r##"<svg><path fill="#C75450"/><path fill="#DB5860"/></svg>"##);
        assert!(out.contains(r##"<path fill="#375fad"/><path fill="#DB5860"/>"##), "{out}");
        // Tree.iconColor.* keys apply to the tree arrows only. `Tree.iconColor.Dark` has no
        // `.Dark.Dark` entry, so its default is its own, #AFB1B3.
        let tree = "com/intellij/ide/ui/laf/icons/darcula/treeCollapsed.svg";
        let out = patch(&h, tree, r##"<svg><path fill="#AFB1B3"/></svg>"##);
        assert!(out.contains(r##"<path fill="#00ff00" fill-opacity="0.5019608"/>"##), "{out}");
        let plain = r##"<svg><path fill="#AFB1B3"/></svg>"##;
        assert_eq!(patch(&h, "expui/general/add.svg", plain), plain, "the tree palette applies to other icons");
    }

    #[test]
    fn a_key_written_as_a_colour_names_no_default_and_never_applies_as_in_jewel() {
        const HEX_KEY: ThemeIconData = ThemeIconData { overrides: &[], color_palette: &[("#6C707E", "Blue4")] };
        let h = IconHints::new(false, &HEX_KEY, &palette::LIGHT);
        let svg = r##"<svg><path fill="#6C707E"/></svg>"##;
        assert_eq!(patch(&h, "expui/general/settings.svg", svg), svg);
    }

    #[test]
    fn other_icons_in_the_laf_folders_get_no_palette() {
        let h = IconHints::new(false, &CUSTOM, &palette::LIGHT);
        assert!(h.patch("com/intellij/ide/ui/laf/icons/intellij/comboArrow.svg", br##"<svg><path fill="#DB5860"/></svg>"##).is_none());
    }

    #[test]
    fn short_colours_read_each_digit_as_a_channel_as_jewel_does() {
        assert_eq!(jewel_svg_color("#fff", 1.0), Some([15, 15, 15, 255]));
        assert_eq!(jewel_svg_color("#ffffff", 0.5), Some([255, 255, 255, 128]));
        assert_eq!(jewel_svg_color("white", 1.0), None);
    }

    #[test]
    fn palette_names_resolve_to_the_ramp_entry() {
        assert_eq!(palette::LIGHT.named("Gray14").map(|c| c.hex()), Some("#ffffffff".into()));
        assert_eq!(palette::DARK.named("Blue4").map(|c| c.hex()), Some("#375fadff".into()));
        assert_eq!(palette::LIGHT.named("Gray15"), None);
        assert_eq!(palette::LIGHT.named("Pink1"), None);
    }
}
