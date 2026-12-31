//! Speed search's matchers: Jewel's `SpeedSearchMatcher` (jewel-foundation `search/`), ported line
//! for line, quirks included, so a list or a tree can match the text a user types against its rows.
//!
//! Paths are under `platform/jewel/foundation/src/main/kotlin/org/jetbrains/jewel/foundation/search/`
//! at intellij-community tag `idea/263.7307.200`, the version its line numbers are from: `SpeedSearchMatcher.kt`
//! and `impl/{ExactSubstring,Pattern}SpeedSearchMatcher.kt`. The pattern matcher is Jewel's port of
//! IntelliJ's `MinusculeMatcherImpl`.
//!
//! Kotlin works on UTF-16 units and asks Java about each one (is it upper case, a digit, a word
//! start?). This port does the same: it matches over the text's UTF-16 units, reads Java's answers
//! from `java_chars.rs`, which `./gradlew dumpSpeedSearch` generates from the JVM, and converts the
//! ranges it finds to byte ranges of the `&str` at the end. Rust's own char tables differ from Java's
//! in places (Rust's `is_numeric` and `is_alphabetic` take more than Java's `isDigit` and `isLetter`).
//!
//! Jewel's quirks that this keeps:
//! - A match is a list of ranges in the order the matcher builds them, which is not always the order
//!   in the text: when a range joins the one after it, the joined range goes to the end of the list
//!   (`prependRange`).
//! - With `MatchingCaseSensitivity::FirstLetter`, the pattern's first letter is compared with the case
//!   of the text's first character, wherever the match starts.
//! - Trailing `*` and spaces are cut from the pattern, but still count among the characters a text
//!   needs to match (`meaningfulCharacters`).
//! - The KDoc's examples give inclusive ranges (`[0..3]` for "foo" in "foobar"); the code returns
//!   `0 until 3`, as this port does.
//!
//! Jewel is Copyright 2000-2026 JetBrains s.r.o. and contributors, under the Apache License 2.0.
// A match of one range is a `Vec` of one range here, not a range of indexes to collect.
#![allow(clippy::single_range_in_vec_init)]
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Range;


/// Jewel's speed search highlight on any label (#552): `text`, in the theme's content colour, with
/// each byte range in `matches` drawn in the search match style's foreground over its background,
/// as Jewel's `highlightTextSearch` and `highlightSpeedSearchMatches` draw a list row's match.
/// Ranges side by side on the line merge into one highlight. A match from this module's matchers or
/// any other search gives the ranges. In a content slot, such as a checkbox's, use
/// [`crate::ruwel::Content::matched_text`], which takes the slot's content colour.
pub fn matched_text(t: &crate::ruwel::Theme, text: &str, matches: &[std::ops::Range<usize>]) -> rune::El {
    crate::ruwel::selectable_list::matched_label(t, text, t.content_color, matches, crate::ruwel::selectable_list::MatchLine::Text)
}

mod java_chars;

/// How a pattern matcher treats case: `None` ignores it, `FirstLetter` ignores it except for the
/// pattern's first letter, `All` respects it everywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MatchingCaseSensitivity { #[default] None, FirstLetter, All }

/// What a matcher found: nothing, or the byte ranges of the text that the pattern matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchResult { NoMatch, Match(Vec<Range<usize>>) }
impl MatchResult {
    pub fn is_match(&self) -> bool { matches!(self, MatchResult::Match(_)) }
}

/// A matcher: `exact_substring`, `pattern`, the empty matcher that a blank pattern gives, or the
/// app's own (Jewel's `SpeedSearchMatcher` is a `fun interface`).
#[derive(Clone)]
pub enum SpeedSearchMatcher {
    Empty,
    Exact(ExactSubstring),
    Pattern(Box<PatternMatcher>),
    Custom(std::rc::Rc<dyn Fn(&str) -> MatchResult>),
}
impl std::fmt::Debug for SpeedSearchMatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpeedSearchMatcher::Empty => f.write_str("Empty"),
            SpeedSearchMatcher::Exact(m) => m.fmt(f),
            SpeedSearchMatcher::Pattern(m) => m.fmt(f),
            SpeedSearchMatcher::Custom(_) => f.write_str("Custom"),
        }
    }
}

impl SpeedSearchMatcher {
    /// `exactSubstringMatcher`: the first occurrence of `pattern` in the text, as one range.
    pub fn exact_substring(pattern: &str, ignore_case: bool) -> SpeedSearchMatcher {
        SpeedSearchMatcher::Exact(ExactSubstring { pattern: units(pattern), ignore_case })
    }

