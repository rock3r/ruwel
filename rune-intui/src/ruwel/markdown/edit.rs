//! A document whose source changes by small edits, as in an editor beside its preview. An edit is read again with only
//! the blocks around it, as Jewel's `MarkdownMode.EditorPreview` does, and the other blocks stay the ones they were.
//!
//! Jewel doesn't look whether an edit also changes the blocks beside it (docs/JEWEL_FINDINGS.md), so its document can
//! differ from its text. Here an edited document is always the one that its whole source gives:
//!
//! - reading starts one block before the edit, as a block's first line can also go on the one before it, and before any
//!   link definitions there, whose title can be on the lines after them;
//! - it goes on through the first block after the edit. If that isn't what it was, such as after a new fence without
//!   its end, it goes on through more of them, and then to the end of the source;
//! - a link anywhere can have a definition from anywhere, so the ones outside of the part are read with it. When an
//!   edit changes a definition, the whole source is read.
//!
//! The limits against sources made to fill the memory, such as on the empty cells of tables, hold for each part that is read.
use super::MarkdownDocument;
use super::front_matter;
use super::parse::{Block, Definition, Fenced, MarkdownExtension, Numbered, Reading, Start, numbered};
use std::fmt::Write;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// What the next version of a document is, of any.
static VERSIONS: AtomicU64 = AtomicU64::new(1);

/// What a document keeps for the next edit.
#[derive(Clone, Debug, Default)]
pub(super) struct Edited {
    pub text: String,
    /// What has arrived of a source that is still arriving. `text` differs from it at the end.
    pub arrived: Option<String>,
    pub extensions: Vec<MarkdownExtension>,
    /// Where the text after the front matter starts. The places below are from there on, and count no front matter.
    pub body: usize,
    pub starts: Vec<Start>,
    /// In the order of the text.
    definitions: Vec<Definition>,
    /// How many images and fenced code blocks each of the document's blocks has.
    counts: Vec<Counts>,
    next_id: usize,
    /// Another one after every change.
    pub version: u64,
}

/// A number of images, and one of fenced code blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Counts { images: usize, fences: usize }

impl Counts {
    fn plus(self, other: Counts) -> Counts { Counts { images: self.images + other.images, fences: self.fences + other.fences } }
}

/// Blocks that are read again: the places of the old ones among the document's `starts`, and what is there now.
struct Part { old: Range<usize>, blocks: Vec<Block>, starts: Vec<Start>, definitions: Vec<Definition> }

impl MarkdownDocument {
    pub(super) fn read(source: &str, extensions: Vec<MarkdownExtension>) -> MarkdownDocument {
        let mut document = MarkdownDocument { source: Edited { extensions, ..Edited::default() }, ..MarkdownDocument::default() };
        document.read_whole(source);
        document
    }

    /// Changes the document to the one of `source`, which is its source after an edit, with the same extensions. It is
    /// the document that parsing `source` gives, and costs less: only the blocks around the edit are parsed.
    ///
    /// The view keeps the layout of the other blocks, as their keys stay the same.
    pub fn edit(&mut self, source: &str) {
        self.source.arrived = None;
        self.change(source);
    }

    pub(super) fn change(&mut self, source: &str) {
        let (_, body) = self.source.split(source);
        if self.source.text == source { return }
        if body != self.source.body || self.source.text.as_bytes()[..body] != source.as_bytes()[..body] { return self.read_whole(source) }
        match self.part(&source[body..]) {
            Some(part) => self.put(part, &source[body..]),
            None => return self.read_whole(source),
        }
        self.source.text = source.to_owned();
    }

    fn read_whole(&mut self, source: &str) {
        let (rows, body) = self.source.split(source);
        let (blocks, starts, definitions) = Reading::with(&self.source.extensions).read(&source[body..], 0);
        self.replace(0..self.blocks.len(), (!rows.is_empty()).then_some(Block::FrontMatter(rows)).into_iter().chain(blocks).collect());
        let kept = &mut self.source;
        (kept.body, kept.starts, kept.definitions) = (body, starts, definitions);
        kept.text = source.to_owned();
    }

