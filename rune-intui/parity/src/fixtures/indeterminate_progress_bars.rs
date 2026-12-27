//! Indeterminate progress bars: Ruwel's indeterminate horizontal progress bar in a light block and a
//! dark block, each 240 points wide, the same layout and keys as the Jewel oracle's
//! `IndeterminateProgressBarsFixture.kt`. The highlight moves without end, so the fixture is clocked
//! (#168): the poll hook keeps the bars at the frame clock, and the scenario draws them at fixed
//! times. Jewel's bar has no semantics, so each bar is keyed and has no role or name.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Ix, Theme, indeterminate_horizontal_progress_bar_at};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub clock_ms: f64 }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(dark: bool, clock_ms: f64, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).center_y()
        .child(indeterminate_horizontal_progress_bar_at(t, 240.0, clock_ms, scale).key(if dark { "dark_ipb" } else { "ipb" }))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(false, s.clock_ms, scale)).child(block(true, s.clock_ms, scale))
}

impl Spec for State {
    const NAME: &'static str = "indeterminate_progress_bars";
    const SIZE: (f32, f32) = (264.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const CLOCKED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool { self.clock_ms = clock_ms; true }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
