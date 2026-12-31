//! Blocks back to Markdown source, for copying a selection. Jewel only copies plain text.
//!
//! What it writes reads as the same document, but not always as the same characters: `_a_` comes back as `*a*`.
use super::front_matter::{is_blank, unquoted};
use super::parse::{Block, Code, ImageRun, Inlines, List, Marker, Table};
use crate::ruwel::theme::Texts;
use rune::Align;
use std::borrow::Borrow;
use std::cmp::Reverse;
use std::ops::Range;

/// The Markdown of the texts `first..=last` of `blocks`, counted as the view draws them: a text for each paragraph,
/// heading, code block and alert's title, and one for each item's marker, before the item's. `from` is where the first one starts,
/// and `to` where the last one ends, in bytes. In one text it's the text without its block's marker. The titles of alerts are in `fixed`.
pub(super) fn markdown(blocks: &[impl Borrow<Block>], (first, from): (usize, usize), (last, to): (usize, usize), fixed: &Texts) -> String {
    let mut writer = Writer { first, from, last, to, next: 0, fixed };
    writer.blocks(blocks).into_iter().map(|b| b.source).collect::<Vec<_>>().join("\n\n")
}

struct Writer<'a> { first: usize, from: usize, last: usize, to: usize, next: usize, fixed: &'a Texts }

/// A block's source, and for a list its bullet or what follows its numbers: two lists with the same one are one.
struct Written { source: String, paragraph: bool, list: Option<char> }

