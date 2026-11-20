//! Text areas: Ruwel's `TextArea` in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `TextAreasFixture.kt`. Each block has three 104 by 64 point areas: one with two
//! lines of text, an empty one with a placeholder, and one with the error outline (#444).
//! Scenarios: `scenarios/text_areas/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col, row};
use ruwel::text_field::{Outline, TextArea};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};

/// The areas of one block, in order: key, initial text, placeholder, outline.
const AREAS: [(&str, &str, &str, Outline); 3] = [
    ("area_text", "First line\nSecond", "", Outline::None),
    ("area_empty", "", "Notes", Outline::None),
    ("area_error", "Too short", "", Outline::Error),
];
const SIZE: (f32, f32) = (104.0, 64.0);

pub struct State {
    pub ix: Ix,
    /// The light block's areas, then the dark block's, in the order of [`AREAS`].
    pub edits: Vec<TextEdit>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), edits: (0..2).flat_map(|_| AREAS.iter().map(|a| TextEdit::new(a.1))).collect() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn key(dark: bool, name: &str) -> String { if dark { format!("dark_{name}") } else { name.to_owned() } }

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let base = if dark { AREAS.len() } else { 0 };
    let mut r = row().w_full().h(88.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start();
    for (i, (name, _, placeholder, outline)) in AREAS.iter().enumerate() {
        let n = base + i;
        let area = TextArea::new(key(dark, name)).placeholder(*placeholder).outline(*outline)
            .on_edit(move |s: &mut State| &mut s.edits[n]).view(t, scale, &s.edits[n]);
        r = r.child(area.w(SIZE.0).min_w(SIZE.0).h(SIZE.1));
    }
    r
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the other fixtures with fields: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "text_areas";
    const SIZE: (f32, f32) = (352.0, 176.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (dark, edits) in [(false, &self.edits[..AREAS.len()]), (true, &self.edits[AREAS.len()..])] {
            for (a, e) in AREAS.iter().zip(edits) {
                into.insert(format!("{}_text", key(dark, a.0)), e.text.clone().into());
            }
        }
    }
}
