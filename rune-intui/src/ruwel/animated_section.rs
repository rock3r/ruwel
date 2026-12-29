//! A section that opens and closes as Compose's `AnimatedVisibility` does with
//! `expandVertically(tween()) + fadeIn(tween())` and `shrinkVertically(tween()) + fadeOut(tween())`
//! (#667): its height grows from 0 to the content's, and back, on a 300 ms tween with
//! `FastOutSlowIn`, the content clipped to it and drawn against its bottom edge, so the content's
//! bottom shows first (`expandFrom = Alignment.Bottom`), and faded on the same tween. What follows
//! the section moves with its height, frame by frame, since the layout changes every frame as
//! Compose's does.
//!
//! [`AnimatedSectionState`] keeps the motion: [`AnimatedSectionState::set`] from the handler
//! that opens or closes the section, and [`AnimatedSectionState::poll`] from the app's poll
//! hook, which steps it on the frame clock and says when to wake next, as
//! [`TooltipState`](super::TooltipState) does. [`animated_section`] draws it. When the poll changed
//! something, the hook must call `tx.instant()`: Rune would else add its own spring to each step, and
//! the section would take twice as long.
//!
//! The content stays in the tree, and in the accessibility tree, until the section has closed,
//! as `AnimatedVisibility` keeps its content composed while it exits. Compose starts a tween on
//! the frame after the one that first shows the change, so the section shows nothing of its
//! content in that first frame, and only the gap before it moves what follows.
use rune::{El, Easing, col};

/// How long the section takes to open or close: Compose's default `tween()`, 300 ms.
pub const ANIMATED_SECTION_MS: f64 = 300.0;

/// Compose's `FastOutSlowInEasing`, the default easing of `tween()`.
const FAST_OUT_SLOW_IN: Easing = Easing::cubic(0.4, 0.0, 0.2, 1.0);

/// The trace name (`El::trace_name`) of a section on its way, which tells the layout lint that the
/// section cuts its content on purpose (#694).
pub(super) const MOVING: &str = "ruwel-animated-section-moving";

/// Where an [`AnimatedSectionState`] is in its motion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    /// At rest, open or closed.
    #[default]
    Still,
    /// Set in a handler; the next poll is the frame that first shows the change.
    Set,
    /// Shown in its first frame; the tween starts at the next poll.
    Shown,
    /// On its tween, which started at this clock, in seconds, from `from`.
    Moving { start: f64 },
}

/// The state of an [`animated_section`]: whether it is meant to be open, and how far it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimatedSectionState {
    open: bool,
    /// The share of the section that shows, 0 to 1, as the tween puts it.
    shown: f32,
    /// Where the current tween started from.
    from: f32,
    phase: Phase,
}

impl AnimatedSectionState {
    /// A section that starts open or closed, at rest.
    pub fn new(open: bool) -> Self { AnimatedSectionState { open, shown: if open { 1.0 } else { 0.0 }, from: 0.0, phase: Phase::Still } }

    /// Whether the section is meant to be open.
    pub fn is_open(&self) -> bool { self.open }

    /// Opens or closes the section, from where it is now: a section that closes while it opens
    /// turns back from there, on a whole tween, as Compose's transition does.
    pub fn set(&mut self, open: bool) {
        if open != self.open {
            self.open = open;
            self.from = self.shown;
            self.phase = Phase::Set;
        }
    }

    /// Steps the motion to `clock`, the frame clock in seconds (`Tx::clock`, or the `clock` the
    /// poll hook gets). Returns whether what the section draws changed, and when to poll next:
    /// the next frame while it moves, `clock` itself meaning as soon as possible. After a change, call
    /// `Tx::instant` in the poll hook, or Rune smooths each step and the section takes twice as long.
    pub fn poll(&mut self, clock: f64) -> (bool, Option<f64>) {
        match self.phase {
            Phase::Still => (false, None),
            Phase::Set => {
                self.phase = Phase::Shown;
                (false, Some(clock))
            }
            Phase::Shown => {
                self.phase = Phase::Moving { start: clock };
                (false, Some(clock))
            }
            Phase::Moving { start } => {
                let target = if self.open { 1.0 } else { 0.0 };
                let t = ((clock - start) * 1000.0 / ANIMATED_SECTION_MS).clamp(0.0, 1.0) as f32;
                let before = self.shown;
                self.shown = self.from + (target - self.from) * FAST_OUT_SLOW_IN.eval(t);
                if t >= 1.0 {
                    self.shown = target;
                    self.phase = Phase::Still;
                    return (before != self.shown, None);
                }
                (before != self.shown, Some(clock))
            }
        }
    }

