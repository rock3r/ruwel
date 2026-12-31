//! The texts of a document that people can select: what copying them gives, and the menu that a right press
//! opens on them.
use crate::ruwel::landed_press::{on_landed_press, word_at};
use crate::ruwel::text_context_menu::{HasTextMenu, OpenTextMenu, TextMenuKeys, TextMenuState, TextMenuTarget};
use crate::ruwel::{ChainHandlers, Theme, UiKey, popup, theme::Texts as FixedTexts};
use rune::{El, PointerButton, TextSelection, Tx};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use super::{parse::Block, write};

/// A text that a document draws.
#[derive(Clone)]
pub(super) struct Text {
    /// The key of the block around it: the text itself has none.
    pub key: String,
    pub content: String,
    /// The key and the bytes of each link in it.
    pub links: Vec<(String, Range<usize>)>,
    /// The source of each image drawn in it, with the byte of `content` where the image is.
    pub images: Vec<(usize, String)>,
    /// The bytes of the parsed text that each image drawn or failed takes, and how many `content` has for it.
    pub replaced: Vec<(Range<usize>, usize)>,
}

impl Text {
    /// The bytes of the parsed text for the bytes `range` of `content`, with the whole of each image in it.
    fn parsed(&self, range: Range<usize>) -> Range<usize> {
        let (mut start, mut end) = (range.start, range.end);
        // Where the last image ends in `content` and in the parsed text. Either can be the longer one.
        let (mut shown, mut parsed) = (0, 0);
        for (image, len) in &self.replaced {
            let at = shown + image.start - parsed;
            (shown, parsed) = (at + len, image.end);
            if range.start >= shown && range.start > 0 { start = parsed + range.start - shown } else if range.start > at { start = image.start }
            if range.end > at || range.end == self.content.len() { end = if range.end < shown { image.end } else { parsed + range.end - shown } }
        }
        start..end
    }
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
    if solid(after) && links.iter().any(|(_, link)| link.end == at) { return word_at(text, at) }
    if let Some(c) = before && solid(before) && links.iter().any(|(_, link)| link.start == at) { return word_at(text, at - c.len_utf8()) }
    if solid(after) && (word(after) || !word(before)) { return word_at(text, at) }
    match before { Some(c) if solid(before) => word_at(text, at - c.len_utf8()), _ => at..at }
}

/// What copying `selection` gives.
pub(super) fn copied(selection: &TextSelection, texts: &[Text]) -> String { copied_parts(&selected_parts(selection, texts), texts) }

/// The parts of `texts` in `selection`.
fn selected_parts(selection: &TextSelection, texts: &[Text]) -> Vec<Part> {
    selection.texts().iter().filter(|text| !text.range().is_empty()).filter_map(|text| Some(Part { n: at_path(texts, text.path())?.0, range: text.range() })).collect()
}

/// Where the menu finds the texts of a document.
pub(super) enum Source {
    /// All of its blocks are drawn, with these texts.
    Whole(Texts, Arc<Vec<Arc<Block>>>),
    Lazy(Rc<LazyTexts>),
}

impl Source {
    /// What is selected as `tx`'s handler runs.
    fn selected(&self, tx: &Tx) -> Option<Picked> {
        match self {
            Source::Whole(texts, blocks) => Some(Picked { parts: selected_parts(tx.text_selection()?, texts), texts: texts.clone(), blocks: 0..blocks.len() }),
            Source::Lazy(lazy) => lazy.picked(tx.virtual_document_selection()?),
        }
    }

    /// The text at `path` in Rune's tree, with none of it picked, and its place in it.
    fn at(&self, path: &str) -> Option<(Picked, usize)> {
        let (texts, blocks) = match self {
            Source::Whole(texts, blocks) => (texts.clone(), 0..blocks.len()),
            Source::Lazy(lazy) => {
                let row = path.split('/').find_map(|part| part.strip_suffix(ROW)?.rsplit('_').next()?.parse::<usize>().ok()).and_then(|id| lazy.ids.iter().position(|i| *i == id))?;
                (Rc::new(lazy.texts(row..row + 1)), row..row + 1)
            }
        };
        let n = at_path(&texts, path)?.0;
        Some((Picked { texts, parts: Vec::new(), blocks }, n))
    }

    fn blocks(&self) -> &[Arc<Block>] { match self { Source::Whole(_, blocks) => blocks, Source::Lazy(lazy) => &lazy.blocks } }
}

