//! Split layouts (Jewel's `SplitLayout.kt`, styled by `theme.divider`): two panes side by side or
//! one above the other, with a divider between them that the pointer drags.
//!
//! As Jewel's `SplitLayoutImpl`:
//!
//! - The divider is the theme's divider line, 1 point thick. The panes share the rest: the first
//!   takes the split fraction of it, in whole device pixels, and the second the remainder.
//! - A pane is never smaller than its minimum when there is room for both minimums. When there is
//!   not, the space is shared in the ratio of the minimums.
//! - An invisible handle 8 points wide is centred on the divider. Dragging it moves the divider with
//!   the pointer, past Compose's mouse slop of 0.125 points, and stops at either minimum. The pointer
//!   shows the resize cursor over the handle.
//!
//! Where Ruwel differs: a split without minimums can be dragged. Jewel's cannot, because its drag
//! adds the two `Dp.Unspecified` minimums as pixels, which is NaN (docs/JEWEL_FINDINGS.md).
//!
//! Ruwel adds the keyboard, as the WAI-ARIA window splitter pattern does; Jewel's handle takes no
//! focus. Tab reaches the divider, which draws the focus outline when the keyboard focused it; the
//! pointer's presses land on the handle over it and leave focus where it was, as in Jewel. The
//! arrows along the split (Left and Right across, Up and Down down) move the divider 8 points, and
//! Page Up and Page Down 80, toward the start and the end; Home and End move it to the first and
//! the second pane's minimum. The arrows across the split do nothing. The divider is a separator in
//! the accessibility tree, labelled `SplitKeys::label`, whose value is the first pane's share in
//! percent, between the shares the minimums allow; increment and decrement move it a step.
//!
//! The split fraction lives in the app's state, as Jewel's `SplitLayoutState` does: the layout reads
//! it and calls `on_change` with a new one while the handle is dragged. As Jewel's layout writes the
//! fraction its minimums settle on back to the state, Ruwel's calls `on_change` with it after the
//! first layout, after each resize and on each drag, so a pane a minimum widened stays that share of
//! a split that then grows. A fraction the app sets itself is adjusted at the next resize or drag.
use super::{HasIx, Theme};
use rune::{Cursor, Cx, El, Phase, col, el, row};

/// Compose's mouse drag slop: `touchSlop * mouseToTouchSlopRatio`, 0.125 dp.
const MOUSE_SLOP: f32 = 0.125;
/// Jewel's default `draggableWidth`.
pub const DRAGGABLE_WIDTH: f32 = 8.0;

/// The keys of a split layout's parts: `container` is the whole, and `handle` the divider, which
/// Tab reaches and the arrows move. `label` names it for assistive technology, for example
/// "Resize the file list". It is a text of any type that becomes a [`Label`](super::Label), such as one that
/// the app translates.
#[derive(Clone, Copy, Debug)]
pub struct SplitKeys<L = &'static str> { pub container: &'static str, pub handle: &'static str, pub label: L }

/// How far one arrow key moves the divider, in points. Page Up and Page Down move it ten times as far.
pub const KEY_STEP: f32 = 8.0;

/// A split layout's panes and how small each may get, in points (`None` is Jewel's
/// `Dp.Unspecified`: no minimum).
pub struct Panes { pub first: El, pub second: El, pub first_min: Option<f32>, pub second_min: Option<f32> }

/// Jewel's `HorizontalSplitLayout`: `panes.first` on the left and `panes.second` on the right, the
/// first taking `fraction` of the width. Size the returned element.
#[track_caller]
pub fn horizontal_split_layout<S: HasIx>(cx: &Cx<S>, t: &Theme, scale: f32, keys: SplitKeys<impl Into<super::Label>>, fraction: f32,
                                         on_change: impl Fn(&mut S, f32) + Clone + 'static, panes: Panes) -> El {
    split(cx, t, scale, keys, fraction, on_change, panes, true)
}

/// Jewel's `VerticalSplitLayout`: `panes.first` above and `panes.second` below.
#[track_caller]
pub fn vertical_split_layout<S: HasIx>(cx: &Cx<S>, t: &Theme, scale: f32, keys: SplitKeys<impl Into<super::Label>>, fraction: f32,
                                       on_change: impl Fn(&mut S, f32) + Clone + 'static, panes: Panes) -> El {
    split(cx, t, scale, keys, fraction, on_change, panes, false)
}

