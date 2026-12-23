//! Images of known sizes in Markdown paragraphs and in a heading, in a light pane and a dark pane, as the
//! Jewel oracle's `MarkdownImagesFixture.kt` lays them out: some fit their line, and the ones wider than
//! the pane are scaled down.

use super::Spec;
use super::markdown_text::panes;
use rune::{Color, Cx, El, el};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownImage, MarkdownImageContent, Scrolls, markdown_with_images};
use serde_json::{Map, Value};

const PARAGRAPHS: [&str; 11] = [
    "Text before ![](64x40 \"Small\") and after.",
    "![](400x60 \"Wide\")",
    "Text, then ![](400x30 \"Trailing\")",
    "![](400x30 \"Leading\") then text.",
    "![](48x24 \"Fits\") ![](592x40 \"Halved\")",
    "An image ![](8x8 \"Tiny\") lower than its line.",
    "One with ![](0x0 \"Nothing\") no width.",
    "![](297x20 \"Barely\")",
    "A link: [![](32x20 \"Linked\")](https://example.com/image).",
    "### Heading ![](24x32 \"Heading\")",
    "A link with [text ![](32x20 \"Inside\") and more](https://example.com/text).",
];

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(&PARAGRAPHS.join("\n\n")), opened: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

/// A blue box of the size that is the image's destination, such as `64x40`.
fn sized(image: MarkdownImage) -> Option<MarkdownImageContent> {
    let (w, h) = image.url.split_once('x')?;
    Some(MarkdownImageContent { size: (w.parse().ok()?, h.parse().ok()?), content: el().fill(Color::srgb(0x3574F0)) })
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
    panes::<State>(|t, p| vec![
        markdown_with_images(s, cx, t, format!("{p}images"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open, &sized),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_images";
    const SIZE: (f32, f32) = (640.0, 560.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
