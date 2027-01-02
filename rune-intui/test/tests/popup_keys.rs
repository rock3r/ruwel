//! Keys in the popups of a window that has no control of its own.
use rune::{Cx, El, col};
use ruwel::dialog::{self, DialogSpec, dialog_popups, dialog_view};
use ruwel::interaction::in_popup_scope;
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_test::TestWindow;

#[derive(Default)]
struct App { ix: Ix, menu: MenuButtonState, log: Vec<&'static str> }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A dialog with a button and a menu, and nothing else in the window.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let menu = in_popup_scope("dialog", || MenuButton::new("more", "More", |s: &App| &s.menu, |s: &mut App| &mut s.menu)
        .entries(vec![MenuEntry::Item(MenuItem::new("item", "Item", |s: &mut App| s.log.push("item")))]).view(s, cx, &t));
    let more = menu.button;
    let dialog = dialog_view(s, cx, &t, DialogSpec::new("dialog", "Options", 200.0), |_: &mut App, _| {}, move |_, _| more.clone(),
        |s, _| vec![button(s, &Theme::light(), "apply", "Apply", ButtonKind::Outlined, true, |s: &mut App| s.log.push("apply"))]);
    col().w_full().h_full().child(dialog).child(dialog_popups(cx, "dialog", || menu.menu.into_iter().collect()))
}

/// Ruwel's controls act when the key goes up, and Rune passes that on only if something in the window's own tree hears it.
#[test]
fn space_and_enter_work_in_popups_when_the_window_has_no_control() {
    for key in ["space", "enter"] {
        let mut ui = TestWindow::new(400.0, 300.0).open(App::default(), view);
        ui.update(|s, _| dialog::opened(s, "dialog"));
        ui.update(|_, tx| tx.focus("apply", true));
        ui.press(key);
        ui.update(|_, tx| tx.focus("more", true));
        for key in [key, "down", key] { ui.press(key) }
        assert_eq!((ui.rt.state.log.as_slice(), ui.rt.state.menu.open), (&["apply", "item"][..], false), "{key}");
    }
}
