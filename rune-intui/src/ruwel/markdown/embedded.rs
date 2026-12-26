//! The HTML in a Markdown document to blocks and inlines, as Jewel's `MarkdownProcessor` reads it with
//! `parseEmbeddedHtml` (`MarkdownHtmlConverter` and `MarkdownHtmlInlinesConverter`). An element that Jewel
//! doesn't know leaves nothing as a block, and shows its tags in a text.
use super::html::{self, Element, Node};
use super::parse::{Block, Builder, Code, Fence, ImageRun, Inlines, List, MAX_DEPTH, Marker, Reading, Table, pixels};
use pulldown_cmark::{Event, Tag};
use rune::Align;
use std::ops::Range;

impl Reading {
    /// The blocks of an HTML block. Markdown takes everything up to a blank line as one.
    pub fn html(self, source: &str, depth: usize) -> Vec<Block> {
        html::parse(source).iter().filter_map(|node| self.block(node, depth, 0)).collect()
    }

    /// The block of `node`, which is in `lists` HTML lists.
    fn block(self, node: &Node, depth: usize, lists: usize) -> Option<Block> {
        if depth >= MAX_DEPTH { return None }
        let e = match node {
            // Jewel shows the first block of a text between two elements.
            Node::Text(text) => return self.blocks(text, depth + 1).into_iter().next(),
            Node::Comment(_) => return None,
            Node::Element(e) => e,
        };
        let source = || e.children.iter().fold(String::new(), |mut out, child| { add_source(child, &mut out); out });
        let block = match e.tag.as_str() {
            "p" => Block::Paragraph(self.inlines(&e.children, depth)),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Block::Heading(e.tag.as_bytes()[1] - b'0', self.inlines(&e.children, depth)),
            "li" => Block::Item(self.item(&e.children, depth, lists)),
            "ol" | "ul" => Block::List(List {
                marker: if e.tag == "ol" { Marker::Number { start: 1, delimiter: '.' } } else { Marker::Bullet },
                tight: true,
                outermost: lists == 0,
                items: e.children.iter().filter_map(|child| self.block(child, depth + 1, lists + 1)).filter_map(|block| match block { Block::Item(blocks) => Some(blocks), _ => None }).collect(),
            }),
            "code" => Block::Paragraph(Inlines::code(source().trim_matches('\n'))),
            "pre" => Block::Code(trim_indent(&source()).trim_matches('\n').into(), Some(Fence::default())),
            "img" => Block::Paragraph(Builder::image_alone(image(e))),
            "table" if self.tables => Block::Table(self.html_table(&e.children, depth)?),
            _ => return None,
        };
        if e.attributes.is_empty() { return Some(block) }
        let align = match e.attribute("align") { Some("left") => Some(Align::Start), Some("center") => Some(Align::Center), Some("right") => Some(Align::End), _ => None };
        Some(Block::Attributed(align, Box::new(block)))
    }

    /// The blocks in an item: its block elements, and a paragraph for all that is between two of them.
    fn item(self, children: &[Node], depth: usize, lists: usize) -> Vec<Block> {
        let mut out = Vec::new();
        let mut from = 0;
        for (i, child) in children.iter().enumerate().filter(|(_, child)| matches!(child, Node::Element(e) if e.is_block())) {
            self.between(&children[from..i], depth, &mut out);
            out.extend(self.block(child, depth + 1, lists));
            from = i + 1;
        }
        self.between(&children[from..], depth, &mut out);
        out
    }

    /// The table of a `table`'s children, if it has a cell and isn't mostly missing ones: the rows of its first `tbody`, with the first as the header.
    fn html_table(self, children: &[Node], depth: usize) -> Option<Table> {
        let body = elements(children, &["tbody"]).next()?;
        let mut rows: Vec<Vec<Inlines>> = elements(&body.children, &["tr"]).map(|row| elements(&row.children, &["td", "th"]).map(|cell| self.inlines(&cell.children, depth)).collect()).collect();
        let columns = rows.iter().map(Vec::len).max().filter(|columns| *columns > 0)?;
        // As with `tables::ADDED_CELLS`, but lower, as this counts for one table and not for the document.
        if rows.iter().map(|row| columns - row.len()).sum::<usize>() > 1 << 14 { return None }
        for row in &mut rows { row.resize_with(columns, Inlines::default) }
        Some(Table { columns: vec![None; columns], rows })
    }

