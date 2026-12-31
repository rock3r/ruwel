//! Markdown source to blocks: pulldown-cmark's CommonMark events, gathered into the blocks and the
//! inline runs that the view draws. Jewel does the same with commonmark-java (`MarkdownProcessor`).
use super::autolink::{self, Kind};
use super::blanks::Blanks;
use rune::Align;
use super::edit::Edited;
use super::tables::{self, TableSource};
use pulldown_cmark::{BrokenLink, CodeBlockKind, Event, LinkType, OffsetIter, Options, Parser, Tag, TagEnd};
use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use super::MarkdownCode;
use crate::ruwel::theme::Texts;

/// A parsed Markdown document. Parse it once, when its source changes, and keep it in the app's
/// state: the view reads it every frame.
#[derive(Clone, Debug, Default)]
pub struct MarkdownDocument {
    pub(super) blocks: Arc<Vec<Arc<Block>>>,
    /// What tells each block from the others, also after an edit that moves it: its place in a source that was not edited.
    pub(super) ids: Arc<Vec<usize>>,
    pub(super) images: Vec<String>,
    pub(super) fences: Vec<Fenced>,
    pub(super) source: Edited,
}

/// Two documents are the same with the same blocks, however they came to have them.
impl PartialEq for MarkdownDocument {
    fn eq(&self, other: &Self) -> bool { self.blocks == other.blocks }
}

/// The code between two fences, and what the first one says after it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fenced { pub code: Arc<str>, pub language: Arc<str> }

/// One block.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    Paragraph(Inlines),
    /// A heading of level 1 to 6.
    Heading(u8, Inlines),
    Quote(Vec<Block>),
    /// A quote that starts with `[!NOTE]` or such, and what is after that. It is never empty.
    Alert(Alert, Vec<Block>),
    List(List),
    /// Code between fences or indented, without the line break that ends it, and what it says after
    /// the first fence. Indented code has none.
    Code(Arc<str>, Option<Fence>),
    /// A thematic break, `---`.
    Rule,
    /// An HTML element with attributes, and how its `align` places it, if that is known.
    Attributed(Option<Align>, Box<Block>),
    /// An HTML list's item, which can also be without a list.
    Item(Vec<Block>),
    Table(Table),
    /// What is between two `---` at the start of a document: keys, and for each a text or a list of texts.
    FrontMatter(Vec<[Block; 2]>),
}

/// A table: how its columns place their cells, if it says so, and its rows. The first one is the header, and all have
/// as many cells as there are columns, which is at least one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table { pub columns: Vec<Option<Align>>, pub rows: Vec<Vec<Inlines>> }

/// The kinds of GitHub's alerts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Alert { Note, Tip, Important, Warning, Caution }

impl Alert {
    const ALL: [Alert; 5] = [Alert::Note, Alert::Tip, Alert::Important, Alert::Warning, Alert::Caution];

    /// What it is called in Markdown.
    pub fn kind(self) -> &'static str {
        match self { Alert::Note => "NOTE", Alert::Tip => "TIP", Alert::Important => "IMPORTANT", Alert::Warning => "WARNING", Alert::Caution => "CAUTION" }
    }

    /// What it is called above its text.
    pub fn title(self, texts: &Texts) -> &str {
        match self {
            Alert::Note => &texts.alert_note,
            Alert::Tip => &texts.alert_tip,
            Alert::Important => &texts.alert_important,
            Alert::Warning => &texts.alert_warning,
            Alert::Caution => &texts.alert_caution,
        }
    }

    /// The kind that the quote at the start of `source` has on its first line, and where. Jewel's `AlertStartRegex`.
    fn starting(source: &str) -> Option<(Alert, Range<usize>)> {
        let line = &source[..source.find(['\n', '\r']).unwrap_or(source.len())];
        let after = line.trim_start_matches(' ').strip_prefix('>')?;
        let tag = after.trim_start_matches(is_space);
        if tag.len() == after.len() { return None }
        let start = line.len() - tag.len();
        let tag = tag.trim_end_matches(is_space);
        let kind = tag.strip_prefix("[!")?.strip_suffix(']')?;
        Some((Alert::ALL.into_iter().find(|alert| alert.kind().eq_ignore_ascii_case(kind))?, start..start + tag.len()))
    }
}

/// What a fence says after it, and its block's number among the document's fenced ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Fence { pub number: usize, pub language: Arc<str> }

/// A list and its items' blocks. `tight` is CommonMark's: no blank lines between or in the items. An `outermost`
/// one is in no other list of its source, and has the markers of the first level: HTML in an item, and the
/// Markdown in HTML, are sources of their own.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct List { pub marker: Marker, pub tight: bool, pub outermost: bool, pub items: Vec<Vec<Block>> }

/// What a list's items start with: a bullet, or numbers from `start` followed by `delimiter`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Marker { Bullet, Number { start: u64, delimiter: char } }

/// A block's text as it is drawn, its styled runs in order, its links, and its images, whose source is
/// in the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Inlines { pub text: String, pub runs: Vec<Run>, pub links: Vec<LinkRun>, pub images: Vec<ImageRun> }

impl Inlines {
    /// `code` in the editor's font.
    pub fn code(code: &str) -> Inlines {
        let mut builder = Builder::default();
        builder.text(code, Some(Code::Inline));
        builder.inlines
    }

    /// Adds `other` after these.
    pub fn append(&mut self, other: Inlines) {
        let at = self.text.len();
        let moved = |r: Range<usize>| at + r.start..at + r.end;
        self.text.push_str(&other.text);
        self.runs.extend(other.runs.into_iter().map(|r| Run { range: moved(r.range.clone()), ..r }));
        self.links.extend(other.links.into_iter().map(|l| LinkRun { range: moved(l.range.clone()), ..l }));
        self.images.extend(other.images.into_iter().map(|i| ImageRun { range: moved(i.range.clone()), ..i }));
    }

    /// These inlines without the sources of the images that `drawn` holds, by number, and the byte
    /// where each of those was. A link of nothing but such images has an empty range.
    pub fn without_images(&self, drawn: &[usize]) -> (Inlines, Vec<usize>) {
        let cuts: Vec<&Range<usize>> = drawn.iter().map(|&n| &self.images[n].range).collect();
        // Where the byte at `at` goes, which is not inside a cut.
        let moved = |at: usize| at - cuts.iter().filter(|cut| cut.end <= at).map(|cut| cut.len()).sum::<usize>();
        let range = |r: &Range<usize>| moved(r.start)..moved(r.end);
        let mut text = self.text.clone();
        for cut in cuts.iter().rev() { text.replace_range((*cut).clone(), "") }
        let runs = self.runs.iter().map(|r| Run { range: range(&r.range), ..r.clone() }).filter(|r| !r.range.is_empty()).collect();
        let links = self.links.iter().map(|l| LinkRun { range: range(&l.range), ..l.clone() }).collect();
        let at = cuts.iter().map(|cut| moved(cut.start)).collect();
        (Inlines { text, runs, links, images: Vec::new() }, at)
    }

