use super::*;
use serde_json::Value;

const MATCHES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/jewel_search/matches.json");

fn options(o: &Value) -> Box<dyn Fn(&str) -> SpeedSearchMatcher> {
    let o = o.clone();
    if o["kind"] == "exact" {
        let ignore = o["ignore_case"].as_bool().unwrap();
        return Box::new(move |p| SpeedSearchMatcher::exact_substring(p, ignore));
    }
    let from = o["from_beginning"].as_bool().unwrap();
    let sens = match o["sensitivity"].as_str().unwrap() {
        "None" => MatchingCaseSensitivity::None, "FirstLetter" => MatchingCaseSensitivity::FirstLetter,
        "All" => MatchingCaseSensitivity::All, s => panic!("sensitivity {s}"),
    };
    let sep = o["ignored_separators"].as_str().unwrap().to_string();
    Box::new(move |p| SpeedSearchMatcher::pattern(p, from, sens, &sep))
}

/// Every text matched with every pattern under every option gives Jewel's result, in UTF-16 units:
/// the ranges `./gradlew dumpSpeedSearch` recorded, or no match where it recorded none.
#[test]
fn every_corpus_case_matches_jewel() {
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(MATCHES).unwrap()).unwrap();
    let texts: Vec<&str> = doc["texts"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let patterns: Vec<&str> = doc["patterns"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let opts = doc["options"].as_array().unwrap();
    let mut expected = std::collections::HashMap::new();
    for c in doc["cases"].as_array().unwrap() {
        let c = c.as_array().unwrap();
        let r: Vec<usize> = c[3].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let ranges: Vec<Range<usize>> = r.chunks(2).map(|p| p[0]..p[1]).collect();
        expected.insert((c[0].as_u64().unwrap() as usize, c[1].as_u64().unwrap() as usize, c[2].as_u64().unwrap() as usize), ranges);
    }
    let (mut wrong, mut total) = (vec![], 0);
    for (oi, o) in opts.iter().enumerate() {
        let make = options(o);
        for (pi, p) in patterns.iter().enumerate() {
            let m = make(p);
            for (ti, t) in texts.iter().enumerate() {
                total += 1;
                let got = m.matches_units(&units(t));
                let want = expected.get(&(ti, pi, oi)).cloned();
                if got != want { wrong.push(format!("{o} {p:?} in {t:?}: Jewel {want:?}, Ruwel {got:?}")); }
            }
        }
    }
    assert!(total > 10_000, "{total} cases");
    assert!(wrong.is_empty(), "{} of {total} cases differ from Jewel; the first:\n{}", wrong.len(), wrong.iter().take(15).cloned().collect::<Vec<_>>().join("\n"));
}

// Jewel's own tests (`foundation/src/test/kotlin/org/jetbrains/jewel/foundation/search/`), one to
// one, with their names. Their texts are ASCII, so byte ranges equal Jewel's UTF-16 ranges. Kotlin's
// `matches(null)` is the empty text here: a `&str` can't be null, and both give no match.

fn pm(p: &str) -> SpeedSearchMatcher { SpeedSearchMatcher::pattern(p, false, MatchingCaseSensitivity::None, "") }
fn pm_case(p: &str, c: MatchingCaseSensitivity) -> SpeedSearchMatcher { SpeedSearchMatcher::pattern(p, false, c, "") }
fn pm_sep(p: &str, sep: &str) -> SpeedSearchMatcher { SpeedSearchMatcher::pattern(p, false, MatchingCaseSensitivity::None, sep) }
fn ex(p: &str, ignore_case: bool) -> SpeedSearchMatcher { SpeedSearchMatcher::exact_substring(p, ignore_case) }
fn hit(m: &SpeedSearchMatcher, t: &str) -> Vec<Range<usize>> {
    match m.matches(t) { MatchResult::Match(r) => r, MatchResult::NoMatch => panic!("{m:?} doesn't match {t:?}") }
}
fn miss(m: &SpeedSearchMatcher, t: &str) { assert_eq!(m.matches(t), MatchResult::NoMatch, "{m:?} matches {t:?}") }

mod pattern_speed_search_matcher_test {
    use super::*;
    use MatchingCaseSensitivity::{All, FirstLetter};

    #[test] fn should_return_null_for_blank_pattern() { miss(&pm(" "), "Some text") }
    #[test] fn should_return_null_for_null_text() { miss(&pm("abc"), "") }
    #[test] fn should_return_null_for_blank_text() { miss(&pm("abc"), ""); miss(&pm("abc"), " ") }
    #[test] fn should_return_null_when_pattern_not_found() { miss(&pm("xyz"), "abcdef") }
    #[test] fn should_find_pattern_at_beginning_of_text_without_wildcard() { assert_eq!(hit(&pm("ab"), "abcdef"), [0..2]) }
    #[test] fn should_only_return_the_first_occurrence_of_the_pattern() { assert_eq!(hit(&pm("eye"), "an eye for an eye"), [3..6]) }
    #[test] fn should_only_return_the_first_occurrence_of_the_pattern_without_matching_pattern() { assert_eq!(hit(&pm("eye"), "an Eye for an eye"), [3..6]) }
    #[test]
    fn should_find_pattern_at_beginning_of_text() {
        let m = SpeedSearchMatcher::pattern("ab", true, MatchingCaseSensitivity::None, "");
        assert_eq!(hit(&m, "abcdef"), [0..2]);
        miss(&m, "aabcdef");
    }
    #[test] fn should_find_exact_pattern_in_the_middle() { assert_eq!(hit(&pm("CD"), "abCDef"), [2..4]) }
    #[test] fn should_find_pattern_at_end_of_text() { assert_eq!(hit(&pm("EF"), "abcdEF"), [4..6]) }
    #[test] fn should_find_pattern_with_case_insensitivity_by_default() { assert_eq!(hit(&pm("CD"), "abCDef"), [2..4]) }
    #[test] fn should_not_find_pattern_with_all_case_sensitivity_when_case_differs() { miss(&pm_case("CD", All), "abcdef") }
    #[test] fn should_find_pattern_with_all_case_sensitivity_when_case_matches() { assert_eq!(hit(&pm_case("CD", All), "abCDef"), [2..4]) }
    #[test]
    fn all_matches_must_match_case() {
        let m = pm_case("AnEyeForAnEye", All);
        assert_eq!(hit(&m, "An Eye For An Eye"), [0..2, 3..6, 7..10, 11..13, 14..17]);
        miss(&m, "AN EYE FOR AN EYE");
        miss(&m, "an eye for an eye");
        miss(&m, "AN Eye For An Eye");
    }
    #[test] fn should_match_the_best_matching_cases() { assert_eq!(hit(&pm_case("eye", All), "An Eye For An eye"), [14..17]) }
    #[test]
    fn should_respect_first_letter_case_sensitivity() {
        let m = pm_case("AbCd", FirstLetter);
        for t in ["AbCdef", "ABCdef", "AbCDef", "ABCDef"] { assert_eq!(hit(&m, t), [0..4], "{t}") }
        for t in ["AbcdCdef", "ABcdCdef", "AbcdCDef"] { assert_eq!(hit(&m, t), [0..2, 4..6], "{t}") }
        miss(&m, "Abcdef");
        miss(&m, "abCdef");
    }
    #[test] fn should_match_camel_humps() { assert_eq!(hit(&pm("CC"), "CamelCase"), [0..1, 5..6]) }
    #[test] fn should_match_camel_humps_in_the_middle_of_text() { assert_eq!(hit(&pm("aC"), "CamelCase"), [1..2, 5..6]) }
    #[test] fn should_match_multiple_camel_humps() { assert_eq!(hit(&pm("CCN"), "CamelCaseNotation"), [0..1, 5..6, 9..10]) }
    #[test] fn should_match_across_word_separators() { assert_eq!(hit(&pm("h w"), "hello world"), [0..1, 6..7]) }
    #[test] fn should_match_number_patterns() { assert_eq!(hit(&pm("123"), "Hello 123 world"), [6..9]) }
    #[test]
    fn should_accept_any_special_character_as_word_separators() {
        for t in ["hello world", "hello(world)", "hello~world", "hello-world", "hello_world"] { hit(&pm("hewo"), t); }
    }
    #[test]
    fn should_respect_ignored_separators() {
        let m = pm_sep("hewo", "-_~");
        hit(&m, "hello world");
        hit(&m, "hello(world)");
        for t in ["hello~world", "hello-world", "hello_world"] { miss(&m, t) }
    }
    #[test]
    fn should_skip_ignored_separators_if_there_are_humps_in_the_pattern() {
        for t in ["hello world", "hello(world)", "hello~world", "hello-world", "hello_world"] { hit(&pm_sep("HeWo", "-_~"), t); }
    }
    #[test] fn should_handle_asterisk_wildcards() { assert_eq!(hit(&pm("h*d"), "hello world"), [0..1, 10..11]) }
    #[test] fn should_handle_space_wildcards() { assert_eq!(hit(&pm("H W"), "Hello World"), [0..1, 6..7]) }
    #[test]
    fn should_handle_long_patterns() {
        let text = "a".repeat(150) + &"b".repeat(150) + &"c".repeat(150);
        assert_eq!(hit(&pm(&"b".repeat(101)), &text), [150..251]);
    }
    #[test] fn should_handle_dot_characters() { assert_eq!(hit(&pm("a.b"), "a.b"), [0..3]) }
}

mod substring_speed_search_matcher_test {
    use super::*;

    #[test] fn should_return_null_for_blank_pattern() { miss(&ex(" ", true), "Some text") }
    #[test] fn should_return_null_for_null_text() { miss(&ex("pattern", true), "") }
    #[test] fn should_return_null_for_blank_text() { miss(&ex("pattern", true), ""); miss(&ex("pattern", true), " ") }
    #[test] fn should_return_null_when_pattern_not_found() { miss(&ex("xyz", true), "abcdef") }
    #[test] fn should_find_pattern_and_return_correct_range() { assert_eq!(hit(&ex("cd", true), "abcdef"), [2..4]) }
    #[test] fn should_only_return_the_first_occurrence_of_the_pattern() { assert_eq!(hit(&ex("eye", true), "an eye for an eye"), [3..6]) }
    #[test] fn should_find_pattern_at_beginning_of_text() { assert_eq!(hit(&ex("ab", true), "abcdef"), [0..2]) }
    #[test] fn should_find_pattern_at_end_of_text() { assert_eq!(hit(&ex("ef", true), "abcdef"), [4..6]) }
    #[test] fn should_find_pattern_with_ignore_case_by_default() { assert_eq!(hit(&ex("CD", true), "abcdef"), [2..4]) }
    #[test] fn should_not_find_pattern_with_case_sensitivity_enabled() { miss(&ex("CD", false), "abcdef") }
    #[test] fn should_find_pattern_with_case_sensitivity_enabled_when_case_matches() { assert_eq!(hit(&ex("CD", false), "abCDef"), [2..4]) }
    #[test] fn should_find_pattern_with_special_characters() { assert_eq!(hit(&ex("c-d", true), "abc-def"), [2..5]) }
}

mod convert_to_pattern_test {
    use super::*;
    fn conv(s: &str, from_beginning: bool) -> String { String::from_utf16(&convert_to_pattern(&units(s), from_beginning)).unwrap() }

    #[test] fn one_word_is_not_split() { assert_eq!(conv("convert", false), "*convert"); assert_eq!(conv("convert", true), "convert") }
    #[test]
    fn should_split_words_and_add_wildcards() {
        assert_eq!(conv("convertToPattern", false), "*convert*To*Pattern");
        assert_eq!(conv("convertToPattern", true), "convert*To*Pattern");
    }
    #[test]
    fn multiple_upper_cases_are_grouped_by_two() {
        assert_eq!(conv("IOSHttpRequest", false), "*IO*SHttp*Request");
        assert_eq!(conv("IOSHttpRequest", true), "IO*SHttp*Request");
    }
    #[test]
    fn should_split_digits_from_letters() {
        assert_eq!(conv("Version2Alpha", false), "*Version*2*Alpha");
        assert_eq!(conv("Version2Alpha", true), "Version*2*Alpha");
        assert_eq!(conv("123", false), "*123");
        assert_eq!(conv("123", true), "123");
    }
    #[test]
    fn should_split_digits_from_separators() {
        assert_eq!(conv("-foo_bar", false), "*-*foo*_*bar");
        assert_eq!(conv("-foo_bar", true), "-*foo*_*bar");
    }
    #[test]
    fn should_keep_blank_input_unchanged() {
        for b in [false, true] { assert_eq!(conv("", b), ""); assert_eq!(conv(" ", b), " "); }
    }
}

mod cached_speed_search_matcher_test {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn counting(invocations: Rc<Cell<u32>>) -> SpeedSearchMatcher {
        SpeedSearchMatcher::custom(move |t| {
            invocations.set(invocations.get() + 1);
            if t.contains("foo") { MatchResult::Match(vec![0..3]) } else { MatchResult::NoMatch }
        })
    }

    #[test]
    fn should_not_return_a_stale_result_after_the_text_is_mutated() {
        let m = pm("foo").cached();
        let mut text = String::from("foobar");
        assert!(m.matches(&text).is_match());
        text.clear();
        text.push_str("zzz");
        assert_eq!(m.matches(&text), MatchResult::NoMatch);
    }
    #[test]
    fn should_reuse_the_cached_result_for_equal_text_from_different_instances() {
        let n = Rc::new(Cell::new(0));
        let m = counting(n.clone()).cached();
        m.matches(&String::from("foobar"));
        m.matches(&String::from("foobar"));
        assert_eq!(n.get(), 1, "the delegate should only be consulted once for equal text");
    }
    #[test]
    fn should_reuse_the_cached_result_for_equal_strings() {
        let n = Rc::new(Cell::new(0));
        let m = counting(n.clone()).cached();
        m.matches("foobar");
        m.matches("foobar");
        assert_eq!(n.get(), 1);
    }
    #[test]
    fn should_not_cache_null_or_blank_text() {
        let n = Rc::new(Cell::new(0));
        let m = counting(n.clone()).cached();
        for t in ["", "", "  ", "  "] { m.matches(t); }
        assert_eq!(n.get(), 4, "blank and null text should always be delegated");
    }
}

mod iterable_filter_test {
    use super::*;
    #[derive(Debug, PartialEq)]
    struct User { name: &'static str, email: &'static str }
    fn users() -> Vec<User> {
        vec![User { name: "John Doe", email: "john@example.com" }, User { name: "Jane Smith", email: "jane@example.com" }, User { name: "Johnny Cash", email: "johnny@example.com" }]
    }

    #[test]
    fn filter_strings_should_return_only_exact_matching_items() {
        let items = ["apple", "pineapple", "application", "banana"];
        assert_eq!(filter(&items, &ex("apple", true), |s| s), [&"apple", &"pineapple"]);
    }
    #[test]
    fn filter_strings_should_return_empty_list_when_no_items_match() {
        assert!(filter(&["apple", "banana", "cherry"], &ex("xyz", true), |s| s).is_empty());
    }
    #[test]
    fn filter_should_work_with_custom_types() {
        let u = users();
        assert_eq!(filter(&u, &ex("jane", true), |u| u.name), [&u[1]]);
        assert_eq!(u[1].email, "jane@example.com");
    }
    #[test]
    fn filter_return_empty_list_when_no_items_match_with_custom_types() {
        assert!(filter(&users(), &ex("Joana", true), |u| u.name).is_empty());
    }
}

/// The ranges are byte ranges of the `&str`, past multi-byte characters and surrogate pairs, while
/// the matching itself runs on UTF-16 units as Jewel's does.
#[test]
fn ranges_are_byte_ranges_of_the_text() {
    let t = "naïve café";
    let r = hit(&ex("café", true), t);
    assert_eq!((r.clone(), &t[r[0].clone()]), (vec![7..12], "café"));
    let t = "emoji 😀 face";
    assert_eq!(&t[hit(&ex("face", true), t)[0].clone()], "face");
    assert_eq!(&t[hit(&ex("😀", true), t)[0].clone()], "😀");
    // Jewel's UTF-16 ranges for the same match.
    assert_eq!(ex("face", true).matches_units(&units(t)), Some(vec![9..13]));
}

/// A user types into a list or a tree that matches every row: a cached pattern over 100,000 names
/// stays well under a frame's worth of time per name.
#[test]
fn a_pattern_matches_100_000_names_quickly() {
    let names: Vec<String> = (0..100_000).map(|i| format!("{}Service{}Impl_{i}.kt", ["User", "Order", "Payment", "Search"][i % 4], i % 97)).collect();
    let m = pm("usi");
    let start = std::time::Instant::now();
    let hits = names.iter().filter(|n| text_matches(n, &m)).count();
    let took = start.elapsed();
    assert!(hits > 0 && hits < names.len(), "{hits} hits");
    assert!(took.as_secs_f64() < 3.0, "{took:?} for 100,000 names");
    // The cache answers again without matching.
    let c = pm("usi").cached();
    for n in names.iter().take(CACHE_CAPACITY + 10) { c.matches(n); }
    assert_eq!(c.cached_len(), CACHE_CAPACITY);
}

/// The example in docs/lists.md.
#[test]
fn the_docs_example_holds() {
    let m = SpeedSearchMatcher::pattern("gcu", false, MatchingCaseSensitivity::None, "").cached();
    assert_eq!(m.matches("getCurrentUser"), MatchResult::Match(vec![0..1, 3..5]));
    // "gCU finds getCurrentUser", by its humps.
    assert_eq!(SpeedSearchMatcher::pattern("gCU", false, MatchingCaseSensitivity::None, "").matches("getCurrentUser"), MatchResult::Match(vec![0..1, 3..4, 10..11]));
}

/// Codex's case on #223: with case ignored, the exact matcher folds letters outside the BMP as the
/// JVM's `String.regionMatches` does, by whole code points, when both strings are UTF-16 (Deseret
/// 𐐀 U+10400 and 𐐨 U+10428). The pattern matcher compares single units and doesn't, as Jewel's.
#[test]
fn the_exact_matcher_folds_case_outside_the_bmp_as_the_jvm() {
    assert_eq!(hit(&ex("𐐀", true), "𐐨𐐩𐐪"), [0..4]);
    assert_eq!(hit(&ex("𐐨𐐩", true), "𐐀𐐁𐐂"), [0..8]);
    miss(&ex("𐐀", false), "𐐨𐐩𐐪");
    miss(&pm("𐐀"), "𐐨𐐩𐐪");
    // A Latin-1 text and a UTF-16 pattern compare one unit at a time.
    assert_eq!(hit(&ex("É", true), "école"), [0..2]);
}