    /// Adds the paragraph of `nodes`, also of only a space, as Jewel does.
    fn between(self, nodes: &[Node], depth: usize, out: &mut Vec<Block>) {
        if nodes.iter().any(|node| !matches!(node, Node::Comment(_))) { out.push(Block::Paragraph(self.inlines(nodes, depth))) }
    }

    /// The inlines of `nodes`. Jewel writes the nodes as HTML again and reads that as Markdown, so `*` counts
    /// in them, and also a tag in character references. It keeps the text of paragraphs and headings.
    fn inlines(self, nodes: &[Node], depth: usize) -> Inlines {
        let mut source = String::new();
        for node in nodes { add_source(node, &mut source) }
        let mut out = Inlines::default();
        for block in self.blocks(source.trim(), depth + 1) {
            if let Block::Paragraph(inlines) | Block::Heading(_, inlines) = block { out.append(inlines) }
        }
        out
    }
}

/// The elements among `nodes` with one of `tags`.
fn elements<'a>(nodes: &'a [Node], tags: &'a [&str]) -> impl Iterator<Item = &'a Element> {
    nodes.iter().filter_map(move |node| match node { Node::Element(e) if tags.contains(&e.tag.as_str()) => Some(e), _ => None })
}

/// Adds what Jewel reads again of a child: a text as it is, and an element as HTML.
fn add_source(node: &Node, out: &mut String) {
    match node { Node::Text(text) => out.push_str(text), Node::Element(_) => node.write(out), Node::Comment(_) => {} }
}

/// The image of an `img`. Its room in the text comes later.
fn image(e: &Element) -> ImageRun {
    let text = |name| e.attribute(name).unwrap_or("").to_owned();
    let size = |name| e.attribute(name).and_then(pixels);
    ImageRun { url: text("src"), alt: text("alt"), title: Some(text("title")).filter(|t| !t.is_empty()), width: size("width"), height: size("height"), ..ImageRun::default() }
}

/// `text` without the first and the last line if they are blank, and without the indent that all the others have.
/// Kotlin's `trimIndent`.
fn trim_indent(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
    let blank = |line: &str| line.trim().is_empty();
    let indent = lines.iter().filter(|line| !blank(line)).map(|line| line.chars().take_while(|c| c.is_whitespace()).count()).min().unwrap_or(0);
    let last = lines.len() - 1;
    let kept = lines.iter().enumerate().filter(|&(i, line)| !((i == 0 || i == last) && blank(line)));
    kept.map(|(_, line)| line.char_indices().nth(indent).map_or("", |(i, _)| &line[i..])).collect::<Vec<_>>().join("\n")
}

/// A tag in a text that Jewel looks at.
enum HtmlTag<'a> { Alone, Opens(&'a str), Closes(&'a str) }

/// The tag that `source` is, if Jewel converts such ones. It looks for lower case names only, and at the
/// letters that a name starts with: `<b1>` opens a `b`, which `</b1>` doesn't close.
fn html_tag(source: &str) -> Option<HtmlTag<'_>> {
    let letters = |text: &'_ str| text.find(|c: char| !c.is_alphabetic()).unwrap_or(text.len());
    let known = |name: &str| ["a", "b", "code", "em", "i", "pre", "strong"].contains(&name);
    if let Some(close) = source.strip_prefix("</") {
        return known(&close[..letters(close)]).then(|| HtmlTag::Closes(close.split('>').next().unwrap_or(close)));
    }
    let open = source.strip_prefix('<')?;
    let name = &open[..letters(open)];
    if known(name) { Some(HtmlTag::Opens(name)) } else { ["br", "img"].contains(&name).then_some(HtmlTag::Alone) }
}

