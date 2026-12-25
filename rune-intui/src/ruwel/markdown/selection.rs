//! The texts of a document that people can select: what copying them gives, and the menu that a right press
//! opens on them.
use crate::ruwel::text_context_menu::{HasTextMenu, OpenTextMenu, TextMenuKeys, TextMenuState, TextMenuTarget};
use crate::ruwel::{UiKey, popup};
use rune::{El, PointerButton, TextHit, TextSelection, Tx};
use std::ops::Range;
use std::rc::Rc;

/// A text that a document draws.
pub(super) struct Text {
    /// The key of the block around it: the text itself has none.
    pub key: String,
    pub content: String,
    /// The key and the bytes of each link in it.
    pub links: Vec<(String, Range<usize>)>,
    /// The source of each image drawn in it, with the byte of `content` where the image is.
    pub images: Vec<(usize, String)>,
}

/// A document's texts, from the first to the last.
pub(super) type Texts = Rc<Vec<Text>>;

/// The one of `texts` at `path` in Rune's tree, and its place among them.
fn at_path<'a>(texts: &'a [Text], path: &str) -> Option<(usize, &'a Text)> {
    // Rune's path has `#!docs%2Fa_0` for the key `docs/a_0`.
    let block = path.rsplit('/').nth(1)?;
    let key = block.strip_prefix("#!").map_or(block.into(), |key| key.replace("%2F", "/").replace("%25", "%"));
    texts.iter().enumerate().find(|(_, text)| text.key == key)
}

/// The word a right press at the caret position `at` of `text` selects, as in Jewel: the one `at` touches, if any.
/// Between a word and punctuation Jewel goes by the side the press is on, which `at` doesn't tell: it's the word here,
/// except beside one of `links`, as a press on the link itself selects nothing.
fn pressed_word(text: &str, at: usize, links: &[(String, Range<usize>)]) -> Range<usize> {
    let (before, after) = (text[..at].chars().next_back(), text[at..].chars().next());
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let solid = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    if solid(after) && links.iter().any(|(_, link)| link.end == at) { return rune::text::word_at(text, at) }
    if let Some(c) = before && solid(before) && links.iter().any(|(_, link)| link.start == at) { return rune::text::word_at(text, at - c.len_utf8()) }
    if solid(after) && (word(after) || !word(before)) { return rune::text::word_at(text, at) }
    match before { Some(c) if solid(before) => rune::text::word_at(text, at - c.len_utf8()), _ => at..at }
}

/// What copying `selection` gives.
pub(super) fn copied(selection: &TextSelection, texts: &[Text]) -> String {
    let parts: Vec<Part> = selection.texts().iter().filter(|text| !text.range().is_empty())
        .filter_map(|text| Some(Part { n: at_path(texts, text.path())?.0, range: text.range() })).collect();
    copied_parts(&parts, texts)
}

/// The bytes `range` of the text `n`.
struct Part { n: usize, range: Range<usize> }

/// What copying `parts` of `texts` gives: each text on a line of its own, an item's bullet or number too, with the
/// source of the images in it, as in Jewel. An image at an end of a text is in it when that end is selected.
fn copied_parts(parts: &[Part], texts: &[Text]) -> String {
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else { return String::new() };
    let lines: Vec<String> = (first.n..=last.n).filter_map(|n| {
        // A text between the others that isn't one of them has only images.
        let range = parts.iter().find(|part| part.n == n).map_or(0..0, |part| part.range.clone());
        let Text { content, images, .. } = &texts[n];
        let mut line = content[range.clone()].to_owned();
        for (at, source) in images.iter().rev() {
            let inside = range.start < *at && *at < range.end;
            let at_end = (*at == 0 && range.start == 0) || (*at == content.len() && range.end == *at);
            if inside || at_end { line.insert_str(at - range.start, source) }
        }
        (!line.is_empty()).then_some(line)
    }).collect();
    lines.join("\n")
}

