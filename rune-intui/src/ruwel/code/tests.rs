use super::*;
use serde_json::Value;

const TOKENS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/jewel_code/tokens.json");
const ALL: [TokenType; 10] = [TokenType::Keyword, TokenType::Type, TokenType::Constant, TokenType::FunctionCall, TokenType::String,
                              TokenType::Comment, TokenType::Number, TokenType::Builtin, TokenType::PropertyKey, TokenType::Operator];

/// A colour for each token type, which tells them apart.
fn colors() -> SyntaxHighlightColors { std::array::from_fn(|i| Some(i as u32)).into() }
fn highlighter() -> SimpleCodeHighlighter { SimpleCodeHighlighter::new(colors()) }

/// The tokens of a code, each as its text and its type.
fn tokens<'a>(code: &'a str, highlighted: &HighlightedCode) -> Vec<(&'a str, TokenType)> {
    let token = |style| ALL.into_iter().find(|t| colors().style(*t) == style).expect("a token's style");
    highlighted.spans().iter().map(|s| (&code[s.range.clone()], token(s.style))).collect()
}
fn grammar(rules: &[(&str, &[(usize, TokenType)])]) -> LanguageGrammar {
    LanguageGrammar::new(&["test"], rules.iter().map(|(pattern, groups)| TokenRule::new(pattern, groups).unwrap()).collect())
}
fn with(rules: &[(&str, &[(usize, TokenType)])], code: &str) -> HighlightedCode {
    highlighter().with_grammars([grammar(rules)]).highlight(code, "test", None)
}

fn cases() -> Vec<(String, String, Value)> {
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(TOKENS).unwrap()).unwrap();
    doc.as_array().unwrap().iter().map(|c| (c[0].as_str().unwrap().into(), c[1].as_str().unwrap().into(), c[2].clone())).collect()
}

/// The samples and the random pieces of them have the tokens that Jewel finds, in all its languages.
#[test]
fn every_piece_of_code_has_jewels_tokens() {
    let mut wrong = Vec::new();
    for (language, code, jewel) in cases() {
        let mut units = vec![0; code.len() + 1];
        let mut at = 0;
        for (i, c) in code.char_indices() { units[i] = at; at += c.len_utf16() }
        units[code.len()] = at;
        let of = |style| ALL.iter().position(|t| colors().style(*t) == style).unwrap();
        let ruwel = highlighter().highlight(&code, &language, None);
        let ruwel: Vec<usize> = ruwel.spans().iter().flat_map(|s| [units[s.range.start], units[s.range.end], of(s.style)]).collect();
        let jewel: Vec<usize> = jewel.as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as usize).collect();
        if ruwel != jewel {
            let at = ruwel.chunks(3).zip(jewel.chunks(3)).position(|(a, b)| a != b).unwrap_or(ruwel.len().min(jewel.len()) / 3) * 3;
            wrong.push(format!("{language} {code:?}: Ruwel {:?}, Jewel {:?}", ruwel.get(at..at + 3), jewel.get(at..at + 3)));
        }
    }
    assert!(wrong.is_empty(), "{} pieces differ from Jewel; the first:\n{}", wrong.len(), wrong[..wrong.len().min(5)].join("\n"));
}

/// No rule of Jewel's is left out, as `built_in` would do with a pattern that Ruwel doesn't know.
#[test]
fn ruwel_knows_all_of_jewels_patterns() {
    for (names, rules) in grammars::GRAMMARS {
        for (pattern, groups) in rules {
            if let Err(error) = TokenRule::new(pattern, groups) { panic!("{}: {error:?} in {pattern}", names[0]) }
        }
    }
}

#[test]
fn a_pattern_that_ruwel_does_not_know_is_an_error() {
    for (pattern, at) in [("(?<name>a)", 3), (r"a\p{L}", 3), (r"\Ga", 2), (r"\Qa\E", 2), ("[a-z&&[^b]]", 6), ("a{2", 3), ("a{3,2}", 5), ("a{1001}", 6),
                          ("(a", 2), ("a)", 1), ("[a", 2), ("*a", 1), (r"(a)\2", 4), ("[z-a]", 4), (r"\x{110000}", 2), ("a\\", 2), (r"\k<a>", 2),
                          (r"\x+1", 2), (r"\u+123", 2), (r"\x{+1}", 2), ("(?:(?:ab){1000}){1000}", 22), ("(?:(?:){1000}){1000}", 20)] {
        let error = TokenRule::new(pattern, &[]).expect_err(pattern);
        assert_eq!(error.at, at, "{pattern}: {}", error.message);
    }
}

/// Inside a group, `\1` is what the group had the time before, and a repeat goes on after a time around
/// that reads nothing. The places are those of Java's engine.
#[test]
fn repeated_groups_are_where_java_has_them() {
    for (pattern, code, places) in [
        (r"(?:.(a\1?))+(;)", "xaxa;", &[(3, 4), (4, 5)][..]),
        (r"(a|b\1)+(;)", "aba;", &[(1, 3), (3, 4)]),
        (r"(?:a?|(b)){2,}+(b)", "ab", &[(1, 2)]),
        (r"(\1x|a[ab]*){2}", "ababx", &[(2, 5)]),
    ] {
        let found = with(&[(pattern, &[(1, TokenType::Keyword), (2, TokenType::String)])], code);
        assert_eq!(found.spans().iter().map(|s| (s.range.start, s.range.end)).collect::<Vec<_>>(), places, "{pattern}");
    }
}

