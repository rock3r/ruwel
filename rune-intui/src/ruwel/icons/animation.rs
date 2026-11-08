//! Animated icon layers, as the IntelliJ Platform draws them at 263.7307.200
//! (`AnimatedIconLayer`, `IconAnimationFrame` and `AnimatedIconLayerRenderer` in
//! `platform/icons-impl`).
//!
//! An animation is a list of frames. Each frame shows its layers for `duration` milliseconds and
//! can fade in before and fade out after. The platform turns every frame into up to three steps,
//! in this order, leaving out the ones that last 0 ms: the fade in, the frame itself, and the fade
//! out. A fade's alpha follows half a cosine: `(1 - cos(pi * t)) / 2` in, `(cos(pi * t) + 1) / 2`
//! out, with `t` the fraction of the fade that has passed.
//!
//! The animation moves on only when it is drawn. A draw more than a step's duration after that
//! step started shows the next step, which starts at that draw; a later step is never skipped,
//! however long the gap. After each draw the platform asks for another draw: 50 ms later during a
//! fade, and the step's duration later otherwise.
//!
//! The animated layer takes the space of its largest frame. The current frame's layers are drawn
//! in the layer's box, as in a box layout. During a fade they are drawn in a nested layer with the
//! fade's alpha, which multiplies the alpha of each layer's drawing on its own. That nested layer
//! has no slot, so `align` does not move a layer while it fades. And a row, column, box or nested
//! icon in the frame draws its children in nested layers of its own, at alpha 1, so the fade does
//! not reach them. Both follow from `createNestedLayer` (docs/JEWEL_FINDINGS.md).
use super::layers::IconLayer;

/// One frame of an animation (`IconAnimationFrame`): its layers, how long it stays, in
/// milliseconds, and how long it fades in before and out after.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationFrame { pub layers: Vec<IconLayer>, pub duration: u64, pub fade_in: u64, pub fade_out: u64 }

impl AnimationFrame {
    /// `frame(duration) { layers }`.
    pub fn new(duration: u64, layers: Vec<IconLayer>) -> AnimationFrame { AnimationFrame { layers, duration, fade_in: 0, fade_out: 0 } }
    /// `frame(fadeIn, stay, fadeOut) { layers }`.
    pub fn fading(fade_in: u64, stay: u64, fade_out: u64, layers: Vec<IconLayer>) -> AnimationFrame {
        AnimationFrame { layers, duration: stay, fade_in, fade_out }
    }
}

/// The refresh interval during a fade (`FadingAnimatedIconFrameRenderer.getRefreshDuration`).
pub const FADE_REFRESH_MS: u64 = 50;

/// One step of an animation: a frame's fade in, the frame, or its fade out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Step { FadeIn { frame: usize, ms: u64 }, Stay { frame: usize, ms: u64 }, FadeOut { frame: usize, ms: u64 } }

impl Step {
    pub(crate) fn frame(self) -> usize { match self { Step::FadeIn { frame, .. } | Step::Stay { frame, .. } | Step::FadeOut { frame, .. } => frame } }
    pub(crate) fn duration(self) -> u64 { match self { Step::FadeIn { ms, .. } | Step::Stay { ms, .. } | Step::FadeOut { ms, .. } => ms } }
    /// How long after a draw the platform asks for the next one.
    pub(crate) fn refresh(self) -> u64 { match self { Step::Stay { ms, .. } => ms, _ => FADE_REFRESH_MS } }
    /// The alpha of the frame's layers `elapsed` ms into this step: None outside a fade.
    pub(crate) fn alpha(self, elapsed: f64) -> Option<f32> {
        let progress = |ms: u64| (elapsed / ms as f64).clamp(0.0, 1.0);
        match self {
            Step::Stay { .. } => None,
            Step::FadeIn { ms, .. } => Some(((1.0 - (std::f64::consts::PI * progress(ms)).cos()) / 2.0) as f32),
            Step::FadeOut { ms, .. } => Some((((std::f64::consts::PI * progress(ms)).cos() + 1.0) / 2.0) as f32),
        }
    }
}

/// The steps of `frames`, in order (`createFrameRenderers`).
pub(crate) fn steps(frames: &[AnimationFrame]) -> Vec<Step> {
    let mut out = Vec::new();
    for (frame, f) in frames.iter().enumerate() {
        if f.fade_in > 0 { out.push(Step::FadeIn { frame, ms: f.fade_in }) }
        if f.duration > 0 { out.push(Step::Stay { frame, ms: f.duration }) }
        if f.fade_out > 0 { out.push(Step::FadeOut { frame, ms: f.fade_out }) }
    }
    out
}

/// Where an animation is: its current step and when that step started, in ms on the icons' clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Clocked { pub step: usize, pub since: f64 }

