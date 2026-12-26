//! A document whose text arrives in chunks, such as an agent's answer. Jewel has no such mode, so this is Ruwel's own, and
//! only for the documents that an app appends to.
//!
//! What has arrived can end in the middle of a syntax, and read as it is, its markers would show until the rest comes.
//! So until [`MarkdownDocument::finish`], the document is read from another source, that differs at the end:
//!
//! - a span or a link that is open there is closed;
//! - markers that say nothing yet are left out, such as the `*` of `and *`, or a line of only `-`.
//!
//! A `[text]` whose definition comes later is no link until then, and an underlined heading is a paragraph first.
//!
//! These are guesses. A finished document is the one that its source gives.
use super::{MarkdownDocument, MarkdownExtension};
use pulldown_cmark::{CodeBlockKind, Event, OffsetIter, Options, Parser, Tag};

impl MarkdownDocument {
    /// Adds `text` at the end of the source, with the same extensions. Only the last blocks are parsed.
    ///
    /// The end of the source can be incomplete, and shows as what it probably becomes: `**bo` is `bo` in bold. Call
    /// [`finish`](MarkdownDocument::finish) after the last text.
    pub fn append(&mut self, text: &str) {
        let mut arrived = self.source.arrived.take().unwrap_or_else(|| self.source.text.clone());
        arrived.push_str(text);
        let from = self.source.starts.last().map_or(0, |start| self.source.body + start.at);
        let from = arrived[..from].rfind('\n').map_or(0, |i| i + 1);
        let end = completed(&arrived[from..], &self.source.extensions);
        self.change(&format!("{}{end}", &arrived[..from]));
        self.source.arrived = Some(arrived);
    }

    /// Says that no more text comes. The document is then the one that parsing the whole source gives, also when a
    /// syntax was never closed.
    pub fn finish(&mut self) { if let Some(arrived) = self.source.arrived.take() { self.change(&arrived) } }
}

/// The end of a source, as it shows until more comes.
fn completed(text: &str, extensions: &[MarkdownExtension]) -> String {
    let tables = extensions.contains(&MarkdownExtension::Tables);
    let clear = |text: &str| clear(text, tables);
    let mut text = &text[..clear(text)];
    // Without what is left out, the last line can be one of only markers, and then the line before it is the end. That
    // one is whole, so more turns would only find more lines of a source that repeats itself.
    for _ in 0..2 {
        let Some(start) = open_text(text, tables) else { break };
        let (end, closers) = close(&text[start..], extensions.contains(&MarkdownExtension::Strikethrough));
        let shown = &text[..start + end];
        if !closers.is_empty() { return format!("{}{closers}", shown.trim_end()) }
        text = &shown[..clear(shown)];
        if text.len() == shown.len() { break }
    }
    text.to_owned()
}

/// The parser's own tables are close enough to find where a text is.
fn events(text: &str, tables: bool) -> OffsetIter<'_> { Parser::new_ext(text, if tables { Options::ENABLE_TABLES } else { Options::empty() }).into_offset_iter() }

/// Up to where the lines of `text` say what they are. The last one can be the start of several kinds of block.
fn clear(text: &str, tables: bool) -> usize {
    let line = |end: usize| text[..end].rfind('\n').map_or(0, |i| i + 1);
    let last = line(text.len());
    let content = content(&text[last..]);
    // A line of code or of an HTML block is one whatever it says, but it can be the fence that ends the code.
    for (event, range) in events(text, tables).filter(|(_, range)| range.end > last) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) if range.start < last => {
                let may_end = !content.is_empty() && content.chars().all(|c| "`~ \t".contains(c));
                return if may_end { last } else { text.len() };
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Indented) | Tag::HtmlBlock) => return text.len(),
            _ => {}
        }
    }
    let digits = content.trim_start_matches(|c: char| c.is_ascii_digit());
    let starts = last < text.len() && (
        // Such as `-`, which can be of a list, a heading or a rule.
        content.chars().all(|c| " \t\r-+*_=#`~|:>".contains(c)) || content.len() - digits.len() < 10 && matches!(digits, "" | "." | ")")
        // The language of the code after a fence, the kind of an alert and a link definition say it at the end of the line.
        || ["```", "~~~", "[!"].iter().any(|start| content.starts_with(start)) || content.starts_with('[') && content.split_once(']').is_none_or(|(_, after)| after.is_empty() || after.starts_with(':')));
    let end = if starts { last } else { text.len() };
    // A table's header is one only with the line after it.
    if tables && end > 0 {
        let row = line(end - usize::from(text[..end].ends_with('\n')));
        let is_row = |line: &str| self::content(line).starts_with('|');
        if is_row(&text[row..end]) && (row == 0 || !is_row(&text[line(row - 1)..row])) { return row }
    }
    end
}

