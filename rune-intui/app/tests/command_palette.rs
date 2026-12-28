//! The command palette, over a window with a pane. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, fonts, icons::AllIconsKeys, interaction::interactive, text_field::TextField};
use ruwel_app::{command_palette::{self, CommandPalette, HasCommandPalette}, toolbar::ActionToolbar};
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, palette::RecentActions, scope::{BindAction, Binding}};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, col, el};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, palette: CommandPalette, actions: Actions, keymap: Keymap, copy: Binding, log: Vec<&'static str>,
             /// The pane is this text field.
             text: Option<TextEdit>,
             /// The pane is there.
             pane: bool,
             pane_disabled: bool,
             /// A text field in the corner, beside the palette.
             note: TextEdit,
             bar: ActionToolbar,
             /// The pane's binding of Close.
             close: Binding }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasCommandPalette for App {
    fn command_palette(&self) -> &CommandPalette { &self.palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.palette }
    fn actions(&self) -> &Actions { &self.actions }
    fn keymap(&self) -> &Keymap { &self.keymap }
}

/// As an app with several panes of a kind does: one function makes the bindings of them all.
fn bind_close(el: El, binding: Binding, place: &'static str) -> El { el.bind_action("close", binding, move |s: &mut App, _| s.log.push(place)) }

/// The window has a Copy of its own, and so has the pane, with Paste that only the pane has.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let pane = match &s.text {
        Some(edit) => TextField::new("field").on_edit(|s: &mut App| s.text.as_mut().unwrap()).view(&t, edit).w(100.0),
        None => interactive::<App>(el().key("field").size(50.0, 20.0).focusable(true), "field", true),
    };
    let pane = bind_close(col().key("pane").aria_disabled(s.pane_disabled), s.close, "close the pane")
        .bind_action("copy", s.copy, |s: &mut App, _| s.log.push("copy in the pane"))
        .bind_action("paste", Binding::Enabled, |s: &mut App, _| s.log.push("paste in the pane"))
        .child(pane);
    let bar = s.bar.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| &s.bar, |s| &mut s.bar);
    let second = interactive::<App>(el().key("second").size(20.0, 20.0).absolute(400.0, 460.0).focusable(true), "second", true);
    let window = s.actions.iter().filter(|a| a.id().starts_with("run.")).fold(col().w_full().h_full(), |el, a| el.bind_action(a.id(), Binding::Enabled, |_: &mut App, _| {}));
    bind_close(window, Binding::Enabled, "close the window")
        .child(bind_close(second, Binding::Enabled, "close the second pane"))
        .bind_action("find", Binding::Enabled, command_palette::open::<App>)
        .bind_action("copy", Binding::Enabled, |s: &mut App, _| s.log.push("copy in the window"))
        .child(bar.bar(vec![bar.button("find", AllIconsKeys::Actions::Find)]))
        .children(s.pane.then_some(pane))
        .child(TextField::new("note").on_edit(|s: &mut App| &mut s.note).view(&t, &s.note).w(80.0).absolute(0.0, 460.0))
        .child(interactive::<App>(el().key("other").size(20.0, 20.0).absolute(300.0, 460.0).focusable(true), "other", true))
        .children(command_palette::view(s, cx, &t, &s.icons))
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }

/// The app with the focus in the pane, and the palette open.
fn open(set: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut rt = closed(set);
    rt.update(|_, tx| tx.dispatch_action("find"));
    settle(&mut rt);
    rt
}

/// The app with the focus in the pane.
fn closed(set: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut actions = Actions::new();
    for action in [
        Action::new("find", "Find Action…").with_shortcuts(&["mod+shift+a"]),
        Action::new("paste", "Paste").in_group("Edit"),
        Action::new("copy", "Copy").in_group("Edit").with_shortcuts(&["mod+c"]),
        Action::new("deploy", "Deploy"),
    ] { actions.register(action).unwrap(); }
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    let mut app = App { ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                        palette: CommandPalette::new("find", RecentActions::default()), actions, keymap, copy: Binding::Enabled, log: vec![], text: None,
                        pane: true, pane_disabled: false, note: TextEdit::new(""), bar: ActionToolbar::new("bar"), close: Binding::Enabled };
    set(&mut app);
    let mut rt = fonts::runtime(app, view, (700.0, 500.0), Env::new(false, 2.0));
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    rt
}

fn press(rt: &mut Runtime<App>, key: Key) { press_with(rt, key, Mods::default()) }

