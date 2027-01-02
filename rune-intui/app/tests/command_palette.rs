//! The command palette, over a window with a pane. See `docs/actions.md`.
use ruwel::ruwel::{AccessibilityValue, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::AllIconsKeys, theme::{AppTexts, PaletteTexts, Texts}, interaction::interactive, text_field::TextField};
use ruwel_app::{command_palette::{self, CommandPalette, HasCommandPalette}, toolbar::ActionToolbar};
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, palette::RecentActions, scope::{BindAction, Binding}};
use ruwel_test::{Find, TestWindow, Ui, text};
use rune::{AppSpec, Cx, El, Key, KeyEvent, Mods, TextEdit, col, el};

mod pixels;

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
             close: Binding,
             texts: AppTexts }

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
    let t = if cx.env().system_dark { Theme::dark() } else { Theme::light() }.with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let pane = match &s.text {
        Some(edit) => TextField::new("field").on_edit(|s: &mut App| s.text.as_mut().unwrap()).view(s, &t, edit).w(100.0),
        None => interactive::<App>(el().key("field").label("Pane").size(50.0, 20.0).focusable(true), "field", true),
    };
    let pane = bind_close(col().key("pane").aria_disabled(s.pane_disabled), s.close, "close the pane")
        .bind_action("copy", s.copy, |s: &mut App, _| s.log.push("copy in the pane"))
        .bind_action("paste", Binding::Enabled, |s: &mut App, _| s.log.push("paste in the pane"))
        .child(pane);
    let bar = s.bar.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| &s.bar, |s| &mut s.bar);
    let second = interactive::<App>(el().key("second").label("Second pane").size(20.0, 20.0).absolute(400.0, 460.0).focusable(true), "second", true);
    let window = s.actions.iter().filter(|a| a.id().starts_with("run.")).fold(col().w_full().h_full(), |el, a| el.bind_action(a.id(), Binding::Enabled, |_: &mut App, _| {}));
    bind_close(window, Binding::Enabled, "close the window")
        .child(bind_close(second, Binding::Enabled, "close the second pane"))
        .bind_action("find", Binding::Enabled, command_palette::open::<App>)
        .bind_action("copy", Binding::Enabled, |s: &mut App, _| s.log.push("copy in the window"))
        .child(bar.bar(vec![bar.button("find", AllIconsKeys::Actions::Find)]))
        .children(s.pane.then_some(pane))
        .child(TextField::new("note").on_edit(|s: &mut App| &mut s.note).view(s, &t, &s.note).w(80.0).absolute(0.0, 460.0))
        .child(interactive::<App>(el().key("other").label("Other").size(20.0, 20.0).absolute(300.0, 460.0).focusable(true), "other", true))
        .children(command_palette::view(s, cx, &t, &s.icons))
}

/// The app with the focus in the pane, and the palette open.
fn open(set: impl FnOnce(&mut App)) -> Ui<App> {
    let mut ui = closed(set);
    ui.update(|_, tx| tx.dispatch_action("find"));
    ui
}

fn app() -> App {
    let mut actions = Actions::new();
    for action in [
        Action::new("find", "Find Action…").with_shortcuts(&["mod+shift+a"]),
        Action::new("paste", "Paste").in_group("Edit"),
        Action::new("copy", "Copy").in_group("Edit").with_shortcuts(&["mod+c"]),
        Action::new("deploy", "Deploy"),
    ] { actions.register(action).unwrap(); }
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    App { ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(),
                        palette: CommandPalette::new("find", RecentActions::default()), actions, keymap, copy: Binding::Enabled, log: vec![], text: None,
                        pane: true, pane_disabled: false, note: TextEdit::new(""), bar: ActionToolbar::new("bar"), close: Binding::Enabled, texts: AppTexts::default() }
}

/// The app with the focus in the pane.
fn closed(set: impl FnOnce(&mut App)) -> Ui<App> {
    let mut app = app();
    set(&mut app);
    let mut ui = TestWindow::new(700.0, 500.0).open(app, view);
    ui.update(|_, tx| tx.focus("field", false));
    ui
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
fn listed(ui: &Ui<App>) -> Vec<String> {
    let mut rows: Vec<_> = ui.all("command_palette.row.*").into_iter().map(|e| (e.bounds[1], e.key["command_palette.row.".len()..].to_owned())).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, id)| id).collect()
}