    /// The blocks around what differs in `new`, the body after the edit. `None` if the others can differ too.
    fn part(&self, new: &str) -> Option<Part> {
        let Edited { starts, definitions, .. } = &self.source;
        let old = &self.source.text[self.source.body..];
        let start = same_start(old.as_bytes(), new.as_bytes());
        let end = old.len() - same_end(&old.as_bytes()[start..], &new.as_bytes()[start..]);
        let moved = |at: usize| at + new.len() - old.len();
        // An indented block starts after its spaces.
        let line = |at: usize| old[..at].rfind(['\n', '\r']).map_or(0, |i| i + 1);

        let mut first = starts.partition_point(|s| s.at <= start).saturating_sub(2);
        while first > 0 && old[starts[first - 1].at..starts[first].at].contains("]:") { first -= 1 }
        let from = if first == 0 { 0 } else { line(starts[first].at) };
        // The first block with a line that is not in the edit.
        let mut next = starts.partition_point(|s| s.at < end);
        while next < starts.len() && { let line = line(starts[next].at); line < end || !(moved(line) == 0 || new[..moved(line)].ends_with(['\n', '\r'])) } { next += 1 }

        let mut more = 1;
        loop {
            let last = (next + more).min(starts.len());
            let until = if last == starts.len() { old.len() } else { line(starts[last].at) };
            let text = &new[from..moved(until)];
            // The definitions around the text, for the links in it. A text without any can't have a link to one.
            let around = if text.contains('[') { &definitions[..] } else { &[] };
            let (before, after) = (written(around.iter().take_while(|d| d.at < from)), written(around.iter().skip_while(|d| d.at < until)));
            // Lines at the end of a text can be in a block that has no end, and then no definitions are after it.
            let after = if after.is_empty() { after } else { format!("\n\n{after}") };
            let (blocks, mut read, mut defined) = Reading::with(&self.source.extensions).read(&format!("{before}\n{text}{after}"), 0);
            let shift = before.len() + 1;
            let inside = shift..shift + text.len();
            read.retain(|s| inside.contains(&s.at));
            for start in &mut read { start.at = start.at - shift + from }
            // The last block is as it was, so the ones after it are too.
            let whole = last == starts.len() || read.last().is_some_and(|s| s.at == moved(starts[last - 1].at) && self.is_segment(last - 1, blocks[s.blocks..].to_vec()));
            if !whole {
                more *= 4;
                continue;
            }
            let said = |d: &Definition| (d.label.clone(), d.url.clone(), d.title.clone());
            let as_before = if around.is_empty() { definitions.iter().all(|d| d.at < from || d.at >= until) && defined.is_empty() } else { defined.iter().map(said).eq(definitions.iter().map(said)) };
            if !as_before { return None }
            defined.retain(|d| inside.contains(&d.at));
            for definition in &mut defined { definition.at = definition.at - shift + from }
            return Some(Part { old: first..last, blocks, starts: read, definitions: defined });
        }
    }

    /// Puts `part` in its place in the document, and moves what is after it to where it is in the body `new`.
    fn put(&mut self, part: Part, new: &str) {
        let (old_blocks, read) = (self.segments(part.old.clone()), part.blocks.len());
        let front = self.front();
        let kept = &mut self.source;
        let old_len = kept.text.len() - kept.body;
        let until = kept.starts.get(part.old.end).map_or(old_len, |s| s.at);
        for start in &mut kept.starts[part.old.end..] { *start = Start { at: start.at + new.len() - old_len, blocks: start.blocks + read - old_blocks.len() } }
        kept.starts.splice(part.old, part.starts.into_iter().map(|s| Start { blocks: s.blocks + old_blocks.start - front, ..s }));
        // The same ones, some in other places.
        let after = kept.definitions.partition_point(|d| d.at < until);
        for definition in &mut kept.definitions[after..] { definition.at = definition.at + new.len() - old_len }
        for (kept, read) in kept.definitions[..after].iter_mut().rev().zip(part.definitions.into_iter().rev()) { *kept = read }
        self.replace(old_blocks, part.blocks);
    }

