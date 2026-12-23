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
//! Jewel moves the frame with a coroutine that waits `frame_time` between steps. Ruwel's spinner
//! moves by itself too, with no clock or poll from the app: it is a strip of the eight frames side
//! by side, clipped to the spinner's square, that a Rune loop (`El::looping`) slides one frame to the
//! left every `frame_time`. The slide is `LoopSpec::slide` on an eight-step curve, so Rune steps it on
//! its own animation clock: the virtual clock headless, so a run is deterministic. The curve is an
//! `Easing::Piecewise` with flat segments, not `Easing::Steps(8)`: Rune sleeps through a flat segment
//! and wakes at its end, so the window draws 8 frames a second for it, as Jewel's (#434). On
//! `Easing::Steps` it draws on every refresh.
//! Rune sleeps the loop while the spinner is off screen, while the window is hidden and while
//! frozen by `El::time_scale(0.0)` or `Cx::time_scale(0.0)`; under Reduce Motion it holds frame 4.
//! [`circular_progress_indicator_at`] draws one given moment instead, for tests and the parity
//! fixture. Like Jewel's, the spinner has no semantics.
use super::Theme;
use super::theme::CircularProgressStyle;
use rune::{Easing, El, LoopSpec, el, row};

/// The opacity of each segment, from the leading one back (`spinnerSegmentOpacities`).
pub const SEGMENT_OPACITIES: [f32; 8] = [1.0, 0.93, 0.78, 0.69, 0.62, 0.48, 0.38, 0.0];

/// The curve of a turn: frame `i` holds the value `i/8` from `i/8` of the turn to `(i + 1)/8`.
const TURN: [[f32; 2]; 2 * SEGMENT_OPACITIES.len()] = {
    let n = SEGMENT_OPACITIES.len();
    let mut stops = [[0.0; 2]; 2 * SEGMENT_OPACITIES.len()];
    let mut i = 0;
    while i < n {
        let at = i as f32 / n as f32;
        stops[2 * i] = [at, at];
        stops[2 * i + 1] = [(i + 1) as f32 / n as f32, at];
        i += 1;
    }
    stops
};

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

/// The segments of `frame`, in a box `size` points square.
fn frame_el(style: &CircularProgressStyle, size: f32, frame: usize) -> El {
    let unit = size / 16.0;
    let (w, h) = (2.0 * unit, 4.0 * unit);
    let mut root = el().w(size).h(size);
    for (deg, alpha) in segments(frame) {
        // A box the size of the spinner, turned about its centre, with the segment at its top.
        let seg = el().w(w).h(h).radius(unit).fill(style.color.alpha(alpha)).pixel_snap(false).absolute((size - w) / 2.0, unit);
        root = root.child(el().w(size).h(size).absolute(0.0, 0.0).rotate(deg.to_radians()).pixel_snap(false).child(seg));
    }
    root
}

/// The loop that moves a spinner's strip: one frame to the left every `frame_time` ms, eight to a
/// turn, back to frame 0 after the eighth. None for a frame time of 0 or less: Jewel's static
/// spinner.
pub fn spinner_loop(style: &CircularProgressStyle) -> Option<LoopSpec> {
    let n = SEGMENT_OPACITIES.len();
    (style.frame_time > 0).then(|| LoopSpec::slide(n as f64 * style.frame_time as f64 / 1000.0, [0.0, 0.0], [-1.0, 0.0])
        .easing(Easing::Piecewise(&TURN)))
}

/// A spinner in `style`, `size` points square, that turns by itself from the moment it appears.
pub(super) fn spinner(style: &CircularProgressStyle, size: f32) -> El {
    let Some(spec) = spinner_loop(style) else { return frame_el(style, size, 0) };
    let mut strip = row().w(size * SEGMENT_OPACITIES.len() as f32).h(size).absolute(0.0, 0.0).looping(spec);
    for frame in 0..SEGMENT_OPACITIES.len() { strip = strip.child(frame_el(style, size, frame)); }
    el().w(size).h(size).clip_rounded(0.0).child(strip)
}

/// A Jewel `CircularProgressIndicator`, 16 points square, that turns by itself from the moment it
/// appears.
pub fn circular_progress_indicator(t: &Theme) -> El { spinner(&t.circular_progress, 16.0) }

/// A Jewel `CircularProgressIndicatorBig`, 32 points square, that turns by itself from the moment it
/// appears.
pub fn circular_progress_indicator_big(t: &Theme) -> El { spinner(&t.circular_progress, 32.0) }

/// [`circular_progress_indicator`] as it looks `elapsed_ms` after it appeared, standing still.
pub fn circular_progress_indicator_at(t: &Theme, elapsed_ms: f64) -> El {
    frame_el(&t.circular_progress, 16.0, frame_at(&t.circular_progress, elapsed_ms))
}

/// [`circular_progress_indicator_big`] as it looks `elapsed_ms` after it appeared, standing still.
pub fn circular_progress_indicator_big_at(t: &Theme, elapsed_ms: f64) -> El {
    frame_el(&t.circular_progress, 32.0, frame_at(&t.circular_progress, elapsed_ms))
}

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
