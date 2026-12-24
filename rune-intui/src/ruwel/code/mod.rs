//! Colours for source code, as Jewel's standalone theme has them (`code/highlighting/` in
//! jewel-int-ui-standalone): [`SimpleCodeHighlighter`] with its rules, its twelve languages and its colours
//! for light and dark themes.
//!
//! A [`LanguageGrammar`] is a list of rules, each a regular expression and what its groups are. The rule
//! that matches first in the text wins, and of two at the same place the first in the list. The rules in
//! `grammars.rs` are Jewel's own, written there by `./gradlew dumpCodeHighlighting` in `jewel-oracle`, and
//! `regex.rs` reads them as Java does.
//!
//! An app with a highlighter of its own implements [`CodeHighlighter`].

mod grammars;
mod regex;
#[cfg(test)]
mod tests;

use std::ops::Range;
use std::sync::{Arc, OnceLock};

use regex::{Machine, Regex};
pub use regex::PatternError;
use rune::Color;

/// Gives source code its colours.
pub trait CodeHighlighter {
    /// The colours of `code`. `language` is what a Markdown code block says after its fence, such as
    /// `kotlin`. Code in a language that the highlighter doesn't know has none.
    ///
    /// `before` is what this highlighter gave for an earlier version of the code, or for any other. It can
    /// save the work on the part that is the same, and never changes the result.
    fn highlight(&self, code: &str, language: &str, before: Option<&HighlightedCode>) -> HighlightedCode;
}

/// How a piece of code looks. Without a colour, it has the one of the text around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CodeStyle { pub color: Option<Color>, pub bold: bool, pub italic: bool }

/// A piece of code, in bytes, and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeSpan { pub range: Range<usize>, pub style: CodeStyle }

/// Code with its colours.
#[derive(Clone, Debug, Default)]
pub struct HighlightedCode {
    code: String,
    spans: Vec<CodeSpan>,
    /// The places to go on from when the code changes, and the grammar and colours they are for.
    places: Vec<Place>,
    from: Option<(Arc<Grammar>, SyntaxHighlightColors)>,
}

/// A place between two tokens.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: usize,
    /// The spans before it.
    spans: usize,
    /// How far into the code the matcher had read, and the steps it had taken.
    read: usize,
    steps: usize,
}

impl HighlightedCode {
    /// Code with the spans given, in the order of the text. For a highlighter other than Ruwel's.
    pub fn new(code: impl Into<String>, spans: Vec<CodeSpan>) -> HighlightedCode {
        HighlightedCode { code: code.into(), spans, ..HighlightedCode::default() }
    }
    pub fn code(&self) -> &str { &self.code }
    /// The pieces that have a style of their own. The rest looks like the text around it.
    pub fn spans(&self) -> &[CodeSpan] { &self.spans }
}

/// What a piece of code is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenType {
    Keyword,
    /// A built-in or primitive type.
    Type,
    Constant,
    FunctionCall,
    String,
    Comment,
    Number,
    /// A well-known function or name of the language's library.
    Builtin,
    /// A key in a data language, such as JSON.
    PropertyKey,
    Operator,
}

/// The colour of each [`TokenType`], or none for the colour of the text. Keywords are also bold, and
/// constants, comments and built-in names italic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyntaxHighlightColors {
    pub keyword: Option<Color>,
    pub type_name: Option<Color>,
    pub constant: Option<Color>,
    pub function_call: Option<Color>,
    pub string: Option<Color>,
    pub comment: Option<Color>,
    pub number: Option<Color>,
    pub builtin: Option<Color>,
    pub property_key: Option<Color>,
    pub operator: Option<Color>,
}

impl SyntaxHighlightColors {
    /// The colours of IntelliJ's Light scheme.
    pub fn light() -> SyntaxHighlightColors { grammars::LIGHT.into() }

    /// The colours of IntelliJ's Dark scheme.
    pub fn dark() -> SyntaxHighlightColors { grammars::DARK.into() }

