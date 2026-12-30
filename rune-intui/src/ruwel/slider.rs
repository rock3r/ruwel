//! Slider (Jewel's `Slider.kt`, styled by `theme.slider`): a track with a round thumb that picks a
//! value from a range, continuously or in steps.
//!
//! As in Jewel, a click on the slider moves the thumb there when the pointer comes up, and a drag
//! moves it with the pointer. On a slider with steps, the thumb then goes to the nearest step. Each
//! click or drag calls `on_finished` once, at its end.
//!
//! As Compose's, the slider takes focus when a click or a drag ends (Jewel's `gestureEndAction`),
//! not when the pointer goes down: while a drag lasts, focus stays where it was (#141). Rune
//! focuses the focusable element around a pressed one, so the element that takes focus, keys and
//! the accessibility node lies behind the track and the thumb, not around them.
//!
//! With focus, the keys act when they go down, and each repeat of a held key acts again: Right and
//! Up add one step, Left and Down take one away, Home and End go to the ends. Page Down adds a page
//! of steps and Page Up takes one away, as in Jewel. A slider without steps moves by 1 % of its
//! range. Each of these keys calls `on_finished` when it comes up. Space and Enter do nothing.
use super::UiKey;
use super::{HasIx, Theme};
use rune::{El, Key, el};

/// Jewel's minimum width of the slider's track box (`SliderMinWidth`).
const MIN_WIDTH: f32 = 100.0;
/// Compose's mouse slop (`mouseSlop` in `DragGestureDetector.kt`): a drag starts once the pointer
/// has moved this far along the track, and starts with only the movement past it.
const MOUSE_SLOP: f32 = 0.125;

