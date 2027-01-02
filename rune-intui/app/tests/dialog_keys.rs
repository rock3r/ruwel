//! The keymap in a dialog, whose modal popup gets no keys from the window's root. See `docs/actions.md`.
use ruwel_test::{TestWindow, Ui};
use rune::{Cx, El, Key, KeyEvent, Mods, col, el};
use ruwel::dialog::{self, DialogSpec, dialog, dialog_popups};
use ruwel::interaction::in_popup_scope;
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{ClaimKey, Keys, UseKeys};
use ruwel_app_core::scope::{BindAction, Binding};

struct App { ix: Ix, keys: Keys, menu: MenuButtonState, log: Vec<&'static str> }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let keys = s.keys.clone();
    let part = |part: El| part
        .bind_action("short", Binding::Enabled, |s: &mut App, _| s.log.push("short"))
        .bind_action("sequence", Binding::Enabled, |s: &mut App, _| s.log.push("sequence"))
        .claim_key("f8".parse().unwrap(), |s: &mut App, _| s.log.push("claim"));
    let menu = in_popup_scope("dialog", || MenuButton::new("more", "More", |s: &App| &s.menu, |s: &mut App| &mut s.menu)
        .entries(vec![MenuEntry::Item(MenuItem::with_tx("item", "Item", |_: &mut App, tx| tx.dispatch_action("short")))]).view(s, cx, &t));
    let field = el().key("field").size(40.0, 20.0).focusable(true).label("Field");
    let dialog = dialog(cx, &t, DialogSpec::new("dialog", "Options", 200.0).around(move |content| content.use_keys::<App>(&keys)), |_: &mut App, _| {},
        || part(col().child(field).child(menu.button)),
        || vec![part(button(s, &t, "ok", "OK", ButtonKind::Default, true, |_: &mut App| {}))]);
    col().w_full().h_full().use_keys::<App>(&s.keys).child(dialog).child(dialog_popups(cx, "dialog", || menu.menu.into_iter().collect()))
}

fn open() -> Ui<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("short", "Short").with_shortcuts(&["f6"])).unwrap();
    actions.register(Action::new("sequence", "Sequence").with_shortcuts(&["f7 f9"])).unwrap();
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
    let rune = keys.rune();
    let app = App { ix: Ix::default(), keys, menu: MenuButtonState::default(), log: Vec::new() };
    let mut ui = TestWindow::new(400.0, 300.0).scale(1.0).open_with(app, view, |rt| rt.with_keymap(rune));
    ui.update(|s, _| dialog::opened(s, "dialog"));
    ui
}
fn press(ui: &mut Ui<App>, key: Key) {
    ui.rt.key(KeyEvent { key: key.clone(), mods: Mods::default() });
    ui.rt.key_up(KeyEvent { key, mods: Mods::default() });
    ui.settle();
}
fn shortcuts(ui: &mut Ui<App>) -> Vec<&'static str> {
    for key in [6, 7, 9, 8] { press(ui, Key::Function(key)); }
    std::mem::take(&mut ui.rt.state.log)
}

#[test]
fn shortcuts_sequences_and_claims_run_in_the_body_and_on_the_buttons_of_a_dialog() {
    for key in ["field", "ok"] {
        let mut ui = open();
        ui.update(|_, tx| tx.focus(key, false));
        assert_eq!(shortcuts(&mut ui), ["short", "sequence", "claim"], "with the focus on {key}");
    }
}

#[test]
fn a_menu_over_a_dialog_keeps_every_key() {
    let mut ui = open();
    ui.click("more");
    assert_eq!((ui.rt.state.menu.open, shortcuts(&mut ui)), (true, vec![]), "as it opens");
    press(&mut ui, Key::Down);
    assert_eq!(ui.rt.state.ix.focused.as_deref(), Some("item"));
    assert_eq!(shortcuts(&mut ui), [""; 0], "on an item");
    press(&mut ui, Key::Escape);
    assert_eq!((ui.rt.state.menu.open, shortcuts(&mut ui)), (false, vec!["short", "sequence", "claim"]), "after it closes");
}

#[test]
fn an_item_of_a_menu_over_a_dialog_runs_the_action_of_the_dialog() {
    let mut ui = open();
    ui.update(|_, tx| tx.focus("field", false));
    ui.click("more");
    ui.click("item");
    assert_eq!((ui.rt.state.menu.open, ui.rt.state.log.as_slice()), (false, &["short"][..]));
}
