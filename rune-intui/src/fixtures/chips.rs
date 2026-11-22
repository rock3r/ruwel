//! Chips: Ruwel's chip, toggleable chip and radio button chip in a light block and a dark block, the
//! same layout and keys as the Jewel oracle's `ChipsFixture.kt`. Scenarios: `scenarios/chips/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Ix, Theme, chip, radio_button_chip, toggleable_chip};
use serde_json::{Map, Value};

pub struct State {
    pub ix: Ix,
    /// Clicks on the plain chips, in both blocks.
    pub clicks: u32,
    /// The selected radio chip of each block: "a" or "b".
    pub selected: &'static str,
    pub dark_selected: &'static str,
    /// Whether each block's toggleable chip is on.
    pub bold: bool,
    pub dark_bold: bool,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), clicks: 0, selected: "a", dark_selected: "a", bold: false, dark_bold: false } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: a plain chip, a chip drawn selected and a toggleable chip, then a group of two
/// radio chips and a disabled selected chip.
fn block(s: &State, cx: &Cx<State>, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let (sel, bold) = if dark { (s.dark_selected, s.dark_bold) } else { (s.selected, s.bold) };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    col().w_full().h(96.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(row().gap(8.0)
            .child(chip(s, cx, t, k("chip_a", "dark_chip_a"), String::from("Default"), false, true, |s: &mut State| s.clicks += 1))
            .child(chip(s, cx, t, k("chip_selected", "dark_chip_selected"), "Selected", true, true, |s: &mut State| s.clicks += 1))
            .child(toggleable_chip(s, cx, t, k("tchip", "dark_tchip"), "Bold", bold, true,
                if dark { |s: &mut State| s.dark_bold = !s.dark_bold } else { |s: &mut State| s.bold = !s.bold })))
        .child(row().gap(8.0)
            .child(radio_button_chip(s, cx, t, k("rchip_a", "dark_rchip_a"), "Day", sel == "a", true,
                if dark { |s: &mut State| s.dark_selected = "a" } else { |s: &mut State| s.selected = "a" }))
            .child(radio_button_chip(s, cx, t, k("rchip_b", "dark_rchip_b"), format!("W{}", "eek"), sel == "b", true,
                if dark { |s: &mut State| s.dark_selected = "b" } else { |s: &mut State| s.selected = "b" }))
            .child(chip(s, cx, t, k("chip_disabled", "dark_chip_disabled"), "Off", true, false, |_| {})))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, cx, false)).child(block(s, cx, true))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the chip.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "chips";
    const SIZE: (f32, f32) = (320.0, 192.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("chip_a_hovered", |s| force(s, "chip_a", hovered())),
        ("chip_a_pressed", |s| force(s, "chip_a", pressed())),
        ("chip_selected_hovered", |s| force(s, "chip_selected", hovered())),
        ("rchip_b_pressed", |s| force(s, "rchip_b", pressed())),
        ("dark_chip_a_hovered", |s| force(s, "dark_chip_a", hovered())),
        ("dark_chip_a_pressed", |s| force(s, "dark_chip_a", pressed())),
        ("dark_rchip_b_pressed", |s| force(s, "dark_rchip_b", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks".into(), self.clicks.into());
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
        into.insert("bold".into(), self.bold.into());
        into.insert("dark_bold".into(), self.dark_bold.into());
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

    /// A chip is a pill at least 72 x 28 pt: its radius reaches half its height, which Rune clamps
    /// it to when it draws, as Compose clamps a 100% corner.
    #[test]
    fn a_chip_is_a_pill_of_at_least_72_by_28() {
        let mut rt = runtime::<State>();
        rt.frame(0.0);
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("chip_a")).unwrap();
        assert!(e.rect[2] >= 72.0 && e.rect[3] >= 28.0, "{:?}", e.rect);
        assert!(e.radius >= e.rect[3] / 2.0, "a pill: {} for a height of {}", e.radius, e.rect[3]);
    }

    /// As every Ruwel button: Space shows the press, repeats do nothing, the release activates once,
    /// and Tab while the key is down ends the press without activating.
    #[test]
    fn space_and_enter_activate_a_chip_once_on_release() {
        let mut rt = runtime::<State>();
        for _ in 0..3 { rt.key(key("Tab")); settle(&mut rt); }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("tchip"));
        rt.key(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.bold, rt.state.ix.pressed.as_deref()), (false, Some("tchip")), "Space down presses and does not toggle");
        for _ in 0..3 { rt.repeat_key(key("Space")); settle(&mut rt); }
        rt.key_up(key("Space")); settle(&mut rt);
        assert!(rt.state.bold, "the release toggles once");
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Enter")); settle(&mut rt);
        rt.key_up(key("Enter")); settle(&mut rt);
        assert_eq!(rt.state.selected, "b", "Enter selects Week on release");
        rt.key(key("Space")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.selected, rt.state.clicks), ("b", 0), "Tab ends the press: nothing happens");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_chip_a"), "and Tab skips the disabled chip");
    }
}
