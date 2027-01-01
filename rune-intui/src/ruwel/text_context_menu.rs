//! Jewel's text context menu (`TextContextMenu` in `TextContextMenu.kt`): the menu a right press
//! opens on a text field, with Cut, Copy and Paste with their icons, a divider, and Select All, each
//! with its keybinding hint. It is a context menu (`ruwel::context_menu`): it opens where the press
//! went down, 2 pt lower, and its items, keys and dismissal are a menu's ([menus.md]).
//!
//! What the right press does to the field, as the headless oracle measures Jewel's
//! (`text_context_menu` fixture):
//!
//! - **The focus stays where it is.** An unfocused field stays unfocused, and a control that had
//!   the focus keeps it. The items act on the field all the same.
//! - **The selection.** A press outside the selection, or with none, selects the word under the
//!   pointer (`landed_press::word_at`, the word a double-click selects). A press inside the selection
//!   keeps it, for Cut and Copy.
//! - **The items.** Cut and Copy are enabled with a selection. Paste is enabled when the clipboard
//!   holds text, which the menu reads as it opens. Copy leaves the caret at the selection's end; Cut
//!   removes the selection; Select all selects the whole text.
//!
//! The field keeps Rune's own field menu away with an `on_secondary_press` of its own, so Rune
//! moves neither the focus nor the caret on the press. The area hears the press as it goes down, with
//! the byte under it (`landed_press`), as `context_menu_area` does.
//!
//! Text that people can select and not edit has the same menu with only Copy
//! ([`TextMenuTarget::Selection`], `markdown_with_menu`).
//!
//! The app keeps one [`TextMenuState`] for all its texts, as only one menu is open at a time, and
//! attaches [`text_context_menu`] at the window root, after everything it covers.
//!
//! [menus.md]: ../../../docs/menus.md
use super::context_menu::context_menu;
use super::icons::AllIconsKeys;
use super::landed_press::{on_landed_press_in_field, word_at};
use super::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState};
use super::menu_position::HorizontalAlignment;
use super::{HasIx, Icons, Theme, UiKey, popup};
use rune::{Cx, El, PointerButton, TextEdit, Tx};
use std::rc::Rc;

/// A field's keys: the field box's, its menu's, and its four items', as Jewel's test tags and derived
/// keys name them. A `const` writes them with [`UiKey::lit`]; a field built at run time, such as a
/// row's, takes [`TextMenuKeys::derived`] (#583).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextMenuKeys {
    pub field: UiKey,
    pub menu: UiKey,
    pub cut: UiKey,
    pub copy: UiKey,
    pub paste: UiKey,
    pub select_all: UiKey,
}

impl TextMenuKeys {
    /// The keys of the field keyed `field`, the others derived from it as Ruwel derives a
    /// component's parts (`<field>.menu`, `<field>.cut`, `<field>.copy`, `<field>.paste` and
    /// `<field>.select_all`, `ruwel::derived_keys`).
    pub fn derived(field: impl Into<UiKey>) -> TextMenuKeys {
        let field: UiKey = field.into();
        let part = |p: &str| UiKey::from(format!("{field}.{p}"));
        TextMenuKeys { menu: part("menu"), cut: part("cut"), copy: part("copy"), paste: part("paste"), select_all: part("select_all"), field }
    }
}

/// How a text menu reaches its field's text: a closure, which may capture what it needs, such as
/// the row the field is in (#442).
pub type EditAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;

/// What a text menu acts on.
pub enum TextMenuTarget<S> {
    /// A text field: how to reach its text, and whether it had the focus as the menu opened.
    Field { edit: EditAccess<S>, focused: bool },
    /// Text that people can select and not edit: what Copy copies, and what Copy as Markdown does if the menu has it.
    Selection { text: String, markdown: Option<String> },
}
impl<S> Clone for TextMenuTarget<S> {
    fn clone(&self) -> Self {
        match self {
            TextMenuTarget::Field { edit, focused } => TextMenuTarget::Field { edit: edit.clone(), focused: *focused },
            TextMenuTarget::Selection { text, markdown } => TextMenuTarget::Selection { text: text.clone(), markdown: markdown.clone() },
        }
    }
}