impl Writer<'_> {
    /// The bytes selected in the next text, which is `len` long.
    fn range(&mut self, len: usize) -> Option<Range<usize>> {
        let n = self.next;
        self.next += 1;
        (self.first..=self.last).contains(&n).then(|| (if n == self.first { self.from } else { 0 })..(if n == self.last { self.to.min(len) } else { len }))
    }

    fn blocks(&mut self, blocks: &[impl Borrow<Block>]) -> Vec<Written> {
        let mut out: Vec<Written> = Vec::new();
        for block in blocks {
            let block: &Block = block.borrow();
            let last = out.last().and_then(|b| b.list);
            let blocks = self.block(block, if last == Some('-') { '*' } else { '-' });
            // Only a block that doesn't show can be between two lists with the same numbers.
            if last.is_some() && blocks.first().is_some_and(|b| b.list == last) { out.push(Written { source: "<!-- -->".into(), paragraph: false, list: None }) }
            out.extend(blocks);
        }
        out
    }

    fn block(&mut self, block: &Block, bullet: char) -> Vec<Written> {
        let one = self.first == self.last;
        let written = |source: String| Written { source, paragraph: false, list: None };
        let block = match block {
            Block::Paragraph(i) => self.range(i.text.len()).map(|range| {
                let source = inlines(i, range);
                Written { paragraph: true, ..written(source) }
            }),
            Block::Heading(level, i) => self.range(i.text.len()).map(|range| {
                let source = inlines(i, range);
                // A heading is one line, and a `#` at its end would close it.
                let line = source.replace("\\\n", " ");
                let line = match line.strip_suffix('#') { Some(rest) if !rest.ends_with('\\') => format!("{rest}\\#"), _ => line };
                written(if one { source } else { format!("{} {line}", "#".repeat(usize::from(*level))) })
            }),
            Block::Code(code, fence) => self.range(code.len()).map(|range| {
                let code = &code[range];
                let language = fence.as_ref().map_or(String::new(), |f| raw(&f.language, "\\&"));
                // A line of backticks that opens a block can't have another one after them.
                let (mark, space) = if language.contains('`') { ('~', " ") } else { ('`', "") };
                let marks = mark.to_string().repeat(longest(code, mark).max(2) + 1);
                written(if one { code.to_owned() } else { format!("{marks}{space}{language}\n{code}\n{marks}") })
            }),
            Block::Alert(alert, blocks) => {
                let title = alert.title(self.fixed);
                let range = self.range(title.len());
                let source = self.blocks(blocks).into_iter().map(|b| b.source).collect::<Vec<_>>().join("\n\n");
                if one {
                    Some(written(range.map_or(source, |range| title[range].to_owned())))
                } else {
                    let tag = format!("[!{}]", alert.kind());
                    (range.is_some() || !source.is_empty()).then(|| written(indented(format!("{tag}\n{source}").trim_end(), "> ", ">")))
                }
            }
            Block::Quote(blocks) => {
                let source = self.blocks(blocks).into_iter().map(|b| b.source).collect::<Vec<_>>().join("\n\n");
                (!source.is_empty()).then(|| written(if one { source } else { indented(&source, "> ", ">") }))
            }
            Block::List(list) => self.list(list, bullet),
            // `___` is no heading's line under a text, and no list's bullet.
            Block::Rule => (self.first < self.next && self.next <= self.last).then(|| written("___".into())),
            Block::Attributed(_, block) => return self.block(block, bullet),
            Block::Table(table) => self.table(table),
            Block::FrontMatter(rows) => self.front_matter(rows),
            Block::Item(blocks) => return self.blocks(blocks),
        };
        block.into_iter().filter(|b| !b.source.is_empty()).collect()
    }

    fn table(&mut self, table: &Table) -> Option<Written> {
        let written = |source: String| Written { source, paragraph: false, list: None };
        let rows: Vec<Vec<Option<String>>> = table.rows.iter().map(|row| row.iter().map(|cell| self.range(cell.text.len()).map(|range| inlines(cell, range))).collect()).collect();
        if self.first == self.last { return rows.into_iter().flatten().flatten().next().map(written) }
        // A row that the selection only touches is not in it.
        let rows = rows.into_iter().filter(|row| row.iter().all(Option::is_some) || row.iter().flatten().any(|cell| !cell.is_empty()));
        let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
        // A row is one line, and a `|` in a cell would end it.
        let mut lines: Vec<String> = rows.map(|row| line(row.into_iter().map(|cell| cell.unwrap_or_default().replace("\\\n", " ").replace('|', "\\|")).collect())).collect();
        if lines.is_empty() { return None }
        let marks = table.columns.iter().map(|column| match column { None => "---", Some(Align::Center) => ":-:", Some(Align::End) => "--:", Some(_) => ":--" }.to_owned());
        lines.insert(1, line(marks.collect()));
        Some(written(lines.join("\n")))
    }

    fn front_matter(&mut self, rows: &[[Block; 2]]) -> Option<Written> {
        let mut out = vec!["---".to_owned()];
        for [key, value] in rows {
            let Block::Paragraph(key) = key else { continue };
            let key_range = self.range(key.text.len());
            // The parts of the texts, and whether an item is in the selection, maybe with only its bullet.
            let texts: Vec<(Option<&str>, bool)> = match value {
                Block::Paragraph(text) => vec![(self.range(text.text.len()).map(|range| &text.text[range]), true)],
                Block::List(list) => list.items.iter().flatten().filter_map(|item| match item {
                    Block::Paragraph(text) => {
                        let bullet = self.range(1).is_some();
                        let text = self.range(text.text.len()).map(|range| &text.text[range]);
                        Some((text, bullet || text.is_some()))
                    }
                    _ => None,
                }).collect(),
                _ => continue,
            };
            let selected = key_range.clone().map(|range| &key.text[range]).into_iter().chain(texts.iter().filter_map(|text| text.0)).find(|text| !text.is_empty());
            let Some(selected) = selected else { continue };
            if self.first == self.last {
                let text = Inlines { text: selected.to_owned(), ..Default::default() };
                return Some(Written { source: inlines(&text, 0..text.text.len()), paragraph: false, list: None });
            }
            let mut row = format!("{}:", key.text);
            match value {
                Block::List(list) if list.items.is_empty() => row += " []",
                Block::List(_) => for (text, _) in texts.iter().filter(|text| text.1) { row += &format!("\n  - {}", yaml_line(text.unwrap_or_default())) },
                _ => row += &yaml(texts[0].0.unwrap_or_default()),
            }
            out.push(row);
        }
        out.push("---".into());
        (out.len() > 2).then(|| Written { source: out.join("\n"), paragraph: false, list: None })
    }

    fn list(&mut self, list: &List, bullet: char) -> Option<Written> {
        let one = self.first == self.last;
        let mut items: Vec<String> = Vec::new();
        for (i, blocks) in list.items.iter().enumerate() {
            let marker = match list.marker { Marker::Bullet => bullet.to_string(), Marker::Number { start, delimiter } => format!("{}{delimiter}", start + i as u64) };
            let marked = self.range(marker.len()).is_some();
            let mut source = String::new();
            for (n, block) in self.blocks(blocks).into_iter().enumerate() {
                // A paragraph after another block would go on with it.
                if n > 0 { source += if list.tight && !block.paragraph { "\n" } else { "\n\n" } }
                source += &block.source;
            }
            if source.is_empty() && !marked { continue }
            items.push(if one { source } else { format!("{marker} {}", indented(&source, &" ".repeat(marker.len() + 1), "").trim_start()) });
        }
        let source = items.join(if list.tight { "\n" } else { "\n\n" });
        (!items.is_empty()).then_some(Written { source, paragraph: false, list: Some(match list.marker { Marker::Bullet => bullet, Marker::Number { delimiter, .. } => delimiter }) })
    }
}

