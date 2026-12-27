//! A long Markdown document that builds only the blocks in view: Ruwel's `lazy_markdown` in a light pane and a dark
//! pane, in a vertical container with an always visible scrollbar, as the Jewel oracle's `MarkdownLazyFixture.kt` lays
//! them out. A press on the strip under a pane's document makes the document narrower.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El, el};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, LazyMarkdownContents, MarkdownDocument, ScrollKeys, Scrolls, lazy_markdown, vertically_scrollable_container};
use serde_json::{Map, Value};

const PARTS: usize = 40;

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, narrow: bool }
impl Default for State {
    fn default() -> Self {
        let part = |n| format!("## Part {n}\n\nParagraph {n} wraps onto a second line, with *emphasis*, `code` and some more words after them.\n\n{n}. Item {n}\n\n> Quote {n}\n\n```\nlet a = {n};\n```\n\n");
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(&(1..=PARTS).map(part).collect::<String>()), narrow: false }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    panes::<State>(|t, p| {
        let style = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
        let contents = LazyMarkdownContents { selectable: true, ..Default::default() };
        let document = lazy_markdown(cx, t, format!("{p}lazy"), &s.document, if s.narrow { 200.0 } else { 270.0 }, true, &style, |_: &mut State, _: &str| {}, contents);
        let keys = ScrollKeys { container: format!("{p}lazy_view").into(), content: format!("{p}lazy_content").into(), scrollbar: format!("{p}lazy_scrollbar").into() };
        vec![
            vertically_scrollable_container(s, cx, t, cx.env().scale, keys, &style, document).w(296.0).h(300.0),
            el().role("none").size(296.0, 20.0).on_press(|s: &mut State| s.narrow = true),
        ]
    })
}

impl Spec for State {
    const NAME: &'static str = "markdown_lazy";
    const SIZE: (f32, f32) = (640.0, 360.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("narrow".into(), self.narrow.into()); }
}
