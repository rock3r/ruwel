//! A piece of HTML to a tree, for the HTML in a Markdown document: the part of the HTML standard's
//! parser that such HTML needs, as jsoup, which Jewel uses, applies it to a fragment in a paragraph.
//!
//! What may not be in a table stays there, where jsoup puts it before the table: nothing draws it.
//!
//! Which elements are blocks, and how many formatting elements open again, is from [jsoup](https://jsoup.org) 1.21.2.
//! It is under the MIT License:
//!
//! Copyright (c) 2009-2025 Jonathan Hedley <https://jsoup.org/>
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
use pulldown_cmark::{Event, Parser};

/// A node of the tree. An attribute without `=` has no value.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node { Text(String), Comment(String), Element(Element) }

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Element { pub tag: String, pub attributes: Vec<(String, Option<String>)>, pub children: Vec<Node> }

impl Element {
    /// The value of the attribute `name`, which is empty without `=`.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(n, _)| n == name).map(|(_, value)| value.as_deref().unwrap_or(""))
    }

    /// Whether jsoup says that it is a block. Not what a browser does: an image is not one, and a button is.
    pub fn is_block(&self) -> bool { BLOCKS.contains(&self.tag.as_str()) }
}

impl Node {
    /// The node as HTML, with its attributes and the special characters of its text as jsoup writes them.
    pub fn write(&self, out: &mut String) {
        match self {
            Node::Text(text) => escape(text, false, out),
            Node::Comment(text) => out.extend(["<!--", text, "-->"]),
            Node::Element(e) => {
                out.extend(["<", &e.tag]);
                for (name, value) in &e.attributes {
                    out.extend([" ", name]);
                    if let Some(value) = value { out.push_str("=\""); escape(value, true, out); out.push('"') }
                }
                out.push('>');
                if VOID.contains(&e.tag.as_str()) { return }
                for child in &e.children {
                    match child { Node::Text(text) if RAW.contains(&e.tag.as_str()) => out.push_str(text), child => child.write(out) }
                }
                out.extend(["</", &e.tag, ">"]);
            }
        }
    }
}

fn escape(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{A0}' => out.push_str("&nbsp;"),
            '"' if attribute => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

const BLOCKS: &[&str] = &["address", "applet", "article", "aside", "audio", "blockquote", "body", "br", "button", "canvas", "caption", "center", "col", "colgroup", "dd", "del",
    "details", "dir", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup",
    "hr", "html", "ins", "li", "link", "main", "marquee", "menu", "meta", "nav", "noframes", "noscript", "ol", "p", "plaintext", "pre", "script", "section", "style", "table",
    "tbody", "td", "template", "tfoot", "th", "thead", "title", "tr", "ul", "video"];
const VOID: &[&str] = &["area", "base", "basefont", "bgsound", "br", "col", "command", "embed", "frame", "hr", "img", "input", "keygen", "link", "meta", "param", "source", "track", "wbr"];
/// The elements whose text is not HTML, and is written as it is.
const RAW: &[&str] = &["iframe", "noembed", "noframes", "script", "style", "xmp"];
/// The elements whose start ends an open paragraph.
const ENDS_PARAGRAPH: &[&str] = &["address", "article", "aside", "blockquote", "center", "details", "dir", "div", "dl", "fieldset", "figcaption", "figure", "footer", "form", "header",
    "hgroup", "hr", "main", "menu", "nav", "ol", "p", "section", "summary", "table", "ul", "xmp"];
/// The elements that are open again after one around them ended.
const FORMATTING: &[&str] = &["a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u"];
const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];
const IN_TABLE: &[&str] = &["caption", "col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr"];
/// The elements of a table with content. Formatting in one stays in it, and formatting around it stays out.
const CELLS: &[&str] = &["caption", "td", "th"];
/// The elements that end by themselves when the one around them does.
const IMPLIED: &[&str] = &["dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc"];
/// The elements that an end tag in them doesn't look past.
const SCOPE: &[&str] = &["applet", "caption", "html", "marquee", "object", "table", "td", "template", "th"];
/// The standard's "special" elements.
const SPECIAL: &[&str] = &["address", "applet", "area", "article", "aside", "base", "basefont", "bgsound", "blockquote", "body", "br", "button", "caption", "center", "col", "colgroup",
    "dd", "details", "dir", "div", "dl", "dt", "embed", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head",
    "header", "hgroup", "hr", "html", "iframe", "img", "input", "li", "link", "listing", "main", "marquee", "menu", "meta", "nav", "noembed", "noframes", "noscript", "object", "ol",
    "p", "param", "plaintext", "pre", "script", "section", "select", "style", "summary", "table", "tbody", "td", "template", "textarea", "tfoot", "th", "thead", "title", "tr",
    "track", "ul", "wbr", "xmp"];

