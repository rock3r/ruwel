//! Which keys Ruwel's text fields keep from the keymap, against the table in `docs/actions.md`.
use rune::{Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, TextEdit, clipboard, col};
use ruwel::text_field::{TextArea, TextField};
use ruwel::{HasIx, HasScrolls, Ix, ScrollKeys, Scrolls, Theme, UiKey};
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{Keys, UseKeys};
use ruwel_app_core::scope::{BindAction, Binding};

const SYSTEMS: [(Os, KeyPlatform); 3] = [(Os::MacOs, KeyPlatform::Mac), (Os::Windows, KeyPlatform::Windows), (Os::Linux, KeyPlatform::Linux)];
const NAMED: [(&str, Key); 15] = [
    ("left", Key::Left), ("right", Key::Right), ("up", Key::Up), ("down", Key::Down), ("home", Key::Home), ("end", Key::End),
    ("backspace", Key::Backspace), ("delete", Key::Delete), ("enter", Key::Enter), ("tab", Key::Tab), ("insert", Key::Insert),
    ("escape", Key::Escape), ("pageup", Key::PageUp), ("pagedown", Key::PageDown), ("f5", Key::Function(5)),
];
const MODIFIERS: [&str; 4] = ["ctrl", "alt", "shift", "super"];

struct App { ix: Ix, scrolls: Scrolls, edit: TextEdit, area: bool, read_only: bool, keys: Option<Keys>, binding: Binding, ran: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    const AREA: ScrollKeys = ScrollKeys { container: UiKey::lit("area"), content: UiKey::lit("content"), scrollbar: UiKey::lit("bar") };
    let t = Theme::light();
    let field = if s.area {
        TextArea::new(AREA).read_only(s.read_only).on_edit(|s: &mut App| &mut s.edit).view(s, cx, &t, &s.edit).w(200.0).h(90.0)
    } else {
        TextField::new("field").read_only(s.read_only).on_edit(|s: &mut App| &mut s.edit).view(s, &t, &s.edit).w(200.0)
    };
    let root = col().size(300.0, 200.0).bind_action("run", s.binding, |s: &mut App, _| s.ran = true).child(field);
    match &s.keys { Some(keys) => root.use_keys::<App>(keys), None => root }
}

fn open(platform: KeyPlatform, area: bool, read_only: bool, keys: Option<Keys>, binding: Binding) -> (Runtime<App>, clipboard::MemoryClipboard) {
    let edit = TextEdit::new("");
    let rune = keys.as_ref().map(Keys::rune);
    let app = App { ix: Ix::default(), scrolls: Scrolls::default(), edit, area, read_only, keys, binding, ran: false };
    let mut rt = ruwel::fonts::runtime(app, view, (300.0, 200.0), Env::new(false, 1.0));
    rt.set_key_platform(platform);
    if let Some(keymap) = rune { rt.set_keymap(keymap); }
    let clipboard = clipboard::memory();
    rt.use_clipboard(&clipboard);
    rt.frame(0.0);
    focus(&mut rt);
    (rt, clipboard)
}

/// A key such as Tab or Escape can have taken the focus away.
fn focus(rt: &mut Runtime<App>) {
    let field = if rt.state.area { "area" } else { "field" };
    rt.update(|_, tx| tx.focus(field, false));
    rt.frame(0.001);
    assert!(rt.state.edit.focused);
}

/// Every key with every set of modifiers, as `ctrl+shift+a`.
fn presses() -> Vec<(Vec<&'static str>, String)> {
    let keys = || NAMED.iter().map(|(name, _)| name.to_string()).chain(('a'..='z').chain(['1', '/']).map(String::from)).chain(["space".into()]);
    (0..16).flat_map(|bits| {
        let held: Vec<_> = (0..4).filter(|i| bits & (1 << i) != 0).map(|i| MODIFIERS[i]).collect();
        keys().map(move |key| (held.clone(), key))
    }).collect()
}

/// The event that Rune's shell sends: a character with the primary modifier is a command, but with Ctrl+Alt except
/// on macOS it is a text if the layout has one there, as with AltGr.
fn event(platform: KeyPlatform, held: &[&str], key: &str) -> KeyEvent {
    let on = |m| held.contains(&m);
    // `cmd` repeats the primary modifier of the system that the test runs on.
    let cmd = on(if cfg!(target_os = "macos") { "super" } else { "ctrl" });
    let mods = Mods { ctrl: on("ctrl"), alt: on("alt"), shift: on("shift"), logo: on("super"), cmd };
    let mac = platform == KeyPlatform::Mac;
    let command = if mac { on("super") } else { on("ctrl") && !on("alt") };
    let key = match NAMED.iter().find(|(name, _)| *name == key) {
        Some((_, key)) => key.clone(),
        None if key == "space" => Key::Text(" ".into()),
        None if command => Key::Command(key.chars().next().unwrap()),
        None => Key::Text(key.into()),
    };
    KeyEvent { key, mods }
}

