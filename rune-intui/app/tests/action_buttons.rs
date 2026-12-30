//! Buttons for actions in a toolbar, with a pane beside it. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, Icons, Ix, Theme, fonts, icons::AllIconsKeys, interaction::interactive, menu::MenuEntry, text_field::TextField};
use ruwel_app::toolbar::ActionToolbar;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, scope::{BindAction, Binding}};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, col, el};

struct App { ix: Ix, bar: ActionToolbar, actions: Actions, keymap: Keymap, icons: Icons, copy: Binding, pane: bool, pane_enabled: bool, wrap: bool, log: Vec<&'static str>,
             /// The toolbar has a search field after its buttons.
             search: Option<TextEdit>,
             /// The pane is this text field.
             text: Option<TextEdit>, copied: String,
             /// A text field in the corner, away from the menus.
             note: Option<TextEdit>,
             /// Another toolbar, between the first one and the pane.
             second: Option<ActionToolbar>,
             /// The toolbar has a button with a menu, and a split button.
             menus: bool,
             /// Without the button that has the menu.
             no_more: bool }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The window has a Copy of its own, and so has the pane, with Wrap that only the pane has.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let b = s.bar.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| &s.bar, |s| &mut s.bar);
    let mut content = vec![b.button("copy", AllIconsKeys::Actions::Copy), b.toggle("wrap", AllIconsKeys::Actions::Copy, s.wrap)];
    if let Some(edit) = &s.search { content.push(TextField::new("search").on_edit(|s: &mut App| s.search.as_mut().unwrap()).view(s, &t, edit).w(80.0)); }
    if s.menus {
        if !s.no_more { content.push(b.menu("more", "More", AllIconsKeys::Actions::Copy, vec![MenuEntry::Item(b.item("copy")), MenuEntry::Item(b.item("paste"))])); }
        content.push(b.split("copy", AllIconsKeys::Actions::Copy, "Other Copies", vec![MenuEntry::Item(b.item("wrap"))]));
    }
    let bar = b.bar(content);
    let mut root = col().w_full().h_full().bind_action("copy", Binding::Enabled, |s: &mut App, _| s.log.push("window")).child(bar);
    if let Some(second) = &s.second {
        let b = second.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| s.second.as_ref().unwrap(), |s| s.second.as_mut().unwrap());
        root = root.child(b.bar(vec![b.button("wrap", AllIconsKeys::Actions::Copy)]));
    }
    if let Some(edit) = &s.text {
        root = root.child(col().bind_action("copy", s.copy, |s: &mut App, _| {
            let edit = s.text.as_ref().unwrap();
            let (from, to) = edit.range();
            s.copied = edit.text[from..to].to_owned();
        }).child(TextField::new("field").on_edit(|s: &mut App| s.text.as_mut().unwrap()).view(s, &t, edit).w(100.0)));
    } else if s.pane {
        let field = el().key("field").size(50.0, 20.0).focusable(s.pane_enabled).disabled(!s.pane_enabled);
        root = root.child(col().key("pane")
            .bind_action("copy", s.copy, |s: &mut App, _| s.log.push("pane"))
            .bind_action("wrap", Binding::Enabled, |s: &mut App, _| s.wrap = !s.wrap)
            .child(interactive::<App>(field, "field", s.pane_enabled)));
    }
    if let Some(edit) = &s.note { root = root.child(TextField::new("note").on_edit(|s: &mut App| s.note.as_mut().unwrap()).view(s, &t, edit).w(100.0).absolute(190.0, 160.0)); }
    root.children(b.popups())
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }

/// The app with the focus in the pane.
fn open() -> Runtime<App> { open_with(|_| {}) }

fn open_with(set: fn(&mut App)) -> Runtime<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("copy", "Copy").with_shortcuts(&["f7"])).unwrap();
    actions.register(Action::new("wrap", "Wrap Lines")).unwrap();
    actions.register(Action::new("paste", "Paste")).unwrap();
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    let mut app = App { ix: Ix::default(), bar: ActionToolbar::new("bar"), actions, keymap, icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                    copy: Binding::Enabled, pane: true, pane_enabled: true, wrap: false, log: vec![],
                    search: None, text: None, copied: String::new(), note: None, second: None, menus: false, no_more: false };
    set(&mut app);
    let mut rt = fonts::runtime(app, view, (300.0, 200.0), Env::new(false, 2.0));
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    rt
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    click_at(rt, x, y);
}