/// How deep elements nest. What is in a deeper one is put next to it.
const MAX_OPEN: usize = 64;
/// How many formatting elements open again. jsoup's number.
const MAX_REOPENED: usize = 12;

/// The nodes of `source`, a fragment in a paragraph.
pub(super) fn parse(source: &str) -> Vec<Node> {
    let mut tree = Tree::new();
    let mut rest = source;
    while !rest.is_empty() { rest = tree.token(rest) }
    // The paragraph around the fragment ends at the first block, and what follows is after it.
    let mut nodes = tree.children(PARAGRAPH);
    nodes.extend(tree.children(ROOT));
    nodes
}

const ROOT: usize = 0;
const PARAGRAPH: usize = 1;

/// The tree being built. Nodes are numbers, as elements that overlap move while it grows. `in_text` is whether
/// the last thing read was text: jsoup starts a new one after each tag, also one that it ignores.
struct Tree { nodes: Vec<Node>, children: Vec<Vec<usize>>, parents: Vec<Option<usize>>, open: Vec<usize>, formatting: Vec<usize>, in_text: bool }

impl Tree {
    fn new() -> Tree {
        let mut tree = Tree { nodes: Vec::new(), children: Vec::new(), parents: Vec::new(), open: vec![ROOT, PARAGRAPH], formatting: Vec::new(), in_text: false };
        for tag in ["html", "p"] { tree.node(Node::Element(Element { tag: tag.into(), ..Element::default() })); }
        tree
    }

    /// The nodes in the node `n`.
    fn children(&self, n: usize) -> Vec<Node> {
        self.children[n].iter().map(|&child| match &self.nodes[child] {
            Node::Element(e) => Node::Element(Element { children: self.children(child), ..e.clone() }),
            node => node.clone(),
        }).collect()
    }

    fn node(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.children.push(Vec::new());
        self.parents.push(None);
        self.nodes.len() - 1
    }

    fn tag(&self, n: usize) -> &str { match &self.nodes[n] { Node::Element(e) => &e.tag, _ => "" } }

    fn current(&self) -> usize { self.open[self.open.len() - 1] }

    /// Puts the node `n` at the end of `parent`, and takes it from where it was.
    fn put(&mut self, n: usize, parent: usize) {
        if let Some(old) = self.parents[n] { self.children[old].retain(|&child| child != n) }
        self.children[parent].push(n);
        self.parents[n] = Some(parent);
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() { return }
        if self.select().is_none() { self.reopen() }
        let parent = self.current();
        let joins = std::mem::replace(&mut self.in_text, true);
        if joins && let Some(&last) = self.children[parent].last() && let Node::Text(before) = &mut self.nodes[last] { return before.push_str(text) }
        let n = self.node(Node::Text(text.into()));
        self.put(n, parent);
    }