    /// The line of the source that each block starts on, from 0.
    pub(super) fn lines(&self) -> Vec<usize> {
        let mut starts = super::scroll_sync::line_starts(&self.source.text).enumerate().peekable();
        let mut line = 0;
        // The front matter starts on the first line.
        let mut lines = vec![0; self.blocks.len()];
        for i in 0..self.source.starts.len() {
            let at = self.source.body + self.source.starts[i].at;
            while let Some((n, _)) = starts.next_if(|(_, start)| *start <= at) { line = n }
            lines[self.segments(i..i + 1)].fill(line);
        }
        lines
    }

    /// How many blocks the front matter has: one or none.
    fn front(&self) -> usize { usize::from(self.blocks.first().is_some_and(|b| matches!(**b, Block::FrontMatter(_)))) }

    /// The blocks that start at the places `starts`.
    fn segments(&self, starts: Range<usize>) -> Range<usize> {
        let at = |i: usize| self.source.starts.get(i).map_or(self.blocks.len(), |s| self.front() + s.blocks);
        at(starts.start)..at(starts.end)
    }

    /// Whether the blocks that start at the place `start` are `blocks`, whatever the numbers in those.
    fn is_segment(&self, start: usize, mut blocks: Vec<Block>) -> bool {
        let old = self.segments(start..start + 1);
        let mut at = self.count(old.start);
        blocks.len() == old.len() && blocks.iter_mut().zip(&self.blocks[old]).all(|(block, old)| { at = renumber(block, at, |_| {}); *block == **old })
    }

    /// How many images and fenced code blocks there are before the block `i`.
    fn count(&self, i: usize) -> Counts { self.source.counts[..i].iter().fold(Counts::default(), |a, b| a.plus(*b)) }

    /// Puts `new` in place of the blocks `old`. The ones at either end that are the same stay the ones they were, and
    /// one that changed is still the one it was to the view.
    fn replace(&mut self, old: Range<usize>, mut new: Vec<Block>) {
        self.source.version = VERSIONS.fetch_add(1, Relaxed);
        let (mut from, mut to) = (self.count(old.start), self.count(old.end));
        let (mut start, mut end) = (old.start, old.end);
        let mut same = 0;
        while start < end && same < new.len() {
            let next = renumber(&mut new[same], from, |_| {});
            if new[same] != *self.blocks[start] { break }
            (start, same, from) = (start + 1, same + 1, next);
        }
        new.drain(..same);
        while start < end && let Some(block) = new.last_mut() {
            let counts = self.source.counts[end - 1];
            let before = Counts { images: to.images - counts.images, fences: to.fences - counts.fences };
            renumber(block, before, |_| {});
            if *block != *self.blocks[end - 1] { break }
            new.pop();
            (end, to) = (end - 1, before);
        }

        let (mut at, mut images, mut fences) = (from, Vec::new(), Vec::new());
        let counts: Vec<Counts> = new.iter_mut().map(|block| {
            let before = at;
            at = renumber(block, at, |n| match n {
                Numbered::Image(_, url) => images.push(url.to_owned()),
                Numbered::Fence(_, code, language) => fences.push(Fenced { code: code.clone(), language: language.clone() }),
            });
            Counts { images: at.images - before.images, fences: at.fences - before.fences }
        }).collect();
        self.images.splice(from.images..to.images, images);
        self.fences.splice(from.fences..to.fences, fences);
        let after = start + new.len();
        let mut ids: Vec<usize> = self.ids[start..end].iter().copied().take(new.len()).collect();
        while ids.len() < new.len() {
            ids.push(self.source.next_id);
            self.source.next_id += 1;
        }
        self.source.counts.splice(start..end, counts);
        Arc::make_mut(&mut self.ids).splice(start..end, ids);
        let blocks = Arc::make_mut(&mut self.blocks);
        blocks.splice(start..end, new.into_iter().map(Arc::new));
        if at == to { return }
        for (block, counts) in blocks[after..].iter_mut().zip(&self.source.counts[after..]).filter(|(_, counts)| **counts != Counts::default()) {
            renumber(Arc::make_mut(block), at, |_| {});
            at = at.plus(*counts);
        }
    }
}

/// Numbers the images and the fenced code blocks in `block` from `at` on, and gives them to `said`. Gives the numbers after them.
fn renumber(block: &mut Block, mut at: Counts, mut said: impl FnMut(Numbered)) -> Counts {
    numbered(block, &mut |mut n| {
        let (number, next) = match &mut n { Numbered::Image(number, _) => (number, &mut at.images), Numbered::Fence(number, ..) => (number, &mut at.fences) };
        **number = *next;
        *next += 1;
        said(n);
    });
    at
}

