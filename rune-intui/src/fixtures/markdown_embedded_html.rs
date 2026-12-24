//! HTML in Markdown in a light pane and a dark pane, as the Jewel oracle's `MarkdownEmbeddedHtmlFixture.kt`
//! lays them out: aligned blocks, lists in lists, code, inline tags, an image, empty texts, and a disabled document.

use super::Spec;
use super::markdown_images::sized;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownExtension, Scrolls, markdown, markdown_with_images};
use serde_json::{Map, Value};

const DOCUMENT: &str = "<h1 align=\"center\">Centred</h1>\n\
    <p align=\"center\">A paragraph with <b>strong</b>, <i>emphasised</i> and <code>code</code> text, which wraps in its pane.</p>\n\
    <h3 align=\"right\">At the end</h3>\n\
    <p align=\"center\">An image <img src=\"64x40\" title=\"Picture\"> in it</p>\n\
    \n\
    An <a href=\"https://example.com/html\">HTML link</a>, <strong>strong with *both*</strong>,<br>a break and <kbd>Esc</kbd>.\n\
    \n\
    <ol>\n\
    \x20 <li>One</li>\n\
    \x20 <li>Two\n\
    \x20   <ul>\n\
    \x20     <li>Nested <em>item</em></li>\n\
    \x20   </ul>\n\
    \x20 </li>\n\
    \x20 <li><p>A paragraph</p><p>and another</p></li>\n\
    </ol>\n\
    <pre>\n\
    \x20 let a = 1;\n\
    \x20   let b = 2;\n\
    </pre>";
const MORE: &str = "- Markdown\n\
    \x20 <ol><li>HTML in it</li></ol>\n\
    \n\
    <pre align=\"right\">code\n\
    at the right</pre>\n\
    \n\
    <li>Alone</li>\n\
    \n\
    #\n\
    \n\
    After an empty heading";
const DISABLED: &str = "<p align=\"center\">Off, with <a href=\"https://example.com/off\">a link</a></p>\n\
    \n\
    <b></b>\n\
    \n\
    <div>Left out</div>\n\
    <p>After an empty paragraph</p>";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, more: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        let [document, more, disabled] = [DOCUMENT, MORE, DISABLED].map(|source| MarkdownDocument::parse_with(source, &[MarkdownExtension::Html]));
        State { ix: Ix::default(), scrolls: Scrolls::default(), document, more, disabled, opened: Vec::new() }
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
        markdown_with_images(s, cx, t, format!("{p}embedded"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open, &sized),
        markdown(s, cx, t, format!("{p}embedded_more"), &s.more, 296.0, true, &t.scrollbar.system_style(cx), open),
        markdown(s, cx, t, format!("{p}embedded_off"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_embedded_html";
    const SIZE: (f32, f32) = (640.0, 960.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
