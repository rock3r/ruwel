//! The tooltip's style: Jewel's `IntUiTooltipStyling.kt`, int-ui-standalone 0.42.0-263.7307.200.
use super::palette::Palette;
use super::tokens::{CornerSize, Offset, Padding, Tokens, token_enum, tokens};
use serde_json::{Value, json};
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

token_enum! {
    /// Jewel's `TooltipAutoHideBehavior`: whether the tooltip hides itself after a while.
    pub enum TooltipAutoHideBehavior { Never, Normal, Long }
}

tokens! {
    /// Jewel's `TooltipColors`.
    pub struct TooltipColors { background: Color, content: Color, border: Color, shadow: Color }
    /// A Compose `BiasAlignment`, by its biases: -1 at the start or top, 1 at the end or bottom.
    pub struct BiasAlignment { horizontal_bias: f32, vertical_bias: f32 }
    /// Jewel's `FixedCursorPoint`: the tooltip goes at the pointer's position when it opens, moved by
    /// `offset`, aligned there by `alignment`, and kept `window_margin` inside the window.
    pub struct FixedCursorPoint { offset: Offset, alignment: BiasAlignment, window_margin: f32 }
    /// Jewel's `TooltipMetrics`. Durations are in milliseconds.
    pub struct TooltipMetrics {
        content_padding: Padding, show_delay: i32, corner_size: CornerSize, border_width: f32, shadow_size: f32,
        placement: FixedCursorPoint, regular_disappear_delay: i32, full_disappear_delay: i32,
    }
    /// Jewel's `TooltipStyle`.
    pub struct TooltipStyle { colors: TooltipColors, metrics: TooltipMetrics, auto_hide_behavior: TooltipAutoHideBehavior }
}

impl TooltipMetrics {
    /// `TooltipMetrics.defaults()` in Int UI: a 500 ms delay before it shows, hidden after 10 s, or
    /// 30 s for a long one, placed 4 pt right of and 24 pt below the pointer.
    pub fn defaults() -> TooltipMetrics {
        TooltipMetrics {
            content_padding: Padding::new(12.0, 9.0, 12.0, 9.0), show_delay: 500, corner_size: CornerSize::Dp(4.0),
            border_width: 1.0, shadow_size: 12.0,
            placement: FixedCursorPoint { offset: Offset::new(4.0, 24.0), alignment: BiasAlignment { horizontal_bias: 1.0, vertical_bias: 1.0 }, window_margin: 4.0 },
            regular_disappear_delay: 10_000, full_disappear_delay: 30_000,
        }
    }
}

impl TooltipStyle {
    /// `TooltipStyle.light()`: a gray 2 tooltip with gray 12 text.
    pub fn light(p: &Palette) -> TooltipStyle {
        TooltipStyle {
            colors: TooltipColors { background: p.gray(2), content: p.gray(12), border: p.gray(2), shadow: hex("#91919178") },
            metrics: TooltipMetrics::defaults(), auto_hide_behavior: TooltipAutoHideBehavior::Normal,
        }
    }
    /// `TooltipStyle.dark()`: a gray 2 tooltip with a gray 3 border and gray 12 text.
    pub fn dark(p: &Palette) -> TooltipStyle {
        TooltipStyle {
            colors: TooltipColors { background: p.gray(2), content: p.gray(12), border: p.gray(3), shadow: hex("#00000066") },
            metrics: TooltipMetrics::defaults(), auto_hide_behavior: TooltipAutoHideBehavior::Normal,
        }
    }
}