/// What is in a line after the markers of the quotes and list items that it is in.
fn content(line: &str) -> &str {
    let mut line = line;
    loop {
        line = line.trim_start();
        let marker = line.trim_start_matches(|c: char| c.is_ascii_digit());
        // A list's number has at most nine digits.
        if line.len() - marker.len() > 9 { return line }
        let marker = if marker.len() == line.len() { line.strip_prefix(['-', '+', '*']) } else { marker.strip_prefix(['.', ')']) };
        match line.strip_prefix('>').or(marker.filter(|after| after.starts_with([' ', '\t']))) {
            Some(after) => line = after,
            None => return line,
        }
    }
}

/// Where the text starts that goes on at the end of `text`, if any does. Code isn't one.
fn open_text(text: &str, tables: bool) -> Option<usize> {
    let line_ended = text.ends_with('\n');
    if line_ended && text[..text.len() - 1].trim_end_matches([' ', '\t', '\r']).ends_with('\n') { return None }
    let mut open = None;
    for (event, range) in events(text, tables) {
        let Event::Start(tag) = event else { continue };
        let goes_on = text[range.end..].trim().is_empty();
        match tag {
            Tag::Paragraph | Tag::Item if goes_on => open = Some(range.start),
            // A row that is short has empty cells at its end.
            Tag::Heading { .. } | Tag::TableCell if goes_on && !range.is_empty() => open = (!line_ended).then_some(range.start),
            Tag::CodeBlock(_) | Tag::HtmlBlock if goes_on => open = None,
            _ => {}
        }
    }
    open
}

/// A marker that waits for the one that ends it: where it is, its character, and how many of them.
struct Opener { at: usize, marker: u8, count: usize }

/// The last one in `open` whose marker is one of `markers`. It looks at no more than 100, as a source that repeats itself can
/// have thousands, and as many markers that end none.
fn last(open: &[Opener], markers: &[u8]) -> Option<usize> {
    (open.len().saturating_sub(100)..open.len()).rev().find(|&i| markers.contains(&open[i].marker))
}

