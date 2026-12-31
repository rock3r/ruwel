//! Glyph offsets: plain body texts, one per keyed row, chosen so that the letter r starts at many
//! different fractions of a pixel along the line: alone, after an E, doubled, in a run of eight, and
//! inside longer words. Ruwel's every r draws about 0.26 px left of Jewel's while its E matches
//! (#449); comparing each r's ink across these rows tells a constant shift in how the glyph is
//! drawn from one that depends on where the pen falls. Light theme only, rows on whole pixels, the
//! same layout and keys as the Jewel oracle's `GlyphOffsetsFixture.kt`.

use super::Spec;
use rune::{Cx, El, col, row, text};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The texts and their keys, top to bottom.
pub const TEXTS: &[(&str, &str)] = &[
    ("glyph_r", "r"),
    ("glyph_E", "E"),
    ("glyph_er", "Er"),
    ("glyph_err", "Err"),
    ("glyph_error", "Error"),
    ("glyph_rrrrrrrr", "rrrrrrrr"),
    ("glyph_terror", "Terror"),
    ("glyph_mirror", "Mirror"),
];

pub fn view(_s: &State, _cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // Each text in a keyed row named by the text, as the oracle tags the text's own node. Rows are
    // 20 points high and start 8 points in, so every line starts on a whole pixel at 1x and 2x.
    let mut rows = col().w_full().h_full().fill(t.global_colors.panel_background).padding(8.0);
    for &(key, label) in TEXTS {
        rows = rows.child(row().h(20.0).items_start()
            .child(row().key(key).label(label)
                .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))));
    }
    rows
}

impl Spec for State {
    const NAME: &'static str = "glyph_offsets";
    const SIZE: (f32, f32) = (200.0, 176.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
