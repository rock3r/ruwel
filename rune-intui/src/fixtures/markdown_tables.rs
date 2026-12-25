//! Markdown with the GitHub tables extension in a light pane and a dark pane, as the Jewel oracle's
//! `MarkdownTablesFixture.kt` lays them out, and a disabled document.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownExtension, Scrolls, markdown};
use serde_json::{Map, Value};

const DOCUMENT: &str = "\
| Left | Middle | Right | |
|:-----|:------:|------:|-|
| a    | b      | c     | d |
| one  | *two*  | `three` |
| 1    | 2      | 3     | 4 |

| Name and **more** | What it does |
|---|-:|
| [A link](https://example.com/cell) with a few words | Text that is much too long for its column, so it wraps |
| Configurations | End |

> | Quoted |
> |---|
> | cell |

Text after it";
const DISABLED: &str = "| Off |\n|---|\n| with `code` |";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse_with(DOCUMENT, &[MarkdownExtension::Tables]), disabled: MarkdownDocument::parse_with(DISABLED, &[MarkdownExtension::Tables]), opened: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
    panes::<State>(|t, p| vec![
        markdown(s, cx, t, format!("{p}tables"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open),
        markdown(s, cx, t, format!("{p}tables_off"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_tables";
    const SIZE: (f32, f32) = (640.0, 640.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
