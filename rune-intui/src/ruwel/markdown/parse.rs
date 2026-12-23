//! Markdown source to blocks: pulldown-cmark's CommonMark events, gathered into the blocks and the
//! inline runs that the view draws. Jewel does the same with commonmark-java (`MarkdownProcessor`).
use super::blanks::Blanks;
use pulldown_cmark::{CodeBlockKind, Event, OffsetIter, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// A parsed Markdown document. Parse it once, when its source changes, and keep it in the app's
/// state: the view reads it every frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkdownDocument { pub(super) blocks: Vec<Block> }

/// One block.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    Paragraph(Inlines),
    /// A heading of level 1 to 6.
    Heading(u8, Inlines),
    Quote(Vec<Block>),
    List(List),
    /// Code between fences or indented, without the line break that ends it.
    Code(String),
    /// A thematic break, `---`.
    Rule,
}

/// A list and its items' blocks. `tight` is CommonMark's: no blank lines between or in the items.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct List { pub marker: Marker, pub tight: bool, pub items: Vec<Vec<Block>> }

/// What a list's items start with: a bullet, or numbers from `start` followed by `delimiter`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Marker { Bullet, Number { start: u64, delimiter: char } }

/// A block's text as it is drawn, its styled runs in order, and its links.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Inlines { pub text: String, pub runs: Vec<Run>, pub links: Vec<LinkRun> }

/// The styles of a range of bytes. Styles add up, as `***both***` is italic and bold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run { pub range: Range<usize>, pub emphasis: bool, pub strong: bool, pub code: bool, pub link: bool, pub struck: bool }

/// A link's range of bytes and its destination.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LinkRun { pub range: Range<usize>, pub url: String }

/// An addition to CommonMark that a document can have. Each is off unless the app asks for it, as in Jewel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkdownExtension {
    /// GitHub's `~~struck~~` text, with one tilde or two on each side.
    Strikethrough,
}

/// How deep quotes and lists nest. What is deeper is left out, as a source made of thousands of `>`
/// would overflow the stack.
const MAX_DEPTH: usize = 32;

impl MarkdownDocument {
    /// Parses `source` as CommonMark. It leaves out HTML and images, which are not drawn yet (#422).
    pub fn parse(source: &str) -> MarkdownDocument {
        MarkdownDocument::parse_with(source, &[])
    }

    /// Parses `source` as [`parse`](MarkdownDocument::parse) does, with `extensions` to CommonMark.
    pub fn parse_with(source: &str, extensions: &[MarkdownExtension]) -> MarkdownDocument {
        let mut options = Options::empty();
        for extension in extensions {
            options |= match extension { MarkdownExtension::Strikethrough => Options::ENABLE_STRIKETHROUGH };
        }
        let mut reader = Reader { source, events: Parser::new_ext(source, options).into_offset_iter(), blanks: Blanks::new(source) };
        MarkdownDocument { blocks: reader.blocks(0).0 }
    }
}

/// Reads the parser's events into blocks.
struct Reader<'a> { source: &'a str, events: OffsetIter<'a>, blanks: Blanks<'a> }