/// `text` as what follows a key and its `:` in front matter.
fn yaml(text: &str) -> String {
    let lines = text.trim_end_matches('\n');
    if !text.contains('\n') || lines.trim_matches(is_blank).is_empty() { return format!(" {}", yaml_line(lines)) }
    let breaks = text.len() - lines.len();
    // The first line with a text tells how far all of them are indented.
    let first = lines.split('\n').position(|line| !line.trim_matches(is_blank).is_empty());
    let lines: String = lines.split('\n').enumerate().map(|(n, line)| match line {
        line if line.trim_matches(is_blank).is_empty() => "\n".into(),
        line => format!("\n  {}", if Some(n) == first { line.trim_start_matches(is_blank) } else { line }),
    }).collect();
    let end = match breaks { 0 => "-", 1 => "", _ => "+" };
    format!(" |{end}{lines}{}", "\n".repeat(breaks.saturating_sub(1)))
}

/// A text of one line in front matter, in quotes if it would be read as another one without them.
fn yaml_line(text: &str) -> String {
    let is_mark = matches!(text.strip_prefix(['|', '>']), Some("" | "+" | "-"));
    let is_list = text.starts_with('[') && text.ends_with(']');
    if text.is_empty() || is_mark || is_list || unquoted(text) != text { format!("\"{text}\"") } else { text.to_owned() }
}

/// `source` with `prefix` before each line, or `blank` before one without text.
fn indented(source: &str, prefix: &str, blank: &str) -> String {
    source.split('\n').map(|line| if line.is_empty() { blank.to_owned() } else { format!("{prefix}{line}") }).collect::<Vec<_>>().join("\n")
}

/// How many `c` are next to each other at most.
fn longest(text: &str, c: char) -> usize { text.split(|other| other != c).map(str::len).max().unwrap_or(0) }

/// What is around a piece of text.
#[derive(Clone, Copy, PartialEq)]
enum Mark { Link(usize), Strong, Emphasis, Struck }

