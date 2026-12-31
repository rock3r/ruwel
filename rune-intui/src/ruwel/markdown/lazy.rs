//! A Markdown document that draws only the blocks in view, for long ones: Jewel's `LazyMarkdown`.
use super::selection::{self, LazyTexts, ROW, Source};
use super::parse::{Block, Inlines};
use super::style::{BLOCK_SPACING, CELL_PADDING, CODE_PADDING, HEADING_PADDING, HeadingStyle, ITEM_BLOCK_SPACING, LIST_INDENT, MARKER, QUOTE_PADDING, TABLE_BORDER, alert_title, item_spacing, rule_look};
use super::{Align, Around, HighlightedCode, MarkdownCode, MarkdownContents, MarkdownDocument, MarkdownImage, MarkdownImageContent, Page};
use crate::ruwel::text_context_menu::HasTextMenu;
use crate::ruwel::theme::{ScrollbarStyle, TextStyle};
use crate::ruwel::{HasIx, HasScrolls, Theme, UiKey};
use rune::{Cx, El, GrowthSpec, col};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// About how high `block` is, `width` wide, without measuring its text: what the scrollbar goes by until the block has
/// been in view.
fn estimated_height(t: &Theme, block: &Block, width: f32) -> f32 {
    // A character is about half as wide as it is high. The app may not know the width yet: with the
    // estimates for a width under 100, a long document came out only as high as the view.
    let text = |text: &str, style: &TextStyle, width: f32| text.split('\n').map(|line| (line.chars().count() as f32 * style.font_size * 0.5 / width.max(100.0)).ceil().max(1.0)).sum::<f32>() * style.line_height;
    let column = |blocks: &[Block], width: f32, gap: f32| blocks.iter().map(|block| estimated_height(t, block, width) + gap).sum::<f32>() - gap;
    match block {
        Block::Paragraph(inlines) => text(&inlines.text, &t.default_text_style, width),
        Block::Heading(level, inlines) => {
            let style = HeadingStyle::new(t, *level, t.global_colors.text.normal);
            HEADING_PADDING.0 + text(&inlines.text, &style.inlines.text, width) + HEADING_PADDING.1 + style.underline.map_or(0.0, |u| u.gap + u.width)
        }
        Block::Alert(_, blocks) => alert_title(t).line_height + BLOCK_SPACING + column(blocks, width - 2.0 * QUOTE_PADDING.0, BLOCK_SPACING) + 2.0 * QUOTE_PADDING.1,
        Block::Quote(blocks) => column(blocks, width - 2.0 * QUOTE_PADDING.0, BLOCK_SPACING) + 2.0 * QUOTE_PADDING.1,
        Block::List(list) => {
            let (width, gap) = (width - LIST_INDENT - MARKER.0 - MARKER.1, item_spacing(list.tight));
            list.items.iter().map(|item| column(item, width, ITEM_BLOCK_SPACING) + gap).sum::<f32>() - gap
        }
        Block::Code(code, _) => code.split('\n').count() as f32 * t.editor_text_style.line_height + 2.0 * CODE_PADDING,
        Block::Rule => rule_look(t).thickness.unwrap_or_default(),
        Block::Attributed(_, block) => estimated_height(t, block, width),
        Block::FrontMatter(rows) => {
            let cell = |block: &Block| estimated_height(t, block, width / 2.0 - 2.0 * CELL_PADDING.0);
            rows.iter().map(|[key, value]| cell(key).max(cell(value)) + 2.0 * CELL_PADDING.1 + TABLE_BORDER).sum::<f32>() + TABLE_BORDER
        }
        Block::Table(table) => {
            let width = width / table.columns.len() as f32 - 2.0 * CELL_PADDING.0;
            let row = |cells: &Vec<Inlines>| cells.iter().map(|cell| text(&cell.text, &t.default_text_style, width)).fold(0.0, f32::max);
            table.rows.iter().map(|cells| row(cells) + 2.0 * CELL_PADDING.1 + TABLE_BORDER).sum::<f32>() + TABLE_BORDER
        }
        Block::Item(blocks) => column(blocks, width, ITEM_BLOCK_SPACING),
    }
}

/// [`MarkdownContents`] for [`lazy_markdown`]. Its functions take the app's state, as a block is built when it comes
/// into view, after the app's own view.
#[allow(clippy::type_complexity)]
pub struct LazyMarkdownContents<S> {
    pub images: Rc<dyn Fn(&S, MarkdownImage) -> Option<MarkdownImageContent>>,
    pub code: Rc<dyn Fn(&S, MarkdownCode) -> Option<Arc<HighlightedCode>>>,
    pub selectable: bool,
    pub copy_as_markdown: bool,
    pub fade_in: bool,
}

impl<S> Default for LazyMarkdownContents<S> {
    fn default() -> Self { LazyMarkdownContents { images: Rc::new(|_, _| None), code: Rc::new(|_, _| None), selectable: false, copy_as_markdown: false, fade_in: false } }
}