    /// Reads the text, the tag or the comment that `rest` starts with, and returns what follows.
    fn token<'a>(&mut self, rest: &'a str) -> &'a str {
        let Some(tag) = rest.strip_prefix('<') else {
            let end = rest.find('<').unwrap_or(rest.len());
            self.text(&decode(&rest[..end], false));
            return &rest[end..];
        };
        if tag.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) { self.in_text = false }
        if tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let Some((element, after)) = read_tag(tag) else { return "" };
            return self.start(element, after);
        }
        if let Some(end) = tag.strip_prefix('/') && end.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let Some((element, after)) = read_tag(end) else { return "" };
            self.end(&element.tag);
            return after;
        }
        if let Some(text) = tag.strip_prefix("![CDATA[") {
            let (text, after) = text.split_once("]]>").unwrap_or((text, ""));
            self.text(text);
            self.in_text = false;
            return after;
        }
        let (comment, after) = if let Some(comment) = tag.strip_prefix("!--") {
            // `<!-->` is a comment without a text.
            if let Some(after) = comment.strip_prefix('>').or_else(|| comment.strip_prefix("->")) { ("", after) } else {
                let ends = ["-->", "--!>"].into_iter().filter_map(|end| comment.split_once(end));
                ends.min_by_key(|(text, _)| text.len()).unwrap_or((comment, ""))
            }
        } else if tag.starts_with(['!', '?', '/']) {
            let (comment, after) = tag.split_once('>').unwrap_or((tag, ""));
            if comment == "/" || comment.get(..8).is_some_and(|c| c.eq_ignore_ascii_case("!doctype")) { return after }
            (comment.strip_prefix(['!', '/']).unwrap_or(comment), after)
        } else {
            self.text("<");
            return tag;
        };
        let n = self.node(Node::Comment(comment.into()));
        self.put(n, self.current());
        after
    }

    /// Opens `element` and returns what follows its text, when that isn't HTML, or else `after`.
    fn start<'a>(&mut self, mut element: Element, after: &'a str) -> &'a str {
        if element.tag == "image" { element.tag = "img".into() }
        let tag = element.tag.clone();
        let tag = tag.as_str();
        if self.select().is_some() && !self.start_in_select(tag) { return after }
        if IN_TABLE.contains(&tag) {
            let Some(table) = self.table() else { return after };
            self.start_in_table(tag, table);
        } else if ["html", "head", "body"].contains(&tag) || tag == "form" && self.open.iter().any(|&n| self.tag(n) == "form") {
            return after;
        }
        if tag == "li" { self.end_before(&["li"]) } else if tag == "dd" || tag == "dt" { self.end_before(&["dd", "dt"]) }
        if ENDS_PARAGRAPH.contains(&tag) || HEADINGS.contains(&tag) || ["li", "dd", "dt", "pre", "listing", "plaintext"].contains(&tag) { self.end_paragraph() }
        if HEADINGS.contains(&tag) && HEADINGS.contains(&self.tag(self.current())) { self.open.pop(); }
        if tag == "button" && self.in_scope("button", &[]) { self.implied(""); self.pop_to("button") }
        if ["option", "optgroup"].contains(&tag) && self.tag(self.current()) == "option" { self.open.pop(); }
        if tag == "a" && self.formatting_at("a").is_some() || tag == "nobr" && self.in_scope("nobr", &[]) { self.end_formatting(tag) }
        let formatting = FORMATTING.contains(&tag);
        if formatting || !SPECIAL.contains(&tag) || ["area", "br", "button", "embed", "img", "input", "object", "select", "wbr", "xmp"].contains(&tag) { self.reopen() }
        let n = self.open(element);
        if formatting {
            // The standard keeps three of the same.
            let same: Vec<usize> = (0..self.formatting.len()).filter(|&i| self.nodes[self.formatting[i]] == self.nodes[n]).collect();
            if same.len() >= 3 { self.formatting.remove(same[0]); }
            self.formatting.push(n);
        }
        let raw = RAW.contains(&tag);
        let after = if ["pre", "listing", "textarea"].contains(&tag) { after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after) } else { after };
        if tag == "plaintext" {
            // No tag ends it: what follows is its text, as written.
            let text = self.node(Node::Text(after.into()));
            self.put(text, n);
            return "";
        }
        if !raw && tag != "textarea" && tag != "title" { return after }
        // `</scriptx>` doesn't end a `script`.
        let ends = |rest: &str| rest.get(..tag.len()).is_some_and(|name| name.eq_ignore_ascii_case(tag))
            && rest[tag.len()..].starts_with(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'));
        let end = after.match_indices("</").map(|(i, _)| i).find(|&i| ends(&after[i + 2..]));
        // A `title` or a `textarea` without an end tag ends at the next tag.
        let next = if raw || end.is_some() { None } else {
            let ending = after.to_ascii_lowercase().rfind(&format!("</{tag}")).unwrap_or(0);
            after.match_indices('<').map(|(i, _)| i).find(|&i| i >= ending && after[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic()))
        };
        let (text, end) = end.or(next).map_or((after, ""), |i| after.split_at(i));
        if !text.is_empty() {
            let text = self.node(Node::Text(if raw { text.into() } else { decode(text, false) }));
            self.put(text, n);
        }
        if self.current() == n { self.open.pop(); }
        if next.is_some() { return end }
        end.find('>').map_or("", |i| &end[i + 1..])
    }

    /// Puts `element` in the open one, and opens it when it can have something in it.
    fn open(&mut self, element: Element) -> usize {
        let void = VOID.contains(&element.tag.as_str());
        let n = self.node(Node::Element(element));
        self.put(n, self.current());
        if !void && self.open.len() < MAX_OPEN { self.open.push(n) }
        n
    }

    fn end(&mut self, tag: &str) {
        if let Some(select) = self.select() {
            let table = self.table().filter(|&table| table < select && (tag == "table" || IN_TABLE.contains(&tag)));
            match tag {
                "select" => return self.open.truncate(select),
                "option" => { if self.tag(self.current()) == "option" { self.open.pop(); } return }
                "optgroup" => return self.end_group(),
                _ if table.is_some() => self.open.truncate(select),
                _ => return,
            }
        }
        match tag {
            "br" => { self.reopen(); self.open(Element { tag: "br".into(), ..Element::default() }); }
            "p" => {
                if !self.in_scope("p", &["button"]) { self.open(Element { tag: "p".into(), ..Element::default() }); }
                self.end_paragraph();
            }
            "li" => if self.in_scope("li", &["ol", "ul"]) { self.implied("li"); self.pop_to("li") },
            tag if HEADINGS.contains(&tag) => if HEADINGS.iter().any(|h| self.in_scope(h, &[])) {
                self.implied("");
                while !HEADINGS.contains(&self.tag(self.current())) { self.open.pop(); }
                self.open.pop();
            },
            tag if FORMATTING.contains(&tag) => self.end_formatting(tag),
            "table" => if let Some(table) = self.table() { self.end_in_table(table) },
            tag if IN_TABLE.contains(&tag) => if let Some(at) = self.table().and_then(|table| self.open_in(table, &[tag])) { self.end_in_table(at) },
            tag if ENDS_PARAGRAPH.contains(&tag) || ["button", "dd", "dt", "listing", "pre"].contains(&tag) => if self.in_scope(tag, &[]) { self.implied(tag); self.pop_to(tag) },
            tag => self.end_other(tag),
        }
    }

    /// Where an open `select` is in the open elements. Only its options are elements in it.
    fn select(&self) -> Option<usize> {
        let at = self.open.iter().rposition(|&n| ["select", "template"].contains(&self.tag(n)))?;
        (self.tag(self.open[at]) == "select").then_some(at)
    }

    /// Whether the start of a `tag` counts in the open `select`. One that can't be in it ends it.
    fn start_in_select(&mut self, tag: &str) -> bool {
        let table = self.table().is_some_and(|table| self.select().is_some_and(|select| table < select));
        match tag {
            "option" | "script" | "template" => true,
            "optgroup" => { self.end_group(); true }
            "select" => { self.pop_to("select"); false }
            "input" | "keygen" | "textarea" => { self.pop_to("select"); true }
            tag if table && (tag == "table" || IN_TABLE.contains(&tag)) => { self.pop_to("select"); true }
            _ => false,
        }
    }

    /// Ends the open `optgroup` of a `select`, with its open option.
    fn end_group(&mut self) {
        for tag in ["option", "optgroup"] { if self.tag(self.current()) == tag { self.open.pop(); } }
    }

    /// Where the innermost open table is in the open elements.
    fn table(&self) -> Option<usize> { self.open.iter().rposition(|&n| self.tag(n) == "table") }

    /// The cell or the caption that is open in the innermost table.
    fn cell(&self) -> Option<usize> { self.open[self.table()?..].iter().copied().find(|&n| CELLS.contains(&self.tag(n))) }

    /// Where the first of `tags` that is open in the table at `table` is.
    fn open_in(&self, table: usize, tags: &[&str]) -> Option<usize> { (table + 1..self.open.len()).find(|&at| tags.contains(&self.tag(self.open[at]))) }

    /// Ends what is open in the table at `table` and can't have a `tag` in it, and opens the row and the `tbody` that one needs.
    fn start_in_table(&mut self, tag: &str, table: usize) {
        let cell = tag == "td" || tag == "th";
        let body = self.open_in(table, &["tbody", "tfoot", "thead"]).filter(|_| cell || tag == "tr");
        let row = self.open_in(table, &["tr"]).filter(|_| cell);
        self.end_in_table(row.or(body).unwrap_or(table) + 1);
        let missing = [("tbody", body.is_none() && (cell || tag == "tr")), ("tr", row.is_none() && cell)];
        for (tag, _) in missing.into_iter().filter(|(_, missing)| *missing) { self.open(Element { tag: tag.into(), ..Element::default() }); }
    }

    /// Ends the open elements from the one at `at`, and the formatting in their cells.
    fn end_in_table(&mut self, at: usize) {
        if let Some(cell) = self.open[at.min(self.open.len())..].iter().copied().find(|&n| CELLS.contains(&self.tag(n))) { self.formatting.retain(|&n| n < cell) }
        self.open.truncate(at);
    }

    /// Where the last formatting element `tag` is that counts here: in a cell, only one that began in it.
    fn formatting_at(&self, tag: &str) -> Option<usize> {
        let cell = self.cell().unwrap_or(0);
        self.formatting.iter().rposition(|&n| n > cell && self.tag(n) == tag)
    }

    fn end_other(&mut self, tag: &str) {
        for i in (1..self.open.len()).rev() {
            let open = self.tag(self.open[i]);
            if open == tag { return self.open.truncate(i) }
            if SPECIAL.contains(&open) { return }
        }
    }

    /// Whether an element `tag` is open and none of [`SCOPE`] or `also` is open in it.
    fn in_scope(&self, tag: &str, also: &[&str]) -> bool {
        for &n in self.open.iter().rev() {
            let open = self.tag(n);
            if open == tag { return true }
            if SCOPE.contains(&open) || also.contains(&open) { return false }
        }
        false
    }

    fn pop_to(&mut self, tag: &str) {
        if let Some(i) = self.open.iter().rposition(|&n| self.tag(n) == tag) { self.open.truncate(i.max(1)) }
    }

    fn implied(&mut self, but: &str) {
        while IMPLIED.contains(&self.tag(self.current())) && self.tag(self.current()) != but { self.open.pop(); }
    }

    fn end_paragraph(&mut self) { if self.in_scope("p", &["button"]) { self.pop_to("p") } }

    /// Ends the open item, one of `tags`, that the next one follows. jsoup doesn't look at the outermost open
    /// element, so an item without a list has the next one in it.
    fn end_before(&mut self, tags: &[&str]) {
        for i in (PARAGRAPH + 1..self.open.len()).rev() {
            let open = self.tag(self.open[i]);
            if tags.contains(&open) { return self.open.truncate(i) }
            if SPECIAL.contains(&open) && !["address", "div", "p"].contains(&open) { return }
        }
    }

    /// Opens the formatting elements again that ended with one around them.
    fn reopen(&mut self) {
        let cell = self.cell().unwrap_or(0);
        let from = self.formatting.iter().rposition(|n| *n < cell || self.open.contains(n)).map_or(0, |i| i + 1);
        for i in from.max(self.formatting.len().saturating_sub(MAX_REOPENED))..self.formatting.len() {
            let again = self.nodes[self.formatting[i]].clone();
            if let Node::Element(e) = again { self.formatting[i] = self.open(e) }
        }
    }

    /// Ends the formatting element `tag`. When a block that began in it is still open, the block moves out
    /// and its content stays formatted: the standard's "adoption agency algorithm".
    fn end_formatting(&mut self, tag: &str) {
        if self.tag(self.current()) == tag && !self.formatting.contains(&self.current()) { self.open.pop(); return }
        for _ in 0..8 {
            let Some(at) = self.formatting_at(tag) else { return self.end_other(tag) };
            let ended = self.formatting[at];
            let Some(place) = self.open.iter().position(|&n| n == ended) else { self.formatting.remove(at); return };
            if !self.in_scope(tag, &[]) { return }
            let Some(block) = (place + 1..self.open.len()).find(|&i| SPECIAL.contains(&self.tag(self.open[i]))) else {
                self.open.truncate(place);
                self.formatting.remove(at);
                return;
            };
            let (block, around) = (self.open[block], self.open[place - 1]);
            let (mut bookmark, mut last) = (at, block);
            let mut i = self.open.iter().position(|&n| n == block).unwrap_or(place + 1);
            for inner in 1.. {
                i -= 1;
                let n = self.open[i];
                if n == ended { break }
                let formatting = self.formatting.iter().position(|&f| f == n);
                let Some(f) = formatting.filter(|_| inner <= 3) else {
                    if let Some(f) = formatting { self.formatting.remove(f); if f < bookmark { bookmark -= 1 } }
                    self.open.remove(i);
                    continue;
                };
                let again = self.node(self.nodes[n].clone());
                (self.formatting[f], self.open[i]) = (again, again);
                if last == block { bookmark = f + 1 }
                self.put(last, again);
                last = again;
            }
            // jsoup leaves the block in the outermost open element, which has nothing around it.
            if around != ROOT { self.put(last, around) }
            let again = self.node(self.nodes[ended].clone());
            for child in self.children[block].clone() { self.put(child, again) }
            self.put(again, block);
            if let Some(f) = self.formatting.iter().position(|&n| n == ended) { self.formatting.remove(f); if f < bookmark { bookmark -= 1 } }
            self.formatting.insert(bookmark.min(self.formatting.len()), again);
            self.open.retain(|&n| n != ended);
            let after = self.open.iter().position(|&n| n == block).map_or(self.open.len(), |i| i + 1);
            self.open.insert(after, again);
        }
    }
}

