//! Global colours, global metrics, disabled appearance and typography: Jewel's
//! `IntUiGlobalColors.kt`, `IntUiGlobalMetrics.kt`, `IntUiGrayFilterValues.kt` and `TextStyles.kt`.
use super::palette::Palette;
use super::tokens::{FontStyle, tokens};
use rune::{Color, Family};

tokens! {
    /// Jewel's `BorderColors`.
    pub struct BorderColors { normal: Color, focused: Color, disabled: Color }
    /// Jewel's `OutlineColors`: focus and validation outlines.
    pub struct OutlineColors { focused: Color, focused_warning: Color, focused_error: Color, warning: Color, error: Color }
    /// Jewel's `TextColors`.
    pub struct TextColors {
        normal: Color, selected: Color, disabled: Color, disabled_selected: Color, info: Color, error: Color, warning: Color,
    }
    /// Jewel's `GlobalColors`.
    pub struct GlobalColors {
        borders: BorderColors, outlines: OutlineColors, text: TextColors, panel_background: Color,
        /// Unspecified in Int UI standalone.
        toolwindow_background: Option<Color>,
    }
    /// Jewel's `GlobalMetrics`.
    pub struct GlobalMetrics {
        /// The stroke width of focus and validation outlines.
        outline_width: f32,
        row_height: f32,
    }
    /// Jewel's `DisabledAppearanceValues`: the gray filter for disabled images and icons.
    pub struct DisabledAppearanceValues { brightness: i32, contrast: i32, alpha: i32 }
    /// The parts of a Compose `TextStyle` that Jewel's theme sets.
    pub struct TextStyle {
        background: Option<Color>,
        color: Option<Color>,
        /// "Inter" or "JetBrains Mono".
        font_family: &'static str,
        font_size: f32,
        font_style: FontStyle,
        font_weight: f32,
        letter_spacing: Option<f32>,
        line_height: f32,
        line_height_style: Option<&'static str>,
        text_decoration: Option<&'static str>,
    }
    /// Jewel's `Typography`.
    pub struct Typography {
        label_text_style: TextStyle,
        label_text_size: f32,
        h0_text_style: TextStyle,
        h1_text_style: TextStyle,
        h2_text_style: TextStyle,
        h3_text_style: TextStyle,
        h4_text_style: TextStyle,
        regular: TextStyle,
        medium: TextStyle,
        small: TextStyle,
        editor_text_style: TextStyle,
        console_text_style: TextStyle,
    }
}

/// Inter's ascent and descent per em, from its `hhea` table: (1984 + 494) / 2048.
pub const INTER_LINE_EM: f32 = (1984.0 + 494.0) / 2048.0;

/// Compose trims the leading above the first line and below the last one (its default
/// `LineHeightStyle` uses `Trim.Both`). So a single line of Inter takes only its ascent and descent:
/// 13 sp gives 13 x 1.2100 = 15.73 dp, and 12 sp gives 14.52 dp, rounded to whole device pixels.
/// Rune cannot trim a line box (anomalyco/rune#107), so `TextStyle::to_rune` gives Rune a line box
/// of Inter's natural height instead of the theme's line height, rounded to the nearest half point:
/// 15.5 pt for Inter 13 and 14.5 pt for Inter 12, which are Compose's heights at 2x. Every Ruwel text
/// asks Rune to round its line box up to whole device pixels (`El::rounded_lines`).
///
/// For a family whose metrics Ruwel does not know (JetBrains Mono), the line box is the theme's line
/// height minus this constant, as before natural heights were used for Inter.
pub const LINE_TRIM_SHIM: f32 = 1.5;

impl TextStyle {
    /// The Rune text style that draws this style the way Jewel draws a single line of it.
    pub fn to_rune(&self) -> rune::TextStyle {
        let family = match self.font_family { "Inter" => Family::Sans, "JetBrains Mono" => Family::Mono, other => Family::Named(other) };
        rune::TextStyle {
            family, line_height: self.rune_line_height(), tracking: self.letter_spacing.unwrap_or(0.0),
            italic: self.font_style == FontStyle::Italic,
            ..rune::TextStyle::new(self.font_size, self.font_weight)
        }
    }

    /// The line box Rune gets for one line of this style: Inter's natural height rounded to the
    /// nearest half point, which is Compose's trimmed line at 2x, or the line height minus
    /// `LINE_TRIM_SHIM` for another family. See `LINE_TRIM_SHIM`.
    pub fn rune_line_height(&self) -> f32 {
        match self.font_family {
            "Inter" => (self.font_size * INTER_LINE_EM * 2.0).round() / 2.0,
            _ => self.line_height - LINE_TRIM_SHIM,
        }
    }

    /// Jewel's `createDefaultTextStyle` and `createEditorTextStyle`: no colour, normal style.
    pub const fn new(font_family: &'static str, font_size: f32, font_weight: f32, line_height: f32) -> TextStyle {
        TextStyle { background: None, color: None, font_family, font_size, font_style: FontStyle::Normal, font_weight,
            letter_spacing: None, line_height, line_height_style: None, text_decoration: None }
    }
}

/// Jewel computes Inter's line height from the font file with AWT font metrics (17 for 13 sp).
const fn inter(size: f32, weight: f32, line_height: f32) -> TextStyle { TextStyle::new("Inter", size, weight, line_height) }
const fn mono(size: f32, line_height: f32) -> TextStyle { TextStyle::new("JetBrains Mono", size, 400.0, line_height) }

