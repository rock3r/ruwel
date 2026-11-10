//! Dividers: Ruwel's divider in a light block and a dark block, each with a horizontal divider, a
//! vertical one, one with a start indent, and one with its own thickness and colour, the same
//! layout and keys as the Jewel oracle's `DividersFixture.kt`.
//!
//! Jewel hides a divider from accessibility tools, and the oracle wraps each one in a tagged box
//! that fits it exactly. Each divider here sits in a keyed element of the same size.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{DividerLook, HasIx, Ix, Orientation, Theme, divider, divider_with};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A divider in a keyed element that wraps it, as the oracle's tagged `Box`.
fn keyed(key: &'static str, d: El) -> El { row().key(key).child(d) }

fn block(dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let blue = rune::color::hex("#3574F0").unwrap();
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).center_y()
        .child(keyed(k("h", "dark_h"), divider(t, Orientation::Horizontal).w(64.0)))
        .child(keyed(k("v", "dark_v"), divider(t, Orientation::Vertical).h(24.0)))
        .child(keyed(k("indent", "dark_indent"),
            divider_with(t, Orientation::Horizontal, DividerLook { start_indent: Some(8.0), ..Default::default() }).w(64.0)))
        .child(keyed(k("thick", "dark_thick"),
            divider_with(t, Orientation::Horizontal, DividerLook { color: Some(blue), thickness: Some(3.0), ..Default::default() }).w(64.0)))
}

pub fn view(_s: &State, _cx: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(false)).child(block(true))
}

impl Spec for State {
    const NAME: &'static str = "dividers";
    const SIZE: (f32, f32) = (320.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
