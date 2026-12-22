//! Markdown quotes: Ruwel's in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownQuotesFixture.kt` lays them out.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, Ix, MarkdownDocument, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "> A quote with **strong** text, `code` and [a link](https://example.com/quote) wraps like any paragraph.\n\
    >\n\
    > - An item\n\
    >   > A quote in it\n\
    >\n\
    > > Nested\n\
    >\n\
    > ### Heading\n\
    > ###### Heading six\n\
    \n\
    After";

pub struct State { pub ix: Ix, document: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), document: MarkdownDocument::parse(DOCUMENT), opened: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    panes::<State>(|t, p| vec![markdown(t, scale, format!("{p}quotes"), &s.document, 296.0, true, |s: &mut State, url: &str| s.opened.push(url.to_owned()))])
}

impl Spec for State {
    const NAME: &'static str = "markdown_quotes";
    const SIZE: (f32, f32) = (640.0, 364.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