/// `JewelTheme.createDefaultTextStyle()`: Inter 13 sp.
pub const DEFAULT_TEXT_STYLE: TextStyle = inter(13.0, 400.0, 17.0);
/// `JewelTheme.createEditorTextStyle()`: JetBrains Mono 13 sp.
pub const EDITOR_TEXT_STYLE: TextStyle = mono(13.0, 18.0);

impl Typography {
    /// `Typography.default()`: the label style is the default text style, headings and sizes are
    /// relative to it.
    pub fn defaults() -> Typography {
        Typography {
            label_text_style: DEFAULT_TEXT_STYLE,
            label_text_size: DEFAULT_TEXT_STYLE.font_size,
            h0_text_style: inter(25.0, 700.0, 31.0),
            h1_text_style: inter(22.0, 700.0, 28.0),
            h2_text_style: inter(18.0, 400.0, 23.0),
            h3_text_style: inter(16.0, 400.0, 20.0),
            h4_text_style: inter(14.0, 700.0, 18.0),
            regular: DEFAULT_TEXT_STYLE,
            medium: inter(12.0, 400.0, 15.0),
            small: inter(11.0, 400.0, 14.0),
            editor_text_style: EDITOR_TEXT_STYLE,
            console_text_style: EDITOR_TEXT_STYLE,
        }
    }
}

impl GlobalColors {
    /// `GlobalColors.light()`.
    pub fn light(p: &Palette) -> GlobalColors {
        GlobalColors {
            borders: BorderColors { normal: p.gray(12), focused: p.gray(14), disabled: p.gray(11) },
            outlines: OutlineColors { focused: p.blue(4), focused_warning: p.yellow(4), focused_error: p.red(4), warning: p.yellow(7), error: p.red(9) },
            text: TextColors { normal: p.gray(1), selected: p.gray(1), disabled: p.gray(8), disabled_selected: p.gray(8), info: p.gray(7),
                error: p.red(4), warning: p.gray(1) },
            panel_background: p.gray(13),
            toolwindow_background: None,
        }
    }
    /// `GlobalColors.dark()`.
    pub fn dark(p: &Palette) -> GlobalColors {
        GlobalColors {
            borders: BorderColors { normal: p.gray(1), focused: p.gray(2), disabled: p.gray(4) },
            outlines: OutlineColors { focused: p.blue(6), focused_warning: p.yellow(4), focused_error: p.red(4), warning: p.yellow(2), error: p.red(2) },
            text: TextColors { normal: p.gray(12), selected: p.gray(12), disabled: p.gray(6), disabled_selected: p.gray(6), info: p.gray(7),
                error: p.red(7), warning: p.gray(12) },
            panel_background: p.gray(2),
            toolwindow_background: None,
        }
    }
}

impl GlobalMetrics {
    /// `GlobalMetrics.defaults()`.
    pub fn defaults() -> GlobalMetrics { GlobalMetrics { outline_width: 2.0, row_height: 24.0 } }
}

impl DisabledAppearanceValues {
    /// `DisabledAppearanceValues.light()`.
    pub fn light() -> DisabledAppearanceValues { DisabledAppearanceValues { brightness: 33, contrast: -35, alpha: 100 } }
    /// `DisabledAppearanceValues.dark()`.
    pub fn dark() -> DisabledAppearanceValues { DisabledAppearanceValues { brightness: -70, contrast: -70, alpha: 100 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compose's single line of Inter: its ascent and descent, trimmed of leading, rounded to the
    /// nearest device pixel. Rune's line box, rounded up to device pixels, must give the same height.
    fn assert_line_matches(style: &TextStyle, scales: &[f64]) {
        let compose_line = style.font_size as f64 * (1984.0 + 494.0) / 2048.0;
        let rune_line = style.rune_line_height() as f64;
        for &scale in scales {
            let compose = (compose_line * scale).round();
            let rune = (rune_line * scale - 1e-9).ceil();
            assert_eq!(rune, compose, "Inter {}: at {scale}x Rune draws {rune} px, Compose {compose} px", style.font_size);
        }
    }

    /// The default text style, Inter 13 on a 17 sp line: a 15.5 pt box matches Compose's 15.73 dp at
    /// every common scale. A 16 pt box was right at 1x but half a pixel too tall at 2x, where a
    /// chip, whose height comes from its label, showed it.
    #[test]
    fn line_trim_matches_compose_at_every_common_scale() {
        assert_eq!(DEFAULT_TEXT_STYLE.rune_line_height(), 15.5);
        assert_line_matches(&DEFAULT_TEXT_STYLE, &[1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0]);
    }

    /// The medium style, Inter 12 on a 15 sp line (InfoText, #154): a 14.5 pt box matches Compose's
    /// 14.52 dp at 1x, 1.5x, 2x and 3x. No single size in points matches it at 1.25x, 1.75x and
    /// 2.5x too, because Compose rounds to the nearest pixel and Rune rounds up.
    #[test]
    fn the_medium_line_matches_compose_at_whole_and_half_scales() {
        let medium = Typography::defaults().medium;
        assert_eq!(medium.rune_line_height(), 14.5);
        assert_line_matches(&medium, &[1.0, 1.5, 2.0, 3.0]);
    }

    /// A family whose metrics Ruwel does not know keeps the line height minus the shim.
    #[test]
    fn the_editor_style_keeps_the_shim() {
        assert_eq!(EDITOR_TEXT_STYLE.rune_line_height(), 18.0 - LINE_TRIM_SHIM);
    }
}