    /// These inlines with a link in place of each image that `failed` holds, by number: Jewel's
    /// `rebuildWithFailedImagesAsLinks`. The link has the image's alternative text, or without one the place
    /// it goes to, and the styles around the image. In a link, it is a part of that one.
    pub fn with_failed(&self, failed: &[usize]) -> Inlines {
        let mut out = self.clone();
        for &n in failed {
            let ImageRun { range: old, url, alt, .. } = out.images[n].clone();
            let around = out.links.iter().find(|l| l.range.start <= old.start && old.end <= l.range.end).map(|l| l.url.clone());
            let label = format!("{BROKEN_IMAGE}{}", if alt.is_empty() { around.as_ref().unwrap_or(&url) } else { &alt });
            let new = old.start..old.start + label.len();
            out.text.replace_range(old.clone(), &label);
            let moved = |at: usize| if at >= old.end { at - old.end + new.end } else { at };
            let range = |r: &Range<usize>| moved(r.start)..moved(r.end);
            for image in &mut out.images { image.range = range(&image.range) }
            for link in &mut out.links { link.range = range(&link.range) }
            for run in &mut out.runs { run.range = range(&run.range) }
            if around.is_some() { continue }
            let at = out.links.partition_point(|l| l.range.start < new.start);
            out.links.insert(at, LinkRun { range: new.clone(), url, image: Some(n) });
            // The run that the image is in becomes three: before the link, the link, and after it.
            let at = out.runs.partition_point(|r| r.range.end <= new.start);
            match out.runs.get(at).filter(|r| r.range.start <= new.start).cloned() {
                Some(run) => {
                    let parts = [run.range.start..new.start, new.clone(), new.end..run.range.end];
                    out.runs.splice(at..=at, parts.into_iter().filter(|r| !r.is_empty()).map(|r| Run { link: r == new, range: r, ..run.clone() }));
                }
                None => out.runs.insert(at, Run { range: new, emphasis: false, strong: false, code: None, link: true, struck: false }),
            }
        }
        out
    }
}

/// The styles of a range of bytes. Styles add up, as `***both***` is italic and bold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run { pub range: Range<usize>, pub emphasis: bool, pub strong: bool, pub code: Option<Code>, pub link: bool, pub struck: bool }

/// What a run in the editor's font is: inline code, or an HTML tag, which is grey and has no background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Code { Inline, Html }

/// A link's range of bytes, its destination, and the number of the failed image that it stands for.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LinkRun { pub range: Range<usize>, pub url: String, pub image: Option<usize> }

/// What the link to a failed image starts with: a framed picture and a space that doesn't break. Jewel's
/// `BROKEN_IMAGE_INDICATOR`.
pub(super) const BROKEN_IMAGE: &str = "\u{1F5BC}\u{A0}";

/// An image: its number in the document, the range of bytes of its source, its destination, its
/// alternative text, its title, and the width and the height that the text gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ImageRun { pub number: usize, pub range: Range<usize>, pub url: String, pub alt: String, pub title: Option<String>, pub width: Option<u32>, pub height: Option<u32> }

/// An addition to CommonMark that a document can have. Each is off unless the app asks for it, as in Jewel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkdownExtension {
    /// GitHub's `~~struck~~` text, with one tilde or two on each side.
    Strikethrough,
    /// Links for the URLs with a scheme and the email addresses in a text, as in
    /// `See https://example.com.` An email address opens a `mailto:` URL.
    Autolinks,
    /// GitHub's alerts: a quote whose first line is only `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or
    /// `[!CAUTION]`, in capitals or not. There is a space after its `>`.
    Alerts,
    /// GitHub's tables: rows of cells with a `|` between them, and a line such as `|---|:-:|` under the first one.
    Tables,
    /// YAML front matter: lines such as `title: A page` between two `---` at the start of the document.
    FrontMatter,
    /// The HTML that Jewel knows: the blocks `p`, `h1` to `h6`, `ul`, `ol`, `li`, `pre`, `code` and `img`, and in
    /// a text `a`, `b`, `strong`, `i`, `em`, `code`, `pre`, `br` and `img`. Other blocks are left out, and
    /// other tags in a text show as they are written.
    Html,
}

/// How deep quotes and lists nest. What is deeper is left out, as a source made of thousands of `>`
/// would overflow the stack.
pub(super) const MAX_DEPTH: usize = 32;

impl MarkdownDocument {
    /// Parses `source` as CommonMark. HTML blocks are left out, and an HTML tag in a text and an image
    /// show as their source, as in Jewel without HTML parsing and without an image renderer.
    pub fn parse(source: &str) -> MarkdownDocument {
        MarkdownDocument::parse_with(source, &[])
    }

    /// Parses `source` as [`parse`](MarkdownDocument::parse) does, with `extensions` to CommonMark.
    pub fn parse_with(source: &str, extensions: &[MarkdownExtension]) -> MarkdownDocument {
        MarkdownDocument::read(source, extensions.to_vec())
    }
}

impl Reading {
    pub fn with(extensions: &[MarkdownExtension]) -> Reading {
        let mut options = Options::empty();
        for extension in extensions {
            match extension {
                MarkdownExtension::Strikethrough => options |= Options::ENABLE_STRIKETHROUGH,
                // The parser has no such option: `Builder::plain` finds these.
                MarkdownExtension::Autolinks => {}
                // The parser's own (`Options::ENABLE_GFM`) finds others than Jewel does: see `Reading::blocks`.
                MarkdownExtension::Alerts => {}
                // These too: see `tables`.
                MarkdownExtension::Tables => {}
                // Nor these: see `front_matter` and `Reading::html`.
                MarkdownExtension::FrontMatter => {}
                MarkdownExtension::Html => {}
            }
        }
        let autolinks = extensions.contains(&MarkdownExtension::Autolinks);
        Reading { options, autolinks, alerts: extensions.contains(&MarkdownExtension::Alerts), tables: extensions.contains(&MarkdownExtension::Tables), html: extensions.contains(&MarkdownExtension::Html) }
    }
}

