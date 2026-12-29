//! Popups opened from inside a dialog (#662): a list combo box's list and a menu, attached with
//! `dialog_popups`, take the pointer and the keys and close as they do outside a dialog. The
//! headless runtime stands in for a native host (`fonts::runtime` calls `popup::headless_host`).
use super::*;
use crate::ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem, Submenu};
use crate::ruwel::{ButtonKind, ComboBoxProps, Ix, ListComboBoxProps, ListComboState, Theme, button, combo_box, combo_box_popup, list_combo_box, list_combo_box_popup};
use rune::{Env, Key, KeyEvent, Mods, Runtime, col, row};

#[derive(Default)]
struct St { ix: Ix, open: bool, dismissed: u32, list: ListComboState, base: bool, menu: MenuButtonState, clicked: Vec<&'static str>, at_root: bool }
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const ITEMS: &[&str] = &["Red", "Green", "Blue"];
const LIST: ListComboBoxProps<St> = ListComboBoxProps::new("pick", "pick_popup", true, ITEMS, |s| &s.list, |s| &mut s.list);
/// A base combo box whose popup holds a button, a control that takes the hover through `Ix`.
const BASE: ComboBoxProps<St> = ComboBoxProps::new("base", "base_popup", true, |s| s.base, |s, o| s.base = o, |_| {}, |_| {});

fn close(s: &mut St, tx: &mut Tx) { s.open = false; closed(s, tx) }

/// An Open button on a 500 × 300 window, whose root keeps the focus on a press as the fixtures' do,
/// and a dialog with a Quit button that closes it, a list combo box, a base combo box, a menu button
/// and an OK button that focuses itself. With
/// `at_root`, the popups go at the window root as outside a dialog, as before #662.
fn view(s: &St, cx: &mut Cx<St>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().padding(16.0).role("none").on_press(|_: &mut St| {}).preserve_focus_on_press(true)
        .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "dlg") })));
    if !s.open { return root }
    // Built in the dialog's popup scope, as the body is, since the button goes in the dialog.
    let menu = crate::ruwel::interaction::in_popup_scope("dlg", || MenuButton::new("more", "More", |s: &St| &s.menu, |s: &mut St| &mut s.menu)
        .entries(vec![
            MenuEntry::Item(MenuItem::new("first", "First", |s: &mut St| s.clicked.push("first"))),
            MenuEntry::Item(MenuItem::new("second", "Second", |s: &mut St| s.clicked.push("second"))),
            MenuEntry::Submenu(Submenu::new("more_sub", "more_sub_menu", "More", vec![
                MenuEntry::Item(MenuItem::new("third", "Third", |s: &mut St| s.clicked.push("third"))),
            ])),
        ])
        .view(s, cx, t));
    let scale = cx.env().scale;
    let in_dialog = |f: &dyn Fn() -> El| crate::ruwel::interaction::in_popup_scope("dlg", f);
    let field = in_dialog(&|| list_combo_box(s, t, None, scale, LIST).w(120.0));
    let base = in_dialog(&|| combo_box(s, t, None, scale, BASE, "Base").w(80.0));
    root = root.child(dialog(cx, t, DialogSpec::new("dlg", "Options", 420.0), |s: &mut St, tx| { s.dismissed += 1; close(s, tx) },
        || row().gap(8.0).child(crate::ruwel::button::button_tx(s, t, "quit", "Quit", ButtonKind::Outlined, true, close)).child(field).child(base).child(menu.button),
        || vec![crate::ruwel::button::button_tx(s, t, "dlg_ok", "OK", ButtonKind::Default, true, close).autofocus()]));
    let base_popup = || combo_box_popup(s, cx, t, BASE, || col().child(button(s, t, "base_button", "Apply", ButtonKind::Outlined, true, |_: &mut St| {})));
    // Built inside `dialog_popups`, so that they belong to the dialog.
    let popups = || [s.list.open.then(|| list_combo_box_popup(s, cx, t, LIST)), s.base.then(base_popup), menu.menu].into_iter().flatten().collect::<Vec<_>>();
    if s.at_root { root.children(popups()) } else { root.child(dialog_popups(cx, "dlg", popups)) }
}

fn runtime(at_root: bool) -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St { at_root, ..St::default() }, view, (500.0, 300.0), Env::new(false, 2.0));
    settle(&mut rt);
    click(&mut rt, "open");
    rt
}
fn settle<T>(rt: &mut Runtime<T>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
fn click(rt: &mut Runtime<St>, k: &str) {
    let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
    rt.pointer_move(x, y); settle(rt); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
}
fn hover(rt: &mut Runtime<St>, k: &str) {
    let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
    rt.pointer_move(x, y); settle(rt);
}
fn key(rt: &mut Runtime<St>, k: Key) {
    rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt);
}
fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }
fn native(rt: &Runtime<St>) -> Vec<String> { rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| p.name.clone()).collect() }