fn press_with(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    settle(rt);
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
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

fn type_text(rt: &mut Runtime<App>, text: &str) { for c in text.chars() { press(rt, Key::Text(c.to_string())); } }

/// The key of the element with the focus. A text field's own is around the one that has it.
fn focus(rt: &Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.path.split('/').rev().find(|part| !part.starts_with('#')).map(str::to_owned))
}

/// The first node of the accessibility tree that `is` picks.
fn node<'a>(tree: &'a serde_json::Value, is: &dyn Fn(&serde_json::Value) -> bool) -> Option<&'a serde_json::Value> {
    if is(tree) { return Some(tree) }
    match tree {
        serde_json::Value::Array(list) => list.iter().find_map(|n| node(n, is)),
        serde_json::Value::Object(fields) => fields.values().find_map(|n| node(n, is)),
        _ => None,
    }
}

/// The ids of the actions listed, from the top.
fn listed(rt: &Runtime<App>) -> Vec<String> {
    let mut rows: Vec<_> = rt.elements().into_iter().filter_map(|e| Some((e.rect[1], e.key?.strip_prefix("command_palette.row.")?.to_owned()))).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, id)| id).collect()
}

#[test]
fn return_runs_the_found_action_in_the_pane_and_gives_the_focus_back() {
    for text in [false, true] {
        let mut rt = open(|s| s.text = text.then(|| TextEdit::new("one")));
        assert_eq!(listed(&rt), ["copy", "paste"], "all that can run, by title, without the palette's own");
        type_text(&mut rt, "pas");
        assert_eq!(listed(&rt), ["paste"]);
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref(), listed(&rt).len()), (&["paste in the pane"][..], Some("field"), 0), "text field: {text}");
        assert_eq!(rt.state.palette.recent().to_string(), "paste\n");
        assert!(rt.state.text.as_ref().is_none_or(|edit| edit.text == "one"), "the text went to the palette");
    }
}

#[test]
fn a_click_runs_the_action_in_the_pane() {
    let mut rt = open(|_| {});
    click(&mut rt, "command_palette.row.copy");
    assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref(), listed(&rt).len()), (&["copy in the pane"][..], Some("field"), 0));
}

#[test]
fn the_palette_acts_on_the_pane_also_when_a_toolbar_button_opens_it() {
    for keyboard in [false, true] {
        let mut rt = closed(|_| {});
        if keyboard {
            press_with(&mut rt, Key::Tab, Mods { shift: true, ..Mods::default() });
            assert_eq!(focus(&rt).as_deref(), Some("bar.find"));
            press(&mut rt, Key::Text(" ".into()));
        } else { click(&mut rt, "bar.find"); }
        assert_eq!(listed(&rt), ["copy", "paste"], "keyboard: {keyboard}");
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.log.as_slice(), focus(&rt).as_deref()), (&["copy in the pane"][..], Some("field")), "keyboard: {keyboard}");
    }
}

#[test]
fn the_action_of_the_window_runs_when_no_pane_has_the_focus() {
    let mut rt = closed(|_| {});
    rt.update(|_, tx| tx.blur());
    settle(&mut rt);
    rt.update(|_, tx| tx.dispatch_action("find"));
    settle(&mut rt);
    assert_eq!(listed(&rt), ["copy"]);
    press(&mut rt, Key::Enter);
    assert_eq!((rt.state.log.as_slice(), focus(&rt)), (&["copy in the window"][..], None));
}

#[test]
fn escape_and_a_press_outside_close_the_palette_and_run_nothing() {
    type Way = fn(&mut Runtime<App>);
    let ways: [(Way, &str); 3] = [
        (|rt| press(rt, Key::Escape), "field"), (|rt| click_at(rt, 20.0, 300.0), "field"), (|rt| click(rt, "note"), "note"),
    ];
    for (i, (way, left)) in ways.into_iter().enumerate() {
        for text in [false, true] {
            let mut rt = open(|s| s.text = text.then(|| TextEdit::new("one")));
            way(&mut rt);
            assert_eq!((listed(&rt).len(), focus(&rt).as_deref(), rt.state.log.len()), (0, Some(left), 0), "way {i}, text field: {text}");
        }
    }
}

