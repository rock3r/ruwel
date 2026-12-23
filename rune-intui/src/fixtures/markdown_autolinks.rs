//! Markdown with the autolinks extension in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownAutolinksFixture.kt` lays them out, and a disabled document.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownExtension, Scrolls, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "See https://example.com/docs.\n\n\
    In brackets (https://example.com/a_(b)), then text.\n\n\
    Write to me@example.com.\n\n\
    Not www.example.com or `https://example.com`.\n\n\
    [https://example.com/text](https://example.com/opened)\n\n\
    **https://example.com/a?b=c&amp;d=e**\n\n\
    A long one wraps: https://example.com/getting-started-with-the-renderer";
const DISABLED: &str = "Off: https://example.com";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse_with(DOCUMENT, &[MarkdownExtension::Autolinks]), disabled: MarkdownDocument::parse_with(DISABLED, &[MarkdownExtension::Autolinks]), opened: Vec::new() }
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
        markdown(s, cx, t, format!("{p}auto"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open),
        markdown(s, cx, t, format!("{p}auto_off"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_autolinks";
    const SIZE: (f32, f32) = (640.0, 320.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
