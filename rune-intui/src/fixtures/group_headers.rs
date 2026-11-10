//! Group headers: Ruwel's group header in a light block and a dark block, each with a header, a
//! header with a start and an end component, and a disabled header, the same layout and keys as
//! the Jewel oracle's `GroupHeadersFixture.kt`. The start and end components are plain coloured
//! squares on both sides.

use super::Spec;
use rune::{Cx, El, col, el};
use ruwel::{HasIx, Ix, Theme, group_header};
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
    let square = |size: f32, hex: &str| el().size(size, size).fill(rune::color::hex(hex).unwrap());
    col().w_full().h(96.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(group_header(t, "General", true, None, None).key(k("plain", "dark_plain")))
        .child(group_header(t, "Appearance", true, Some(square(16.0, "#3574F0")), Some(square(12.0, "#DB3B4B")))
            .key(k("slots", "dark_slots")))
        .child(group_header(t, "Advanced", false, None, None).key(k("off", "dark_off")))
}

pub fn view(_s: &State, _cx: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(false)).child(block(true))
}

impl Spec for State {
    const NAME: &'static str = "group_headers";
    const SIZE: (f32, f32) = (320.0, 192.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
