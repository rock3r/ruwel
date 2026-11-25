//! Selectable and toggleable icon buttons: Ruwel's in a light block and a dark block, the same layout
//! and keys as the Jewel oracle's `SelectableIconButtonsFixture.kt`. Like the oracle's window, the
//! fixture does not track window activation, so a selected icon button draws its selected colours,
//! not its selected-and-activated ones. Each icon is the button's content, drawn as Jewel's sample
//! draws it, with the `Selected` hint and the selectable (or toggleable) foreground's stroke
//! (`IconButton::slot_icon_selectable`). Scenarios: `scenarios/selectable_icon_buttons/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::{AllIconsKeys, IconKey};
use ruwel::{ComponentState, HasIx, IconButton, IconButtonKind as Kind, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The selected option of each block's group: "a" or "b".
    pub selected: &'static str,
    pub dark_selected: &'static str,
    /// Whether each block's toggleable icon button is on.
    pub on: bool,
    pub dark_on: bool,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), selected: "a", dark_selected: "a", on: false, dark_on: false }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: a group of two selectable icon buttons, a toggleable one, then a disabled
/// selected one.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let i = &s.icons;
    let (sel, on) = if dark { (s.dark_selected, s.dark_on) } else { (s.selected, s.on) };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    // As Jewel's sample: the icon in the slot, with `Selected(selected)` and `Stroke(tint)`.
    let b = |key: &'static str, dark_key: &'static str, label: &'static str, icon: IconKey, kind: Kind, enabled: bool,
             on_click: fn(&mut State)| IconButton::new(k(key, dark_key), label).kind(kind).enabled(enabled)
        .content(move |c| IconButton::<State>::slot_icon_selectable(c, i, icon, 16.0, scale)).on_click(on_click).view(s, t, i, scale);
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(b("sib_a", "dark_sib_a", "Settings", AllIconsKeys::General::Settings, Kind::Selectable(sel == "a"), true,
            if dark { |s: &mut State| s.dark_selected = "a" } else { |s: &mut State| s.selected = "a" }))
        .child(b("sib_b", "dark_sib_b", "Refresh", AllIconsKeys::Actions::Refresh, Kind::Selectable(sel == "b"), true,
            if dark { |s: &mut State| s.dark_selected = "b" } else { |s: &mut State| s.selected = "b" }))
        .child(b("tib", "dark_tib", "Pin", AllIconsKeys::General::Pin, Kind::Toggleable(on), true,
            if dark { |s: &mut State| s.dark_on = !s.dark_on } else { |s: &mut State| s.on = !s.on }))
        .child(b("sib_disabled", "dark_sib_disabled", "Settings", AllIconsKeys::General::Settings, Kind::Selectable(true), false, |_| {}))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the icon button.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "selectable_icon_buttons";
    const SIZE: (f32, f32) = (240.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("sib_b_hovered", |s| force(s, "sib_b", hovered())),
        ("sib_b_pressed", |s| force(s, "sib_b", pressed())),
        ("tib_hovered", |s| force(s, "tib", hovered())),
        ("dark_sib_b_hovered", |s| force(s, "dark_sib_b", hovered())),
        ("dark_sib_b_pressed", |s| force(s, "dark_sib_b", pressed())),
        ("dark_tib_hovered", |s| force(s, "dark_tib", hovered())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
        into.insert("on".into(), self.on.into());
        into.insert("dark_on".into(), self.dark_on.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};

    fn key(name: &str) -> rune::KeyEvent {
        let key = match name { "Tab" => rune::Key::Tab, "Enter" => rune::Key::Enter, _ => rune::Key::Text(" ".into()) };
        rune::KeyEvent { key, mods: rune::Mods::default() }
    }
    fn fill(rt: &rune::Runtime<State>, key: &str) -> String {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().fill.hex().to_uppercase()
    }

    /// As in Jewel's window, which does not track activation, a selected icon button draws the
    /// selected gray, not the activated blue. With activation tracked, it draws the blue.
    #[test]
    fn a_selected_icon_button_is_blue_only_when_activation_is_tracked() {
        let mut rt = runtime::<State>();
        rt.frame(0.0);
        assert_eq!((fill(&rt, "sib_a"), fill(&rt, "dark_sib_a")), ("#DFE1E5FF".into(), "#4E5157FF".into()));
        let tracking = State { ix: Ix::tracking_activation(), ..State::default() };
        let mut rt = ruwel::fonts::runtime(tracking, view, State::SIZE, rune::Env::new(false, 2.0));
        rt.frame(0.0);
        assert_eq!((fill(&rt, "sib_a"), fill(&rt, "dark_sib_a")), ("#3574F0FF".into(), "#3574F0FF".into()));
    }

    /// Space selects on release and toggles once per hold; Tab while it is down ends the press.
    #[test]
    fn space_and_enter_select_and_toggle_once_on_release() {
        let mut rt = runtime::<State>();
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.selected, rt.state.ix.pressed.as_deref()), ("a", Some("sib_b")), "Space down presses and does not select");
        for _ in 0..3 { rt.repeat_key(key("Space")); settle(&mut rt); }
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!(rt.state.selected, "b", "the release selects");
        rt.key(key("Tab")); settle(&mut rt);
        for _ in 0..2 {
            rt.key(key("Enter")); settle(&mut rt);
            for _ in 0..3 { rt.repeat_key(key("Enter")); settle(&mut rt); }
            rt.key_up(key("Enter")); settle(&mut rt);
        }
        assert!(!rt.state.on, "each hold toggles once: on, then off");
        rt.key(key("Space")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        rt.key_up(key("Space")); settle(&mut rt);
        assert!(!rt.state.on && rt.state.ix.focused.as_deref() == Some("dark_sib_a"), "Tab ends the press, and skips the disabled one");
    }
}
