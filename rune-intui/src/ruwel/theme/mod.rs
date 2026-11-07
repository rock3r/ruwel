//! Ruwel's Int UI themes: light, dark, and light with a light header.
//!
//! A [`Theme`] holds every value that Jewel's Int UI standalone theme gives an app: the palette,
//! global colours and metrics, disabled appearance, typography, and the component styles. Each value
//! has the key of the same value in Jewel's styling dump (see [`tokens`]), and `cargo test` and the
//! parity run compare them all with the dump (see [`compare`]). Components read every colour and
//! metric from the theme.
//!
//! An app can change any single value, as in Jewel:
//!
//! ```
//! let mut t = ruwel::Theme::light();
//! t.button.default.colors.background_hovered = Some(t.palette.blue(5));
//! ```
pub mod compare;
pub mod components;
pub mod global;
pub mod icon_art;
pub mod palette;
#[cfg(test)]
mod state_table;
pub mod tokens;
pub mod window;

pub use components::*;
pub use global::*;
pub use palette::Palette;
pub use tokens::{FontStyle, IconKey, Offset, Padding, Size, StrokeAlignment, Tokens, UnderlineBehavior};
pub use window::*;

use rune::Color;
use serde_json::Value;
use tokens::tokens;

tokens! {
    /// The colours of the checkbox and radio button icons. Jewel draws these from SVG icons and
    /// patches the light theme's colours through `IntUiLightTheme.iconData.colorPalette`; the dark
    /// theme uses the SVGs' own colours. Fields are named after the palette keys
    /// (`Checkbox.Background.Default` is `background_default`). Not in the styling dump.
    pub struct CheckboxIconColors {
        background_default: Color, border_default: Color, foreground_selected: Color, background_selected: Color,
        border_selected: Color, focus_wide: Color, foreground_disabled: Color, background_disabled: Color,
        border_disabled: Color,
    }
    /// Values that Ruwel needs and Jewel's styling dump has no key for. The comparison skips them.
    pub struct Extras {
        checkbox_icons: CheckboxIconColors,
        /// Rune's text selection colour. Jewel standalone keeps Compose's default selection colours.
        text_selection_background: Color,
    }
}

/// A dump theme id and the constructor of that theme.
pub type Variant = (&'static str, fn() -> Theme);

/// The Int UI theme in use.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// `theme.name`.
    pub name: &'static str,
    /// `theme.isDark`.
    pub is_dark: bool,
    /// Jewel's `ThemeColorPalette`. Not in the dump: the dump has the values the palette resolves to.
    pub palette: &'static Palette,
    pub global_colors: GlobalColors,
    pub global_metrics: GlobalMetrics,
    pub disabled_appearance_values: DisabledAppearanceValues,
    /// `JewelTheme.contentColor`: the colour of text and icons that set none.
    pub content_color: Color,
    pub default_text_style: TextStyle,
    pub editor_text_style: TextStyle,
    pub console_text_style: TextStyle,
    pub typography: Typography,
    pub button: ButtonStyles,
    pub checkbox: CheckboxStyle,
    pub radio_button: RadioButtonStyle,
    pub link: LinkStyle,
    pub text_field: TextFieldStyle,
    pub decorated_window: DecoratedWindowStyle,
    pub title_bar: TitleBarStyle,
    pub extras: Extras,
}

impl Tokens for Theme {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        let k = |f: &str| tokens::key(path, f);
        self.name.visit(&k("theme.name"), out);
        self.is_dark.visit(&k("theme.is_dark"), out);
        self.global_colors.visit(&k("global_colors"), out);
        self.global_metrics.visit(&k("global_metrics"), out);
        self.disabled_appearance_values.visit(&k("disabled_appearance_values"), out);
        self.content_color.visit(&k("content_color"), out);
        self.default_text_style.visit(&k("default_text_style"), out);
        self.editor_text_style.visit(&k("editor_text_style"), out);
        self.console_text_style.visit(&k("console_text_style"), out);
        self.typography.visit(&k("typography"), out);
        self.button.visit(&k("button"), out);
        self.checkbox.visit(&k("checkbox"), out);
        self.radio_button.visit(&k("radio_button"), out);
        self.link.visit(&k("link"), out);
        self.text_field.visit(&k("text_field"), out);
        self.decorated_window.visit(&k("decorated_window"), out);
        self.title_bar.visit(&k("title_bar"), out);
    }
}

