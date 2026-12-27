//! Menus built from actions, over a pane that has the focus: they show and run what the action does in the pane.
use ruwel::ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::ruwel::menu::{Dismiss, MenuEntry, MenuProps, MenuState, Submenu};
use ruwel::ruwel::menu_bar::{BarEntry, BarMenu, MenuBarState, window_bar};
use ruwel::ruwel::menu_position::HorizontalAlignment;
use ruwel::ruwel::{HasIx, Icons, Ix, Theme, fonts, popup};
use ruwel_app::menu::ActionMenu;
use ruwel_app_core::actions::{Action, Actions, Os, Shortcut};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{ClaimKey, Keys, UseKeys};
use ruwel_app_core::scope::{BindAction, Binding};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, PointerButton, Runtime, col, el};
use std::rc::Rc;

struct App {
    ix: Ix,
    actions: Actions,
    keymap: Keymap,
    keys: Keys,
    copy: Binding,
    claims: bool,
    /// The context menu has Copy in its submenu, and makes it only once the submenu is open.
    late: bool,
    at: Option<(f32, f32)>,
    menu: MenuState,
    context: ActionMenu,
    bar: MenuBarState<App>,
    bar_actions: ActionMenu,
    log: Vec<&'static str>,
}
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const OS: Os = if cfg!(target_os = "macos") { Os::MacOs } else if cfg!(windows) { Os::Windows } else { Os::Linux };

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let (t, icons) = (Theme::light(), Icons::with_sources(std::sync::Arc::new(|| {}), vec![]));
    let area = context_menu_area(cx, s, el().w_full().h(100.0), "area", |s: &mut App, at| { s.at = Some(at); popup::opened(s, "menu") });
    let mut field = el().key("field").size(50.0, 20.0).focusable(true)
        .on_focus_change(|s: &mut App, on, _| if on { s.ix.focused = Some("field".into()) } else if s.ix.focused.as_deref() == Some("field") { s.ix.focused = None });
    if s.claims { field = field.claim_key("f7".parse().unwrap(), |s: &mut App, _| s.log.push("claim")); }
    let pane = col().bind_action("copy", s.copy, |s: &mut App, _| s.log.push("copy")).child(field).child(area);

    let items = s.bar_actions.items(cx, s.bar.open.is_some(), &s.actions, &s.keymap);
    let menus = vec![BarMenu::new("Edit", vec![BarEntry::Item(items.bar_item("copy")), BarEntry::Item(items.bar_item("paste"))]),
        BarMenu::new("More", vec![BarEntry::Submenu(BarMenu::new("Sub", vec![BarEntry::Item(items.bar_item("deep"))]))])];
    let bar = window_bar(cx, s, &t, &icons, "bar", |s| &s.bar, |s| &mut s.bar, menus);

    let mut root = col().w(400.0).h_full().use_keys::<App>(&s.keys).bind_action("deep", s.copy, |s: &mut App, _| s.log.push("deep"))
        .child(bar.bar).child(pane).children(bar.menu);
    let items = s.context.items(cx, s.at.is_some(), &s.actions, &s.keymap);
    if let Some(at) = s.at {
        let on_dismiss: Dismiss<App> = Rc::new(|s: &mut App, _, tx| { s.at = None; popup::closed(s, tx) });
        let props = MenuProps::<App> { key: "menu".into(), anchor: "area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false,
            container_key: None, state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss };
        let (mut entries, mut sub) = (vec![MenuEntry::Item(items.item("paste"))], vec![MenuEntry::Item(items.item("deep"))]);
        if !s.late { entries.insert(0, MenuEntry::Item(items.item("copy"))); } else if !s.menu.path.is_empty() { sub.push(MenuEntry::Item(items.item("copy"))); }
        entries.push(MenuEntry::Submenu(Submenu::new("sub", "sub_menu", "Sub", sub)));
        root = root.child(context_menu(cx, s, &t, &icons, props, at, entries));
    }
    root
}

fn open_with(user: &UserKeymap, claims: bool) -> Runtime<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("copy", "Copy").with_shortcuts(&["f7"])).unwrap();
    actions.register(Action::new("paste", "Paste")).unwrap();
    actions.register(Action::new("deep", "Deep")).unwrap();
    let keymap = Keymap::new(&actions, user, OS);
    let keys = Keys::new(&keymap);
    let rune = keys.rune();
    let app = App { ix: Ix::default(), actions, keymap, keys, copy: Binding::Enabled, claims, late: false, at: None, menu: MenuState::default(),
        context: ActionMenu::new("context"), bar: MenuBarState::default(), bar_actions: ActionMenu::new("bar_menu"), log: Vec::new() };
    let mut rt = fonts::runtime(app, view, (400.0, 300.0), Env::new(false, 2.0)).with_keymap(rune);
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    rt
}
fn open() -> Runtime<App> { open_with(&UserKeymap::new(), false) }

