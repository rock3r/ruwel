//! Markdown lists: Ruwel's in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownListsFixture.kt` lays them out.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, Scrolls, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "1. One\n\
    2. Two, with words that wrap onto the item's second line\n\
    \x20  1. Roman\n\
    \x20     1. Letter\n\
    \x20     2. Letters [link](https://example.com/item)\n\
    \x20  2. Second roman\n\
    3. Three\n\
    \n\
    1) Loose\n\
    \n\
    \x20  Its second paragraph\n\
    \n\
    2) Loose too\n\
    \n\
    - Bullet with `code`\n\
    \x20 - Hollow\n\
    \x20   - Square\n\
    \n\
    9) Nine\n\
    10) Ten\n\
    11) Eleven\n\
    \n\
    5. ### Loose heading\n\
    \n\
    6. ### Another\n\
    \n\
    3) Before\n\
    4) Loose, for the definition after it\n\
    \n\
    \x20  [link]: https://example.com\n\
    5) After";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(DOCUMENT), opened: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    panes::<State>(|t, p| vec![markdown(s, cx, t, format!("{p}lists"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), |s: &mut State, url: &str| s.opened.push(url.to_owned()))])
}

impl Spec for State {
    const NAME: &'static str = "markdown_lists";
    const SIZE: (f32, f32) = (640.0, 644.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
