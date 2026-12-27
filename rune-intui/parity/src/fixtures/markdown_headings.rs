//! Markdown headings: Ruwel's H1 to H6 in a light pane and a dark pane side by side, as the Jewel
//! oracle's `MarkdownHeadingsFixture.kt` lays them out.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, Scrolls, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "# Heading one\n\n## Two with `code`\n\n### Three with [a link](https://example.com)\n\n\
    #### Heading four\n\n##### Heading five\n\n###### Heading six";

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
    panes::<State>(|t, p| vec![markdown(s, cx, t, format!("{p}headings"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), |s: &mut State, url: &str| s.opened.push(url.to_owned()))])
}

impl Spec for State {
    const NAME: &'static str = "markdown_headings";
    const SIZE: (f32, f32) = (640.0, 496.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
