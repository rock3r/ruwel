//! On/off buttons: Ruwel's `on_off_button` (#445), the same layout and keys as the Jewel oracle's
//! `OnOffButtonsFixture.kt`: a light block and a dark block, each with an on and an off button that
//! toggle, and a disabled on and off one. Scenarios: `scenarios/on_off_buttons/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Icons, Ix, Theme, on_off_button};
use serde_json::{Map, Value};
use std::sync::Arc;

/// Each block's height: 22-point buttons in 12 points of padding.
const BLOCK: f32 = 46.0;

pub struct State { pub ix: Ix, pub icons: Icons, pub sw_on: bool, pub sw_off: bool, pub dark_sw_on: bool, pub dark_sw_off: bool }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), sw_on: true, sw_off: false, dark_sw_on: true, dark_sw_off: false }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let (on, off) = if dark { (s.dark_sw_on, s.dark_sw_off) } else { (s.sw_on, s.sw_off) };
    row().w_full().h(BLOCK).fill(t.global_colors.panel_background).padding(12.0).gap(12.0).items_start()
        .child(on_off_button(s, t, &s.icons, scale, k("sw_on", "dark_sw_on"), on, true,
            move |s: &mut State, v| if dark { s.dark_sw_on = v } else { s.sw_on = v }).label("Wi-Fi"))
        .child(on_off_button(s, t, &s.icons, scale, k("sw_off", "dark_sw_off"), off, true,
            move |s: &mut State, v| if dark { s.dark_sw_off = v } else { s.sw_off = v }).label("Bluetooth"))
        .child(on_off_button(s, t, &s.icons, scale, k("sw_on_disabled", "dark_sw_on_disabled"), true, false, |_: &mut State, _| {}).label("Location"))
        .child(on_off_button(s, t, &s.icons, scale, k("sw_off_disabled", "dark_sw_off_disabled"), false, false, |_: &mut State, _| {}).label("Hotspot"))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "on_off_buttons";
    const SIZE: (f32, f32) = (240.0, 2.0 * BLOCK);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("sw_on".into(), self.sw_on.into());
        into.insert("sw_off".into(), self.sw_off.into());
        into.insert("dark_sw_on".into(), self.dark_sw_on.into());
        into.insert("dark_sw_off".into(), self.dark_sw_off.into());
    }
}
