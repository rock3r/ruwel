//! Two Rune rules that could break Ruwel's keyboard parity (#567), checked on Ruwel's menus:
//! - a menu item that opens a dialog closes the menu and opens the dialog in the same commit. Rune's
//!   modal machine could keep the gone menu item as the dialog's restore target; closing the dialog
//!   must still give the focus back to the control that had it before the menu opened;
//! - a menu opened by a shortcut must take the first Down, which Rune spends on lighting row 0 for
//!   a Rune menu that it counts as opened by the pointer.
use super::*;
use crate::ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use crate::ruwel::{ButtonKind, Ix, Theme};
use rune::{Env, Key, KeyEvent, Mods, Runtime, col, row};

#[derive(Default)]
struct St { ix: Ix, open: bool, menu: MenuButtonState }
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn close(s: &mut St, tx: &mut Tx) { s.open = false; closed(s, tx) }

/// A File menu button whose Settings… item opens a dialog with an OK button that takes the focus.
fn view(s: &St, cx: &mut Cx<St>) -> El {
    let t = &Theme::light();
    let menu = MenuButton::new("file", "File", |s: &St| &s.menu, |s: &mut St| &mut s.menu)
        .entries(vec![
            MenuEntry::Item(MenuItem::new("settings", "Settings…", |s: &mut St| { s.open = true; opened(s, "dlg") })),
            MenuEntry::Item(MenuItem::new("quit", "Quit", |_: &mut St| {})),
        ])
        .view(s, cx, t);
    // Cmd+K opens the File menu from anywhere in the window, as an app's shortcut would.
    let mut root = col().w_full().h_full().padding(16.0).role("none").on_press(|_: &mut St| {}).preserve_focus_on_press(true)
        .on_key(|s: &mut St, k: &KeyEvent, _: &mut Tx| {
            if k.key != Key::Text("k".into()) || !k.mods.cmd || s.menu.open { return false }
            s.menu.open = true;
            crate::ruwel::popup::opened(s, "file.menu");
            true
        })
        .child(row().gap(8.0).child(menu.button)
            .child(crate::ruwel::button::button(s, t, "other", "Other", ButtonKind::Outlined, true, |_: &mut St| {})));
    root = root.children(menu.menu);
    if !s.open { return root }
    root.child(dialog(cx, t, DialogSpec::new("dlg", "Settings", 300.0), close,
        || row().child(crate::ruwel::button::button_tx(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, close)),
        || vec![crate::ruwel::button::button_tx(s, t, "dlg_ok", "OK", ButtonKind::Default, true, close).autofocus()]))
}

fn runtime() -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (500.0, 300.0), Env::new(false, 2.0));
    settle(&mut rt);
    rt
}
fn settle<T>(rt: &mut Runtime<T>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
fn click(rt: &mut Runtime<St>, k: &str) {
    let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
    rt.pointer_move(x, y); settle(rt); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
}
fn key(rt: &mut Runtime<St>, k: Key) {
    rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt);
}
fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }

/// With the keyboard: Tab to File, Enter opens the menu, Down to Settings…, Enter opens the dialog,
/// whose OK button takes the focus; Escape closes it and File has the focus again.
#[test]
fn closing_a_dialog_a_menu_item_opened_gives_the_focus_back_to_the_menu_button() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt).as_deref(), Some("file"));
    key(&mut rt, Key::Enter);
    assert!(rt.state.menu.open, "Enter opens the menu");
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("settings"));
    key(&mut rt, Key::Enter);
    assert!(rt.state.open, "the pick opens the dialog");
    assert!(!rt.state.menu.open, "and closes the menu");
    assert_eq!(focused(&rt).as_deref(), Some("dlg_ok"));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.open);
    assert_eq!((rt.state.ix.focused.as_deref(), focused(&rt).as_deref()), (Some("file"), Some("file")));
    key(&mut rt, Key::Enter);
    assert!(rt.state.menu.open, "Enter on File opens the menu again");
}

/// With the pointer: a click on File opens the menu, a click on Settings… opens the dialog, and a
/// click on Cancel closes it. The focus goes back where it was before the menu opened.
#[test]
fn closing_a_dialog_a_clicked_menu_item_opened_gives_the_focus_back() {
    let mut rt = runtime();
    click(&mut rt, "file");
    let at_open = focused(&rt);
    click(&mut rt, "settings");
    assert!(rt.state.open);
    click(&mut rt, "cancel");
    assert!(!rt.state.open);
    assert_eq!(focused(&rt), at_open, "the focus goes back to what had it when the menu opened");
}

/// #567, first point: a menu opened by a shortcut while another control has the focus takes the
/// keys at once. The first Down focuses its first item, as in Jewel, where the menu is a focusable
/// popup that takes the keys as it opens, and Enter runs it. Ruwel's menus are its own key layers,
/// not Rune modals, so Rune's rule for a menu opened by the pointer (`sync_modals`) never applies.
/// Closing the dialog gives the focus to File, as a [`MenuButton`]'s menu gives it to its button.
#[test]
fn a_menu_opened_by_a_shortcut_takes_the_first_down() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt).as_deref(), Some("other"));
    let cmd = Mods { cmd: true, ..Mods::default() };
    rt.key(KeyEvent { key: Key::Text("k".into()), mods: cmd }); rt.key_up(KeyEvent { key: Key::Text("k".into()), mods: cmd }); settle(&mut rt);
    assert!(rt.state.menu.open, "Cmd+K opens the menu");
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("settings"), "the first Down focuses the first item");
    key(&mut rt, Key::Enter);
    assert!(rt.state.open, "Enter runs it");
    key(&mut rt, Key::Escape);
    assert_eq!(focused(&rt).as_deref(), Some("file"), "the focus goes to the menu's button");
}