/// The source of the bytes `range` of `i`, without the spaces and line breaks around it.
fn inlines(i: &Inlines, range: Range<usize>) -> String {
    let mut cuts: Vec<usize> = i.runs.iter().map(|r| &r.range).chain(i.links.iter().map(|l| &l.range)).chain(i.images.iter().map(|i| &i.range))
        .flat_map(|r| [r.start, r.end]).chain([range.start, range.end]).filter(|at| range.start <= *at && *at <= range.end).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let marks = |at: usize| {
        let run = i.runs.iter().find(|r| r.range.contains(&at));
        let link = i.links.iter().position(|l| l.range.contains(&at)).map(Mark::Link);
        link.into_iter().chain(run.into_iter().flat_map(|r| [(r.strong, Mark::Strong), (r.emphasis, Mark::Emphasis), (r.struck, Mark::Struck)]).filter(|m| m.0).map(|m| m.1)).collect::<Vec<_>>()
    };
    let marked: Vec<Vec<Mark>> = cuts.iter().map(|at| marks(*at)).collect();
    let mut out = Out { i, source: String::new(), open: Vec::new(), space: String::new() };
    let code = |at: usize| i.runs.iter().find(|r| r.range.contains(&at)).and_then(|r| r.code);
    // Code after code with the same marks, which HTML can have, is one: their backticks would touch.
    let joined = |n: usize| code(cuts[n]) == Some(Code::Inline) && code(cuts[n - 1]) == Some(Code::Inline) && marked[n] == marked[n - 1];
    for n in 0..cuts.len() - 1 {
        if n > 0 && joined(n) { continue }
        let end = (n + 1..cuts.len() - 1).find(|n| !joined(*n)).unwrap_or(cuts.len() - 1);
        let (start, text) = (cuts[n], &i.text[cuts[n]..cuts[end]]);
        let mut on = marked[n].clone();
        // What goes on for longer is around what doesn't.
        on.sort_by_key(|mark| Reverse(marked[n..marked.len() - 1].iter().take_while(|on| on.contains(mark)).count()));
        if let Some(image) = i.images.iter().find(|image| image.range.contains(&start)) {
            out.piece(&on, &image_source(image));
        } else if let Some(code) = code(start) {
            out.piece(&on, &match code { Code::Inline => code_source(text), Code::Html => text.to_owned() });
        } else if let [Mark::Link(n)] = on[..] && i.links[n].range == (start..cuts[end]) && is_address(text, &i.links[n].url) {
            out.piece(&[], &format!("<{text}>"));
        } else {
            out.text(&on, text);
        }
    }
    out.close(&[]);
    out.source
}

/// The source so far, the marks open in it, and the spaces that come next. Those are outside the marks, as `**a **`
/// isn't strong.
struct Out<'a> { i: &'a Inlines, source: String, open: Vec<Mark>, space: String }

impl Out<'_> {
    fn text(&mut self, on: &[Mark], text: &str) {
        let trimmed = text.trim_start();
        self.space += &text[..text.len() - trimmed.len()];
        let text = trimmed.trim_end();
        if text.is_empty() { return }
        self.marks(on);
        for (n, line) in text.split('\n').enumerate() {
            if n > 0 { self.source += "\\\n" }
            self.escaped(if n > 0 { line_start(line) } else { line });
        }
        self.space = trimmed[text.len()..].to_owned();
    }

    /// Adds `source`, which is Markdown.
    fn piece(&mut self, on: &[Mark], source: &str) {
        self.marks(on);
        self.source += source;
    }

    /// Closes the marks that aren't in `on`, and opens the ones that aren't open.
    fn marks(&mut self, on: &[Mark]) {
        self.close(on);
        let space = std::mem::take(&mut self.space);
        if !self.source.is_empty() {
            for (n, line) in space.split('\n').enumerate() {
                if n > 0 { self.source += "\\\n" }
                self.source += &raw(if n > 0 { line_start(line) } else { line }, "");
            }
        }
        for mark in on {
            if self.open.contains(mark) { continue }
            // Not an image.
            if matches!(mark, Mark::Link(_)) && self.source.ends_with('!') { self.source.insert(self.source.len() - 1, '\\') }
            self.source += match mark { Mark::Link(_) => "[", Mark::Strong => "**", Mark::Emphasis => "*", Mark::Struck => "~~" };
            self.open.push(*mark);
        }
    }

    fn close(&mut self, on: &[Mark]) {
        let keep = self.open.iter().take_while(|mark| on.contains(mark)).count();
        for mark in self.open.split_off(keep).into_iter().rev() {
            match mark {
                Mark::Link(n) => self.source += &format!("]({})", destination(&self.i.links[n].url)),
                Mark::Strong => self.source += "**",
                Mark::Emphasis => self.source += "*",
                Mark::Struck => self.source += "~~",
            }
        }
    }

    /// Adds `line`, with a backslash before what would mean something in Markdown.
    fn escaped(&mut self, line: &str) {
        let at_start = self.source.is_empty() || self.source.ends_with('\n');
        // A list's number: the backslash goes before what follows it.
        let number = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let before = self.source.chars().next_back();
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        for (n, &(at, c)) in chars.iter().enumerate() {
            let next = chars.get(n + 1).map(|c| c.1);
            let last = if n == 0 { before } else { Some(chars[n - 1].1) };
            let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
            let first = at_start && at == 0;
            let escape = match c {
                '\\' | '`' | '[' | ']' | '~' => true,
                '*' => first || !(space(last) && space(next)),
                '_' => !(word(last) && word(next)),
                '<' => !space(next),
                '&' => line[at..].find(';').is_some_and(|end| line[at + 1..at + end].chars().all(|c| c.is_ascii_alphanumeric() || c == '#')),
                '>' | '=' => first,
                '#' => first && (space(next) || next == Some('#')),
                '-' | '+' => first && (space(next) || next == Some(c)),
                '.' | ')' => at_start && number > 0 && at == number && space(next),
                _ => false,
            };
            if escape { self.source.push('\\') }
            self.source += &raw(c.encode_utf8(&mut [0; 4]), "");
        }
    }
}

