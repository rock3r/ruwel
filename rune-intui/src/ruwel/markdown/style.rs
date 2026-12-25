//! The Int UI styles of Markdown blocks and inlines, as Jewel's `IntUiMarkdownStyling.kt` sets them.
use super::parse::Alert;
use crate::ruwel::Theme;
use crate::ruwel::divider::DividerLook;
use crate::ruwel::theme::{TextStyle, palette};
use rune::Color;

/// Between two blocks (`blockVerticalSpacing`).
pub const BLOCK_SPACING: f32 = 16.0;
/// Above and below every heading (`Heading.HN` `padding`).
pub const HEADING_PADDING: (f32, f32) = (24.0, 16.0);
/// Around a quote's blocks: left and right, then above and below (`BlockQuote` `padding`).
pub const QUOTE_PADDING: (f32, f32) = (16.0, 8.0);
/// The line at a quote's left (`lineWidth`). Its square caps go half of this past the quote's top and
/// bottom.
pub const QUOTE_LINE: f32 = 4.0;
/// Before a list (`padding`).
pub const LIST_INDENT: f32 = 6.0;
/// The least width of an item's bullet or number, and what is between it and the item
/// (`markerMinWidth`, `bulletContentGap` and their like for numbers).
pub const MARKER: (f32, f32) = (16.0, 4.0);
/// Between two blocks of an item (`RenderListItem`).
pub const ITEM_BLOCK_SPACING: f32 = 2.0;

/// Between two items (`itemVerticalSpacingTight`, `itemVerticalSpacing`).
pub fn item_spacing(tight: bool) -> f32 { if tight { 4.0 } else { 16.0 } }

/// A quote's text and line colours.
pub fn quote_colors(t: &Theme) -> (Color, Color) { if t.is_dark { (hex("#848D97"), hex("#444444")) } else { (hex("#656D76"), hex("#D0D7DE")) } }

/// The line at an alert's left (`lineWidth`). An alert has a quote's padding.
pub const ALERT_LINE: f32 = 3.0;
/// The side of an alert's icon, and what is between it and the title.
pub const ALERT_ICON: (f32, f32) = (16.0, 8.0);

/// The colour of an alert's line, icon and title (`IntUiGitHubAlertStyling.kt`).
pub fn alert_color(t: &Theme, alert: Alert) -> Color {
    let (light, dark) = match alert {
        Alert::Note => ("#0969DA", "#1F6EEB"),
        Alert::Tip => ("#1F883D", "#238636"),
        Alert::Important => ("#8250DF", "#8957E5"),
        Alert::Warning => ("#9A6601", "#9E6A02"),
        Alert::Caution => ("#CF222E", "#DA3633"),
    };
    hex(if t.is_dark { dark } else { light })
}

/// An alert's icon, from Jewel's alerts extension (`GitHubAlertIcons.kt`).
pub fn alert_icon(alert: Alert) -> &'static [u8] {
    match alert {
        Alert::Note => include_bytes!("alerts/note.svg"),
        Alert::Tip => include_bytes!("alerts/tip.svg"),
        Alert::Important => include_bytes!("alerts/important.svg"),
        Alert::Warning => include_bytes!("alerts/warning.svg"),
        Alert::Caution => include_bytes!("alerts/caution.svg"),
    }
}

/// The text of an alert's title: as large and as high as Jewel's, but in the theme's font. Jewel's is in the system's
/// (docs/JEWEL_FINDINGS.md).
pub fn alert_title(t: &Theme) -> TextStyle { TextStyle { font_size: 14.0, line_height: 16.5, font_weight: 500.0, ..t.default_text_style.clone() } }

/// The bullet of a list inside `level` other lists' items (`BulletCharStyles`).
pub fn bullet(level: usize) -> &'static str { ["•", "◦", "▪"][level.min(2)] }

/// An item's number in a list inside `level` other lists' items (`NumberFormatStyles`): 3, iii or c.
pub fn number(level: usize, n: u64) -> String {
    match level {
        // Neither numerals nor letters have a zero.
        _ if n == 0 => "0".into(),
        0 => n.to_string(),
        // Numerals end at 3999. Jewel goes on with one m for each thousand, a million of them for the
        // largest number a source can have.
        1 if n < 4000 => {
            const NUMERALS: [(u64, &str); 13] = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
            let (mut rest, mut out) = (n, String::new());
            for (value, numeral) in NUMERALS {
                out.push_str(&numeral.repeat((rest / value) as usize));
                rest %= value;
            }
            out
        }
        1 => n.to_string(),
        _ => {
            let (mut rest, mut letters) = (n, Vec::new());
            while rest > 0 {
                rest -= 1;
                letters.push((b'a' + (rest % 26) as u8) as char);
                rest /= 26;
            }
            letters.iter().rev().collect()
        }
    }
}