/// `parts` of `texts`, which are the ones of the document's `blocks`.
struct Picked { texts: Texts, parts: Vec<Part>, blocks: Range<usize> }

impl Picked {
    /// Whether the byte `at` of the text keyed `key` is in the parts, or at an end of one.
    fn has(&self, key: &str, at: usize) -> bool { self.parts.iter().any(|part| self.texts[part.n].key == key && part.range.start <= at && at <= part.range.end) }

    /// What copying the parts gives as Markdown, with the blocks of the whole document.
    fn markdown(&self, blocks: &[Arc<Block>], fixed: &FixedTexts) -> String {
        let (Some(first), Some(last)) = (self.parts.first(), self.parts.last()) else { return String::new() };
        let (from, to) = (self.texts[first.n].parsed(first.range.clone()).start, self.texts[last.n].parsed(last.range.clone()).end);
        write::markdown(&blocks[self.blocks.clone()], (first.n, from), (last.n, to), fixed)
    }
}

/// What the keys of a lazy document's rows end with.
pub(super) const ROW: &str = ".row";

/// The texts of a document that draws only the blocks in view, one in each row.
pub(super) struct LazyTexts {
    pub key: String,
    pub blocks: Arc<Vec<Arc<Block>>>,
    pub ids: Arc<Vec<usize>>,
    /// The theme's texts, for the titles of alerts.
    pub fixed: FixedTexts,
    /// The texts of the rows that this view has built. Rune keeps the rows at both ends of a selection built when they
    /// leave the view, so those are always here, and a selection's bytes fit them.
    pub drawn: RefCell<HashMap<usize, Vec<Text>>>,
}

impl LazyTexts {
    /// The texts of `rows`. An image in a row that isn't built is its source, as nothing says how it is drawn.
    fn texts(&self, rows: Range<usize>) -> Vec<Text> {
        let drawn = self.drawn.borrow();
        rows.flat_map(|row| drawn.get(&row).cloned().unwrap_or_else(|| {
            let mut texts = Vec::new();
            block_texts(format!("{}_{}", self.key, self.ids[row]), &self.blocks[row], 0, &self.fixed, &mut texts);
            texts
        })).collect()
    }

    fn picked(&self, range: &rune::VirtualDocumentCopyRange) -> Option<Picked> {
        let (start, end) = (range.start(), range.end());
        let blocks = start.row_index()..end.row_index() + 1;
        if blocks.is_empty() || blocks.end > self.blocks.len() { return None }
        let texts = self.texts(blocks.clone());
        let (first, last) = (at_path(&texts, start.child_path())?.0, at_path(&texts, end.child_path())?.0);
        let mut parts: Vec<Part> = (first..=last).map(|n| {
            let content = &texts[n].content;
            Part { n, range: (if n == first { content.floor_char_boundary(start.byte_offset()) } else { 0 })..(if n == last { content.floor_char_boundary(end.byte_offset()) } else { content.len() }) }
        }).collect();
        // A selection that ends at the start of a text, or starts at the end of one, has nothing of it.
        if parts.last().is_some_and(|part| part.range.is_empty()) { parts.pop(); }
        if parts.first().is_some_and(|part| part.range.is_empty()) { parts.remove(0); }
        Some(Picked { texts: Rc::new(texts), parts, blocks })
    }

    /// What copying `range` gives.
    pub fn copied(&self, range: &rune::VirtualDocumentCopyRange) -> Option<String> { self.picked(range).map(|picked| copied_parts(&picked.parts, &picked.texts)) }
}