impl Reader<'_> {
    /// The blocks up to the end of the container that is open, and whether a blank line between them
    /// makes the list loose, if the container is an item.
    fn blocks(&mut self, depth: usize) -> (Vec<Block>, bool) {
        let (mut out, mut loose) = (Vec::new(), false);
        let mut open: Option<Builder> = None;
        // A paragraph that held only an image, which is not drawn yet, has nothing to draw.
        let close = |open: &mut Option<Builder>, out: &mut Vec<Block>, block: fn(Inlines) -> Block| {
            out.extend(open.take().filter(|b| !b.inlines.text.is_empty()).map(|b| block(b.inlines)));
        };
        while let Some((event, range)) = self.events.next() {
            loose |= match &event {
                Event::Start(Tag::Paragraph) => self.blanks.block(range.start, true),
                Event::Start(Tag::Heading { .. } | Tag::BlockQuote(_) | Tag::List(_) | Tag::CodeBlock(_) | Tag::HtmlBlock) | Event::Rule => self.blanks.block(range.start, false),
                Event::End(_) => false,
                // The text of a tight item, which comes without a paragraph.
                _ => open.is_none() && self.blanks.block(range.start, true),
            };
            match event {
                Event::Start(Tag::Paragraph) => open = Some(Builder::default()),
                Event::End(TagEnd::Paragraph) => close(&mut open, &mut out, Block::Paragraph),
                Event::Start(Tag::Heading { .. }) => { close(&mut open, &mut out, Block::Paragraph); open = Some(Builder::default()) }
                Event::End(TagEnd::Heading(level)) => {
                    if let Some(b) = open.take().filter(|b| !b.inlines.text.is_empty()) { out.push(Block::Heading(level as u8, b.inlines)) }
                }
                Event::Start(Tag::BlockQuote(_)) if depth < MAX_DEPTH => {
                    close(&mut open, &mut out, Block::Paragraph);
                    let outer = self.blanks.quote(range.start);
                    out.push(Block::Quote(self.blocks(depth + 1).0));
                    self.blanks.end_quote(outer);
                }
                Event::Start(Tag::List(start)) if depth < MAX_DEPTH => {
                    close(&mut open, &mut out, Block::Paragraph);
                    out.push(Block::List(self.list(start, depth + 1)));
                }
                Event::Start(tag @ (Tag::BlockQuote(_) | Tag::List(_) | Tag::HtmlBlock)) => {
                    close(&mut open, &mut out, Block::Paragraph);
                    self.skip();
                    if tag == Tag::HtmlBlock { self.blanks.verbatim(range, false, false) }
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    close(&mut open, &mut out, Block::Paragraph);
                    let code = self.code();
                    let closed = matches!(kind, CodeBlockKind::Fenced(_)) && self.is_closed(range.clone());
                    self.blanks.verbatim(range, closed, !closed);
                    // As Jewel: blank lines at the end stay between fences, and go when indented.
                    let code = match kind {
                        CodeBlockKind::Fenced(_) => code.strip_suffix('\n').unwrap_or(&code),
                        CodeBlockKind::Indented => code.trim_end_matches('\n'),
                    };
                    out.push(Block::Code(code.to_owned()));
                }
                Event::Rule => { close(&mut open, &mut out, Block::Paragraph); out.push(Block::Rule) }
                Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => break,
                inline => open.get_or_insert_default().push(inline),
            }
        }
        close(&mut open, &mut out, Block::Paragraph);
        (out, loose)
    }

    /// Whether the fenced code at `range` has its closing fence.
    fn is_closed(&self, range: Range<usize>) -> bool {
        let last = self.source[range].trim_end().rsplit_once('\n').map_or("", |(_, last)| last.trim_start_matches([' ', '\t', '>']));
        last.starts_with("```") || last.starts_with("~~~")
    }

    /// The list that just started.
    fn list(&mut self, start: Option<u64>, depth: usize) -> List {
        let mut list = List { marker: Marker::Bullet, tight: true, items: Vec::new() };
        while let Some((Event::Start(_), range)) = self.events.next() {
            if let (Some(start), true) = (start, list.items.is_empty()) {
                // The parser gives the first number and not what follows it.
                let after = self.source[range.clone()].trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
                list.marker = Marker::Number { start, delimiter: if after.starts_with(')') { ')' } else { '.' } };
            }
            let (after_blank, outer) = self.blanks.item(range.start, list.items.is_empty());
            let (blocks, loose) = self.blocks(depth);
            self.blanks.end_item(outer);
            list.tight &= !after_blank && !loose;
            list.items.push(blocks);
        }
        list
    }

    /// The text of the code block that just started.
    fn code(&mut self) -> String {
        let mut code = String::new();
        while let Some((Event::Text(text), _)) = self.events.next() { code.push_str(&text) }
        code
    }

    /// Passes over the block that just started.
    fn skip(&mut self) {
        let mut open = 1usize;
        while open > 0 {
            match self.events.next() {
                Some((Event::Start(_), _)) => open += 1,
                Some((Event::End(_), _)) => open -= 1,
                Some(_) => {}
                None => return,
            }
        }
    }
}

/// The inlines of the open block, and the styles open around the next text.
#[derive(Default)]
struct Builder { inlines: Inlines, emphasis: usize, strong: usize, struck: usize, image: usize, link: Option<(usize, String)> }

