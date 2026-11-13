//! A text caret as Compose draws one in a focused text field, for the fields Ruwel draws itself (the
//! speed search's input, #239). C is Compose foundation 1.12.1, the version the oracle runs.
//!
//! - **The blink** (`CursorAnimationState.kt:55-91`): the caret shows at once, hides after 500 ms,
//!   shows again after 500 more, and so on. It starts again, shown, whenever the field takes the
//!   focus or its text or caret changes (`TextFieldCoreModifier.kt:579-614`, which restarts it on
//!   each change of `visualText`). The caller keeps the time of that last start, as an epoch on
//!   the window's clock (`Tx::clock`).
//! - **Its shape** (`TextFieldSelectionState.kt:391-425`): `floor(1.dp)` device pixels wide
//!   (desktop's `DefaultCursorThickness`, `TextFieldCursor.desktop.kt:6`), centred on the caret's
//!   position rounded to a whole pixel, as tall as the line.
//!
//! The parity harness holds the blink still ([`set_blink`]), as the oracles do with
//! `LocalCursorBlinkEnabled`: a frame would otherwise compare a moment of the blink. Apps blink.
use rune::{Color, El, el};
use std::cell::Cell;

thread_local! {
    static BLINK: Cell<bool> = const { Cell::new(true) };
}

/// Whether carets blink, on this thread: true unless [`set_blink`] turned it off.
pub fn blinks() -> bool { BLINK.with(Cell::get) }

/// Turns the blink of every caret on this thread on or off. Off, a caret shows whenever its field
/// has the focus. Only the parity harness turns it off, as the oracles set `LocalCursorBlinkEnabled`.
pub fn set_blink(on: bool) { BLINK.with(|b| b.set(on)) }

/// How long the caret stays shown, then hidden (`delay(500)`).
pub const HALF_PERIOD: f64 = 0.5;

/// Whether a caret whose blink started at `epoch` shows at `now`, both on the window's clock.
pub fn shown_at(epoch: f64, now: f64) -> bool {
    !blinks() || ((now - epoch).max(0.0) / HALF_PERIOD).floor() as i64 % 2 == 0
}

/// How far `prefix`, in `style`, advances along its line: where a caret after it goes, or a
/// highlight of what follows it starts. Rune measures an empty text as wide as an empty line's
/// placeholder (3.66 points for Inter 13), so an empty prefix is 0 here.
pub fn advance(prefix: &str, style: rune::TextStyle) -> f32 {
    if prefix.is_empty() { 0.0 } else { rune::text::content_widths(prefix, &[], style).1 }
}

/// Shown for the first half of each period, hidden for the second.
const STOPS: &[(f32, f32)] = &[(0.0, 1.0), (0.5, 1.0), (0.5, 0.0), (1.0, 0.0)];

/// A caret in `color` whose blink started at `epoch`, for a text `line_height` tall whose caret
/// lies `x` points from the text's start, at `scale` device pixels per point. Pin it over the text.
pub fn caret(color: Color, x: f32, scale: f32, epoch: f64) -> El {
    let width = (1.0 * scale).floor().max(1.0) / scale;
    // Centred on the caret's position, rounded to a whole pixel (an even width) or to the middle of
    // one (an odd width), as Compose keeps it sharp.
    let px = (x + width / 2.0) * scale;
    let centre = if ((width * scale) as i32) % 2 == 1 { px.floor() + 0.5 } else { px.round() } / scale;
    let c = el().pin(Some(centre - width / 2.0), Some(0.0), None, Some(0.0)).w(width).fill(color);
    if !blinks() { return c }
    c.cycle(blink_cycle(epoch))
}

/// The loop of a blink that started at `epoch`. `Cycle` takes its phase as an `f32` fraction of
/// the period, which rounding can put just after the start (hidden at once); a phase 0.1 ms earlier
/// keeps the first moment shown.
fn blink_cycle(epoch: f64) -> rune::Cycle {
    let period = 2.0 * HALF_PERIOD;
    let phase = ((epoch - 1e-4) / period).rem_euclid(1.0) as f32;
    rune::Cycle { period: period as f32, phase, stops: STOPS, still: 1.0, fps: 30.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shown for 500 ms from the start, hidden for the next 500, shown again; a new start (an edit)
    /// shows it at once.
    #[test]
    fn the_caret_blinks_every_half_second_from_its_start() {
        set_blink(true);
        let start = 10.0;
        assert!(shown_at(start, start));
        assert!(shown_at(start, start + 0.49));
        assert!(!shown_at(start, start + 0.5));
        assert!(!shown_at(start, start + 0.99));
        assert!(shown_at(start, start + 1.0));
        let edit = start + 0.7;
        assert!(!shown_at(start, edit) && shown_at(edit, edit), "an edit restarts it shown");
        assert!(!shown_at(edit, edit + 0.6));
    }

    /// The loop that draws the blink samples the same: `Cycle` at the window's clock.
    #[test]
    fn the_drawn_blink_follows_the_clock() {
        set_blink(true);
        for epoch in [0.0, 3.3, 1234.567] {
        let c = blink_cycle(epoch);
        for dt in [0.0, 0.2, 0.45, 0.55, 0.9, 1.05, 1.6] {
            assert_eq!(c.sample(epoch + dt) > 0.5, shown_at(epoch, epoch + dt), "at {epoch} + {dt}");
        }
        }
    }

    /// A caret at the start of the text, or a highlight from its first character, is at 0, though
    /// Rune measures an empty text as an empty line's placeholder.
    #[test]
    fn an_empty_prefix_advances_nothing() {
        let style = crate::ruwel::Theme::light().body();
        assert!(rune::text::content_widths("", &[], style).1 > 3.0, "Rune's placeholder, which advance leaves out");
        assert_eq!(advance("", style), 0.0);
        let s = advance("s", style);
        assert!(s > 6.0 && s < 8.0, "{s}");
        assert!(advance("se", style) > s);
    }

    /// With the blink off, as in the parity harness, the caret always shows.
    #[test]
    fn without_the_blink_the_caret_always_shows() {
        set_blink(false);
        assert!(shown_at(0.0, 0.7));
        set_blink(true);
    }
}