struct Row { keys: Vec<String>, field: String, systems: [Vec<Vec<String>>; 3] }

/// The table of the guide: the names between backticks, and `alone` for no modifier.
fn table() -> Vec<Row> {
    let guide = include_str!("../../../docs/actions.md");
    let start = guide.find("| Keys | Field | macOS | Windows | Linux |").expect("the table");
    let rows: Vec<_> = guide[start..].lines().skip(2).take_while(|line| line.starts_with('|')).map(|line| {
        let cells: Vec<_> = line.trim_matches('|').split('|').map(|cell| cell.trim().to_owned()).collect();
        let system = |i: usize| cells[i].split(", ").filter(|c| !c.is_empty()).map(|c| {
            let primary = if i == 2 { "super" } else { "ctrl" };
            let mut held: Vec<_> = c.trim_matches('`').split('+').filter(|m| *m != "alone").map(|m| if m == "mod" { primary } else { m }.to_owned()).collect();
            held.sort();
            held
        }).collect();
        Row { keys: cells[0].split(' ').map(|k| k.trim_matches('`').to_owned()).collect(), field: cells[1].clone(), systems: [system(2), system(3), system(4)] }
    }).collect();
    assert_eq!(rows.len(), 15, "the rows that the test read");
    rows
}

fn keeps(table: &[Row], system: usize, area: bool, read_only: bool, held: &[&str], key: &str) -> bool {
    let mut held: Vec<_> = held.iter().map(|m| m.to_string()).collect();
    held.sort();
    table.iter().enumerate().any(|(i, row)| {
        // The first row is for any character.
        let of_key = if i == 0 { !NAMED.iter().any(|(name, _)| *name == key) } else { row.keys.iter().any(|k| k == key) };
        let of_field = match row.field.as_str() { "any" => true, "area" => area, "editable" => !read_only, "editable area" => area && !read_only, other => panic!("{other}") };
        of_key && of_field && row.systems[system].contains(&held)
    })
}

const FIELDS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// Runs `check` for the three systems at the same time, and fails with the lines that it added to its last argument.
fn on_each_system(check: impl Fn(&[Row], usize, Os, KeyPlatform, &mut Vec<String>) + Sync) {
    let (table, check) = (&table(), &check);
    let wrong: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = SYSTEMS.into_iter().enumerate().map(|(system, (os, platform))| scope.spawn(move || {
            let mut wrong = Vec::new();
            check(table, system, os, platform, &mut wrong);
            wrong
        })).collect();
        runs.into_iter().flat_map(|run| run.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
}

/// The user has given an action every key there is. It runs, or a blocking binding stops it, only for the others.
#[test]
fn a_shortcut_takes_only_the_keys_that_the_table_leaves() {
    on_each_system(|table, system, os, platform, wrong| {
        let shortcuts: Vec<_> = presses().iter().map(|(held, key)| held.iter().copied().chain([key.as_str()]).collect::<Vec<_>>().join("+")).collect();
        let mut actions = Actions::new();
        actions.register(Action::new("run", "Run").with_shortcuts(&shortcuts.iter().map(String::as_str).collect::<Vec<_>>())).unwrap();
        let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), os));
        for (area, read_only) in FIELDS {
            let (mut rt, _clipboard) = open(platform, area, read_only, Some(keys.clone()), Binding::Enabled);
            for (held, key) in presses() {
                focus(&mut rt);
                rt.state.ran = false;
                rt.key(event(platform, &held, &key));
                rt.frame(0.001);
                if rt.state.ran == keeps(table, system, area, read_only, &held, &key) {
                    wrong.push(format!("{os:?} area {area} read-only {read_only}: {held:?} {key}, the action ran: {}", rt.state.ran));
                }
            }
        }
    });
}

/// What a key does in a field without a keymap: nothing, or a change of the text, the selection or the clipboard. It
/// is tried with the caret inside the text, with a selection, after typing and after an undo.
fn used(rt: &mut Runtime<App>, clipboard: &clipboard::MemoryClipboard, ev: &KeyEvent) -> bool {
    (0..4).any(|start| {
        let mut edit = TextEdit::new("one two\nthree four five\nsix seven");
        if !rt.state.area { edit = TextEdit::new("one two three four"); }
        edit.focused = rt.state.edit.focused;
        edit.set_selection(if start == 1 { 9 } else { 11 }, 11);
        if start > 1 { edit.insert("x"); }
        if start > 2 { edit.undo(); }
        let before = (edit.text.to_string(), edit.range());
        rt.state.edit = edit;
        clipboard.set_text("pasted");
        let copies = clipboard.revision();
        focus(rt);
        rt.state.edit.set_selection(before.1.0, before.1.1);
        rt.key(ev.clone());
        // A paste gets its text from the clipboard some frames later.
        let pastes = matches!(ev.key, Key::Insert | Key::Command('v'));
        for _ in 0..if pastes { 3 } else { 1 } { rt.frame(0.001); }
        (rt.state.edit.text.to_string(), rt.state.edit.range()) != before || clipboard.revision() != copies
    })
}

