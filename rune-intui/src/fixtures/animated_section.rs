//! Animated section: a checkbox that opens a section of the app's own (#617), the same layout and
//! keys as the Jewel oracle's `AnimatedSectionFixture.kt`. "Show advanced settings" opens a section
//! with one checkbox, over an "Apply" button that the section pushes down. The checkbox draws its new
//! state in the first frame after the press, as every Ruwel control does, while the column marked
//! `El::keeps_motion` (#443) moves the section and the button on Rune's springs. Jewel's section is
//! Compose's `AnimatedVisibility` on a tween, so the frames in between differ and are recorded in
//! `parity/allowed/animated_section.json`; the settled frames and the checkbox's own match.
//! The fixture is timed, so a snap shows the motion at a fixed time on both sides.
//! Scenarios: `scenarios/animated_section/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, checkbox};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub open: bool, pub logs: bool, pub applies: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: false, logs: false, applies: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    // The section and the button it pushes are in the `keeps_motion` column; the checkbox that
    // opens it is outside, so it lands at once.
    let area = col().gap(8.0).items_start().keeps_motion()
        .children(s.open.then(|| col().key("as_section").pl(24.0)
            .child(row().child(checkbox(s, t, &s.icons, scale, "as_logs", "Write verbose logs", s.logs, true, |s: &mut State| s.logs = !s.logs)))))
        .child(button(s, t, "as_apply", "Apply", ButtonKind::Outlined, true, |s: &mut State| s.applies += 1));
    // As in the checkboxes fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().child(checkbox(s, t, &s.icons, scale, "as_toggle", "Show advanced settings", s.open, true, |s: &mut State| s.open = !s.open)))
        .child(area)
}

impl Spec for State {
    const NAME: &'static str = "animated_section";
    const SIZE: (f32, f32) = (240.0, 120.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("open".into(), self.open.into());
        into.insert("logs".into(), self.logs.into());
        into.insert("applies".into(), self.applies.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{ElementInfo, Runtime};

    fn find(rt: &Runtime<State>, k: &str) -> ElementInfo { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")) }
    fn apply_y(rt: &Runtime<State>) -> f32 { find(rt, "as_apply").rect[1] }
    /// What is drawn of the checkbox and everything in it, as numbers that compare exactly.
    fn toggle(rt: &Runtime<State>) -> Vec<(String, Vec<u32>)> {
        let root = find(rt, "as_toggle").path;
        rt.elements().into_iter().filter(|e| e.path == root || e.path.starts_with(&format!("{root}/"))).map(|e| {
            let nums = e.rect.iter().chain(&[e.opacity, e.fill.r, e.fill.g, e.fill.b, e.fill.a])
                .chain(e.text_color.as_ref().map(|c| [c.r, c.g, c.b, c.a]).iter().flatten()).map(|v| v.to_bits()).collect();
            (e.path, nums)
        }).collect()
    }
    /// A click on the checkbox as the scenario's timed click step makes it: the press one 16 ms
    /// frame after the step's start, and one more frame that shows it.
    fn click(rt: &mut Runtime<State>) {
        rt.frame(0.016);
        let (x, y) = rt.find("as_toggle").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        rt.frame(0.016);
    }
    fn clock(rt: &mut Runtime<State>, ms: u32) { for _ in 0..ms / 16 { rt.frame(0.016); } }

    /// The frames of `scenarios/animated_section/open_and_close.json`: in the first frame after
    /// each press the checkbox already draws what it draws once the motion has settled, while the
    /// Apply button the section pushes is still on its way and the section fades. Without
    /// `keeps_motion` on the column, the button lands in the first frame and this fails.
    #[test]
    fn the_checkbox_snaps_while_the_section_it_opens_moves() {
        let mut rt = crate::tests::runtime::<State>();
        let closed_y = apply_y(&rt);
        click(&mut rt);
        assert!(rt.state.open);
        let (first, first_y, first_opacity) = (toggle(&rt), apply_y(&rt), find(&rt, "as_section").opacity);
        clock(&mut rt, 96);
        let opening_y = apply_y(&rt);
        clock(&mut rt, 880);
        let open_y = apply_y(&rt);
        assert_eq!(first, toggle(&rt), "the checkbox draws its checked state in the first frame");
        assert!(closed_y < first_y && first_y < opening_y && opening_y < open_y, "the button moves down over the frames: {closed_y} {first_y} {opening_y} {open_y}");
        assert!(first_opacity < 1.0 && find(&rt, "as_section").opacity == 1.0, "the section fades in: {first_opacity}");
        assert_eq!(open_y - closed_y, 32.0, "the section's row and its gap");

        click(&mut rt);
        assert!(!rt.state.open);
        let (first, first_y) = (toggle(&rt), apply_y(&rt));
        clock(&mut rt, 96);
        let closing_y = apply_y(&rt);
        clock(&mut rt, 880);
        assert_eq!(first, toggle(&rt), "the checkbox draws its unchecked state in the first frame");
        assert!(open_y > first_y && first_y > closing_y && closing_y > apply_y(&rt), "the button moves back up: {first_y} {closing_y}");
        assert_eq!(apply_y(&rt), closed_y);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("as_section")), "the section is gone once it has faded out");
    }
}