impl MarkdownDocument {
    /// The sources of the document's images, in the order of the text.
    pub fn image_sources(&self) -> impl Iterator<Item = &str> { self.images.iter().map(String::as_str) }

    /// The document's code blocks between fences, in the order of the text.
    pub fn code_blocks(&self) -> impl Iterator<Item = MarkdownCode<'_>> {
        self.fences.iter().enumerate().map(|(number, f)| MarkdownCode { number, code: &f.code, language: &f.language })
    }
}

/// The number of an image or of a fenced code block among the document's, and what the document says of it.
pub(super) enum Numbered<'a> { Image(&'a mut usize, &'a str), Fence(&'a mut usize, &'a Arc<str>, &'a Arc<str>) }

/// Gives `on` what has a number in `block`, in the order of the text.
pub(super) fn numbered(block: &mut Block, on: &mut dyn FnMut(Numbered)) {
    let images = |inlines: &mut Inlines, on: &mut dyn FnMut(Numbered)| for image in &mut inlines.images { on(Numbered::Image(&mut image.number, &image.url)) };
    match block {
        Block::Paragraph(inlines) | Block::Heading(_, inlines) => images(inlines, on),
        Block::Quote(blocks) | Block::Alert(_, blocks) | Block::Item(blocks) => for block in blocks { numbered(block, on) },
        Block::List(list) => for block in list.items.iter_mut().flatten() { numbered(block, on) },
        Block::Code(code, Some(fence)) => on(Numbered::Fence(&mut fence.number, code, &fence.language)),
        Block::Attributed(_, block) => numbered(block, on),
        Block::Table(table) => for cell in table.rows.iter_mut().flatten() { images(cell, on) },
        Block::Code(_, None) | Block::Rule | Block::FrontMatter(_) => {}
    }
}

/// The width and the height that `text` starts with, as `{width=100 height="50px"}`, and where they
/// end. Jewel's `parseImageWithAttributes`.
fn given_size(text: &str) -> Option<(Option<u32>, Option<u32>, usize)> {
    let end = text.find('}')?;
    let (mut width, mut height) = (None, None);
    let mut rest = text[..end].strip_prefix('{')?;
    while !rest.is_empty() {
        rest = rest.trim_start_matches(is_space);
        if let Some((side, value, after)) = attribute(rest) {
            *(if side == "width" { &mut width } else { &mut height }) = pixels(value);
            rest = after;
        }
        rest = rest.find(is_space).map_or("", |i| &rest[i..]);
    }
    (width.is_some() || height.is_some()).then_some((width, height, end + 1))
}

/// The attribute that `text` starts with, if it is a width or a height, its value, and the text after it.
fn attribute(text: &str) -> Option<(&str, &str, &str)> {
    let side = ["width", "height"].into_iter().find(|side| text.starts_with(side))?;
    let value = text[side.len()..].trim_start_matches(is_space).strip_prefix('=')?.trim_start_matches(is_space);
    let quoted = ['"', '\''].into_iter().find_map(|quote| value.strip_prefix(quote)?.split_once(quote));
    // Between quotes a value can be empty.
    if value.is_empty() { return None }
    let (value, after) = quoted.unwrap_or_else(|| value.split_at(value.find(is_space).unwrap_or(value.len())));
    Some((side, value, after))
}

/// Whether Java's `\s` matches `c`: no space outside ASCII, such as one that doesn't break.
pub(super) fn is_space(c: char) -> bool { matches!(c, ' ' | '\t'..='\r') }

/// A number of pixels, with or without its unit. Jewel's `parseDimensionSize`.
pub(super) fn pixels(value: &str) -> Option<u32> {
    let value = value.trim();
    let (number, unit) = value.split_at(value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len()));
    let unit = unit.trim().trim_end_matches(';');
    (unit.is_empty() || unit.eq_ignore_ascii_case("px")).then(|| number.parse::<i32>().ok())?.map(|n| n as u32)
}

/// How a document is read, the Markdown in its HTML too.
#[derive(Clone, Copy)]
pub(super) struct Reading { options: Options, autolinks: bool, alerts: bool, pub tables: bool, html: bool }

impl Reading {
    /// The blocks of `source`, which is `depth` quotes, lists and HTML elements deep.
    pub fn blocks(self, source: &str, depth: usize) -> Vec<Block> { self.read(source, depth).0 }

    /// The same, with where each block starts that is in no other, and the definitions that links in `source` can have.
    pub fn read(self, source: &str, depth: usize) -> (Vec<Block>, Vec<Start>, Vec<Definition>) {
        let (source, alerts) = if self.alerts { self.alerts(source) } else { (source.into(), HashMap::new()) };
        let (text, tables) = if self.tables { tables::take_out(&source, self.options) } else { (Cow::Borrowed(&*source), HashMap::new()) };
        let events = Parser::new_ext(&text, self.options).into_offset_iter();
        let mut definitions: Vec<usize> = events.reference_definitions().iter().map(|(_, d)| d.span.start).collect();
        definitions.sort_unstable_by(|a, b| b.cmp(a));
        let mut links: Vec<Definition> = events.reference_definitions().iter().map(|(label, d)| Definition { at: d.span.start, label: label.into(), url: d.dest.to_string(), title: d.title.as_ref().map(ToString::to_string) }).collect();
        links.sort_unstable_by_key(|d| d.at);
        let mut reader = Reader { source: &text, reading: self, events, blanks: Blanks::new(&source), definitions, alerts, tables, lists: 0, starts: Vec::new(), open: 0 };
        let blocks = reader.blocks(depth).0;
        // The ones after the last event.
        reader.starts.extend(reader.definitions.iter().rev().map(|at| Start { at: *at, blocks: blocks.len() }));
        (blocks, reader.starts, links)
    }

    /// `source` with spaces in place of the `[!NOTE]` of each alert, and the kinds of the quotes that start there. So
    /// what is after it is read as after a blank line of the quote, as in Jewel.
    fn alerts(self, source: &str) -> (Cow<'_, str>, HashMap<usize, Alert>) {
        let (mut source, mut alerts) = (Cow::Borrowed(source), HashMap::new());
        // Without that text, a quote after it can start that did not before. Each time around finds the next ones, and
        // a source made to have many of them doesn't take forever.
        for _ in 0..4 {
            if !source.contains("[!") { break }
            let found: Vec<(usize, Alert, Range<usize>)> = Parser::new_ext(&source, self.options).into_offset_iter()
                .filter(|(event, _)| matches!(event, Event::Start(Tag::BlockQuote(_))))
                .filter_map(|(_, range)| Alert::starting(&source[range.start..]).map(|(alert, tag)| (range.start, alert, range.start + tag.start..range.start + tag.end))).collect();
            if found.is_empty() { break }
            for (at, alert, tag) in found {
                source.to_mut().replace_range(tag.clone(), &" ".repeat(tag.len()));
                alerts.insert(at, alert);
            }
        }
        (source, alerts)
    }
}