    /// How a token looks.
    pub fn style(&self, token: TokenType) -> CodeStyle {
        let color = match token {
            TokenType::Keyword => self.keyword,
            TokenType::Type => self.type_name,
            TokenType::Constant => self.constant,
            TokenType::FunctionCall => self.function_call,
            TokenType::String => self.string,
            TokenType::Comment => self.comment,
            TokenType::Number => self.number,
            TokenType::Builtin => self.builtin,
            TokenType::PropertyKey => self.property_key,
            TokenType::Operator => self.operator,
        };
        let italic = matches!(token, TokenType::Constant | TokenType::Comment | TokenType::Builtin);
        CodeStyle { color, bold: token == TokenType::Keyword, italic }
    }
}

/// From `0xRRGGBB`, in the order of the fields.
impl From<[Option<u32>; 10]> for SyntaxHighlightColors {
    fn from(colors: [Option<u32>; 10]) -> SyntaxHighlightColors {
        let [keyword, type_name, constant, function_call, string, comment, number, builtin, property_key, operator] =
            colors.map(|c| c.map(Color::srgb));
        SyntaxHighlightColors { keyword, type_name, constant, function_call, string, comment, number, builtin, property_key, operator }
    }
}

/// A regular expression, and what its groups are.
///
/// The expression has Java's syntax and meaning: `\w`, `\d`, `\s`, `\b` and `(?i)` are ASCII, and a
/// lookbehind can have any length. Ruwel knows the part of it that grammars use, and gives an error for the
/// rest: named groups, `\p{…}` other than `Cntrl` and `Cs`, `\G`, `\Q…\E`, and sets that intersect.
#[derive(Clone, Debug)]
pub struct TokenRule { regex: Regex, groups: Vec<(usize, TokenType)> }

impl TokenRule {
    /// `groups` are the groups that are tokens, by their numbers. 0 is the whole match.
    pub fn new(pattern: &str, groups: &[(usize, TokenType)]) -> Result<TokenRule, PatternError> {
        Ok(TokenRule { regex: Regex::new(pattern)?, groups: groups.to_vec() })
    }
}

#[derive(Debug)]
struct Grammar {
    names: Vec<String>,
    rules: Vec<TokenRule>,
    /// The rules that can match at each ASCII character, and at any other.
    starts: Vec<Vec<usize>>,
}

/// The rules of one language. A clone shares them.
#[derive(Clone, Debug)]
pub struct LanguageGrammar(Arc<Grammar>);

impl LanguageGrammar {
    /// `names` are the names of the language in lower case, as a code block gives them.
    pub fn new(names: &[&str], rules: Vec<TokenRule>) -> LanguageGrammar {
        let starts = (0..129u32).map(|c| {
            let c = char::from_u32(c).filter(char::is_ascii).unwrap_or('\u{80}');
            (0..rules.len()).filter(|&i| rules[i].regex.can_start(c)).collect()
        }).collect();
        LanguageGrammar(Arc::new(Grammar { names: names.iter().map(|n| n.to_string()).collect(), rules, starts }))
    }

    /// Jewel's grammar for a language: C, CSS, HTML, Java, JavaScript, JSON, JSX, Kotlin, Python, SQL,
    /// shell or YAML, by any of the names that Jewel knows.
    pub fn built_in(name: &str) -> Option<LanguageGrammar> {
        static READY: [OnceLock<LanguageGrammar>; grammars::GRAMMARS.len()] = [const { OnceLock::new() }; grammars::GRAMMARS.len()];
        let i = grammars::GRAMMARS.iter().position(|g| g.0.contains(&name))?;
        Some(READY[i].get_or_init(|| {
            let (names, rules) = grammars::GRAMMARS[i];
            // A test checks that Ruwel knows every one of these patterns.
            LanguageGrammar::new(names, rules.iter().filter_map(|(pattern, groups)| TokenRule::new(pattern, groups).ok()).collect())
        }).clone())
    }
}