/// The combo box's list opens over the dialog as a native popup of its own; a click on an item
/// selects it and closes the list on the release, the field keeps the focus, and the dialog stays
/// open.
#[test]
fn a_combo_box_list_in_a_dialog_takes_the_pointer() {
    let mut rt = runtime(false);
    click(&mut rt, "pick");
    assert!(rt.state.list.open);
    assert_eq!(native(&rt), ["dlg", "pick_popup"], "the list is a native popup over the dialog");
    hover(&mut rt, "pick_popup_2");
    assert_eq!(rt.state.list.preview, Some(2), "the pointer over an item previews it");
    let (x, y) = rt.find("pick_popup_2").unwrap();
    rt.pointer_down(x, y); settle(&mut rt);
    assert!(rt.state.list.open, "the list stays open while the item is pressed");
    rt.pointer_up(x, y); settle(&mut rt);
    assert_eq!((rt.state.list.selected, rt.state.list.open), (2, false));
    assert_eq!(focused(&rt).as_deref(), Some("pick"), "the field keeps the focus, not the dialog's autofocus control");
    assert!(rt.state.open, "the dialog stays open");
    assert_eq!(native(&rt), ["dlg"]);
    assert_eq!(rt.state.dismissed, 0);
}

/// A control in a combo box's popup over the dialog takes the hover, as the dialog's own controls do:
/// the popup isn't focusable, so it is part of the dialog.
#[test]
fn a_control_in_a_combo_box_popup_in_a_dialog_takes_the_hover() {
    let mut rt = runtime(false);
    click(&mut rt, "base");
    assert!(rt.state.base);
    hover(&mut rt, "base_button");
    assert!(rt.state.ix.state("base_button", true).hovered, "the button in the popup is hovered");
    hover(&mut rt, "dlg_ok");
    assert!(rt.state.ix.state("dlg_ok", true).hovered, "and then the dialog's button");
    assert!(!rt.state.ix.state("base_button", true).hovered);
}

/// The keys go to the list while it is open: Down and Enter pick the next item and close the list,
/// and Escape closes the list only, not the dialog.
#[test]
fn a_combo_box_list_in_a_dialog_takes_the_keys() {
    let mut rt = runtime(false);
    click(&mut rt, "pick");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!((rt.state.list.selected, rt.state.list.open), (1, false));
    key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.list.open, "Space on the focused field opens the list again");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.list.open, "Escape closes the list");
    assert!(rt.state.open, "and leaves the dialog open");
    assert_eq!(focused(&rt).as_deref(), Some("pick"));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.open, "a second Escape closes the dialog");
}

/// The menu opens over the dialog; the pointer over an item focuses it, the pointer on the dialog
/// outside the menu hovers the dialog's controls, and a click on an item runs it and closes the menu. The More button takes the focus back, and the dialog stays open with
/// its record: Escape then closes it and gives the focus back to the Open button.
#[test]
fn a_menu_in_a_dialog_takes_the_pointer() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    assert!(rt.state.menu.open);
    assert_eq!(native(&rt), ["dlg", "more.menu"]);
    hover(&mut rt, "second");
    assert_eq!(focused(&rt).as_deref(), Some("second"), "the pointer over an item focuses it");
    assert!(rt.state.ix.state("second", true).hovered);
    assert!(!rt.state.ix.state("more", true).hovered, "the button under the menu shows no hover");
    hover(&mut rt, "more");
    assert!(rt.state.menu.open);
    assert!(rt.state.ix.state("more", true).hovered, "the dialog's controls are hovered as content behind the menu is");
    click(&mut rt, "second");
    assert_eq!(rt.state.clicked, ["second"]);
    assert!(!rt.state.menu.open);
    assert!(rt.state.open, "the dialog stays open");
    assert_eq!(rt.state.ix.popup.as_deref(), Some("dlg"), "the dialog is the open popup again");
    assert_eq!(focused(&rt).as_deref(), Some("more"));
    hover(&mut rt, "dlg_ok");
    assert!(rt.state.ix.state("dlg_ok", true).hovered, "the dialog's controls take the hover again");
    key(&mut rt, Key::Escape);
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 1));
    assert_eq!(focused(&rt).as_deref(), Some("open"), "the focus goes back to the Open button");
}

/// A click on a button in the dialog that closes it while its menu is open closes the menu too, as
/// the click outside the menu closes Jewel's: no record of either is left, and the dialog opens again
/// without its menu.
#[test]
fn closing_the_dialog_closes_its_menu() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    assert!(rt.state.menu.open);
    click(&mut rt, "quit");
    assert!(!rt.state.open, "the dialog closed");
    assert!(!rt.state.menu.open, "and its menu with it");
    assert_eq!(rt.state.ix.popup, None, "no popup is recorded as open");
    assert_eq!(focused(&rt).as_deref(), Some("open"), "the focus goes back to the Open button");
    click(&mut rt, "open");
    assert_eq!(native(&rt), ["dlg"], "the dialog opens again without its menu");
    assert_eq!(rt.state.ix.popup.as_deref(), Some("dlg"));
}