/// Around a code block's text (`Fenced` and `Indented` `padding`).
pub const CODE_PADDING: f32 = 16.0;
/// How opaque a disabled code block's text and scrollbar are (`DISABLED_CODE_ALPHA`).
pub const DISABLED_CODE_ALPHA: f32 = 0.5;

/// A code block's background.
pub fn code_background(t: &Theme) -> Color { hex(if t.is_dark { "#161B22" } else { "#F6F8FA" }) }

/// A rule's line, 2 points in Compose's `LightGray` and `DarkGray` (`ThematicBreak`).
pub fn rule_look(t: &Theme) -> DividerLook { DividerLook { color: Some(hex(if t.is_dark { "#444444" } else { "#CCCCCC" })), thickness: Some(2.0), start_indent: None } }

/// Inline code's size against the text around it.
const CODE_SIZE: f32 = 0.85;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

/// How a block draws its text: Jewel's `InlinesStyling`.
#[derive(Clone, Debug)]
pub struct InlineStyle { pub text: TextStyle, pub color: Color, pub code_bg: Color, pub html: Color, pub link: Color, pub link_focused_bg: Color, pub link_pressed_bg: Color }

impl InlineStyle {
    /// `InlinesStyling.light(text)`, or `.dark(text)`. Jewel's dark inline code takes the light
    /// theme's background constant (docs/JEWEL_FINDINGS.md), so the two have the same.
    fn new(dark: bool, text: TextStyle, color: Color) -> InlineStyle {
        let (link, focused, pressed) = if dark { (palette::DARK.blue(9), "#FFFFFF16", "#FFFFFF26") } else { (palette::LIGHT.blue(2), "#00000012", "#0000001D") };
        let html = if dark { palette::DARK.gray(8) } else { palette::LIGHT.gray(8) };
        InlineStyle { text, color, code_bg: hex("#D4DEE73F"), html, link, link_focused_bg: hex(focused), link_pressed_bg: hex(pressed) }
    }

    /// A paragraph's: the default text style in `color`, the content colour around it.
    pub fn paragraph(t: &Theme, color: Color) -> InlineStyle { InlineStyle::new(t.is_dark, t.default_text_style.clone(), color) }

    /// Inline code's font in this text: the editor's family at 0.85 of its size, on its line height.
    pub fn code(&self, t: &Theme) -> TextStyle {
        TextStyle { font_size: self.text.font_size * CODE_SIZE, line_height: self.text.line_height, font_weight: self.text.font_weight, ..t.editor_text_style.clone() }
    }
}

/// The border of a table's cells, and what is between it and their text (`GfmTableMetrics.defaults`).
pub const TABLE_BORDER: f32 = 1.0;
pub const CELL_PADDING: (f32, f32) = (13.0, 6.0);

/// The colours of a table's border and of every second row under the header (`GfmTableColors.light` and `.dark`).
pub fn table_colors(t: &Theme) -> (Color, Color) {
    if t.is_dark { (hex("#3D444D"), hex("#151B23")) } else { (hex("#D1D9E0"), hex("#F6F8FA")) }
}

/// How a heading looks: Jewel's `Heading.HN`.
#[derive(Clone, Debug)]
pub struct HeadingStyle { pub inlines: InlineStyle, pub underline: Option<Underline> }

/// The line under H1 and H2, `gap` below the text.
#[derive(Clone, Copy, Debug)]
pub struct Underline { pub width: f32, pub gap: f32, pub color: Color }

impl HeadingStyle {
    /// The style of a heading of `level`. Jewel's `Heading.dark` builds every level with the light
    /// style (docs/JEWEL_FINDINGS.md), so links and underlines have the light theme's colours in
    /// the dark theme too. `color` is the content colour around it, which H6 does not take.
    pub fn new(t: &Theme, level: u8, color: Color) -> HeadingStyle {
        let (scale, gap) = match level { 1 => (2.0, Some(10.0)), 2 => (1.5, Some(6.0)), 3 => (1.25, None), 4 => (1.0, None), 5 => (0.875, None), _ => (0.85, None) };
        let size = t.default_text_style.font_size * scale;
        let text = TextStyle { font_size: size, line_height: size * 1.25, font_weight: 600.0, ..t.default_text_style.clone() };
        let color = if level < 6 { color } else { hex("#656D76") };
        HeadingStyle { inlines: InlineStyle::new(false, text, color), underline: gap.map(|gap| Underline { width: 1.0, gap, color: hex("#D8DEE4") }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of the first three levels, the last two as Jewel writes them (`Roman` and
    /// `Alphabetical` in `MarkdownStyling.kt`) up to 3999.
    #[test]
    fn numbers_are_decimal_roman_and_letters() {
        for (n, all) in [(0, ["0", "0", "0"]), (4, ["4", "iv", "d"]), (27, ["27", "xxvii", "aa"]), (1949, ["1949", "mcmxlix", "bvy"]), (4000, ["4000", "4000", "ewv"])] {
            assert_eq!([0, 1, 2].map(|level| number(level, n)), all);
        }
    }
}