/// `body`, the document keyed `key` with `texts`, with the text menu of a right press, as Jewel's: Copy, at the
/// press. A press in the selection keeps it, and one on another word selects the word. One on a link or beside the
/// texts leaves nothing selected.
pub(super) fn menu_area<S: HasTextMenu>(s: &S, body: El, key: &UiKey, texts: Texts) -> El {
    let popup_open = s.ix().popup.is_some();
    let keys = TextMenuKeys::derived(key.clone());
    body.on_any_press_seen(move |_: &mut S, seen: rune::el::PressSeen, tx: &mut Tx| {
        if seen.button != PointerButton::Secondary || !seen.on_self || popup_open { return }
        tx.instant();
        // Rune asks the boxes of the link. The caret position is also a link's end for a press beside the link.
        let on_link = texts.iter().flat_map(|text| &text.links).any(|(key, _)| tx.is_hovered(key));
        let selection = tx.text_selection().cloned();
        let (keys, texts, at) = (keys.clone(), texts.clone(), (seen.at[0], seen.at[1]));
        tx.text_at_in(keys.field.as_str().to_owned(), at.0, at.1, false, move |s: &mut S, hit, tx| {
            let selected = |hit: &TextHit| selection.iter().flat_map(TextSelection::texts).any(|t| t.path() == hit.path() && t.range().start <= hit.offset() && hit.offset() <= t.range().end);
            // A link takes the press as nothing to select, even one in the selection.
            let hit = hit.filter(|_| !on_link);
            let copy = if let Some(selection) = &selection && hit.as_ref().is_some_and(selected) {
                copied(selection, &texts)
            } else {
                let word = hit.and_then(|hit| {
                    let (n, text) = at_path(&texts, hit.path())?;
                    let range = pressed_word(&text.content, hit.offset(), &text.links);
                    (!range.is_empty()).then(|| (hit.path().to_owned(), Part { n, range }))
                });
                match word {
                    Some((path, part)) => {
                        let copy = copied_parts(std::slice::from_ref(&part), &texts);
                        tx.select_text(path, part.range);
                        copy
                    }
                    None => { tx.clear_text_selection(); String::new() }
                }
            };
            popup::opened(s, keys.menu.clone());
            *s.text_menu_mut() = TextMenuState { open: Some(OpenTextMenu { keys, at, selected: !copy.is_empty(), target: TextMenuTarget::Selection(copy) }), ..Default::default() };
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::markdown::{MarkdownContents, MarkdownDocument, MarkdownImage, MarkdownImageContent, markdown_with_menu};
    use crate::ruwel::text_context_menu::text_context_menu;
    use crate::ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme};
    use rune::{Runtime, col, el};

    #[derive(Default)]
    struct Page { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, menu: TextMenuState<Page>, opened: usize }
    impl HasIx for Page {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for Page { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
    impl HasTextMenu for Page {
        fn text_menu(&self) -> &TextMenuState<Page> { &self.menu }
        fn text_menu_mut(&mut self) -> &mut TextMenuState<Page> { &mut self.menu }
    }

    /// `source` 296 points wide in a window of 320 by 400, with its images drawn 8 points wide.
    fn show(source: &str) -> (Runtime<Page>, rune::clipboard::MemoryClipboard) {
        let view = |s: &Page, cx: &mut rune::Cx<Page>| {
            let t = Theme::light();
            let image = |_: MarkdownImage| Some(MarkdownImageContent::new((8.0, 8.0), el()));
            let contents = MarkdownContents { selectable: true, images: &image, ..Default::default() };
            let doc = markdown_with_menu(s, cx, &t, "docs/doc", &s.doc, 296.0, true, &t.scrollbar.system_style(cx), |s: &mut Page, _: &str| s.opened += 1, contents);
            let none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]);
            col().w_full().h_full().items_start().child(doc).children(text_context_menu(cx, s, &t, &none))
        };
        let mut rt = crate::ruwel::fonts::runtime(Page { doc: MarkdownDocument::parse(source), ..Default::default() }, view, (320.0, 400.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        (rt, clipboard)
    }

    fn press(rt: &mut Runtime<Page>, (x, y): (f32, f32), button: PointerButton) {
        rt.pointer_move(x, y);
        rt.frame(0.1);
        rt.button_down(x, y, button);
        rt.frame(0.1);
        rt.button_up(x, y, button);
        for _ in 0..3 { rt.frame(0.1); }
    }

    /// The left end of the middle of the block `key` of the document.
    fn left(rt: &Runtime<Page>, key: &str) -> (f32, f32) {
        let (_, y) = rt.find(&format!("docs/doc_{key}")).unwrap();
        (rt.elements().iter().find(|e| e.key.as_deref() == Some(&format!("docs/doc_{key}"))).unwrap().rect[0], y)
    }

    fn drag(rt: &mut Runtime<Page>, from: (f32, f32), to: (f32, f32)) {
        rt.pointer_move(from.0, from.1);
        rt.pointer_down(from.0, from.1);
        rt.frame(0.1);
        rt.pointer_move(to.0, to.1);
        rt.frame(0.1);
        rt.pointer_up(to.0, to.1);
        rt.frame(0.1);
    }

    /// Whether the menu is open, and then whether its Copy is enabled.
    fn menu(rt: &Runtime<Page>) -> Option<bool> { rt.state.menu.open.as_ref().map(|open| open.selected) }

    #[test]
    fn a_right_press_selects_the_word_and_copy_copies_it() {
        let (mut rt, clipboard) = show("Some words\n\nlast");
        let (x, y) = left(&rt, "0");
        press(&mut rt, (x + 45.0, y), PointerButton::Secondary);
        assert_eq!((menu(&rt), rt.selected_text().as_deref()), (Some(true), Some("words")));
        let copy = rt.find("docs/doc.copy").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!((menu(&rt), clipboard.text().as_deref().map(String::as_str)), (None, Some("words")));
        assert_eq!(rt.selected_text().as_deref(), Some("words"), "the selection stays");
    }

    /// The paragraph between has no text that Rune counts as selected, only an image.
    #[test]
    fn a_right_press_in_a_selection_copies_all_of_it() {
        let (mut rt, clipboard) = show("first\n\n![only](a.png)\n\nlast words");
        let (from, (x, y)) = (left(&rt, "0"), left(&rt, "2"));
        drag(&mut rt, (from.0 + 0.5, from.1), (x + 21.0, y));
        // On the right half of the last selected letter.
        press(&mut rt, (x + 19.5, y), PointerButton::Secondary);
        assert_eq!((menu(&rt), rt.selected_text().as_deref()), (Some(true), Some("first\n\nlast")));
        let copy = rt.find("docs/doc.copy").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("first\n ![only](a.png) \nlast"));
    }

    #[test]
    fn a_right_press_on_a_link_or_beside_the_text_leaves_nothing_selected() {
        let (mut rt, _) = show("Some words\n\n[a link](url)");
        let ((x, y), link) = (left(&rt, "0"), rt.find("docs/doc_1.link_0").unwrap());
        for at in [link, (x + 250.0, y)] {
            for selected in [None, Some("Some"), Some("Some words\na link")] {
                // The second selection has the link in it.
                match selected { Some("Some") => drag(&mut rt, (x + 0.5, y), (x + 34.0, y)), Some(_) => drag(&mut rt, (x + 0.5, y), (link.0 + 200.0, link.1)), None => {} }
                assert_eq!(rt.selected_text().as_deref(), selected);
                press(&mut rt, at, PointerButton::Secondary);
                assert_eq!((menu(&rt), rt.selected_text(), rt.state.opened), (Some(false), None, 0), "{at:?}, {selected:?}");
                rt.key(rune::Key::Escape.into());
                rt.frame(0.1);
                assert_eq!(menu(&rt), None);
            }
        }
    }

    /// Measured in Jewel. The caret is at the link's end for a press on either side of that end.
    #[test]
    fn a_right_press_on_the_character_beside_a_link_is_not_on_the_link() {
        for (before, word) in [(true, "a"), (false, ".")] {
            let (mut rt, _) = show("Some words\n\nSee [a link](url).\n\nlast");
            let [x, y, w, h] = rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc_1.link_0")).unwrap().rect;
            let (from, to) = (left(&rt, "0"), left(&rt, "2"));
            let at = if before { x - 1.0 } else { x + w + 1.0 };
            press(&mut rt, (at, y + h / 2.0), PointerButton::Secondary);
            assert_eq!((menu(&rt), rt.selected_text().as_deref()), (Some(true), Some(word)), "{at} beside {x} to {}", x + w);
            rt.key(rune::Key::Escape.into());
            rt.frame(0.1);
            drag(&mut rt, (from.0 + 0.5, from.1), (to.0 + 40.0, to.1));
            press(&mut rt, (at, y + h / 2.0), PointerButton::Secondary);
            assert_eq!((menu(&rt), rt.selected_text().as_deref()), (Some(true), Some("Some words\nSee a link.\nlast")));
        }
    }

    /// Measured in Jewel, at each point of such a line: a space gives the word that touches it at the nearer end.
    #[test]
    fn a_right_press_takes_the_word_under_it_or_the_one_a_space_touches() {
        let text = "One two, x  (yz) it's";
        for (at, word) in [(0, "One"), (2, "One"), (3, "One"), (4, "two"), (7, "two"), (8, ","), (10, "x"), (11, ""), (12, "("), (14, "yz"), (16, ")"), (19, "it's"), (21, "it's")] {
            assert_eq!(&text[pressed_word(text, at, &[])], word, "at {at}");
        }
        // Beside a link the press is on the other character, as one on the link selects nothing.
        let link = [("yz".to_owned(), 13..15)];
        for (at, word) in [(13, "("), (15, ")")] { assert_eq!(&text[pressed_word(text, at, &link)], word, "at {at} beside the link") }
    }
}
