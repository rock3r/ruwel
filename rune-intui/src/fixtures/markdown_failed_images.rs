//! Markdown images that can't be shown (#648), in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownFailedImagesFixture.kt` has them: a link takes the place of each.

use super::Spec;
use super::markdown_images::sized;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownImage, MarkdownImageContent, Scrolls, markdown_with_images};
use serde_json::{Map, Value};

const PARAGRAPHS: [&str; 7] = [
    "Text before ![a cat](cat.png \"Cat\") and after.",
    "Without a text: ![](images/dog.png)",
    "*Emphasis ![a cat](cat.png)* and **bold ![a dog](dog.png)**.",
    "All of a link: [![](badge.png)](https://example.com/badge)",
    "In a link: [see ![a badge](badge.png) here](https://example.com/text).",
    "### Heading ![a cat](cat.png)",
    "Next to one: ![](40x24 \"Shown\") ![a cat that did not load, with a text on two lines](cat.png)",
];
const DISABLED: &str = "Disabled: ![a cat](cat.png)";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(&PARAGRAPHS.join("\n\n")), disabled: MarkdownDocument::parse(DISABLED), opened: Vec::new() }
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
    let images = |image: MarkdownImage| sized(image).or_else(|| Some(MarkdownImageContent::failed()));
    panes::<State>(|t, p| vec![
        markdown_with_images(s, cx, t, format!("{p}failing"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open, &images),
        markdown_with_images(s, cx, t, format!("{p}failing_off"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open, &images),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_failed_images";
    const SIZE: (f32, f32) = (640.0, 344.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