    /// `patternMatcher`: `pattern` matched as IntelliJ matches names, by camel humps and words, with
    /// `*` and spaces as wildcards. A blank pattern matches nothing.
    pub fn pattern(pattern: &str, match_from_beginning: bool, case_sensitivity: MatchingCaseSensitivity, ignored_separators: &str) -> SpeedSearchMatcher {
        let p = units(pattern);
        if is_blank(&p) { return SpeedSearchMatcher::Empty }
        let contains = ExactSubstring { pattern: p.clone(), ignore_case: case_sensitivity != MatchingCaseSensitivity::All };
        SpeedSearchMatcher::Pattern(Box::new(PatternMatcher::new(&convert_to_pattern(&p, match_from_beginning), case_sensitivity, &units(ignored_separators), contains)))
    }

    /// The app's own matcher: `f` gets each text and returns its match, with byte ranges.
    pub fn custom(f: impl Fn(&str) -> MatchResult + 'static) -> SpeedSearchMatcher { SpeedSearchMatcher::Custom(std::rc::Rc::new(f)) }

    /// The match of `text`, with byte ranges into it.
    pub fn matches(&self, text: &str) -> MatchResult {
        if let SpeedSearchMatcher::Custom(f) = self { return f(text) }
        let u = units(text);
        match self.matches_units(&u) {
            Some(ranges) => MatchResult::Match(to_byte_ranges(text, &u, &ranges)),
            None => MatchResult::NoMatch,
        }
    }

    /// The match of a UTF-16 text, with ranges in UTF-16 units, as Jewel returns them; `None` for no
    /// match.
    pub fn matches_units(&self, text: &[u16]) -> Option<Vec<Range<usize>>> {
        match self {
            SpeedSearchMatcher::Empty => None,
            SpeedSearchMatcher::Exact(m) => m.matches(text),
            SpeedSearchMatcher::Pattern(m) => m.matches(text),
            SpeedSearchMatcher::Custom(f) => {
                let s = String::from_utf16_lossy(text);
                match f(&s) { MatchResult::NoMatch => None, MatchResult::Match(r) => Some(to_unit_ranges(&s, &r)) }
            }
        }
    }

    /// `cached()`: this matcher with the last 100 texts' results kept. The empty matcher stays as it is.
    pub fn cached(self) -> CachedMatcher { CachedMatcher { inner: self, cache: RefCell::new(Lru::default()) } }
}

/// `CharSequence.matches(matcher)`: whether the matcher matches `text`.
pub fn text_matches(text: &str, matcher: &SpeedSearchMatcher) -> bool { matcher.matches(text).is_match() }

/// `Iterable.filter(matcher, textRepresentationProvider)`: the items whose text matches, in order;
/// every item with the empty matcher.
pub fn filter<'a, T>(items: impl IntoIterator<Item = &'a T>, matcher: &SpeedSearchMatcher, text: impl Fn(&T) -> &str) -> Vec<&'a T>
where T: 'a {
    if let SpeedSearchMatcher::Empty = matcher { return items.into_iter().collect() }
    items.into_iter().filter(|i| text_matches(text(i), matcher)).collect()
}

/// `SpeedSearchMatcher.cached()`: an LRU cache of 100 results by text, in access order (Kotlin's
/// `LinkedHashMap(accessOrder = true)`). A blank text goes straight to the matcher.
#[derive(Debug)]
pub struct CachedMatcher { inner: SpeedSearchMatcher, cache: RefCell<Lru> }
impl CachedMatcher {
    pub fn matches(&self, text: &str) -> MatchResult {
        if matches!(self.inner, SpeedSearchMatcher::Empty) || is_blank(&units(text)) { return self.inner.matches(text) }
        if let Some(r) = self.cache.borrow_mut().get(text) { return r }
        let r = self.inner.matches(text);
        self.cache.borrow_mut().put(text.to_string(), r.clone());
        r
    }
    pub fn matcher(&self) -> &SpeedSearchMatcher { &self.inner }
    /// How many texts the cache holds.
    pub fn cached_len(&self) -> usize { self.cache.borrow().entries.len() }
}

/// The cache's capacity (`LRUCache(100)`).
pub const CACHE_CAPACITY: usize = 100;

