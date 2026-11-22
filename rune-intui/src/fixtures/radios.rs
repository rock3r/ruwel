//! Radios: Ruwel's radio button in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `RadiosFixture.kt`. Scenarios: `scenarios/radios/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, bare_radio, radio};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The selected option of each block's group: "a" or "b".
    pub selected: &'static str,
    pub dark_selected: &'static str,
    /// The selected option of each block's group of radio buttons without a label: "a" or "b".
    pub bare: &'static str,
    pub dark_bare: &'static str,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), selected: "b", dark_selected: "b", bare: "b", dark_bare: "b" } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: a two-option group, a disabled unselected and a disabled selected radio, then
/// a two-option group of radios without a label. Jewel's `RadioButton` without a label takes no input
/// (docs/JEWEL_FINDINGS.md), so the parity run compares those two only as pixels.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let sel = if dark { s.dark_selected } else { s.selected };
    let bare = if dark { s.dark_bare } else { s.bare };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    col().w_full().h(160.0).fill(t.global_colors.panel_background).padding(12.0).gap(4.0)
        .child(row().child(radio(s, t, &s.icons, scale, k("r_a", "dark_r_a"), "Option A", sel == "a", true,
            if dark { |s: &mut State| s.dark_selected = "a" } else { |s: &mut State| s.selected = "a" })))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_b", "dark_r_b"), format!("Option {}", 'B'), sel == "b", true,
            if dark { |s: &mut State| s.dark_selected = "b" } else { |s: &mut State| s.selected = "b" })))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_off_disabled", "dark_r_off_disabled"), "Disabled", false, false, |_| {})))
        .child(row().child(radio(s, t, &s.icons, scale, k("r_on_disabled", "dark_r_on_disabled"), "Disabled, selected", true, false, |_| {})))
        .child(row().gap(8.0)
            .child(bare_radio(s, t, &s.icons, scale, k("r_bare_a", "dark_r_bare_a"), "Bare A", bare == "a", true,
                if dark { |s: &mut State| s.dark_bare = "a" } else { |s: &mut State| s.bare = "a" }))
            .child(bare_radio(s, t, &s.icons, scale, k("r_bare_b", "dark_r_bare_b"), "Bare B", bare == "b", true,
                if dark { |s: &mut State| s.dark_bare = "b" } else { |s: &mut State| s.bare = "b" })))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the control.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "radios";
    const SIZE: (f32, f32) = (240.0, 320.0);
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
        into.insert("bare".into(), self.bare.into());
        into.insert("dark_bare".into(), self.dark_bare.into());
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

    /// Ruwel's radio buttons without a label work as the labelled ones do, on purpose: Jewel's
    /// `RadioButton` takes no input (docs/JEWEL_FINDINGS.md), so the parity run cannot check this.
    /// A click selects one, Tab from Option B reaches it, and Space selects it on release.
    #[test]
    fn a_radio_button_without_a_label_takes_clicks_focus_and_keys() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("r_bare_a").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
        assert_eq!((rt.state.bare, rt.state.ix.pressed.as_deref()), ("b", Some("r_bare_a")), "the press shows and does not select yet");
        rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!(rt.state.bare, "a", "the release inside selects it");

        let (x, y) = rt.find("r_b").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("r_bare_a"), "Tab from Option B skips the disabled radios and reaches it");
        rt.key(key("Tab")); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("r_bare_b"));
        rt.key(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.bare, rt.state.ix.pressed.as_deref()), ("a", Some("r_bare_b")), "Space down shows the press and does not select");
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.bare, rt.state.dark_selected), ("b", "b"), "Space up selects it, and nothing else");
    }
}