#[test]
fn return_runs_the_found_action_in_the_pane_and_gives_the_focus_back() {
    for text in [false, true] {
        let mut ui = open(|s| s.text = text.then(|| TextEdit::new("one")));
        assert_eq!(listed(&ui), ["copy", "paste"], "all that can run, by title, without the palette's own");
        ui.type_text("pas");
        assert_eq!(listed(&ui), ["paste"]);
        ui.press("enter");
        assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref(), listed(&ui).len()), (&["paste in the pane"][..], Some("field"), 0), "text field: {text}");
        assert_eq!(ui.rt.state.palette.recent().to_string(), "paste\n");
        assert!(ui.rt.state.text.as_ref().is_none_or(|edit| edit.text == "one"), "the text went to the palette");
    }
}

#[test]
fn a_click_runs_the_action_in_the_pane() {
    let mut ui = open(|_| {});
    ui.click("command_palette.row.copy");
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref(), listed(&ui).len()), (&["copy in the pane"][..], Some("field"), 0));
}

#[test]
fn the_palette_acts_on_the_pane_also_when_a_toolbar_button_opens_it() {
    for keyboard in [false, true] {
        let mut ui = closed(|_| {});
        if keyboard {
            ui.press("shift+tab");
            assert_eq!(ui.focused().as_deref(), Some("bar.find"));
            ui.press("space");
        } else { ui.click("bar.find"); }
        assert_eq!(listed(&ui), ["copy", "paste"], "keyboard: {keyboard}");
        ui.press("enter");
        assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&["copy in the pane"][..], Some("field")), "keyboard: {keyboard}");
    }
}

#[test]
fn the_action_of_the_window_runs_when_no_pane_has_the_focus() {
    let mut ui = closed(|_| {});
    ui.update(|_, tx| tx.blur());
    ui.update(|_, tx| tx.dispatch_action("find"));
    assert_eq!(listed(&ui), ["copy"]);
    ui.press("enter");
    assert_eq!((ui.rt.state.log.as_slice(), ui.focused()), (&["copy in the window"][..], None));
}

#[test]
fn escape_and_a_press_outside_close_the_palette_and_run_nothing() {
    type Way = fn(&mut Ui<App>);
    let ways: [(Way, &str); 3] = [
        (|ui| ui.press("escape"), "field"), (|ui| ui.click((20.0, 300.0)), "field"), (|ui| ui.click("note"), "note"),
    ];
    for (i, (way, left)) in ways.into_iter().enumerate() {
        for text in [false, true] {
            let mut ui = open(|s| s.text = text.then(|| TextEdit::new("one")));
            way(&mut ui);
            assert_eq!((listed(&ui).len(), ui.focused().as_deref(), ui.rt.state.log.len()), (0, Some(left), 0), "way {i}, text field: {text}");
        }
    }
}

#[test]
fn an_action_that_cannot_run_is_listed_only_on_demand_and_does_nothing() {
    let mut ui = open(|_| {});
    ui.click("command_palette.disabled");
    assert_eq!(listed(&ui), ["copy", "deploy", "paste"]);
    assert!(ui.get("command_palette.row.deploy").is("disabled"));
    ui.click("command_palette.row.deploy");
    ui.click("command_palette.search");
    ui.type_text("dep");
    assert_eq!(listed(&ui), ["deploy"]);
    ui.press("enter");
    assert_eq!((listed(&ui).len(), ui.rt.state.log.len(), ui.rt.state.palette.recent().to_string().as_str()), (1, 0, ""), "the palette stays open");
}

/// The pane changes while the palette is open, as when work in the background ends.
#[test]
fn an_action_that_can_no_longer_run_in_the_pane_runs_nothing() {
    let changes: [fn(&mut App); 3] = [|s| s.copy = Binding::Blocking, |s| s.copy = Binding::Disabled, |s| s.pane = false];
    for (i, change) in changes.into_iter().enumerate() {
        let mut ui = open(|_| {});
        ui.update(move |s, _| change(s));
        ui.press("enter");
        assert_eq!((listed(&ui).len(), ui.rt.state.log.as_slice()), (0, &[][..]), "change {i}: not the window's Copy either");
    }
}