/// Up to where `text` shows, and what closes the spans and links that are open there.
fn close(text: &str, strikethrough: bool) -> (usize, String) {
    let bytes = text.as_bytes();
    let run = |at: usize| bytes[at..].iter().take_while(|b| **b == bytes[at]).count();
    let mut open: Vec<Opener> = Vec::new();
    let mut code = String::new();
    let (mut at, mut end) = (0, text.len());
    while at < end {
        match bytes[at] {
            // What is after it says whether it shows.
            b'\\' => if at + 1 == end { end = at } else { at += 2 },
            b'`' => {
                let count = run(at);
                let mut close = at + count;
                while close < end && !(bytes[close] == b'`' && run(close) == count) { close += if bytes[close] == b'`' { run(close) } else { 1 } }
                if close < end {
                    at = close + count;
                    continue;
                }
                // Backticks at the end can be the first ones of the span's own.
                let shown = text[at + count..].trim_end_matches('`').trim_end();
                if shown.trim_start().is_empty() { end = at } else {
                    end = at + count + shown.len();
                    // A span loses a space at its start only with one at its end, and one before the end keeps a backtick apart.
                    code = if shown.starts_with([' ', '\n']) || shown.ends_with('`') { " ".into() } else { String::new() };
                    code.push_str(&"`".repeat(count));
                }
                break;
            }
            b'<' if may_be_tag(&text[at..]) => end = at,
            // An image comes with its whole source.
            b'!' if at + 1 == end => end = at,
            b'[' => {
                let image = at > 0 && bytes[at - 1] == b'!' && !text[..at - 1].ends_with('\\');
                open.push(Opener { at: if image { at - 1 } else { at }, marker: if image { b'!' } else { b'[' }, count: 1 });
                at += 1;
            }
            b']' => {
                let Some(link) = last(&open, b"[!") else {
                    at += 1;
                    continue;
                };
                let after = &text[at + 1..];
                if after.is_empty() { end = at } else if let Some(length) = after.strip_prefix('(').map(destination) {
                    match length {
                        Destination::Open => end = at,
                        Destination::Ends(length) => {
                            open.truncate(link);
                            at += 2 + length;
                        }
                        Destination::None => {
                            open.remove(link);
                            at += 1;
                        }
                    }
                } else {
                    open.remove(link);
                    at += 1;
                }
            }
            marker @ (b'*' | b'_' | b'~') if marker != b'~' || strikethrough => {
                let count = run(at);
                let before = text[..at].chars().next_back();
                let Some(after) = text[at + count..].chars().next() else {
                    // It can start or end a span.
                    if !letter(before) || open.iter().any(|o| o.marker == marker) { end = at }
                    break;
                };
                let (mut left, (opens, closes)) = (count, flanks(marker, before, after));
                while closes && left > 0 && let Some(i) = last(&open, &[marker]) {
                    let used = open[i].count.min(left);
                    (open[i].count, left) = (open[i].count - used, left - used);
                    open.truncate(if open[i].count == 0 { i } else { i + 1 });
                }
                if opens && left > 0 && (marker != b'~' || left <= 2) { open.push(Opener { at: at + count - left, marker, count: left }) }
                at += count;
            }
            // The markers in an address are its own, but one at its end can close a span.
            b'h' if ["https://", "http://"].iter().any(|scheme| text[at..].starts_with(scheme)) => match text[at..].find(|c: char| c.is_whitespace() || "*<>)]`".contains(c)) {
                Some(length) => at += length,
                None => {
                    end = text.trim_end_matches('_').len();
                    break;
                }
            },
            _ => at += 1,
        }
    }
    if let Some(image) = open.iter().position(|o| o.marker == b'!') {
        end = open[image].at;
        code.clear();
        open.truncate(image);
    }
    // One with nothing after it yet says nothing, and `[x` can be of a task or a note.
    while code.is_empty() && let Some(last) = open.last() {
        let shown = text[last.at + last.count..end].trim();
        if shown.chars().count() > usize::from(last.marker == b'[') { break }
        end = last.at;
        open.pop();
    }
    let closers = open.iter().rev().map(|o| if o.marker == b'[' { "]()".into() } else { char::from(o.marker).to_string().repeat(o.count) });
    (end, closers.fold(code, |all, closer| all + &closer))
}

fn letter(c: Option<char>) -> bool { c.is_some_and(char::is_alphanumeric) }

/// Whether markers with `before` and `after` around them can start a span, and end one. As in CommonMark, but one in the
/// middle of a word, which is rare, starts none.
fn flanks(marker: u8, before: Option<char>, after: char) -> (bool, bool) {
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let (starts, ends) = (!space(Some(after)) && !letter(before), !space(before) && (letter(before) || !letter(Some(after))));
    (starts, ends && (marker != b'_' || !letter(Some(after))))
}

/// What is after the `](` of a link: an end after so many bytes, a text without its end, or no destination.
enum Destination { Ends(usize), Open, None }

