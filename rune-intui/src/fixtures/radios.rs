//! Radios: Ruwel's radio button in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `RadiosFixture.kt`. Scenarios: `scenarios/radios/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, radio};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The selected option of each block's group: "a" or "b".
    pub selected: &'static str,
    pub dark_selected: &'static str,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), selected: "b", dark_selected: "b" } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: a two-option group, then a disabled unselected and a disabled selected radio.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let sel = if dark { s.dark_selected } else { s.selected };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    col().w_full().h(132.0).fill(t.global_colors.panel_background).padding(12.0).gap(4.0)
        .child(row().child(radio(s, t, &s.icons, scale, k("r_a", "dark_r_a"), "Option A", sel == "a", true,
            if dark { |s: &mut State| s.dark_selected = "a" } else { |s: &mut State| s.selected = "a" })))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_b", "dark_r_b"), "Option B", sel == "b", true,
            if dark { |s: &mut State| s.dark_selected = "b" } else { |s: &mut State| s.selected = "b" })))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_off_disabled", "dark_r_off_disabled"), "Disabled", false, false, |_| {})))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_on_disabled", "dark_r_on_disabled"), "Disabled, selected", true, false, |_| {})))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key, f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the control.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "radios";
    const SIZE: (f32, f32) = (240.0, 264.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("r_a_hovered", |s| force(s, "r_a", hovered())),
        ("r_b_hovered", |s| force(s, "r_b", hovered())),
        ("r_a_pressed", |s| force(s, "r_a", pressed())),
        ("r_b_pressed", |s| force(s, "r_b", pressed())),
        ("dark_r_a_hovered", |s| force(s, "dark_r_a", hovered())),
        ("dark_r_b_hovered", |s| force(s, "dark_r_b", hovered())),
        ("dark_r_a_pressed", |s| force(s, "dark_r_a", pressed())),
        ("dark_r_b_pressed", |s| force(s, "dark_r_b", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
    }
}
