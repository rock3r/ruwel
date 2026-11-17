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
//!   pointer (`rune::text::word_at`, the word a double-click selects). A press inside the selection
//!   keeps it, for Cut and Copy.
//! - **The items.** Cut and Copy are enabled with a selection. Paste is enabled when the clipboard
//!   holds text, which the menu reads as it opens. Copy leaves the caret at the selection's end; Cut
//!   removes the selection; Select all selects the whole text.
//!
//! The field keeps Rune's own field menu away with an `on_secondary_press` of its own, so Rune
//! moves neither the focus nor the caret on the press. The area observes the press as it goes down
//! (`El::on_any_press`), as `context_menu_area` does, and reads the byte under it from
//! `PressSeen::text_offset` (rune-ruwel-input.patch).
//!
//! The app keeps one [`TextMenuState`] for all its fields, as only one menu is open at a time, and
//! attaches [`text_context_menu`] at the window root, after everything it covers.
//!
//! [menus.md]: ../../../docs/menus.md
use super::context_menu::context_menu;
use super::icons::AllIconsKeys;
use super::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState};
use super::menu_position::HorizontalAlignment;
use super::{HasIx, Icons, Theme, popup};
use rune::{Cx, El, PointerButton, TextEdit, Tx};
use std::rc::Rc;

/// A field's keys: the field box's, its menu's, and its four items', as Jewel's test tags and derived
/// keys name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextMenuKeys {
    pub field: &'static str,
    pub menu: &'static str,
    pub cut: &'static str,
    pub copy: &'static str,
    pub paste: &'static str,
    pub select_all: &'static str,
}

/// The field the menu is open on: its keys, where the press went down in window points, how to reach
/// its text, and whether it had a selection once the press set it.
pub struct OpenTextMenu<S> {
    pub keys: TextMenuKeys,
    pub at: (f32, f32),
    pub edit: fn(&mut S) -> &mut TextEdit,
    pub selected: bool,
}
impl<S> Clone for OpenTextMenu<S> {
    fn clone(&self) -> Self { OpenTextMenu { keys: self.keys, at: self.at, edit: self.edit, selected: self.selected } }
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
/// press point. `field` must keep Rune's field menu away, as `text_field_with_menu`'s does.
pub fn text_menu_area<S: HasTextMenu>(_cx: &Cx<S>, s: &S, field: El, keys: TextMenuKeys, enabled: bool, edit: fn(&mut S) -> &mut TextEdit) -> El {
    let popup_open = s.ix().popup.is_some();
    field.on_any_press(move |s: &mut S, seen: rune::el::PressSeen, tx: &mut Tx| {
        if seen.button != PointerButton::Secondary || !seen.on_self || popup_open || !enabled { return }
        tx.instant();
        if let Some(at) = seen.text_offset {
            let e = edit(s);
            let (a, b) = e.range();
            if a == b || at < a || at > b {
                let w = rune::text::word_at(&e.text, at);
                e.set_selection(w.start, w.end);
            }
        }
        let (a, b) = edit(s).range();
        // The window point: `context_menu` turns it into the field's points with the field as drawn.
        let open = OpenTextMenu { keys, at: (seen.at[0], seen.at[1]), edit, selected: a != b };
        *s.text_menu_mut() = TextMenuState { open: Some(open), menu: MenuState::default(), can_paste: false };
        tx.read_clipboard(|s: &mut S, content: &rune::ClipboardContent, _| s.text_menu_mut().can_paste = !content.text().is_empty());
        let field_focused = edit(s).focused;
        popup::opened(s, keys.menu);
        // Ruwel tracks the focus of its controls, and Rune that of a text input: a focused field
        // takes the focus back when the menu closes, as Compose's never lost it.
        if field_focused { s.ix_mut().focused_behind = Some(keys.field) }
    })
}

/// The open text menu, if any: attach it at the window root, after everything it covers.
pub fn text_context_menu<S: HasTextMenu>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons) -> Option<El> {
    let m = s.text_menu();
    let open = m.open.clone()?;
    let edit = open.edit;
    let on_dismiss: Dismiss<S> = Rc::new(|s: &mut S, _, tx| { s.text_menu_mut().open = None; popup::closed(s, tx) });
    let props = MenuProps { key: open.keys.menu, anchor: open.keys.field, alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                            state: |s: &S| &s.text_menu().menu, state_mut: |s: &mut S| &mut s.text_menu_mut().menu, on_dismiss };
    let (selected, k) = (open.selected, open.keys);
    let entries = vec![
        MenuEntry::Item(MenuItem::with_tx(k.cut, "Cut", move |s: &mut S, tx: &mut Tx| {
            let e = edit(s);
            let text = e.selected().to_owned();
            if text.is_empty() { return }
            tx.copy(text);
            e.insert("");
        }).icon(AllIconsKeys::Actions::MenuCut).keybinding(KEYS[0]).enabled(selected)),
        MenuEntry::Item(MenuItem::with_tx(k.copy, "Copy", move |s: &mut S, tx: &mut Tx| {
            let e = edit(s);
            let text = e.selected().to_owned();
            if text.is_empty() { return }
            tx.copy(text);
            let (_, b) = e.range();
            e.set_caret(b);
        }).icon(AllIconsKeys::Actions::Copy).keybinding(KEYS[1]).enabled(selected)),
        MenuEntry::Item(MenuItem::with_tx(k.paste, "Paste", move |_: &mut S, tx: &mut Tx| {
            tx.read_clipboard(move |s: &mut S, content: &rune::ClipboardContent, _| {
                // `TextEdit::paste`, as a paste from the keyboard: it sanitises the text, so a
                // single-line field drops its line breaks.
                let text = content.text().to_owned();
                if !text.is_empty() { edit(s).paste(&text); }
            });
        }).icon(AllIconsKeys::Actions::MenuPaste).keybinding(KEYS[2]).enabled(m.can_paste)),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::with_tx(k.select_all, "Select all", move |s: &mut S, _: &mut Tx| {
            let e = edit(s);
            let n = e.text.len();
            e.set_selection(0, n);
        }).keybinding(KEYS[3])),
    ];
    Some(context_menu(cx, s, t, icons, props, open.at, entries))
}