/// A Jewel slider keyed `key`, named `label` for accessibility, at `value` in `range`, with `steps`
/// steps between the ends (0 for a continuous slider). `on_change` runs with each new value, which
/// the app then shows, and `on_finished` when a click, a drag or a key press ends.
///
/// Jewel's `Slider` draws no label; a Compose app names it with `Modifier.semantics`. `label` goes
/// on the element with the slider's role, which `.label(..)` on the returned element can't reach:
/// that element is hidden from accessibility (#562).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn slider<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<super::Label>, value: f32, range: (f32, f32), steps: u32, enabled: bool,
                        on_change: impl Fn(&mut S, f32) + Clone + 'static, on_finished: impl Fn(&mut S) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let label = label.into();
    let caller = std::panic::Location::caller();
    let st = s.ix().state(&key, enabled);
    super::inspector::record_component(&key, "Slider", caller, Some(st), || vec![
        ("label", label.to_string()),
        ("value", format!("{value:.2}")),
        ("range", format!("{:.1}..={:.1}", range.0, range.1)),
        ("steps", steps.to_string()),
    ]);
    let (c, m) = (&t.slider.colors, &t.slider.metrics);
    let (thumb_w, thumb_h, bw) = (m.thumb_size.width, m.thumb_size.height, m.thumb_border_width);
    let ticks = ticks(steps);
    let ticks_h = if ticks.is_empty() { 0.0 } else { m.track_to_step_spacing + m.step_line_height };
    let height = thumb_h + bw * 2.0 + ticks_h;
    // The width the parent gives the slider; before the first layout, its minimum.
    let w = rune::memo::layout_size(&key).map_or(MIN_WIDTH, |[w, _]| w).max(MIN_WIDTH);
    let f = fraction(value, range);

    // The track and its filled part are lines with round caps, along the middle of the thumb.
    let (track_y, half) = (thumb_h / 2.0 + bw, m.track_height / 2.0);
    let (start, end) = (thumb_w / 2.0, w - thumb_w / 2.0);
    let track = if st.enabled { c.track } else { c.track_disabled };
    let filled = if st.enabled { c.track_filled } else { c.track_filled_disabled };
    // Accessibility tools see a slider, with its value and range, as Compose exposes Jewel's
    // `progressSemantics` and `setProgress`.
    // The element that takes focus, keys and the accessibility node, filling the slider behind
    // the track and the thumb (see the module docs).
    let mut focus = el().key(key.as_str()).role("slider").label(label).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).disabled(!enabled);
    // The track, thumb and drag overlay are purely visual and pointer-driven; `focus` is the
    // slider's accessibility node, so hide `root` from the accessibility tree.
    let mut root = el().w_full().h(height).min_w(MIN_WIDTH).a11y_hidden()
        .child(line(start, end, track_y, half, track));
    // Jewel's filled line ends half a thumb before the thumb's middle, and runs backwards past the
    // track's start below that.
    root = root.child(line(start, start + (end - start) * f - thumb_w / 2.0, track_y, half, filled).key(format!("{key}_fill")).a11y_hidden());
    for &tick in &ticks {
        let x = start + (end - start) * tick;
        let y = m.track_height + m.track_to_step_spacing;
        let r = m.step_line_width / 2.0;
        root = root.child(el().absolute(x - r, y - r).w(m.step_line_width).h(m.step_line_height + m.step_line_width).radius(r)
            .fill(c.step_marker));
    }

    // The thumb, its border outside its shape, and with focus Jewel's focus outline over that border.
    let corners = t.slider.thumb_shape.resolve(thumb_w, thumb_h);
    let mut thumb = el().absolute((w - thumb_w) * f, bw).size(thumb_w, thumb_h).corners(corners).fill(c.thumb_fill_for(st));
    thumb = if st.focused && st.enabled {
        thumb.outline(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused)
    } else {
        thumb.outline(bw, 0.0, c.thumb_border_for(st))
    };
    // Only the thumb is hoverable, as in Jewel.
    if enabled {
        thumb = super::track_hover::<S>(thumb, key.clone());
    }
    let (lo, hi) = range;
    // Focus is recorded on a disabled slider too: disabling a focused slider moves focus off it,
    // and the slider must not show focus or a press when it is enabled again.
    focus = focus.range_value(f64::from(value), f64::from(lo), f64::from(hi))
        .chain_on_focus_change({ let key = key.clone(); move |s: &mut S, focused, tx| {
            tx.instant();
            let ix = s.ix_mut();
            if focused { ix.focused = Some(key.clone()) } else if ix.focused.as_deref() == Some(&key) { ix.focused = None }
            if !focused && ix.pressed.as_deref() == Some(&key) { ix.pressed = None }
        }});
    if !enabled { return el().min_w(MIN_WIDTH).child(focus).child(root.child(thumb)); }

    let (key_change, key_finished) = (on_change.clone(), on_finished.clone());
    let focus = focus.focusable(true).no_focus_ring()
        .on_key(move |s: &mut S, k, tx| {
            let Some(next) = key_value(&k.key, value, range, steps) else { return false };
            tx.instant();
            key_change(s, next);
            true
        })
        .on_key_up(move |s: &mut S, k, tx| {
            if key_value(&k.key, value, range, steps).is_none() { return false }
            tx.instant();
            key_finished(s);
            true
        });
    // A press leaves focus where it was, as a press on a Compose slider does.
    let pointer = root.child(thumb).preserve_focus_on_press(true)
        // The pointer: a click sets the value where it went down, when it comes up; a drag follows
        // the pointer and shows the thumb pressed. Either ends on the nearest step, finishes, and
        // focuses the slider. `d.data` holds the drag's direction once it has passed the slop, and
        // 0 before that: the thumb then stays the slop behind the pointer, as Compose's
        // `draggable` leaves it.
        .on_drag(move |s: &mut S, d, tx| {
            super::interaction::note_press(s, d.phase);
            tx.instant();
            let width = d.w;
            match d.phase {
                rune::Phase::Down => d.data = 0.0,
                rune::Phase::Move => {
                    let moved = d.x - d.start_x;
                    if d.data == 0.0 {
                        if moved == 0.0 || moved.abs() < MOUSE_SLOP { return }
                        d.data = moved.signum();
                    }
                    s.ix_mut().pressed = Some(key.clone());
                    let next = value_at(d.x - MOUSE_SLOP * d.data, width, thumb_w, range);
                    // The thumb follows the pointer, so in Jewel it stays hovered while it is
                    // dragged. Rune 3c430c61 lights no hover while the drag holds the pointer (its
                    // #4150), and the drag is on the thumb's parent: the slider says it here, and
                    // Rune's own hover takes over again when the pointer comes up.
                    let x0 = (width - thumb_w) * fraction(next, range);
                    let over = (x0..=x0 + thumb_w).contains(&d.x) && (bw..=bw + thumb_h).contains(&d.y);
                    let ix = s.ix_mut();
                    if over { ix.hovered = Some(key.clone()) } else if ix.hovered.as_deref() == Some(&key) { ix.hovered = None }
                    on_change(s, next);
                }
                rune::Phase::Up => {
                    if s.ix().pressed.as_deref() == Some(&key) { s.ix_mut().pressed = None }
                    if d.data != 0.0 && s.ix().hovered.as_deref() == Some(&key) { s.ix_mut().hovered = None }
                    // Jewel's `gestureEndAction` focuses the slider after a tap and when a drag
                    // stops, a cancelled drag too, but not after a cancelled tap.
                    if !d.cancelled() || d.data != 0.0 { tx.focus(key.as_str(), false) }
                    if d.cancelled() { return }
                    let x = if d.data != 0.0 { d.x - MOUSE_SLOP * d.data } else { d.start_x };
                    on_change(s, snapped(x, width, thumb_w, range, steps));
                    on_finished(s);
                }
            }
        });
    // The focus element first, so that the track and the thumb lie over it.
    el().min_w(MIN_WIDTH).child(focus).child(pointer)
}

