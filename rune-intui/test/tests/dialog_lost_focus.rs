//! A dialog in which no control has the focus still hears the keys (#1160). Its tree is its own with Rune's popup host, and the window,
//! which gets the keys when nothing in the dialog has the focus, is inert.
use rune::{Cx, El, Tx, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, dialog_popups, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, button::button_tx};
use ruwel_test::{TestWindow, Ui, pictures::pixels_apart};

/// What happens to the Save button, which has the focus.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Save { #[default] Enabled, Disabled, Gone }

#[derive(Default)]
struct St { ix: Ix, open: bool, save: Save, empty: bool, menu: MenuButtonState, chosen: u32 }
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A dialog with a More menu button, a Save button and a Cancel button, or with a text only.
fn view(s: &St, cx: &mut Cx<St>) -> El {
    fn close(s: &mut St, tx: &mut Tx) { s.open = false; closed(s, tx) }
    let t = &Theme::light();
    let root = col().w_full().h_full().padding(16.0).fill(t.global_colors.panel_background)
        .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "dlg") })));
    if !s.open { return root }
    if s.empty { return root.child(dialog(cx, t, DialogSpec::new("dlg", "Wait", 300.0), close, row, Vec::new)) }
    let menu = ruwel::interaction::in_popup_scope("dlg", || MenuButton::new("more", "More", |s: &St| &s.menu, |s: &mut St| &mut s.menu)
        .entries(vec![MenuEntry::Item(MenuItem::new("first", "First", |s: &mut St| s.chosen = 1)), MenuEntry::Item(MenuItem::new("second", "Second", |s: &mut St| s.chosen = 2))])
        .view(s, cx, t));
    let save = || (s.save != Save::Gone).then(|| button_tx(s, t, "save", "Save", ButtonKind::Default, s.save == Save::Enabled, |_: &mut St, _| {}).autofocus());
    root.child(dialog(cx, t, DialogSpec::new("dlg", "Options", 300.0), close, || row().child(menu.button),
        || save().into_iter().chain([button_tx(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, close)]).collect()))
        .child(dialog_popups(cx, "dlg", || menu.menu.into_iter().collect()))
}

fn start(empty: bool) -> Ui<St> {
    let mut ui = TestWindow::new(500.0, 300.0).open(St { empty, ..St::default() }, view);
    ui.click("open");
    ui
}

/// The dialog, in which the Save button lost the focus.
fn without_focus(save: Save) -> Ui<St> {
    let mut ui = start(false);
    assert_eq!(ui.focused().as_deref(), Some("save"));
    ui.update(|s, _| s.save = save);
    ui.settle();
    assert_ne!(ui.focused().as_deref(), Some("save"));
    ui
}

#[test]
fn escape_closes_a_dialog_whose_control_lost_the_focus() {
    for save in [Save::Disabled, Save::Gone] {
        let mut ui = without_focus(save);
        ui.press("escape");
        assert!(!ui.rt.state.open, "{save:?}");
        assert_eq!(ui.focused().as_deref(), Some("open"), "{save:?}");
        // The dialog that opens again is no stop for Tab.
        ui.click("open");
        assert_eq!(ui.focused().as_deref(), Some("more"), "{save:?}");
        ui.press("shift+tab");
        assert_eq!(ui.focused().as_deref(), Some("cancel"), "{save:?}");
    }
}

#[test]
fn tab_goes_on_in_a_dialog_whose_control_lost_the_focus() {
    for save in [Save::Disabled, Save::Gone] {
        for (keys, to) in [("tab", "more"), ("shift+tab", "cancel")] {
            let mut ui = without_focus(save);
            ui.press(keys);
            assert_eq!(ui.focused().as_deref(), Some(to), "{save:?}, {keys}");
            // Nothing but the two controls is in the order of Tab.
            ui.press(keys);
            assert_eq!(ui.focused().as_deref(), Some(if to == "more" { "cancel" } else { "more" }), "{save:?}, {keys} again");
            ui.press(keys);
            assert_eq!(ui.focused().as_deref(), Some(to), "{save:?}, {keys} around");
        }
    }
}

#[test]
fn an_open_menu_keeps_the_focus_when_a_control_of_its_dialog_goes() {
    let mut ui = start(false);
    ui.click("more");
    ui.press("down");
    assert_eq!(ui.focused().as_deref(), Some("first"));
    ui.update(|s, _| s.save = Save::Gone);
    ui.settle();
    assert_eq!(ui.focused().as_deref(), Some("first"));
    ui.press("down");
    ui.press("enter");
    assert_eq!((ui.rt.state.chosen, ui.focused().as_deref()), (2, Some("more")));
}

/// The dialog of a window that isn't active waits with the focus until the window is active again.
#[test]
fn a_dialog_takes_the_focus_only_in_an_active_window() {
    let mut ui = start(false);
    ui.rt.window_focus(false);
    ui.settle();
    ui.update(|s, _| s.save = Save::Gone);
    ui.settle();
    assert_ne!(ui.focused().as_deref(), Some("dlg__dialog"));
    ui.rt.window_focus(true);
    ui.settle();
    ui.press("escape");
    assert!(!ui.rt.state.open);
}

#[test]
fn escape_closes_a_dialog_without_controls() {
    let mut ui = start(true);
    ui.press("escape");
    assert!(!ui.rt.state.open);
}

/// A dialog that has the focus itself looks the same as one without it: it draws no focus ring, also after a key that does nothing, when
/// the focus asks for its ring, and when the window isn't the active one.
#[test]
fn a_dialog_with_the_focus_draws_nothing_for_it() {
    let picture = |ui: &mut Ui<St>| ui.popup_pictures().remove("dlg").expect("the dialog");
    // In a window that isn't active the dialog doesn't take the focus.
    let mut without = start(false);
    without.rt.window_focus(false);
    without.settle();
    without.update(|s, _| s.save = Save::Disabled);
    without.settle();
    assert_ne!(without.focused().as_deref(), Some("dlg__dialog"));
    let plain = picture(&mut without);

    let mut ui = without_focus(Save::Disabled);
    let mut check = |ui: &mut Ui<St>, when: &str| {
        assert_eq!(ui.focused().as_deref(), Some("dlg__dialog"), "{when}");
        assert_eq!(pixels_apart(&plain, &picture(ui)), None, "{when}");
    };
    check(&mut ui, "the focus came");
    ui.press("down");
    check(&mut ui, "after a key");
    ui.update(|_, tx| tx.focus("dlg__dialog", true));
    ui.settle();
    check(&mut ui, "with its ring");
    ui.rt.window_focus(false);
    ui.settle();
    assert_eq!(pixels_apart(&plain, &picture(&mut ui)), None, "in a window that isn't active");
    ui.rt.window_focus(true);
    ui.settle();
    check(&mut ui, "in the active window again");
}