/// The pieces of `events` that are not in another one: an event, or all from a start to its end.
fn pieces(events: &[Event]) -> Vec<Range<usize>> {
    let (mut out, mut open, mut from) = (Vec::new(), 0usize, 0);
    for (i, event) in events.iter().enumerate() {
        match event {
            Event::Start(_) => { if open == 0 { from = i } open += 1 }
            Event::End(_) => { open = open.saturating_sub(1); if open == 0 { out.push(from..i + 1) } }
            _ => if open == 0 { out.push(i..i + 1) },
        }
    }
    out
}

/// The pieces that a tag opens and closes, with the tag's name, which are not in another such pair, and the tags
/// that stand alone. A tag that closes nothing leaves all of them as they are written, as in Jewel.
fn pairs<'a>(events: &'a [Event], pieces: &[Range<usize>]) -> Vec<(usize, usize, &'a str)> {
    let mut out = Vec::new();
    // The tag that is open, its piece, and how many of its name are.
    let mut open: Option<(&str, usize, usize)> = None;
    for (i, piece) in pieces.iter().enumerate() {
        let Event::InlineHtml(source) = &events[piece.start] else { continue };
        match (html_tag(source), &mut open) {
            (Some(HtmlTag::Alone), None) => out.push((i, i, "")),
            (Some(HtmlTag::Opens(name)), None) => open = Some((name, i, 1)),
            (Some(HtmlTag::Opens(name)), Some((outer, _, count))) if name == *outer => *count += 1,
            (Some(HtmlTag::Closes(_)), None) => return Vec::new(),
            (Some(HtmlTag::Closes(name)), Some((outer, from, count))) if name == *outer => {
                *count -= 1;
                if *count == 0 { out.push((*from, i, name)); open = None }
            }
            _ => {}
        }
    }
    out
}