/// The bindings of Close come from one line of code, so they differ only in their place.
#[test]
fn an_action_runs_only_in_the_pane_of_the_palette_also_when_another_place_has_the_same_code() {
    type Change = fn(&mut App);
    let changes: [(Change, Option<&'static str>); 3] = [(|s| s.pane = false, None), (|s| s.pane = false, Some("second")), (|s| s.close = Binding::Disabled, None)];
    for (i, (change, then)) in changes.into_iter().enumerate() {
        let mut ui = open(|s| s.actions.register(Action::new("close", "Close")).unwrap());
        ui.type_text("close");
        assert_eq!(listed(&ui), ["close"]);
        ui.update(move |s, _| change(s));
        ui.rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        ui.rt.frame(1.0 / 60.0);
        // The app moves on to another pane as the palette closes.
        if let Some(key) = then { ui.update(move |_, tx| tx.focus(key, false)); }
        ui.settle();
        assert_eq!((listed(&ui).len(), ui.rt.state.log.as_slice()), (0, &[][..]), "change {i}: {:?}", ui.rt.state.log);
        if then.is_some() { assert_eq!(ui.focused().as_deref(), then); }
    }
}

/// Rune then runs the binding of the window, also when it comes from the pane's own line of code, as Close does.
#[test]
fn an_action_runs_nothing_when_the_pane_is_disabled_under_the_palette() {
    for (id, ran) in [("copy", "copy in the pane"), ("close", "close the pane")] {
        for disabled in [false, true] {
            let mut ui = open(|s| s.actions.register(Action::new("close", "Close")).unwrap());
            ui.type_text(id);
            ui.update(move |s, _| s.pane_disabled = disabled);
            ui.press("enter");
            assert_eq!(ui.rt.state.log, if disabled { vec![] } else { vec![ran] }, "{id}, disabled: {disabled}");
        }
    }
}

/// What a screen reader says while the focus stays in the field.
#[test]
fn the_arrows_move_the_row_that_a_screen_reader_says_also_past_the_rows_in_view() {
    let mut ui = open(|s| {
        for i in 0..100 { s.actions.register(Action::new(format!("go.{i:03}"), format!("Go to {i:03}"))).unwrap(); }
        s.palette = CommandPalette::new("find", RecentActions::default());
    });
    ui.click("command_palette.disabled");
    ui.click("command_palette.search");
    ui.type_text("go to");
    let active = |ui: &Ui<App>| {
        assert_eq!(ui.focused().as_deref(), Some("command_palette.search"));
        let tree = ruwel::shared_popup::accessibility(&ui.rt.state, command_palette::PALETTE).unwrap();
        let active = node(&tree, &|n| n["states"].as_array().is_some_and(|states| states.iter().any(|s| s == "focused"))).unwrap()["activeDescendant"].as_str()?;
        let (row, view) = (node(&tree, &|n| n["key"] == active)?, node(&tree, &|n| n["key"] == "command_palette.view")?);
        let span = |n: &serde_json::Value| { let at = |i: usize| n["bounds"][i].as_f64().unwrap(); (at(1), at(1) + at(3)) };
        assert!(span(row).0 >= span(view).0 - 0.5 && span(row).1 <= span(view).1 + 0.5, "{active} is out of view: {:?} in {:?}", span(row), span(view));
        Some(active.to_owned())
    };
    let row = |i: usize| Some(format!("command_palette.row.go.{i:03}"));
    assert_eq!(active(&ui), row(0));
    ui.press("up");
    assert_eq!(active(&ui), row(0), "at the top");
    for _ in 0..3 { ui.press("pagedown"); }
    ui.press("down");
    assert_eq!(active(&ui), row(34));
    for _ in 0..9 { ui.press("pagedown"); }
    assert_eq!(active(&ui), row(99), "at the end");
    ui.press("pageup");
    assert_eq!(active(&ui), row(88));
    ui.type_text(" 07");
    assert_eq!(active(&ui), row(70), "the first row again, for a new text");
    ui.type_text("x");
    assert_eq!(active(&ui), None, "nothing found");

    // Many of these can run, so the list is long with and without the disabled actions.
    let mut ui = open(|s| for i in 0..30 { s.actions.register(Action::new(format!("run.{i:03}"), format!("Run {i:03}"))).unwrap(); });
    ui.type_text("run");
    for disabled in ["shown", "hidden"] {
        for _ in 0..2 { ui.press("pagedown"); }
        assert_eq!(active(&ui).as_deref(), Some("command_palette.row.run.022"));
        ui.click("command_palette.disabled");
        ui.click("command_palette.search");
        assert_eq!(active(&ui).as_deref(), Some("command_palette.row.run.000"), "disabled actions {disabled}");
    }
}

/// Copy in the pane needs the text that is selected there.
#[test]
fn a_text_field_keeps_its_selection_under_the_palette_unless_something_else_takes_the_focus() {
    let selected = |ui: &Ui<App>| ui.rt.state.text.as_ref().unwrap().range();
    for (pressed, left) in [(None, (4, 7)), (Some("note"), (7, 7)), (Some("other"), (7, 7))] {
        let mut ui = closed(|s| s.text = Some(TextEdit::new("one two")));
        ui.update(|s, _| { let edit = s.text.as_mut().unwrap(); (edit.anchor, edit.focus) = (4, 7) });
        ui.update(|_, tx| tx.dispatch_action("find"));
        assert_eq!(selected(&ui), (4, 7));
        match pressed { Some(key) => ui.click(key), None => ui.press("enter") }
        assert_eq!((selected(&ui), ui.focused().as_deref()), (left, Some(pressed.unwrap_or("field"))), "pressed: {pressed:?}");
    }
}

#[test]
fn tab_stays_in_the_palette() {
    let mut ui = open(|_| {});
    let mut seen = vec![];
    for _ in 0..4 {
        seen.push(ui.focused().unwrap());
        ui.press("tab");
    }
    assert_eq!(seen, ["command_palette.search", "command_palette.disabled", "command_palette.search", "command_palette.disabled"]);
    ui.press("shift+tab");
    assert_eq!(ui.focused().as_deref(), Some("command_palette.disabled"), "back from the field");
}

/// The rows look as Ruwel's lists do, with the group and the shortcut in the colour of secondary text. Jewel has no palette.
#[test]
fn the_palette_is_centred_and_shows_twelve_rows_of_a_list() {
    let mut ui = open(|s| s.palette = CommandPalette::new("find", RecentActions::read("copy\npaste\n")));
    let t = Theme::light();
    let [x, y, w, _] = ui.get("command_palette").bounds;
    assert_eq!((x, y.round(), w), (110.0, 62.0, 480.0), "in a window of 700 x 500");
    let row_height = t.global_metrics.row_height;
    assert_eq!((ui.get("command_palette.view").bounds[3], ui.get("command_palette.row.copy").bounds[3]), (12.0 * row_height, row_height));
    let color = |ui: &Ui<App>, shown: Find| ui.get(shown).info.text_color;
    let in_row = |shown: &str| text(shown).inside("command_palette.row.copy");
    assert_eq!((color(&ui, in_row("Copy")), color(&ui, in_row("Edit")), color(&ui, in_row("⌘C"))), (Some(t.content_color), Some(t.global_colors.text.info), Some(t.global_colors.text.info)));
    ui.click("command_palette.search");
    ui.type_text("zzz");
    assert_eq!(color(&ui, text("No actions found")), Some(t.global_colors.text.info));
}

#[test]
fn the_app_translates_the_palette() {
    let palette = PaletteTexts {
        search: "Cerca un'azione".into(), placeholder: "Scrivi il nome di un'azione".into(), actions: "Azioni".into(), no_actions: "Nessuna azione trovata".into(),
        with_disabled: "Includi le azioni disabilitate".into(),
    };
    let mut ui = open(|s| s.texts.command_palette = palette);
    let named = |ui: &Ui<App>, name: &str| ui.tree().contains(&format!("{name:?}"));
    assert!(named(&ui, "Cerca un'azione") && named(&ui, "Azioni"));
    ui.get(text("Scrivi il nome di un'azione"));
    ui.get(text("Includi le azioni disabilitate"));
    ui.type_text("zzz");
    ui.get(text("Nessuna azione trovata"));
}

/// The tree, with the rows that are in view: how many more there are is Rune's choice.
fn shown(ui: &Ui<App>) -> String {
    let Some(view) = ui.has("command_palette.view").then(|| ui.get("command_palette.view").bounds) else { return ui.tree() };
    let in_view = |line: &&str| line.split("key=\"").nth(1).and_then(|key| key.split('"').next()).filter(|key| key.starts_with("command_palette.row."))
        .is_none_or(|key| { let row = ui.get(key).bounds; row[1] < view[1] + view[3] && row[1] + row[3] > view[1] });
    ui.tree().lines().filter(in_view).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_palette_works_the_same_with_runes_own_popup_host() {
    let steps = |connect: bool| {
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (700.0, 500.0), app, view));
        let mut ui = TestWindow::new(700.0, 500.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
        // More actions than the list shows.
        ui.update(|s, tx| {
            for i in 0..30 { s.actions.register(Action::new(format!("run.{i}"), format!("Run number {i}"))).unwrap(); }
            tx.focus("field", false)
        });
        ui.update(|_, tx| tx.dispatch_action("find"));
        assert_eq!(ruwel::shared_popup::id(&ui.rt.state, command_palette::PALETTE).is_some(), connect, "Rune's host shows it");
        let mut seen = vec![(shown(&ui), ui.get(command_palette::PALETTE).bounds)];
        let mut see = |ui: &Ui<App>| seen.push((shown(ui), [ui.rt.state.scrolls.offset("command_palette.view"), 0.0, 0.0, 0.0]));
        for _ in 0..3 { ui.press("pagedown"); }
        see(&ui);
        // Tab goes round in the palette.
        for keys in ["tab", "space", "tab", "shift+tab", "shift+tab"] { ui.press(keys); see(&ui); }
        ui.type_text("past");
        see(&ui);
        ui.click("command_palette.search");
        ui.press("enter");
        see(&ui);
        let after_enter = (std::mem::take(&mut ui.rt.state.log), ui.focused());
        ui.update(|_, tx| tx.dispatch_action("find"));
        ui.type_text("copy");
        ui.click("command_palette.row.copy");
        let after_click = (std::mem::take(&mut ui.rt.state.log), ui.focused());
        ui.update(|_, tx| tx.dispatch_action("find"));
        ui.press("escape");
        let after_escape = (ui.has(command_palette::PALETTE), ui.focused());
        ui.update(|_, tx| tx.dispatch_action("find"));
        ui.click("other");
        (seen, after_enter, after_click, after_escape, ui.has(command_palette::PALETTE), ui.focused())
    };
    // The thread stays connected after the second one.
    let (patched, shared) = (steps(false), steps(true));
    for (i, (shared, patched)) in shared.0.iter().zip(&patched.0).enumerate() { assert_eq!(shared, patched, "step {i}"); }
    assert_eq!((&shared.1, &shared.2, &shared.3, shared.4, &shared.5), (&patched.1, &patched.2, &patched.3, patched.4, &patched.5));
    assert_eq!((&shared.1, &shared.2), (&(vec!["paste in the pane"], Some("field".to_owned())), &(vec!["copy in the pane"], Some("field".to_owned()))));
}

/// A picked action runs in the pane, or in the window when nothing had the focus. Nothing else may run in its place.
#[test]
fn a_picked_action_runs_or_not_the_same_with_runes_own_popup_host() {
    type Change = fn(&mut App);
    let cases: [(&str, bool, Change, &[&str]); 6] = [
        ("the pane", true, |_| {}, &["copy in the pane"]),
        ("nothing had the focus", false, |_| {}, &["copy in the window"]),
        ("nothing had the focus, and the pane goes", false, |s| s.pane = false, &["copy in the window"]),
        ("the pane is gone", true, |s| s.pane = false, &[]),
        ("the pane is disabled", true, |s| s.pane_disabled = true, &[]),
        ("the pane can't run it now", true, |s| s.copy = Binding::Disabled, &[]),
    ];
    // The thread stays connected after the second one.
    for connect in [false, true] {
        for (case, in_pane, change, ran) in &cases {
            let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (700.0, 500.0), app, view));
            let mut ui = TestWindow::new(700.0, 500.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
            if *in_pane { ui.update(|_, tx| tx.focus("field", false)); }
            ui.update(|_, tx| tx.dispatch_action("find"));
            ui.update(|s, _| change(s));
            ui.press("enter");
            assert_eq!((ui.rt.state.log.as_slice(), ui.has(command_palette::PALETTE)), (*ran, false), "{case}, Rune's host: {connect}");
        }
    }
}

#[test]
fn the_palette_is_drawn_the_same_with_runes_own_popup_host() {
    pixels::same((700.0, 500.0), || ruwel::fonts::app_with_patches(AppSpec::new("Test", (700.0, 500.0), app, view)), &[(command_palette::PALETTE, |ui| {
        ui.update(|_, tx| tx.focus("field", false));
        ui.update(|_, tx| tx.dispatch_action("find"));
        // Rows that can't run, a selected one, and the letters that match.
        ui.click("command_palette.disabled");
        ui.click("command_palette.search");
        ui.type_text("p");
    })]);
}
