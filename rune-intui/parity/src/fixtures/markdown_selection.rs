//! Markdown whose text can be selected: Ruwel's in a light pane and a dark pane, with a heading, a paragraph that
//! wraps, a list, a quote and a code block, as the Jewel oracle's `MarkdownSelectionFixture.kt` lays them out. A right press opens the text menu.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::text_context_menu::{HasTextMenu, TextMenuState, text_context_menu};
use ruwel::{HasIx, HasScrolls, Icons, Ix, MarkdownContents, MarkdownDocument, Scrolls, Theme, markdown_with_menu};
use serde_json::{Map, Value};
use std::sync::Arc;

const DOCUMENT: &str = "## A heading\n\n\
    A paragraph wraps onto a second line, with *emphasis*, **strong text**, `code` and [a link](https://example.com).\n\n\
    1. First item\n2. Second item\n\n\
    > A quote\n\n\
    ```\nlet a = 1;\nlet b = 2;\n```\n\n\
    The end";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, icons: Icons, text_menu: TextMenuState<State>, opened: Vec<String> }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(DOCUMENT), icons: Icons::new(Arc::new(|| {})).blocking(), text_menu: TextMenuState::default(), opened: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasTextMenu for State {
    fn text_menu(&self) -> &TextMenuState<State> { &self.text_menu }
    fn text_menu_mut(&mut self) -> &mut TextMenuState<State> { &mut self.text_menu }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    let root = panes::<State>(|t, p| {
        let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
        let contents = MarkdownContents { selectable: true, ..Default::default() };
        vec![markdown_with_menu(s, cx, t, format!("{p}selection"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open, contents)]
    });
    match text_context_menu(cx, s, &Theme::light(), &s.icons) { Some(menu) => root.child(menu), None => root }
}

impl Spec for State {
    const NAME: &'static str = "markdown_selection";
    const SIZE: (f32, f32) = (640.0, 360.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
