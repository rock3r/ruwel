//! Markdown code in the colours of its language (#424), in a light pane and a dark pane, as the Jewel
//! oracle's `MarkdownHighlightedCodeFixture.kt` has it: two languages, one with more after its name, one
//! that the highlighter doesn't know, indented code, and a disabled document. The JSON is wider than its pane.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::code::{SimpleCodeHighlighter, SyntaxHighlightColors};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownContents, MarkdownDocument, MarkdownHighlighting, Scrolls, markdown_with};
use ruwel::theme::SystemScrollbars;
use serde_json::{Map, Value};
use std::time::{Duration, Instant};

const DOCUMENT: &str = "```kotlin\n\
    // A greeting\n\
    fun greet(n: Int = 42): String {\n\
    \x20   val ok = n != 0 && true\n\
    \x20   val f = { a: Int -> a >= 1 }\n\
    \x20   return \"Hi, $n\"\n\
    }\n\
    ```\n\
    \n\
    ```json title=\"sizes.json\"\n\
    { \"width\": 12.5, \"on\": null, \"more\": [true, -2e3] }\n\
    ```\n\
    \n\
    ```klingon\n\
    val plain = 1 // a comment\n\
    ```\n\
    \n\
    \x20   val indented = 2";
const DISABLED: &str = "```python\n@cached\ndef half(x):\n    return x / 2  # half\n```";

/// The documents' colours, for one theme.
struct Colors { document: MarkdownHighlighting, disabled: MarkdownHighlighting }

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, light: Colors, dark: Colors,
    /// The host's scrollbar preferences, as in the `markdown_code` fixture.
    system: SystemScrollbars,
}

/// The colours of `document`, once the workers have found them all.
fn colors(document: &MarkdownDocument, colors: SyntaxHighlightColors) -> MarkdownHighlighting {
    let mut found = MarkdownHighlighting::new(SimpleCodeHighlighter::new(colors));
    found.set(document);
    let end = Instant::now() + Duration::from_secs(10);
    while document.code_blocks().any(|code| found.content(code).is_none()) {
        assert!(Instant::now() < end, "timed out waiting for the colours");
        std::thread::sleep(Duration::from_millis(1));
    }
    found
}

impl Default for State {
    fn default() -> Self {
        let (document, disabled) = (MarkdownDocument::parse(DOCUMENT), MarkdownDocument::parse(DISABLED));
        let of = |c: SyntaxHighlightColors| Colors { document: colors(&document, c), disabled: colors(&disabled, c) };
        let (light, dark) = (of(SyntaxHighlightColors::light()), of(SyntaxHighlightColors::dark()));
        State { ix: Ix::default(), scrolls: Scrolls::default(), document, disabled, light, dark, system: SystemScrollbars::from_host() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    panes::<State>(|t, p| {
        let (bar, colors) = (&t.scrollbar.style_for(s.system), if t.is_dark { &s.dark } else { &s.light });
        let draw = |key: &str, document, enabled, colors: &MarkdownHighlighting| {
            markdown_with(s, cx, t, format!("{p}{key}"), document, 296.0, enabled, bar, |_: &mut State, _: &str| {},
                MarkdownContents { code: &|code| colors.content(code), ..Default::default() })
        };
        vec![draw("colored", &s.document, true, &colors.document), draw("colored_off", &s.disabled, false, &colors.disabled)]
    })
}

impl Spec for State {
    const NAME: &'static str = "markdown_highlighted_code";
    const SIZE: (f32, f32) = (640.0, 464.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _: &mut Map<String, Value>) {}
}
