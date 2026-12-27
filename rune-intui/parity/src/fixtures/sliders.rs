//! Sliders: Ruwel's slider in a light block and a dark block, each with a continuous slider, a slider
//! with three steps between its ends and a disabled slider, the same layout and keys as the Jewel
//! oracle's `SlidersFixture.kt`. Scenarios: `scenarios/sliders/`.

use super::Spec;
use rune::{Cx, El, col};
use ruwel::{ComponentState, HasIx, Ix, Theme, slider};
use serde_json::{Map, Value};

pub struct State {
    pub ix: Ix,
    /// Each block's continuous slider and slider with steps.
    pub value: f32,
    pub steps_value: f32,
    pub dark_value: f32,
    pub dark_steps_value: f32,
    /// How many times a slider finished a change, in both blocks.
    pub finished: u32,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), value: 0.5, steps_value: 0.25, dark_value: 0.5, dark_steps_value: 0.25, finished: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn finish(s: &mut State) { s.finished += 1 }

/// One theme's block: the continuous slider, the slider with steps, then the disabled slider.
fn block(s: &State, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let (value, steps) = if dark { (s.dark_value, s.dark_steps_value) } else { (s.value, s.steps_value) };
    let set: fn(&mut State, f32) = if dark { |s, v| s.dark_value = v } else { |s, v| s.value = v };
    let set_steps: fn(&mut State, f32) = if dark { |s, v| s.dark_steps_value = v } else { |s, v| s.steps_value = v };
    col().w_full().h(112.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(slider(s, t, k("sl", "dark_sl"), "Volume", value, (0.0, 1.0), 0, true, set, finish).w(200.0))
        .child(slider(s, t, k("sl_steps", "dark_sl_steps"), "Zoom", steps, (0.0, 1.0), 3, true, set_steps, finish).w(200.0))
        .child(slider(s, t, k("sl_off", "dark_sl_off"), "Balance", 0.75, (0.0, 1.0), 0, false, |_, _| {}, |_| {}).w(200.0))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false)).child(block(s, true))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }

/// Values in thousandths, as the Jewel fixture observes them.
fn milli(v: f32) -> i64 { (v * 1000.0).round() as i64 }

impl Spec for State {
    const NAME: &'static str = "sliders";
    const SIZE: (f32, f32) = (320.0, 224.0);
    // No pressed scene, as on the Jewel side: a press alone neither presses nor focuses Jewel's
    // slider. The pointer scenario captures a drag, which shows the thumb pressed.
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("sl_hovered", |s| force(s, "sl", hovered())),
        ("dark_sl_hovered", |s| force(s, "dark_sl", hovered())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("value".into(), milli(self.value).into());
        into.insert("steps_value".into(), milli(self.steps_value).into());
        into.insert("dark_value".into(), milli(self.dark_value).into());
        into.insert("dark_steps_value".into(), milli(self.dark_steps_value).into());
        into.insert("finished".into(), self.finished.into());
    }
}