/// Escape closes the combo box's list, and a second Escape closes the dialog: the focus goes back
/// to the Open button, which the field's focus did not make the dialog forget.
#[test]
fn the_dialog_gives_the_focus_back_after_its_combo_box() {
    let mut rt = runtime(false);
    click(&mut rt, "pick");
    assert_eq!(rt.state.ix.focused_behind.as_deref(), Some("open"), "the dialog still knows its opener");
    key(&mut rt, Key::Escape);
    key(&mut rt, Key::Escape);
    assert!(!rt.state.open);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("open"));
    assert_eq!(focused(&rt).as_deref(), Some("open"));
}

/// A click in the dialog outside the menu closes the menu and its open submenu: the dialog stays the
/// open popup, and Escape then closes it and gives the focus back to the Open button.
#[test]
fn closing_a_menu_with_a_submenu_keeps_the_dialog() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    hover(&mut rt, "more_sub");
    assert_eq!(rt.state.menu.menu.path.len(), 1, "the submenu is open");
    click(&mut rt, "dlg_title");
    assert!(!rt.state.menu.open, "the menu closed");
    assert!(rt.state.open, "the dialog stays open");
    assert_eq!(rt.state.ix.popup.as_deref(), Some("dlg"), "the dialog is the open popup");
    assert_eq!(rt.state.ix.focused_behind.as_deref(), Some("open"), "and still knows its opener");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.open);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("open"));
}

/// With the pointer on the dialog's title, which takes no hover, Escape closes the menu; the
/// pointer then moves onto OK without leaving the dialog, and OK is hovered.
#[test]
fn the_dialog_takes_the_hover_after_its_menu_closes() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    hover(&mut rt, "dlg_title");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.menu.open && rt.state.open);
    hover(&mut rt, "dlg_ok");
    assert!(rt.state.ix.state("dlg_ok", true).hovered, "OK is hovered");
}

/// The Open button behind the dialog keeps its focus look while the dialog's menu is open, as
/// Jewel's main window keeps its focused control, and after the menu closes.
#[test]
fn the_dialogs_opener_looks_focused_while_its_menu_is_open() {
    let mut rt = runtime(false);
    assert!(rt.state.ix.state("open", true).focused, "Open looks focused behind the dialog");
    click(&mut rt, "more");
    assert!(rt.state.menu.open);
    assert!(rt.state.ix.state("open", true).focused, "Open keeps its focus look while the menu is open");
    key(&mut rt, Key::Down);
    assert!(rt.state.ix.state("open", true).focused, "and while an item in the menu has the focus");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.menu.open && rt.state.open);
    assert!(rt.state.ix.state("open", true).focused, "and after the menu closes");
}

/// The keys go to the menu while it is open: Down focuses its first item, Enter runs it. Escape
/// closes the menu only, and the focus goes back to the More button.
#[test]
fn a_menu_in_a_dialog_takes_the_keys() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    key(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("first"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.clicked, ["first"]);
    assert!(!rt.state.menu.open && rt.state.open);
    assert_eq!(focused(&rt).as_deref(), Some("more"));
    key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.menu.open, "Space on the More button opens the menu again");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.menu.open, "Escape closes the menu");
    assert!(rt.state.open, "and leaves the dialog open");
    assert_eq!(rt.state.dismissed, 0);
    assert_eq!(focused(&rt).as_deref(), Some("more"));
}

/// A click in the dialog outside the open menu reaches what it lands on and closes the menu, as a
/// click outside a menu does anywhere.
#[test]
fn a_click_in_the_dialog_closes_its_menu() {
    let mut rt = runtime(false);
    click(&mut rt, "more");
    click(&mut rt, "pick");
    assert!(!rt.state.menu.open, "the menu closes");
    assert!(rt.state.list.open, "the click reached the combo box");
    assert!(rt.state.open);
    assert_eq!(rt.state.ix.popup.as_deref(), Some("dlg"));
}

/// Why `dialog_popups` exists: attached at the window root, outside the dialog's modal subtree,
/// the popups show but take no input. The list's items take no click, and the menu's keys go to the
/// dialog, where Escape closes the dialog itself.
#[test]
fn popups_attached_at_the_root_take_no_input() {
    let mut rt = runtime(true);
    click(&mut rt, "pick");
    assert!(rt.state.list.open);
    click(&mut rt, "pick_popup_2");
    assert_eq!(rt.state.list.selected, 0, "the item took no click");
    let mut rt = runtime(true);
    click(&mut rt, "more");
    assert!(rt.state.menu.open);
    key(&mut rt, Key::Down);
    assert_ne!(focused(&rt).as_deref(), Some("first"), "the menu took no key");
}
