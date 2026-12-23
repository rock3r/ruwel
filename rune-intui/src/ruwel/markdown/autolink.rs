//! The URLs and email addresses in a text, for the autolinks extension. A port of the scanners of
//! [autolink-java](https://github.com/robinst/autolink-java) 0.11.0, which Jewel uses, so that both find
//! the same links. It has only the two kinds that Jewel turns on: not `www.` without a scheme.
//!
//! autolink-java is under the MIT License:
//!
//! Copyright (c) 2015 Robin Stocker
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
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind { Url, Email }

/// The links in `text`, in order, as ranges of bytes.
pub(super) fn links(text: &str) -> Vec<(Range<usize>, Kind)> {
    let mut found: Vec<(Range<usize>, Kind)> = Vec::new();
    for (i, c) in text.char_indices() {
        // A link starts after the one before it, and what is in that one is not looked at again.
        let from = found.last().map_or(0, |(range, _)| range.end);
        if i < from { continue }
        found.extend(match c {
            ':' => url(text, i, from).map(|range| (range, Kind::Url)),
            '@' => email(text, i, from).map(|range| (range, Kind::Email)),
            _ => None,
        });
    }
    found
}

/// The URL whose scheme ends at the colon at `colon`, and starts at `from` or later.
fn url(text: &str, colon: usize, from: usize) -> Option<Range<usize>> {
    let rest = text[colon..].strip_prefix("://")?;
    let (mut start, mut digit) = (None, None);
    for (i, c) in text[from..colon].char_indices().rev() {
        match c {
            'a'..='z' | 'A'..='Z' => start = Some(from + i),
            '0'..='9' => digit = Some(from + i),
            '+' | '-' | '.' => {}
            _ => break,
        }
    }
    // `1abc://a` is no link, and `.abc://a` is one from the `a`.
    let start = start.filter(|&start| digit.is_none_or(|digit| digit + 1 != start))?;
    Some(start..colon + 3 + url_end(rest)?)
}

/// Where a URL ends in `rest`, what follows its `://`. The host is not checked.
fn url_end(rest: &str) -> Option<usize> {
    let (mut round, mut square, mut curly, mut quoted) = (0, 0, 0, false);
    let mut end = None;
    for (i, c) in rest.char_indices() {
        let ends = match c {
            // Never in a URL (RFC 3986 and 3987), and Unicode's spaces, which look like its end.
            '\0'..=' ' | '"' | '<' | '>' | '`' | '\u{7f}'..='\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => break,
            // In a URL, but not at its end.
            '?' | '!' | '.' | ',' | ':' | ';' => false,
            '/' => end == Some(i),
            '(' => { round += 1; false }
            '[' => { square += 1; false }
            '{' => { curly += 1; false }
            ')' | ']' | '}' => {
                let open = match c { ')' => &mut round, ']' => &mut square, _ => &mut curly };
                if *open == 0 { break }
                *open -= 1;
                true
            }
            '\'' => { quoted = !quoted; !quoted }
            _ => true,
        };
        if ends { end = Some(i + c.len_utf8()) }
    }
    end
}

/// The email address around the `@` at `at`, which starts at `from` or later. Its domain has a dot.
fn email(text: &str, at: usize, from: usize) -> Option<Range<usize>> {
    let (mut start, mut boundary) = (None, true);
    for (i, c) in text[from..at].char_indices().rev() {
        match c {
            '.' if boundary => break,
            '.' => boundary = true,
            _ if word(c) || "!#$%&'*+-/=?^_`{|}~".contains(c) => { start = Some(from + i); boundary = false }
            _ => break,
        }
    }
    let domain = at + 1;
    let (mut end, mut dot, mut first, mut can_end) = (None, None, true, false);
    for (i, c) in text[domain..].char_indices() {
        match c {
            _ if word(c) => { end = Some(domain + i + c.len_utf8()); first = false; can_end = true }
            _ if first => break,
            '.' if can_end => { first = true; dot = dot.or(Some(domain + i)) }
            '-' => can_end = false,
            _ => break,
        }
    }
    let (start, end) = (start?, end?);
    dot.filter(|&dot| dot < end).map(|_| start..end)
}

fn word(c: char) -> bool { c.is_ascii_alphanumeric() || !c.is_ascii() }

#[cfg(test)]
mod tests {
    use super::*;