fn destination(text: &str) -> Destination {
    let (mut depth, mut quote, mut spaced) = (0, None, false);
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match (c, quote) {
            ('\\', _) => { chars.next(); }
            (c, Some(q)) => if c == q { quote = None },
            ('<', None) if at == 0 => quote = Some('>'),
            (')', None) if depth == 0 => return Destination::Ends(at + 1),
            (c, None) if c.is_whitespace() => spaced = at > 0,
            ('"' | '\'', None) if spaced => quote = Some(c),
            // Only a title can come after a space.
            (_, None) if spaced => return Destination::None,
            ('(', None) => depth += 1,
            (')', None) => depth -= 1,
            _ => {}
        }
    }
    Destination::Open
}

/// Whether `text`, which starts with a `<`, can become a tag or an address when more comes.
fn may_be_tag(text: &str) -> bool {
    let mut quote = None;
    let name = &text[1..];
    if !(name.is_empty() || name.starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c))) { return false }
    let mut spaced = false;
    name.chars().all(|c| match quote {
        Some(q) => { if c == q { quote = None } true }
        None => {
            if spaced && matches!(c, '"' | '\'') { quote = Some(c) }
            spaced |= c.is_whitespace();
            !matches!(c, '<' | '>' | '\n') && (!spaced || c.is_alphanumeric() || c.is_whitespace() || "\"'=/:-_".contains(c))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parse::{Block, Inlines};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const ALL: [MarkdownExtension; 6] = [MarkdownExtension::Strikethrough, MarkdownExtension::Autolinks, MarkdownExtension::Alerts, MarkdownExtension::Tables, MarkdownExtension::FrontMatter, MarkdownExtension::Html];

    fn random(seed: &mut u64, n: usize) -> usize {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (*seed >> 33) as usize % n
    }

    /// Chunks of any length, also ones that cut a line break or a marker in two, in the examples of Jewel's parser
    /// tests and in pieces that stay open.
    #[test]
    fn a_finished_document_is_the_one_that_its_source_gives() {
        let spec: Vec<String> = serde_json::from_str(include_str!("../../../../parity/jewel_markdown_spec/sources.json")).unwrap();
        let pieces = ["```", "~~~\n", "**", "*", "_", "`", "``", "[", "](", "![a](b", "\r\n", "\r", "\\", "> [!NOTE]\n", "| a | b |\n|---|---|\n| c", "|", "[a]: b\n", "[a]", "<b", "</b>", "<div>\n", "-", "1.", "#", "é", "~~x", "https://a_b"];
        let mut seed = 11;
        for round in 0..600 {
            let mut source = String::new();
            for _ in 0..1 + random(&mut seed, 8) {
                source += if random(&mut seed, 2) == 0 { &spec[random(&mut seed, spec.len())] } else { pieces[random(&mut seed, pieces.len())] };
                source += ["", "\n", "\n\n", " ", "\r\n"][random(&mut seed, 5)];
            }
            let extensions = if round % 4 == 0 { &[][..] } else { &ALL };
            let mut document = MarkdownDocument::parse_with("", extensions);
            let mut at = 0;
            while at < source.len() {
                let mut to = (at + 1 + random(&mut seed, 9)).min(source.len());
                while !source.is_char_boundary(to) { to += 1 }
                document.append(&source[at..to]);
                at = to;
            }
            document.finish();
            let whole = MarkdownDocument::parse_with(&source, extensions);
            assert!(document == whole, "{source:?}\ngives {:#?}\nand not {:#?}", document.blocks, whole.blocks);
        }
    }

    #[test]
    fn an_edit_replaces_what_has_arrived() {
        let mut document = MarkdownDocument::parse("");
        document.append("**Old");
        document.edit("New **te");
        assert!(document == MarkdownDocument::parse("New **te"), "an edited source shows as it is");
        document.append("xt**");
        document.finish();
        assert!(document == MarkdownDocument::parse("New **text**"));
    }

    /// What an answer can have. Its texts have each kind of span, and lines that start as another kind of block than they are.
    const ANSWER: &str = concat!(
        "# An *answer* with `code`\n\nSome **bold *and italic* text**, `a * b`, ``two ` ticks``, ~~struck~~, __strong__ and _this_ one.\n",
        "A [link with **bold**](https://example.com/a_b \"Title\") and [another](<b c>), but [1], a[0], [x] and (this) aren't. 2 * 3 is 6, and snake_case_name and https://example.com/_a_b stay.\n\n",
        "Before a list:\n- One **item**\n- Two\n  - Nested `code`\n  - *More*\n- - Three\n\n10. Ten\n11. Eleven **bold**\n\n",
        "> A quote with **bold\n> on two** lines\n\n> [!NOTE]\n> An *alert*\n\n",
        "```rust\nlet a = \"**not bold**\";\n\n- `\n``\n| a |\n42\n```\n\n~~~\nmore\n~~~\n\n    indented *code*\n\n",
        "| Name | **Bold** |\n|:--|--:|\n| `a` | *b* c |\n| [d](e) | f |\n\n",
        "---\n\n[reference]: https://example.com\n\nA [reference] and ![an `old` image](a.png \"T\") here, a \\*star\\* and 1 < 2.\r\nAfter a <kbd>K</kbd> and <https://example.com>.\r\n\r\nThe end\n",
    );
    const PLAIN: [MarkdownExtension; 3] = [MarkdownExtension::Strikethrough, MarkdownExtension::Alerts, MarkdownExtension::Tables];

    /// Texts by their places: the kinds of the blocks around each, and its characters, each with its look.
    type Texts = BTreeMap<String, (String, Vec<(char, String)>)>;

    /// Puts the texts of `blocks` into `into`.
    fn texts(blocks: &[impl std::borrow::Borrow<Block>], place: &str, kinds: &str, into: &mut Texts) {
        for (i, block) in blocks.iter().enumerate() {
            let place = format!("{place}.{i}");
            let mut text = |place: &str, kind: &str, inlines: &Inlines| {
                let look = |at: usize| inlines.runs.iter().find(|r| r.range.contains(&at)).map(|r| format!("{} {} {:?} {} {}", r.emphasis, r.strong, r.code, r.link, r.struck)).unwrap_or_default();
                into.insert(place.into(), (format!("{kinds} {kind}"), inlines.text.char_indices().map(|(at, c)| (c, look(at))).collect()));
            };
            match block.borrow() {
                Block::Paragraph(inlines) => text(&place, "p", inlines),
                Block::Heading(level, inlines) => text(&place, &format!("h{level}"), inlines),
                Block::Code(code, _) => text(&place, "code", &Inlines::code(code)),
                Block::Rule => text(&place, "rule", &Inlines::default()),
                Block::Table(table) => for (y, row) in table.rows.iter().enumerate() {
                    for (x, cell) in row.iter().enumerate() { text(&format!("{place}.{y}.{x}"), "cell", cell) }
                },
                Block::Quote(blocks) => texts(blocks, &place, &format!("{kinds} quote"), into),
                Block::Alert(alert, blocks) => texts(blocks, &place, &format!("{kinds} {alert:?}"), into),
                Block::List(list) => for (n, item) in list.items.iter().enumerate() { texts(item, &format!("{place}.{n}"), &format!("{kinds} {:?}", list.marker), into) },
                other => panic!("{other:?}"),
            }
        }
    }
    fn texts_of(document: &MarkdownDocument) -> Texts {
        let mut into = BTreeMap::new();
        texts(&document.blocks, "", "", &mut into);
        into
    }

    /// A text that shows stays, with its look, and in the same kind of block: only more comes after it.
    #[test]
    fn what_shows_is_already_as_in_the_finished_document() {
        for extensions in [&PLAIN[..], &[]] {
            let finished = texts_of(&MarkdownDocument::parse_with(ANSWER, extensions));
            let mut document = MarkdownDocument::parse_with("", extensions);
            for (at, c) in ANSWER.char_indices() {
                document.append(c.encode_utf8(&mut [0; 4]));
                for (place, (kind, text)) in texts_of(&document) {
                    let end = &ANSWER[ANSWER[..at].char_indices().rev().nth(40).map_or(0, |(i, _)| i)..at + c.len_utf8()];
                    let whole = finished.get(&place).unwrap_or_else(|| panic!("no text is at {place} after {end:?}, but {text:?} shows"));
                    assert_eq!(kind, whole.0, "at {place} after {end:?}");
                    assert!(whole.1.starts_with(&text), "after {end:?}: {text:?} shows, and {:?} comes", whole.1);
                }
            }
            document.finish();
            assert_eq!(texts_of(&document), finished);
        }
    }

    #[test]
    fn a_marker_that_was_never_closed_shows_when_its_paragraph_ends() {
        let mut document = MarkdownDocument::parse("");
        document.append("- Not **bold\n");
        assert!(document == MarkdownDocument::parse("- Not **bold**"));
        document.append("\n");
        assert!(document == MarkdownDocument::parse("- Not **bold"));
    }

    /// Such as the output of a model that is stuck.
    #[test]
    fn the_same_text_again_and_again_can_be_appended_to() {
        for piece in ["!", "<", "<a ", "<a", "[", "[a](", "[a]", "*", "**a ", "_a", "`", "`a ", "\\", "~~a ", "- ", "- [\n", "- *\n", "> ", "1. !\n", "| ", "| !\n"] {
            let mut document = MarkdownDocument::parse_with("Wow ", &PLAIN);
            document.append(&piece.repeat(30_000 / piece.len()));
            document.append(piece);
            assert!(!document.blocks.is_empty(), "{piece:?}");
        }
    }

    /// Only the last one can be the start of an image.
    #[test]
    fn exclamation_marks_show() {
        let mut document = MarkdownDocument::parse("");
        document.append("Wow!!!");
        assert!(document == MarkdownDocument::parse("Wow!!"));
    }

    #[test]
    fn a_line_with_bars_is_a_text_without_tables() {
        let mut document = MarkdownDocument::parse("");
        document.append("| **bold | b |\n|---|---|\n| c");
        assert!(document == MarkdownDocument::parse("| **bold | b |\n|---|---|\n| c**"));
    }

    /// Only a fence can end code, so no other line waits for what it becomes.
    #[test]
    fn code_shows_as_it_arrives() {
        for line in ["[1, 2", "| a", "42", "- ", "<b", "**a"] {
            let source = format!("> ```\n> let a\n> {line}");
            let mut document = MarkdownDocument::parse_with("", &PLAIN);
            document.append(&source);
            assert_eq!(texts_of(&document), texts_of(&MarkdownDocument::parse_with(&source, &PLAIN)), "{line:?}");
        }
    }

    /// The view keeps the layout of a block while it is the same one.
    #[test]
    fn text_that_arrives_changes_the_last_block_only() {
        let mut document = MarkdownDocument::parse_with("", &PLAIN);
        for chunk in ANSWER.split_inclusive(' ') {
            let before = document.blocks.clone();
            document.append(chunk);
            for (i, block) in before.iter().enumerate().take(before.len().saturating_sub(1)) { assert!(Arc::ptr_eq(block, &document.blocks[i]), "the block {i} after {chunk:?}") }
        }
        assert!(document.blocks.len() > 10);
    }

    #[test]
    fn a_line_that_can_be_nothing_else_shows_at_once() {
        for source in ["    42", "    [abc", "- a\n\n      42", "<div>\n42", "<pre>\n[abc", "> <div>\n> 42", "1234567890", "1234567890. a"] {
            for extensions in [&[][..], &ALL[..]] {
                let mut document = MarkdownDocument::parse_with("", extensions);
                document.append(source);
                assert_eq!(document.blocks, MarkdownDocument::parse_with(source, extensions).blocks, "{source:?}");
            }
        }
        // The number is too long for a list.
        let mut document = MarkdownDocument::parse("");
        document.append("1234567890. ");
        assert_eq!(document.blocks, MarkdownDocument::parse("1234567890.").blocks);
    }
}
