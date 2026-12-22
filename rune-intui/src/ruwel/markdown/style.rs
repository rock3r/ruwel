//! The Int UI styles of Markdown blocks and inlines, as Jewel's `IntUiMarkdownStyling.kt` sets them.
use crate::ruwel::Theme;
use crate::ruwel::theme::{TextStyle, palette};
use rune::Color;

/// Between two blocks (`blockVerticalSpacing`).
pub const BLOCK_SPACING: f32 = 16.0;
/// Above and below every heading (`Heading.HN` `padding`).
pub const HEADING_PADDING: (f32, f32) = (24.0, 16.0);
/// Inline code's size against the text around it.
const CODE_SIZE: f32 = 0.85;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

/// How a block draws its text: Jewel's `InlinesStyling`.
#[derive(Clone, Debug)]
pub struct InlineStyle { pub text: TextStyle, pub color: Color, pub code_bg: Color, pub link: Color, pub link_focused_bg: Color, pub link_pressed_bg: Color }

impl InlineStyle {
    /// `InlinesStyling.light(text)`, or `.dark(text)`. Jewel's dark inline code takes the light
    /// theme's background constant (docs/JEWEL_FINDINGS.md), so the two have the same.
    fn new(dark: bool, text: TextStyle, color: Color) -> InlineStyle {
        let (link, focused, pressed) = if dark { (palette::DARK.blue(9), "#FFFFFF16", "#FFFFFF26") } else { (palette::LIGHT.blue(2), "#00000012", "#0000001D") };
        InlineStyle { text, color, code_bg: hex("#D4DEE73F"), link, link_focused_bg: hex(focused), link_pressed_bg: hex(pressed) }
    }

    /// A paragraph's: the default text style in the content colour.
    pub fn paragraph(t: &Theme) -> InlineStyle { InlineStyle::new(t.is_dark, t.default_text_style.clone(), t.global_colors.text.normal) }

    /// Inline code's font in this text: the editor's family at 0.85 of its size, on its line height.
    pub fn code(&self, t: &Theme) -> TextStyle {
        TextStyle { font_size: self.text.font_size * CODE_SIZE, line_height: self.text.line_height, font_weight: self.text.font_weight, ..t.editor_text_style.clone() }
    }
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
    /// the dark theme too.
    pub fn new(t: &Theme, level: u8) -> HeadingStyle {
        let (scale, gap) = match level { 1 => (2.0, Some(10.0)), 2 => (1.5, Some(6.0)), 3 => (1.25, None), 4 => (1.0, None), 5 => (0.875, None), _ => (0.85, None) };
        let size = t.default_text_style.font_size * scale;
        let text = TextStyle { font_size: size, line_height: size * 1.25, font_weight: 600.0, ..t.default_text_style.clone() };
        let color = if level < 6 { t.global_colors.text.normal } else { hex("#656D76") };
        HeadingStyle { inlines: InlineStyle::new(false, text, color), underline: gap.map(|gap| Underline { width: 1.0, gap, color: hex("#D8DEE4") }) }
    }
}