#[test]
fn an_action_that_cannot_run_is_listed_only_on_demand_and_does_nothing() {
    let mut rt = open(|_| {});
    click(&mut rt, "command_palette.disabled");
    assert_eq!(listed(&rt), ["copy", "deploy", "paste"]);
    let deploy = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("command_palette.row.deploy")).unwrap().disabled;
    assert!(deploy(&rt));
    click(&mut rt, "command_palette.row.deploy");
    click(&mut rt, "command_palette.search");
    type_text(&mut rt, "dep");
    assert_eq!(listed(&rt), ["deploy"]);
    press(&mut rt, Key::Enter);
    assert_eq!((listed(&rt).len(), rt.state.log.len(), rt.state.palette.recent().to_string().as_str()), (1, 0, ""), "the palette stays open");
}

/// The pane changes while the palette is open, as when work in the background ends.
#[test]
fn an_action_that_can_no_longer_run_in_the_pane_runs_nothing() {
    let changes: [fn(&mut App); 3] = [|s| s.copy = Binding::Blocking, |s| s.copy = Binding::Disabled, |s| s.pane = false];
    for (i, change) in changes.into_iter().enumerate() {
        let mut rt = open(|_| {});
        rt.update(move |s, _| change(s));
        settle(&mut rt);
        press(&mut rt, Key::Enter);
        assert_eq!((listed(&rt).len(), rt.state.log.as_slice()), (0, &[][..]), "change {i}: not the window's Copy either");
    }
}