    /// Whether the section draws anything: open, or still on its way.
    pub fn is_shown(&self) -> bool { self.open || self.shown > 0.0 }

    /// The share of the section that shows, 0 to 1: its height's and its opacity's.
    pub fn shown(&self) -> f32 { self.shown }
}

/// `content` in a section that opens and closes as `state` says, keyed `key`, at `scale`
/// device pixels per point: `None` once it has closed. `content_height` is the content's own
/// height in points, as the last layout measured it (`Cx::layout_size` of the content's key);
/// before any layout, 0, which only the first frame of an opening needs, and that frame shows
/// nothing of it. The section's height is that height times the eased progress, on whole
/// device pixels, as Compose animates an `IntSize`.
pub fn animated_section(state: &AnimatedSectionState, key: &str, scale: f32, content_height: f32, content: El) -> Option<El> {
    if !state.is_shown() {
        return None;
    }
    let p = state.shown();
    let height = (content_height * scale * p).round() / scale;
    // The content keeps its own height and sits against the section's bottom edge, so its top is
    // above the section's while it opens: the clip shows its bottom part.
    // A flex item keeps at least its content's height, so the content overflows the section.
    let section = col().key(key).clip_rounded(0.0).h(height).justify_end().child(content.opacity(p));
    Some(if state.phase == Phase::Still { section } else { section.trace_name(MOVING) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polls `st` every 16 ms from `clock` for `ms`, and returns the clock it ends at.
    fn run(st: &mut AnimatedSectionState, mut clock: f64, ms: u32) -> f64 {
        for _ in 0..ms / 16 {
            clock += 0.016;
            st.poll(clock);
        }
        clock
    }

    /// The tween starts on the frame after the first frame that shows the change, as Compose's
    /// does: two polls after `set`, the section has not moved yet, and 80 ms into the tween it
    /// shows `FastOutSlowIn` at 80 / 300.
    #[test]
    fn a_section_opens_on_compose_s_tween_from_the_frame_after_the_first() {
        let mut st = AnimatedSectionState::new(false);
        assert!(!st.is_shown());
        st.set(true);
        assert!(st.is_shown(), "shown from the press, at 0");
        assert_eq!(st.poll(0.0), (false, Some(0.0)));
        assert_eq!(st.poll(0.016), (false, Some(0.016)));
        assert_eq!(st.shown(), 0.0);
        run(&mut st, 0.016, 80);
        assert!((st.shown() - FAST_OUT_SLOW_IN.eval(80.0 / 300.0)).abs() < 1e-5, "{}", st.shown());
        let end = run(&mut st, 0.096, 400);
        assert_eq!((st.shown(), st.poll(end + 0.016)), (1.0, (false, None)), "at rest once open");
    }

    /// Closing while it opens turns back from where it is, on a whole tween; the content stays
    /// shown until it has closed.
    #[test]
    fn a_section_that_closes_while_it_opens_turns_back_from_there() {
        let mut st = AnimatedSectionState::new(false);
        st.set(true);
        let clock = run(&mut st, 0.0, 128);
        let reached = st.shown();
        assert!(reached > 0.0 && reached < 1.0, "{reached}");
        st.set(false);
        assert!(st.is_shown() && !st.is_open());
        let clock = run(&mut st, clock, 32);
        assert_eq!(st.shown(), reached, "the first frames after the press hold where it was");
        let clock = run(&mut st, clock, 160);
        assert!(st.shown() < reached && st.is_shown(), "on its way back: {}", st.shown());
        run(&mut st, clock, 320);
        assert!(!st.is_shown(), "closed, its content gone");
    }
}