/// The step a draw at `now` shows (`calculateAndSetNewFrameData`): the first step on the first
/// draw, the next one when more than the current step's duration has passed, else the same one.
pub(crate) fn advance(state: Option<Clocked>, steps: &[Step], now: f64) -> Clocked {
    match state {
        None => Clocked { step: 0, since: now },
        Some(s) if now - s.since > steps[s.step].duration() as f64 => Clocked { step: (s.step + 1) % steps.len(), since: now },
        Some(s) => s,
    }
}

/// What one draw of an animation shows: the frame, the fade alpha if it is fading, and when the
/// next draw is due, in ms on the icons' clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown { pub frame: usize, pub alpha: Option<f32>, pub due: f64 }

/// A draw at `now` of an animation in `state`: the new state and what it shows. The next draw is
/// due a step's refresh after this one, as the platform asks. When that is the end of the step,
/// it is due 1 ms later, because the platform moves on only once more than the step's duration
/// has passed; the platform's own update lands a little late and so moves on.
pub(crate) fn draw(state: Option<Clocked>, steps: &[Step], now: f64) -> Option<(Clocked, Shown)> {
    if steps.is_empty() { return None }
    let s = advance(state, steps, now);
    let step = steps[s.step];
    let refresh = step.refresh() as f64;
    let ends = s.since + step.duration() as f64;
    let due = if now + refresh >= ends { ends.max(now) + 1.0 } else { now + refresh };
    Some((s, Shown { frame: step.frame(), alpha: step.alpha(now - s.since), due }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<AnimationFrame> { vec![AnimationFrame::new(1000, vec![]), AnimationFrame::new(500, vec![])] }

    #[test]
    fn a_frame_becomes_its_fade_in_itself_and_its_fade_out_leaving_out_empty_steps() {
        let frames = vec![AnimationFrame::fading(200, 1000, 300, vec![]), AnimationFrame::new(500, vec![]), AnimationFrame::fading(0, 0, 100, vec![])];
        assert_eq!(steps(&frames), [
            Step::FadeIn { frame: 0, ms: 200 }, Step::Stay { frame: 0, ms: 1000 }, Step::FadeOut { frame: 0, ms: 300 },
            Step::Stay { frame: 1, ms: 500 }, Step::FadeOut { frame: 2, ms: 100 },
        ]);
        assert!(steps(&[AnimationFrame::new(0, vec![])]).is_empty());
    }

    #[test]
    fn a_step_moves_on_only_after_more_than_its_duration_and_one_step_per_draw() {
        let s = steps(&two());
        let at = |state, now| advance(Some(state), &s, now);
        let first = advance(None, &s, 100.0);
        assert_eq!(first, Clocked { step: 0, since: 100.0 });
        // Exactly the duration later the frame stays; any later it moves on, from that draw.
        assert_eq!(at(first, 1100.0), first);
        assert_eq!(at(first, 1100.5), Clocked { step: 1, since: 1100.5 });
        // A long gap moves on one step only, and the last step wraps to the first.
        let second = at(first, 9000.0);
        assert_eq!(second, Clocked { step: 1, since: 9000.0 });
        assert_eq!(at(second, 9501.0), Clocked { step: 0, since: 9501.0 });
    }

    #[test]
    fn fades_follow_half_a_cosine() {
        let fade_in = Step::FadeIn { frame: 0, ms: 200 };
        let fade_out = Step::FadeOut { frame: 0, ms: 200 };
        assert_eq!(fade_in.alpha(0.0), Some(0.0));
        assert!((fade_in.alpha(50.0).unwrap() - 0.146_446_6).abs() < 1e-6);
        assert!((fade_in.alpha(100.0).unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(fade_in.alpha(500.0), Some(1.0));
        assert_eq!(fade_out.alpha(0.0), Some(1.0));
        assert!((fade_out.alpha(150.0).unwrap() - 0.146_446_6).abs() < 1e-6);
        assert_eq!(Step::Stay { frame: 0, ms: 10 }.alpha(5.0), None);
    }

    #[test]
    fn the_next_draw_is_due_at_the_refresh_or_just_after_the_step_ends() {
        let frames = vec![AnimationFrame::fading(120, 1000, 0, vec![])];
        let s = steps(&frames);
        // A fade asks again 50 ms later, until its end; then 1 ms after the end.
        let (c, shown) = draw(None, &s, 0.0).unwrap();
        assert_eq!(shown, Shown { frame: 0, alpha: Some(0.0), due: 50.0 });
        let (c, shown) = draw(Some(c), &s, 100.0).unwrap();
        assert_eq!(shown.due, 121.0);
        // The draw at 121 ms is past the fade: the frame stays for 1000 ms from there.
        let (_, shown) = draw(Some(c), &s, 121.0).unwrap();
        assert_eq!(shown, Shown { frame: 0, alpha: None, due: 1122.0 });
        assert!(draw(None, &[], 0.0).is_none());
    }
}