/// Where the divider sits: the first pane's size in device pixels, and the split fraction that
/// size means, as Jewel's layout writes it back to `SplitLayoutState.dividerPosition`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split { pub first_px: i32, pub second_px: i32, pub fraction: f32 }

/// Jewel's `doLayout` along an axis `size_px` long with a divider `divider_px` thick: the first
/// pane takes `fraction` of the rest, then the minimums (in pixels) adjust it.
pub fn split_sizes(size_px: i32, divider_px: i32, fraction: f32, first_min_px: i32, second_min_px: i32) -> Split {
    let avail = (size_px - divider_px).max(1);
    let first = (avail as f32 * fraction.clamp(0.0, 1.0)).round() as i32;
    let (first, second) = adjusted_sizes(avail, first, avail - first, first_min_px, second_min_px);
    Split { first_px: first, second_px: second, fraction: first as f32 / avail as f32 }
}

/// Jewel's `calculateAdjustedSizes`.
fn adjusted_sizes(avail: i32, first: i32, second: i32, min1: i32, min2: i32) -> (i32, i32) {
    let total = min1 + min2;
    if avail <= total {
        let first = (avail as f32 * (min1 as f32 / total as f32)).round() as i32;
        return (first, avail - first);
    }
    let (mut first, mut second) = (first, second);
    if first < min1 { first = min1; second = avail - first; }
    if second < min2 { second = min2; first = avail - second; }
    first = first.clamp(min1, avail - min2);
    second = second.clamp(min2, avail - first);
    (first, second)
}

/// The range the handle reports to assistive technology, in pixels of the first pane: the
/// places the minimums leave it. When they do not fit, `split_sizes` shares the space and the
/// handle cannot move, so the range is the place it settled at.
fn handle_range(avail: i32, first_px: i32, min1: i32, min2: i32) -> (i32, i32) {
    if min1 + min2 >= avail { (first_px, first_px) } else { (min1, avail - min2) }
}

