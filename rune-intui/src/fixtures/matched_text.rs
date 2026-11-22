//! Matched text: Ruwel's `search::matched_text` and `Content::matched_text` (#552), the same layout
//! and keys as the Jewel oracle's `MatchedTextFixture.kt`, in a light block and a dark block: a
//! checkbox whose label has one match, and a plain label with two. Scenarios: `scenarios/matched_text/`.
use super::Spec;
use rune::{Cx, El, col, el, row};
use ruwel::search::matched_text;
use ruwel::{Content, HasIx, Icons, Ix, Theme, checkbox_with};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub line_numbers: bool }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), line_numbers: true } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const CHECK: &str = "Show line numbers";
const LABEL: &str = "Editor font size";

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    // Jewel's checkbox wraps its slot in a `Row` of the default top alignment (#519).
    let slot = |c: &Content| row().items_start().child(c.matched_text(CHECK, std::slice::from_ref(&(5..9))));
    col().w_full().h(72.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(row().child(checkbox_with(s, t, &s.icons, scale, k("mt_check", "dark_mt_check"), CHECK, s.line_numbers, true,
            |s: &mut State| s.line_numbers = !s.line_numbers, slot)))
        .child(row().child(el().key(k("mt_label", "dark_mt_label")).child(matched_text(t, LABEL, &[0..2, 7..11]))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "matched_text";
    const SIZE: (f32, f32) = (240.0, 144.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("line_numbers".into(), self.line_numbers.into()); }
}