/// A line from `x0` to `x1` at `y`, `half` of its stroke on each side, with round caps, as
/// Compose's `drawLine` with `StrokeCap.Round` draws it, whichever way it runs.
fn line(x0: f32, x1: f32, y: f32, half: f32, color: rune::Color) -> El {
    let (a, b) = (x0.min(x1) - half, x0.max(x1) + half);
    el().absolute(a, y - half).w(b - a).h(half * 2.0).radius(half).fill(color)
}

/// Jewel's `stepsToTickFractions`: the ends and each step between them, or none without steps.
fn ticks(steps: u32) -> Vec<f32> {
    if steps == 0 { vec![] } else { (0..steps + 2).map(|i| i as f32 / (steps + 1) as f32).collect() }
}

/// Jewel's `calcFraction`: where `value` sits in `range`, from 0 to 1.
fn fraction(value: f32, (a, b): (f32, f32)) -> f32 {
    (if b - a == 0.0 { 0.0 } else { (value.clamp(a.min(b), a.max(b)) - a) / (b - a) }).clamp(0.0, 1.0)
}

fn lerp(a: f32, b: f32, f: f32) -> f32 { (1.0 - f) * a + f * b }

/// The value under the pointer at `x`, from the slider's left edge: Jewel maps the thumb's middle
/// from one thumb width in from each end to the range.
fn value_at(x: f32, width: f32, thumb_w: f32, range: (f32, f32)) -> f32 {
    let (min_px, max_px) = ((width - thumb_w).max(0.0).min(thumb_w), (width - thumb_w).max(0.0));
    lerp(range.0, range.1, fraction(x.clamp(min_px, max_px), (min_px, max_px)))
}

/// [`value_at`], then on a slider with steps the nearest step, as Jewel's `snapValueToTick` picks it
/// from the pointer's place before clamping.
fn snapped(x: f32, width: f32, thumb_w: f32, range: (f32, f32), steps: u32) -> f32 {
    let ticks = ticks(steps);
    if ticks.is_empty() { return value_at(x, width, thumb_w, range) }
    let (min_px, max_px) = ((width - thumb_w).max(0.0).min(thumb_w), (width - thumb_w).max(0.0));
    let nearest = ticks.iter().copied().fold(None::<(f32, f32)>, |best, t| {
        let d = (lerp(min_px, max_px, t) - x).abs();
        if best.is_none_or(|(bd, _)| d < bd) { Some((d, t)) } else { best }
    });
    value_at(lerp(min_px, max_px, nearest.map_or(0.0, |(_, t)| t)), width, thumb_w, range)
}