/// So a key that Rune's or Ruwel's field starts or stops using shows up here.
#[test]
fn the_table_has_the_keys_that_a_real_field_uses() {
    on_each_system(|table, system, os, platform, wrong| {
        for (area, read_only) in FIELDS {
            let (mut rt, clipboard) = open(platform, area, read_only, None, Binding::Disabled);
            for (held, key) in presses() {
                let used = used(&mut rt, &clipboard, &event(platform, &held, &key));
                let keeps = keeps(table, system, area, read_only, &held, &key);
                if used == keeps { continue; }
                // The field uses these, and leaves them to the keymap: the keys that move or delete with modifiers that
                // the system has no such key for, Up and Down in one line, and characters with the Windows key. Escape
                // ends the selection, because the field loses the focus.
                let named = NAMED[..9].iter().any(|(name, _)| *name == key);
                let left = used && if key == "escape" { true } else if named { !held.is_empty() || key == "up" || key == "down" } else { platform != KeyPlatform::Mac && held.contains(&"super") };
                if !left { wrong.push(format!("{os:?} area {area} read-only {read_only}: {held:?} {key}, the field uses it: {used}")); }
            }
        }
    });
}

/// Ctrl+Alt+L types an "ł" with AltGr on a Polish layout, and nothing on others, where Rune's shell sends a command.
#[test]
fn ctrl_alt_with_a_character_runs_a_shortcut_only_when_it_types_nothing() {
    for (os, platform) in &SYSTEMS[1..] {
        let mut actions = Actions::new();
        actions.register(Action::new("run", "Run").with_shortcuts(&["ctrl+alt+l"])).unwrap();
        let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), *os));
        let (mut rt, _clipboard) = open(*platform, false, false, Some(keys), Binding::Enabled);
        let mods = event(*platform, &["ctrl", "alt"], "l").mods;
        rt.key(KeyEvent { key: Key::Text("ł".into()), mods });
        rt.frame(0.01);
        assert_eq!((rt.state.edit.text.to_string().as_str(), rt.state.ran), ("ł", false), "{os:?}");
        rt.key(KeyEvent { key: Key::Command('l'), mods });
        rt.frame(0.01);
        assert_eq!((rt.state.edit.text.to_string().as_str(), rt.state.ran), ("ł", true), "{os:?}");
    }
}

/// The key must not be lost either when the binding would only stop it.
#[test]
fn a_field_deletes_and_types_inside_a_blocking_binding() {
    for binding in [Binding::Enabled, Binding::Blocking] {
        let mut actions = Actions::new();
        actions.register(Action::new("run", "Run").with_shortcuts(&["backspace", "a"])).unwrap();
        let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
        let (mut rt, _clipboard) = open(KeyPlatform::Linux, false, false, Some(keys), binding);
        for key in ["a", "a", "backspace"] { rt.key(event(KeyPlatform::Linux, &[], key)); rt.frame(0.01); }
        assert_eq!((rt.state.edit.text.to_string().as_str(), rt.state.ran), ("a", false), "{binding:?}");
    }
}

/// Rune's keymap waits by itself. A sequence starts before it, so the field must say that it composes.
#[test]
fn a_field_gets_every_key_while_an_input_method_composes() {
    let mut actions = Actions::new();
    actions.register(Action::new("run", "Run").with_shortcuts(&["f5", "insert f5", "escape", "enter"])).unwrap();
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
    for strokes in ["f5", "insert f5", "escape", "enter"] {
        let (mut rt, _clipboard) = open(KeyPlatform::Linux, false, false, Some(keys.clone()), Binding::Enabled);
        for (preedit, runs) in [("か", false), ("", true)] {
            rt.update(move |s, _| { s.edit.ime(&rune::Ime::Preedit(preedit.into(), None, Vec::new())); });
            rt.frame(0.01);
            for key in strokes.split(' ') {
                rt.key(event(KeyPlatform::Linux, &[], key));
                rt.frame(0.01);
            }
            assert_eq!((rt.state.ran, rt.state.edit.focused), (runs, true), "{strokes} while composing {preedit:?}");
        }
    }
}

/// Alt+Left is the keymap's on Linux, but Rune's field can use it too.
#[test]
fn a_key_that_no_action_can_use_reaches_the_field() {
    let mut actions = Actions::new();
    actions.register(Action::new("run", "Run").with_shortcuts(&["alt+left"])).unwrap();
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
    for (binding, caret) in [(Binding::Enabled, 7), (Binding::Disabled, 4)] {
        let (mut rt, _clipboard) = open(KeyPlatform::Linux, false, false, Some(keys.clone()), binding);
        rt.update(|s, _| { s.edit.insert("one two"); });
        rt.frame(0.01);
        rt.key(event(KeyPlatform::Linux, &["alt"], "left"));
        rt.frame(0.01);
        assert_eq!((rt.state.ran, rt.state.edit.range()), (binding == Binding::Enabled, (caret, caret)), "{binding:?}");
    }
}
