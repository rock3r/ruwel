//! Buttons for actions in a toolbar, with a pane beside it. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, Icons, Ix, Theme, icons::AllIconsKeys, interaction::interactive, menu::MenuEntry, text_field::TextField};
use ruwel_app::toolbar::ActionToolbar;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, scope::{BindAction, Binding}};
use ruwel_test::{TestWindow, Ui, text};
use rune::{Cx, El, Key, KeyEvent, Mods, TextEdit, col, el};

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
    let mut content = vec![b.toggle("wrap", AllIconsKeys::Actions::Copy, s.wrap)];
    // The key of a button is its action's, so with the menus Copy is only the split button.
    if !s.menus { content.insert(0, b.button("copy", AllIconsKeys::Actions::Copy)); }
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
        let field = el().key("field").size(50.0, 20.0).focusable(s.pane_enabled).disabled(!s.pane_enabled).("Pane");
        root = root.child(col().key("pane")
            .bind_action("copy", s.copy, |s: &mut App, _| s.log.push("pane"))
            .bind_action("wrap", Binding::Enabled, |s: &mut App, _| s.wrap = !s.wrap)
            .child(interactive::<App>(field, "field", s.pane_enabled)));
    }
    if let Some(edit) = &s.note { root = root.child(TextField::new("note").on_edit(|s: &mut App| s.note.as_mut().unwrap()).view(s, &t, edit).w(100.0).absolute(190.0, 160.0)); }
    root.children(b.popups())
}

/// The app with the focus in the pane.
fn open() -> Ui<App> { open_with(|_| {}) }

fn open_with(set: fn(&mut App)) -> Ui<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("copy", "Copy").with_shortcuts(&["f7"])).unwrap();
    actions.register(Action::new("wrap", "Wrap Lines")).unwrap();
    actions.register(Action::new("paste", "Paste")).unwrap();
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    let mut app = App { ix: Ix::default(), bar: ActionToolbar::new("bar"), actions, keymap, icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                    copy: Binding::Enabled, pane: true, pane_enabled: true, wrap: false, log: vec![],
                    search: None, text: None, copied: String::new(), note: None, second: None, menus: false, no_more: false };
    set(&mut app);
    let mut ui = TestWindow::new(300.0, 200.0).open(app, view);
    ui.update(|_, tx| tx.focus("field", false));
    ui
}

fn click_at(ui: &mut Ui<App>, x: f32, y: f32) {
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.settle();
    ui.rt.pointer_up(x, y);
    ui.settle();
}

fn press(ui: &mut Ui<App>, key: Key, mods: Mods) {
    ui.rt.key(KeyEvent { key: key.clone(), mods });
    ui.settle();
    ui.rt.key_up(KeyEvent { key, mods });
    ui.settle();
}

/// Tab back from the pane to the button keyed `key`.
fn tab_to(ui: &mut Ui<App>, key: &str) {
    for _ in 0..6 {
        if ui.focused().as_deref() == Some(key) { return }
        press(ui, Key::Tab, Mods { shift: true, ..Mods::default() });
    }
    panic!("the focus is on {:?}", ui.focused());
}

fn disabled(ui: &Ui<App>, key: &str) -> bool { ui.get(key).is("disabled") }