/// Whether a link that shows `text` and goes to `url` can be `<text>`, by CommonMark's rules for a URI and an email.
fn is_address(text: &str, url: &str) -> bool {
    let word = |s: &str, marks: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || marks.contains(c));
    let uri = text.split_once("://").is_some_and(|(scheme, _)| (2..=32).contains(&scheme.len()) && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && word(scheme, "+.-"));
    // `<!a` and `<?` would start HTML.
    let email = !text.starts_with(['!', '?']) && text.split_once('@').is_some_and(|(name, host)| word(name, ".!#$%&'*+/=?^_`{|}~-") && host.split('.').all(|part| part.len() < 64 && word(part, "-") && !part.starts_with('-') && !part.ends_with('-')));
    (text == url && uri || url.strip_prefix("mailto:") == Some(text) && email) && !text.contains(|c: char| c.is_whitespace() || c.is_control() || "<>".contains(c))
}

/// `line` as Markdown reads it, without the spaces at its start. A `#` after them would be a heading's.
fn line_start(line: &str) -> &str { line.trim_start_matches([' ', '\t']) }

/// `code` between more backticks than it has next to each other. A line break, which only HTML can have in it, is a space.
fn code_source(code: &str) -> String {
    let code = &code.replace(['\n', '\r'], " ");
    let ticks = "`".repeat(longest(code, '`') + 1);
    let pad = if code.starts_with('`') || code.ends_with('`') || code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty() { " " } else { "" };
    format!("{ticks}{pad}{code}{pad}{ticks}")
}

/// `text` with a backslash before each of `marks`, and a line break as an entity: it would end a line of the source.
fn raw(text: &str, marks: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' => out += "&#10;",
            '\r' => out += "&#13;",
            _ => {
                if marks.contains(c) { out.push('\\') }
                out.push(c);
            }
        }
    }
    out
}

fn image_source(ImageRun { url, alt, title, width, height, .. }: &ImageRun) -> String {
    let title = title.as_ref().map_or(String::new(), |t| format!(" \"{}\"", raw(t, "\\\"&")));
    let sides: Vec<String> = [("width", width), ("height", height)].into_iter().filter_map(|(side, v)| Some(format!("{side}={}", (*v)?))).collect();
    let size = if sides.is_empty() { String::new() } else { format!("{{{}}}", sides.join(" ")) };
    format!("![{}]({}{title}){size}", raw(alt, "\\[]*_`<&~"), destination(url))
}

/// Where a link goes, between `<` and `>` if it has to be.
fn destination(url: &str) -> String {
    let plain = !url.is_empty() && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "()<>".contains(c));
    if plain { raw(url, "\\&") } else { format!("<{}>", raw(url, "\\&<>")) }
}

#[cfg(test)]
mod tests {
    use super::super::{MarkdownDocument, MarkdownExtension};
    use super::*;

    const ALL: (usize, usize) = (usize::MAX, usize::MAX);

    fn markdown(blocks: &[impl Borrow<Block>], from: (usize, usize), to: (usize, usize)) -> String { super::markdown(blocks, from, to, &Texts::ENGLISH) }

