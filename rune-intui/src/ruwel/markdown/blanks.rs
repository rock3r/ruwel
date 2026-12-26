//! Which blank lines make a list loose. pulldown-cmark tells it only through the paragraphs in the items,
//! so a list of headings or quotes always looks tight. This follows commonmark-java 0.24.0, which Jewel
//! uses (its `ListBlockParser` and `ListItemParser`): a list is loose
//!
//! - when the line before one of its items is blank, or
//! - when an item has a block after a blank line, if a paragraph or no block at all was open at that line.
//!   So a blank line after a heading or in a code block does not count.
use std::ops::Range;

/// Follows the blank lines while the document is read from top to bottom.
#[derive(Default)]
pub(super) struct Blanks<'a> {
    source: &'a str,
    /// How many quotes are open: a blank line in them starts with as many `>`.
    quotes: usize,
    /// The open item's start, or that of the quote or document that holds the next block.
    from: usize,
    in_item: bool,
    /// Whether the open item's last blank line counts, once it has one.
    seen: Option<bool>,
    /// Whether a blank line after the last block counts, and whether the next ones don't either, as the
    /// block stays open: code without its closing fence, or a list whose last item is empty.
    counts: bool,
    stays_open: bool,
}

/// What an open quote or item sets aside until it ends.
pub(super) struct Outer { from: usize, in_item: bool, seen: Option<bool> }

impl<'a> Blanks<'a> {
    pub fn new(source: &'a str) -> Blanks<'a> { Blanks { source, ..Blanks::default() } }

    /// A block starts at `at`: whether it makes its item's list loose. `counts` is for a blank line after it.
    pub fn block(&mut self, at: usize, counts: bool) -> bool {
        self.before(at);
        (self.counts, self.stays_open) = (counts, false);
        self.in_item && self.seen == Some(true)
    }

    /// The block that just started is code or HTML at `range`, whose own blank lines don't count.
    /// `closed` is whether it ended before the line after it, and `stays_open` whether a blank line doesn't end it.
    pub fn verbatim(&mut self, range: Range<usize>, closed: bool, stays_open: bool) {
        if self.source[range].trim_end().lines().any(|line| self.is_blank(line)) { self.seen = Some(false) }
        (self.counts, self.stays_open) = (closed && self.in_item, stays_open);
    }

    /// An item starts at `at`: whether a blank line before it makes its list loose, if it is not the `first`.
    pub fn item(&mut self, at: usize, first: bool) -> (bool, Outer) {
        let loose = self.before(at) && !first;
        (self.counts, self.stays_open) = (true, true);
        (loose, self.enter(at, true))
    }

    pub fn end_item(&mut self, outer: Outer) {
        // Its blank lines are also in the item around it.
        self.seen = self.seen.or(outer.seen);
        (self.from, self.in_item) = (outer.from, outer.in_item);
    }

    pub fn quote(&mut self, at: usize) -> Outer { self.quotes += 1; self.enter(at, false) }

    pub fn end_quote(&mut self, outer: Outer) {
        self.quotes -= 1;
        // A line that is blank outside the quote has ended it, and what was open in it.
        self.stays_open = false;
        (self.from, self.in_item, self.seen) = (outer.from, outer.in_item, outer.seen);
    }

    fn enter(&mut self, at: usize, in_item: bool) -> Outer {
        let outer = Outer { from: self.from, in_item: self.in_item, seen: self.seen.take() };
        (self.from, self.in_item) = (at, in_item);
        outer
    }

    /// Whether the line before the one at `at` is blank. It notes whether the blank lines there count.
    fn before(&mut self, at: usize) -> bool {
        let line = |end: usize| self.source[..end].rfind(['\n', '\r']).map_or(0, |i| i + 1);
        let (mut blank, mut start) = (0, line(at));
        while blank < 2 && start > self.from {
            let above = line(start - if self.source[..start].ends_with("\r\n") { 2 } else { 1 });
            if above <= self.from && self.from > 0 || !self.is_blank(&self.source[above..start]) { break }
            (blank, start) = (blank + 1, above);
        }
        // The first blank line ends a paragraph or a heading, so at a second one only the item is open.
        if blank > 0 { self.seen = Some(if blank > 1 { !self.stays_open } else { self.counts }) }
        blank > 0
    }

    fn is_blank(&self, line: &str) -> bool {
        let mut rest = line.trim_start();
        for _ in 0..self.quotes { rest = rest.strip_prefix('>').unwrap_or(rest).trim_start() }
        rest.is_empty()
    }
}
