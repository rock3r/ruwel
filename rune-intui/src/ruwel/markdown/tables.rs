//! GitHub's tables, as commonmark-java's `TablesExtension` finds them, which Jewel uses. pulldown-cmark's own differ:
//! there a list's item, a quote or a heading ends a table also when its line has a `|`, and the line under the header
//! needs as many cells as that. So tables are found here, and taken out of the source before it is read.
use super::parse::{MAX_DEPTH, is_space};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use rune::Align;
use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

/// A table's columns, by how the line under the header places them, and the sources of the cells in its rows. The first
/// row is the header, and all have as many cells.
#[derive(Debug, PartialEq)]
pub(super) struct TableSource { pub columns: Vec<Option<Align>>, pub rows: Vec<Vec<String>> }

/// How many empty cells a document's rows can get to be as long as their headers: without a limit a few bytes could ask
/// for all of the memory. pulldown-cmark has the same one, and Jewel none.
const ADDED_CELLS: usize = 1 << 18;

/// `source` with a paragraph of one letter in place of each table, and the tables by where those are. What is after a
/// table is read as after a blank line, which it needs not have.
pub(super) fn take_out(source: &str, options: Options) -> (Cow<'_, str>, HashMap<usize, TableSource>) {
    let (mut source, mut tables, mut spare) = (Cow::Borrowed(source), HashMap::new(), ADDED_CELLS);
    // Without a table, what is after it can be read in another way. Each time around finds the next ones, and a source
    // made to have many such tables doesn't take forever.
    const TIMES: usize = 8;
    for time in 1..=TIMES {
        if !source.contains('|') { break }
        let (found, again) = find(&source, options, time == TIMES, &mut spare);
        for Found { at, lines, table, .. } in found {
            for (line, prefix) in lines { source.to_mut().replace_range(line.clone(), &format!("{prefix:0$}", line.len())) }
            source.to_mut().replace_range(at..at + 1, "x");
            tables.insert(at, table);
        }
        if !again { break }
    }
    (source, tables)
}

/// A table, where its header starts and its last line ends, and the parts of its lines that are its own, with what
/// keeps its containers open there.
struct Found { at: usize, end: usize, lines: Vec<(Range<usize>, String)>, table: TableSource }

/// What holds a block: a quote, or an item and where that is.
#[derive(Clone, Copy)]
enum Container { Quote, Item(usize) }

/// The tables of `source`, and whether there can be more without them. It stops at the first one with a line that is
/// another block for pulldown-cmark, if not `all` are wanted, as that block can go on after the table.
fn find(source: &str, options: Options, all: bool, spare: &mut usize) -> (Vec<Found>, bool) {
    let (mut found, mut again) = (Vec::<Found>::new(), false);
    let mut containers: Vec<Container> = Vec::new();
    // Whether a block that holds no others is open, where the last table ends, and whether the open block has it.
    let (mut open, mut end, mut in_table, mut in_heading) = (false, 0, false, false);
    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        let was_open = open;
        let is_block = starts(&event);
        match event {
            Event::Start(Tag::BlockQuote(_)) => containers.push(Container::Quote),
            Event::Start(Tag::Item) => containers.push(Container::Item(range.start)),
            Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => { containers.pop(); }
            _ => {}
        }
        // One with a line under it, which can be the end of a table's text.
        let underlined = matches!(event, Event::Start(Tag::Heading { .. })) && !source[range.start..].trim_start().starts_with('#');
        if is_block || matches!(event, Event::Start(Tag::Paragraph)) { in_heading = underlined }
        open = match event {
            Event::Start(Tag::Paragraph | Tag::Item) => false,
            Event::Start(Tag::Heading { .. }) if underlined => false,
            Event::Start(Tag::Heading { .. } | Tag::CodeBlock(_) | Tag::HtmlBlock) => true,
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::HtmlBlock | TagEnd::List(_) | TagEnd::BlockQuote(_) | TagEnd::Item) => false,
            // Text in a tight item comes without a paragraph.
            _ => !is_block,
        };
        if range.start < end {
            again |= is_block;
            if is_block && !all { break }
            continue;
        }
        // The text of the table's last line goes on.
        again |= std::mem::take(&mut in_table) && was_open && open && !is_block;
        if was_open || !open || is_block || containers.len() > MAX_DEPTH { continue }
        let Some(table) = table(source, range.start, &containers, spare) else { continue };
        end = table.end;
        in_table = true;
        again |= in_heading;
        found.push(table);
        // The heading's line can start an item, and what is in that is still read as after it.
        if in_heading && !all { break }
    }
    (found, again)
}

