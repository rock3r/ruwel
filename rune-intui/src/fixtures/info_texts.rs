//! Info texts: Ruwel's info text in a light block and a dark block, each with a short info text,
//! one that wraps in a 160-point column and a word that is too long for its 60 points (#851), the same layout and keys as the Jewel oracle's
//! `InfoTextsFixture.kt`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Ix, Theme, info_text};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const SHORT: &str = "Saved 2 minutes ago";
const WRAPPED: &str = "Changes apply after the IDE restarts, in every open project.";
const WORD: &str = "Configurations";

fn block(dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    // Each text in a keyed row named by the text, as the oracle tags the text's own node, which has
    // the text as its name and no role. The block
    // aligns its children to the top, as the oracle's Row does.
    row().w_full().h(72.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).items_start()
        .child(row().key(k("short", "dark_short")).label(SHORT).child(info_text(t, scale, SHORT)))
        .child(row().key(k("wrapped", "dark_wrapped")).label(WRAPPED).w(160.0).child(info_text(t, scale, WRAPPED).w(160.0)))
        .child(row().key(k("word", "dark_word")).label(WORD).w(60.0).child(info_text(t, scale, WORD).w(60.0)))
}

pub fn view(_s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(false, scale)).child(block(true, scale))
}

impl Spec for State {
    const NAME: &'static str = "info_texts";
    const SIZE: (f32, f32) = (396.0, 144.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