/// A source with only `definitions`.
fn written<'a>(definitions: impl Iterator<Item = &'a Definition>) -> String {
    let escaped = |text: &str| text.chars().fold(String::new(), |mut out, c| {
        match c { '\n' | '\r' => _ = write!(out, "&#{};", c as u32), c if c.is_ascii_punctuation() => out.extend(['\\', c]), c => out.push(c) }
        out
    });
    definitions.fold(String::new(), |mut out, d| {
        _ = write!(out, "[{}]: <{}>", d.label, escaped(&d.url));
        if let Some(title) = &d.title { _ = write!(out, " \"{}\"", escaped(title)) }
        out + "\n"
    })
}

/// How many bytes are the same at the start of both.
fn same_start(a: &[u8], b: &[u8]) -> usize {
    let same = (a.chunks(64).zip(b.chunks(64)).take_while(|(a, b)| a == b).count() * 64).min(a.len()).min(b.len());
    same + a[same..].iter().zip(&b[same..]).take_while(|(a, b)| a == b).count()
}

/// How many bytes are the same at the end of both.
fn same_end(a: &[u8], b: &[u8]) -> usize {
    let same = (a.rchunks(64).zip(b.rchunks(64)).take_while(|(a, b)| a == b).count() * 64).min(a.len()).min(b.len());
    same + a[..a.len() - same].iter().rev().zip(b[..b.len() - same].iter().rev()).take_while(|(a, b)| a == b).count()
}