fn settle(rt: &mut Runtime<App>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
fn right_click(rt: &mut Runtime<App>) {
    let (x, y) = rt.find("area").unwrap();
    rt.pointer_move(x, y);
    rt.button_down(x, y, PointerButton::Secondary);
    rt.button_up(x, y, PointerButton::Secondary);
}
fn send(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent { key: key.clone(), mods: Mods::default() });
    rt.key_up(KeyEvent { key, mods: Mods::default() });
}
fn press(rt: &mut Runtime<App>, key: Key) { send(rt, key); settle(rt); }
fn disabled(rt: &Runtime<App>, key: &str) -> bool {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).disabled
}
fn texts(rt: &Runtime<App>) -> Vec<String> { rt.elements().into_iter().filter_map(|e| e.text).collect() }

#[test]
fn a_context_menu_shows_and_runs_the_action_of_the_focused_pane() {
    let mut rt = open();
    right_click(&mut rt);
    settle(&mut rt);
    for _ in 0..2 {
        assert_eq!((disabled(&rt, "context.copy"), disabled(&rt, "context.paste")), (false, true), "focus {:?}", rt.state.ix.focused);
        press(&mut rt, Key::Down);
    }
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("context.copy"));
    press(&mut rt, Key::Enter);
    assert_eq!((rt.state.at, rt.state.log.as_slice()), (None, &["copy"][..]));
}

#[test]
fn an_item_keeps_its_state_while_the_menu_is_open_and_then_runs_nothing() {
    let mut rt = open();
    right_click(&mut rt);
    settle(&mut rt);
    rt.update(|s, _| s.copy = Binding::Disabled);
    settle(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Right);
    assert!(!disabled(&rt, "context.copy") && !disabled(&rt, "context.deep"), "in the menu and its submenu");
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Enter);
    assert_eq!((rt.state.at, rt.state.log.is_empty()), (None, true));
    right_click(&mut rt);
    settle(&mut rt);
    assert!(disabled(&rt, "context.copy"), "the next time the menu opens");
}

#[test]
fn an_item_made_after_its_menu_opened_still_shows_the_action_of_the_focused_pane() {
    let mut rt = open();
    rt.update(|s, _| s.late = true);
    right_click(&mut rt);
    settle(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Right);
    assert!(!disabled(&rt, "context.copy"), "focus {:?}", rt.state.ix.focused);
}

#[test]
fn a_key_right_after_the_press_that_opens_a_menu_does_not_change_its_items() {
    let mut rt = open();
    right_click(&mut rt);
    send(&mut rt, Key::Down);
    settle(&mut rt);
    assert!(!disabled(&rt, "context.copy"), "focus {:?}", rt.state.ix.focused);
}

#[test]
fn a_menu_bar_in_the_window_shows_the_action_of_the_focused_pane_from_the_keyboard() {
    let mut rt = open();
    press(&mut rt, Key::Function(10));
    press(&mut rt, Key::Down);
    assert_eq!((disabled(&rt, "bar_menu.copy"), disabled(&rt, "bar_menu.paste")), (false, true));
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Right);
    assert!(!disabled(&rt, "bar_menu.deep"), "in the submenu of the next menu");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!((rt.state.bar.open, rt.state.log.as_slice()), (None, &["deep"][..]));
}

#[test]
fn a_menu_bar_in_the_window_runs_the_action_of_the_focused_pane_with_the_pointer() {
    let mut rt = open();
    let click = |rt: &mut Runtime<App>, key: &str| {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        settle(rt);
        rt.pointer_up(x, y);
        settle(rt);
    };
    click(&mut rt, "bar_0");
    assert_eq!((disabled(&rt, "bar_menu.copy"), disabled(&rt, "bar_menu.paste")), (false, true));
    click(&mut rt, "bar_menu.copy");
    assert_eq!((rt.state.bar.open, rt.state.log.as_slice(), rt.state.ix.focused.as_deref()), (None, &["copy"][..], Some("field")));
}

#[test]
fn menus_show_the_shortcut_that_the_user_chose() {
    let mut user = UserKeymap::new();
    user.hide("copy", Shortcut::parse("f7").unwrap());
    user.add("copy", Shortcut::parse("mod+k f8").unwrap());
    let mut rt = open_with(&user, false);
    let expected = if OS == Os::MacOs { "⌘K F8" } else { "Ctrl+K F8" };
    right_click(&mut rt);
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t == expected), "context menu: {:?}", texts(&rt));
    press(&mut rt, Key::Escape);
    press(&mut rt, Key::Function(10));
    assert!(texts(&rt).iter().any(|t| t == expected), "menu bar: {:?}", texts(&rt));
}

#[test]
fn a_claim_wins_over_the_shortcut_of_an_action_in_the_menu_bar() {
    for (claims, runs) in [(false, "copy"), (true, "claim")] {
        let mut rt = open_with(&UserKeymap::new(), claims);
        press(&mut rt, Key::Function(7));
        assert_eq!(rt.state.log, [runs]);
    }
}
