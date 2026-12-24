# Code highlighting

`ruwel::code` gives source code the colours that Jewel's standalone theme gives it. For the code in
a Markdown document, see [Markdown: highlighted code](markdown.md#markdown-highlighted-code).

```rust
use ruwel::code::{CodeHighlighter, SimpleCodeHighlighter, SyntaxHighlightColors};

let highlighter = SimpleCodeHighlighter::new(SyntaxHighlightColors::light());
let highlighted = highlighter.highlight("val a = 1", "kotlin", None);
for span in highlighted.spans() {
    // span.range is in bytes; span.style has a colour, bold and italic.
}
```

The colours are those of IntelliJ's Light and Dark editor schemes. Keywords are bold, and constants, comments
and built-in names italic. Some kinds of token, such as types and operators, have no colour in these schemes,
so they take the one of the text. `SyntaxHighlightColors` has a public field for each kind.

## Languages

C, CSS, HTML, Java, JavaScript, JSON, JSX, Kotlin, Python, SQL, shell and YAML, by their names and the other
names that Jewel knows, such as `kt` or `yml`, in any case. A name can have more words after it, as in
`kotlin title="Main.kt"`. Code in any other language stays plain.

To add a language, or replace the rules of one, give the highlighter a grammar:

```rust
use ruwel::code::{LanguageGrammar, TokenRule, TokenType};

let rules = vec![
    TokenRule::new(r";[^\n]*", &[(0, TokenType::Comment)])?,
    TokenRule::new(r"(?m)^\[(\w+)\]", &[(1, TokenType::Keyword)])?,
];
let highlighter = highlighter.with_grammars([LanguageGrammar::new(&["ini"], rules)]);
```

A rule is a regular expression and the groups in it that are tokens; group 0 is the whole match. The rule
that matches first in the text wins, and of two that match at the same place, the first in the list.

The expressions have the syntax and meaning of Java's, as Jewel's grammars are written for them: `\w`, `\d`,
`\s`, `\b` and `(?i)` know ASCII letters only, and a lookbehind can have any length. Ruwel reads the part that
grammars use. `TokenRule::new` gives an error, with the place in the pattern, for what it does not know: named
groups, `\p{…}` other than `Cntrl` and `Cs`, `\G`, `\Q…\E`, and sets that intersect (`&&`). It also gives one for a count above 1000,
and for counts inside counts that make the pattern too long, such as `(?:(?:ab){1000}){1000}`.

Jewel's grammars give the same tokens as with Java's engine, but in other patterns a group can differ. Java can keep what a group
found in a way that the match then left, when the group is in a lookahead, an atomic group or a possessive
repeat, or is repeated itself: `b?(a)?+[ab]` finds an `a` in group 1 of `ba` after the match has ended. In
Ruwel a group that is not part of the match is empty.

## Another highlighter

Implement `CodeHighlighter`. `highlight` gets the code, what the code block says is its language, and what the
highlighter gave for an earlier version of the code. Return `HighlightedCode::new(code, spans)`. A highlighter
that always starts from the beginning can ignore the earlier version.

## Code that changes

Pass the `HighlightedCode` from before as the last argument. The highlighter goes on from the last token that
the change can't affect, so a line more at the end of a long text takes about as long as at the end of a short
one. The result is always that of the whole code. A quote or a comment that is still open is an exception to
the time: the end of the text decides what it is, so the work starts again from there.

## Limits

The matcher counts its steps, and stops at 2,000,000 plus 200 for each byte of the code. From there the code
stays plain. This is for patterns that take exponential time, and Jewel has no such limit. Real code takes 3
to 40 steps a byte. The one case we found that gets there is a minified script highlighted as JSX, where one
of Jewel's rules reads back through all of the text.

## How it is tested

`./gradlew dumpCodeHighlighting` in `jewel-oracle` writes Jewel's rules and colours to
`rune-intui/src/ruwel/code/grammars.rs`, and runs Jewel's own highlighter over a sample in each language and
60 random changes of it. It writes the tokens to `parity/jewel_code/tokens.json`, and `cargo test` checks that
Ruwel finds the same ones. A Gradle test fails when either file differs from a fresh dump.
