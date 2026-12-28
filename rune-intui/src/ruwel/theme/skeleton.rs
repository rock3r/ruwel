//! The style of a skeleton, the grey shapes that stand for content that loads. Jewel has no skeleton, so these values are
//! Ruwel's own, taken from Int UI's colours. The names are what Jewel would call them.
use super::global::BorderColors;
use super::tokens::{CornerSize, tokens};
use rune::Color;

tokens! {
    /// The colour of a skeleton.
    pub struct SkeletonColors {
        /// The blocks.
        background: Color,
    }
    /// The sizes of a skeleton.
    pub struct SkeletonMetrics {
        /// The corners of a line of text, and of a block that has no corners of its own.
        corner_size: CornerSize,
        /// The height of a line's block, as a share of the line's height without extra space between the lines.
        line_fraction: f32,
        /// The width of the last line of a text, as a share of the other lines' width.
        last_line_fraction: f32,
        /// How much of the blocks' colour the middle of the shimmer takes away, from 0 to 1.
        shimmer_strength: f32,
    }
    /// The style of a skeleton.
    pub struct SkeletonStyle {
        colors: SkeletonColors, metrics: SkeletonMetrics,
        /// How long the shimmer takes to cross the skeleton once, in milliseconds.
        shimmer_cycle_duration: i32,
    }
}

impl SkeletonStyle {
    /// The blocks have the colour of a disabled border, which is a little stronger than a panel in both themes.
    pub fn from_borders(borders: &BorderColors) -> SkeletonStyle {
        SkeletonStyle {
            colors: SkeletonColors { background: borders.disabled },
            metrics: SkeletonMetrics { corner_size: CornerSize::Dp(4.0), line_fraction: 0.6, last_line_fraction: 0.6, shimmer_strength: 0.6 },
            shimmer_cycle_duration: 1500,
        }
    }
}