    /// All of `source` as it is written back.
    fn written(source: &str) -> String {
        let document = MarkdownDocument::parse_with(source, &[MarkdownExtension::Strikethrough, MarkdownExtension::Autolinks, MarkdownExtension::Alerts, MarkdownExtension::Tables, MarkdownExtension::Html]);
        markdown(&document.blocks, (0, 0), ALL)
    }

    #[test]
    fn a_document_comes_back_as_it_was_written() {
        for source in [
            "# Head *ing*\n\nOne **two *three*** `four` ~~five~~\\\n[a **link**](u) and <https://a.b/c_d>, ![An image](a.png \"Title\"){width=20}",
            "- a\n- b\n  1. c\n  2. d\n- e",
            "3) a\n\n   b\n\n4) c",
            "- a\n\n* b",
            "1. a\n\n<!-- -->\n\n1. b\n\n1) c",
            "# \\#\n\n# a #\\#",
            "```a\\\\b\\&amp;\nc\n```\n\nd",
            "> a\n>\n> - b\n>   > c\n\nd",
            "> [!NOTE]\n> a\n>\n> - b\n>   > [!TIP]\n>   > c\n\n> \\[!NOTE\\]\n\nd",
            "a\n\n___\n\nb",
            "| a *b* | `c\\|d` |  |\n| :-- | :-: | --: |\n| \\# e | \\\\\\| | [f](u) |\n\n> |  |\n> | --- |\n> | g |",
            "````rust\nlet a = 1;\n\n```\n````",
            "- a\n  ```\n  b\n\n    c\n  ```",
            "~~~ a`b\nc\n~~~\n\nd",
            "~~~~ a`b\n~~~\n~~~~\n\nd",
            "``a`b`` `` `c ``",
            "***a** b* **[c](u) d**",
            "[a](<b c>) [d](<>)",
            "\\<3 < d&#13;e **f**&#13;\\\n\u{a0}g <",
            "[a](<b&#10;c&#13;>) ![d&#10;&#10;\\&amp;\\<](<e&#10;f\\<> \"g&#10;&#10;h\\\"\\&amp;<\")",
            "```a&#10;b<\\&amp;\nc\n```\n\nd",
            "`a`**`b`**[`c`](u)[`d`](u)~~`e`~~",
            "<ab://c> [a://b](a://b) [1a://b](1a://b) <a.b@c-d.e> [a@-b](mailto:a@-b) [a\"@b](mailto:a\"@b) [!a@b](mailto:!a@b)",
        ] {
            assert_eq!(written(source), source);
        }
        assert_eq!(written("a\n===\n\n+ __b__\n+ _c_\n\n    d"), "# a\n\n- **b**\n\n- *c*\n\n  d");
        assert_eq!(written("<h2>a</h2>\n\n<ul><li>b <b>c</b></li></ul>"), "## a\n\n- b **c**");
        assert_eq!(written("<code>a&#10;&#10;b</code>"), "`a  b`");
        // Spaces after a line break aren't kept.
        assert_eq!(written("a<br> # b<br> **- c**<br>  1. d"), "a\\\n\\# b\\\n**- c**\\\n1\\. d");
        assert_eq!(written("a <code>b</code><code>c</code> **<code>d</code><code>`</code>** e"), "a `bc` **`` d` ``** e");
    }

    /// What a text shows, and not what it could mean.
    #[test]
    fn a_text_that_looks_like_markdown_is_escaped() {
        for (shown, source) in [
            ("*a* _b_ `c` [d](e) ~f~ \\", "\\*a\\* \\_b\\_ \\`c\\` \\[d\\](e) \\~f\\~ \\\\"),
            ("snake_case 2 * 3 a & b < c! #tag", "snake_case 2 * 3 a & b < c! #tag"),
            ("&amp; <b> <1@b.c>", "\\&amp; \\<b> \\<1@b.c>"),
            ("# a", "\\# a"), ("- a", "\\- a"), ("> a", "\\> a"), ("12. a", "12\\. a"), ("1.5 a", "1.5 a"), ("---", "\\---"),
        ] {
            let mut document = MarkdownDocument::parse("a");
            let Some(Block::Paragraph(inlines)) = std::sync::Arc::make_mut(&mut document.blocks).first_mut().map(std::sync::Arc::make_mut) else { panic!("a paragraph") };
            inlines.text = shown.into();
            assert_eq!(markdown(&document.blocks, (0, 0), ALL), source);
            assert_eq!(MarkdownDocument::parse(source), document, "{source} reads as {shown}");
        }
    }