/// Where a block starts that is in no other, and how many of the document's are before it. A link definition is one
/// here, and so is one that the document leaves out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Start { pub at: usize, pub blocks: usize }

/// A link definition: where it starts, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Definition { pub at: usize, pub label: String, pub url: String, pub title: Option<String> }

/// Reads the parser's events into blocks. `definitions` is where the link definitions that are still to come start,
/// the last one first, `alerts` the quotes that are alerts and `tables` the paragraphs that are tables, by where they
/// start, and `lists` how many lists are open. `open` is how many quotes and items are, and `starts` where the blocks in none start.
struct Reader<'a> { source: &'a str, reading: Reading, events: OffsetIter<'a>, blanks: Blanks<'a>, definitions: Vec<usize>, alerts: HashMap<usize, Alert>, tables: HashMap<usize, TableSource>, lists: usize, starts: Vec<Start>, open: usize }

impl<'a> Reader<'a> {
    /// The blocks up to the end of the container that is open, and whether a blank line between them
    /// makes the list loose, if the container is an item.
    fn blocks(&mut self, depth: usize) -> (Vec<Block>, bool) {
        let (mut out, mut loose) = (Vec::new(), false);
        let mut open: Option<Builder<'a>> = None;
        // Also a text without any characters, which is a line high.
        let close = |open: &mut Option<Builder<'a>>, out: &mut Vec<Block>, block: fn(Inlines) -> Block| {
            out.extend(open.take().map(Builder::finish).map(block));
        };
        while let Some((event, range)) = self.events.next() {
            // A link definition has no event, and to commonmark-java it is a paragraph until it ends.
            let read = if matches!(event, Event::End(_)) { range.end } else { range.start };
            while let Some(at) = self.definitions.pop_if(|at| *at < read) {
                if self.open == 0 { self.starts.push(Start { at, blocks: out.len() }) }
                loose |= self.blanks.block(at, true);
            }
            // One in no other has a paragraph around its text.
            if self.open == 0 && open.is_none() && !matches!(event, Event::End(_)) { self.starts.push(Start { at: range.start, blocks: out.len() }) }
            if open.is_none() && let Some(table) = self.tables.remove(&range.start) {
                loose |= self.blanks.block(range.start, false);
                // Its paragraph has one event, and is without a start and an end in a tight item.
                if event == Event::Start(Tag::Paragraph) { self.skip() }
                out.extend(self.table(table));
                continue;
            }
            loose |= match &event {
                Event::Start(Tag::Paragraph) => self.blanks.block(range.start, true),
                Event::Start(Tag::Heading { .. } | Tag::BlockQuote(_) | Tag::List(_) | Tag::CodeBlock(_) | Tag::HtmlBlock) | Event::Rule => self.blanks.block(range.start, false),
                Event::End(_) => false,
                // The text of a tight item, which comes without a paragraph.
                _ => open.is_none() && self.blanks.block(range.start, true),
            };
            match event {
                Event::Start(Tag::Paragraph) => open = Some(Builder::new(self.reading)),
                Event::End(TagEnd::Paragraph) => close(&mut open, &mut out, Block::Paragraph),
                Event::Start(Tag::Heading { .. }) => { close(&mut open, &mut out, Block::Paragraph); open = Some(Builder::new(self.reading)) }
                Event::End(TagEnd::Heading(level)) => {
                    if let Some(i) = open.take().map(Builder::finish) { out.push(Block::Heading(level as u8, i)) }
                }
                Event::Start(Tag::BlockQuote(_)) if depth < MAX_DEPTH => {
                    close(&mut open, &mut out, Block::Paragraph);
                    let outer = self.blanks.quote(range.start);
                    self.open += 1;
                    let blocks = self.blocks(depth + 1).0;
                    self.open -= 1;
                    match self.alerts.get(&range.start) {
                        Some(alert) => if !blocks.is_empty() { out.push(Block::Alert(*alert, blocks)) },
                        None => out.push(Block::Quote(blocks)),
                    }
                    self.blanks.end_quote(outer);
                }
                Event::Start(Tag::List(start)) if depth < MAX_DEPTH => {
                    close(&mut open, &mut out, Block::Paragraph);
                    out.push(Block::List(self.list(start, depth + 1)));
                }
                Event::Start(Tag::HtmlBlock) if self.reading.html => {
                    close(&mut open, &mut out, Block::Paragraph);
                    let html = self.code();
                    self.blanks.verbatim(range, false, false);
                    out.extend(self.reading.html(html.strip_suffix('\n').unwrap_or(&html), depth));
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
                    out.push(match kind {
                        CodeBlockKind::Fenced(info) => Block::Code(code.strip_suffix('\n').unwrap_or(&code).into(), Some(Fence { number: 0, language: (*info).into() })),
                        CodeBlockKind::Indented => Block::Code(code.trim_end_matches('\n').into(), None),
                    });
                }
                Event::Rule => { close(&mut open, &mut out, Block::Paragraph); out.push(Block::Rule) }
                Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => break,
                inline => open.get_or_insert_with(|| Builder::new(self.reading)).push(inline, range, self.source),
            }
        }
        close(&mut open, &mut out, Block::Paragraph);
        (out, loose)
    }

    /// The table of `source`, if it has any columns.
    fn table(&self, source: TableSource) -> Option<Block> {
        if source.columns.is_empty() { return None }
        let rows = source.rows.iter().map(|row| row.iter().map(|cell| self.cell(cell)).collect()).collect();
        Some(Block::Table(Table { columns: source.columns, rows }))
    }

    /// The inlines of `source`, which can have links to the definitions of the document.
    fn cell(&self, source: &str) -> Inlines {
        // A heading, as nothing in one is another block. The `#` after it keeps those that `source` ends with.
        let source = format!("# {source} #");
        let link = |link: BrokenLink| self.events.reference_definitions().get(&link.reference).map(|d| (d.dest.clone().into_static(), d.title.clone().unwrap_or("".into()).into_static()));
        let mut cell = Builder::new(self.reading);
        for (event, range) in Parser::new_with_broken_link_callback(&source, self.reading.options, Some(link)).into_offset_iter() {
            if !matches!(event, Event::Start(Tag::Heading { .. }) | Event::End(TagEnd::Heading(_))) { cell.push(event, range, &source) }
        }
        cell.finish()
    }

    /// Whether the fenced code at `range` has its closing fence.
    fn is_closed(&self, range: Range<usize>) -> bool {
        let last = self.source[range].trim_end().rsplit_once('\n').map_or("", |(_, last)| last.trim_start_matches([' ', '\t', '>']));
        last.starts_with("```") || last.starts_with("~~~")
    }

    /// The list that just started.
    fn list(&mut self, start: Option<u64>, depth: usize) -> List {
        let mut list = List { marker: Marker::Bullet, tight: true, outermost: self.lists == 0, items: Vec::new() };
        while let Some((Event::Start(_), range)) = self.events.next() {
            if let (Some(start), true) = (start, list.items.is_empty()) {
                // The parser gives the first number and not what follows it.
                let after = self.source[range.clone()].trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
                list.marker = Marker::Number { start, delimiter: if after.starts_with(')') { ')' } else { '.' } };
            }
            let (after_blank, outer) = self.blanks.item(range.start, list.items.is_empty());
            (self.lists, self.open) = (self.lists + 1, self.open + 1);
            let (blocks, loose) = self.blocks(depth);
            (self.lists, self.open) = (self.lists - 1, self.open - 1);
            self.blanks.end_item(outer);
            list.tight &= !after_blank && !loose;
            list.items.push(blocks);
        }
        list
    }

    /// The text of the code or HTML block that just started.
    fn code(&mut self) -> String {
        let mut code = String::new();
        while let Some((Event::Text(text) | Event::Html(text), _)) = self.events.next() { code.push_str(&text) }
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

/// The inlines of the open block, its events if the HTML in them counts, the plain text read since the last other inline, whether that one was
/// an image, the styles open around the next text, and how its lines end.
#[derive(Default)]
pub(super) struct Builder<'a> { inlines: Inlines, autolinks: bool, html: bool, events: Vec<Event<'a>>, plain: String, emphasis: usize, strong: usize, struck: usize, image: Option<Image>, after_image: bool, links: Vec<(usize, String)>, lines: Lines }