/// Jewel's drag: the divider at `fraction` of the whole `size_px` moves by `delta_px`, and stops
/// at either minimum. The new fraction is of the whole size, as Jewel's `draggableState` writes it.
pub fn dragged(size_px: i32, fraction: f32, delta_px: f32, first_min_px: f32, second_min_px: f32) -> Option<f32> {
    let size = size_px as f32;
    if first_min_px + second_min_px > size { return None; }
    let position = (size * fraction + delta_px).clamp(first_min_px, size - second_min_px);
    Some(position / size)
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn split<S: HasIx>(cx: &Cx<S>, t: &Theme, scale: f32, keys: SplitKeys<impl Into<super::Label>>, fraction: f32, on_change: impl Fn(&mut S, f32) + Clone + 'static,
                   panes: Panes, horizontal: bool) -> El {
    let px = |pt: f32| (pt * scale).round() as i32;
    let thickness = t.divider.metrics.thickness;
    let thickness_px = px(thickness);
    let (min1, min2) = (panes.first_min.map_or(0, px), panes.second_min.map_or(0, px));
    let settle = on_change.clone();
    let outer = if horizontal { row() } else { col() }.key(keys.container).min_w(0.0).min_h(0.0)
        // Jewel's `doLayout` writes the fraction back to its state on every layout.
        .on_layout(move |st: &mut S, r| {
            let len = ((if horizontal { r[2] } else { r[3] }) * scale).round() as i32;
            let settled = split_sizes(len, thickness_px, fraction, min1, min2).fraction;
            if settled != fraction { settle(st, settled) }
        });
    // Jewel lays out nothing until it knows its size.
    let Some(size) = cx.layout_size(keys.container) else { return outer };
    let size_px = px(if horizontal { size[0] } else { size[1] });
    let s = split_sizes(size_px, thickness_px, fraction, min1, min2);
    let (first, second) = (s.first_px as f32 / scale, s.second_px as f32 / scale);
    let handle_px = px(DRAGGABLE_WIDTH);
    let handle_at = (s.first_px - handle_px / 2) as f32 / scale;
    let (min1_px, min2_px) = (panes.first_min.unwrap_or(0.0) * scale, panes.second_min.unwrap_or(0.0) * scale);
    let base = s.fraction;
    // Moves the divider by `delta_px` from where it is, and stops at either minimum.
    let step = move |st: &mut S, delta_px: f32| {
        if let Some(f) = dragged(size_px, base, delta_px, min1_px, min2_px) {
            on_change(st, split_sizes(size_px, thickness_px, f, min1, min2).fraction)
        }
    };
    let avail_px = (size_px - px(thickness)).max(1);
    let avail = avail_px as f64;
    let percent = |p: f64| p / avail * 100.0;
    let (range_min, range_max) = handle_range(avail_px, s.first_px, min1, min2);
    // `data` holds the pointer travel already applied, past the slop.
    let (drag_step, key_step, a11y_step) = (step.clone(), step.clone(), step);
    let drag = move |st: &mut S, d: &mut rune::Drag, tx: &mut rune::Tx| {
        super::interaction::note_press(st, d.phase);
        tx.instant();
        let travel = if horizontal { d.dx } else { d.dy };
        if d.phase == Phase::Down { d.data = 0.0; return; }
        let past = if travel.abs() > MOUSE_SLOP { travel - MOUSE_SLOP * travel.signum() } else { 0.0 };
        let delta = past - d.data;
        d.data = past;
        if delta == 0.0 { return; }
        drag_step(st, delta * scale);
    };
    // The pointer drags the invisible handle, which takes no focus, as Jewel's does.
    let handle = el().a11y_hidden()
        .cursor(if horizontal { Cursor::ResizeColumn } else { Cursor::ResizeRow })
        .on_drag(drag.clone());
    // The keyboard and assistive technology use the divider line: a separator that Tab reaches.
    // It takes the drag too, which makes it a splitter for assistive technology; the handle over
    // it gets the pointer's presses first.
    let line = el().key(keys.handle).role("separator").label(keys.label.into()).fill(t.divider.color)
        .range_value(percent(s.first_px as f64), percent(range_min as f64), percent(range_max as f64))
        .range_step(percent((KEY_STEP * scale) as f64))
        .focusable(true)
        .focus_ring(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused)
        .on_drag(drag)
        // The keys along the split. Rune's own step keys would send Down toward the start.
        .on_key(move |st: &mut S, k, tx| {
            let Some(steps) = key_steps(&k.key, horizontal) else { return false };
            tx.instant();
            if steps != 0.0 { key_step(st, steps * KEY_STEP * scale) }
            true
        })
        // Assistive technology's increment and decrement.
        .on_step(move |st: &mut S, n, tx| { tx.instant(); a11y_step(st, n as f32 * KEY_STEP * scale) });
    if horizontal {
        outer
            .child(col().w(first).h_full().min_w(0.0).child(panes.first))
            .child(line.w(thickness).h_full())
            .child(col().w(second).h_full().min_w(0.0).child(panes.second))
            .child(handle.pin(Some(handle_at), Some(0.0), None, Some(0.0)).w(DRAGGABLE_WIDTH))
    } else {
        outer
            .child(col().h(first).w_full().min_h(0.0).child(panes.first))
            .child(line.h(thickness).w_full())
            .child(col().h(second).w_full().min_h(0.0).child(panes.second))
            .child(handle.pin(Some(0.0), Some(handle_at), Some(0.0), None).h(DRAGGABLE_WIDTH))
    }
}

/// How many key steps `key` moves the divider of a split across (`horizontal`) or down: the arrows
/// along the split one, Page Up and Page Down ten, Home and End to the ends. The arrows across the
/// split are taken and move nothing, so Rune's slider keys never see them.
fn key_steps(key: &rune::Key, horizontal: bool) -> Option<f32> {
    use rune::Key;
    Some(match key {
        Key::Left if horizontal => -1.0,
        Key::Right if horizontal => 1.0,
        Key::Up if !horizontal => -1.0,
        Key::Down if !horizontal => 1.0,
        Key::Left | Key::Right | Key::Up | Key::Down => 0.0,
        Key::PageUp => -10.0,
        Key::PageDown => 10.0,
        // Far enough to reach either minimum from anywhere.
        Key::Home => -1e6,
        Key::End => 1e6,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Split layouts built from rows, each reporting its fraction through a closure that captures the
    /// row's index (#442): a key on a row's divider moves its own row's fraction only.
    #[test]
    fn on_change_captures_its_row() {
        struct Rows { ix: crate::ruwel::Ix, fractions: [f32; 2] }
        impl HasIx for Rows {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        const KEYS: [SplitKeys; 2] = [
            SplitKeys { container: "split_0", handle: "handle_0", label: "First" },
            SplitKeys { container: "split_1", handle: "handle_1", label: "Second" },
        ];
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut root = col().gap(8.0);
            for (r, keys) in KEYS.into_iter().enumerate() {
                let panes = Panes { first: el(), second: el(), first_min: None, second_min: None };
                root = root.child(horizontal_split_layout(cx, &t, 2.0, keys, s.fractions[r], move |s: &mut Rows, f| s.fractions[r] = f, panes).w(300.0).h(60.0));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows { ix: Default::default(), fractions: [0.5; 2] }, rows_view, (320.0, 160.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let before = rt.state.fractions;
        for i in 0..2 { rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() }); rt.frame(0.2 + f64::from(i) / 10.0); }
        rt.key(rune::KeyEvent { key: rune::Key::Right, mods: rune::Mods::default() });
        for i in 0..6 { rt.frame(0.5 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.fractions[0], before[0], "row zero's divider stays");
        assert!(rt.state.fractions[1] > before[1], "row one's divider moved: {:?} from {:?}", rt.state.fractions, before);
    }

    #[test]
    fn the_first_pane_takes_its_fraction_of_the_rest_in_pixels() {
        // 416 pt at 2x, a 2 px divider: 830 px to share.
        assert_eq!(split_sizes(832, 2, 0.5, 0, 0), Split { first_px: 415, second_px: 415, fraction: 0.5 });
        assert_eq!(split_sizes(832, 2, 0.3, 0, 0).first_px, 249);
    }

    #[test]
    fn minimums_hold_and_share_the_space_when_it_runs_short() {
        assert_eq!(split_sizes(832, 2, 0.05, 160, 240).first_px, 160);
        assert_eq!(split_sizes(832, 2, 0.95, 160, 240).second_px, 240);
        // 300 px for minimums of 160 and 240: shared 2 to 3.
        assert_eq!(split_sizes(302, 2, 0.5, 160, 240), Split { first_px: 120, second_px: 180, fraction: 0.4 });
    }

    #[test]
    fn the_handle_range_is_the_space_the_minimums_leave() {
        assert_eq!(handle_range(830, 400, 160, 240), (160, 590));
        // 300 px for minimums of 160 and 240: the handle cannot move, so its range is its place.
        assert_eq!(handle_range(300, 120, 160, 240), (120, 120));
        // Minimums that just fit leave one place too.
        assert_eq!(handle_range(400, 160, 160, 240), (160, 160));
    }

    #[test]
    fn a_drag_moves_the_divider_of_the_whole_size_and_stops_at_a_minimum() {
        assert_eq!(dragged(800, 0.5, 80.0, 0.0, 0.0), Some(0.6));
        assert_eq!(dragged(800, 0.5, 600.0, 0.0, 240.0), Some(0.7));
        assert_eq!(dragged(300, 0.5, 10.0, 160.0, 240.0), None);
    }

    /// A minimum that widens a pane changes the fraction, so the pane keeps its share as the split
    /// grows: 0.1 of a 400 px split with an 80 px minimum is 80 px, and 160 px at 800.
    #[test]
    fn a_settled_fraction_keeps_the_widened_pane_its_share_when_the_split_grows() {
        let settled = split_sizes(401, 1, 0.1, 80, 0);
        assert_eq!(settled, Split { first_px: 80, second_px: 320, fraction: 0.2 });
        assert_eq!(split_sizes(801, 1, settled.fraction, 80, 0).first_px, 160);
        assert_eq!(split_sizes(801, 1, 0.1, 80, 0).first_px, 80);
    }

    /// Jewel's divider does not move without minimums (docs/JEWEL_FINDINGS.md); Ruwel's does.
    #[test]
    fn a_split_without_minimums_drags() {
        assert_eq!(dragged(800, 0.5, 120.0, 0.0, 0.0), Some(0.65));
    }
}
