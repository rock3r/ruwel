//! Text fields: Ruwel's `TextField` in its states, a light block and a dark block, the same layout
//! and keys as the Jewel oracle's `TextFieldsFixture.kt`. Each block has two rows of three fields:
//! a field with text, an empty field with a placeholder and a disabled field; then a read-only
//! field, a field with the error outline and one with the warning outline (#444). Return in a
//! field with text counts a submit. Scenarios:
//! `scenarios/text_fields/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col, row};
use ruwel::text_field::{Outline, TextField};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};

/// The fields of one block, in order: key, initial text, placeholder, enabled, read-only, outline.
const FIELDS: [(&str, &str, &str, bool, bool, Outline); 6] = [
    ("text", "Text", "", true, false, Outline::None),
    ("empty", "", "Placeholder", true, false, Outline::None),
    ("disabled", "Disabled", "", false, false, Outline::None),
    ("read_only", "Read-only", "", true, true, Outline::None),
    ("error", "Error", "", true, false, Outline::Error),
    ("warning", "Warning", "", true, false, Outline::Warning),
];
const WIDTH: f32 = 104.0;

pub struct State {
    pub ix: Ix,
    /// The light block's fields, then the dark block's, in the order of [`FIELDS`].
    pub edits: Vec<TextEdit>,
    /// Returns pressed in the fields with text, light and dark (`on_submit`).
    pub submits: u32,
}
impl Default for State {
    fn default() -> Self {
        let edits = (0..2).flat_map(|_| FIELDS.iter().map(|f| TextEdit::new(f.1))).collect();
        State { ix: Ix::default(), edits, submits: 0 }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn key(dark: bool, name: &str) -> String { if dark { format!("dark_{name}") } else { name.to_owned() } }

fn block(s: &State, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let base = if dark { FIELDS.len() } else { 0 };
    let field = |i: usize| {
        let (name, _, placeholder, enabled, read_only, outline) = FIELDS[i];
        let n = base + i;
        let f = TextField::new(key(dark, name)).placeholder(placeholder).enabled(enabled).read_only(read_only).outline(outline)
            .on_edit(move |s: &mut State| &mut s.edits[n]);
        let f = if name == "text" { f.on_submit(|s: &mut State, _| s.submits += 1) } else { f };
        f.view(s, t, &s.edits[n]).w(WIDTH).min_w(WIDTH)
    };
    // The rows align their fields to the top, as the oracle's Rows do.
    let line = |from: usize| row().gap(8.0).items_start().child(field(from)).child(field(from + 1)).child(field(from + 2));
    col().w_full().h(88.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).child(line(0)).child(line(3))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // As in the other fixtures with fields: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false)).child(block(s, true))
}

impl Spec for State {
    const NAME: &'static str = "text_fields";
    const SIZE: (f32, f32) = (352.0, 176.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("submits".into(), self.submits.into());
        for (dark, edits) in [(false, &self.edits[..FIELDS.len()]), (true, &self.edits[FIELDS.len()..])] {
            for (f, e) in FIELDS.iter().zip(edits) {
                into.insert(format!("{}_text", key(dark, f.0)), e.text.clone().into());
                let (a, b) = e.range();
                into.insert(format!("{}_selection", key(dark, f.0)), vec![a, b].into());
            }
        }
    }
}