/// [`markdown_with`](super::markdown_with) for a long document: only the blocks in view are built, as in Jewel's
/// `LazyMarkdown`. It goes in a vertical scroll viewport, with nothing else that scrolls with it.
#[allow(clippy::too_many_arguments)]
pub fn lazy_markdown<S: HasIx + HasScrolls>(cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                            scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: LazyMarkdownContents<S>) -> El {
    document(cx, t, &key.into(), doc, width, enabled, scrollbar, on_url_click, contents, false).0
}

/// [`lazy_markdown`] with the menu of [`markdown_with_menu`](super::markdown_with_menu).
#[allow(clippy::too_many_arguments)]
pub fn lazy_markdown_with_menu<S: HasTextMenu + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                                            scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: LazyMarkdownContents<S>) -> El {
    let (key, selectable, as_markdown) = (key.into(), contents.selectable, contents.copy_as_markdown);
    let (body, texts) = document(cx, t, &key, doc, width, enabled, scrollbar, on_url_click, contents, true);
    if selectable { selection::menu_area(s, t, body, &key, Source::Lazy(texts), as_markdown) } else { body }
}

#[allow(clippy::too_many_arguments)]
fn document<S: HasIx + HasScrolls>(cx: &Cx<S>, t: &Theme, key: &UiKey, doc: &MarkdownDocument, width: f32, enabled: bool, scrollbar: &ScrollbarStyle,
                                   on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: LazyMarkdownContents<S>, menu: bool) -> (El, Rc<LazyTexts>) {
    let texts = Rc::new(LazyTexts { key: key.as_str().to_owned(), blocks: doc.blocks.clone(), ids: doc.ids.clone(), fixed: t.texts.clone(), drawn: RefCell::default() });
    // The rows are built after this view, so they take what it was built with.
    let (cx, t, scrollbar, rows, selectable) = (cx.retype::<S>(), t.clone(), scrollbar.clone(), texts.clone(), contents.selectable);
    let (theme, blocks, ids) = (t.clone(), texts.blocks.clone(), texts.ids.clone());
    let row_key = format!("{}_", texts.key);
    let last = texts.blocks.len().saturating_sub(1);
    let scale = cx.env().scale;
    let build = move |s: &S, i: usize| {
        let (images, code) = (|image: MarkdownImage| (contents.images)(s, image), |code: MarkdownCode| (contents.code)(s, code));
        let contents = MarkdownContents { images: &images, code: &code, selectable, copy_as_markdown: false, fade_in: contents.fade_in };
        let page = Page { s, cx: &cx, t: &t, scale: cx.env().scale, enabled, scrollbar: &scrollbar, on_url_click: on_url_click.clone(), contents, menu, texts: RefCell::default() };
        let around = Around { width, color: t.global_colors.text.normal, level: 0, align: Align::Start };
        let block = page.block(format!("{}_{}", rows.key, rows.ids[i]), &rows.blocks[i], around);
        rows.drawn.borrow_mut().insert(i, page.texts.into_inner());
        // Half of the space between two blocks is in each of them, as in Jewel.
        let half = |none: bool| if none { 0.0 } else { BLOCK_SPACING / 2.0 };
        col().role("presentation").w(width).items_start().pt(half(i == 0)).pb(half(i == last)).child(block)
    };
    // Another document has other blocks, so a selection in this one ends.
    let version = doc.source.version;
    let body = col().key(key.as_str()).w(width).instant_changes().growth(GrowthSpec::default())
        .virtual_rows(texts.blocks.len(), BLOCK_SPACING, move |_: &S, i| format!("{row_key}{}{ROW}", ids[i]).into(), build).virtual_rows_version(version)
        // At whole device pixels, as the blocks that are drawn.
        .virtual_row_estimates(move |_: &S, i| ((estimated_height(&theme, &blocks[i], width) + BLOCK_SPACING) * scale).round() / scale)
        .virtual_row_estimates_version((version, width.to_bits(), scale.to_bits()));
    if !selectable { return (body, texts) }
    let copy = texts.clone();
    (body.selection_group(true).virtual_document_copy(version, move |range| copy.copied(range)).selection_copy_html(|_| None), texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::code::{CodeHighlighter, SimpleCodeHighlighter, SyntaxHighlightColors};
    use crate::ruwel::text_context_menu::{TextMenuState, text_context_menu};
    use crate::ruwel::markdown::markdown_with;
    use crate::ruwel::scrollable_container::{ScrollKeys, bottom_following_container, vertically_scrollable_container};
    use crate::ruwel::{Icons, Ix, Scrolls};
    use rune::{Key, KeyEvent, Mods, PointerButton, Runtime, ScrollSpec, el};

    const EXTENSIONS: [crate::ruwel::MarkdownExtension; 3] = [crate::ruwel::MarkdownExtension::Alerts, crate::ruwel::MarkdownExtension::Tables, crate::ruwel::MarkdownExtension::FrontMatter];

    #[derive(Default)]
    struct Pane { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, menu: TextMenuState<Pane>, whole: bool, follows: bool, fade_in: bool, coloured: bool, width: f32, opened: Vec<String>, texts: crate::ruwel::theme::Texts }
    impl HasIx for Pane {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for Pane { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
    impl HasTextMenu for Pane {
        fn text_menu(&self) -> &TextMenuState<Pane> { &self.menu }
        fn text_menu_mut(&mut self) -> &mut TextMenuState<Pane> { &mut self.menu }
    }

    /// `source` 296 points wide in a window of 320 by 400 that scrolls. With `whole`, all of it is drawn.
    fn show(source: &str, whole: bool) -> (Runtime<Pane>, rune::clipboard::MemoryClipboard) { show_at(296.0, source, whole) }

    fn show_at(width: f32, source: &str, whole: bool) -> (Runtime<Pane>, rune::clipboard::MemoryClipboard) {
        let view = |s: &Pane, cx: &mut Cx<Pane>| {
            let t = Theme::light().with_texts(s.texts.clone());
            let bar = t.scrollbar.system_style(cx);
            let open = |s: &mut Pane, url: &str| s.opened.push(url.to_owned());
            let colours = |s: &Pane, c: MarkdownCode| s.coloured.then(|| Arc::new(SimpleCodeHighlighter::new(SyntaxHighlightColors::light()).highlight(c.code, c.language, None)));
            let doc = if s.whole {
                markdown_with(s, cx, &t, "docs/doc", &s.doc, s.width, true, &bar, open, MarkdownContents { code: &|c| colours(s, c), selectable: true, fade_in: s.fade_in, ..Default::default() })
            } else {
                lazy_markdown_with_menu(s, cx, &t, "docs/doc", &s.doc, s.width, true, &bar, open, LazyMarkdownContents { images: Rc::new(|_, _| Some(MarkdownImageContent::new((8.0, 8.0), el()))), code: Rc::new(colours), selectable: true, copy_as_markdown: true, fade_in: s.fade_in })
            };
            let none = Icons::with_sources(Arc::new(|| {}), vec![]);
            el().w_full().h_full().child(col().key("viewport").w_full().h_full().items_start().scroll(ScrollSpec { stick_bottom: false }).child(doc)).children(text_context_menu(cx, s, &t, &none))
        };
        let mut rt = crate::ruwel::fonts::runtime(Pane { doc: MarkdownDocument::parse_with(source, &EXTENSIONS), whole, width, ..Default::default() }, view, (320.0, 400.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.1); }
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        (rt, clipboard)
    }

    fn long(parts: usize) -> String {
        (0..parts).map(|n| format!("## Part {n}\n\nA paragraph with *emphasis*, `code` and [a link](u) that wraps onto a second line.\n\n1. One\n   - Nested {n}\n2. Two\n\n> Quoted\n\n```\nlet a = {n};\n```\n\n---\n\n> [!TIP]\n> Noted\n\n| Name | What it does |\n|---|---|\n| Long | A cell with words that wrap onto a second line |\n\n")).collect()
    }

    /// The place of each letter that is drawn, and how opaque it is. The last frame of a fade is a bit less than opaque.
    fn letters(rt: &Runtime<Pane>) -> Vec<([f32; 4], f32)> {
        crate::ruwel::layout_lint::window_instances(rt).iter().filter(|q| q.kind() == Some(rune::render::Kind::Glyph) && q.fill[3] > 0.0).map(|q| (q.rect, if q.fill[3] > 0.995 { 1.0 } else { q.fill[3] })).collect()
    }

    /// Two views of an empty document, the second one with a fade. In boxes, because a debug build copies a runtime on the
    /// stack each time it moves, and a test has a stack of only 2 MB.
    fn streaming(whole: bool) -> [Box<Runtime<Pane>>; 2] {
        [false, true].map(|fade_in| {
            let mut rt = Box::new(show("", whole).0);
            rt.update(|s, _| s.fade_in = fade_in);
            rt
        })
    }

    fn append(views: &mut [Box<Runtime<Pane>>; 2], text: &str) {
        for rt in views { rt.update(|s, _| s.doc.append(text)); rt.frame(0.02); }
    }

    #[test]
    fn text_that_arrives_fades_in_and_the_text_before_it_stays() {
        for whole in [true, false] {
            let mut views = streaming(whole);
            for (n, chunk) in ["Some *text", " that* is ", "here.\n\n- An `it", "em` more\n- Two", "\n\n```\nlet a", " = 1;\nlet b", " = 2;\n```\n\n| A | B |\n|---|---|\n| c", " c | d |\n", "\n> [!NOTE]\n> And ", "more"].iter().enumerate() {
                let before = letters(&views[0]);
                append(&mut views, chunk);
                let [plain, fading] = [letters(&views[0]), letters(&views[1])];
                for (place, _) in &fading { assert!(plain.iter().any(|(p, _)| p == place), "{whole} {n}: a letter is in another place") }
                assert!(plain.iter().all(|(_, alpha)| *alpha == 1.0));
                for (place, _) in before.iter().filter(|(place, _)| plain.iter().any(|(p, _)| p == place)) {
                    assert!(fading.contains(&(*place, 1.0)), "{whole} {n}: a letter that was there fades: {place:?}");
                }
                assert!(fading.iter().filter(|(_, alpha)| *alpha == 1.0).count() < plain.len(), "{whole} {n}: nothing fades");
                for rt in &mut views { for _ in 0..60 { rt.frame(0.02); } }
                assert_eq!(letters(&views[1]), letters(&views[0]), "{whole} {n}");
            }
        }
    }

    #[test]
    fn text_that_showed_stays_when_the_end_of_the_document_changes_it() {
        for whole in [true, false] {
            for (text, last) in [("Some **text that was never closed", ""), ("Some `code that was never closed", ""), ("- A [link", ""), ("- One\n- Two\n", "\n-"), ("> Quoted\n", "\n---\n")] {
                let mut rt = streaming(whole).into_iter().nth(1).unwrap();
                rt.update(|s, _| s.doc.append(text));
                for _ in 0..60 { rt.frame(0.02); }
                rt.update(|s, _| { s.doc.append(last); s.doc.finish() });
                rt.frame(0.02);
                assert_eq!(rt.state.doc, MarkdownDocument::parse_with(&format!("{text}{last}"), &EXTENSIONS));
                let faded = letters(&rt).iter().filter(|(_, alpha)| *alpha < 1.0).count();
                assert!(faded <= 2, "{whole} {text:?}: {faded} letters fade, and at most two markers are new");
            }
        }
    }

    #[test]
    fn text_does_not_fade_with_reduced_motion() {
        for whole in [true, false] {
            let mut views = streaming(whole);
            for rt in &mut views { rt.set_system_reduced_motion(true); }
            for chunk in ["Some", " text\n\n```\nlet a", " = 1;"] {
                append(&mut views, chunk);
                assert_eq!(letters(&views[1]), letters(&views[0]), "{whole} after {chunk:?}");
            }
        }
    }

    /// A document of 30 paragraphs in a view of 320 by 400 that follows its bottom.
    fn following(whole: bool) -> Runtime<Pane> { thirty(whole, true) }

    /// The same, in a view that follows its bottom or doesn't.
    fn thirty(whole: bool, follows: bool) -> Runtime<Pane> {
        let view = |s: &Pane, cx: &mut Cx<Pane>| {
            let t = Theme::light();
            let bar = t.scrollbar.system_style(cx);
            let open = |_: &mut Pane, _: &str| {};
            let doc = if s.whole { markdown_with(s, cx, &t, "doc", &s.doc, 280.0, true, &bar, open, MarkdownContents::default()) } else { lazy_markdown(cx, &t, "doc", &s.doc, 280.0, true, &bar, open, LazyMarkdownContents::default()) };
            let keys = ScrollKeys { container: "view".into(), content: "content".into(), scrollbar: "bar".into() };
            let scale = cx.env().scale;
            if s.follows { bottom_following_container(s, cx, &t, scale, keys, &bar, doc) } else { vertically_scrollable_container(s, cx, &t, scale, keys, &bar, doc) }.w(320.0).h(400.0)
        };
        let mut rt = crate::ruwel::fonts::runtime(Pane { whole, follows, ..Default::default() }, view, (320.0, 400.0), rune::Env::new(false, 2.0));
        for n in 0..30 { arrive(&mut rt, &format!("Paragraph {n} with words that wrap onto a second line of the document.\n\n")); }
        rt
    }

    fn arrive(rt: &mut Runtime<Pane>, text: &str) {
        rt.update(|s, _| s.doc.append(text));
        for _ in 0..30 { rt.frame(0.02); }
    }

    /// The top and the bottom of the block `n` in the window, if it is drawn.
    fn block(rt: &Runtime<Pane>, n: usize) -> Option<(f32, f32)> {
        let key = format!("doc_{n}");
        rt.elements().iter().find(|e| e.key.as_deref() == Some(&*key)).map(|e| (e.rect[1], e.rect[1] + e.rect[3]))
    }

    #[test]
    fn a_view_stays_at_the_bottom_while_text_arrives() {
        for whole in [true, false] {
            let mut rt = following(whole);
            assert_eq!(block(&rt, 29).unwrap().1, 400.0, "{whole}");
            for (text, last) in [("Another", 30), (" one that grows until it wraps onto a second line", 30), ("\n\n```\none\ntwo\n", 31), ("three\nfour\n```\n\n", 31), ("Done", 32)] {
                arrive(&mut rt, text);
                let bottom = block(&rt, last).unwrap().1;
                // The code's own padding is around its text.
                assert!((380.0..=400.0).contains(&bottom), "{whole} after {text:?}: {bottom}");
            }
        }
    }

    /// Only where it goes differs: everything it draws, with the scrollbar, is as in the container that doesn't follow.
    #[test]
    fn a_view_that_follows_looks_like_one_that_does_not() {
        for whole in [true, false] {
            let mut views = [true, false].map(|follows| thirty(whole, follows));
            let wait = |views: &mut [Runtime<Pane>; 2], frames: usize| for rt in views { for _ in 0..frames { rt.frame(0.02); } };
            // Rune also keeps some of what is outside the view, and how much depends on the way there.
            let seen = |q: &rune::render::Instance| q.rect[1] < q.clip[3] && q.rect[1] + q.rect[3] > q.clip[1];
            let drawn = |views: &[Runtime<Pane>; 2]| {
                // A glyph's `uv` is its place in the atlas, which has the glyphs in the order they were first drawn.
                let [follows, stays] = [0, 1].map(|i| crate::ruwel::layout_lint::window_instances(&views[i]).iter().filter(|q| seen(q)).map(|q| {
                    let uv = if q.kind() == Some(rune::render::Kind::Glyph) { [0.0; 4] } else { q.uv };
                    ([q.rect, q.radii, q.fill, q.border, q.params, uv, q.clip], q.fade)
                }).collect::<Vec<_>>());
                assert_eq!(follows, stays, "{whole}");
                follows
            };
            // The other one opens at the top.
            for _ in 0..5 { views[1].wheel_xy(100.0, 100.0, 0.0, -2000.0); wait(&mut views, 30); }
            wait(&mut views, 200);
            let bottom = drawn(&views);
            for rt in &mut views { rt.wheel_xy(100.0, 100.0, 0.0, 200.0); }
            wait(&mut views, 5);
            let scrolling = drawn(&views);
            wait(&mut views, 200);
            let above = drawn(&views);
            assert!(bottom != above && scrolling != above, "{whole}: neither the text nor the scrollbar moved");
        }
    }

    #[test]
    fn a_view_that_the_user_scrolled_up_follows_again_from_the_bottom() {
        for whole in [true, false] {
            for scrollbar in [false, true] {
                let mut rt = following(whole);
                if scrollbar {
                    rt.pointer_move(315.0, 390.0);
                    for _ in 0..10 { rt.frame(0.02); }
                    rt.button_down(315.0, 390.0, PointerButton::Primary);
                    rt.pointer_move(315.0, 330.0);
                    rt.frame(0.02);
                    rt.button_up(315.0, 330.0, PointerButton::Primary);
                } else {
                    rt.wheel_xy(100.0, 100.0, 0.0, 200.0);
                }
                for _ in 0..30 { rt.frame(0.02); }
                let shown = (0..30).find(|n| block(&rt, *n).is_some_and(|(top, bottom)| top >= 0.0 && bottom <= 400.0)).unwrap();
                assert!(shown < 29 && block(&rt, 29).is_none_or(|(_, bottom)| bottom > 400.0), "{whole} {scrollbar}: the view didn't scroll");
                let place = block(&rt, shown);
                arrive(&mut rt, "More\n\n");
                arrive(&mut rt, "And more\n\n");
                assert_eq!(block(&rt, shown), place, "{whole} {scrollbar}: the text moved");
                for _ in 0..5 { rt.wheel_xy(100.0, 100.0, 0.0, -2000.0); for _ in 0..30 { rt.frame(0.02); } }
                arrive(&mut rt, "The last one\n\n");
                assert_eq!(block(&rt, 32).map(|b| b.1), Some(400.0), "{whole} {scrollbar}: the view doesn't follow again");
            }
        }
    }

    /// Only what arrives fades, not what comes into view.
    #[test]
    fn text_that_scrolls_into_view_does_not_fade() {
        let mut rt = show(&long(30), false).0;
        rt.update(|s, _| s.fade_in = true);
        for by in [-3000.0, 3000.0] {
            rt.wheel_xy(100.0, 100.0, 0.0, by);
            for _ in 0..10 {
                rt.frame(0.02);
                assert!(letters(&rt).iter().all(|(_, alpha)| *alpha == 1.0));
            }
        }
    }

    /// The heights of the blocks that were never in view are guesses. With the end between two device pixels, the text
    /// there was drawn a pixel from its place.
    #[test]
    fn the_end_of_a_document_is_on_a_device_pixel() {
        for parts in 5..15 {
            let (rt, _) = show(&long(parts), false);
            let end = rt.scroll_max_f64("viewport").unwrap().1;
            assert_eq!((end * 2.0).fract(), 0.0, "{end}");
        }
    }

    fn command(rt: &mut Runtime<Pane>, key: &str) {
        rt.key(KeyEvent { key: Key::Text(key.into()), mods: Mods { cmd: true, ..Default::default() } });
        rt.frame(0.1);
    }

    fn press(rt: &mut Runtime<Pane>, (x, y): (f32, f32), button: PointerButton) {
        rt.pointer_move(x, y);
        rt.frame(0.1);
        rt.button_down(x, y, button);
        rt.frame(0.1);
        rt.button_up(x, y, button);
        for _ in 0..3 { rt.frame(0.1); }
    }

    /// Selects from the middle of the first heading to a paragraph far below.
    fn select_far(rt: &mut Runtime<Pane>) {
        rt.pointer_move(50.0, 12.0);
        rt.button_down(50.0, 12.0, PointerButton::Primary);
        rt.pointer_move(60.0, 60.0);
        rt.frame(0.1);
        for _ in 0..20 { rt.wheel_xy(100.0, 100.0, 0.0, -300.0); rt.frame(0.1); }
        rt.pointer_move(61.0, 200.0);
        rt.frame(0.1);
        rt.button_up(61.0, 200.0, PointerButton::Primary);
        rt.frame(0.1);
    }

    #[test]
    fn blocks_are_where_the_whole_document_has_them() {
        let (whole, _) = show(&long(2), true);
        let (lazy, _) = show(&long(2), false);
        for key in ["docs/doc_0", "docs/doc_1", "docs/doc_2_0_0", "docs/doc_2_0_1_0_0", "docs/doc_3_0", "docs/doc_4", "docs/doc_6.title", "docs/doc_6_0", "docs/doc_7_1_1", "docs/doc_8"] {
            assert!(whole.find(key).is_some(), "{key}");
            assert_eq!(lazy.find(key), whole.find(key), "{key}");
        }
    }

    /// Also in a document of more blocks than the 10,000 rows that Rune builds for a copy by itself.
    #[test]
    fn everything_is_copied_without_scrolling() {
        let source = format!("---\ntitle: Long\ntags: [a, b]\n---\n\n{}{}", "Short.\n\n".repeat(10_100), long(20));
        let copied = |whole| {
            let (mut rt, clipboard) = show(&source, whole);
            press(&mut rt, (250.0, 12.0), PointerButton::Primary);
            command(&mut rt, "a");
            command(&mut rt, "c");
            clipboard.text().map(|text| text.to_string())
        };
        let lazy = copied(false);
        assert!(lazy.as_deref().is_some_and(|text| text.starts_with("title\nLong\ntags\n•\na\n•\nb\nShort.\n") && text.ends_with("wrap onto a second line")), "{:?}", lazy.map(|t| t.len()));
        assert_eq!(lazy, copied(true));
    }

    /// Also the title of an alert that isn't drawn. As Markdown the alert keeps its kind, and a part of its title is that text.
    #[test]
    fn an_alerts_title_is_copied_as_the_app_translates_it() {
        let source = format!("> [!NOTE]\n> a\n\n{}> [!TIP]\n> b", long(30));
        for whole in [true, false] {
            let (mut rt, clipboard) = show(&source, whole);
            rt.update(|s, _| (s.texts.alert_note, s.texts.alert_tip) = ("Da ricordare bene".into(), "Un consiglio".into()));
            for _ in 0..3 { rt.frame(0.1); }
            let label = rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc_0.title")).and_then(|e| e.label.clone());
            assert_eq!(label.as_deref(), Some("Da ricordare bene"));
            press(&mut rt, (250.0, 60.0), PointerButton::Primary);
            command(&mut rt, "a");
            command(&mut rt, "c");
            let copied = clipboard.text().unwrap().to_string();
            assert!(copied.starts_with("Da ricordare bene\na\n") && copied.ends_with("\nUn consiglio\nb"), "{whole}: {} … {}", &copied[..40], &copied[copied.len() - 40..]);
            if whole { continue }
            let copy_as_markdown = |rt: &mut Runtime<Pane>, at| {
                press(rt, at, PointerButton::Secondary);
                let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
                press(rt, copy, PointerButton::Primary);
                clipboard.text().unwrap().to_string()
            };
            // The end of the title is past the end of the English one.
            let [x, y, w, h] = rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc_0.title")).unwrap().rect;
            let end = (x + w - 6.0, y + h / 2.0);
            assert!(copy_as_markdown(&mut rt, end).starts_with("> [!NOTE]\n> a\n\n## Part 0"));
            press(&mut rt, (250.0, 60.0), PointerButton::Primary);
            assert_eq!(copy_as_markdown(&mut rt, end), "bene");
        }
    }

    #[test]
    fn a_selection_keeps_its_ends_when_they_leave_the_view() {
        let (mut rt, clipboard) = show(&long(300), false);
        select_far(&mut rt);
        assert!(rt.find("docs/doc_0").is_none(), "the first block is still built");
        command(&mut rt, "c");
        let copied = clipboard.text().map(|text| text.to_string()).unwrap();
        // A right press in the selection keeps it, with an end out of view and then with both.
        for scroll in [250.0, 5200.0] {
            rt.wheel_xy(100.0, 100.0, 0.0, scroll);
            for _ in 0..3 { rt.frame(0.1); }
            // The first line of a paragraph in view.
            let y = (0..300).filter_map(|n| rt.find(&format!("docs/doc_{}", n * 8 + 1))).map(|at| at.1 - 9.0).find(|y| (20.0..330.0).contains(y)).unwrap();
            press(&mut rt, (62.0, y), PointerButton::Secondary);
            let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
            press(&mut rt, copy, PointerButton::Primary);
            let markdown = clipboard.text().map(|text| text.to_string()).unwrap();
            assert!(markdown.starts_with("## ") && markdown.contains("\n\n1. One\n   - Nested 1\n2. Two\n\n> Quoted\n\n```\nlet a = 1;\n```\n\n___\n\n"), "{}", &markdown[..400.min(markdown.len())]);
            command(&mut rt, "c");
            assert_eq!(clipboard.text().map(|text| text.to_string()).unwrap(), copied);
        }
    }

    /// Where a selection starts in a text with an image depends on how the image was drawn. The first copy is after the
    /// view has been built again without that text in view.
    #[test]
    fn a_selection_that_starts_after_an_image_keeps_its_start_when_it_leaves_the_view() {
        let first_line = |far: bool| {
            let (mut rt, clipboard) = show(&format!("![An image](image.png) first second\n\n{}", long(300)), false);
            if far {
                select_far(&mut rt);
                assert!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("docs/doc_0")).all(|e| e.rect[1] < -400.0), "the image is still near the view");
                rt.update(|_, _| {});
                rt.frame(0.1);
            } else {
                rt.pointer_move(50.0, 12.0);
                rt.button_down(50.0, 12.0, PointerButton::Primary);
                rt.pointer_move(60.0, 60.0);
                rt.frame(0.1);
                rt.button_up(60.0, 60.0, PointerButton::Primary);
            }
            command(&mut rt, "c");
            clipboard.text().unwrap().split('\n').next().unwrap().to_owned()
        };
        let near = first_line(false);
        assert!(!near.is_empty() && "first second".ends_with(&near), "{near}");
        assert_eq!(first_line(true), near);
    }

    /// The links of a block that only the wheel brought into view.
    #[test]
    fn a_right_press_on_a_link_that_scrolled_into_view_selects_nothing() {
        let (mut rt, _) = show(&long(300), false);
        rt.wheel_xy(100.0, 100.0, 0.0, -20100.0);
        for _ in 0..3 { rt.frame(0.1); }
        let link = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|key| key.ends_with(".link_0"))).map(|e| e.rect).find(|r| (20.0..380.0).contains(&r[1])).unwrap();
        press(&mut rt, (link[0] + 2.0, link[1] + 8.0), PointerButton::Secondary);
        assert_eq!((rt.state.menu.open.as_ref().map(|open| open.selected), rt.selected_text()), (Some(false), None));
    }

    /// The wheel alone brings a wide code block into view, and the app's view isn't built again.
    #[test]
    fn code_that_scrolls_into_view_has_its_scrollbar() {
        let source = format!("{}```\n{}\n```\n", "A paragraph.\n\n".repeat(100), "wide ".repeat(40));
        let bar = |whole| {
            let (mut rt, _) = show(&source, whole);
            rt.wheel_xy(100.0, 100.0, 0.0, -60000.0);
            for _ in 0..3 { rt.frame(0.1); }
            let find = |key| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.target);
            let (bar, code) = (find("docs/doc_100.scrollbar"), find("docs/doc_100.scroll").unwrap());
            bar.map(|[x, y, w, h]| [x - code[0], y - code[1], w, h])
        };
        let whole = bar(true);
        assert!(whole.is_some(), "the code isn't wide enough");
        assert_eq!(bar(false), whole);
    }

    /// The height the scrollbar goes by, before most blocks have been in view.
    #[test]
    fn a_long_document_starts_out_about_as_high_as_it_is() {
        let height = |whole| {
            let (rt, _) = show(&format!("{}{}", long(50), format!("{}\n\n", "Several words. ".repeat(40)).repeat(50)), whole);
            rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc")).unwrap().target[3]
        };
        let (lazy, whole) = (height(false), height(true));
        assert!((lazy / whole - 1.0).abs() < 0.05, "{lazy} is not about {whole}");
    }

    /// Rune keeps the height of the first width until the rows are laid out again, a few in each update.
    #[test]
    fn a_document_that_was_first_drawn_with_no_width_is_about_as_high_as_it_is() {
        let height = |first: f32| {
            let (mut rt, _) = show_at(first, &long(300), false);
            rt.update(|s, _| s.width = 296.0);
            for _ in 0..3 { rt.frame(0.1); }
            // Not the document's own box, from which Rune leaves out what is far below the view.
            rt.scroll_max_f64("viewport").unwrap().1
        };
        let right = height(296.0);
        for first in [0.0, 1.0, 50.0] {
            let height = height(first);
            assert!((height / right - 1.0).abs() < 0.2, "from {first}: {height} is not about {right}");
        }
    }

    #[test]
    fn only_the_blocks_near_the_view_are_built() {
        let (rt, _) = show(&long(300), false);
        assert!(rt.find("docs/doc_0").is_some() && rt.find("docs/doc_60").is_none());
    }

    /// Changes `old` to `new` in the document's source.
    fn edit(rt: &mut Runtime<Pane>, source: &mut String, old: &str, new: &str) {
        assert!(source.contains(old), "{old:?}");
        *source = source.replacen(old, new, 1);
        rt.update(|s, _| s.doc.edit(source));
        rt.frame(0.1);
    }

    /// Rune counts the texts it lays out.
    #[test]
    fn an_edit_lays_out_only_the_block_it_is_in() {
        // Other tests can change the fonts that the process measures with, and then every text is laid out again.
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let laid_out = |rest: &str, whole: bool, old: &str, new: &str| {
            let mut source = format!("Some words here.\n\n{rest}");
            let (mut rt, _) = show(&source, whole);
            // The list lays out the rows after the view a few at a time.
            while { rt.update(|_, _| {}); rt.frame(0.1); rt.stats.shaped > 0 } {}
            edit(&mut rt, &mut source, old, new);
            rt.stats.shaped
        };
        for whole in [false, true] {
            let one = laid_out("", whole, "words", "other words");
            assert!(one > 0);
            assert_eq!(laid_out(&long(20), whole, "words", "other words"), one, "whole: {whole}");
            assert_eq!(laid_out(&long(20), whole, "Some words here.\n", "Some words here.\n\nSome other words here.\n"), one, "a new block, whole: {whole}");
        }
    }

    /// A long code block shows at once: the lines below the view, also those with ligatures, wait for a scroll.
    #[test]
    fn code_below_the_view_waits() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let laid_out = |lines: usize, whole: bool| {
            let mut source = "Code:\n".to_owned();
            let (mut rt, _) = show(&source, whole);
            let code: String = (0..lines).map(|n| format!("if a != {n} {{ b -> {n} }}\n")).collect();
            edit(&mut rt, &mut source, "Code:\n", &format!("Code:\n\n```\n{code}```\n"));
            rt.stats.shaped
        };
        for whole in [false, true] { assert_eq!(laid_out(2_000, whole), laid_out(200, whole), "whole: {whole}"); }
    }

    /// The colours of a long code block, with bold keywords and italic comments, leave the lines below the view waiting.
    #[test]
    fn code_below_the_view_waits_when_its_colours_come() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let laid_out = |lines: usize, whole: bool| {
            let code: String = (0..lines).map(|n| format!("let a = {n}; // line {n}\n")).collect();
            let (mut rt, _) = show(&format!("```javascript\n{code}```\n"), whole);
            rt.update(|s, _| s.coloured = true);
            rt.frame(0.1);
            rt.stats.shaped
        };
        for whole in [false, true] { assert_eq!(laid_out(2_000, whole), laid_out(200, whole), "whole: {whole}"); }
    }

    /// Lines that waited are drawn, once they scroll into view, as lines that were shaped at once: bold and italic.
    #[test]
    fn code_that_waited_comes_into_view_bold_and_italic() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let glyphs = |lines: std::ops::Range<usize>, scrolled: usize, coloured: bool| {
            let code: String = lines.map(|n| format!("let a = {n}; // line {n}\n")).collect();
            let (mut rt, _) = show(&format!("```javascript\n{code}```\n"), false);
            rt.update(|s, _| s.coloured = coloured);
            rt.frame(0.1);
            let line = Theme::light().editor_text_style.line_height;
            rt.wheel_xy(100.0, 100.0, 0.0, -(scrolled as f32 * line));
            for _ in 0..5 { rt.frame(0.1); }
            // Four of the lines in view, in device pixels.
            let rows = 2.0 * line..10.0 * line;
            let mut at: Vec<[f32; 4]> = letters(&rt).into_iter().map(|(place, _)| place).filter(|r| rows.contains(&r[1])).collect();
            at.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
            at
        };
        // None of so few lines waits.
        let at_once = glyphs(1_000..1_007, 0, true);
        assert_ne!(at_once, glyphs(1_000..1_007, 0, false), "without colours");
        assert_eq!(glyphs(0..2_000, 1_000, true), at_once);
    }

    #[test]
    fn an_edit_leaves_the_blocks_in_view_where_they_are() {
        let mut source = long(300);
        let (mut rt, _) = show(&source, false);
        rt.wheel_xy(100.0, 100.0, 0.0, -20_300.0);
        for _ in 0..3 { rt.frame(0.1); }
        // The blocks by their number, and how far down they are.
        let tops = |rt: &Runtime<Pane>| rt.elements().iter().filter_map(|e| Some((e.key.as_deref()?.strip_prefix("docs/doc_")?.parse::<usize>().ok()?, e.rect[1]))).filter(|(_, y)| (0.0..380.0).contains(y)).collect::<Vec<_>>();
        let before = tops(&rt);
        let part = (0..300).find(|n| before.iter().any(|(block, _)| *block == n * 8 + 1)).expect("a paragraph in view");
        assert!(before.len() > 2 && part > 10, "{before:?}");
        for (what, old, new) in [
            ("a new block above", "## Part 0\n".to_owned(), "New\n\n## Part 0\n".to_owned()),
            ("a higher block above", "## Part 1\n\nA paragraph".to_owned(), format!("## Part 1\n\n{}", "Many words. ".repeat(60))),
            ("no more of some blocks above", "## Part 2\n\nA paragraph with *emphasis*, `code` and [a link](u) that wraps onto a second line.\n\n".to_owned(), String::new()),
            ("in view", format!("## Part {part}\n\nA paragraph"), format!("## Part {part}\n\nThe paragraph")),
            ("a new block below", "## Part 290\n".to_owned(), "New\n\n## Part 290\n".to_owned()),
        ] {
            edit(&mut rt, &mut source, &old, &new);
            for _ in 0..3 { rt.frame(0.1); }
            assert_eq!(tops(&rt), before, "{what}");
        }
    }

    #[test]
    fn the_blocks_of_an_edited_document_are_copied_from_where_they_are() {
        let mut source = "One\n\nTwo\n\nThree\n".to_owned();
        let (mut rt, clipboard) = show(&source, false);
        edit(&mut rt, &mut source, "One\n", "One\n\nNew\n");
        press(&mut rt, (250.0, 12.0), PointerButton::Primary);
        command(&mut rt, "a");
        command(&mut rt, "c");
        assert_eq!(clipboard.text().unwrap().to_string(), "One\nNew\nTwo\nThree");
        // The word under a right press, in the block that was the second one.
        let (_, y) = rt.find("docs/doc_1").unwrap();
        press(&mut rt, (250.0, 390.0), PointerButton::Primary);
        press(&mut rt, (8.0, y), PointerButton::Secondary);
        let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!(clipboard.text().unwrap().to_string(), "Two");
    }
}