#[derive(Debug, Default)]
struct Lru { entries: VecDeque<(String, MatchResult)> }
impl Lru {
    /// The cached result, which becomes the most recently used.
    fn get(&mut self, k: &str) -> Option<MatchResult> {
        let i = self.entries.iter().position(|(key, _)| key == k)?;
        let e = self.entries.remove(i)?;
        let r = e.1.clone();
        self.entries.push_back(e);
        Some(r)
    }
    fn put(&mut self, k: String, v: MatchResult) {
        self.entries.push_back((k, v));
        if self.entries.len() > CACHE_CAPACITY { self.entries.pop_front(); }
    }
}

/// `ExactSubstringSpeedSearchMatcher`.
#[derive(Clone, Debug)]
pub struct ExactSubstring { pattern: Vec<u16>, ignore_case: bool }
impl ExactSubstring {
    fn matches(&self, text: &[u16]) -> Option<Vec<Range<usize>>> {
        if is_blank(&self.pattern) || is_blank(text) { return None }
        let i = index_of_str(text, &self.pattern, 0, self.ignore_case)?;
        Some(vec![i..i + self.pattern.len()])
    }
}

/// Kotlin's `String.indexOf(other, startIndex, ignoreCase)`: the first index at or after `from`
/// where `p` starts. Kotlin calls the JVM's `String.regionMatches(ignoreCase, ...)` for each index,
/// which compares one unit at a time unless both strings hold a character above U+00FF (Java's
/// compact strings: both are UTF-16, not Latin-1). Then a mismatched surrogate is joined with its
/// pair and whole code points are compared by case (`StringUTF16.compareToCIImpl`), so `𐐀` matches
/// `𐐨` with case ignored.
fn index_of_str(t: &[u16], p: &[u16], from: usize, ignore_case: bool) -> Option<usize> {
    if p.len() > t.len() { return None }
    let code_points = ignore_case && p.iter().any(|&c| c > 0xFF) && t.iter().any(|&c| c > 0xFF);
    (from..=t.len() - p.len()).find(|&i| {
        if code_points { region_matches_ci_utf16(p, t, i) } else { p.iter().zip(&t[i..]).all(|(a, b)| eq_char(*a, *b, ignore_case)) }
    })
}

/// `StringUTF16.compareToCIImpl(p, 0, len, t, offset, len) == 0` (JDK `java/lang/StringUTF16.java`).
fn region_matches_ci_utf16(p: &[u16], t: &[u16], offset: usize) -> bool {
    let (plast, tlast) = (p.len(), offset + p.len());
    let (mut k1, mut k2) = (0, offset);
    while k1 < plast && k2 < tlast {
        let (c1, c2) = (p[k1] as u32, t[k2] as u32);
        if c1 == c2 || compare_code_point_ci(c1, c2) {
            k1 += 1; k2 += 1;
            continue;
        }
        let (cp1, ahead1) = code_point_including(p, k1, 0, plast);
        let (cp2, ahead2) = code_point_including(t, k2, offset, tlast);
        if ahead1 { k1 += 1 }
        if ahead2 { k2 += 1 }
        if !compare_code_point_ci(cp1, cp2) { return false }
        k1 += 1; k2 += 1;
    }
    true
}

/// `StringUTF16.compareCodePointCI(cp1, cp2) == 0`: equal after upper case, or after lower case
/// of the upper case (for Georgian).
fn compare_code_point_ci(a: u32, b: u32) -> bool {
    let (ua, ub) = (upper_cp(a), upper_cp(b));
    ua == ub || lower_cp(ua) == lower_cp(ub)
}

/// `StringUTF16.codePointIncluding`: the unit at `i`, joined with the low surrogate after it or the
/// high surrogate before it, within `start..end`; and whether it took the unit after.
fn code_point_including(u: &[u16], i: usize, start: usize, end: usize) -> (u32, bool) {
    let c = u[i];
    if (0xDC00..=0xDFFF).contains(&c) {
        if i > start && (0xD800..=0xDBFF).contains(&u[i - 1]) { return (to_code_point(u[i - 1], c), false) }
    } else if (0xD800..=0xDBFF).contains(&c) && i + 1 < end && (0xDC00..=0xDFFF).contains(&u[i + 1]) {
        return (to_code_point(c, u[i + 1]), true);
    }
    (c as u32, false)
}

fn to_code_point(high: u16, low: u16) -> u32 { 0x10000 + (((high as u32) - 0xD800) << 10) + ((low as u32) - 0xDC00) }

/// `Character.toUpperCase(int)` and `toLowerCase(int)`.
fn upper_cp(c: u32) -> u32 { if c <= 0xFFFF { upper(c as u16) as u32 } else { mapped_supp(&java_chars::SUPP_UPPER_MAP, c) } }
fn lower_cp(c: u32) -> u32 { if c <= 0xFFFF { lower(c as u16) as u32 } else { mapped_supp(&java_chars::SUPP_LOWER_MAP, c) } }
fn mapped_supp(map: &[(u32, u32)], c: u32) -> u32 { map.binary_search_by_key(&c, |&(k, _)| k).map_or(c, |i| map[i].1) }