/// The bindings of Close come from one line of code, so they differ only in their place.
#[test]
fn an_action_runs_only_in_the_pane_of_the_palette_also_when_another_place_has_the_same_code() {
    type Change = fn(&mut App);
    let changes: [(Change, Option<&'static str>); 3] = [(|s| s.pane = false, None), (|s| s.pane = false, Some("second")), (|s| s.close = Binding::Disabled, None)];
    for (i, (change, then)) in changes.into_iter().enumerate() {
        let mut rt = open(|s| s.actions.register(Action::new("close", "Close")).unwrap());
        type_text(&mut rt, "close");
        assert_eq!(listed(&rt), ["close"]);
        rt.update(move |s, _| change(s));
        settle(&mut rt);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        // The app moves on to another pane as the palette closes.
        if let Some(key) = then { rt.update(move |_, tx| tx.focus(key, false)); }
        settle(&mut rt);
        assert_eq!((listed(&rt).len(), rt.state.log.as_slice()), (0, &[][..]), "change {i}: {:?}", rt.state.log);
        if then.is_some() { assert_eq!(focus(&rt).as_deref(), then); }
    }
}

/// Rune then runs the binding of the window, also when it comes from the pane's own line of code, as Close does.
#[test]
fn an_action_runs_nothing_when_the_pane_is_disabled_under_the_palette() {
    for (id, ran) in [("copy", "copy in the pane"), ("close", "close the pane")] {
        for disabled in [false, true] {
            let mut rt = open(|s| s.actions.register(Action::new("close", "Close")).unwrap());
            type_text(&mut rt, id);
            rt.update(move |s, _| s.pane_disabled = disabled);
            settle(&mut rt);
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.log, if disabled { vec![] } else { vec![ran] }, "{id}, disabled: {disabled}");
        }
    }
}

/// What a screen reader says while the focus stays in the field.
#[test]
fn the_arrows_move_the_row_that_a_screen_reader_says_also_past_the_rows_in_view() {
    let mut rt = open(|s| {
        for i in 0..100 { s.actions.register(Action::new(format!("go.{i:03}"), format!("Go to {i:03}"))).unwrap(); }
        s.palette = CommandPalette::new("find", RecentActions::default());
    });
    click(&mut rt, "command_palette.disabled");
    click(&mut rt, "command_palette.search");
    type_text(&mut rt, "go to");
    let active = |rt: &Runtime<App>| {
        assert_eq!(focus(rt).as_deref(), Some("command_palette.search"));
        let tree = serde_json::from_str(&rt.accessibility_json().to_string()).unwrap();
        let active = node(&tree, &|n| n["states"].as_array().is_some_and(|states| states.iter().any(|s| s == "focused"))).unwrap()["activeDescendant"].as_str()?;
        let (row, view) = (node(&tree, &|n| n["key"] == active)?, node(&tree, &|n| n["key"] == "command_palette.view")?);
        let span = |n: &serde_json::Value| { let at = |i: usize| n["bounds"][i].as_f64().unwrap(); (at(1), at(1) + at(3)) };
        assert!(span(row).0 >= span(view).0 - 0.5 && span(row).1 <= span(view).1 + 0.5, "{active} is out of view: {:?} in {:?}", span(row), span(view));
        Some(active.to_owned())
    };
    let row = |i: usize| Some(format!("command_palette.row.go.{i:03}"));
    assert_eq!(active(&rt), row(0));
    press(&mut rt, Key::Up);
    assert_eq!(active(&rt), row(0), "at the top");
    for _ in 0..3 { press(&mut rt, Key::PageDown); }
    press(&mut rt, Key::Down);
    assert_eq!(active(&rt), row(34));
    for _ in 0..9 { press(&mut rt, Key::PageDown); }
    assert_eq!(active(&rt), row(99), "at the end");
    press(&mut rt, Key::PageUp);
    assert_eq!(active(&rt), row(88));
    type_text(&mut rt, " 07");
    assert_eq!(active(&rt), row(70), "the first row again, for a new text");
    type_text(&mut rt, "x");
    assert_eq!(active(&rt), None, "nothing found");

    // Many of these can run, so the list is long with and without the disabled actions.
    let mut rt = open(|s| for i in 0..30 { s.actions.register(Action::new(format!("run.{i:03}"), format!("Run {i:03}"))).unwrap(); });
    type_text(&mut rt, "run");
    for disabled in ["shown", "hidden"] {
        for _ in 0..2 { press(&mut rt, Key::PageDown); }
        assert_eq!(active(&rt).as_deref(), Some("command_palette.row.run.022"));
        click(&mut rt, "command_palette.disabled");
        click(&mut rt, "command_palette.search");
        assert_eq!(active(&rt).as_deref(), Some("command_palette.row.run.000"), "disabled actions {disabled}");
    }
}

/// Copy in the pane needs the text that is selected there.
#[test]
fn a_text_field_keeps_its_selection_under_the_palette_unless_something_else_takes_the_focus() {
    let selected = |rt: &Runtime<App>| rt.state.text.as_ref().unwrap().range();
    for (pressed, left) in [(None, (4, 7)), (Some("note"), (7, 7)), (Some("other"), (7, 7))] {
        let mut rt = closed(|s| s.text = Some(TextEdit::new("one two")));
        rt.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        settle(&mut rt);
        rt.update(|_, tx| tx.dispatch_action("find"));
        settle(&mut rt);
        assert_eq!(selected(&rt), (4, 7));
        match pressed { Some(key) => click(&mut rt, key), None => press(&mut rt, Key::Enter) }
        assert_eq!((selected(&rt), focus(&rt).as_deref()), (left, Some(pressed.unwrap_or("field"))), "pressed: {pressed:?}");
    }
}

#[test]
fn tab_stays_in_the_palette() {
    let mut rt = open(|_| {});
    let mut seen = vec![];
    for _ in 0..4 {
        seen.push(focus(&rt).unwrap());
        press(&mut rt, Key::Tab);
    }
    assert_eq!(seen, ["command_palette.search", "command_palette.disabled", "command_palette.search", "command_palette.disabled"]);
    press_with(&mut rt, Key::Tab, Mods { shift: true, ..Mods::default() });
    assert_eq!(focus(&rt).as_deref(), Some("command_palette.disabled"), "back from the field");
}

/// The rows look as Ruwel's lists do, with the group and the shortcut in the colour of secondary text. Jewel has no palette.
#[test]
fn the_palette_is_centred_and_shows_twelve_rows_of_a_list() {
    let mut rt = open(|s| s.palette = CommandPalette::new("find", RecentActions::read("copy\npaste\n")));
    let t = Theme::light();
    let rect = |rt: &Runtime<App>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
    let [x, y, w, _] = rect(&rt, "command_palette");
    assert_eq!((x, y.round(), w), (110.0, 62.0, 480.0), "in a window of 700 x 500");
    let row_height = t.global_metrics.row_height;
    assert_eq!((rect(&rt, "command_palette.view")[3], rect(&rt, "command_palette.row.copy")[3]), (12.0 * row_height, row_height));
    let color = |rt: &Runtime<App>, text: &str| rt.elements().into_iter().find(|e| e.text.as_deref() == Some(text)).unwrap_or_else(|| panic!("no {text}")).text_color;
    assert_eq!((color(&rt, "Copy"), color(&rt, "Edit"), color(&rt, "⌘C")), (Some(t.content_color), Some(t.global_colors.text.info), Some(t.global_colors.text.info)));
    click(&mut rt, "command_palette.search");
    type_text(&mut rt, "zzz");
    assert_eq!(color(&rt, "No actions found"), Some(t.global_colors.text.info));
}