impl Builder {
    fn push(&mut self, event: Event) {
        match event {
            Event::Start(Tag::Emphasis) => self.emphasis += 1,
            Event::End(TagEnd::Emphasis) => self.emphasis -= 1,
            Event::Start(Tag::Strong) => self.strong += 1,
            Event::End(TagEnd::Strong) => self.strong -= 1,
            Event::Start(Tag::Strikethrough) => self.struck += 1,
            Event::End(TagEnd::Strikethrough) => self.struck -= 1,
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
        let run = Run { range: start..self.inlines.text.len(), emphasis: self.emphasis > 0, strong: self.strong > 0, code, link: self.link.is_some(), struck: self.struck > 0 };
        if run.emphasis || run.strong || run.code || run.link || run.struck { self.inlines.runs.push(run) }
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

    /// The blocks as a short text: `p:`, `h1:`, `c:`, `rule`, `>(…)`, `-(item|item)` or `3)(item|item)`, with a `~`
    /// before the items of a loose list.
    fn outline(blocks: &[Block]) -> String {
        blocks.iter().map(|b| match b {
            Block::Paragraph(i) => format!("p:{}", i.text),
            Block::Heading(level, i) => format!("h{level}:{}", i.text),
            Block::Quote(b) => format!(">({})", outline(b)),
            Block::List(l) => {
                let marker = match l.marker { Marker::Bullet => "-".into(), Marker::Number { start, delimiter } => format!("{start}{delimiter}") };
                format!("{marker}{}({})", if l.tight { "" } else { "~" }, l.items.iter().map(|i| outline(i)).collect::<Vec<_>>().join("|"))
            }
            Block::Code(code) => format!("c:{code:?}"),
            Block::Rule => "rule".into(),
        }).collect::<Vec<_>>().join(" ")
    }

    /// Quotes and lists keep their blocks, and a tight item's text is a paragraph as in a loose one.
    /// Which blank lines make a list loose is what commonmark-java 0.24.0 says, which Jewel uses.
    #[test]
    fn quotes_and_lists_hold_their_blocks() {
        for (source, blocks) in [
            ("> # one\n>\n> two\n>\n> > three", ">(h1:one p:two >(p:three))"),
            ("- a *b*\n- c\n  1. d\n  2. e\n- # f", "-(p:a b|p:c 1.(p:d|p:e)|h1:f)"),
            ("3) a\n4) b", "3)(p:a|p:b)"),
            ("- a\n\n  b\n- c", "-~(p:a p:b|p:c)"),
            ("- a\n  - b\n\n  - c", "-(p:a -~(p:b|p:c))"),
            ("- > a\n- b", "-(>(p:a)|p:b)"),
            ("1. a\n-\n", "1.(p:a) -()"),
            // Jewel keeps the blank lines before the closing fence, and not those after indented code.
            ("a\n```rust\nb\n\n```\n---\n\n    c\n      d\n\ne", "p:a c:\"b\\n\" rule c:\"c\\n  d\" p:e"),
            ("- ```\n  a\n  ```\n- b", "-(c:\"a\"|p:b)"),
            // A blank line before an item, whatever the items hold.
            ("- a\n\n- b", "-~(p:a|p:b)"),
            ("- # a\n\n- # b", "-~(h1:a|h1:b)"),
            ("- > a\n\n- > b", "-~(>(p:a)|>(p:b))"),
            ("- - a\n\n- - b", "-~(-(p:a)|-(p:b))"),
            ("-\n\n-\n", "-~(|)"),
            ("> - # a\n>\n> - # b", ">(-~(h1:a|h1:b))"),
            // A blank line in an item counts after a paragraph, and not after a heading or in code.
            ("- # a\n- # b", "-(h1:a|h1:b)"),
            ("- # a\n\n  # b\n- # c", "-(h1:a h1:b|h1:c)"),
            ("- > a\n\n  # b", "-~(>(p:a) h1:b)"),
            ("- # a\n  ```\n\n  ```\n- # b", "-(h1:a c:\"\"|h1:b)"),
            ("- ```\n  a\n  ```\n\n- ```\n  b\n  ```", "-~(c:\"a\"|c:\"b\")"),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse(source).blocks), blocks, "{source}");
        }
    }

    /// Struck text loses its tildes and keeps the styles in it, and only with the extension.
    #[test]
    fn strikethrough_is_an_extension() {
        let source = "~~a **b**~~ ~c~";
        assert_eq!(only(source).text, "~~a b~~ ~c~");
        let document = MarkdownDocument::parse_with(source, &[MarkdownExtension::Strikethrough]);
        let [Block::Paragraph(i)] = document.blocks.as_slice() else { panic!("{document:?}") };
        let runs: Vec<_> = i.runs.iter().map(|r| (&i.text[r.range.clone()], r.struck, r.strong)).collect();
        assert_eq!((i.text.as_str(), runs), ("a b c", vec![("a ", true, false), ("b", true, true), ("c", true, false)]));
    }

    /// What is not drawn yet leaves nothing: neither its text nor an empty paragraph.
    #[test]
    fn a_skipped_block_leaves_nothing() {
        let d = MarkdownDocument::parse("before\n\n![an image](cat.png)\n\n<div>\nhtml\n</div>\n\nafter");
        assert_eq!(outline(&d.blocks), "p:before p:after");
    }

    /// A source with thousands of nested quotes parses, without the deepest ones.
    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        assert_eq!(MarkdownDocument::parse(&">".repeat(20_000)).blocks.len(), 1);
    }
}