/// The element of the tag whose name `text` starts with, without its children, and what follows the
/// tag. None if the tag doesn't end.
pub(super) fn read_tag(text: &str) -> Option<(Element, &str)> {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{C}');
    let end = text.find(|c| space(c) || c == '/' || c == '>')?;
    let mut element = Element { tag: text[..end].to_ascii_lowercase(), ..Element::default() };
    let mut rest = &text[end..];
    loop {
        rest = rest.trim_start_matches(|c| space(c) || c == '/');
        if let Some(after) = rest.strip_prefix('>') { return Some((element, after)) }
        // A `=` that a name starts with is a part of it.
        let first = rest.chars().next()?.len_utf8();
        let end = first + rest[first..].find(|c| space(c) || matches!(c, '/' | '>' | '='))?;
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start_matches(space);
        let mut value = None;
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start_matches(space);
            let quoted = ['"', '\''].into_iter().find_map(|quote| after.strip_prefix(quote).map(|v| (quote, v)));
            let (text, after) = match quoted {
                Some((quote, text)) => text.split_once(quote)?,
                None => after.split_at(after.find(|c| space(c) || c == '>')?),
            };
            (value, rest) = (Some(decode(text, true)), after);
        }
        if element.attribute(&name).is_none() { element.attributes.push((name, value)) }
    }
}