/// The value a key moves the slider to, or `None` for a key the slider does not take. Jewel's
/// `slideOnKeyEvents`: a step is the range over the steps, or 1 % of it without steps; a page is a
/// tenth of the steps, from 1 to 10 of them.
fn key_value(key: &Key, value: f32, (a, b): (f32, f32), steps: u32) -> Option<f32> {
    let actual = if steps > 0 { steps + 1 } else { 100 };
    let delta = (b - a).abs() / actual as f32;
    let page = (actual / 10).clamp(1, 10) as f32;
    let clamp = |v: f32| v.clamp(a, b);
    Some(match key {
        Key::Up | Key::Right => clamp(value + delta),
        Key::Down | Key::Left => clamp(value - delta),
        Key::Home => a,
        Key::End => b,
        Key::PageUp => clamp(value - page * delta),
        Key::PageDown => clamp(value + page * delta),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, KeyEvent, Mods, Runtime, col};

    /// A continuous slider and one with three steps, counting finished changes; `enabled` turns
    /// both off.
    struct S { ix: Ix, value: f32, steps: f32, finished: u32, enabled: bool }
    impl Default for S { fn default() -> Self { S { ix: Ix::default(), value: 0.5, steps: 0.25, finished: 0, enabled: true } } }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let t = Theme::light();
        col().padding(12.0).gap(8.0)
            .child(slider(s, &t, "sl", "Value", s.value, (0.0, 1.0), 0, s.enabled, |s, v| s.value = v, |s| s.finished += 1).w(200.0))
            .child(slider(s, &t, "steps", "Steps", s.steps, (0.0, 1.0), 3, s.enabled, |s, v| s.steps = v, |s| s.finished += 1).w(200.0))
    }
    fn runtime() -> Runtime<S> {
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }
    fn key(k: Key) -> KeyEvent { KeyEvent { key: k, mods: Mods::default() } }
    fn step(rt: &mut Runtime<S>, f: impl FnOnce(&mut Runtime<S>)) { f(rt); rt.frame(1.0 / 60.0); }
    fn tap(rt: &mut Runtime<S>, k: Key) { step(rt, |rt| rt.key(key(k.clone()))); step(rt, |rt| { rt.key_up(key(k)); }); }
    /// Window x of `value` on a slider at x 12 that is 200 wide: its thumb's middle runs from 14 to
    /// 186 within it.
    fn x_of(value: f32) -> f32 { 12.0 + 14.0 + 172.0 * value }

    #[derive(Default)]
    struct Rows { ix: Ix, values: [f32; 3], finished: [u32; 3] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const ROWS: [&str; 3] = ["vol_0", "vol_1", "vol_2"];

    /// A theme can give each corner of the thumb a radius of its own (#21).
    #[test]
    fn the_thumb_has_the_themes_four_corners() {
        fn square_corner(s: &S, _: &mut Cx<S>) -> El {
            let mut t = Theme::light();
            t.slider.thumb_shape.bottom_end = crate::ruwel::theme::CornerSize::Dp(0.0);
            col().padding(12.0).items_start().child(el().key("box").child(slider(s, &t, "sl", "Value", 0.5, (0.0, 1.0), 0, true, |_, _| {}, |_| {}).w(200.0)))
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), square_corner, (240.0, 120.0), Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (w, _, px) = rt.capture_subtree_pixels("box").unwrap().to_rgba().unwrap();
        // The thumb is 14 points wide and high, at x 93 and y 1.
        let at = |x: f32, y: f32| { let i = ((y * 2.0) as usize * w as usize + (x * 2.0) as usize) * 4; [px[i], px[i + 1], px[i + 2], px[i + 3]] };
        let fill = at(100.0, 8.0);
        let filled = [(93.0, 1.0), (106.5, 1.0), (106.5, 14.5), (93.0, 14.5)].map(|(x, y)| at(x, y) == fill);
        assert_ne!(fill, at(100.0, 0.0), "the thumb is there");
        assert_eq!(filled, [false, false, true, false], "only the bottom end corner is square");
    }

    /// Sliders built from rows, each callback capturing its row's index (#442): the arrows change
    /// and finish the focused row's value only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(12.0).gap(8.0);
            for (i, key) in ROWS.iter().enumerate() {
                c = c.child(slider(s, &t, *key, *key, s.values[i], (0.0, 1.0), 4, true,
                    move |s: &mut Rows, v| s.values[i] = v, move |s: &mut Rows| s.finished[i] += 1).w(200.0));
            }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (240.0, 160.0), Env::new(false, 2.0));
        rt.frame(0.0);
        for _ in 0..2 { rt.key(key(Key::Tab)); rt.frame(1.0 / 60.0); }
        rt.key(key(Key::Right));
        rt.frame(1.0 / 60.0);
        rt.key_up(key(Key::Right));
        rt.frame(1.0 / 60.0);
        assert_eq!((rt.state.values, rt.state.finished), ([0.0, 0.2, 0.0], [0, 1, 0]), "4 steps inside the range: one step is 0.2");
    }

    /// Jewel centres the track on the thumb's height. Int UI's thumb is as wide as it is high, so
    /// only another style shows it.
    #[test]
    fn the_track_runs_through_the_middle_of_a_tall_thumb() {
        fn tall(s: &S, _: &mut Cx<S>) -> El {
            let mut t = Theme::light();
            t.slider.metrics.thumb_size.height = 30.0;
            col().padding(12.0).child(slider(s, &t, "sl", "Value", s.value, (0.0, 1.0), 0, true, |s, v| s.value = v, |_| {}).w(200.0))
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), tall, (240.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        let [_, y, _, h] = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sl_fill")).expect("the filled track").rect;
        let border = Theme::light().slider.metrics.thumb_border_width;
        assert_eq!(y + h / 2.0, 12.0 + border + 15.0);
    }

    #[test]
    fn steps_and_pages_follow_jewel() {
        assert_eq!(ticks(0), Vec::<f32>::new());
        assert_eq!(ticks(3), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        // Without steps a key moves 1 %, and a page 1 % too (100 / 10 steps, at most 10).
        assert_eq!(key_value(&Key::Right, 0.5, (0.0, 1.0), 0), Some(0.5 + 0.01));
        assert_eq!(key_value(&Key::PageDown, 0.5, (0.0, 1.0), 0), Some(0.5 + 10.0 * 0.01));
        // With three steps a key moves a quarter, and a page a quarter too.
        assert_eq!(key_value(&Key::Up, 0.25, (0.0, 1.0), 3), Some(0.5));
        assert_eq!(key_value(&Key::PageUp, 0.25, (0.0, 1.0), 3), Some(0.0));
        assert_eq!(key_value(&Key::End, 0.25, (0.0, 1.0), 3), Some(1.0));
        assert_eq!(key_value(&Key::Left, 0.0, (0.0, 1.0), 3), Some(0.0), "clamped at the start");
        assert_eq!(key_value(&Key::Enter, 0.5, (0.0, 1.0), 3), None);
        // A drag that ends past the middle between two steps goes to the nearer one.
        assert_eq!(snapped(14.0 + 172.0 * 0.6, 200.0, 14.0, (0.0, 1.0), 3), 0.5);
        assert_eq!(snapped(14.0 + 172.0 * 0.66, 200.0, 14.0, (0.0, 1.0), 3), 0.75);
        assert_eq!(snapped(400.0, 200.0, 14.0, (0.0, 1.0), 3), 1.0, "past the end");
    }

    /// As Compose's slider, a press leaves focus where it was, and the end of the drag or the click
    /// focuses the slider (#141).
    #[test]
    fn the_slider_takes_focus_when_the_gesture_ends() {
        let mut rt = runtime();
        // The second slider has focus; the drag is on the first, 24 points tall at y 12.
        tap(&mut rt, Key::Tab);
        tap(&mut rt, Key::Tab);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("steps"));
        let y = 12.0 + 8.0;
        step(&mut rt, |rt| { rt.pointer_move(x_of(0.5), y); rt.pointer_down(x_of(0.5), y); });
        assert_eq!(rt.state.ix.focused.as_deref(), Some("steps"), "the press leaves focus where it was");
        step(&mut rt, |rt| rt.pointer_move(x_of(0.7), y));
        assert_eq!((rt.state.ix.focused.as_deref(), rt.state.ix.pressed.as_deref()), (Some("steps"), Some("sl")), "nor does the drag move it");
        step(&mut rt, |rt| rt.pointer_up(x_of(0.7), y));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sl"), "the end of the drag focuses the slider");
        // A click on the other slider focuses it when the pointer comes up.
        let y2 = y + rt.elements().into_iter().find(|e| e.key.as_deref() == Some("steps")).expect("steps").rect[1] - 12.0;
        step(&mut rt, |rt| { rt.pointer_move(x_of(0.25), y2); rt.pointer_down(x_of(0.25), y2); });
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sl"));
        step(&mut rt, |rt| rt.pointer_up(x_of(0.25), y2));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert_eq!((rt.state.ix.focused.as_deref(), rt.state.steps), (Some("steps"), 0.25));
    }

    /// The keys act on the way down, and so does each repeat; the change finishes once, when the
    /// key comes up. Space and Enter do nothing.
    #[test]
    fn a_held_arrow_moves_on_every_repeat_and_finishes_once() {
        let mut rt = runtime();
        step(&mut rt, |rt| rt.key(key(Key::Tab)));
        step(&mut rt, |rt| rt.key(key(Key::Right)));
        assert_eq!((rt.state.value, rt.state.finished), (0.51, 0), "the key down moves a step");
        for _ in 0..3 { step(&mut rt, |rt| rt.repeat_key(key(Key::Right))); }
        assert!((rt.state.value - 0.54).abs() < 1e-6, "each repeat moves a step: {}", rt.state.value);
        step(&mut rt, |rt| { rt.key_up(key(Key::Right)); });
        assert_eq!(rt.state.finished, 1, "the release finishes once");
        let value = rt.state.value;
        tap(&mut rt, Key::Text(" ".into()));
        tap(&mut rt, Key::Enter);
        assert_eq!((rt.state.value, rt.state.finished), (value, 1), "Space and Enter do nothing");
        tap(&mut rt, Key::Home);
        tap(&mut rt, Key::End);
        assert_eq!((rt.state.value, rt.state.finished), (1.0, 3));
    }

    /// A slider disabled while an arrow is held takes no more of it: the repeats and the release
    /// change nothing, and it shows no press or focus when it is enabled again.
    #[test]
    fn a_slider_disabled_during_a_held_arrow_takes_no_more_of_it() {
        let mut rt = runtime();
        step(&mut rt, |rt| rt.key(key(Key::Tab)));
        step(&mut rt, |rt| rt.key(key(Key::Right)));
        step(&mut rt, |rt| rt.update(|s, _| s.enabled = false));
        step(&mut rt, |rt| rt.repeat_key(key(Key::Right)));
        step(&mut rt, |rt| { rt.key_up(key(Key::Right)); });
        assert_eq!((rt.state.value, rt.state.finished), (0.51, 0));
        step(&mut rt, |rt| rt.update(|s, _| s.enabled = true));
        let st = rt.state.ix.state("sl", true);
        assert_eq!((st.pressed, st.focused), (false, false));
    }

    /// The thumb stays hovered while it is dragged, as Jewel's does, though Rune lights no hover
    /// while a drag holds the pointer; after the drag, Rune's hover says it again.
    #[test]
    fn a_dragged_thumb_stays_hovered() {
        let mut rt = runtime();
        let y = rt.find("sl").unwrap().1;
        step(&mut rt, |rt| { rt.pointer_move(x_of(0.5), y); rt.pointer_down(x_of(0.5), y); });
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("sl"), "the pointer is on the thumb");
        step(&mut rt, |rt| rt.pointer_move(x_of(0.7), y));
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("sl"), "the thumb follows the pointer");
        step(&mut rt, |rt| rt.pointer_move(x_of(0.7), y + 60.0));
        assert_eq!(rt.state.ix.hovered.as_deref(), None, "the pointer has left the thumb");
        step(&mut rt, |rt| rt.pointer_move(x_of(0.8), y));
        step(&mut rt, |rt| rt.pointer_up(x_of(0.8), y));
        step(&mut rt, |rt| rt.pointer_move(x_of(0.8) - MOUSE_SLOP, y));
        assert_eq!((rt.state.ix.pressed.as_deref(), rt.state.ix.hovered.as_deref()), (None, Some("sl")), "Rune's hover after the drag");
    }

    /// A click sets the value under the pointer when the pointer comes up, and finishes once. A
    /// drag follows the pointer, a slop behind it, to the end past it; a drag on the slider with
    /// steps ends on the nearer step.
    #[test]
    fn a_click_sets_the_value_on_release_and_a_drag_snaps_to_a_step() {
        let mut rt = runtime();
        let y = rt.find("sl").unwrap().1;
        step(&mut rt, |rt| { rt.pointer_move(x_of(0.2), y); rt.pointer_down(x_of(0.2), y); });
        assert_eq!(rt.state.value, 0.5, "the press does not move the thumb");
        step(&mut rt, |rt| rt.pointer_up(x_of(0.2), y));
        assert!((rt.state.value - 0.2).abs() < 1e-5 && rt.state.finished == 1, "{} {}", rt.state.value, rt.state.finished);
        step(&mut rt, |rt| rt.pointer_down(x_of(0.2), y));
        step(&mut rt, |rt| rt.pointer_move(x_of(0.2) + 0.1, y));
        assert!((rt.state.value - 0.2).abs() < 1e-5, "inside the slop nothing moves");
        step(&mut rt, |rt| rt.pointer_move(x_of(0.7), y));
        assert!((rt.state.value - (0.7 - MOUSE_SLOP / 172.0)).abs() < 1e-4 && rt.state.ix.pressed.as_deref() == Some("sl"), "{}", rt.state.value);
        step(&mut rt, |rt| rt.pointer_move(400.0, y));
        step(&mut rt, |rt| rt.pointer_up(400.0, y));
        assert_eq!((rt.state.value, rt.state.finished, rt.state.ix.pressed.as_deref()), (1.0, 2, None));

        let y = rt.find("steps").unwrap().1;
        step(&mut rt, |rt| rt.pointer_down(x_of(0.25), y));
        step(&mut rt, |rt| rt.pointer_move(x_of(0.6), y));
        step(&mut rt, |rt| rt.pointer_up(x_of(0.6), y));
        assert_eq!((rt.state.steps, rt.state.finished), (0.5, 3));
    }

    #[test]
    fn the_accessibility_tree_exposes_only_slider_nodes_named_by_their_labels() {
        fn collect(node: &serde_json::Value, out: &mut Vec<(String, Option<String>, Option<String>)>) {
            // Rune's window always holds a status node without a key, which speaks `Tx::announce`.
            let key = node.get("key").and_then(|v| v.as_str());
            if let Some(role) = node.get("role").and_then(|v| v.as_str())
                && role != "window"
                && !(role == "status" && key.is_none())
            {
                let name = node.get("name").and_then(|v| v.as_str()).map(str::to_owned);
                out.push((role.to_owned(), key.map(str::to_owned), name));
            }
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for c in children { collect(c, out); }
            }
        }
        let mut rt = runtime();
        for enabled in [true, false] {
            step(&mut rt, |rt| rt.update(|s, _| s.enabled = enabled));
            let mut nodes = Vec::new();
            collect(&rt.accessibility_value(), &mut nodes);
            assert_eq!(
                nodes,
                // The label reaches the node with the role, not the hidden element around it (#562).
                vec![("slider".into(), Some("sl".into()), Some("Value".into())), ("slider".into(), Some("steps".into()), Some("Steps".into()))],
                "enabled={enabled}: {nodes:?}"
            );
        }
    }
}