/// How the lines of a block end: whether the last line that ended with a text had two spaces after it, and whether the
/// inline read last is a text that ends its line.
#[derive(Default)]
struct Lines { hard: bool, text: bool }

impl Lines {
    /// `event`, which is at `range` in `source`, with a soft break as a hard one where Jewel's parser reads it so. That
    /// parser keeps the number of spaces before a break until the next text that ends a line.
    fn read<'a>(&mut self, event: Event<'a>, range: Range<usize>, source: &str) -> Event<'a> {
        if !matches!(event, Event::SoftBreak | Event::HardBreak) {
            self.text = matches!(&event, Event::Text(text) if ends_line(text, range, source));
            return event;
        }
        let line = &source[..source[range.start..].find(['\n', '\r']).map_or(range.end, |i| range.start + i)];
        let spaces = line.len() - line.trim_end_matches(' ').len();
        if spaces > 0 || self.text && event == Event::SoftBreak { self.hard = spaces > 1 }
        // A break after a backslash is hard whatever is before it.
        let backslash = spaces == 0 && event == Event::HardBreak;
        if self.hard || backslash { Event::HardBreak } else { Event::SoftBreak }
    }
}

/// Whether the text at `range` in `source` is one that ends a line for Jewel's parser. A character reference, an
/// escaped character and one that could have started or ended another inline are not.
fn ends_line(text: &str, range: Range<usize>, source: &str) -> bool {
    let escaped = text.chars().count() == 1 && source[..range.start].ends_with('\\');
    source[range] == *text && !escaped && !text.ends_with(['*', '_', '`', '[', ']'])
}

/// The image being read: the images open in it, its text so far, and its destination and title.
struct Image { nested: usize, alt: String, url: String, title: String }

impl<'a> Builder<'a> {
    fn new(reading: Reading) -> Builder<'a> { Builder { autolinks: reading.autolinks, html: reading.html, ..Builder::default() } }

    /// The inlines of only `image`.
    pub fn image_alone(image: ImageRun) -> Inlines {
        let mut builder = Builder::default();
        builder.image(image);
        builder.inlines
    }

    fn finish(mut self) -> Inlines {
        let events = std::mem::take(&mut self.events);
        self.embedded(&events, 0);
        self.plain();
        self.inlines
    }

    /// Adds the next event of the block, or keeps it until the block ends if a later tag can change it.
    fn push(&mut self, event: Event<'a>, range: Range<usize>, source: &str) {
        let event = self.lines.read(event, range, source);
        if self.html { self.events.push(event) } else { self.read(event) }
    }

    /// Adds the plain text read so far, with links for the addresses in it. The parser can cut a text in
    /// two, also in the middle of an address, so it is searched only when something else follows.
    pub fn plain(&mut self) {
        let mut text = std::mem::take(&mut self.plain);
        if std::mem::take(&mut self.after_image) && let Some((width, height, end)) = given_size(&text) {
            // That of an image in another's alternative text goes: only the text of that one counts.
            if let (None, Some(image)) = (&self.image, self.inlines.images.last_mut()) { (image.width, image.height) = (width, height) }
            text.drain(..end);
            if text.trim().is_empty() { text.clear() }
        }
        if !self.autolinks || !self.links.is_empty() || self.image.is_some() { return self.text(&text, None) }
        let mut from = 0;
        for (range, kind) in autolink::links(&text) {
            self.text(&text[from..range.start], None);
            let address = &text[range.clone()];
            let url = match kind { Kind::Url => address.to_owned(), Kind::Email => format!("mailto:{address}") };
            self.start_link(url);
            self.text(address, None);
            self.end_link();
            from = range.end;
        }
        self.text(&text[from..], None);
    }

    /// Starts a link. HTML can have one in another, which then goes on after it.
    pub fn start_link(&mut self, url: String) {
        self.plain();
        self.link_so_far();
        self.links.push((self.inlines.text.len(), url));
    }

    pub fn end_link(&mut self) {
        self.link_so_far();
        self.links.pop();
        if let Some(outer) = self.links.last_mut() { outer.0 = self.inlines.text.len() }
    }

    /// Adds the innermost link up to here.
    fn link_so_far(&mut self) {
        let end = self.inlines.text.len();
        if let Some((start, url)) = self.links.last() && *start < end { self.inlines.links.push(LinkRun { range: *start..end, url: url.clone(), image: None }) }
    }