/// `text` with its character references read, as in an attribute's value or in a text.
fn decode(text: &str, attribute: bool) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match reference(rest, attribute) {
            Some((text, length)) => { out.push_str(&text); rest = &rest[length..] }
            None => out.push('&'),
        }
    }
    out + rest
}

/// The text of the character reference that `text` starts with, after its `&`, and its length.
fn reference(text: &str, attribute: bool) -> Option<(String, usize)> {
    let run = |text: &str, part: fn(&char) -> bool| text.chars().take_while(part).count();
    let semicolon = |end: usize| end + usize::from(text[end..].starts_with(';'));
    if let Some(number) = text.strip_prefix('#') {
        let hex = number.strip_prefix(['x', 'X']);
        let (digits, radix, start) = hex.map_or((number, 10, 1), |hex| (hex, 16, 2));
        let length = run(digits, if radix == 16 { char::is_ascii_hexdigit } else { char::is_ascii_digit });
        if length == 0 { return None }
        let code = u32::from_str_radix(&digits[..length], radix).unwrap_or(0);
        // The numbers of Windows's characters, which old pages use.
        let windows = code.checked_sub(0x80).and_then(|i| WINDOWS.chars().nth(i as usize));
        let c = windows.or_else(|| char::from_u32(code)).filter(|&c| c != '\0').unwrap_or('\u{FFFD}');
        return Some((c.into(), semicolon(start + length)));
    }
    let length = run(text, char::is_ascii_alphanumeric);
    if text[length..].starts_with(';') && let Some(named) = named(&text[..length]) { return Some((named, length + 1)) }
    // The oldest names count without a semicolon, and in a text also when more letters follow.
    let old = (2..=length.min(6)).rev().find(|&end| OLD_NAMES.split(' ').any(|name| name == &text[..end]))?;
    if attribute && (old < length || text[old..].starts_with('=')) { return None }
    Some((named(&text[..old])?, semicolon(old)))
}

/// The characters of a named reference. Markdown has the same names as HTML.
fn named(name: &str) -> Option<String> {
    let source = format!("&{name};");
    Parser::new(&source).find_map(|event| match event { Event::Text(text) if *text != *source => Some(text.into_string()), _ => None })
}

const WINDOWS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ";
const OLD_NAMES: &str = "AElig AMP Aacute Acirc Agrave Aring Atilde Auml COPY Ccedil ETH Eacute Ecirc Egrave Euml GT Iacute Icirc Igrave Iuml LT Ntilde Oacute Ocirc Ograve \
    Oslash Otilde Ouml QUOT REG THORN Uacute Ucirc Ugrave Uuml Yacute aacute acirc acute aelig agrave amp aring atilde auml brvbar ccedil cedil cent copy curren deg divide \
    eacute ecirc egrave eth euml frac12 frac14 frac34 gt iacute icirc iexcl igrave iquest iuml laquo lt macr micro middot nbsp not ntilde oacute ocirc ograve ordf ordm oslash \
    otilde ouml para plusmn pound quot raquo reg sect shy sup1 sup2 sup3 szlig thorn times uacute ucirc ugrave uml uuml yacute yen yuml";