#[test]
fn a_click_runs_the_action_of_the_focused_pane_and_keeps_its_focus() {
    let mut ui = open();
    let (x, y) = ui.rt.find("bar.copy").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.settle();
    assert_eq!(ui.focused().as_deref(), Some("field"), "while the button is held");
    ui.rt.pointer_up(x, y);
    ui.settle();
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn a_disabled_button_does_nothing_and_leaves_the_focus() {
    let mut ui = open();
    ui.update(|s, _| s.copy = Binding::Blocking);
    assert!(disabled(&ui, "bar.copy"));
    ui.click("bar.copy");
    assert_eq!((ui.rt.state.log.is_empty(), ui.focused().as_deref()), (true, Some("field")));
}

#[test]
fn a_toggle_turns_the_panes_setting_on_and_shows_it() {
    let mut ui = open();
    let shown = |ui: &Ui<App>, state: &str| ui.rt.accessibility_json().to_string().contains(&format!(r#""role":"check-box","states":["{state}"]"#));
    assert!(shown(&ui, "unchecked"));
    ui.click("bar.wrap");
    assert!(ui.rt.state.wrap && shown(&ui, "checked"));
}

#[test]
fn space_on_a_button_reached_with_tab_runs_the_action_of_the_pane_the_user_came_from() {
    let mut ui = open();
    tab_to(&mut ui, "bar.copy");
    assert!(!disabled(&ui, "bar.wrap"), "a button for an action that only the pane has");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn space_uses_the_buttons_own_place_when_the_pane_is_gone_or_disabled() {
    let gone: [fn(&mut App); 2] = [|s| s.pane = false, |s| s.pane_enabled = false];
    for (i, gone) in gone.into_iter().enumerate() {
        let mut ui = open();
        tab_to(&mut ui, "bar.copy");
        ui.update(move |s, _| gone(s));
        press(&mut ui, Key::Text(" ".into()), Mods::default());
        assert_eq!(ui.rt.state.log, ["window"], "case {i}");
    }
}

#[test]
fn resting_on_a_button_shows_its_title_and_shortcut_also_when_it_is_disabled() {
    let mut ui = open();
    ui.update(|s, _| s.copy = Binding::Blocking);
    let (x, y) = ui.rt.find("bar.copy").unwrap();
    ui.rt.pointer_move(x, y);
    ui.settle();
    let before = ui.texts();
    ui.update(|s, tx| { let at = tx.clock() + 5.0; s.bar.poll(&Theme::light().tooltip, at, s.ix.presses); });
    assert_eq!((before, ui.texts()), (vec![], vec!["Copy".to_owned(), "F7".to_owned()]));
}

#[test]
fn a_field_in_the_toolbar_is_not_the_pane_the_user_came_from() {
    let mut ui = open_with(|s| s.search = Some(TextEdit::new("")));
    tab_to(&mut ui, "search");
    assert!(!disabled(&ui, "bar.wrap"), "from the field");
    tab_to(&mut ui, "bar.copy");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn an_action_that_could_not_run_does_not_run_later() {
    let mut ui = open();
    tab_to(&mut ui, "bar.copy");
    let space = KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() };
    ui.rt.key(space.clone());
    ui.settle();
    ui.rt.key_up(space);
    // After the button found that the pane can take the focus, and before the focus moves.
    ui.update(|_, tx| tx.read_elements(|_: &mut App, _, tx| tx.read_elements(|s: &mut App, _, _| s.pane_enabled = false)));
    assert_eq!((ui.focused().as_deref(), ui.rt.state.log.is_empty()), (Some("bar.copy"), true), "the pane doesn't take the focus");
    ui.update(|s, _| s.pane_enabled = true);
    ui.update(|_, tx| tx.focus("field", false));
    assert_eq!((ui.focused().as_deref(), ui.rt.state.log.is_empty()), (Some("field"), true));
}

#[test]
fn copy_from_a_button_reached_with_tab_gets_the_selection_of_the_text_field() {
    let mut ui = open_with(|s| s.text = Some(TextEdit::new("one two")));
    ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    tab_to(&mut ui, "bar.copy");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    assert_eq!((ui.rt.state.copied.as_str(), ui.rt.state.log.len(), ui.focused().as_deref()), ("two", 0, Some("field")));
}

#[test]
fn a_text_field_that_loses_the_focus_for_good_after_a_toolbar_loses_its_selection() {
    let mut ui = open_with(|s| s.text = Some(TextEdit::new("one two")));
    ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    tab_to(&mut ui, "bar.copy");
    assert_eq!(ui.rt.state.text.as_ref().unwrap().range(), (4, 7), "on the button");
    ui.update(|_, tx| tx.blur());
    assert_eq!(ui.rt.state.text.as_ref().unwrap().range(), (7, 7));
}

#[test]
fn a_text_field_loses_its_selection_also_when_the_focus_went_through_a_field_in_the_toolbar() {
    let mut ui = open_with(|s| (s.text, s.search) = (Some(TextEdit::new("one two")), Some(TextEdit::new(""))));
    ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
    tab_to(&mut ui, "search");
    tab_to(&mut ui, "bar.copy");
    assert_eq!(ui.rt.state.text.as_ref().unwrap().range(), (4, 7), "on the button");
    ui.update(|_, tx| tx.blur());
    assert_eq!(ui.rt.state.text.as_ref().unwrap().range(), (7, 7));
}

#[test]
fn a_toolbar_reached_from_another_one_acts_on_the_pane_before_both() {
    let mut ui = open_with(|s| s.second = Some(ActionToolbar::new("second")));
    tab_to(&mut ui, "second.wrap");
    tab_to(&mut ui, "bar.copy");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn a_click_on_another_button_than_the_one_with_the_focus_runs_the_action_of_the_pane() {
    let mut ui = open();
    tab_to(&mut ui, "bar.wrap");
    ui.click("bar.copy");
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

/// Jewel's icon buttons are 24 by 24, a toolbar puts no gap between them, and a toggle that is on is Int UI's blue. The
/// tooltip has the title in Int UI's grey 12, 8 points, and the shortcut in the grey for information, 7.
#[test]
fn the_toolbar_and_its_tooltip_look_like_int_ui() {
    let mut ui = open();
    // Jewel draws the blue only in an app that says whether its window is active.
    ui.update(|s, _| (s.wrap, s.ix.tracks_activation) = (true, true));
    let (x, y) = ui.rt.find("bar.copy").unwrap();
    ui.rt.pointer_move(x, y);
    ui.settle();
    ui.update(|s, tx| { let at = tx.clock() + 5.0; s.bar.poll(&Theme::light().tooltip, at, s.ix.presses); });
    let of = |key: &str| ui.get(key).info;
    let text = |shown: &str| ui.get(text(shown)).info;
    assert_eq!((of("bar.copy").rect, of("bar.wrap").rect), ([0.0, 0.0, 24.0, 24.0], [24.0, 0.0, 24.0, 24.0]));
    let (title, shortcut) = (text("Copy"), text("F7"));
    assert_eq!((shortcut.rect[0] - (title.rect[0] + title.rect[2]), shortcut.rect[1]), (8.0, title.rect[1]));
    assert_eq!(of("bar.wrap").fill.hex().to_lowercase(), "#3574f0ff");
    assert_eq!([title, shortcut].map(|e| e.text_color.unwrap().hex().to_lowercase()), ["#ebecf0ff", "#818594ff"]);
}

/// The app with the menu buttons, and the focus in the pane.
fn open_menus() -> Ui<App> { open_with(|s| s.menus = true) }

#[test]
fn an_item_of_a_buttons_menu_runs_the_action_of_the_focused_pane_and_leaves_the_focus_there() {
    let mut ui = open_menus();
    ui.click("bar_menu.more");
    assert_eq!((disabled(&ui, "bar_item.copy"), disabled(&ui, "bar_item.paste")), (false, true), "in the menu");
    assert!(!disabled(&ui, "bar.copy"), "the toolbar's own button while the menu is open");
    press(&mut ui, Key::Down, Mods::default());
    assert_eq!((ui.focused().as_deref(), disabled(&ui, "bar.copy")), (Some("bar_item.copy"), false));
    press(&mut ui, Key::Enter, Mods::default());
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref(), ui.has("bar_item.copy")), (&["pane"][..], Some("field"), false));
}

#[test]
fn an_item_of_a_menu_opened_from_a_button_reached_with_tab_runs_the_action_of_the_pane() {
    let mut ui = open_menus();
    tab_to(&mut ui, "bar_menu.more");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    press(&mut ui, Key::Down, Mods::default());
    press(&mut ui, Key::Escape, Mods::default());
    assert_eq!((ui.has("bar_item.copy"), ui.focused().as_deref()), (false, Some("bar_menu.more")), "Escape gives the focus back to the button");
    press(&mut ui, Key::Text(" ".into()), Mods::default());
    press(&mut ui, Key::Down, Mods::default());
    press(&mut ui, Key::Enter, Mods::default());
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["pane"][..], Some("field")));
}

#[test]
fn copy_from_a_buttons_menu_gets_the_selection_of_the_text_field() {
    for tab in [false, true] {
        let mut ui = open_with(|s| (s.menus, s.text) = (true, Some(TextEdit::new("one two"))));
        ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        if tab { tab_to(&mut ui, "bar_menu.more"); press(&mut ui, Key::Text(" ".into()), Mods::default()); } else { ui.click("bar_menu.more"); }
        press(&mut ui, Key::Down, Mods::default());
        press(&mut ui, Key::Enter, Mods::default());
        assert_eq!((ui.rt.state.copied.as_str(), ui.focused().as_deref(), ui.rt.state.text.as_ref().unwrap().range()), ("two", Some("field"), (4, 7)), "tab: {tab}");
    }
}

#[test]
fn a_split_button_runs_its_action_and_its_arrow_opens_the_other_ones() {
    let mut ui = open_menus();
    let rect = |key: &str| ui.get(key).bounds;
    let (button, arrow) = (rect("bar.copy"), rect("bar_menu.copy"));
    assert_eq!(arrow, [button[0] + 24.0, 0.0, 16.0, 24.0]);
    ui.click("bar_menu.copy");
    assert!(ui.rt.state.log.is_empty(), "the arrow doesn't run the button's action");
    ui.click("bar_item.wrap");
    assert_eq!((ui.rt.state.wrap, ui.focused().as_deref()), (true, Some("field")));
}

#[test]
fn a_text_field_keeps_its_selection_until_the_focus_goes_somewhere_else_after_a_menu() {
    for outside in [false, true] {
        let mut ui = open_with(|s| (s.menus, s.text) = (true, Some(TextEdit::new("one two"))));
        ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        ui.click("bar_menu.more");
        press(&mut ui, Key::Down, Mods::default());
        assert_eq!(ui.focused().as_deref(), Some("bar_item.copy"));
        if outside { click_at(&mut ui, 280.0, 180.0); } else { press(&mut ui, Key::Escape, Mods::default()); }
        let range = |ui: &Ui<App>| ui.rt.state.text.as_ref().unwrap().range();
        assert_eq!((ui.has("bar_item.copy"), ui.focused().as_deref(), range(&ui)), (false, Some("field"), (4, 7)), "outside: {outside}");
        ui.update(|_, tx| tx.blur());
        assert_eq!(range(&ui), (7, 7), "outside: {outside}");
    }
}

#[test]
fn a_press_on_another_menu_button_leaves_the_actions_to_the_pane() {
    for tab in [false, true] {
        let mut ui = open_menus();
        if tab { tab_to(&mut ui, "bar_menu.more"); press(&mut ui, Key::Text(" ".into()), Mods::default()); } else { ui.click("bar_menu.more"); }
        press(&mut ui, Key::Down, Mods::default());
        assert_eq!(ui.focused().as_deref(), Some("bar_item.copy"));
        ui.click("bar_menu.copy");
        assert_eq!((ui.has("bar_item.copy"), ui.has("bar_item.wrap")), (false, true), "tab: {tab}");
        assert!(!disabled(&ui, "bar.copy") && !disabled(&ui, "bar_item.wrap"), "tab: {tab}");
        press(&mut ui, Key::Down, Mods::default());
        press(&mut ui, Key::Enter, Mods::default());
        assert_eq!((ui.rt.state.wrap, ui.focused().as_deref()), (true, Some("field")), "tab: {tab}");
    }
}

/// Opens the menu of the button with the mouse, or with the keyboard on the button, and goes to its first item if `down`.
fn open_more(ui: &mut Ui<App>, tab: bool, down: bool) {
    if tab { tab_to(ui, "bar_menu.more"); press(ui, Key::Text(" ".into()), Mods::default()); } else { ui.click("bar_menu.more"); }
    if down && !tab { press(ui, Key::Down, Mods::default()); }
    assert!(ui.has("bar_item.copy"));
}

#[test]
fn a_press_on_a_text_field_beside_an_open_menu_gives_it_the_focus() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut ui = open_with(|s| { s.menus = true; s.search = Some(TextEdit::new("")); });
        open_more(&mut ui, tab, down);
        ui.click("search");
        assert_eq!((ui.has("bar_item.copy"), ui.focused().as_deref()), (false, Some("search")), "tab {tab}, down {down}");
    }
}

