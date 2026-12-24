//! Markdown whose text can be selected: Ruwel's in a light pane and a dark pane, with a heading, a paragraph that
//! wraps, a list, a quote and a code block, as the Jewel oracle's `MarkdownSelectionFixture.kt` lays them out.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownContents, MarkdownDocument, Scrolls, markdown_with};
use serde_json::{Map, Value};

const DOCUMENT: &str = "## A heading\n\n\
    A paragraph wraps onto a second line, with *emphasis*, **strong text**, `code` and [a link](https://example.com).\n\n\
    1. First item\n2. Second item\n\n\
    > A quote\n\n\
    ```\nlet a = 1;\nlet b = 2;\n```\n\n\
    The end";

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
    panes::<State>(|t, p| {
        let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
        let contents = MarkdownContents { selectable: true, ..Default::default() };
        vec![markdown_with(s, cx, t, format!("{p}selection"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open, contents)]
    })
}

impl Spec for State {
    const NAME: &'static str = "markdown_selection";
    const SIZE: (f32, f32) = (640.0, 360.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
