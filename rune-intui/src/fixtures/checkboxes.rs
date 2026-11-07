//! Checkboxes: Ruwel's checkbox in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `CheckboxesFixture.kt`. Scenarios: `scenarios/checkboxes/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, checkbox};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub cb_off: bool,
    pub cb_on: bool,
    pub dark_cb_off: bool,
    pub dark_cb_on: bool,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), cb_off: false, cb_on: true, dark_cb_off: false, dark_cb_on: true } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: two checkboxes that toggle, then a disabled unchecked and a disabled checked one.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let (off, on) = if dark { (s.dark_cb_off, s.dark_cb_on) } else { (s.cb_off, s.cb_on) };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    col().w_full().h(132.0).fill(t.global_colors.panel_background).padding(12.0).gap(4.0)
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_off", "dark_cb_off"), "Unchecked", off, true,
            if dark { |s: &mut State| s.dark_cb_off = !s.dark_cb_off } else { |s: &mut State| s.cb_off = !s.cb_off })))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_on", "dark_cb_on"), "Checked", on, true,
            if dark { |s: &mut State| s.dark_cb_on = !s.dark_cb_on } else { |s: &mut State| s.cb_on = !s.cb_on })))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_off_disabled", "dark_cb_off_disabled"), "Disabled", false, false, |_| {})))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_on_disabled", "dark_cb_on_disabled"), "Disabled, checked", true, false, |_| {})))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus, as in
    // Compose, so the root is an inert press target that preserves it.
    col().w_full().h_full().on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key, f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the control.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "checkboxes";
    const SIZE: (f32, f32) = (240.0, 264.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("cb_off_hovered", |s| force(s, "cb_off", hovered())),
        ("cb_on_hovered", |s| force(s, "cb_on", hovered())),
        ("cb_off_pressed", |s| force(s, "cb_off", pressed())),
        ("cb_on_pressed", |s| force(s, "cb_on", pressed())),
        ("dark_cb_off_hovered", |s| force(s, "dark_cb_off", hovered())),
        ("dark_cb_on_hovered", |s| force(s, "dark_cb_on", hovered())),
        ("dark_cb_off_pressed", |s| force(s, "dark_cb_off", pressed())),
        ("dark_cb_on_pressed", |s| force(s, "dark_cb_on", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("cb_off".into(), self.cb_off.into());
        into.insert("cb_on".into(), self.cb_on.into());
        into.insert("dark_cb_off".into(), self.dark_cb_off.into());
        into.insert("dark_cb_on".into(), self.dark_cb_on.into());
    }
}