#[test]
fn a_text_field_loses_its_selection_to_another_one_pressed_beside_an_open_menu() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut ui = open_with(|s| { s.menus = true; s.text = Some(TextEdit::new("one two")); s.note = Some(TextEdit::new("")); });
        press(&mut ui, Key::Command('a'), Mods { cmd: true, ..Mods::default() });
        open_more(&mut ui, tab, down);
        let selected = |ui: &Ui<App>| ui.rt.state.text.as_ref().unwrap().range();
        assert_eq!(selected(&ui), (0, 7), "while the menu is open");
        ui.click("note");
        assert_eq!((ui.focused().as_deref(), selected(&ui)), (Some("note"), (7, 7)), "tab {tab}, down {down}");
    }
}

#[test]
fn a_click_on_a_button_beside_an_open_menu_runs_the_action_of_the_pane() {
    for (tab, down) in [(false, false), (false, true), (true, true)] {
        let mut ui = open_menus();
        open_more(&mut ui, tab, down);
        ui.click("bar.wrap");
        assert_eq!((ui.rt.state.wrap, ui.has("bar_item.copy")), (true, false), "tab {tab}, down {down}");
        ui.click("bar.copy");
        assert_eq!(ui.rt.state.log, ["pane"], "tab {tab}, down {down}");
    }
}