/// The table whose header is the line at `start`, where a paragraph starts in `containers`.
fn table(source: &str, start: usize, containers: &[Container], spare: &mut usize) -> Option<Found> {
    let (header, next) = line_at(source, start);
    if next == source.len() { return None }
    if !source[header.clone()].contains('|') || !source[line_at(source, next).0].contains('-') { return None }
    let prefixes = prefixes(source, containers);
    let (at, ..) = within(source, header.clone(), &prefixes);
    let at = header.end - source[at..header.end].trim_start_matches(is_space).len();
    let cells = split(&source[at..header.end]);
    let (under, mut next) = line_at(source, next);
    let (from, inside, _) = within(source, under.clone(), &prefixes);
    if inside < prefixes.len() { return None }
    let mut columns = columns(&source[from..under.end])?;
    if columns.len() < cells.len() { return None }
    columns.truncate(cells.len());
    let (mut lines, mut rows) = (vec![(at..header.end, String::new()), (from..under.end, String::new())], vec![cells]);
    let mut end = under.end;
    while next < source.len() {
        let (line, after) = line_at(source, next);
        let (from, inside, indent) = within(source, line.clone(), &prefixes);
        let text = &source[from..line.end];
        let ends = if inside == prefixes.len() && text.contains('|') { text.trim_matches(is_space) == "|" } else { indent > 3 || starts_block(text.trim_start_matches([' ', '\t'])) };
        if ends { break }
        let mut cells = split(text);
        let Some(left) = spare.checked_sub(columns.len().saturating_sub(cells.len())) else { break };
        *spare = left;
        cells.resize(columns.len(), String::new());
        rows.push(cells);
        // A row need not have the start of its quote, but a blank line in its place does.
        let prefix: String = prefixes[inside..].iter().map(|prefix| match prefix { Prefix::Quote => ">".into(), Prefix::Item { width, .. } => " ".repeat(*width) }).collect();
        let prefix = prefix.trim_end();
        lines.push((from..line.end, if prefix.len() <= line.end - from { prefix.to_owned() } else { String::new() }));
        (end, next) = (line.end, after);
    }
    Some(Found { at, end, lines, table: TableSource { columns, rows } })
}

/// The line that `at` is in, without its end, and where the next one starts.
fn line_at(source: &str, at: usize) -> (Range<usize>, usize) {
    let start = source[..at].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let end = source[at..].find(['\n', '\r']).map_or(source.len(), |i| at + i);
    (start..end, end + if source[end..].starts_with("\r\n") { 2 } else { usize::from(end < source.len()) })
}

/// What the lines in a container start with: a quote's `>`, or as many columns as an item's marker and the spaces around
/// it take. The marker itself is at `start`.
#[derive(Clone, Copy)]
enum Prefix { Quote, Item { start: usize, width: usize } }

fn prefixes(source: &str, containers: &[Container]) -> Vec<Prefix> {
    let mut prefixes = Vec::new();
    for container in containers {
        prefixes.push(match *container {
            Container::Quote => Prefix::Quote,
            Container::Item(start) => {
                let line = Line::new(source, line_at(source, start).0);
                let from = line.after(&prefixes).0;
                let number = |at: &usize| line.columns.get(*at).is_some_and(|(_, c)| c.is_ascii_digit());
                let marker = from + line.spaces(from);
                let marker = marker + (marker..).take_while(number).count() + 1;
                let spaces = line.spaces(marker);
                let blank = marker + spaces == line.columns.len();
                Prefix::Item { start, width: marker - from + if blank || spaces > 4 { 1 } else { spaces } }
            }
        });
    }
    prefixes
}