/// Jewel's highlighter: colours the languages of [`LanguageGrammar::built_in`], and any more it is given.
#[derive(Clone, Debug)]
pub struct SimpleCodeHighlighter { colors: SyntaxHighlightColors, more: Vec<LanguageGrammar> }

impl SimpleCodeHighlighter {
    pub fn new(colors: SyntaxHighlightColors) -> SimpleCodeHighlighter { SimpleCodeHighlighter { colors, more: Vec::new() } }

    /// Adds languages. One with the name of a built-in language goes before it.
    pub fn with_grammars(mut self, grammars: impl IntoIterator<Item = LanguageGrammar>) -> Self {
        self.more.extend(grammars);
        self
    }

    /// The grammar for what a code block says, without its last words when they aren't in the name, as in
    /// `kotlin title="Main.kt"`.
    fn grammar(&self, language: &str) -> Option<Arc<Grammar>> {
        let language = language.trim().to_lowercase();
        let ends = std::iter::once(language.len()).chain(language.rmatch_indices(' ').map(|(i, _)| i));
        ends.map(|end| &language[..end]).find_map(|name| {
            let more = self.more.iter().find(|g| g.0.names.iter().any(|n| n == name)).cloned();
            more.or_else(|| LanguageGrammar::built_in(name)).map(|g| g.0)
        })
    }
}

impl CodeHighlighter for SimpleCodeHighlighter {
    fn highlight(&self, code: &str, language: &str, before: Option<&HighlightedCode>) -> HighlightedCode {
        let Some(grammar) = self.grammar(language) else { return HighlightedCode::new(code, Vec::new()) };
        let before = before.filter(|b| b.from.as_ref().is_some_and(|(g, colors)| Arc::ptr_eq(g, &grammar) && *colors == self.colors));
        tokenize(code, grammar, self.colors, before).0
    }
}

/// The steps that the matcher can take on a code, before the rest of it stays without colours: some, and
/// more for each byte. Real code takes some 20 a byte.
fn most_steps(bytes: usize) -> usize { 2_000_000 + 200 * bytes }

/// Colours `code`, and says where it began: past the part that is the same as `before`, as far as the
/// matcher had read no further than that part.
fn tokenize(code: &str, grammar: Arc<Grammar>, colors: SyntaxHighlightColors, before: Option<&HighlightedCode>) -> (HighlightedCode, usize) {
    let (mut spans, mut places) = (Vec::new(), Vec::new());
    let mut at = 0;
    let most = most_steps(code.len());
    let mut machine = Machine::new(most);
    if let Some(before) = before {
        let same = before.code.bytes().zip(code.bytes()).take_while(|(a, b)| a == b).count();
        let known = before.places.partition_point(|place| place.read <= same && place.steps <= most);
        if let Some(place) = known.checked_sub(1).map(|i| before.places[i]) {
            places.extend_from_slice(&before.places[..known]);
            spans.extend_from_slice(&before.spans[..place.spans]);
            (at, machine.read, machine.steps) = (place.at, place.read, most - place.steps);
        }
    }
    let start = at;
    'text: while let Some(c) = code[at..].chars().next() {
        machine.read = machine.read.max(at + c.len_utf8());
        for &i in &grammar.starts[(c as usize).min(128)] {
            let rule = &grammar.rules[i];
            let found = match rule.regex.match_at(code, at, &mut machine) {
                Ok(Some(found)) => found,
                Ok(None) => continue,
                Err(regex::TooLong) => break 'text,
            };
            for &(group, token) in &rule.groups {
                if let Some(Some(range)) = found.get(group) && !range.is_empty() {
                    spans.push(CodeSpan { range: range.clone(), style: colors.style(token) });
                }
            }
            let Some(end) = found[0].as_ref().map(|all| all.end).filter(|&end| end > at) else { break };
            at = end;
            places.push(Place { at, spans: spans.len(), read: machine.read, steps: most - machine.steps });
            continue 'text;
        }
        at += c.len_utf8();
    }
    (HighlightedCode { code: code.into(), spans, places, from: Some((grammar, colors)) }, start)
}