    /// The texts of an alert are its title and then those in it.
    #[test]
    fn a_part_of_an_alert_keeps_its_kind() {
        let document = MarkdownDocument::parse_with("a\n\n> [!TIP]\n> b\n>\n> c", &[MarkdownExtension::Alerts]);
        for (from, to, source) in [((0, 0), (1, 2), "a\n\n> [!TIP]"), ((1, 1), (2, 1), "> [!TIP]\n> b"), ((2, 0), (3, 1), "> [!TIP]\n> b\n>\n> c"), ((1, 0), (1, 2), "Ti"), ((3, 0), (3, 1), "c"), ((0, 0), (0, 1), "a")] {
            assert_eq!(markdown(&document.blocks, from, to), source);
        }
    }

    /// Its first row that is in the selection is the header, as a table needs one.
    #[test]
    fn a_part_of_a_table_is_a_table() {
        let document = MarkdownDocument::parse_with("a\n\n|b|**c** d\\|\n|-|-:|\n|e||\n|`f\\|`|g<br>h|\n\ni", &[MarkdownExtension::Tables, MarkdownExtension::Html]);
        // The texts are a, the six cells and i.
        for (from, to, source) in [
            ((0, 0), (7, 1), "a\n\n| b | **c** d\\| |\n| --- | --: |\n| e |  |\n| `f\\|` | g h |\n\ni"),
            ((2, 2), (3, 1), "|  | d\\| |\n| --- | --: |\n| e |  |"),
            ((4, 0), (5, 1), "| `f` |  |\n| --- | --: |"),
            ((2, 0), (2, 1), "**c**"),
        ] {
            assert_eq!(markdown(&document.blocks, from, to), source);
        }
    }

    /// A value needs its key, so that is written whole, also when only a part of it is selected.
    #[test]
    fn front_matter_is_written_as_front_matter() {
        let source = "---\na b: c: *d*\ne:\n  - f\n  - \"\"\n  - \"'g'\"\nh: []\ni: \"\"\nj: \"[k]\"\nl: |\n  m\n    n\n\n  o\np: |-\n  q\n  r\ns: |+\n  t\n\nu: \">\"\n---\n\n# v";
        let document = MarkdownDocument::parse_with(source, &[MarkdownExtension::FrontMatter]);
        assert_eq!(markdown(&document.blocks, (0, 0), ALL), source);
        // The texts are a b, c: *d*, e, a bullet, f, a bullet and so on.
        for (from, to, source) in [
            ((1, 3), (4, 1), "---\na b: *d*\ne:\n  - f\n---"),
            ((0, 1), (2, 0), "---\na b: c: *d*\n---"),
            ((1, 1), (1, 6), ": \\*d\\*"),
            ((4, 0), (4, 1), "f"),
        ] {
            assert_eq!(markdown(&document.blocks, from, to), source);
        }
    }

    #[test]
    fn a_part_of_a_text_keeps_its_styles_and_its_links() {
        let document = MarkdownDocument::parse("# One **two three** [four five](u)\n\n- six\n- seven");
        // One two three four five
        for (from, to, source) in [(4, 7, "**two**"), (0, 10, "One **two th**"), (7, 18, "**three** [four](u)"), (0, 23, "One **two three** [four five](u)")] {
            assert_eq!(markdown(&document.blocks, (0, from), (0, to)), source);
        }
        // The texts are the heading, a bullet, six, a bullet and seven.
        assert_eq!(markdown(&document.blocks, (0, 19), (2, 2)), "# [five](u)\n\n- si");
        assert_eq!(markdown(&document.blocks, (3, 0), (4, 5)), "- seven");
        assert_eq!(markdown(&document.blocks, (4, 0), (4, 5)), "seven");
    }
}
