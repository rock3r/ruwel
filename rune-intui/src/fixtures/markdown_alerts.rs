//! Markdown with the GitHub alerts extension in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownAlertsFixture.kt` lays them out, and a disabled document.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownExtension, Scrolls, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "> [!NOTE]\n\
    > A note with `code` and [a link](https://example.com/note) that wraps onto a second line.\n\
    \n\
    > [!tip]\n\
    > 1. One\n\
    > 2. Two\n\
    \n\
    > [!IMPORTANT]\n\
    >\n\
    > ### Heading\n\
    > Text\n\
    \n\
    > [!WARNING]\n\
    > > A quote\n\
    \n\
    > [!CAUTION]\n\
    > ```\n\
    > let a = 1;\n\
    > ```\n\
    \n\
    >[!NOTE]\n\
    > Not an alert";
const DISABLED: &str = "> [!NOTE]\n> Off, with `code`";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse_with(DOCUMENT, &[MarkdownExtension::Alerts]), disabled: MarkdownDocument::parse_with(DISABLED, &[MarkdownExtension::Alerts]), opened: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
    panes::<State>(|t, p| vec![
        markdown(s, cx, t, format!("{p}alerts"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open),
        markdown(s, cx, t, format!("{p}alerts_off"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_alerts";
    const SIZE: (f32, f32) = (640.0, 700.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