/// The highlighting of a text that grows and changes, at each step from the one before, is the one of the
/// whole text. The steps add a character or some, and also begin and end comments and strings.
#[test]
fn changed_code_has_the_same_colours_as_new_code() {
    let highlighter = highlighter();
    for (language, code, _) in cases() {
        let mut before = None;
        let ends = (0..=code.len()).filter(|&i| code.is_char_boundary(i)).step_by(1 + code.len() / 12);
        let texts = ends.map(|end| code[..end].to_string()).chain(["/*", "*/", "\"", "'", "\n", "x"].map(|more| format!("{code}{more}")));
        // And back to a shorter one, and one with another start.
        for text in texts.chain([code[..code.floor_char_boundary(code.len() / 2)].to_string(), format!("\"{code}")]) {
            let new = highlighter.highlight(&text, &language, None);
            let changed = highlighter.highlight(&text, &language, before.as_ref());
            assert_eq!(changed.spans(), new.spans(), "{language}: {text:?}");
            before = Some(changed);
        }
    }
}

/// A line more begins near the end, whatever the length of the code before it.
#[test]
fn a_line_more_highlights_only_the_end() {
    let kotlin = LanguageGrammar::built_in("kotlin").unwrap().0;
    let code = "val name = \"text\" // comment\n".repeat(1000);
    let before = tokenize(&code, kotlin.clone(), colors(), None).0;
    let longer = format!("{code}fun main() {{}}\n");
    let (after, from) = tokenize(&longer, kotlin, colors(), Some(&before));
    assert!(code.len() - from < 60, "began {} bytes before the end", code.len() - from);
    assert_eq!(&tokens(&longer, &after)[3000..], [("fun", TokenType::Keyword), ("main", TokenType::FunctionCall)]);
}

/// Another language or other colours don't take over what was there.
#[test]
fn code_from_another_highlighter_is_not_taken_over() {
    let code = "val a = 1";
    let kotlin = highlighter().highlight(code, "kotlin", None);
    assert_eq!(highlighter().highlight(code, "json", Some(&kotlin)).spans(), highlighter().highlight(code, "json", None).spans());
    let dark = SimpleCodeHighlighter::new(SyntaxHighlightColors::dark());
    assert_eq!(dark.highlight(code, "kotlin", Some(&kotlin)).spans(), dark.highlight(code, "kotlin", None).spans());
}

/// A token of 1 MB takes no more of the thread's stack than a short one. Tests run on 2 MB.
#[test]
fn a_very_long_token_is_a_token() {
    let long = "a\\\"b ".repeat(200_000);
    for (language, code) in [("kotlin", format!("/*{long}*/")), ("kotlin", format!("\"{long}\"")), ("javascript", format!("`{long}`")), ("yaml", format!("'{long}'"))] {
        let highlighted = highlighter().highlight(&code, language, None);
        assert_eq!(highlighted.spans().len(), 1, "{language}");
        assert_eq!(highlighted.spans()[0].range, 0..code.len(), "{language}");
    }
}

/// A pattern that takes forever stops, and the code before it keeps its colours. The limit is for all of
/// the code: many places that take long each stop as one does.
#[test]
fn code_that_takes_too_long_stays_plain_from_there() {
    let rules: &[(&str, &[(usize, TokenType)])] = &[("(?:a+)+b", &[(0, TokenType::String)]), ("x", &[(0, TokenType::Keyword)])];
    let bad = "a".repeat(40);
    assert_eq!(tokens("x", &with(rules, &format!("x {bad} x"))), [("x", TokenType::Keyword)]);
    // Each of these takes some 20,000 steps on its own.
    let many = "x aaaaaaaaaaaaa ".repeat(2000);
    let highlighted = with(rules, &many);
    let found = highlighted.spans().len();
    assert!((1..1000).contains(&found), "{found} of 2000 before the limit");
    // Nor does highlighting again from there give it more steps.
    let again = highlighter().with_grammars([grammar(rules)]);
    let first = again.highlight(&many, "test", None);
    assert_eq!(again.highlight(&many, "test", Some(&first)).spans().len(), found);
}

/// Jewel's `SimpleCodeHighlighterTest`: names in any case, their other names, and the words after them.
#[test]
fn a_language_is_found_by_what_the_block_says() {
    let keyword = |language: &str| tokens("val a", &highlighter().highlight("val a", language, None)).first().map(|t| t.1);
    for language in ["kotlin", "Kotlin", " kt ", "kts title=\"Main.kt\" {1,3}", "kotlin  x"] {
        assert_eq!(keyword(language), Some(TokenType::Keyword), "{language}");
    }
    for language in ["", " ", "klingon", "kotlinx", "title kotlin"] { assert_eq!(keyword(language), None, "{language}") }
}

#[test]
fn an_added_grammar_goes_before_a_built_in_one() {
    let mine = LanguageGrammar::new(&["kotlin"], vec![TokenRule::new("a", &[(0, TokenType::Number)]).unwrap()]);
    let highlighted = highlighter().with_grammars([mine]).highlight("val a", "kotlin", None);
    // The `a` of `val` too: the rule asks for no word.
    assert_eq!(tokens("val a", &highlighted), [("a", TokenType::Number), ("a", TokenType::Number)]);
}

/// Jewel's `styleFor`, and IntelliJ's Light scheme.
#[test]
fn tokens_look_as_in_intellij() {
    let light = SyntaxHighlightColors::light();
    assert_eq!(light.style(TokenType::Keyword), CodeStyle { color: Some(Color::srgb(0x0033B3)), bold: true, italic: false });
    assert_eq!(light.style(TokenType::Comment), CodeStyle { color: Some(Color::srgb(0x8C8C8C)), bold: false, italic: true });
    assert_eq!(light.style(TokenType::Builtin), CodeStyle { color: None, bold: false, italic: true });
    assert_eq!(SyntaxHighlightColors::dark().style(TokenType::String), CodeStyle { color: Some(Color::srgb(0x6AAB73)), bold: false, italic: false });
}
