//! Buttons: Ruwel's DefaultButton and OutlinedButton (light), the same layout as the Jewel oracle's
//! `ButtonsFixture.kt`. Scenarios: `scenarios/buttons/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ButtonKind, ComponentState, HasIx, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub clicks_ok: u32,
    pub clicks_cancel: u32,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // Compose leaves focus alone when a press lands on anything that isn't focusable (a disabled
    // button, empty space). Rune blurs on a press with no target before it reads
    // `preserve_focus_on_press`, so the root becomes an inert press target that keeps focus;
    // `role("none")` keeps that press target out of the accessibility tree.
    // The root also follows window activation, as Jewel's windows do (scenarios/buttons/inactive_window.json).
    let root = col().w_full().h_full().fill(t.palette.gray(14)).padding(16.0).gap(12.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    track_window_activation::<State>(root)
        .child(row().gap(8.0)
            .child(button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks_ok += 1))
            .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks_cancel += 1)))
        .child(row().gap(8.0)
            .child(button(s, t, "ok_disabled", "OK", ButtonKind::Default, false, |_| {}))
            .child(button(s, t, "cancel_disabled", "Cancel", ButtonKind::Outlined, false, |_| {})))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key, f)); }

impl Spec for State {
    const NAME: &'static str = "buttons";
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("ok_hovered", |s| force(s, "ok", ComponentState { hovered: true, ..Default::default() })),
        // A mouse press in Jewel also focuses the button, so "pressed" is pressed+hovered+focused.
        ("ok_pressed", |s| force(s, "ok", ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() })),
        ("cancel_hovered", |s| force(s, "cancel", ComponentState { hovered: true, ..Default::default() })),
        ("cancel_pressed", |s| force(s, "cancel", ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() })),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks_ok".into(), self.clicks_ok.into());
        into.insert("clicks_cancel".into(), self.clicks_cancel.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};

    /// The OK label laid out by Rune, in device pixels, against Jewel's. At 2x, the oracle's probe of
    /// the unmerged Text measured 45 px from the top and 31 px tall (22.5 and 15.5 dp). At 1x the
    /// oracle does not run, so the values are Compose's rounding of the same layout: the 15.73 dp
    /// line rounded to 16 px, centred in the 28 dp button at 16 dp, so 22 px from the top.
    /// `LINE_TRIM_SHIM` gives Rune the line box Compose rounds to, and Rune centres it on whole device
    /// pixels as Compose does, so the label lands on Jewel's pixels at both scales.
    #[test]
    fn the_ok_label_has_jewels_top_and_height_in_device_pixels() {
        for (scale, top, height) in [(1.0_f32, 22.0_f32, 16.0_f32), (2.0, 45.0, 31.0)] {
            let mut rt = ruwel::fonts::runtime(State::default(), view, <State as Spec>::SIZE, rune::Env::new(false, scale));
            rt.frame(0.0);
            let label = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("OK")).expect("the OK label");
            // Compose places a layout on whole device pixels, rounding half up.
            let px = |v: f32| (v * scale + 0.5).floor();
            assert_eq!((px(label.rect[1]), label.rect[3] * scale), (top, height), "{scale}x: {:?}", label.rect);
        }
    }

    #[test]
    fn a_real_press_drives_the_pressed_style_and_focus() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("ok").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.pressed, Some("ok"), "pointer held inside: pressed");
        assert_eq!(rt.state.ix.focused, Some("ok"), "a press focuses the button, as in Jewel");
        rt.pointer_move(2.0, 2.0); settle(&mut rt);
        assert_eq!(rt.state.ix.pressed, None, "dragging out cancels the press");
        rt.pointer_up(2.0, 2.0); settle(&mut rt);
        assert_eq!(rt.state.clicks_ok, 0, "release outside does not click");
    }

    /// The inactive-window scenario through Rune's `Runtime`: the window step reaches the fixture,
    /// and OK keeps its focus while the window is inactive, as in Jewel. Rune ends hover when the
    /// window loses focus; Jewel keeps it. That difference is recorded as
    /// `inactive-window-ends-hover` in parity/allowed_differences.json.
    #[test]
    fn an_inactive_window_keeps_focus_and_ends_hover() {
        let sc: Value = serde_json::from_str(include_str!("../../../scenarios/buttons/inactive_window.json")).unwrap();
        let obs = crate::tests::run::<State>(&sc);
        let at = |i: usize, k: &str| obs[i][k].clone();
        assert_eq!((at(0, "focused"), at(0, "hovered"), at(0, "window_active")), ("ok".into(), "ok".into(), true.into()), "after the click");
        assert_eq!((at(1, "focused"), at(1, "hovered"), at(1, "window_active")), ("ok".into(), Value::Null, false.into()), "inactive");
        assert_eq!((at(2, "focused"), at(2, "hovered"), at(2, "window_active")), ("ok".into(), "cancel".into(), false.into()), "inactive, on Cancel");
        assert_eq!((at(3, "focused"), at(3, "hovered"), at(3, "window_active")), ("ok".into(), "cancel".into(), true.into()), "active again");
    }

    /// `secondary_press` (#299): a right-click on OK doesn't click it, nor does a right press held
    /// on it. This needs a scenario's click, down and up to take a "button".
    #[test]
    fn the_secondary_button_does_not_click_a_button() {
        let path = format!("{}/../scenarios/buttons/secondary_press.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = crate::tests::play::<State>(&sc);
        assert!(obs.iter().all(|o| o["clicks_ok"] == 0), "{obs:?}");
    }

    #[test]
    fn focus_preserving_roots_and_controls_expose_clean_accessibility_roles() {
        fn check(fixture: &str, node: &Value, bad: &mut Vec<String>) {
            if let Some(role) = node.get("role").and_then(|v| v.as_str()) {
                let key = node.get("key").and_then(|v| v.as_str()).unwrap_or("<unkeyed>");
                let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if matches!(role, "button" | "default-button") && name.trim().is_empty() {
                    bad.push(format!("{fixture}: unnamed {role} at {key}"));
                }
                if role == "multiline-text-input" {
                    bad.push(format!("{fixture}: multiline-text-input at {key}"));
                }
            }
            if let Some(cs) = node.get("children").and_then(|v| v.as_array()) {
                for c in cs { check(fixture, c, bad); }
            }
        }
        let mut bad = Vec::new();
        check("buttons", &runtime::<State>().accessibility_json(), &mut bad);
        check("segmented_controls", &runtime::<crate::fixtures::segmented_controls::State>().accessibility_json(), &mut bad);
        check("sliders", &runtime::<crate::fixtures::sliders::State>().accessibility_json(), &mut bad);
        check("tooltip_text_field", &runtime::<crate::fixtures::tooltip_text_field::State>().accessibility_json(), &mut bad);
        assert!(bad.is_empty(), "{bad:?}");
    }
}
