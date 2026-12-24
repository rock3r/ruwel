//! Markdown text: Ruwel's Markdown in a light pane and a dark pane side by side, with a paragraph that
//! wraps, emphasis and code, links, line breaks and a disabled document, as the Jewel oracle's
//! `MarkdownTextFixture.kt` lays them out.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, Scrolls, Theme, markdown, track_window_activation};
use serde_json::{Map, Value};

const DOCUMENT: &str = "A paragraph wraps onto a second line when its pane is too narrow for all of its words.\n\n\
    Some *emphasis*, **strong text**, ***both*** and `inline code`.\n\n\
    Read [the guide](https://example.com/guide) or [the **full** list](https://example.com/list).\n\n\
    A soft\nbreak is a space, and a hard  \nbreak starts a new line.\n\n\
    Two spaces end a line  \nand then **strong text**\nends one too, as `code`\ndoes.";
const DISABLED: &str = "Disabled, with `code` and [a link](https://example.com/off).";

pub struct State { pub ix: Ix, scrolls: Scrolls, document: MarkdownDocument, disabled: MarkdownDocument, opened: Vec<String> }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse(DOCUMENT), disabled: MarkdownDocument::parse(DISABLED), opened: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

/// A light pane and a dark pane side by side, 320 pt wide with 12 pt around the content, which
/// `content` builds from the theme and the pane's key prefix. A press on empty space keeps the focus,
/// as in Compose.
pub fn panes<S: HasIx + 'static>(content: impl Fn(&Theme, &str) -> Vec<El>) -> El {
    let pane = |t: Theme, prefix: &str| col().w(320.0).h_full().fill(t.global_colors.panel_background).padding(12.0).gap(16.0).items_start().children(content(&t, prefix));
    track_window_activation::<S>(row().w_full().h_full()).role("none").on_press(|_: &mut S| {}).preserve_focus_on_press(true)
        .child(pane(Theme::light(), "")).child(pane(Theme::dark(), "dark_"))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    let open = |s: &mut State, url: &str| s.opened.push(url.to_owned());
    panes::<State>(|t, p| vec![
        markdown(s, cx, t, format!("{p}document"), &s.document, 296.0, true, &t.scrollbar.system_style(cx), open),
        markdown(s, cx, t, format!("{p}md_disabled"), &s.disabled, 296.0, false, &t.scrollbar.system_style(cx), open),
    ])
}

impl Spec for State {
    const NAME: &'static str = "markdown_text";
    const SIZE: (f32, f32) = (640.0, 332.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("opened".into(), self.opened.clone().into()); }
}