/// The text the menu is open on: its keys, where the press went down in window points, whether it had a
/// selection once the press set it, and what the menu acts on.
pub struct OpenTextMenu<S> {
    pub keys: TextMenuKeys,
    pub at: (f32, f32),
    pub selected: bool,
    pub target: TextMenuTarget<S>,
}
impl<S> Clone for OpenTextMenu<S> {
    fn clone(&self) -> Self { OpenTextMenu { keys: self.keys.clone(), at: self.at, selected: self.selected, target: self.target.clone() } }
}

/// The app's text menu: the field it is open on, if any, its `MenuState`, and whether the clipboard
/// held text as it opened.
pub struct TextMenuState<S> {
    pub open: Option<OpenTextMenu<S>>,
    pub menu: MenuState,
    pub can_paste: bool,
}
impl<S> Default for TextMenuState<S> {
    fn default() -> Self { TextMenuState { open: None, menu: MenuState::default(), can_paste: false } }
}

/// An app whose text fields have Jewel's menu.
pub trait HasTextMenu: HasIx + Sized + 'static {
    fn text_menu(&self) -> &TextMenuState<Self>;
    fn text_menu_mut(&mut self) -> &mut TextMenuState<Self>;
}

/// The keybinding hints Jewel's standalone theme shows: the command key on macOS, Ctrl elsewhere.
#[cfg(target_os = "macos")]
const KEYS: [&[&str]; 4] = [&["⌘", "X"], &["⌘", "C"], &["⌘", "V"], &["⌘", "A"]];
#[cfg(not(target_os = "macos"))]
const KEYS: [&[&str]; 4] = [&["Ctrl", "X"], &["Ctrl", "C"], &["Ctrl", "V"], &["Ctrl", "A"]];

/// The field box `field` (a text field keyed `keys.field`) as the area of its menu: a secondary
/// press on it, while no popup is open, sets the selection as Jewel's does and opens the menu at the
/// press point. `field` must keep Rune's field menu away, as `text_field_with_menu`'s does. Its input
/// can be an app's own `rune::text_input`.
pub fn text_menu_area<S: HasTextMenu>(_cx: &Cx<S>, s: &S, field: El, keys: TextMenuKeys, enabled: bool, edit: EditAccess<S>) -> El {
    let popup_open = super::popup::another_open(s);
    let field_key = keys.field.as_str().to_owned();
    on_landed_press_in_field(field, field_key, PointerButton::Secondary, move |s: &mut S, press, tx: &mut Tx| {
        if popup_open || !enabled { return }
        tx.instant();
        if let Some(at) = press.input_offset().filter(|_| edit(s).preedit().is_none()) {
            let e = edit(s);
            let (a, b) = e.range();
            if a == b || at < a || at > b {
                let w = word_at(&e.text, at);
                e.set_selection(w.start, w.end);
            }
        }
        let (a, b) = edit(s).range();
        // The window point: `context_menu` turns it into the field's points with the field as drawn.
        let field_focused = edit(s).focused;
        let open = OpenTextMenu { keys: keys.clone(), at: press.at, selected: a != b, target: TextMenuTarget::Field { edit: edit.clone(), focused: field_focused } };
        *s.text_menu_mut() = TextMenuState { open: Some(open), menu: MenuState::default(), can_paste: false };
        tx.read_clipboard(|s: &mut S, content: &rune::ClipboardContent, _| s.text_menu_mut().can_paste = !content.text().is_empty());
        popup::opened(s, keys.menu.clone());
        // Ruwel tracks the focus of its controls, and Rune that of a text input: a focused field
        // takes the focus back when the menu closes, as Compose's never lost it.
        if field_focused { s.ix_mut().focused_behind = Some(keys.field.clone()) }
    })
}