/// Where the text of `line` starts after `prefixes`, and how many of them it has. Those after a missing one don't count.
/// The last number is how many columns the text is indented by.
fn within(source: &str, line: Range<usize>, prefixes: &[Prefix]) -> (usize, usize, usize) {
    let end = line.end;
    let line = Line::new(source, line);
    let (column, inside) = line.after(prefixes);
    (line.columns.get(column).map_or(end, |column| column.0), inside, line.spaces(column))
}

/// The byte and the character in each column of a line, with a tab as the spaces up to the next multiple of four.
struct Line { range: Range<usize>, columns: Vec<(usize, char)> }

impl Line {
    fn new(source: &str, range: Range<usize>) -> Line {
        let mut columns: Vec<(usize, char)> = Vec::new();
        for (i, c) in source[range.clone()].char_indices() {
            let (c, filled) = if c == '\t' { (' ', 4 - columns.len() % 4) } else { (c, 1) };
            columns.extend(std::iter::repeat_n((range.start + i, c), filled));
        }
        Line { range, columns }
    }

    fn spaces(&self, from: usize) -> usize { self.columns.iter().skip(from).take_while(|(_, c)| *c == ' ').count() }

    /// The column after `prefixes`, as [`within`] gives it.
    fn after(&self, prefixes: &[Prefix]) -> (usize, usize) {
        let mut column = 0;
        for (n, prefix) in prefixes.iter().enumerate() {
            let indent = self.spaces(column);
            match *prefix {
                Prefix::Quote if indent < 4 && self.columns.get(column + indent).is_some_and(|(_, c)| *c == '>') => {
                    column += indent + 1;
                    column += self.spaces(column).min(1);
                }
                Prefix::Item { start, width } if indent >= width || self.range.contains(&start) => column += width,
                _ => return (column, n),
            }
        }
        (column, prefixes.len())
    }
}

/// Whether a line after a table, without its indent, is blank or another block, and no row without a `|`.
fn starts_block(text: &str) -> bool {
    if text.trim_matches(is_space).is_empty() { return true }
    match Parser::new(text).next() {
        // An HTML element that can't be right after a text can't be here either.
        Some(Event::Start(Tag::HtmlBlock)) => Parser::new(&format!("x\n{text}")).any(|event| starts(&event)),
        event => event.is_some_and(|event| starts(&event)),
    }
}

/// Whether a block other than a paragraph starts with `event`.
fn starts(event: &Event) -> bool {
    matches!(event, Event::Start(Tag::Heading { .. } | Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::CodeBlock(_) | Tag::HtmlBlock) | Event::Rule)
}

/// How the line under a header places the columns, if it is one.
fn columns(line: &str) -> Option<Vec<Option<Align>>> {
    let (mut columns, mut pipes, mut any) = (Vec::new(), 0, false);
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        match c {
            '|' => {
                pipes += 1;
                if pipes > 1 { return None }
                (any, rest) = (true, &rest[1..]);
            }
            ' ' | '\t' => rest = &rest[1..],
            '-' | ':' => {
                // Between two there is a `|`.
                if pipes == 0 && !columns.is_empty() { return None }
                let left = rest.strip_prefix(':');
                let dashes = left.unwrap_or(rest);
                let after = dashes.trim_start_matches('-');
                if after.len() == dashes.len() { return None }
                let right = after.strip_prefix(':');
                columns.push(match (left, right) { (Some(_), Some(_)) => Some(Align::Center), (Some(_), None) => Some(Align::Start), (None, Some(_)) => Some(Align::End), _ => None });
                (rest, pipes) = (right.unwrap_or(after), 0);
            }
            _ => return None,
        }
    }
    any.then_some(columns)
}

/// The sources of the cells of a row. A `|` after a backslash is in its cell, without that backslash.
fn split(line: &str) -> Vec<String> {
    let line = line.trim_start_matches([' ', '\t']);
    let line = line.strip_prefix('|').map_or(line, |line| line.trim_end_matches([' ', '\t']));
    let (mut cells, mut cell) = (Vec::new(), String::new());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.next_if_eq(&'|').is_some() => cell.push('|'),
            '|' => cells.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() { cells.push(cell) }
    for cell in &mut cells { *cell = cell.trim_matches([' ', '\t']).to_owned() }
    cells
}
