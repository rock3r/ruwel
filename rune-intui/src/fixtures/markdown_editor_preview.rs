//! An editor and the preview of its Markdown that scroll together: Ruwel's `sync_markdown_scrolling` in a light pane and
//! a dark pane, each a text area over a `lazy_markdown` in a vertical container, as the Jewel oracle's
//! `MarkdownEditorPreviewFixture.kt` lays them out. Both have an always visible scrollbar.

use super::Spec;
use super::markdown_text::panes;
use rune::{Cx, El, TextEdit};
use ruwel::text_field::TextArea;
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, LazyMarkdownContents, MarkdownDocument, MarkdownPanes, ScrollKeys, Scrolls, lazy_markdown, sync_markdown_scrolling, vertically_scrollable_container};
use serde_json::{Map, Value};

const PARTS: usize = 20;

struct Pair { text: TextEdit, document: MarkdownDocument }
pub struct State { pub ix: Ix, scrolls: Scrolls, light: Pair, dark: Pair }
impl Default for State {
    fn default() -> Self {
        let part = |n| format!("## Part {n}\n\nParagraph {n}. These words are on one line of the source, and on several lines on both sides.\n\n```\nlet a = {n};\nlet b = {n};\n```\n\n\n\nThe end of part {n}.");
        let source = (1..=PARTS).map(part).collect::<Vec<_>>().join("\n\n");
        let pair = || Pair { text: TextEdit::new(&source), document: MarkdownDocument::parse(&source) };
        State { ix: Ix::default(), scrolls: Scrolls::default(), light: pair(), dark: pair() }
    }
}
impl State {
    fn pair_mut(&mut self, dark: bool) -> &mut Pair { if dark { &mut self.dark } else { &mut self.light } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn keys(pane: &str) -> ScrollKeys {
    ScrollKeys { container: pane.to_owned().into(), content: format!("{pane}_content").into(), scrollbar: format!("{pane}_scrollbar").into() }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let cx = &*cx;
    panes::<State>(|t, p| {
        let bar = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
        let (dark, key) = (!p.is_empty(), format!("{p}pair"));
        let pair = if dark { &s.dark } else { &s.light };
        let (editor, preview) = (keys(&format!("{p}pair_editor")), keys(&format!("{p}pair_view")));
        sync_markdown_scrolling(s, cx, t, MarkdownPanes { editor: &editor, text: &pair.text.text, preview: &preview, key: &key, document: &pair.document });
        let area = TextArea::new(editor).scrollbar(bar.clone())
            .on_edit(move |s: &mut State| &mut s.pair_mut(dark).text)
            .on_change(move |s: &mut State, text, _| s.pair_mut(dark).document.edit(text));
        let contents = LazyMarkdownContents { selectable: true, ..Default::default() };
        let document = lazy_markdown(cx, t, key.clone(), &pair.document, 270.0, true, &bar, |_: &mut State, _: &str| {}, contents);
        vec![
            area.view(s, cx, t, &pair.text).w(296.0).h(160.0),
            vertically_scrollable_container(s, cx, t, cx.env().scale, preview, &bar, document).w(296.0).h(160.0),
        ]
    })
}

impl Spec for State {
    const NAME: &'static str = "markdown_editor_preview";
    const SIZE: (f32, f32) = (640.0, 360.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (p, pair) in [("", &self.light), ("dark_", &self.dark)] {
            into.insert(format!("{p}pair_length"), pair.text.text.len().into());
            into.insert(format!("{p}pair_editor_offset"), self.scrolls.offset(format!("{p}pair_editor")).into());
        }
    }
}
