//! Markdown code blocks and rules: Ruwel's in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownCodeFixture.kt` lays them out. One block is wider than its pane, and one document is
//! disabled.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use serde_json::{Map, Value};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, Scrolls, markdown};
use ruwel::theme::SystemScrollbars;

const DOCUMENT: &str = "Before\n\
    \n\
    ```text\n\
    fun main() {\n\
    \x20   println(\"Hello\")\n\
    }\n\
    ```\n\
    \n\
    \x20   let indented = \"a line of code that is wider than its pane\";\n\
    \x20   let short = 1;\n\
    \n\
    ***\n\
    \n\
    - In an item\n\
    \n\
    \x20 ```\n\
    \x20 code\n\
    \x20 ```\n\
    \x20 ---\n\
    \n\
    > ```\n\
    > quoted\n\
    > ```";
const DISABLED: &str = "```\nlet disabled = true;\n```\n\n---";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument,
    /// The host's scrollbar preferences, as in the `scroll_containers` fixture: the oracle reads the host's.
    system: SystemScrollbars,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(DOCUMENT), disabled: MarkdownDocument::parse(DISABLED), system: SystemScrollbars::from_host() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    panes::<State>(|t, p| {
        let bar = &t.scrollbar.style_for(s.system);
        vec![
            markdown(s, cx, t, format!("{p}code"), &s.document, 296.0, true, bar, |_: &mut State, _: &str| {}),
            markdown(s, cx, t, format!("{p}code_off"), &s.disabled, 296.0, false, bar, |_: &mut State, _: &str| {}),
        ]
    })
}

impl Spec for State {
    const NAME: &'static str = "markdown_code";
    const SIZE: (f32, f32) = (640.0, 600.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _: &mut Map<String, Value>) {}
}