    /// Adds an image, whose source with a space on each side is its room in the text.
    pub fn image(&mut self, image: ImageRun) {
        // One in another's alternative text has no text.
        if self.image.is_some() { return }
        let quoted = image.title.as_ref().map_or(String::new(), |t| format!(" \"{t}\""));
        let start = self.inlines.text.len();
        self.text(&format!(" ![{}]({}{quoted}) ", image.alt, image.url), None);
        self.inlines.images.push(ImageRun { range: start..self.inlines.text.len(), ..image });
    }

    pub fn read(&mut self, event: Event) {
        if let Event::Text(t) = event { return self.plain.push_str(&t) }
        self.plain();
        match event {
            Event::Start(Tag::Emphasis) => self.emphasis += 1,
            Event::End(TagEnd::Emphasis) => self.emphasis -= 1,
            Event::Start(Tag::Strong) => self.strong += 1,
            Event::End(TagEnd::Strong) => self.strong -= 1,
            Event::Start(Tag::Strikethrough) => self.struck += 1,
            Event::End(TagEnd::Strikethrough) => self.struck -= 1,
            Event::Start(Tag::Image { dest_url, title, .. }) => match &mut self.image {
                Some(outer) => outer.nested += 1,
                None => self.image = Some(Image { nested: 0, alt: String::new(), url: dest_url.into_string(), title: title.into_string() }),
            },
            Event::End(TagEnd::Image) => match self.image.take() {
                Some(outer) if outer.nested > 0 => {
                    self.image = Some(Image { nested: outer.nested - 1, ..outer });
                    self.after_image = true;
                }
                Some(Image { alt, url, title, .. }) => {
                    let (alt, title) = (alt.trim().to_owned(), Some(title).filter(|t| !t.trim().is_empty()));
                    self.image(ImageRun { url, alt, title, ..ImageRun::default() });
                    self.after_image = true;
                }
                None => {}
            },
            Event::Start(Tag::Link { link_type: LinkType::Email, dest_url, .. }) => self.start_link(format!("mailto:{dest_url}")),
            Event::Start(Tag::Link { dest_url, .. }) => self.start_link(dest_url.into_string()),
            Event::End(TagEnd::Link) => self.end_link(),
            Event::Code(t) => self.text(&t, Some(Code::Inline)),
            Event::InlineHtml(t) => self.text(t.trim(), Some(Code::Html)),
            // Jewel draws a soft break as a space (`renderSoftLineBreak`).
            Event::SoftBreak => self.text(" ", None),
            Event::HardBreak => self.text("\n", None),
            _ => {}
        }
    }