/// Kotlin's `Char.equals(other, ignoreCase)`.
fn eq_char(a: u16, b: u16, ignore_case: bool) -> bool {
    if a == b { return true }
    if !ignore_case { return false }
    let (ua, ub) = (upper(a), upper(b));
    ua == ub || lower(ua) == lower(ub)
}

/// Kotlin's `CharSequence.isBlank()`: empty, or every unit whitespace.
fn is_blank(t: &[u16]) -> bool { t.iter().all(|&c| is_whitespace(c)) }

fn units(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

/// Ranges in UTF-16 units of `text` as byte ranges. A boundary inside a surrogate pair (a pattern
/// unit can match half of one) moves out to the whole character.
fn to_byte_ranges(text: &str, u: &[u16], ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    // The byte offset where the character holding each unit starts, and where it ends.
    let (mut start_of, mut end_of) = (Vec::with_capacity(u.len() + 1), Vec::with_capacity(u.len() + 1));
    for (b, c) in text.char_indices() {
        for _ in 0..c.len_utf16() { start_of.push(b); end_of.push(b + c.len_utf8()); }
    }
    start_of.push(text.len());
    end_of.push(text.len());
    ranges.iter().map(|r| {
        let start = start_of[r.start.min(u.len())];
        let end = if r.end == 0 { 0 } else { end_of[(r.end - 1).min(u.len())] };
        start..end.max(start)
    }).collect()
}

/// Byte ranges of `text` as ranges in its UTF-16 units.
fn to_unit_ranges(text: &str, ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    let unit_at = |b: usize| text[..b.min(text.len())].encode_utf16().count();
    ranges.iter().map(|r| unit_at(r.start)..unit_at(r.end)).collect()
}

// Java's answers for one UTF-16 unit, from `java_chars.rs`.
const UPPER: u8 = 1;
const LOWER: u8 = 2;
const LETTER: u8 = 4;
const DIGIT: u8 = 8;
const WHITESPACE: u8 = 16;
const IDEOGRAPHIC: u8 = 32;
/// The script in bits 6 and 7.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Script { Other, Hiragana, Katakana, Common }

fn flags(c: u16) -> u8 {
    let runs = &java_chars::FLAG_RUNS;
    let i = runs.partition_point(|&(start, _)| start <= c);
    runs[i - 1].1
}
fn is_upper(c: u16) -> bool { flags(c) & UPPER != 0 }
fn is_lower(c: u16) -> bool { flags(c) & LOWER != 0 }
fn is_letter(c: u16) -> bool { flags(c) & LETTER != 0 }
fn is_digit(c: u16) -> bool { flags(c) & DIGIT != 0 }
fn is_letter_or_digit(c: u16) -> bool { flags(c) & (LETTER | DIGIT) != 0 }
/// Kotlin's `Char.isLetterOrDigit()` for one UTF-16 unit, as Jewel's speed search reads a typed character.
pub(crate) fn char_is_letter_or_digit(c: u16) -> bool { is_letter_or_digit(c) }
fn is_whitespace(c: u16) -> bool { flags(c) & WHITESPACE != 0 }
fn is_ideographic(c: u16) -> bool { flags(c) & IDEOGRAPHIC != 0 }
fn script(c: u16) -> Script { [Script::Other, Script::Hiragana, Script::Katakana, Script::Common][(flags(c) >> 6) as usize] }
fn mapped(map: &[(u16, u16)], c: u16) -> u16 { map.binary_search_by_key(&c, |&(k, _)| k).map_or(c, |i| map[i].1) }
/// Kotlin's `Char.uppercaseChar()`.
fn upper(c: u16) -> u16 { mapped(&java_chars::UPPER_MAP, c) }
/// Kotlin's `Char.lowercaseChar()`.
fn lower(c: u16) -> u16 { mapped(&java_chars::LOWER_MAP, c) }

const STAR: u16 = b'*' as u16;
const SPACE: u16 = b' ' as u16;
const DOT: u16 = b'.' as u16;

/// `Char.isWordSeparator()`.
fn is_word_separator(c: u16) -> bool { is_whitespace(c) || b"_-:+.".iter().any(|&s| c == s as u16) }

/// `convertToPattern` (`SpeedSearchMatcher.kt`, after IntelliJ's `SpeedSearchComparator`): the typed
/// text split at changes between upper case, lower case, digits and other characters, joined with
/// `*`, and starting with `*` unless it must match from the beginning.
fn convert_to_pattern(s: &[u16], match_from_beginning: bool) -> Vec<u16> {
    if is_blank(s) { return s.to_vec() }
    let mut words: Vec<&[u16]> = vec![];
    let mut index = 0;
    while index < s.len() {
        let word_start = index;
        let (mut upper_n, mut lower_n, mut digit_n, mut special_n) = (0, 0, 0, 0);
        while index < s.len() {
            let c = s[index];
            if is_digit(c) {
                if upper_n > 0 || lower_n > 0 || special_n > 0 { break }
                digit_n += 1;
            } else if is_upper(c) {
                if lower_n > 0 || digit_n > 0 || special_n > 0 { break }
                if upper_n > 1 && index + 1 < s.len() && is_lower(s[index + 1]) { index -= 1; break }
                upper_n += 1;
            } else if is_lower(c) {
                if digit_n > 0 || special_n > 0 { break }
                lower_n += 1;
            } else {
                if upper_n > 0 || lower_n > 0 || digit_n > 0 { break }
                special_n += 1;
            }
            index += 1;
        }
        let word = &s[word_start..index];
        if !is_blank(word) { words.push(word) }
    }
    let joined = words.join(&STAR);
    if !match_from_beginning && joined.first() != Some(&STAR) { [vec![STAR], joined].concat() } else { joined }
}

/// `PatternSpeedSearchMatcher`, Jewel's port of IntelliJ's `MinusculeMatcherImpl`.
#[derive(Clone, Debug)]
pub struct PatternMatcher {
    pattern: Vec<u16>,
    is_lower: Vec<bool>,
    is_upper: Vec<bool>,
    is_word_sep: Vec<bool>,
    pattern_upper: Vec<u16>,
    pattern_lower: Vec<u16>,
    options: MatchingCaseSensitivity,
    ignore_case: bool,
    ignored_separators: Vec<u16>,
    contains: ExactSubstring,
    has_humps: bool,
    has_separators: bool,
    has_dots: bool,
    meaningful: Vec<u16>,
    min_matching_text_length: usize,
}

/// Camel-hump matching is more than linear, so a longer pattern falls back to the substring matcher
/// (`MAX_CAMEL_HUMP_MATCHING_LENGTH`).
const MAX_CAMEL_HUMP_MATCHING_LENGTH: usize = 100;

impl PatternMatcher {
    fn new(base: &[u16], options: MatchingCaseSensitivity, ignored_separators: &[u16], contains: ExactSubstring) -> PatternMatcher {
        let mut end = base.len();
        while end > 0 && (base[end - 1] == STAR || base[end - 1] == SPACE) { end -= 1; }
        let mut m = PatternMatcher {
            pattern: base[..end].to_vec(),
            is_lower: base.iter().map(|&c| is_lower(c)).collect(),
            is_upper: base.iter().map(|&c| is_upper(c)).collect(),
            is_word_sep: base.iter().map(|&c| is_word_separator(c)).collect(),
            pattern_upper: base.iter().map(|&c| upper(c)).collect(),
            pattern_lower: base.iter().map(|&c| lower(c)).collect(),
            options, ignore_case: options != MatchingCaseSensitivity::All,
            ignored_separators: ignored_separators.to_vec(), contains,
            has_humps: false, has_separators: false, has_dots: false, meaningful: vec![], min_matching_text_length: 0,
        };
        // The trailing wildcards cut from `pattern` still count here: `isWildcard` reads `pattern`.
        for k in 0..base.len() {
            if !m.is_wildcard(k as isize) { m.meaningful.push(m.pattern_lower[k]); m.meaningful.push(m.pattern_upper[k]); }
        }
        let mut start = 0;
        while m.is_wildcard(start as isize) { start += 1; }
        m.has_humps = m.any_from(&m.is_lower, start) && m.any_from(&m.is_upper, start + 1);
        m.has_separators = m.any_from(&m.is_word_sep, start);
        m.has_dots = (start..m.pattern.len()).any(|i| m.pattern[i] == DOT);
        m.min_matching_text_length = m.meaningful.len() / 2;
        m
    }

    /// `hasAnyTrueValueStartingFrom`: up to the end of `pattern`, not of the array.
    fn any_from(&self, a: &[bool], start: usize) -> bool { (start..self.pattern.len()).any(|i| a[i]) }

    fn matches(&self, t: &[u16]) -> Option<Vec<Range<usize>>> {
        if is_blank(t) { return None }
        let r = self.matching_fragments(t)?;
        if r.is_empty() { None } else { Some(r) }
    }

    fn matching_fragments(&self, t: &[u16]) -> Option<Vec<Range<usize>>> {
        if t.len() < self.min_matching_text_length { return None }
        if self.pattern.len() > MAX_CAMEL_HUMP_MATCHING_LENGTH { return self.contains.matches(t) }
        let mut pi = 0;
        for &c in t {
            if pi >= self.meaningful.len() { break }
            if c == self.meaningful[pi] || c == self.meaningful[pi + 1] { pi += 2; }
        }
        if pi < self.min_matching_text_length * 2 { return None }
        self.match_wildcards(t, 0, 0, is_ascii(t))
    }

    /// After a wildcard, finds the first pattern character that isn't one and matches a fragment
    /// from there.
    fn match_wildcards(&self, t: &[u16], pattern_index: usize, current: isize, ascii: bool) -> Option<Vec<Range<usize>>> {
        if current < 0 { return None }
        let current = current as usize;
        if !self.is_wildcard(pattern_index as isize) {
            if pattern_index == self.pattern.len() { return None }
            return self.match_fragment(t, pattern_index, current, ascii);
        }
        let mut cpi = pattern_index;
        loop { cpi += 1; if !self.is_wildcard(cpi as isize) { break } }
        if cpi == self.pattern.len() {
            if self.is_trailing_space_pattern() && current != t.len() && (cpi < 2 || !is_upper_or_digit(self.pattern[cpi - 2]))
                && let Some(space) = (current..t.len()).find(|&i| t[i] == SPACE) {
                return Some(vec![space..space + 1]);
            }
            return None;
        }
        let next = self.find_next_pattern_char_occurrence(t, current, cpi, ascii);
        self.match_skipping_words(t, cpi, next, true, ascii)
    }

    fn is_trailing_space_pattern(&self) -> bool { self.is_pattern_char(SPACE, self.pattern.len() as isize - 1) }

    /// Tries each place in the text that could start the fragment for `pattern_index`.
    fn match_skipping_words(&self, t: &[u16], pattern_index: usize, current: isize, allow_special: bool, ascii: bool) -> Option<Vec<Range<usize>>> {
        let mut name_index = current;
        let mut max_found = 0;
        while name_index >= 0 {
            let ni = name_index as usize;
            let fragment = if self.seems_like_fragment_start(t, pattern_index, ni) { self.max_matching_fragment(t, pattern_index, ni) } else { 0 };
            if fragment > max_found || (ni + fragment == t.len() && self.is_trailing_space_pattern()) {
                if !self.is_middle_match(t, pattern_index, ni) { max_found = fragment; }
                if let Some(r) = self.match_inside_fragment(t, pattern_index, ni, ascii, fragment) { return Some(r) }
            }
            let next = self.find_next_pattern_char_occurrence(t, ni + 1, pattern_index, ascii);
            name_index = if allow_special { next } else { self.check_for_special_chars(t, ni + 1, next, pattern_index) };
        }
        None
    }

    fn find_next_pattern_char_occurrence(&self, t: &[u16], start: usize, pattern_index: usize, ascii: bool) -> isize {
        if !self.is_pattern_char(STAR, pattern_index as isize - 1) && !self.is_word_sep[pattern_index] {
            self.index_of_word_start(t, pattern_index, start, ascii)
        } else {
            self.index_of_ignore_case(t, start, self.pattern[pattern_index], pattern_index, ascii)
        }
    }

    fn check_for_special_chars(&self, t: &[u16], start: usize, end: isize, pattern_index: usize) -> isize {
        if end < 0 || (end as usize) < start { return -1 }
        let between = &t[start..end as usize];
        // Pattern humps may match in words separated by these characters; lower case ones may not.
        if !self.has_separators && !self.has_humps && between.iter().any(|c| self.ignored_separators.contains(c)) { return -1 }
        // A typed dot doesn't skip other dots between humps, but one pattern dot may match several.
        if self.has_dots && !self.is_pattern_char(DOT, pattern_index as isize - 1) && between.contains(&DOT) { return -1 }
        end
    }

    fn seems_like_fragment_start(&self, t: &[u16], pattern_index: usize, next: usize) -> bool {
        !self.is_upper[pattern_index] || is_upper(t[next]) || is_word_starting_at(t, next) || (!self.has_humps && self.ignore_case)
    }

    fn match_pattern_char(&self, c: u16, pattern_char: u16, pattern_index: usize) -> bool {
        pattern_char == c || (self.ignore_case && (self.pattern_lower[pattern_index] == c || self.pattern_upper[pattern_index] == c))
    }

    fn match_fragment(&self, t: &[u16], pattern_index: usize, current: usize, ascii: bool) -> Option<Vec<Range<usize>>> {
        let fragment = self.max_matching_fragment(t, pattern_index, current);
        if fragment == 0 { None } else { self.match_inside_fragment(t, pattern_index, current, ascii, fragment) }
    }

    fn max_matching_fragment(&self, t: &[u16], pattern_index: usize, current: usize) -> usize {
        if !self.is_first_char_matching(t, current, pattern_index) { return 0 }
        let mut i = 1;
        while current + i < t.len() && pattern_index + i < self.pattern.len() {
            let c = t[current + i];
            if !self.match_pattern_char(c, self.pattern[pattern_index + i], pattern_index + i) {
                if self.is_skipping_digit_between_pattern_digits(c, pattern_index + i) { return 0 }
                break;
            }
            i += 1;
        }
        i
    }

    fn is_skipping_digit_between_pattern_digits(&self, c: u16, pattern_index: usize) -> bool {
        is_digit(self.pattern[pattern_index]) && is_digit(self.pattern[pattern_index - 1]) && is_digit(c)
    }

    /// The longest fragment matching the pattern is found: tries better camel humps, then the
    /// longest prefix that lets the rest of the pattern match.
    fn match_inside_fragment(&self, t: &[u16], pattern_index: usize, current: usize, ascii: bool, fragment: usize) -> Option<Vec<Range<usize>>> {
        // An exact middle match must be at least 3 long, to keep out irrelevant matches.
        let min_fragment = if self.is_middle_match(t, pattern_index, current) { 3 } else { 1 };
        self.improve_camel_humps(t, pattern_index, current, ascii, fragment, min_fragment)
            .or_else(|| self.find_longest_matching_prefix(t, pattern_index, current, ascii, fragment, min_fragment))
    }

    fn is_middle_match(&self, t: &[u16], pattern_index: usize, current: usize) -> bool {
        self.is_pattern_char(STAR, pattern_index as isize - 1) && !self.is_wildcard(pattern_index as isize + 1)
            && is_letter_or_digit(t[current]) && !is_word_starting_at(t, current)
    }

    fn find_longest_matching_prefix(&self, t: &[u16], pattern_index: usize, current: usize, ascii: bool, fragment: usize, min_fragment: usize) -> Option<Vec<Range<usize>>> {
        if pattern_index + fragment >= self.pattern.len() { return Some(vec![current..current + fragment]) }
        // The longest fragment may not let the rest match: then shorter ones are tried.
        let mut len = fragment;
        while len >= min_fragment || (len > 0 && self.is_wildcard((pattern_index + len) as isize)) {
            let ranges = if self.is_wildcard((pattern_index + len) as isize) {
                self.match_wildcards(t, pattern_index + len, (current + len) as isize, ascii)
            } else {
                let next = self.find_next_pattern_char_occurrence(t, current + len + 1, pattern_index + len, ascii);
                let next = self.check_for_special_chars(t, current + len, next, pattern_index + len);
                if next >= 0 { self.match_skipping_words(t, pattern_index + len, next, false, ascii) } else { None }
            };
            if let Some(r) = ranges { return Some(prepend_range(r, current, len)) }
            len -= 1;
        }
        None
    }

    /// For "CU" in "CurrentUser", the prefix "Cu" matches, but an upper case "U" further on matches
    /// better.
    fn improve_camel_humps(&self, t: &[u16], pattern_index: usize, current: usize, ascii: bool, max_fragment: usize, min_fragment: usize) -> Option<Vec<Range<usize>>> {
        for i in min_fragment..max_fragment {
            if self.is_upper[pattern_index + i] && self.pattern[pattern_index + i] != t[current + i] {
                let next_word = self.index_of_word_start(t, pattern_index + i, current + i, ascii);
                if let Some(r) = self.match_wildcards(t, pattern_index + i, next_word, ascii) { return Some(prepend_range(r, current, i)) }
            }
        }
        None
    }

    fn is_first_char_matching(&self, t: &[u16], current: usize, pattern_index: usize) -> bool {
        if current >= t.len() { return false }
        let pc = self.pattern[pattern_index];
        if !self.match_pattern_char(t[current], pc, pattern_index) { return false }
        // The text's first character, not the one at `current` (Jewel's quirk, kept).
        !(self.options == MatchingCaseSensitivity::FirstLetter
            && (pattern_index == 0 || (pattern_index == 1 && self.is_wildcard(0)))
            && (is_upper(pc) || is_lower(pc))
            && is_upper(pc) != is_upper(t[0]))
    }

    fn is_wildcard(&self, i: isize) -> bool {
        i >= 0 && (i as usize) < self.pattern.len() && matches!(self.pattern[i as usize], STAR | SPACE)
    }

    fn is_pattern_char(&self, c: u16, i: isize) -> bool { i >= 0 && (i as usize) < self.pattern.len() && self.pattern[i as usize] == c }

    fn index_of_word_start(&self, t: &[u16], pattern_index: usize, start: usize, ascii: bool) -> isize {
        let p = self.pattern[pattern_index];
        if start >= t.len() || (self.has_humps && self.is_lower[pattern_index] && !(pattern_index > 0 && self.is_word_sep[pattern_index - 1])) {
            return -1;
        }
        let special = !is_letter_or_digit(p);
        let mut from = start;
        loop {
            let i = self.index_of_ignore_case(t, from, p, pattern_index, ascii);
            if i < 0 { return -1 }
            if special || is_word_starting_at(t, i as usize) { return i }
            from = i as usize + 1;
        }
    }

    fn index_of_ignore_case(&self, t: &[u16], from: usize, p: u16, pattern_index: usize, ascii: bool) -> isize {
        if ascii && p < 128 {
            let (pu, pl) = (self.pattern_upper[pattern_index], self.pattern_lower[pattern_index]);
            return (from..t.len()).find(|&i| t[i] == pu || t[i] == pl).map_or(-1, |i| i as isize);
        }
        (from..t.len()).find(|&i| eq_char(p, t[i], true)).map_or(-1, |i| i as isize)
    }
}

/// `prependRange`: `from..from + len` before `ranges`, or joined with the first range when it starts
/// right after it, in which case the joined range goes to the end of the list (Jewel's order).
fn prepend_range(ranges: Vec<Range<usize>>, from: usize, len: usize) -> Vec<Range<usize>> {
    match ranges.first() {
        Some(head) if head.start == from + len => {
            let joined = from..head.end;
            let mut out: Vec<Range<usize>> = ranges[1..].to_vec();
            out.push(joined);
            out
        }
        _ => { let mut out = vec![from..from + len]; out.extend(ranges); out }
    }
}

fn is_upper_or_digit(c: u16) -> bool { is_upper(c) || is_digit(c) }
fn is_ascii(t: &[u16]) -> bool { t.iter().all(|&c| c < 128) }

/// `isWordStartingAt`, after IntelliJ's `NameUtilCore.isWordStart`: whether a word starts at `index`.
fn is_word_starting_at(t: &[u16], index: usize) -> bool {
    let cur = t[index];
    // Kotlin reads a missing previous character as (-1).toChar(), U+FFFF.
    let prev = if index > 0 { t[index - 1] } else { 0xFFFF };
    if is_upper(cur) {
        if is_upper(prev) {
            // Not in the middle of an all-caps word.
            return index + 1 < t.len() && is_lower(t[index + 1]);
        }
        return true;
    }
    if is_digit(cur) { return true }
    if !is_letter(cur) { return false }
    // Every ideograph is a word of its own.
    if is_ideographic(cur) { return true }
    index == 0 || !is_letter_or_digit(prev) || is_hard_coded_word_start(t, index) || is_kana_break(cur, prev)
}

/// `isHardCodedWordStart`: "ln" followed by a word start or the end.
fn is_hard_coded_word_start(t: &[u16], i: usize) -> bool {
    t[i] == b'l' as u16 && i + 1 < t.len() && t[i + 1] == b'n' as u16 && (t.len() == i + 2 || is_word_starting_at(t, i + 2))
}

fn maybe_kana(c: u16) -> bool { (0x3040..=0x3358).contains(&c) || (0xFF66..=0xFF9D).contains(&c) }

/// `isKanaBreakFrom`: a change between Hiragana or Katakana and another script that isn't Common.
fn is_kana_break(cur: u16, prev: u16) -> bool {
    if !maybe_kana(cur) && !maybe_kana(prev) { return false }
    let (cs, ps) = (script(cur), script(prev));
    let kana = |s| s == Script::Hiragana || s == Script::Katakana;
    ps != cs && (kana(cs) || kana(ps)) && ps != Script::Common && cs != Script::Common
}

#[cfg(test)]
mod tests;
