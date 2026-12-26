//! YAML front matter, as Jewel's `FrontMatterBlockParser` reads it: a small part of YAML, for keys with a text or a
//! list of texts.
use super::parse::{Block, Inlines, List, Marker, is_space};

/// The keys and the values of the front matter that `source` starts with, if it has any, and what comes after it.
///
/// Without a `---` that closes it there is none, but as in Jewel the lines that were read for it are gone.
pub(super) fn take_out(source: &str) -> (Vec<[Block; 2]>, &str) {
    let mut lines = Lines(source);
    let opens = loop {
        match lines.next() {
            Some(line) if line.trim_matches(is_space).is_empty() => {}
            Some(line) => break line.trim_end_matches(is_blank) == "---",
            None => break false,
        }
    };
    if !opens { return (Vec::new(), source) }
    let mut reader = Reader::default();
    loop {
        let rest = lines.0;
        let Some(line) = lines.next() else { return (Vec::new(), "") };
        if line.trim_end_matches(is_blank) == "---" {
            reader.close();
            return (reader.rows, lines.0);
        }
        if !reader.line(line) { return (Vec::new(), rest) }
    }
}

/// Kotlin's `isWhitespace`.
pub(super) fn is_blank(c: char) -> bool { (c.is_whitespace() && c != '\u{85}') || ('\u{1c}'..='\u{1f}').contains(&c) }

/// What is left of a source, which it gives line by line, without their ends.
struct Lines<'a>(&'a str);

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if self.0.is_empty() { return None }
        let end = self.0.find(['\n', '\r']).unwrap_or(self.0.len());
        let (line, rest) = self.0.split_at(end);
        self.0 = rest.strip_prefix("\r\n").or(rest.strip_prefix(['\n', '\r'])).unwrap_or(rest);
        Some(line)
    }
}

/// What the lines after a key add to: its values, or the lines of its text, which start after `indent` characters once
/// the first of them is known, and after `least` or more.
enum Value { Texts { texts: Vec<String>, list: bool }, Lines { folded: bool, end: Option<char>, least: usize, indent: Option<usize>, lines: Vec<String> } }

#[derive(Default)]
struct Reader { rows: Vec<[Block; 2]>, open: Option<(String, Value)> }

impl Reader {
    /// Whether `line` is one of front matter.
    fn line(&mut self, line: &str) -> bool {
        let width = line.chars().take_while(|c| is_blank(*c)).count();
        let trimmed = line.trim_matches(is_blank);
        if let Some((_, Value::Lines { least, indent, lines, .. })) = &mut self.open {
            if trimmed.is_empty() { lines.push(String::new()); return true }
            if width >= indent.unwrap_or(*least) {
                let indent = *indent.get_or_insert(width);
                lines.push(line.chars().skip(indent).collect());
                return true;
            }
            self.close();
        }
        if trimmed.is_empty() || trimmed.starts_with('#') { return true }
        let is_ascii_blank = |c: char| c.is_ascii_whitespace() || c == '\u{b}';
        if let Some(item) = line.trim_start_matches(is_ascii_blank).strip_prefix('-').filter(|item| item.starts_with(is_ascii_blank) && trimmed.len() > 1) {
            let Some((_, Value::Texts { texts, list })) = &mut self.open else { return false };
            texts.push(unquoted(item));
            *list = true;
            return true;
        }
        let Some((key, value)) = trimmed.split_once(':') else { return false };
        let (key, value) = (key.trim_matches(is_blank), value.trim_matches(is_blank));
        if key.is_empty() || key.starts_with('-') { return false }
        self.close();
        let mut mark = value.chars();
        let value = match (mark.next(), mark.next(), mark.next()) {
            (None, ..) => Value::Texts { texts: Vec::new(), list: false },
            (Some(first @ ('|' | '>')), end @ (None | Some('+' | '-')), None) => Value::Lines { folded: first == '>', end, least: width + 1, indent: None, lines: Vec::new() },
            _ => match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')).map(|v| v.trim_matches(is_blank)) {
                Some("") => Value::Texts { texts: Vec::new(), list: true },
                Some(items) => Value::Texts { texts: between_commas(items), list: true },
                None => Value::Texts { texts: vec![unquoted(value)], list: false },
            },
        };
        self.open = Some((key.to_owned(), value));
        true
    }

    /// Adds the row of the key that is open.
    fn close(&mut self) {
        let Some((key, value)) = self.open.take() else { return };
        let paragraph = |text: String| Block::Paragraph(Inlines { text, ..Default::default() });
        let value = match value {
            Value::Texts { texts, list: true } => Block::List(List { marker: Marker::Bullet, tight: true, outermost: true, items: texts.into_iter().map(|text| vec![paragraph(text)]).collect() }),
            Value::Texts { texts, list: false } => paragraph(texts.into_iter().next().unwrap_or_default()),
            Value::Lines { folded, end, mut lines, .. } => {
                let all = lines.len();
                while lines.last().is_some_and(String::is_empty) { lines.pop(); }
                let mut text = if folded { fold(&lines) } else { lines.join("\n") };
                if !lines.is_empty() {
                    match end { Some('-') => {} Some(_) => text += &"\n".repeat(all - lines.len() + 1), None => text.push('\n') }
                }
                paragraph(text)
            }
        };
        self.rows.push([paragraph(key), value]);
    }
}

