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
            // The OK labels are built at run time, as an app builds them from its data (#523), so the
            // parity run covers owned labels as well as literals.
            // The OK buttons' keys are built at run time too, as an app builds them from its data
            // (#525), so the parity run covers owned keys as well as literals.
            .child(button(s, t, String::from("ok"), String::from("OK"), ButtonKind::Default, true, |s| s.clicks_ok += 1))
            .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks_cancel += 1)))
        .child(row().gap(8.0)
            .child(button(s, t, format!("{}_disabled", "ok"), String::from("OK"), ButtonKind::Default, false, |_| {}))
            .child(button(s, t, "cancel_disabled", "Cancel", ButtonKind::Outlined, false, |_| {})))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }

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
    /// Rune trims the label's line as Compose does (`El::trim_lines`), and centres it on whole device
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

    /// The labels' glyphs at 1.25x, drawn headless, land on the rows where Jewel draws them. The rows
    /// are the solid rows of each label's ink: rows where some pixel differs from the button's fill
    /// by more than half of the most any pixel of the button's inside does. "OK" and "Cancel" have no
    /// descender, so the last solid row is the baseline's. In device pixels from the window's top,
    /// Jewel's are rows 32 to 43 for both buttons. They were measured on the headless oracle with
    /// its `SCALE` set to 1.25 (jewel-oracle `Main.kt`, buttons fixture, `normal.png`), with the
    /// same rule. Ruwel before the trim (`El::trim_lines`), with Inter's natural height as its line
    /// height, drew both labels one row higher, on rows 31 to 42, although its line was as tall.
    #[test]
    fn the_labels_glyphs_sit_on_jewels_rows_at_a_fractional_scale() {
        use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
        let scale = 1.25_f32;
        let mut rt = ruwel::fonts::runtime(State::default(), view, <State as Spec>::SIZE, rune::Env::new(false, scale));
        // The parity snaps blend in sRGB, as a Rune app does by default (`App::new`).
        rt.set_srgb_blend(true);
        settle(&mut rt);
        let gpu = Gpu::headless();
        let (w, h) = ((rt.viewport.0 * scale).round() as u32, (rt.viewport.1 * scale).round() as u32);
        let format = if rt.srgb_blend() { OFFSCREEN_FORMAT.remove_srgb_suffix() } else { OFFSCREEN_FORMAT };
        let mut renderer = Renderer::new(&gpu.device, format);
        renderer.set_srgb_blend(rt.srgb_blend());
        let target = Offscreen::with_format(&gpu.device, w, h, format);
        renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
        renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (w, h));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut enc, &target.view, rt.clear_color());
        target.copy(&mut enc);
        renderer.submit(&gpu.queue, enc);
        let px = target.read(&gpu.device);
        let at = |x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; [px[i], px[i + 1], px[i + 2]] };
        for key in ["ok", "cancel"] {
            let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect("the button").rect;
            // The button's inside, 6 px clear of its border and its rounded corners.
            let (x0, x1) = ((r[0] * scale) as u32 + 6, ((r[0] + r[2]) * scale) as u32 - 6);
            let (y0, y1) = ((r[1] * scale) as u32 + 3, ((r[1] + r[3]) * scale) as u32 - 3);
            let fill = at(x0, y0);
            let ink = |y: u32| (x0..x1).map(|x| (0..3).map(|c| at(x, y)[c].abs_diff(fill[c])).max().unwrap()).max().unwrap();
            let most = (y0..y1).map(ink).max().unwrap();
            let solid: Vec<u32> = (y0..y1).filter(|&y| u32::from(ink(y)) * 2 > u32::from(most)).collect();
            assert_eq!((solid.first().copied(), solid.last().copied()), (Some(32), Some(43)), "{key}: solid ink rows {solid:?}");
        }
    }

    #[test]
    fn a_real_press_drives_the_pressed_style_and_focus() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("ok").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.pressed.as_deref(), Some("ok"), "pointer held inside: pressed");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("ok"), "a press focuses the button, as in Jewel");
        rt.pointer_move(2.0, 2.0); settle(&mut rt);
        assert_eq!(rt.state.ix.pressed.as_deref(), None, "dragging out cancels the press");
        rt.pointer_up(2.0, 2.0); settle(&mut rt);
        assert_eq!(rt.state.clicks_ok, 0, "release outside does not click");
    }

    /// The inactive-window scenario through Rune's `Runtime`: the window step reaches the fixture,
    /// and OK keeps its focus and its hover while the window is inactive, as in Jewel. Rune ends the
    /// hover as the window loses focus, and Ruwel gives it back (#2).
    #[test]
    fn an_inactive_window_keeps_focus_and_hover() {
        let sc: Value = serde_json::from_str(include_str!("../../../scenarios/buttons/inactive_window.json")).unwrap();
        let obs = crate::tests::run::<State>(&sc);
        let at = |i: usize, k: &str| obs[i][k].clone();
        assert_eq!((at(0, "focused"), at(0, "hovered"), at(0, "window_active")), ("ok".into(), "ok".into(), true.into()), "after the click");
        assert_eq!((at(1, "focused"), at(1, "hovered"), at(1, "window_active")), ("ok".into(), "ok".into(), false.into()), "inactive");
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