impl Theme {
    /// Jewel's light theme, with the dark header of `TitleBarStyle.light()`.
    pub fn light() -> Theme {
        let p = &palette::LIGHT;
        let global_colors = GlobalColors::light(p);
        Theme {
            name: "IntUI Light", is_dark: false, palette: p,
            content_color: global_colors.text.normal,
            global_colors,
            global_metrics: GlobalMetrics::defaults(),
            disabled_appearance_values: DisabledAppearanceValues::light(),
            default_text_style: DEFAULT_TEXT_STYLE, editor_text_style: EDITOR_TEXT_STYLE, console_text_style: EDITOR_TEXT_STYLE,
            typography: Typography::defaults(),
            button: ButtonStyles::light(p),
            checkbox: CheckboxStyle::light(p),
            radio_button: RadioButtonStyle::light(p),
            link: LinkStyle::light(p),
            text_field: TextFieldStyle::light(p),
            decorated_window: DecoratedWindowStyle::light(),
            title_bar: TitleBarStyle::light(p),
            extras: Extras {
                checkbox_icons: CheckboxIconColors {
                    background_default: p.gray(14), border_default: p.gray(8), foreground_selected: p.gray(14),
                    background_selected: p.blue(4), border_selected: p.blue(4), focus_wide: p.blue(4),
                    foreground_disabled: p.gray(9), background_disabled: p.gray(13), border_disabled: p.gray(11),
                },
                text_selection_background: p.blue(11),
            },
        }
    }

    /// Jewel's light theme with `TitleBarStyle.lightWithLightHeader()`.
    pub fn light_with_light_header() -> Theme {
        Theme { title_bar: TitleBarStyle::light_with_light_header(&palette::LIGHT), ..Theme::light() }
    }

    /// Jewel's dark theme.
    pub fn dark() -> Theme {
        let p = &palette::DARK;
        let global_colors = GlobalColors::dark(p);
        let svg = |s: &str| rune::color::hex(s).expect("valid hex");
        Theme {
            name: "IntUI Dark", is_dark: true, palette: p,
            content_color: global_colors.text.normal,
            global_colors,
            global_metrics: GlobalMetrics::defaults(),
            disabled_appearance_values: DisabledAppearanceValues::dark(),
            default_text_style: DEFAULT_TEXT_STYLE, editor_text_style: EDITOR_TEXT_STYLE, console_text_style: EDITOR_TEXT_STYLE,
            typography: Typography::defaults(),
            button: ButtonStyles::dark(p),
            checkbox: CheckboxStyle::dark(p),
            radio_button: RadioButtonStyle::dark(p),
            link: LinkStyle::dark(p),
            text_field: TextFieldStyle::dark(p),
            decorated_window: DecoratedWindowStyle::dark(),
            title_bar: TitleBarStyle::dark(p),
            extras: Extras {
                // The colours drawn in the dark checkBox*.svg and radio*.svg icons.
                checkbox_icons: CheckboxIconColors {
                    background_default: svg("#2B2D30"), border_default: svg("#5A5D63"), foreground_selected: svg("#FFFFFF"),
                    background_selected: svg("#3574F0"), border_selected: svg("#3574F0"), focus_wide: svg("#3574F0"),
                    foreground_disabled: svg("#6F737A"), background_disabled: svg("#393B40"), border_disabled: svg("#5A5D63"),
                },
                text_selection_background: p.blue(3),
            },
        }
    }

    /// The themes the styling dump covers, by the dump's theme id.
    pub const VARIANTS: [Variant; 3] =
        [("light", Theme::light), ("dark", Theme::dark), ("light_header", Theme::light_with_light_header)];

    /// The theme for a dump theme id: `light`, `dark` or `light_header`.
    pub fn variant(id: &str) -> Option<Theme> { Theme::VARIANTS.iter().find(|(v, _)| *v == id).map(|(_, f)| f()) }

    /// Every token with its dump key, sorted by key.
    pub fn tokens(&self) -> std::collections::BTreeMap<String, Value> { tokens::flatten(self) }

    /// The default text style, as Rune draws it.
    pub fn body(&self) -> rune::TextStyle { self.default_text_style.to_rune() }
}

impl Default for Theme {
    fn default() -> Theme { Theme::light() }
}

/// Compose places Inter's baseline 0.5 pt lower than Rune in the same 16 pt line box
/// (LineHeightStyle vs Rune's centring). Measured by the parity tool; the real fix is a
/// leading-distribution option on Rune's TextStyle (anomalyco/rune#107).
pub const BASELINE_SHIM: f32 = 0.5;