#[test]
fn a_second_click_on_a_menu_button_closes_its_menu() {
    let mut ui = open_menus();
    for down in [false, true] {
        ui.click("bar_menu.more");
        assert!(ui.has("bar_item.copy"));
        let fill = ui.get("bar_menu.more").info.fill;
        assert_eq!(Some(fill), Theme::light().icon_button.colors.background_pressed, "the button stays pressed while its menu is open");
        if down { press(&mut ui, Key::Down, Mods::default()); }
        ui.click("bar_menu.more");
        assert_eq!((ui.has("bar_item.copy"), ui.focused().as_deref()), (false, Some("field")), "an item had the focus: {down}");
    }
}

#[test]
fn a_screen_readers_press_opens_and_closes_the_menu_of_a_button() {
    let mut ui = open_menus();
    for open in [true, false, true] {
        assert!(ui.rt.accessibility_action("bar_menu.more", rune::rune_a11y::Action::Click, None));
        ui.settle();
        assert_eq!(ui.has("bar_item.copy"), open);
    }
}

#[test]
fn a_menu_goes_with_its_button_and_the_toolbar_works_on() {
    for tab in [false, true] {
        let mut ui = open_menus();
        if tab { tab_to(&mut ui, "bar_menu.more"); press(&mut ui, Key::Text(" ".into()), Mods::default()); } else { ui.click("bar_menu.more"); }
        press(&mut ui, Key::Down, Mods::default());
        assert_eq!(ui.focused().as_deref(), Some("bar_item.copy"));
        ui.update(|s, _| s.no_more = true);
        assert_eq!((ui.has("bar_item.copy"), ui.focused().as_deref()), (false, Some("field")), "tab: {tab}");
        ui.update(|s, _| s.copy = Binding::Blocking);
        assert!(disabled(&ui, "bar.copy"), "the buttons follow the pane again, tab: {tab}");
    }
}
