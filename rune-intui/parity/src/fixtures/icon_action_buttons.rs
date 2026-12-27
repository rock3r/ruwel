//! Icon action buttons: Ruwel's in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `IconActionButtonsFixture.kt`. Both sides stand for an active window of an app
//! that tracks activation (here `Ix::tracking_activation`), so a selected icon action button, and a
//! toggleable one that is on, draws the blue fill and strokes its icon in white. Scenarios:
//! `scenarios/icon_action_buttons/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::AllIconsKeys;
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, icon_action_button, selectable_icon_action_button, toggleable_icon_action_button};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The selected option of each block's group: "a" or "b".
    pub selected: &'static str,
    pub dark_selected: &'static str,
    /// Whether each block's toggleable icon action button is on.
    pub on: bool,
    pub dark_on: bool,
    /// Clicks on the Settings icon action buttons, in both blocks.
    pub clicks: u32,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::tracking_activation(), icons: Icons::new(Arc::new(|| {})).blocking(), selected: "a", dark_selected: "a",
                on: true, dark_on: true, clicks: 0 }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: Settings, a group of two selectable icon action buttons, a toggleable one,
/// then a disabled selected one.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let i = &s.icons;
    let (sel, on) = if dark { (s.dark_selected, s.dark_on) } else { (s.selected, s.on) };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(icon_action_button(s, t, i, scale, k("iab_settings", "dark_iab_settings"), "Settings", AllIconsKeys::General::Settings, true,
            |s: &mut State| s.clicks += 1))
        .child(selectable_icon_action_button(s, t, i, scale, k("siab_a", "dark_siab_a"), "Show as list", AllIconsKeys::Actions::ListFiles,
            sel == "a", true, if dark { |s: &mut State| s.dark_selected = "a" } else { |s: &mut State| s.selected = "a" }))
        .child(selectable_icon_action_button(s, t, i, scale, k("siab_b", "dark_siab_b"), "Show as tree", AllIconsKeys::Actions::ShowAsTree,
            sel == "b", true, if dark { |s: &mut State| s.dark_selected = "b" } else { |s: &mut State| s.selected = "b" }))
        .child(toggleable_icon_action_button(s, t, i, scale, k("tiab", "dark_tiab"), "Run", AllIconsKeys::Actions::Execute, on, true,
            if dark { |s: &mut State| s.dark_on = !s.dark_on } else { |s: &mut State| s.on = !s.on }))
        .child(selectable_icon_action_button(s, t, i, scale, k("siab_disabled", "dark_siab_disabled"), "Show as list",
            AllIconsKeys::Actions::ListFiles, true, false, |_| {}))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
/// Forced states keep the window active, as the fixture's window is.
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the icon action button.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "icon_action_buttons";
    const SIZE: (f32, f32) = (240.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("iab_settings_hovered", |s| force(s, "iab_settings", hovered())),
        ("iab_settings_pressed", |s| force(s, "iab_settings", pressed())),
        ("siab_b_hovered", |s| force(s, "siab_b", hovered())),
        ("dark_iab_settings_hovered", |s| force(s, "dark_iab_settings", hovered())),
        ("dark_siab_b_pressed", |s| force(s, "dark_siab_b", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
        into.insert("on".into(), self.on.into());
        into.insert("dark_on".into(), self.dark_on.into());
        into.insert("clicks".into(), self.clicks.into());
    }
}
