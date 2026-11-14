//! CircularProgressIndicator and CircularProgressIndicatorBig (Jewel's `CircularProgressIndicator.kt`,
//! styled by `theme.circular_progress`): a spinner that turns without end, for work with no known
//! end.
//!
//! As Jewel's: a square 16 points (or 32 for the big one) that draws eight segments around its
//! centre, 45° apart. In a 16-unit box, each segment is a rectangle 2 wide and 4 tall with corners of
//! radius 1, centred across the top, 1 unit below the edge. Segment `i` is turned `-45° × i`, and the
//! whole spinner `45° × frame`, so segment `i` sits at `45° × (frame - i)` clockwise from the top.
//! The segments' opacities fade from 1 to 0 behind the leading one. The frame moves on once every
//! `frame_time` (125 ms) and comes back to 0 after eight, so the spinner turns once a second.
//!
//! Jewel moves the frame with a coroutine that waits `frame_time` between steps; Ruwel takes the time
//! since the spinner appeared, so a test can draw any moment. Like Jewel's, it has no semantics.
use super::Theme;
use super::theme::CircularProgressStyle;
use rune::{El, el};

/// The opacity of each segment, from the leading one back (`spinnerSegmentOpacities`).
pub const SEGMENT_OPACITIES: [f32; 8] = [1.0, 0.93, 0.78, 0.69, 0.62, 0.48, 0.38, 0.0];

/// The frame a spinner shows `elapsed_ms` after it appeared: one more every `frame_time` ms, back to
/// 0 after eight. A frame time of 0 or less keeps frame 0, as Jewel's static spinner.
pub fn frame_at(style: &CircularProgressStyle, elapsed_ms: f64) -> usize {
    if style.frame_time <= 0 || !elapsed_ms.is_finite() || elapsed_ms < 0.0 { return 0 }
    ((elapsed_ms / style.frame_time as f64).floor() as u64 % SEGMENT_OPACITIES.len() as u64) as usize
}

/// The segments drawn at `frame`: each one's turn clockwise from the top in degrees, and its opacity.
/// A segment with opacity 0 is not drawn, as in Jewel.
pub fn segments(frame: usize) -> Vec<(f32, f32)> {
    let step = 360.0 / SEGMENT_OPACITIES.len() as f32;
    SEGMENT_OPACITIES.iter().enumerate().filter(|(_, a)| **a > 0.0)
        .map(|(i, a)| (((frame as f32 - i as f32) * step).rem_euclid(360.0), *a)).collect()
}

fn spinner(t: &Theme, size: f32, elapsed_ms: f64) -> El {
    let style = &t.circular_progress;
    let unit = size / 16.0;
    let (w, h) = (2.0 * unit, 4.0 * unit);
    let mut root = el().w(size).h(size);
    for (deg, alpha) in segments(frame_at(style, elapsed_ms)) {
        // A box the size of the spinner, turned about its centre, with the segment at its top.
        let seg = el().w(w).h(h).radius(unit).fill(style.color.alpha(alpha)).pixel_snap(false).absolute((size - w) / 2.0, unit);
        root = root.child(el().w(size).h(size).absolute(0.0, 0.0).rotate(deg.to_radians()).pixel_snap(false).child(seg));
    }
    root
}

/// A Jewel `CircularProgressIndicator`, 16 points square, `elapsed_ms` after it appeared.
pub fn circular_progress_indicator(t: &Theme, elapsed_ms: f64) -> El { spinner(t, 16.0, elapsed_ms) }

/// A Jewel `CircularProgressIndicatorBig`, 32 points square, `elapsed_ms` after it appeared.
pub fn circular_progress_indicator_big(t: &Theme, elapsed_ms: f64) -> El { spinner(t, 32.0, elapsed_ms) }

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame every 125 ms, eight to a turn, so the spinner turns once a second.
    #[test]
    fn the_frame_moves_every_125_ms_and_wraps_after_eight() {
        let s = Theme::light().circular_progress;
        let frames: Vec<usize> = [0.0, 124.9, 125.0, 249.0, 250.0, 875.0, 999.0, 1000.0, 1125.0].iter().map(|&ms| frame_at(&s, ms)).collect();
        assert_eq!(frames, [0, 0, 1, 1, 2, 7, 7, 0, 1]);
        assert_eq!(frame_at(&CircularProgressStyle { frame_time: 0, ..s }, 500.0), 0, "a frame time of 0 keeps frame 0");
    }

    /// At frame 0 the leading segment is at the top and the others trail anticlockwise; the
    /// transparent eighth is not drawn. Each frame turns them all 45° clockwise.
    #[test]
    fn segment_i_sits_45_degrees_times_frame_minus_i_from_the_top() {
        assert_eq!(segments(0), [(0.0, 1.0), (315.0, 0.93), (270.0, 0.78), (225.0, 0.69), (180.0, 0.62), (135.0, 0.48), (90.0, 0.38)]);
        assert_eq!(segments(3)[0], (135.0, 1.0));
        assert_eq!(segments(3)[3], (0.0, 0.69));
    }
}