impl Builder<'_> {
    /// Adds `events`, the whole of a block or of an inline that is `depth` others deep, with what their HTML tags
    /// mean. The tags in the deepest ones show as they are written.
    pub fn embedded(&mut self, events: &[Event], depth: usize) {
        if depth >= MAX_DEPTH { return events.iter().for_each(|event| self.read(event.clone())) }
        let pieces = pieces(events);
        let within = |from: usize, to: usize| if from < to { &events[pieces[from].start..pieces[to - 1].end] } else { &[] };
        let mut next = 0;
        for (from, to, name) in pairs(events, &pieces) {
            self.unpaired(events, &pieces[next..from], depth);
            next = to + 1;
            let inside = within(from + 1, to);
            let Event::InlineHtml(source) = &events[pieces[from].start] else { continue };
            let element = || source.strip_prefix('<').and_then(html::read_tag).map(|(e, _)| e).unwrap_or_default();
            match name {
                "" if source.starts_with("<br") => self.read(Event::HardBreak),
                "" => { self.plain(); self.image(image(&element())) }
                "a" => { self.start_link(element().attribute("href").unwrap_or("").into()); self.embedded(inside, depth + 1); self.plain(); self.end_link() }
                "b" | "strong" => { self.read(Event::Start(Tag::Strong)); self.embedded(inside, depth + 1); self.read(Event::End(Tag::Strong.to_end())) }
                "i" | "em" => { self.read(Event::Start(Tag::Emphasis)); self.embedded(inside, depth + 1); self.read(Event::End(Tag::Emphasis.to_end())) }
                // Code keeps its tags. Jewel drops what is Markdown in it, and its line breaks.
                _ => {
                    let code = pieces[from + 1..to].iter().filter_map(|piece| match &events[piece.start] { Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) => Some(&**t), _ => None });
                    let code: String = code.collect();
                    self.plain();
                    self.text(&code, Some(Code::Inline));
                }
            }
        }
        self.unpaired(events, &pieces[next..], depth);
    }

    fn unpaired(&mut self, events: &[Event], pieces: &[Range<usize>], depth: usize) {
        for piece in pieces {
            self.read(events[piece.start].clone());
            if piece.len() > 1 {
                self.embedded(&events[piece.start + 1..piece.end - 1], depth + 1);
                self.read(events[piece.end - 1].clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MarkdownDocument, MarkdownExtension, parse::Run};
    use super::*;

    /// What Jewel makes of pieces of Markdown with HTML: `./gradlew dumpMarkdownHtml` in jewel-oracle.
    const BLOCKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/jewel_markdown_html/blocks.json");

    /// What Jewel makes of the sources in its own parser tests, the CommonMark specification's examples among them:
    /// `./gradlew dumpMarkdownSpec` in jewel-oracle.
    const SPEC_BLOCKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/jewel_markdown_spec/blocks.json");

    /// The text in pieces of one style each: `{e:…}` for emphasis, `b` for strong, `c` for code, `h` for a tag,
    /// the destination of a link in `<>`, and `{i:source|alt|title|width|height}` for an image.
    fn inlines(i: &Inlines) -> String {
        let style = |at: usize| {
            let on = |f: fn(&Run) -> bool| i.runs.iter().any(|r| r.range.contains(&at) && f(r));
            let mut style = String::new();
            if on(|r| r.strong) { style.push('b') }
            if on(|r| r.code == Some(Code::Inline)) { style.push('c') }
            if on(|r| r.emphasis) { style.push('e') }
            if on(|r| r.code == Some(Code::Html)) { style.push('h') }
            if let Some(link) = i.links.iter().find(|l| l.range.contains(&at)) { style += &format!("<{}>", link.url) }
            style
        };
        let mut pieces: Vec<(String, String)> = Vec::new();
        for (at, c) in i.text.char_indices() {
            if let Some(image) = i.images.iter().find(|image| image.range.contains(&at)) {
                let or = |v: Option<String>| v.unwrap_or("-".into());
                let size = |v: Option<u32>| or(v.map(|v| v.to_string()));
                if at == image.range.start { pieces.push((style(at) + "i", format!("{}|{}|{}|{}|{}", image.url, image.alt, or(image.title.clone()), size(image.width), size(image.height)))) }
                continue;
            }
            let style = style(at);
            match pieces.last_mut() { Some((last, text)) if *last == style && !last.ends_with('i') => text.push(c), _ => pieces.push((style, c.into())) }
        }
        pieces.into_iter().map(|(style, text)| if style.is_empty() { text } else { format!("{{{style}:{text}}}") }).collect()
    }

    /// The blocks in the form of the dump, in items `level` deep.
    fn outline(blocks: &[impl std::borrow::Borrow<Block>], level: usize) -> String {
        blocks.iter().map(|b| match b.borrow() {
            Block::Paragraph(i) => format!("p'{}'", inlines(i)),
            Block::Heading(n, i) => format!("h{n}'{}'", inlines(i)),
            Block::Quote(b) => format!(">({})", outline(b, level)),
            Block::List(l) => {
                let level = if l.outermost { 0 } else { level };
                let marker = match l.marker { Marker::Bullet => "-".into(), Marker::Number { start, delimiter } => format!("{start}{delimiter}") };
                format!("{marker}{}[{}]", if l.tight { "" } else { "~" }, l.items.iter().map(|i| format!("{level}({})", outline(i, level + 1))).collect::<String>())
            }
            Block::Code(code, fence) => {
                let language = fence.as_ref().filter(|f| !f.language.is_empty()).map_or(String::new(), |f| format!("<{}>", f.language));
                format!("c{language}'{code}'")
            }
            Block::Rule => "---".into(),
            Block::Attributed(align, b) => {
                let align = match align { Some(Align::Start) => "left", Some(Align::Center) => "center", Some(_) => "right", None => "" };
                format!("@{align}({})", outline(std::slice::from_ref(b), level))
            }
            Block::Item(b) => format!("item({})", outline(b, level)),
            Block::Alert(alert, b) => format!("{}({})", alert.title(), outline(b, level)),
            Block::FrontMatter(rows) => format!("{rows:?}"),
            Block::Table(table) => format!("T({})", table.rows.iter().map(|row| row.iter().map(inlines).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join("/")),
        }).collect::<Vec<_>>().join(" ")
    }

    /// Compares the blocks of each source in a dump with Jewel's.
    fn assert_as_jewel(dump: &str, extensions: &[MarkdownExtension]) {
        let cases: Vec<(String, String)> = serde_json::from_str(&std::fs::read_to_string(dump).unwrap()).unwrap();
        assert!(cases.len() > 100);
        let wrong: Vec<String> = cases.iter().filter_map(|(source, expected)| {
            let got = outline(&MarkdownDocument::parse_with(source, extensions).blocks[..], 0);
            (got != *expected).then(|| format!("{source:?}\n  Jewel: {expected:?}\n  Ruwel: {got:?}"))
        }).collect();
        assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), cases.len(), wrong[..wrong.len().min(20)].join("\n"));
    }

    /// As Jewel's `GitHubTableHtmlElementConverter` reads them, which leaves out the rows of a `<thead>`.
    #[test]
    fn an_html_table_is_a_table_with_that_extension() {
        for (source, blocks) in [
            ("<table><tr><td>a</td><td>*b*</td></tr><tr><td>c</td></tr></table>", "T(a|{e:b}/c|)"),
            ("<table>\n<tbody>\n<tr><th>a</th><th align=\"right\">b</th></tr>\n<tr><td> c <b>d</b></td><td></td><td>x</td></tr>\n</tbody>\n</table>", "T(a|b|/c {b:d}||x)"),
            ("<table><thead><tr><th>h</th></tr></thead><tbody><tr><td>a</td></tr></tbody></table>", "T(a)"),
            ("<table align=\"center\"><tr><td><p>a</p><p>b</p></td></tr></table>", "@center(T(ab))"),
            ("<table></table>\n\n<table><tr></tr></table>", ""),
            ("<ul><li><table><tr><td>b</td></tr></table></li></ul>", "-[0(T(b))]"),
            ("| <b>a</b> | <br> |\n|-|-|\n| <i>x | y</i> |", "T({b:a}|\n/{h:<i>}x|y{h:</i>})"),
        ] {
            assert_eq!(outline(&MarkdownDocument::parse_with(source, &[MarkdownExtension::Html, MarkdownExtension::Tables]).blocks[..], 0), blocks, "{source}");
        }
        assert_eq!(MarkdownDocument::parse_with("<table><tr><td>a</td></tr></table>", &[MarkdownExtension::Html]).blocks.len(), 0);
        // Its rows are filled up, so a few bytes could ask for all of the memory.
        let huge = format!("<table><tr>{}</tr>{}</table>", "<td>a</td>".repeat(1_000), "<tr><td>b</td></tr>".repeat(1_000));
        assert_eq!(MarkdownDocument::parse_with(&huge, &[MarkdownExtension::Html, MarkdownExtension::Tables]).blocks.len(), 0);
    }

    #[test]
    fn html_is_read_as_jewel_reads_it() { assert_as_jewel(BLOCKS, &[MarkdownExtension::Html]) }

    #[test]
    fn the_sources_of_jewels_parser_tests_are_read_as_jewel_reads_them() { assert_as_jewel(SPEC_BLOCKS, &[]) }

    #[test]
    fn thousands_of_tags_in_each_other_are_read() {
        let n = 5000;
        for source in [format!("a {}x{}", "<b>".repeat(n), "</b>".repeat(n)), "<ul><li>".repeat(n), format!("<p>{}x", "<b><i>".repeat(n))] {
            assert_eq!(MarkdownDocument::parse_with(&source, &[MarkdownExtension::Html]).blocks.len(), 1);
        }
    }
}