fn click_at(rt: &mut Runtime<App>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    settle(rt);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    settle(rt);
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}

/// Tab back from the pane to the button keyed `key`.
fn tab_to(rt: &mut Runtime<App>, key: &str) {
    for _ in 0..6 {
        if focus(rt).as_deref() == Some(key) { return }
        press(rt, Key::Tab, Mods { shift: true, ..Mods::default() });
    }
    panic!("the focus is on {:?}", focus(rt));
}

/// The key of the element with the focus. A text field's own is around the one that has it.
fn focus(rt: &Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.path.split('/').rev().find(|part| !part.starts_with('#')).map(str::to_owned))
}
fn disabled(rt: &Runtime<App>, key: &str) -> bool { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().disabled }

#[test]
fn a_click_runs_the_action_of_the_focused_pane_and_keeps_its_focus() {
    let mut rt = open();
    let (x, y) = rt.find("bar.copy").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    settle(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("field"), "while the button is held");
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn a_disabled_button_does_nothing_and_leaves_the_focus() {
    let mut rt = open();
    rt.update(|s, _| s.copy = Binding::Blocking);
    settle(&mut rt);
    assert!(disabled(&rt, "bar.copy"));
    click(&mut rt, "bar.copy");
    assert_eq!((rt.state.log.is_empty(), focus(&rt).as_deref()), (true, Some("field")));
}

#[test]
fn a_toggle_turns_the_panes_setting_on_and_shows_it() {
    let mut rt = open();
    let shown = |rt: &Runtime<App>, state: &str| rt.accessibility_json().to_string().contains(&format!(r#""role":"check-box","states":["{state}"]"#));
    assert!(shown(&rt, "unchecked"));
    click(&mut rt, "bar.wrap");
    assert!(rt.state.wrap && shown(&rt, "checked"));
}

#[test]
fn space_on_a_button_reached_with_tab_runs_the_action_of_the_pane_the_user_came_from() {
    let mut rt = open();
    tab_to(&mut rt, "bar.copy");
    assert!(!disabled(&rt, "bar.wrap"), "a button for an action that only the pane has");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn space_uses_the_buttons_own_place_when_the_pane_is_gone_or_disabled() {
    let gone: [fn(&mut App); 2] = [|s| s.pane = false, |s| s.pane_enabled = false];
    for (i, gone) in gone.into_iter().enumerate() {
        let mut rt = open();
        tab_to(&mut rt, "bar.copy");
        rt.update(move |s, _| gone(s));
        settle(&mut rt);
        press(&mut rt, Key::Text(" ".into()), Mods::default());
        assert_eq!(rt.state.log, ["window"], "case {i}");
    }
}

#[test]
fn resting_on_a_button_shows_its_title_and_shortcut_also_when_it_is_disabled() {
    let mut rt = open();
    rt.update(|s, _| s.copy = Binding::Blocking);
    settle(&mut rt);
    let (x, y) = rt.find("bar.copy").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    let texts = |rt: &Runtime<App>| rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>();
    let before = texts(&rt);
    rt.update(|s, tx| { let at = tx.clock() + 5.0; s.bar.poll(&Theme::light().tooltip, at, s.ix.presses); });
    settle(&mut rt);
    assert_eq!((before, texts(&rt)), (vec![], vec!["Copy".to_owned(), "F7".to_owned()]));
}

#[test]
fn a_field_in_the_toolbar_is_not_the_pane_the_user_came_from() {
    let mut rt = open_with(|s| s.search = Some(TextEdit::new("")));
    tab_to(&mut rt, "search");
    assert!(!disabled(&rt, "bar.wrap"), "from the field");
    tab_to(&mut rt, "bar.copy");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn an_action_that_could_not_run_does_not_run_later() {
    let mut rt = open();
    tab_to(&mut rt, "bar.copy");
    let space = KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() };
    rt.key(space.clone());
    settle(&mut rt);
    rt.key_up(space);
    // After the button found that the pane can take the focus, and before the focus moves.
    rt.update(|_, tx| tx.read_elements(|_: &mut App, _, tx| tx.read_elements(|s: &mut App, _, _| s.pane_enabled = false)));
    settle(&mut rt);
    assert_eq!((focus(&rt).as_deref(), rt.state.log.is_empty()), (Some("bar.copy"), true), "the pane doesn't take the focus");
    rt.update(|s, _| s.pane_enabled = true);
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    assert_eq!((focus(&rt).as_deref(), rt.state.log.is_empty()), (Some("field"), true));
}

#[test]
fn copy_from_a_button_reached_with_tab_gets_the_selection_of_the_text_field() {
    let mut rt = open_with(|s| s.text = Some(TextEdit::new("one two")));
    rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    settle(&mut rt);
    tab_to(&mut rt, "bar.copy");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    assert_eq!((rt.state.copied.as_str(), rt.state.log.len(), focus(&rt).as_deref()), ("two", 0, Some("field")));
}

#[test]
fn a_text_field_that_loses_the_focus_for_good_after_a_toolbar_loses_its_selection() {
    let mut rt = open_with(|s| s.text = Some(TextEdit::new("one two")));
    rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    settle(&mut rt);
    tab_to(&mut rt, "bar.copy");
    assert_eq!(rt.state.text.as_ref().unwrap().range(), (4, 7), "on the button");
    rt.update(|_, tx| tx.blur());
    settle(&mut rt);
    assert_eq!(rt.state.text.as_ref().unwrap().range(), (7, 7));
}

#[test]
fn a_text_field_loses_its_selection_also_when_the_focus_went_through_a_field_in_the_toolbar() {
    let mut rt = open_with(|s| (s.text, s.search) = (Some(TextEdit::new("one two")), Some(TextEdit::new(""))));
    rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    settle(&mut rt);
    tab_to(&mut rt, "search");
    tab_to(&mut rt, "bar.copy");
    assert_eq!(rt.state.text.as_ref().unwrap().range(), (4, 7), "on the button");
    rt.update(|_, tx| tx.blur());
    settle(&mut rt);
    assert_eq!(rt.state.text.as_ref().unwrap().range(), (7, 7));
}

#[test]
fn a_toolbar_reached_from_another_one_acts_on_the_pane_before_both() {
    let mut rt = open_with(|s| s.second = Some(ActionToolbar::new("second")));
    tab_to(&mut rt, "second.wrap");
    tab_to(&mut rt, "bar.copy");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn a_click_on_another_button_than_the_one_with_the_focus_runs_the_action_of_the_pane() {
    let mut rt = open();
    tab_to(&mut rt, "bar.wrap");
    click(&mut rt, "bar.copy");
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

/// Jewel's icon buttons are 24 by 24, a toolbar puts no gap between them, and a toggle that is on is Int UI's blue. The
/// tooltip has the title in Int UI's grey 12, 8 points, and the shortcut in the grey for information, 7.
#[test]
fn the_toolbar_and_its_tooltip_look_like_int_ui() {
    let mut rt = open();
    // Jewel draws the blue only in an app that says whether its window is active.
    rt.update(|s, _| (s.wrap, s.ix.tracks_activation) = (true, true));
    let (x, y) = rt.find("bar.copy").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    rt.update(|s, tx| { let at = tx.clock() + 5.0; s.bar.poll(&Theme::light().tooltip, at, s.ix.presses); });
    settle(&mut rt);
    let all = rt.elements();
    let of = |key: &str| all.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
    let text = |text: &str| all.iter().find(|e| e.text.as_deref() == Some(text)).unwrap();
    assert_eq!((of("bar.copy").rect, of("bar.wrap").rect), ([0.0, 0.0, 24.0, 24.0], [24.0, 0.0, 24.0, 24.0]));
    let (title, shortcut) = (text("Copy"), text("F7"));
    assert_eq!((shortcut.rect[0] - (title.rect[0] + title.rect[2]), shortcut.rect[1]), (8.0, title.rect[1]));
    assert_eq!(of("bar.wrap").fill.hex().to_lowercase(), "#3574f0ff");
    assert_eq!([title, shortcut].map(|e| e.text_color.unwrap().hex().to_lowercase()), ["#ebecf0ff", "#818594ff"]);
}

fn exists(rt: &Runtime<App>, key: &str) -> bool { rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting) }

/// The app with the menu buttons, and the focus in the pane.
fn open_menus() -> Runtime<App> { open_with(|s| s.menus = true) }

#[test]
fn an_item_of_a_buttons_menu_runs_the_action_of_the_focused_pane_and_leaves_the_focus_there() {
    let mut rt = open_menus();
    click(&mut rt, "bar_menu.more");
    assert_eq!((disabled(&rt, "bar_item.copy"), disabled(&rt, "bar_item.paste")), (false, true), "in the menu");
    assert!(!disabled(&rt, "bar.copy"), "the toolbar's own button while the menu is open");
    press(&mut rt, Key::Down, Mods::default());
    assert_eq!((focus(&rt).as_deref(), disabled(&rt, "bar.copy")), (Some("bar_item.copy"), false));
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref(), exists(&rt, "bar_item.copy")), (&["pane"][..], Some("field"), false));
}

#[test]
fn an_item_of_a_menu_opened_from_a_button_reached_with_tab_runs_the_action_of_the_pane() {
    let mut rt = open_menus();
    tab_to(&mut rt, "bar_menu.more");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!((exists(&rt, "bar_item.copy"), focus(&rt).as_deref()), (false, Some("bar_menu.more")), "Escape gives the focus back to the button");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn copy_from_a_buttons_menu_gets_the_selection_of_the_text_field() {
    for tab in [false, true] {
        let mut rt = open_with(|s| (s.menus, s.text) = (true, Some(TextEdit::new("one two"))));
        rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        settle(&mut rt);
        if tab { tab_to(&mut rt, "bar_menu.more"); press(&mut rt, Key::Text(" ".into()), Mods::default()); } else { click(&mut rt, "bar_menu.more"); }
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!((rt.state.copied.as_str(), focus(&rt).as_deref(), rt.state.text.as_ref().unwrap().range()), ("two", Some("field"), (4, 7)), "tab: {tab}");
    }
}

#[test]
fn a_split_button_runs_its_action_and_its_arrow_opens_the_other_ones() {
    let mut rt = open_menus();
    let rect = |key: &str| rt.elements().into_iter().rfind(|e| e.key.as_deref() == Some(key)).unwrap().rect;
    let (button, arrow) = (rect("bar.copy"), rect("bar_menu.copy"));
    assert_eq!(arrow, [button[0] + 24.0, 0.0, 16.0, 24.0]);
    click(&mut rt, "bar_menu.copy");
    assert!(rt.state.log.is_empty(), "the arrow doesn't run the button's action");
    click(&mut rt, "bar_item.wrap");
    assert_eq!((rt.state.wrap, focus(&rt).as_deref()), (true, Some("field")));
}

#[test]
fn a_text_field_keeps_its_selection_until_the_focus_goes_somewhere_else_after_a_menu() {
    for outside in [false, true] {
        let mut rt = open_with(|s| (s.menus, s.text) = (true, Some(TextEdit::new("one two"))));
        rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        settle(&mut rt);
        click(&mut rt, "bar_menu.more");
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(focus(&rt).as_deref(), Some("bar_item.copy"));
        if outside { click_at(&mut rt, 280.0, 180.0); } else { press(&mut rt, Key::Escape, Mods::default()); }
        let range = |rt: &Runtime<App>| rt.state.text.as_ref().unwrap().range();
        assert_eq!((exists(&rt, "bar_item.copy"), focus(&rt).as_deref(), range(&rt)), (false, Some("field"), (4, 7)), "outside: {outside}");
        rt.update(|_, tx| tx.blur());
        settle(&mut rt);
        assert_eq!(range(&rt), (7, 7), "outside: {outside}");
    }
}

#[test]
fn a_press_on_another_menu_button_leaves_the_actions_to_the_pane() {
    for tab in [false, true] {
        let mut rt = open_menus();
        if tab { tab_to(&mut rt, "bar_menu.more"); press(&mut rt, Key::Text(" ".into()), Mods::default()); } else { click(&mut rt, "bar_menu.more"); }
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(focus(&rt).as_deref(), Some("bar_item.copy"));
        click(&mut rt, "bar_menu.copy");
        assert_eq!((exists(&rt, "bar_item.copy"), exists(&rt, "bar_item.wrap")), (false, true), "tab: {tab}");
        assert!(!disabled(&rt, "bar.copy") && !disabled(&rt, "bar_item.wrap"), "tab: {tab}");
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!((rt.state.wrap, focus(&rt).as_deref()), (true, Some("field")), "tab: {tab}");
    }
}

/// Opens the menu of the button with the mouse, or with the keyboard on the button, and goes to its first item if `down`.
fn open_more(rt: &mut Runtime<App>, tab: bool, down: bool) {
    if tab { tab_to(rt, "bar_menu.more"); press(rt, Key::Text(" ".into()), Mods::default()); } else { click(rt, "bar_menu.more"); }
    if down && !tab { press(rt, Key::Down, Mods::default()); }
    assert!(exists(rt, "bar_item.copy"));
}

#[test]
fn a_press_on_a_text_field_beside_an_open_menu_gives_it_the_focus() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut rt = open_with(|s| { s.menus = true; s.search = Some(TextEdit::new("")); });
        open_more(&mut rt, tab, down);
        click(&mut rt, "search");
        assert_eq!((exists(&rt, "bar_item.copy"), focus(&rt).as_deref()), (false, Some("search")), "tab {tab}, down {down}");
    }
}

#[test]
fn a_text_field_loses_its_selection_to_another_one_pressed_beside_an_open_menu() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut rt = open_with(|s| { s.menus = true; s.text = Some(TextEdit::new("one two")); s.note = Some(TextEdit::new("")); });
        press(&mut rt, Key::Command('a'), Mods { cmd: true, ..Mods::default() });
        open_more(&mut rt, tab, down);
        let selected = |rt: &Runtime<App>| rt.state.text.as_ref().unwrap().range();
        assert_eq!(selected(&rt), (0, 7), "while the menu is open");
        click(&mut rt, "note");
        assert_eq!((focus(&rt).as_deref(), selected(&rt)), (Some("note"), (7, 7)), "tab {tab}, down {down}");
    }
}

