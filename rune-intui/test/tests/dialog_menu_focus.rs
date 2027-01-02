//! Two Rune rules that could break Ruwel's keyboard parity (#567), checked on Ruwel's menus:
//! - a menu item that opens a dialog closes the menu and opens the dialog in the same commit. Rune's
//!   modal machine could keep the gone menu item as the dialog's restore target; closing the dialog
//!   must still give the focus back to the control that had it before the menu opened;
//! - a menu opened by a shortcut must take the first Down, which Rune spends on lighting row 0 for
//!   a Rune menu that it counts as opened by the pointer.
use rune::{Cx, El, Key, KeyEvent, Tx, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, Theme};
use ruwel_test::{TestWindow, Ui};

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
    let mut root = col().w_full().h_full().padding(16.0).fill(t.global_colors.panel_background).role("none").on_press(|_: &mut St| {}).preserve_focus_on_press(true)
        .on_key(|s: &mut St, k: &KeyEvent, _: &mut Tx| {
            if k.key != Key::Command('k') || s.menu.open { return false }
            s.menu.open = true;
            ruwel::popup::opened(s, "file.menu");
            true
        })
        .child(row().gap(8.0).child(menu.button)
            .child(ruwel::button::button(s, t, "other", "Other", ButtonKind::Outlined, true, |_: &mut St| {})));
    root = root.children(menu.menu);
    if !s.open { return root }
    root.child(dialog(cx, t, DialogSpec::new("dlg", "Settings", 300.0), close,
        || row().child(ruwel::button::button_tx(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, close)),
        || vec![ruwel::button::button_tx(s, t, "dlg_ok", "OK", ButtonKind::Default, true, close).autofocus()]))
}

fn start() -> Ui<St> { TestWindow::new(500.0, 300.0).open(St::default(), view) }
fn focused(ui: &Ui<St>) -> Option<String> { ui.focused() }

/// With the keyboard: Tab to File, Enter opens the menu, Down to Settings…, Enter opens the dialog,
/// whose OK button takes the focus; Escape closes it and File has the focus again.
#[test]
fn closing_a_dialog_a_menu_item_opened_gives_the_focus_back_to_the_menu_button() {
    let mut ui = start();
    ui.press("tab");
    assert_eq!(focused(&ui).as_deref(), Some("file"));
    ui.press("enter");
    assert!(ui.rt.state.menu.open, "Enter opens the menu");
    ui.press("down");
    assert_eq!(ui.rt.state.ix.focused.as_deref(), Some("settings"));
    ui.press("enter");
    assert!(ui.rt.state.open, "the pick opens the dialog");
    assert!(!ui.rt.state.menu.open, "and closes the menu");
    assert_eq!(focused(&ui).as_deref(), Some("dlg_ok"));
    ui.press("escape");
    assert!(!ui.rt.state.open);
    assert_eq!((ui.rt.state.ix.focused.as_deref(), focused(&ui).as_deref()), (Some("file"), Some("file")));
    ui.press("enter");
    assert!(ui.rt.state.menu.open, "Enter on File opens the menu again");
}

/// With the pointer: a click on File opens the menu, a click on Settings… opens the dialog, and a
/// click on Cancel closes it. The focus goes back where it was before the menu opened.
#[test]
fn closing_a_dialog_a_clicked_menu_item_opened_gives_the_focus_back() {
    let mut ui = start();
    ui.click("file");
    let at_open = focused(&ui);
    ui.click("settings");
    assert!(ui.rt.state.open);
    ui.click("cancel");
    assert!(!ui.rt.state.open);
    assert_eq!(focused(&ui), at_open, "the focus goes back to what had it when the menu opened");
}

/// #567, first point: a menu opened by a shortcut while another control has the focus takes the
/// keys at once. The first Down focuses its first item, as in Jewel, where the menu is a focusable
/// popup that takes the keys as it opens, and Enter runs it. Ruwel's menus are its own key layers,
/// not Rune modals, so Rune's rule for a menu opened by the pointer (`sync_modals`) never applies.
/// Closing the dialog gives the focus to File, as a [`MenuButton`]'s menu gives it to its button.
#[test]
fn a_menu_opened_by_a_shortcut_takes_the_first_down() {
    let mut ui = start();
    ui.press("tab");
    ui.press("tab");
    assert_eq!(focused(&ui).as_deref(), Some("other"));
    ui.press("mod+k");
    assert!(ui.rt.state.menu.open, "Cmd+K opens the menu");
    ui.press("down");
    assert_eq!(ui.rt.state.ix.focused.as_deref(), Some("settings"), "the first Down focuses the first item");
    ui.press("enter");
    assert!(ui.rt.state.open, "Enter runs it");
    ui.press("escape");
    assert_eq!(focused(&ui).as_deref(), Some("file"), "the focus goes to the menu's button");
}

#[derive(Default)]
struct Nested { ix: Ix, open: Vec<&'static str>, menu: MenuButtonState }
impl HasIx for Nested {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// An Open button, and a dialog with a menu button whose item opens a second dialog.
fn nested(s: &Nested, cx: &mut Cx<Nested>) -> El {
    fn close(s: &mut Nested, tx: &mut Tx) { s.open.pop(); closed(s, tx) }
    let t = &Theme::light();
    let mut root = col().w_full().h_full().padding(16.0).fill(t.global_colors.panel_background)
        .child(row().child(ruwel::button::button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut Nested| { s.open.push("one"); opened(s, "one") })));
    if s.open.is_empty() { return root }
    let menu = ruwel::interaction::in_popup_scope("one", || MenuButton::new("more", "More", |s: &Nested| &s.menu, |s: &mut Nested| &mut s.menu)
        .entries(vec![MenuEntry::Item(MenuItem::new("another", "Another…", |s: &mut Nested| { s.open.push("two"); opened(s, "two") }))])
        .view(s, cx, t));
    root = root.child(dialog(cx, t, DialogSpec::new("one", "One", 300.0), close, || row().child(menu.button), Vec::new))
        .child(ruwel::dialog::dialog_popups(cx, "one", || menu.menu.into_iter().collect()));
    if s.open.len() < 2 { return root }
    root.child(dialog(cx, t, DialogSpec::new("two", "Two", 200.0), close, row, || vec![ruwel::button::button_tx(s, t, "two_ok", "OK", ButtonKind::Default, true, close).autofocus()]))
}

/// The same in a dialog: each dialog that closes gives the focus back to the control that had it when the dialog opened.
#[test]
fn a_dialog_over_a_dialog_gives_the_focus_back_to_the_menu_button_in_it() {
    let mut ui = TestWindow::new(500.0, 300.0).open(Nested::default(), nested);
    ui.click("open");
    ui.click("more");
    ui.press("down");
    ui.press("enter");
    assert_eq!((ui.rt.state.open.as_slice(), ui.focused().as_deref()), (&["one", "two"][..], Some("two_ok")));
    ui.press("escape");
    assert_eq!((ui.rt.state.open.as_slice(), ui.focused().as_deref()), (&["one"][..], Some("more")));
    assert_eq!(ui.rt.state.ix.popup.as_deref(), Some("one"), "the first dialog is the open popup again");
    ui.press("escape");
    assert_eq!((ui.rt.state.open.as_slice(), ui.focused().as_deref()), (&[][..], Some("open")));
}