/// The open text menu, if any: attach it at the window root, after everything it covers.
pub fn text_context_menu<S: HasTextMenu>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons) -> Option<El> {
    let m = s.text_menu();
    let open = m.open.clone()?;
    let on_dismiss: Dismiss<S> = Rc::new(|s: &mut S, _, tx| {
        // A click outside the native menu that focused a control behind it (`Ix::focused_behind`
        // cleared) took the focus from the field, which kept it in Jewel's main window while the
        // menu was open: Compose collapses the field's selection to its end as it loses the focus.
        let open = s.text_menu_mut().open.take();
        if let Some(OpenTextMenu { keys, target: TextMenuTarget::Field { edit, focused: true }, .. }) = open && s.ix().focused_behind.is_none() && s.ix().focused.as_ref().is_some_and(|f| *f != keys.field) {
            let e = edit(s);
            let (_, b) = e.range();
            e.set_selection(b, b);
        }
        popup::closed(s, tx)
    });
    let props: MenuProps<S> = MenuProps { key: open.keys.menu.clone(), anchor: open.keys.field.clone(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                            state: |s: &S| &s.text_menu().menu, state_mut: |s: &mut S| &mut s.text_menu_mut().menu, on_dismiss };
    let (selected, k, texts) = (open.selected, open.keys.clone(), &t.texts);
    let edit = match open.target {
        TextMenuTarget::Field { edit, .. } => edit,
        TextMenuTarget::Selection { text, markdown } => {
            let copy = MenuItem::with_tx(k.copy, texts.copy.clone(), move |_: &mut S, tx: &mut Tx| tx.copy(text.clone()));
            let copy = copy.icon(AllIconsKeys::Actions::Copy).keybinding(KEYS[1]).enabled(selected);
            let mut entries = vec![MenuEntry::Item(copy)];
            if let Some(markdown) = markdown {
                entries.push(MenuEntry::Item(MenuItem::with_tx(format!("{}.copy_as_markdown", k.field), texts.copy_as_markdown.clone(), move |_: &mut S, tx: &mut Tx| tx.copy(markdown.clone())).enabled(selected)));
            }
            // The text stays selected after a press on the menu, as in Jewel.
            return Some(context_menu(cx, s, t, icons, props, open.at, entries).keeps_text_selection());
        }
    };
    let (cut, copy, paste, all) = (edit.clone(), edit.clone(), edit.clone(), edit);
    let entries = vec![
        MenuEntry::Item(MenuItem::with_tx(k.cut.clone(), texts.cut.clone(), move |s: &mut S, tx: &mut Tx| {
            let e = cut(s);
            let text = e.selected().to_owned();
            if text.is_empty() { return }
            tx.copy(text);
            e.insert("");
        }).icon(AllIconsKeys::Actions::MenuCut).keybinding(KEYS[0]).enabled(selected)),
        MenuEntry::Item(MenuItem::with_tx(k.copy.clone(), texts.copy.clone(), move |s: &mut S, tx: &mut Tx| {
            let e = copy(s);
            let text = e.selected().to_owned();
            if text.is_empty() { return }
            tx.copy(text);
            let (_, b) = e.range();
            e.set_caret(b);
        }).icon(AllIconsKeys::Actions::Copy).keybinding(KEYS[1]).enabled(selected)),
        MenuEntry::Item(MenuItem::with_tx(k.paste.clone(), texts.paste.clone(), move |_: &mut S, tx: &mut Tx| {
            let paste = paste.clone();
            tx.read_clipboard(move |s: &mut S, content: &rune::ClipboardContent, _| {
                // `TextEdit::paste`, as a paste from the keyboard: it sanitises the text, so a
                // single-line field drops its line breaks. Rune 4918969f marks the editor
                // single-line only when its field takes the focus, and the secondary press that
                // opens this menu doesn't focus the field. The menu is only a text field's, which
                // is single-line, so the paste marks the editor itself.
                let text = content.text().to_owned();
                if !text.is_empty() { let e = paste(s); e.set_single_line(true); e.paste(&text); }
            });
        }).icon(AllIconsKeys::Actions::MenuPaste).keybinding(KEYS[2]).enabled(m.can_paste)),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::with_tx(k.select_all.clone(), texts.select_all.clone(), move |s: &mut S, _: &mut Tx| {
            let e = all(s);
            let n = e.text.len();
            e.set_selection(0, n);
        }).keybinding(KEYS[3])),
    ];
    Some(context_menu(cx, s, t, icons, props, open.at, entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{Ix, text_field_with_menu};
    use rune::{Env, col};

    struct Rows { ix: Ix, icons: Icons, edits: [TextEdit; 2], text_menu: TextMenuState<Rows> }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasTextMenu for Rows {
        fn text_menu(&self) -> &TextMenuState<Rows> { &self.text_menu }
        fn text_menu_mut(&mut self) -> &mut TextMenuState<Rows> { &mut self.text_menu }
    }
    const KEYS: [TextMenuKeys; 2] = [
        TextMenuKeys { field: UiKey::lit("f0"), menu: UiKey::lit("m0"), cut: UiKey::lit("c0"), copy: UiKey::lit("y0"), paste: UiKey::lit("p0"), select_all: UiKey::lit("a0") },
        TextMenuKeys { field: UiKey::lit("f1"), menu: UiKey::lit("m1"), cut: UiKey::lit("c1"), copy: UiKey::lit("y1"), paste: UiKey::lit("p1"), select_all: UiKey::lit("a1") },
    ];

    /// Fields with a text menu built from rows, each reaching its text through an accessor that
    /// captures its row's index (#442): a right press selects a word in its own row's text only,
    /// and Cut from the menu it opens cuts that word from that row's text only.
    #[test]
    fn accessors_capture_their_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0).items_start();
            for (row, keys) in KEYS.into_iter().enumerate() {
                c = c.child(text_field_with_menu(cx, s, &t, keys, &s.edits[row], "", true, move |s: &mut Rows| &mut s.edits[row]).w(200.0));
            }
            if let Some(menu) = text_context_menu(cx, s, &t, &s.icons) { c = c.child(menu) }
            c
        }
        let s = Rows { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                       edits: [TextEdit::new("row zero"), TextEdit::new("row one")], text_menu: TextMenuState::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (320.0, 240.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("f1").unwrap();
        rt.button_down(x, y, PointerButton::Secondary);
        rt.button_up(x, y, PointerButton::Secondary);
        rt.frame(0.1);
        rt.frame(0.2);
        let (a0, b0) = rt.state.edits[0].range();
        let (a1, b1) = rt.state.edits[1].range();
        assert_eq!(a0, b0, "row zero keeps no selection");
        assert!(a1 < b1, "the right press selected a word in row one");
        let open = rt.state.text_menu.open.clone().expect("the menu opened");
        assert_eq!(open.keys.field, "f1");
        let TextMenuTarget::Field { edit, .. } = open.target else { panic!("a field's menu") };
        assert_eq!(edit(&mut rt.state).text, "row one");
        // Cut, from the open menu: the word the right press selected goes from row one only.
        let selected = rt.state.edits[1].selected().to_owned();
        let (x, y) = rt.find("c1").expect("the menu shows Cut");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.3);
        rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.edits[0].text, "row zero", "row zero keeps its text");
        assert_ne!(rt.state.edits[1].text, "row one", "Cut changed row one");
        assert_eq!(rt.state.edits[1].text, "row one".replacen(&selected, "", 1), "Cut took {selected:?} from row one");
        assert!(rt.state.text_menu.open.is_none(), "the menu closed");
    }

    /// Fields built from the app's data (#583): a `Vec` of notes, each field keyed from its note's
    /// id at run time and its menu's keys derived from that key. A right press on the second note's
    /// field opens its own menu, whose Select all selects that note's text only.
    #[test]
    fn keys_derived_from_a_key_built_at_run_time() {
        struct Notes { ix: Ix, icons: Icons, ids: Vec<u32>, edits: Vec<TextEdit>, text_menu: TextMenuState<Notes> }
        impl HasIx for Notes {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasTextMenu for Notes {
            fn text_menu(&self) -> &TextMenuState<Notes> { &self.text_menu }
            fn text_menu_mut(&mut self) -> &mut TextMenuState<Notes> { &mut self.text_menu }
        }
        fn notes_view(s: &Notes, cx: &mut Cx<Notes>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0).items_start();
            for (row, id) in s.ids.iter().enumerate() {
                let keys = TextMenuKeys::derived(format!("note{id}"));
                c = c.child(text_field_with_menu(cx, s, &t, keys, &s.edits[row], "", true, move |s: &mut Notes| &mut s.edits[row]).w(200.0));
            }
            if let Some(menu) = text_context_menu(cx, s, &t, &s.icons) { c = c.child(menu) }
            c
        }
        let s = Notes { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), ids: vec![3, 11],
                        edits: vec![TextEdit::new("first note"), TextEdit::new("second note")], text_menu: TextMenuState::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, notes_view, (320.0, 240.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("note11").unwrap();
        rt.button_down(x, y, PointerButton::Secondary);
        rt.button_up(x, y, PointerButton::Secondary);
        rt.frame(0.1);
        rt.frame(0.2);
        let open = rt.state.text_menu.open.clone().expect("the menu opened");
        assert_eq!((open.keys.field.as_str(), open.keys.menu.as_str()), ("note11", "note11.menu"));
        let (x, y) = rt.find("note11.select_all").expect("the menu shows Select all");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.3);
        rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        let (a0, b0) = rt.state.edits[0].range();
        assert_eq!(a0, b0, "the first note keeps no selection");
        assert_eq!(rt.state.edits[1].range(), (0, "second note".len()), "Select all selected the second note");
        assert!(rt.state.text_menu.open.is_none(), "the menu closed");
    }

    /// An app's own `rune::text_input` in `text_menu_area` gets the word under a right press selected too. A text beside the
    /// input that people can select, and a button, do not count as the input.
    #[test]
    #[allow(clippy::disallowed_methods)] // An app can use Rune's own `memo`.
    fn an_apps_own_input_gets_its_word_selected() {
        thread_local! { static KIND: std::cell::Cell<&'static str> = const { std::cell::Cell::new("plain") }; }
        fn own_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let edit: EditAccess<Rows> = Rc::new(|s: &mut Rows| &mut s.edits[0]);
            let style = Theme::light().body();
            let input = rune::text_input(&s.edits[0], style).key("input").w(200.0).single_line().on_edit(|s: &mut Rows| &mut s.edits[0]).on_secondary_press(|_: &mut Rows, _, _| {});
            let input = match KIND.get() {
                "role" => input.role("combobox").data(7_u32),
                "memo" => rune::memo("memo", 1, || rune::row().child(input)),
                _ => input,
            };
            let label = rune::text("some label").key("label").selectable(true);
            let push = rune::text("push button").key("push").role("button").on_press(|_: &mut Rows| {});
            let field = rune::row().key(KEYS[0].field.as_str()).on_secondary_press(|_: &mut Rows, _, _| {}).child(input).child(label).child(push);
            col().padding(8.0).items_start().child(text_menu_area(cx, s, field, KEYS[0].clone(), true, edit))
        }
        // The point's distance from the element's left edge, in its middle row.
        let selected = |key: &str, from_left: f32| {
            let s = Rows { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                           edits: [TextEdit::new("hello brave world"), TextEdit::new("")], text_menu: TextMenuState::default() };
            let mut rt = crate::ruwel::fonts::runtime(s, own_view, (420.0, 240.0), Env::new(false, 2.0));
            for _ in 0..3 { rt.update(|_, _| {}); rt.frame(0.5); }
            let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect("the element").rect;
            let (x, y) = (r[0] + from_left, r[1] + r[3] / 2.0);
            rt.button_down(x, y, PointerButton::Secondary);
            rt.button_up(x, y, PointerButton::Secondary);
            rt.frame(0.1);
            rt.frame(0.2);
            let open = rt.state.text_menu.open.as_ref().unwrap_or_else(|| panic!("no menu over {key}"));
            (rt.state.edits[0].selected().to_owned(), open.selected)
        };
        for kind in ["plain", "role", "memo"] {
            KIND.set(kind);
            assert_eq!(selected("input", 45.0), ("brave".into(), true), "{kind}");
        }
        assert_eq!(selected("label", 10.0), (String::new(), false));
        assert_eq!(selected("push", 10.0), (String::new(), false));
    }
}