/// `lines` as one, with an empty line in place of the empty ones between two.
fn fold(lines: &[String]) -> String {
    let mut out = String::new();
    for (n, line) in lines.iter().enumerate() {
        let after_text = n > 0 && !lines[n - 1].is_empty();
        match line.as_str() {
            "" if n == 0 || after_text => out += "\n\n",
            "" => {}
            line => {
                if after_text { out.push(' ') }
                out += line;
            }
        }
    }
    out
}

/// A value without the quotes around it.
pub(super) fn unquoted(value: &str) -> String {
    let value = value.trim_matches(is_blank);
    ['\'', '"'].into_iter().find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote)).unwrap_or(value).to_owned()
}

/// The texts between the commas of `items` that are in no quotes.
fn between_commas(items: &str) -> Vec<String> {
    let mut quote = None;
    items.split(|c| {
        match quote {
            Some(open) => if c == open { quote = None },
            None if c == '"' || c == '\'' => quote = Some(c),
            None => return c == ',',
        }
        false
    }).map(unquoted).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{MarkdownDocument, MarkdownExtension};
    use super::*;

    /// The blocks of `source`, with a front matter's texts in `<>`.
    fn outline(source: &str) -> String {
        let text = |block: &Block| match block { Block::Paragraph(i) => format!("<{}>", i.text.replace('\n', "\\n")), other => panic!("{other:?}") };
        MarkdownDocument::parse_with(source, &[MarkdownExtension::FrontMatter]).blocks.iter().map(|block| match &**block {
            Block::FrontMatter(rows) => format!("F({})", rows.iter().map(|[key, value]| match value {
                Block::List(list) => format!("{}=[{}]", text(key), list.items.iter().map(|item| text(&item[0])).collect::<Vec<_>>().join(",")),
                value => format!("{}={}", text(key), text(value)),
            }).collect::<Vec<_>>().join("|")),
            Block::Rule => "rule".into(),
            Block::Heading(..) => "Heading".into(),
            Block::List(_) => "UnorderedList".into(),
            block => format!("p:{}", text(block)),
        }).collect::<Vec<_>>().join(" ")
    }

    /// The expected ones are what Jewel's `FrontMatterProcessorExtension` makes of them.
    #[test]
    fn front_matter_is_read_as_jewel_reads_it() {
        for (source, blocks) in [
            ("\n\n---  \ntitle: a: b\n---\t\nc", "F(<title>=<a: b>) p:<c>"),
            // Only at the start, and with a line that closes it. Else the lines before the first one that can't be in it are gone.
            ("a\n\n---\nb: c\n---", "p:<a> rule Heading"),
            ("---\nNote: b\n\nc", "p:<c>"),
            ("---\na: b\n ---\n---", "rule rule"),
            ("---\na: b", ""),
            ("---\n---\na", "p:<a>"),
            // Lists, quotes and comments.
            ("---\na:\n - b\n -  'c'\n# d\ne: [f, \"g, h\", ]\ni: []\n---", "F(<a>=[<b>,<c>]|<e>=[<f>,<g, h>,<>]|<i>=[])"),
            ("---\na: \"b\n- c\nd:\ne: '# f' # g\n---", "F(<a>=[<\"b>,<c>]|<d>=<>|<e>=<'# f' # g>)"),
            ("---\n- a\n---", "UnorderedList rule"),
            // Texts of more than a line.
            ("---\na: |\n\n  b\n    c\n\n  d\n\n---", "F(<a>=<\\nb\\n  c\\n\\nd\\n>)"),
            ("---\na: >+\n  b\n  c\n\n\n  d\n\n---", "F(<a>=<b c\\n\\nd\\n\\n>)"),
            ("---\na: >-\n  b\nc: |\nd: |-\n\n---", "F(<a>=<b>|<c>=<>|<d>=<>)"),
        ] {
            assert_eq!(outline(source), blocks, "{source}");
        }
        assert_eq!(MarkdownDocument::parse("---\na: b\n---").blocks.len(), 2);
    }
}
