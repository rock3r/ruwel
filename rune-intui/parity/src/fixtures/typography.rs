//! Typography: Jewel's showcase Typography page, as the Jewel oracle's `TypographyFixture.kt` has
//! it, light theme only, the same layout and keys: the showcase's own page
//! (`ruwel_showcase::typography`), without its scrolling container, in a window tall enough for
//! the long text.
use super::Spec;
use rune::{Cx, El, col};
use ruwel::{HasIx, Icons, Ix, Theme};
use ruwel_showcase::typography;
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub long: bool }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), long: false } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0)
        .child(typography::page(s, t, &s.icons, cx.env().scale, s.long, |s: &mut State| s.long = !s.long))
}

impl Spec for State {
    const NAME: &'static str = "typography";
    const SIZE: (f32, f32) = (900.0, 880.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("long".into(), self.long.into()); }
}
