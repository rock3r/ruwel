//! Buttons for actions in a toolbar, with a pane beside it. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, Icons, Ix, Theme, fonts, icons::AllIconsKeys, interaction::interactive, text_field::TextField};
use ruwel_app::toolbar::ActionToolbar;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, scope::{BindAction, Binding}};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, col, el};

struct App { ix: Ix, bar: ActionToolbar, actions: Actions, keymap: Keymap, icons: Icons, copy: Binding, pane: bool, pane_enabled: bool, wrap: bool, log: Vec<&'static str>,
             /// The toolbar has a search field after its buttons.
             search: Option<TextEdit>,
             /// The pane is this text field.
             text: Option<TextEdit>, copied: String,
             /// Another toolbar, between the first one and the pane.
             second: Option<ActionToolbar> }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The window has a Copy of its own, and so has the pane, with Wrap that only the pane has.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let b = s.bar.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| &mut s.bar);
    let mut content = vec![b.button("copy", AllIconsKeys::Actions::Copy), b.toggle("wrap", AllIconsKeys::Actions::Copy, s.wrap)];
    if let Some(edit) = &s.search { content.push(TextField::new("search").on_edit(|s: &mut App| s.search.as_mut().unwrap()).view(&t, edit).w(80.0)); }
    let bar = b.bar(content);
    let mut root = col().w_full().h_full().bind_action("copy", Binding::Enabled, |s: &mut App, _| s.log.push("window")).child(bar);
    if let Some(second) = &s.second {
        let b = second.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| s.second.as_mut().unwrap());
        root = root.child(b.bar(vec![b.button("wrap", AllIconsKeys::Actions::Copy)]));
    }
    if let Some(edit) = &s.text {
        root = root.child(col().bind_action("copy", s.copy, |s: &mut App, _| {
            let edit = s.text.as_ref().unwrap();
            let (from, to) = edit.range();
            s.copied = edit.text[from..to].to_owned();
        }).child(TextField::new("field").on_edit(|s: &mut App| s.text.as_mut().unwrap()).view(&t, edit).w(100.0)));
    } else if s.pane {
        let field = el().key("field").size(50.0, 20.0).focusable(s.pane_enabled).disabled(!s.pane_enabled);
        root = root.child(col().key("pane")
            .bind_action("copy", s.copy, |s: &mut App, _| s.log.push("pane"))
            .bind_action("wrap", Binding::Enabled, |s: &mut App, _| s.wrap = !s.wrap)
            .child(interactive::<App>(field, "field", s.pane_enabled)));
    }
    root.children(b.tooltip())
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }

/// The app with the focus in the pane.
fn open() -> Runtime<App> { open_with(|_| {}) }

fn open_with(set: fn(&mut App)) -> Runtime<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("copy", "Copy").with_shortcuts(&["f7"])).unwrap();
    actions.register(Action::new("wrap", "Wrap Lines")).unwrap();
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    let mut app = App { ix: Ix::default(), bar: ActionToolbar::new("bar"), actions, keymap, icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                    copy: Binding::Enabled, pane: true, pane_enabled: true, wrap: false, log: vec![],
                    search: None, text: None, copied: String::new(), second: None };
    set(&mut app);
    let mut rt = fonts::runtime(app, view, (300.0, 200.0), Env::new(false, 2.0));
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    rt
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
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
