//! Tinted icons: Ruwel's `Icons::of(key).tint(..)` (#539), the same layout and keys as the Jewel
//! oracle's `TintedIconsFixture.kt`, in a light block and a dark block: Refresh tinted white on a
//! blue square, Settings tinted red at 24 pt, Refresh tinted a half-transparent red, and Add with no
//! tint, which takes the theme's icon colours. Scenarios: `scenarios/tinted_icons/`.
use super::Spec;
use rune::{Color, Cx, El, col, el, row};
use ruwel::icons::AllIconsKeys;
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

fn block(s: &State, cx: &Cx<State>, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |name: &str| if dark { format!("dark_{name}") } else { name.to_owned() };
    let icon = |key, name: &str| s.icons.of(key).description(k(name));
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).center_y()
        .child(el().size(24.0, 24.0).fill(hex("#3574F0")).center()
            .child(icon(AllIconsKeys::Actions::Refresh, "tint_white").tint(Color::WHITE).view(cx, t).key(k("tint_white"))))
        .child(icon(AllIconsKeys::General::Settings, "tint_red").size(24.0).tint(hex("#DB3B4B")).view(cx, t).key(k("tint_red")))
        .child(icon(AllIconsKeys::Actions::Refresh, "tint_faded").tint(hex("#DB3B4B80")).view(cx, t).key(k("tint_faded")))
        .child(icon(AllIconsKeys::General::Add, "tint_none").view(cx, t).key(k("tint_none")))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(s, cx, false)).child(block(s, cx, true))
}

impl Spec for State {
    const NAME: &'static str = "tinted_icons";
    const SIZE: (f32, f32) = (160.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _: &mut Map<String, Value>) {}
}