/// Adds the texts of `block`, keyed `key`, that the view draws when the app gives no image for it. `level` is how many
/// lists it is in. Without links, as only a right press reads them, and it lands on a row that is drawn.
fn block_texts(key: String, block: &Block, level: usize, fixed: &FixedTexts, out: &mut Vec<Text>) {
    let nested = |blocks: &[Block], key: &str, level, out: &mut Vec<Text>| for (i, block) in blocks.iter().enumerate() { block_texts(format!("{key}_{i}"), block, level, fixed, out) };
    match block {
        Block::Paragraph(i) | Block::Heading(_, i) => out.push(super::plain(&key, &i.text)),
        Block::Code(code, _) => out.push(super::plain(&key, code)),
        Block::Alert(alert, blocks) => {
            out.push(super::plain(&format!("{key}.title"), alert.title(fixed)));
            nested(blocks, &key, level, out);
        }
        Block::Quote(blocks) | Block::Item(blocks) => nested(blocks, &key, level, out),
        Block::Attributed(_, block) => block_texts(key, block, level, fixed, out),
        Block::List(list) => {
            let level = if list.outermost { 0 } else { level };
            for (i, blocks) in list.items.iter().enumerate() {
                let key = format!("{key}_{i}");
                out.push(super::plain(&format!("{key}.marker"), &super::marker(list, level, i)));
                nested(blocks, &key, level + 1, out);
            }
        }
        Block::Table(table) => for (n, row) in table.rows.iter().enumerate() {
            out.extend(row.iter().enumerate().map(|(column, cell)| super::plain(&format!("{key}_{n}_{column}"), &cell.text)));
        },
        Block::FrontMatter(rows) => for (n, row) in rows.iter().enumerate() { nested(row, &format!("{key}_{n}"), 0, out) },
        Block::Rule => {}
    }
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

/// `body`, the document keyed `key` with the texts of `source`, with the text menu of a right press, as Jewel's: Copy,
/// at the press. A press in the selection keeps it, and one on another word selects the word. One on a link or beside
/// the texts leaves nothing selected. With `as_markdown`, the menu also has Copy as Markdown.
pub(super) fn menu_area<S: HasTextMenu>(s: &S, t: &Theme, body: El, key: &UiKey, source: Source, as_markdown: bool) -> El {
    let popup_open = s.ix().popup.is_some();
    let (keys, source, fixed) = (TextMenuKeys::derived(key.clone()), Rc::new(source), Rc::new(t.texts.clone()));
    // Rune selects the word under a right press itself, before it says where the press landed. So this reads the selection
    // and the hovered link as the button goes down.
    let before: Rc<RefCell<(Option<String>, Option<Picked>)>> = Rc::default();
    let (seen, texts) = (before.clone(), source.clone());
    let body = body.chain_on_any_press(move |_: &mut S, button, _, tx: &mut Tx| {
        // Rune asks the boxes of the link. The caret position is also a link's end for a press beside the link.
        if button == PointerButton::Secondary { seen.replace((tx.hovered().map(str::to_owned), texts.selected(tx))); }
    });
    on_landed_press(body, key.as_str(), PointerButton::Secondary, move |s: &mut S, press, tx: &mut Tx| {
        if popup_open { return }
        tx.instant();
        let (hovered, selection) = before.take();
        // A link takes the press as nothing to select, even one in the selection.
        let hit = press.text.and_then(|hit| {
            let (text, n) = source.at(hit.path())?;
            let on_link = text.texts[n].links.iter().any(|(key, _)| hovered.as_ref() == Some(key));
            (!on_link).then_some((hit, text, n))
        });
        let picked = match (selection, hit) {
            (Some(selection), Some((hit, text, n))) if selection.has(&text.texts[n].key, hit.offset()) => Some(selection),
            (_, hit) => {
                let word = hit.and_then(|(hit, text, n)| {
                    let range = pressed_word(&text.texts[n].content, hit.offset(), &text.texts[n].links);
                    (!range.is_empty()).then(|| (hit.path().to_owned(), Picked { parts: vec![Part { n, range }], ..text }))
                });
                match &word { Some((path, word)) => tx.select_text(path.clone(), word.parts[0].range.clone()), None => tx.clear_text_selection() }
                word.map(|word| word.1)
            }
        };
        let text = picked.as_ref().map_or(String::new(), |picked| copied_parts(&picked.parts, &picked.texts));
        let markdown = as_markdown.then(|| picked.map_or(String::new(), |picked| picked.markdown(source.blocks(), &fixed)));
        popup::opened(s, keys.menu.clone());
        *s.text_menu_mut() = TextMenuState { open: Some(OpenTextMenu { keys: keys.clone(), at: press.at, selected: !text.is_empty(), target: TextMenuTarget::Selection { text, markdown } }), ..Default::default() };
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
    struct Page { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, menu: TextMenuState<Page>, opened: usize, as_markdown: bool }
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
            let image = |i: MarkdownImage| Some(if i.url == "gone.png" { MarkdownImageContent::failed() } else { MarkdownImageContent::new((8.0, 8.0), el()) });
            let contents = MarkdownContents { selectable: true, copy_as_markdown: s.as_markdown, images: &image, ..Default::default() };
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

    #[test]
    fn copy_as_markdown_is_in_the_menu_when_the_app_asks_for_it() {
        let (mut rt, _) = show("One");
        let at = left(&rt, "0");
        press(&mut rt, (at.0 + 5.0, at.1), PointerButton::Secondary);
        assert!(rt.find("docs/doc.copy").is_some() && rt.find("docs/doc.copy_as_markdown").is_none());

        let (mut rt, clipboard) = show("# One **two**\n\n![a](a.png) three ![b](gone.png) ![c](c.png)\n\n- [four](u) five");
        rt.state.as_markdown = true;
        rt.update(|_, _| {});
        rt.frame(0.1);
        let ((x, y), to) = (left(&rt, "0"), left(&rt, "2_0_0"));
        drag(&mut rt, (x + 0.5, y), (to.0 + 23.0, to.1));
        assert_eq!(rt.selected_text().as_deref().and_then(|t| t.rsplit('\n').next().map(str::to_owned)).as_deref(), Some("•\tfour"));
        press(&mut rt, (x + 5.0, y), PointerButton::Secondary);
        let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("# One **two**\n\n![a](a.png) three ![b](gone.png) ![c](c.png)\n\n- [four](u)"));

        // The word is after an image, which has no bytes in the text shown.
        let (x, y) = left(&rt, "1");
        press(&mut rt, (x + 25.0, y), PointerButton::Primary);
        press(&mut rt, (x + 25.0, y), PointerButton::Secondary);
        assert_eq!(rt.selected_text().as_deref(), Some("three"));
        let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("three"));

        // A failed image shows the address of its link, which is longer than its source.
        let (mut rt, clipboard) = show("[![](gone.png)](https://example.com/a/long/address)\\\nthree");
        rt.state.as_markdown = true;
        rt.update(|_, _| {});
        rt.frame(0.1);
        let (x, y) = left(&rt, "0");
        press(&mut rt, (x + 5.0, y + 9.0), PointerButton::Secondary);
        assert_eq!(rt.selected_text().as_deref(), Some("three"));
        let copy = rt.find("docs/doc.copy_as_markdown").unwrap();
        press(&mut rt, copy, PointerButton::Primary);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("three"));
    }

    /// An image that a selection ends beside isn't in it, and one that it ends in is.
    #[test]
    fn a_part_of_what_is_shown_is_a_part_of_the_parsed_text() {
        // Parsed "ab III cd FFFFF ef III", with the first and the last image drawn and the other one failed.
        let text = Text { key: String::new(), content: "ab cd FF ef ".into(), links: Vec::new(), images: Vec::new(), replaced: vec![(3..7, 0), (10..15, 2), (19..22, 0)] };
        for (shown, parsed) in [(0..2, 0..2), (0..3, 0..3), (3..5, 7..9), (2..4, 2..8), (4..6, 8..10), (4..7, 8..15), (7..9, 10..16), (8..9, 15..16), (0..12, 0..22), (8..11, 15..18)] {
            assert_eq!(text.parsed(shown.clone()), parsed, "{shown:?}");
        }
        // Parsed "ab III cd II ef", with a longer text for the first image, which failed, and the last one drawn.
        let text = Text { key: String::new(), content: "ab FFFFFFFF cd  ef".into(), links: Vec::new(), images: Vec::new(), replaced: vec![(3..6, 8), (10..12, 0)] };
        for (shown, parsed) in [(0..2, 0..2), (0..3, 0..3), (0..5, 0..6), (5..9, 3..6), (3..11, 3..6), (5..13, 3..8), (11..14, 6..9), (12..18, 7..15), (16..18, 13..15)] {
            assert_eq!(text.parsed(shown.clone()), parsed, "{shown:?}");
        }
        // Parsed "alt after", with a mark before the first image, which failed.
        let text = Text { key: String::new(), content: "[mark]alt after".into(), links: Vec::new(), images: Vec::new(), replaced: vec![(0..3, 9)] };
        for (shown, parsed) in [(0..15, 0..9), (6..9, 0..3), (6..15, 0..9), (9..15, 3..9), (10..15, 4..9)] {
            assert_eq!(text.parsed(shown.clone()), parsed, "{shown:?}");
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