impl Edited {
    /// The front matter of `source`, and where what is after it starts.
    fn split(&self, source: &str) -> (Vec<[Block; 2]>, usize) {
        if !self.extensions.contains(&MarkdownExtension::FrontMatter) { return (Vec::new(), 0) }
        let (rows, body) = front_matter::take_out(source);
        (rows, source.len() - body.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [MarkdownExtension; 6] = [MarkdownExtension::Strikethrough, MarkdownExtension::Autolinks, MarkdownExtension::Alerts, MarkdownExtension::Tables, MarkdownExtension::FrontMatter, MarkdownExtension::Html];

    /// The document of Jewel's `MarkdownProcessorOptimizeEditsTest`.
    const JEWEL: &str = "Paragraph 0\ncontinue p0\n# Header 1\nParagraph 2\n* list item 3-1\n* list item 3-2\n* list item 3-3\n## Header 4\nParagraph 5\ncontinue paragraph 5\n\n\n```\nline 6-1\nline 6-2\n```\nParagraph 7\n\nParagraph 8\ncontinue p8";

    /// The blocks of `after` that were in `before`, by where they were, and `None` for the others.
    fn kept(before: &MarkdownDocument, after: &MarkdownDocument) -> Vec<Option<usize>> {
        after.blocks.iter().map(|block| before.blocks.iter().position(|b| Arc::ptr_eq(b, block))).collect()
    }

    /// The edits of Jewel's test, and which blocks it says are kept.
    #[test]
    fn an_edit_keeps_the_blocks_around_it() {
        let same = |blocks: Range<usize>| blocks.map(Some).collect::<Vec<_>>();
        let cases: Vec<(&str, &str, &str, Vec<Option<usize>>)> = vec![
            ("the first block", "continue p0", "continue p*CHANGE*", [vec![None], same(1..9)].concat()),
            ("the last block", "Paragraph 8", "Paragraph *CHANGE*", [same(0..8), vec![None]].concat()),
            ("a middle block", "list item 3-2", "list item *CHANGE*", [same(0..3), vec![None], same(4..9)].concat()),
            ("two blocks become one", "Paragraph 7\n\n", "Paragraph 7\n", [same(0..7), vec![None]].concat()),
            ("one block becomes two", "Paragraph 5\n", "Paragraph 5\n\n", [same(0..5), vec![None, None], same(6..9)].concat()),
            ("a block goes", "## Header 4\n", "", [same(0..3), vec![None], same(6..9)].concat()),
            ("a new block", "Paragraph 7\n", "Paragraph 7\n\nNew\n", [same(0..8), vec![None], same(8..9)].concat()),
            ("a blank line before all", "Paragraph 0", "\nParagraph 0", same(0..9)),
        ];
        for (what, old, new, expected) in cases {
            let before = MarkdownDocument::parse(JEWEL);
            assert_eq!(before.blocks.len(), 9);
            let mut after = before.clone();
            after.edit(&JEWEL.replacen(old, new, 1));
            assert_eq!(kept(&before, &after), expected, "{what}");
        }
    }

    /// The view keys blocks by these.
    #[test]
    fn a_block_keeps_its_identity_when_an_edit_moves_or_changes_it() {
        let mut document = MarkdownDocument::parse("# One\n\nTwo\n\n![](a.png)\n\n```\nfour\n```\n");
        let mut edit = |source: &str| { document.edit(source); document.ids.to_vec() };
        assert_eq!(edit("# One\n\nTwo!\n\n![](a.png)\n\n```\nfour\n```\n"), [0, 1, 2, 3], "changed");
        assert_eq!(edit("# One\n\nNew ![](b.png)\n\n```\nnew\n```\n\nTwo!\n\n![](a.png)\n\n```\nfour\n```\n"), [0, 4, 5, 1, 2, 3], "moved, with other numbers for the image and the code");
        assert_eq!(edit("# One\n\nTwo!\n\n![](a.png)\n\n```\nfour\n```\n"), [0, 1, 2, 3], "moved back");
        assert_eq!(edit("# One\n\nTwo!\n\n![](a.png)\n\n```\nfour\n```\n\nLast\n").len(), 5);
        assert_eq!(document.image_sources().collect::<Vec<_>>(), ["a.png"]);
        assert_eq!(document.code_blocks().map(|code| (code.number, code.code)).collect::<Vec<_>>(), [(0, "four")]);
    }

    /// Many small edits, one after the other, in documents made of the examples of Jewel's parser tests and of pieces
    /// that change how what is around them reads.
    #[test]
    fn an_edited_document_is_the_one_that_its_source_gives() {
        let spec: Vec<String> = serde_json::from_str(include_str!("../../../../parity/jewel_markdown_spec/sources.json")).unwrap();
        let pieces = ["\n", "\n\n", " ", "    ", "> ", "- ", "1. ", "12. ", "# ", "=", "---\n", "```\n", "~~~", "|", "| a | b |\n|---|---|\n", "[a]: b\n", "[a]: <c> \"t\"\n", "[a]", "[b]: d\n'", "'", "\"", "<div>\n",
                      "<!--", "-->\n", "<pre>", "</pre>\n", "> [!NOTE]\n", "![](i.png)", "*", "`", "\\", "\t", "é", "\r\n", "text", "\nhttps://example.com\n"];
        let mut seed = 7u64;
        let mut random = |n: usize| { seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1); (seed >> 33) as usize % n };
        for round in 0..400 {
            let mut source: String = (0..1 + random(8)).map(|_| spec[random(spec.len())].clone() + ["\n", "\n\n"][random(2)]).collect();
            let extensions = if round % 4 == 0 { &[][..] } else { &ALL };
            let mut document = MarkdownDocument::parse_with(&source, extensions);
            for _ in 0..25 {
                let before = source.clone();
                let mut at = random(source.len() + 1);
                while !source.is_char_boundary(at) { at -= 1 }
                if random(3) == 0 {
                    let mut end = (at + 1 + random(12)).min(source.len());
                    while !source.is_char_boundary(end) { end += 1 }
                    source.replace_range(at..end, "");
                } else {
                    source.insert_str(at, pieces[random(pieces.len())]);
                }
                document.edit(&source);
                let whole = MarkdownDocument::parse_with(&source, extensions);
                assert!(document == whole, "{before:?}\nto {source:?}\ngives {:#?}\nand not {:#?}", document.blocks, whole.blocks);
                assert_eq!((&document.images, &document.fences), (&whole.images, &whole.fences), "{before:?}\nto {source:?}");
                let ids: std::collections::HashSet<_> = document.ids.iter().collect();
                assert_eq!(ids.len(), document.blocks.len(), "{before:?}\nto {source:?}");
            }
        }
    }
}
