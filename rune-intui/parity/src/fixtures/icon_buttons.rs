//! Icon buttons: Ruwel's icon button in a light block and a dark block, the same layout and keys as
//! the Jewel oracle's `IconButtonsFixture.kt`. Scenarios: `scenarios/icon_buttons/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::{AllIconsKeys, IconKey};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, icon_button};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Each enabled icon button's clicks, in the order of `CLICKED`.
    pub clicks: [u32; 4],
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: [0; 4] } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The enabled icon buttons, whose clicks the scenarios observe.
const CLICKED: [&str; 4] = ["ib_settings", "ib_refresh", "dark_ib_settings", "dark_ib_refresh"];

fn button(s: &State, t: &Theme, scale: f32, key: &'static str, label: impl Into<ruwel::Label>, icon: IconKey, enabled: bool) -> El {
    let on_click: fn(&mut State) = match key {
        "ib_settings" => |s| s.clicks[0] += 1,
        "ib_refresh" => |s| s.clicks[1] += 1,
        "dark_ib_settings" => |s| s.clicks[2] += 1,
        "dark_ib_refresh" => |s| s.clicks[3] += 1,
        _ => |_| {},
    };
    icon_button(s, t, &s.icons, scale, key, label, icon, enabled, on_click)
}

/// One theme's block: Settings and Refresh, then a disabled Run.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(button(s, t, scale, k("ib_settings", "dark_ib_settings"), "Settings", AllIconsKeys::General::Settings, true))
        // Built at run time, as an app builds a name from its data (#523), so the parity run covers
        // owned labels as well as literals.
        .child(button(s, t, scale, k("ib_refresh", "dark_ib_refresh"), format!("Re{}", "fresh"), AllIconsKeys::Actions::Refresh, true))
        .child(button(s, t, scale, k("ib_disabled", "dark_ib_disabled"), "Run", AllIconsKeys::Actions::Execute, false))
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
    const NAME: &'static str = "icon_buttons";
    const SIZE: (f32, f32) = (240.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("ib_settings_hovered", |s| force(s, "ib_settings", hovered())),
        ("ib_settings_pressed", |s| force(s, "ib_settings", pressed())),
        ("ib_refresh_hovered", |s| force(s, "ib_refresh", hovered())),
        ("dark_ib_settings_hovered", |s| force(s, "dark_ib_settings", hovered())),
        ("dark_ib_settings_pressed", |s| force(s, "dark_ib_settings", pressed())),
        ("dark_ib_refresh_hovered", |s| force(s, "dark_ib_refresh", hovered())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (key, n) in CLICKED.iter().zip(self.clicks) { into.insert(format!("clicks_{key}"), n.into()); }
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

    /// An icon button is Jewel's 24 x 24 minimum, with the 16 pt icon in its centre, and is named
    /// for accessibility tools by its label.
    #[test]
    fn an_icon_button_is_24_points_square_and_named_by_its_label() {
        let mut rt = runtime::<State>();
        rt.frame(0.0);
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ib_settings")).unwrap();
        assert_eq!((e.rect[2], e.rect[3], e.role, e.label.as_deref()), (24.0, 24.0, "button", Some("Settings")));
    }

    /// As every Ruwel button: Space goes down and shows the press, repeats do nothing, the release
    /// clicks once, Tab while the key is down ends the press without a click, and Tab skips the
    /// disabled icon button.
    /// Tab while Space holds the press ends the press at once, in the first frame after it, as
    /// Jewel shows it (`held_keys`, `real_ib_tab_while_held`): the pressed background doesn't fade.
    #[test]
    fn tab_while_space_is_down_ends_the_press_without_a_fade() {
        let mut rt = runtime::<State>();
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Space")); settle(&mut rt);
        rt.key(key("Tab"));
        // The clock where `settle` left it: a fade would not have moved yet.
        rt.frame(1.0 / 60.0);
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ib_settings")).unwrap();
        assert_eq!(e.fill.a, 0.0, "the pressed background is gone in the first frame");
    }

    #[test]
    fn space_and_enter_click_an_icon_button_once_on_release() {
        let mut rt = runtime::<State>();
        rt.key(key("Tab")); settle(&mut rt);
        rt.key(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.clicks[0], rt.state.ix.pressed.as_deref()), (0, Some("ib_settings")), "Space down presses and does not click");
        for _ in 0..3 { rt.repeat_key(key("Space")); settle(&mut rt); }
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!((rt.state.clicks[0], rt.state.ix.pressed.as_deref()), (1, None), "the release clicks once");
        rt.key(key("Space")); settle(&mut rt);
        rt.key(key("Tab")); settle(&mut rt);
        assert_eq!((rt.state.ix.focused.as_deref(), rt.state.ix.pressed.as_deref()), (Some("ib_refresh"), None), "Tab ends the press");
        rt.key_up(key("Space")); settle(&mut rt);
        assert_eq!(rt.state.clicks[..2], [1, 0], "the release clicks nothing");
        rt.key(key("Tab")); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_ib_settings"), "Tab skips the disabled icon button");
    }
}
