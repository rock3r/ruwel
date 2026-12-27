//! Circular progress indicators: Ruwel's 16-point and 32-point spinners in a light block and a dark
//! block, the same layout and keys as the Jewel oracle's `CircularProgressIndicatorsFixture.kt`. They
//! turn without end, so the fixture is clocked (#168): the poll hook keeps them at the frame clock,
//! and the scenario draws them at fixed times. Jewel's spinner has no semantics, so each one is keyed
//! and has no role or name.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Ix, Theme, circular_progress_indicator_at, circular_progress_indicator_big_at};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub clock_ms: f64 }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(dark: bool, clock_ms: f64) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    row().w_full().h(56.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).center_y()
        .child(circular_progress_indicator_at(t, clock_ms).key(k("cpi", "dark_cpi")))
        .child(circular_progress_indicator_big_at(t, clock_ms).key(k("cpi_big", "dark_cpi_big")))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(false, s.clock_ms)).child(block(true, s.clock_ms))
}

impl Spec for State {
    const NAME: &'static str = "circular_progress_indicators";
    const SIZE: (f32, f32) = (96.0, 112.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const CLOCKED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool { self.clock_ms = clock_ms; true }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