    /// What autolink-java 0.11.0 finds in these, with Jewel's two kinds on.
    #[test]
    fn finds_what_autolink_java_finds() {
        #[rustfmt::skip]
        let cases: &[(&str, &[(&str, Kind)])] = &[
            ("See https://example.com.", &[("https://example.com", Kind::Url)]),
            ("See https://example.com, then", &[("https://example.com", Kind::Url)]),
            ("(https://example.com/a_(b))", &[("https://example.com/a_(b)", Kind::Url)]),
            ("(https://example.com)", &[("https://example.com", Kind::Url)]),
            ("https://example.com/a?b=c&d=e#f!", &[("https://example.com/a?b=c&d=e#f", Kind::Url)]),
            ("\"https://example.com\"", &[("https://example.com", Kind::Url)]),
            ("www.example.com", &[]),
            ("example.com", &[]),
            ("me@example.com.", &[("me@example.com", Kind::Email)]),
            ("mailto:me@example.com", &[("me@example.com", Kind::Email)]),
            ("me@localhost", &[]),
            ("<https://example.com>", &[("https://example.com", Kind::Url)]),
            ("https://example.com/;", &[("https://example.com/", Kind::Url)]),
            ("https://example.com/a'b'", &[("https://example.com/a'b'", Kind::Url)]),
            ("http://", &[]),
            ("http://a", &[("http://a", Kind::Url)]),
            ("https://localhost:8080/x", &[("https://localhost:8080/x", Kind::Url)]),
            ("ftp://example.com/f", &[("ftp://example.com/f", Kind::Url)]),
            ("foo://bar", &[("foo://bar", Kind::Url)]),
            ("https://example.com/ü", &[("https://example.com/ü", Kind::Url)]),
            ("https://üñi.example/x", &[("https://üñi.example/x", Kind::Url)]),
            ("https://example.com…", &[("https://example.com…", Kind::Url)]),
            ("https://example.com/a*b*", &[("https://example.com/a*b*", Kind::Url)]),
            ("https://example.com/[a]", &[("https://example.com/[a]", Kind::Url)]),
            ("https://example.com/{a}", &[("https://example.com/{a}", Kind::Url)]),
            ("https://a.com/|b", &[("https://a.com/|b", Kind::Url)]),
            ("xhttps://example.com", &[("xhttps://example.com", Kind::Url)]),
            ("https://example.com/a,b,c,", &[("https://example.com/a,b,c", Kind::Url)]),
            (".me@example.com", &[("me@example.com", Kind::Email)]),
            ("me..you@example.com", &[("you@example.com", Kind::Email)]),
            ("a+b_c@ex-ample.co.uk", &[("a+b_c@ex-ample.co.uk", Kind::Email)]),
            ("me@example.com/x", &[("me@example.com", Kind::Email)]),
            ("https://user:pw@example.com", &[("https://user:pw@example.com", Kind::Url)]),
            ("https://-a.com", &[("https://-a.com", Kind::Url)]),
            ("https://a_b.com", &[("https://a_b.com", Kind::Url)]),
            ("https://example.com:99999", &[("https://example.com:99999", Kind::Url)]),
            ("https://example.com?a", &[("https://example.com?a", Kind::Url)]),
            ("https://1.2.3.4/x", &[("https://1.2.3.4/x", Kind::Url)]),
            ("https://[::1]/x", &[("https://[::1]/x", Kind::Url)]),
            ("https://.", &[]),
            ("https://example.com.:80", &[("https://example.com.:80", Kind::Url)]),
            ("file:///etc/hosts", &[("file:///etc/hosts", Kind::Url)]),
            ("https://example.com/a\\b", &[("https://example.com/a\\b", Kind::Url)]),
            ("https://example.com/`a`", &[("https://example.com/", Kind::Url)]),
            ("https://example.com/a--", &[("https://example.com/a--", Kind::Url)]),
            ("https://example.com/a%20b%", &[("https://example.com/a%20b%", Kind::Url)]),
            ("1http://a.com", &[]),
            ("a-http://a.com", &[("a-http://a.com", Kind::Url)]),
            ("a+b://c.com", &[("a+b://c.com", Kind::Url)]),
            ("https://my_app.example.com", &[("https://my_app.example.com", Kind::Url)]),
            ("https://example.com#part", &[("https://example.com#part", Kind::Url)]),
            ("🙂 https://example.com/🙂a, 🙂me@example.com 🙂", &[("https://example.com/🙂a", Kind::Url), ("🙂me@example.com", Kind::Email)]),
            ("https://a.com,me@b.com https://c.com", &[("https://a.com,me@b.com", Kind::Url), ("https://c.com", Kind::Url)]),
        ];
        for (text, expected) in cases {
            let found: Vec<_> = links(text).into_iter().map(|(range, kind)| (&text[range], kind)).collect();
            assert_eq!(found, *expected, "{text}");
        }
    }
}