    pub fn text(&mut self, t: &str, code: Option<Code>) {
        if let Some(image) = &mut self.image { image.alt.push_str(t); return }
        if t.is_empty() { return }
        let start = self.inlines.text.len();
        self.inlines.text.push_str(t);
        let run = Run { range: start..self.inlines.text.len(), emphasis: self.emphasis > 0, strong: self.strong > 0, code, link: !self.links.is_empty(), struck: self.struck > 0 };
        if run.emphasis || run.strong || run.code.is_some() || run.link || run.struck { self.inlines.runs.push(run) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(source: &str) -> Inlines {
        let document = MarkdownDocument::parse(source);
        let (1, Block::Paragraph(i)) = (document.blocks.len(), &*document.blocks[0]) else { panic!("{document:?}") };
        i.clone()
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
        assert_eq!(i.links, [LinkRun { range: 5..18, url: "https://example.com/list".into(), image: None }]);
    }

    /// The document's images, in the order of the text, are numbered through its blocks.
    #[test]
    fn images_are_numbered_through_the_document() {
        let doc = MarkdownDocument::parse("![](a) ![](b)\n\n> 1. ![](c)\n>\n>    # ![](d)\n\n[![](e)](url)");
        assert_eq!(doc.image_sources().collect::<Vec<_>>(), ["a", "b", "c", "d", "e"]);
        let Some(Block::Paragraph(last)) = doc.blocks.last().map(|b| &**b) else { panic!("{doc:?}") };
        assert_eq!(last.images[0].number, 4);
    }

    /// A size right after an image is the image's, as in Jewel, whose `parseImageAttributes` and
    /// `parseDimensionSize` these cases are from. Anything else there stays text.
    #[test]
    fn a_size_after_an_image_is_the_images() {
        for (after, size, text) in [
            ("{width=100 height=50}", (Some(100), Some(50)), ""),
            ("{width=200} and", (Some(200), None), " and"),
            ("{width=100px; he}.", (Some(100), None), "."),
            ("{ height = '20 PX' width=\"10\" }", (Some(10), Some(20)), ""),
            ("{width=??? height=200px}", (None, Some(200)), ""),
            ("{width=200 height=-100}", (Some(200), None), ""),
            ("{width=10 width=20}", (Some(20), None), ""),
            ("{width=100 width=}", (Some(100), None), ""),
            ("{height=5 width=100 width=\"\"}", (None, Some(5)), ""),
            ("{width=\u{A0}100\u{A0}height=5}", (None, None), "{width=\u{A0}100\u{A0}height=5}"),
            ("{width=50%}", (None, None), "{width=50%}"),
            ("{maxwidth=5}", (None, None), "{maxwidth=5}"),
            ("{random}", (None, None), "{random}"),
            (" {width=100}", (None, None), " {width=100}"),
            ("{width=100", (None, None), "{width=100"),
        ] {
            let i = only(&format!("![](a){after}"));
            assert_eq!(((i.images[0].width, i.images[0].height), &i.text[i.images[0].range.end..]), (size, text), "{after}");
        }
        assert_eq!(only("![](a)*b*{width=100}").images[0].width, None, "not right after it");
        assert_eq!(only("![a ![b](c){width=10} d](e)").images[0].alt, "a b d", "an image in the alternative text");
    }

    /// The blocks as a short text: `p:`, `h1:`, `c:`, `rule`, `>(…)`, `-(item|item)` or `3)(item|item)`, with a `~`
    /// before the items of a loose list.
    fn outline(blocks: &[impl std::borrow::Borrow<Block>]) -> String {
        blocks.iter().map(|b| match b.borrow() {
            Block::Paragraph(i) => format!("p:{}", i.text),
            Block::Heading(level, i) => format!("h{level}:{}", i.text),
            Block::Quote(b) => format!(">({})", outline(b)),
            Block::Alert(alert, b) => format!("{alert:?}({})", outline(b)),
            Block::List(l) => {
                let marker = match l.marker { Marker::Bullet => "-".into(), Marker::Number { start, delimiter } => format!("{start}{delimiter}") };
                format!("{marker}{}({})", if l.tight { "" } else { "~" }, l.items.iter().map(|i| outline(i)).collect::<Vec<_>>().join("|"))
            }
            Block::Code(code, _) => format!("c:{code:?}"),
            Block::Rule => "rule".into(),
            Block::Table(table) => {
                let columns: String = table.columns.iter().map(|c| match c { None => '-', Some(Align::Center) => '=', Some(Align::End) => '>', _ => '<' }).collect();
                format!("T{columns}({})", table.rows.iter().map(|row| row.iter().map(|cell| cell.text.as_str()).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join("/"))
            }
            other => format!("{other:?}"),
        }).collect::<Vec<_>>().join(" ")
    }

    /// Rows are filled up to the header's cells, so a few bytes could ask for all of the memory.
    #[test]
    fn a_short_source_is_no_huge_table() {
        let source = format!("{}\n{}\n{}", "|a".repeat(1_000), "|-".repeat(1_000), "|b\n".repeat(1_000));
        let document = MarkdownDocument::parse_with(&source, &[MarkdownExtension::Tables]);
        let (2, Block::Table(table), Block::Paragraph(rest)) = (document.blocks.len(), &*document.blocks[0], &*document.blocks[1]) else { panic!("{} blocks", document.blocks.len()) };
        assert!((100..500).contains(&table.rows.len()), "{} rows", table.rows.len());
        // The rows that are left show as they are.
        assert_eq!(table.rows.len() - 1 + rest.text.matches("|b").count(), 1_000);
    }

    /// The expected ones are what commonmark-java's `TablesExtension` makes of them, which Jewel uses.
    #[test]
    fn rows_of_cells_under_a_header_are_a_table() {
        for (source, blocks) in [
            ("| a | b |\n|---|:-:|\n| c | d |\n\ne", "T-=(a|b/c|d) p:e"),
            ("a|b|c|d\n:-|-:|-|-|-\nx", "T<>--(a|b|c|d/x|||)"),
            // The header is a paragraph of one line, and has no more cells than the line under it.
            ("| a\n|-\n\nb\n| a |\n|---|", "T-(a) p:b | a | |---|"),
            ("a | b\n---", "h2:a | b"),
            // Each row has as many cells as the header. Any line is a row but a blank one, a lone `|`, and one that starts another block.
            ("|a|b|\n|-|-|\n|c|\n|d|e|f|\ng\n|\nh", "T--(a|b/c|/d|e/g|) p:| h"),
            ("||\n|-|\na", "T-(/a)"),
            // A row can look like another block.
            ("|a|\n|-|\n- b | c\n> | d\n# e |\n- f\n|g|", "T-(a/- b/>/# e) -(p:f |g|)"),
            // The `-` is an item, and no line under the text before it.
            ("a|b\n-|-\n- \n  a|b\n-|-", "T--(a|b) -(p:a|b -|-)"),
            ("|a|\n|-|\n    b", "T-(a) c:\"b\""),
            ("a|b\n- | -\nc", "T--(a|b/c|)"),
            // A `|` in code is between two cells too, unless it is after a backslash.
            ("| `a|b` | c\\|d | `\\|` | \\\\| |\n|-|-|-|-|-|", "T-----(`a|b`|c|d||||)"),
            ("|a|\n|-|\n| # b # |\n| 1. c |\n| [d] *e*|\n|~~~|\n\n[d]: /u", "T-(a/# b #/1. c/d e/~~~)"),
            // Lazy lines are rows.
            ("> |a|\n> |-|\n> |b|\nc\n> d\n\ne", ">(T-(a/b/c/d)) p:e"),
            ("> |a|\n|-|", ">(p:|a| |-|)"),
            // In items, with what is after them on its own.
            ("- |a|\n  |-|\n  |b|\n- c\n\n10. d\n\n    |a|\n    |-|\n   |b|", "-(T-(a/b)|p:c) 10.~(p:d T-(a/b))"),
            ("- |a|\n  |-|\n\n  # b\n- c", "-(T-(a) h1:b|p:c)"),
            ("- > 1. |a|\n  >    |-|\n  >    |b|\n  >\n  >    c", "-(>(1.(T-(a/b) p:c)))"),
            ("-\t|a|\n\t|-|\n\tb", "-(T-(a/b))"),
            ("|a|\r\n|-|\r\n|b|\r\n\r\nc", "T-(a/b) p:c"),
            // What is after a table is read on its own.
            ("|a|\n|-|\n---\n|b|\n|-|\n===", "T-(a) rule T-(b/===)"),
            ("|a|\n|-|\n```|\n|b|\n\n|c|\n|-|\n```|\n\n|d|\n|-|", "T-(a/```/b) T-(c/```) T-(d)"),
            ("|a|\n|-|\n<foo>\n<div>\n\n|b|", "T-(a/<foo>) p:|b|"),
            ("    |a|\n    |-|\n\n```\n|a|\n|-|\n```\n\n# a|\n|-|", "c:\"|a|\\n|-|\" c:\"|a|\\n|-|\" h1:a| p:|-|"),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse_with(source, &[MarkdownExtension::Tables]).blocks[..]), blocks, "{source}");
        }
    }

    /// As Jewel's `GitHubAlertProcessorExtension` reads them.
    #[test]
    fn a_quote_that_starts_with_a_kind_is_an_alert() {
        for (source, blocks) in [
            ("> [!NOTE]\n> a\n> b\n\nc", "Note(p:a b) p:c"),
            (">\t \u{b}[!tIp] \t\n>\n> # a\n> - b\n\n   > [!IMPORTANT]\r\n> a\n\n> [!WARNING]\r> a\n\n> [!CAUTION]\n> a", "Tip(h1:a -(p:b)) Important(p:a) Warning(p:a) Caution(p:a)"),
            // Only what is a whole line after a `>` and a space.
            (">[!NOTE]\n> a\n\n> [!NOTE] b\n\n> a\n> [!NOTE]\n\n> [!NOPE]\n\n> \\[!NOTE]", ">(p:[!NOTE] a) >(p:[!NOTE] b) >(p:a [!NOTE]) >(p:[!NOPE]) >(p:[!NOTE])"),
            ("[!NOTE]\n\n    > [!NOTE]\n\n```\n> [!NOTE]\n```", "p:[!NOTE] c:\"> [!NOTE]\" c:\"> [!NOTE]\""),
            // One without blocks isn't there, and its line is no text that the next one goes on with.
            ("> [!NOTE]\n\na\n\n> [!NOTE]\nb", "p:a p:b"),
            ("> [!NOTE]\n>     a\n\n> [!NOTE]\n> 2. b\n\n> [!NOTE]\n> ===", "Note(c:\"a\") Note(2.(p:b)) Note(p:===)"),
            // It interrupts a paragraph, and is in lists and quotes.
            ("a\n> [!NOTE]\n> b\nc", "p:a Note(p:b c)"),
            ("- > [!NOTE]\n  > a\n- b\n\n> > [!TIP]\n> > a\n> b\n>\n> c", "-(Note(p:a)|p:b) >(Tip(p:a b) p:c)"),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse_with(source, &[MarkdownExtension::Alerts]).blocks[..]), blocks, "{source}");
        }
        assert_eq!(outline(&MarkdownDocument::parse("> [!NOTE]\n> a").blocks[..]), ">(p:[!NOTE] a)");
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
            ("- a\r\r- b", "-~(p:a|p:b)"),
            ("\n- a\r- b", "-(p:a|p:b)"),
            ("- a\r\n- b", "-(p:a|p:b)"),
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
            // A link definition is a paragraph here, though it draws nothing.
            ("- a\n\n  [b]: /c\n- d", "-~(p:a|p:d)"),
            ("- a\n  - b\n\n  [c]: /d\n- e", "-~(p:a -(p:b)|p:e)"),
            ("- # a\n\n  [b]: /c\n- d", "-(h1:a|p:d)"),
            ("- # a\n  [b]: /c\n\n  # d", "-~(h1:a h1:d)"),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse(source).blocks[..]), blocks, "{source}");
        }
    }

    /// Jewel's parser keeps the number of spaces before a line break until the next text that ends a line, so
    /// a break after something else, such as code, is as the one before. Measured with Jewel 0.45.
    #[test]
    fn a_hard_break_goes_on_until_a_text_ends_a_line() {
        for (source, text) in [
            ("a  \n**b**\nc", "a\nb\nc"),
            ("a  \n`b`\nc", "a\nb\nc"),
            ("a  \nb [c](u)\nd", "a\nb c\nd"),
            ("a  \nb &amp;\nc", "a\nb &\nc"),
            ("a  \nb \\*\nc", "a\nb *\nc"),
            ("a  \n(b [c]\nd", "a\n(b [c]\nd"),
            ("a  \n**b**\nc\nd", "a\nb\nc d"),
            ("a  \n**b** \nc", "a\nb c"),
            ("a  \nb\n**c**\nd", "a\nb c d"),
            ("a\\\n**b**\nc", "a\nb c"),
            ("a\t \nb", "a b"),
        ] {
            assert_eq!(only(source).text, text, "{source:?}");
        }
        let blocks = MarkdownDocument::parse("a  \n**b**\n\n**c**\nd").blocks;
        let (2, Block::Paragraph(second)) = (blocks.len(), &*blocks[1]) else { panic!("{blocks:?}") };
        assert_eq!(second.text, "c d", "each paragraph starts anew");
    }

    /// Struck text loses its tildes and keeps the styles in it, and only with the extension.
    #[test]
    fn strikethrough_is_an_extension() {
        let source = "~~a **b**~~ ~c~";
        assert_eq!(only(source).text, "~~a b~~ ~c~");
        let document = MarkdownDocument::parse_with(source, &[MarkdownExtension::Strikethrough]);
        let (1, Block::Paragraph(i)) = (document.blocks.len(), &*document.blocks[0]) else { panic!("{document:?}") };
        let runs: Vec<_> = i.runs.iter().map(|r| (&i.text[r.range.clone()], r.struck, r.strong)).collect();
        assert_eq!((i.text.as_str(), runs), ("a b c", vec![("a ", true, false), ("b", true, true), ("c", true, false)]));
    }

    /// With the extension, URLs with a scheme and email addresses in a text are links, as in Jewel, and
    /// not those in code or in a link. The destinations are Jewel's.
    #[test]
    fn addresses_in_a_text_are_links_with_the_extension() {
        for (source, links) in [
            ("See https://example.com.", &[("https://example.com", "https://example.com")][..]),
            ("(https://example.com/a_(b)), then", &[("https://example.com/a_(b)", "https://example.com/a_(b)")]),
            ("Write to me@example.com.", &[("me@example.com", "mailto:me@example.com")]),
            ("https://example.com/a_b_c\\_d?e&amp;f", &[("https://example.com/a_b_c_d?e&f", "https://example.com/a_b_c_d?e&f")]),
            ("**https://example.com/b**\nhttps://example.com/c", &[("https://example.com/b", "https://example.com/b"), ("https://example.com/c", "https://example.com/c")]),
            ("www.example.com and example.com", &[]),
            ("`https://example.com`", &[]),
            ("[https://example.com/shown](https://example.com/opened)", &[("https://example.com/shown", "https://example.com/opened")]),
            ("![https://example.com](cat.png)", &[]),
        ] {
            let document = MarkdownDocument::parse_with(source, &[MarkdownExtension::Autolinks]);
            let (1, Block::Paragraph(i)) = (document.blocks.len(), &*document.blocks[0]) else { panic!("{document:?}") };
            assert_eq!(i.links.iter().map(|l| (&i.text[l.range.clone()], l.url.as_str())).collect::<Vec<_>>(), links, "{source}");
        }
        assert_eq!(only("See https://example.com.").links, []);
        // Between `<` and `>` they are links without it.
        let urls: Vec<String> = only("<me@example.com> <https://example.com>").links.into_iter().map(|l| l.url).collect();
        assert_eq!(urls, ["mailto:me@example.com", "https://example.com"]);
    }

    /// As Jewel without HTML parsing and without an image renderer: an HTML block leaves nothing, a tag
    /// in a text and an image show their source, and an image's source has a space on each side.
    #[test]
    fn html_and_images_show_their_source() {
        for (source, blocks) in [
            ("before\n\n<div>\nhtml\n</div>\n\nafter", "p:before p:after"),
            ("Press <kbd>Enter</kbd>", "p:Press <kbd>Enter</kbd>"),
            ("![a *cat*](cat.png \"Cat\")", "p: ![a cat](cat.png \"Cat\") "),
            ("![ a cat ](cat.png)", "p: ![a cat](cat.png) "),
            ("[![](dog.png)](url)", "p: ![](dog.png) "),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse(source).blocks[..]), blocks, "{source}");
        }
    }

    /// A source with thousands of nested quotes parses, without the deepest ones.
    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        assert_eq!(MarkdownDocument::parse(&">".repeat(20_000)).blocks.len(), 1);
    }
}
