//! The keymap in a dialog, whose modal popup gets no keys from the window's root. See `docs/actions.md`.
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el};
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
        .entries(vec![MenuEntry::Item(MenuItem::new("item", "Item", |_: &mut App| {}))]).view(s, cx, &t));
    let field = el().key("field").size(40.0, 20.0).focusable(true).label("Field");
    let dialog = dialog(cx, &t, DialogSpec::new("dialog", "Options", 200.0).around(move |content| content.use_keys::<App>(&keys)), |_: &mut App, _| {},
        || part(col().child(field).child(menu.button)),
        || vec![part(button(s, &t, "ok", "OK", ButtonKind::Default, true, |_: &mut App| {}))]);
    col().w_full().h_full().use_keys::<App>(&s.keys).child(dialog).child(dialog_popups(cx, "dialog", || menu.menu.into_iter().collect()))
}

fn open() -> Runtime<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("short", "Short").with_shortcuts(&["f6"])).unwrap();
    actions.register(Action::new("sequence", "Sequence").with_shortcuts(&["f7 f9"])).unwrap();
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
    let rune = keys.rune();
    let app = App { ix: Ix::default(), keys, menu: MenuButtonState::default(), log: Vec::new() };
    let mut rt = ruwel::fonts::runtime(app, view, (400.0, 300.0), Env::new(false, 1.0)).with_keymap(rune);
    rt.update(|s, _| dialog::opened(s, "dialog"));
    settle(&mut rt);
    rt
}
fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }
fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    settle(rt);
}
fn shortcuts(rt: &mut Runtime<App>) -> Vec<&'static str> {
    for key in [6, 7, 9, 8] { press(rt, Key::Function(key)); }
    std::mem::take(&mut rt.state.log)
}

#[test]
fn shortcuts_sequences_and_claims_run_in_the_body_and_on_the_buttons_of_a_dialog() {
    for key in ["field", "ok"] {
        let mut rt = open();
        rt.update(|_, tx| tx.focus(key, false));
        settle(&mut rt);
        assert_eq!(shortcuts(&mut rt), ["short", "sequence", "claim"], "with the focus on {key}");
    }
}

#[test]
fn a_menu_over_a_dialog_keeps_every_key() {
    let mut rt = open();
    let (x, y) = rt.find("more").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!((rt.state.menu.open, shortcuts(&mut rt)), (true, vec![]), "as it opens");
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("item"));
    assert_eq!(shortcuts(&mut rt), [""; 0], "on an item");
    press(&mut rt, Key::Escape);
    assert_eq!((rt.state.menu.open, shortcuts(&mut rt)), (false, vec!["short", "sequence", "claim"]), "after it closes");
}
