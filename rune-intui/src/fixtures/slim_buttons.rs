//! Slim buttons: Ruwel's slim default and outlined buttons in a light block and a dark block, the same
//! layout and keys as the Jewel oracle's `SlimButtonsFixture.kt`. Scenarios: `scenarios/slim_buttons/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ButtonKind, ComponentState, HasIx, Ix, Theme, button};
use serde_json::{Map, Value};

/// Each enabled button counts its clicks.
#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub clicks_ok: u32,
    pub clicks_cancel: u32,
    pub dark_clicks_ok: u32,
    pub dark_clicks_cancel: u32,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: an enabled slim default and slim outlined button, then a disabled pair.
fn block(s: &State, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    col().w_full().h(80.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(row().gap(8.0)
            .child(button(s, t, k("slim_ok", "dark_slim_ok"), "OK", ButtonKind::SlimDefault, true,
                if dark { |s: &mut State| s.dark_clicks_ok += 1 } else { |s: &mut State| s.clicks_ok += 1 }))
            .child(button(s, t, k("slim_cancel", "dark_slim_cancel"), "Cancel", ButtonKind::SlimOutlined, true,
                if dark { |s: &mut State| s.dark_clicks_cancel += 1 } else { |s: &mut State| s.clicks_cancel += 1 })))
        .child(row().gap(8.0)
            .child(button(s, t, k("slim_ok_disabled", "dark_slim_ok_disabled"), "OK", ButtonKind::SlimDefault, false, |_| {}))
            .child(button(s, t, k("slim_cancel_disabled", "dark_slim_cancel_disabled"), "Cancel", ButtonKind::SlimOutlined, false, |_| {})))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false)).child(block(s, true))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the button.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "slim_buttons";
    const SIZE: (f32, f32) = (240.0, 160.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("slim_ok_hovered", |s| force(s, "slim_ok", hovered())),
        ("slim_ok_pressed", |s| force(s, "slim_ok", pressed())),
        ("slim_cancel_hovered", |s| force(s, "slim_cancel", hovered())),
        ("slim_cancel_pressed", |s| force(s, "slim_cancel", pressed())),
        ("dark_slim_ok_hovered", |s| force(s, "dark_slim_ok", hovered())),
        ("dark_slim_ok_pressed", |s| force(s, "dark_slim_ok", pressed())),
        ("dark_slim_cancel_hovered", |s| force(s, "dark_slim_cancel", hovered())),
        ("dark_slim_cancel_pressed", |s| force(s, "dark_slim_cancel", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks_slim_ok".into(), self.clicks_ok.into());
        into.insert("clicks_slim_cancel".into(), self.clicks_cancel.into());
        into.insert("clicks_dark_slim_ok".into(), self.dark_clicks_ok.into());
        into.insert("clicks_dark_slim_cancel".into(), self.dark_clicks_cancel.into());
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

    /// The slim buttons take Jewel's slim metrics: a 60 x 24 minimum, so OK is 60 pt wide and
    /// both are 24 pt tall, where the regular buttons are at least 72 x 28.
    #[test]
    fn slim_buttons_take_the_slim_size() {
        let mut rt = runtime::<State>();
        rt.frame(0.0);
        let size = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| (e.rect[2], e.rect[3])).unwrap();
        assert_eq!(size("slim_ok"), (60.0, 24.0));
        assert_eq!(size("dark_slim_cancel").1, 24.0);
    }

    /// As every Ruwel button: Space goes down and shows the press, repeats do nothing, the release
    /// clicks once, and Tab while the key is down ends the press without a click.
    #[test]
    fn space_and_enter_click_a_slim_button_once_on_release() {
        let mut rt = runtime::<State>();
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.clicks_ok, rt.state.ix.pressed.as_deref()), (0, Some("slim_ok")), "Space down presses and does not click");
        for _ in 0..3 { rt.repeat_key(key("Space")); settle(&mut rt); }
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.clicks_ok, rt.state.ix.pressed.as_deref()), (1, None), "the release clicks once");
        rt.key(key("Space")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        assert_eq!((rt.state.ix.focused.as_deref(), rt.state.ix.pressed.as_deref()), (Some("slim_cancel"), None), "Tab ends the press");
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.clicks_ok, rt.state.clicks_cancel), (1, 0), "the release clicks nothing");
        rt.key(key("Enter")); settle(&mut rt);
        rt.key_up(key("Enter")); settle(&mut rt);
        assert_eq!(rt.state.clicks_cancel, 1, "Enter clicks the outlined slim button on release");
    }
}
