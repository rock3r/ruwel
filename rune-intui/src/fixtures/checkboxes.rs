//! Checkboxes: Ruwel's checkboxes in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `CheckboxesFixture.kt`. Each block has two checkboxes that toggle, a disabled
//! unchecked and a disabled checked one, a three-state checkbox that steps off, indeterminate, on, a
//! disabled indeterminate one, and a row of a checkbox and a three-state checkbox without labels.
//! Scenarios: `scenarios/checkboxes/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, ToggleableState, bare_checkbox, bare_tri_state_checkbox, checkbox, tri_state_checkbox};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub cb_off: bool,
    pub cb_on: bool,
    pub dark_cb_off: bool,
    pub dark_cb_on: bool,
    /// The three-state checkboxes, light and dark.
    pub cb_tri: ToggleableState,
    pub dark_cb_tri: ToggleableState,
    /// The checkboxes without labels: a two-state one and a three-state one, light and dark.
    pub cb_bare: bool,
    pub dark_cb_bare: bool,
    pub cb_bare_tri: ToggleableState,
    pub dark_cb_bare_tri: ToggleableState,
}
impl Default for State {
    fn default() -> Self {
        State {
            ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), cb_off: false, cb_on: true, dark_cb_off: false, dark_cb_on: true,
            cb_tri: ToggleableState::Indeterminate, dark_cb_tri: ToggleableState::Indeterminate, cb_bare: false, dark_cb_bare: false,
            cb_bare_tri: ToggleableState::Indeterminate, dark_cb_bare_tri: ToggleableState::Indeterminate,
        }
    }
}

/// The fixture's step for a three-state checkbox: off, indeterminate, on, off again.
pub fn next(state: ToggleableState) -> ToggleableState {
    match state { ToggleableState::Off => ToggleableState::Indeterminate, ToggleableState::Indeterminate => ToggleableState::On, ToggleableState::On => ToggleableState::Off }
}

fn name(state: ToggleableState) -> &'static str {
    match state { ToggleableState::On => "on", ToggleableState::Off => "off", ToggleableState::Indeterminate => "indeterminate" }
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
    let (tri, bare, bare_tri) = if dark { (s.dark_cb_tri, s.dark_cb_bare, s.dark_cb_bare_tri) } else { (s.cb_tri, s.cb_bare, s.cb_bare_tri) };
    col().w_full().h(BLOCK).fill(t.global_colors.panel_background).padding(12.0).gap(4.0)
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_off", "dark_cb_off"), "Unchecked", off, true,
            if dark { |s: &mut State| s.dark_cb_off = !s.dark_cb_off } else { |s: &mut State| s.cb_off = !s.cb_off })))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_on", "dark_cb_on"), String::from("Checked"), on, true,
            if dark { |s: &mut State| s.dark_cb_on = !s.dark_cb_on } else { |s: &mut State| s.cb_on = !s.cb_on })))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_off_disabled", "dark_cb_off_disabled"), "Disabled", false, false, |_| {})))
        .child(row().child(checkbox(s, t, &s.icons, scale, k("cb_on_disabled", "dark_cb_on_disabled"), "Disabled, checked", true, false, |_| {})))
        .child(row().child(tri_state_checkbox(s, t, &s.icons, scale, k("cb_tri", "dark_cb_tri"), format!("Some {}", "selected"), tri, true,
            if dark { |s: &mut State| s.dark_cb_tri = next(s.dark_cb_tri) } else { |s: &mut State| s.cb_tri = next(s.cb_tri) })))
        .child(row().child(tri_state_checkbox(s, t, &s.icons, scale, k("cb_tri_disabled", "dark_cb_tri_disabled"), "Disabled, some selected",
            ToggleableState::Indeterminate, false, |_| {})))
        .child(row().gap(8.0)
            .child(bare_checkbox(s, t, &s.icons, scale, k("cb_bare", "dark_cb_bare"), "", bare, true,
                if dark { |s: &mut State| s.dark_cb_bare = !s.dark_cb_bare } else { |s: &mut State| s.cb_bare = !s.cb_bare }))
            .child(bare_tri_state_checkbox(s, t, &s.icons, scale, k("cb_bare_tri", "dark_cb_bare_tri"), "", bare_tri, true,
                if dark { |s: &mut State| s.dark_cb_bare_tri = next(s.dark_cb_bare_tri) } else { |s: &mut State| s.cb_bare_tri = next(s.cb_bare_tri) })))
}

/// The height of one theme's block.
const BLOCK: f32 = 216.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus, as in
    // Compose, so the root is an inert press target that preserves it.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the control.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "checkboxes";
    const SIZE: (f32, f32) = (240.0, 2.0 * BLOCK);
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
        ("cb_tri_hovered", |s| force(s, "cb_tri", hovered())),
        ("cb_tri_pressed", |s| force(s, "cb_tri", pressed())),
        ("dark_cb_tri_hovered", |s| force(s, "dark_cb_tri", hovered())),
        ("dark_cb_tri_pressed", |s| force(s, "dark_cb_tri", pressed())),
        ("cb_bare_pressed", |s| force(s, "cb_bare", pressed())),
        ("dark_cb_bare_tri_pressed", |s| force(s, "dark_cb_bare_tri", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("cb_off".into(), self.cb_off.into());
        into.insert("cb_on".into(), self.cb_on.into());
        into.insert("dark_cb_off".into(), self.dark_cb_off.into());
        into.insert("dark_cb_on".into(), self.dark_cb_on.into());
        into.insert("cb_tri".into(), name(self.cb_tri).into());
        into.insert("dark_cb_tri".into(), name(self.dark_cb_tri).into());
        into.insert("cb_bare".into(), self.cb_bare.into());
        into.insert("dark_cb_bare".into(), self.dark_cb_bare.into());
        into.insert("cb_bare_tri".into(), name(self.cb_bare_tri).into());
        into.insert("dark_cb_bare_tri".into(), name(self.dark_cb_bare_tri).into());
    }
}
