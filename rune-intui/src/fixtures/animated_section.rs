//! Animated section: a checkbox that opens a section of the app's own (#617), the same layout and
//! keys as the Jewel oracle's `AnimatedSectionFixture.kt`. "Show advanced settings" opens a section
//! with one checkbox, over an "Apply" button that the section pushes down. The checkbox draws its new
//! state in the first frame after the press, as every Ruwel control does, while Ruwel's
//! `animated_section` grows and fades the section on Compose's 300 ms tween, as Jewel's
//! `AnimatedVisibility` does, and the button moves with its height (#667). The fixture is timed,
//! so a snap shows the motion at a fixed time on both sides, and its poll steps the section.
//! Scenarios: `scenarios/animated_section/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{AnimatedSectionState, ButtonKind, HasIx, Icons, Ix, Theme, animated_section, button, checkbox};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub section: AnimatedSectionState,
    /// When the section's poll wants to run next, in ms on the frame clock.
    pub next_ms: Option<f64>,
    pub logs: bool,
    pub applies: u32,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), section: AnimatedSectionState::new(false), next_ms: None, logs: false, applies: 0 }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    // The section's height changes every frame, so the button below it moves with it.
    let content = col().key("as_section_content").pl(24.0)
        .child(row().child(checkbox(s, t, &s.icons, scale, "as_logs", "Write verbose logs", s.logs, true, |s: &mut State| s.logs = !s.logs)));
    let height = cx.layout_size("as_section_content").map_or(0.0, |[_, h]| h);
    let area = col().gap(8.0).items_start()
        .children(animated_section(&s.section, "as_section", scale, height, content))
        .child(button(s, t, "as_apply", "Apply", ButtonKind::Outlined, true, |s: &mut State| s.applies += 1));
    // As in the checkboxes fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().child(checkbox(s, t, &s.icons, scale, "as_toggle", "Show advanced settings", s.section.is_open(), true, |s: &mut State| {
            let open = !s.section.is_open();
            s.section.set(open);
            s.next_ms = Some(0.0);
        })))
        .child(area)
}

impl Spec for State {
    const NAME: &'static str = "animated_section";
    const SIZE: (f32, f32) = (240.0, 120.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        let (changed, next) = self.section.poll(clock_ms / 1000.0);
        self.next_ms = next.map(|s| s * 1000.0 + 16.0);
        changed
    }
    fn next_tick_ms(&self) -> Option<f64> { self.next_ms }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("open".into(), self.section.is_open().into());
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

    /// The frames of `scenarios/animated_section/open_and_close.json`, where Jewel's oracle puts
    /// them (#667): in the first frame after each press the checkbox already draws its new state
    /// and only the gap before the section moves the Apply button; 96 ms later the section shows
    /// 6.5 of its 24 points opening and has lost 6.5 closing, as Compose's 300 ms tween with
    /// `FastOutSlowIn` puts it, on whole device pixels, with the button below it; then both settle,
    /// and the section is gone once it has closed. Rune's springs put the button at 48.66 and 67.93
    /// opening, and 71.34 and 52.07 closing.
    #[test]
    fn the_section_opens_and_closes_on_compose_s_tween() {
        let mut rt = crate::tests::runtime::<State>();
        let section = |rt: &Runtime<State>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("as_section")).map(|e| e.rect[3]);
        let frame = |rt: &Runtime<State>| (apply_y(rt), section(rt));
        assert_eq!(frame(&rt), (44.0, None));
        click(&mut rt);
        assert!(rt.state.section.is_open());
        let first = toggle(&rt);
        assert_eq!(frame(&rt), (52.0, Some(0.0)), "opening, first frame");
        clock(&mut rt, 96);
        assert_eq!(frame(&rt), (58.5, Some(6.5)), "opening");
        clock(&mut rt, 880);
        assert_eq!(frame(&rt), (76.0, Some(24.0)), "opened");
        assert_eq!(first, toggle(&rt), "the checkbox draws its checked state in the first frame");
        assert_eq!(find(&rt, "as_logs").opacity, 1.0);

        click(&mut rt);
        assert!(!rt.state.section.is_open());
        let first = toggle(&rt);
        assert_eq!(frame(&rt), (76.0, Some(24.0)), "closing, first frame");
        clock(&mut rt, 96);
        assert_eq!(frame(&rt), (69.5, Some(17.5)), "closing");
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("as_logs")), "the content stays in the tree while it closes");
        clock(&mut rt, 880);
        assert_eq!(frame(&rt), (44.0, None), "closed");
        assert_eq!(first, toggle(&rt), "the checkbox draws its unchecked state in the first frame");
    }
}
