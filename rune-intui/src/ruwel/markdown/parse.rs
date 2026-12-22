//! Markdown source to blocks: pulldown-cmark's CommonMark events, gathered into the blocks and the
//! inline runs that the view draws. Jewel does the same with commonmark-java (`MarkdownProcessor`).
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::ops::Range;

/// A parsed Markdown document. Parse it once, when its source changes, and keep it in the app's
/// state: the view reads it every frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkdownDocument { pub(super) blocks: Vec<Block> }

/// One top-level block.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    Paragraph(Inlines),
    /// A heading of level 1 to 6.
    Heading(u8, Inlines),
}

/// A block's text as it is drawn, its styled runs in order, and its links.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Inlines { pub text: String, pub runs: Vec<Run>, pub links: Vec<LinkRun> }

/// The styles of a range of bytes. Styles add up, as `***both***` is italic and bold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run { pub range: Range<usize>, pub emphasis: bool, pub strong: bool, pub code: bool, pub link: bool }

/// A link's range of bytes and its destination.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LinkRun { pub range: Range<usize>, pub url: String }

impl MarkdownDocument {
    /// Parses `source` as CommonMark. It keeps the paragraphs and the headings at the top level:
    /// lists, quotes, code blocks, rules, HTML and images are not drawn yet (#422).
    pub fn parse(source: &str) -> MarkdownDocument {
        let mut blocks = Vec::new();
        let mut open: Option<Builder> = None;
        // How many blocks not drawn yet are open around the event: their paragraphs are theirs.
        let mut skipped = 0usize;
        for event in Parser::new(source) {
            match event {
                Event::Start(Tag::Paragraph | Tag::Heading { .. }) if skipped == 0 => open = Some(Builder::default()),
                Event::End(TagEnd::Paragraph) if skipped == 0 => blocks.extend(open.take().map(|b| Block::Paragraph(b.inlines))),
                Event::End(TagEnd::Heading(level)) if skipped == 0 => blocks.extend(open.take().map(|b| Block::Heading(level as u8, b.inlines))),
                Event::Start(tag) if is_container(&tag) => skipped += 1,
                Event::End(tag) if is_container_end(&tag) => skipped -= 1,
                other => if let Some(b) = &mut open { b.push(other) },
            }
        }
        // A paragraph that held only an image, which is not drawn yet, has nothing to draw.
        blocks.retain(|b| match b { Block::Paragraph(i) | Block::Heading(_, i) => !i.text.is_empty() });
        MarkdownDocument { blocks }
    }
}

fn is_container(tag: &Tag) -> bool { matches!(tag, Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::CodeBlock(_) | Tag::HtmlBlock) }
fn is_container_end(tag: &TagEnd) -> bool { matches!(tag, TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::CodeBlock | TagEnd::HtmlBlock) }

/// The inlines of the open block, and the styles open around the next text.
#[derive(Default)]
struct Builder { inlines: Inlines, emphasis: usize, strong: usize, image: usize, link: Option<(usize, String)> }

impl Builder {
    fn push(&mut self, event: Event) {
        match event {
            Event::Start(Tag::Emphasis) => self.emphasis += 1,
            Event::End(TagEnd::Emphasis) => self.emphasis -= 1,
            Event::Start(Tag::Strong) => self.strong += 1,
            Event::End(TagEnd::Strong) => self.strong -= 1,
            Event::Start(Tag::Image { .. }) => self.image += 1,
            Event::End(TagEnd::Image) => self.image -= 1,
            Event::Start(Tag::Link { dest_url, .. }) => self.link = Some((self.inlines.text.len(), dest_url.into_string())),
            Event::End(TagEnd::Link) => if let Some((start, url)) = self.link.take() {
                let end = self.inlines.text.len();
                if start < end { self.inlines.links.push(LinkRun { range: start..end, url }) }
            },
            Event::Text(t) => self.text(&t, false),
            Event::Code(t) => self.text(&t, true),
            // Jewel draws a soft break as a space (`renderSoftLineBreak`).
            Event::SoftBreak => self.text(" ", false),
            Event::HardBreak => self.text("\n", false),
            _ => {}
        }
    }

    fn text(&mut self, t: &str, code: bool) {
        if self.image > 0 || t.is_empty() { return }
        let start = self.inlines.text.len();
        self.inlines.text.push_str(t);
        let run = Run { range: start..self.inlines.text.len(), emphasis: self.emphasis > 0, strong: self.strong > 0, code, link: self.link.is_some() };
        if run.emphasis || run.strong || run.code || run.link { self.inlines.runs.push(run) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(source: &str) -> Inlines {
        match MarkdownDocument::parse(source).blocks.as_slice() { [Block::Paragraph(i)] => i.clone(), other => panic!("{other:?}") }
    }

    /// Nested styles add up on the same text, and a link keeps the styles inside it.
    #[test]
    fn nested_inlines_add_up() {
        let i = only("***both*** [the **full** list](https://example.com/list)");
        assert_eq!(i.text, "both the full list");
        let both = &i.runs[0];
        assert_eq!((&i.text[both.range.clone()], both.emphasis, both.strong), ("both", true, true));
        let full = i.runs.iter().find(|r| &i.text[r.range.clone()] == "full").unwrap();
        assert!(full.strong && full.link);
        assert_eq!(i.links, [LinkRun { range: 5..18, url: "https://example.com/list".into() }]);
    }

    /// Paragraphs inside a block that is not drawn yet do not leak out as top-level paragraphs, and an
    /// image on its own leaves no empty paragraph.
    #[test]
    fn a_skipped_block_keeps_its_paragraphs() {
        let d = MarkdownDocument::parse("before\n\n> quoted\n>\n> - item\n\n![an image](cat.png)\n\n```\ncode\n```\n\nafter");
        let texts: Vec<&str> = d.blocks.iter().map(|b| match b { Block::Paragraph(i) | Block::Heading(_, i) => i.text.as_str() }).collect();
        assert_eq!(texts, ["before", "after"]);
    }
}
