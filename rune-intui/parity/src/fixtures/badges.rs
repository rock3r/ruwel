//! Badges: Ruwel's badge in a light block and a dark block, each with a clickable badge in the default
//! style (blue secondary), one badge in each other style that is not clickable, and a disabled
//! clickable badge, the same layout and keys as the Jewel oracle's `BadgesFixture.kt`.
//! Scenarios: `scenarios/badges/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Ix, Theme, badge, clickable_badge};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub clicked: u32 }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(s: &State, cx: &Cx<State>, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let b = &t.badge;
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).center_y()
        .child(clickable_badge(s, cx, t, k("b_new", "dark_b_new"), "New", &b.blue_secondary, true, |s: &mut State| s.clicked += 1))
        .child(badge(s, cx, t, k("b_blue", "dark_b_blue"), "Blue", &b.blue, true))
        .child(badge(s, cx, t, k("b_green", "dark_b_green"), "Green", &b.green, true))
        .child(badge(s, cx, t, k("b_green2", "dark_b_green2"), "Done", &b.green_secondary, true))
        .child(badge(s, cx, t, k("b_purple2", "dark_b_purple2"), "Beta", &b.purple_secondary, true))
        .child(badge(s, cx, t, k("b_gray2", "dark_b_gray2"), "Old", &b.gray_secondary, true))
        .child(clickable_badge(s, cx, t, k("b_off", "dark_b_off"), "Off", &b.blue_secondary, false, |_: &mut State| {}))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, cx, false)).child(block(s, cx, true))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the badge.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "badges";
    const SIZE: (f32, f32) = (420.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("new_hovered", |s| force(s, "b_new", hovered())),
        ("new_pressed", |s| force(s, "b_new", pressed())),
        ("dark_new_hovered", |s| force(s, "dark_b_new", hovered())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("clicked".into(), self.clicked.into()); }
}
