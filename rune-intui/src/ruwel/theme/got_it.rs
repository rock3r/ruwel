//! The Got It tooltip's style: Jewel's `IntUiGotItTooltipStyling.kt`, int-ui-standalone
//! 0.42.0-263.7307.200, as the oracle's styling dump reads `JewelTheme.gotItTooltipStyle` and
//! `JewelTheme.gotItButtonStyle`. Its metrics are the same in both themes.
use super::components::{ButtonColors, ButtonMetrics, ButtonStyle};
use super::palette::Palette;
use super::tokens::{Padding, StrokeAlignment, tokens};
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

tokens! {
    /// Jewel's `GotItColors`.
    pub struct GotItColors {
        foreground: Color, background: Color, step_foreground: Color, secondary_action_foreground: Color,
        header_foreground: Color, balloon_border_color: Color, image_border_color: Color, link: Color,
        code_foreground: Color, code_background: Color,
    }
    /// Jewel's `GotItMetrics`.
    pub struct GotItMetrics {
        content_padding: Padding, text_padding: f32, button_padding: Padding, icon_padding: f32,
        image_padding: Padding, corner_radius: f32,
    }
    /// Jewel's `GotItTooltipStyle`.
    pub struct GotItTooltipStyle { colors: GotItColors, metrics: GotItMetrics }
}

impl GotItMetrics {
    /// `GotItMetrics.defaults()`: 16 by 12 pt around the content, 4 pt between texts, 12 pt above the
    /// buttons and 6 below, 6 pt after the icon or step, 4 pt above an image and 12 below, and 8 pt
    /// corners.
    pub fn defaults() -> GotItMetrics {
        GotItMetrics {
            content_padding: Padding::new(16.0, 12.0, 16.0, 12.0), text_padding: 4.0,
            button_padding: Padding::new(0.0, 12.0, 0.0, 6.0), icon_padding: 6.0,
            image_padding: Padding::new(0.0, 4.0, 0.0, 12.0), corner_radius: 8.0,
        }
    }
}

impl GotItTooltipStyle {
    /// `GotItTooltipStyle.light()`: a gray 2 balloon with gray 9 text.
    pub fn light(p: &Palette) -> GotItTooltipStyle {
        GotItTooltipStyle {
            colors: GotItColors {
                foreground: p.gray(9), background: p.gray(2), step_foreground: p.gray(7), secondary_action_foreground: p.gray(7),
                header_foreground: p.gray(14), balloon_border_color: p.gray(2), image_border_color: p.gray(4), link: p.blue(8),
                code_foreground: p.gray(9), code_background: p.gray(3),
            },
            metrics: GotItMetrics::defaults(),
        }
    }
    /// `GotItTooltipStyle.dark()`: a blue 4 balloon with white text at 80%.
    pub fn dark(p: &Palette) -> GotItTooltipStyle {
        let text = hex("#FFFFFFCC");
        GotItTooltipStyle {
            colors: GotItColors {
                foreground: text, background: p.blue(4), step_foreground: p.blue(11), secondary_action_foreground: p.blue(11),
                header_foreground: p.gray(14), balloon_border_color: p.blue(4), image_border_color: p.gray(3), link: text,
                code_foreground: p.gray(14), code_background: p.blue(4),
            },
            metrics: GotItMetrics::defaults(),
        }
    }
}

/// The Got It button's metrics: Int UI's default button with no focus outline growth, and, in the
/// light theme, no border.
fn got_it_button_metrics(border_width: f32) -> ButtonMetrics {
    ButtonMetrics { border_width, focus_outline_expand: Some(0.0), ..ButtonMetrics::default_button() }
}

/// `JewelTheme.gotItButtonStyle` in the light theme: a gray 4 button with white text that looks the
/// same hovered, pressed and focused.
pub fn got_it_button_light(p: &Palette) -> ButtonStyle {
    let fill = Some(p.gray(4));
    ButtonStyle {
        colors: ButtonColors {
            background: fill, background_disabled: None, background_focused: fill, background_pressed: fill, background_hovered: fill,
            content: p.gray(14), content_disabled: p.gray(7), content_focused: p.gray(14), content_pressed: p.gray(14), content_hovered: p.gray(14),
            border: p.gray(4), border_disabled: None, border_focused: p.gray(4), border_pressed: p.gray(4), border_hovered: p.gray(4),
        },
        metrics: got_it_button_metrics(0.0), focus_outline_alignment: StrokeAlignment::Center,
    }
}

/// `JewelTheme.gotItButtonStyle` in the dark theme: a blue 4 button with white text and a
/// half-white border, the same hovered, pressed and focused.
pub fn got_it_button_dark(p: &Palette) -> ButtonStyle {
    let (fill, border) = (Some(p.blue(4)), hex("#FFFFFF80"));
    ButtonStyle {
        colors: ButtonColors {
            background: fill, background_disabled: None, background_focused: fill, background_pressed: fill, background_hovered: fill,
            content: p.gray(14), content_disabled: p.gray(6), content_focused: p.gray(14), content_pressed: p.gray(14), content_hovered: p.gray(14),
            border, border_disabled: None, border_focused: border, border_pressed: border, border_hovered: border,
        },
        metrics: got_it_button_metrics(1.0), focus_outline_alignment: StrokeAlignment::Center,
    }
}

