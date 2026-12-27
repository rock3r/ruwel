//! Progress bars: Ruwel's horizontal progress bar in a light block and a dark block, each with an
//! empty bar, a bar at 30 % and a full bar, 120 points wide, the same layout and keys as the Jewel
//! oracle's `ProgressBarsFixture.kt`. Jewel's bar has no semantics, so each bar is keyed and has no
//! role or name.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Ix, Theme, horizontal_progress_bar};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).center_y()
        .child(horizontal_progress_bar(t, 0.0).w(120.0).key(k("pb_0", "dark_pb_0")))
        .child(horizontal_progress_bar(t, 0.3).w(120.0).key(k("pb_30", "dark_pb_30")))
        .child(horizontal_progress_bar(t, 1.0).w(120.0).key(k("pb_100", "dark_pb_100")))
}

pub fn view(_s: &State, _cx: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(false)).child(block(true))
}

impl Spec for State {
    const NAME: &'static str = "progress_bars";
    const SIZE: (f32, f32) = (432.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