#[test]
fn a_click_on_a_button_beside_an_open_menu_runs_the_action_of_the_pane() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut rt = open_menus();
        open_more(&mut rt, tab, down);
        click(&mut rt, "bar.wrap");
        assert_eq!((rt.state.wrap, exists(&rt, "bar_item.copy")), (true, false), "tab {tab}, down {down}");
        click(&mut rt, "bar.copy");
        assert_eq!(rt.state.log, ["pane"], "tab {tab}, down {down}");
    }
}

#[test]
fn a_second_click_on_a_menu_button_closes_its_menu() {
    let mut rt = open_menus();
    for down in [false, true] {
        click(&mut rt, "bar_menu.more");
        assert!(exists(&rt, "bar_item.copy"));
        let fill = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("bar_menu.more")).unwrap().fill;
        assert_eq!(Some(fill), Theme::light().icon_button.colors.background_pressed, "the button stays pressed while its menu is open");
        if down { press(&mut rt, Key::Down, Mods::default()); }
        click(&mut rt, "bar_menu.more");
        assert_eq!((exists(&rt, "bar_item.copy"), focus(&rt).as_deref()), (false, Some("field")), "an item had the focus: {down}");
    }
}

#[test]
fn a_screen_readers_press_opens_and_closes_the_menu_of_a_button() {
    let mut rt = open_menus();
    for open in [true, false, true] {
        assert!(rt.accessibility_action("bar_menu.more", rune::rune_a11y::Action::Click, None));
        settle(&mut rt);
        assert_eq!(exists(&rt, "bar_item.copy"), open);
    }
}

#[test]
fn a_menu_goes_with_its_button_and_the_toolbar_works_on() {
    for tab in [false, true] {
        let mut rt = open_menus();
        if tab { tab_to(&mut rt, "bar_menu.more"); press(&mut rt, Key::Text(" ".into()), Mods::default()); } else { click(&mut rt, "bar_menu.more"); }
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(focus(&rt).as_deref(), Some("bar_item.copy"));
        rt.update(|s, _| s.no_more = true);
        settle(&mut rt);
        assert_eq!((exists(&rt, "bar_item.copy"), focus(&rt).as_deref()), (false, Some("field")), "tab: {tab}");
        rt.update(|s, _| s.copy = Binding::Blocking);
        settle(&mut rt);
        assert!(disabled(&rt, "bar.copy"), "the buttons follow the pane again, tab: {tab}");
    }
}
