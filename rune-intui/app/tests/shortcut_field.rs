//! The field that records a shortcut, in a dialog whose keys follow a keymap. See `docs/actions.md`.
use ruwel::ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, dialog::{self, DialogSpec, dialog, dialog_popups}, fonts, interaction::in_popup_scope, theme::{AppTexts, ShortcutFieldTexts, Texts}};
use ruwel_app::shortcut_field::ShortcutField;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, keys::{ClaimKey, Keys, UseKeys}, scope::{BindAction, Binding}};
use rune::{Color, Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, PhysicalInput, PhysicalKeyCode, Runtime, col};

struct App { ix: Ix, icons: Icons, keys: Keys, field: ShortcutField, dark: bool, log: Vec<String>, texts: AppTexts }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

/// A dialog that Escape cancels and Return confirms. It saves with Ctrl+S, comments with Ctrl+T Ctrl+U, and claims F8.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let recorder = in_popup_scope("dialog", || s.field.view(s, cx, &t, &s.icons, "Shortcut", |s| &s.field, |s| &mut s.field));
    let keys = s.keys.clone();
    let spec = DialogSpec::new("dialog", "Shortcut", 250.0).around(move |content| {
        ["save", "comment"].into_iter().fold(content, |el, id| el.bind_action(id, Binding::Enabled, move |s: &mut App, _| s.log.push(id.into())))
            .claim_key("f8".parse().unwrap(), |s: &mut App, _| s.log.push("claim".into()))
            .use_keys::<App>(&keys)
    });
    let body = || recorder.field.w(200.0);
    let dialog = dialog(cx, &t, spec, |s: &mut App, _| s.log.push("cancel".into()), body, || vec![button(s, &t, "ok", "OK", ButtonKind::Default, true, |s: &mut App| s.log.push("ok".into())).default_button()]);
    col().w_full().h_full().child(dialog).child(dialog_popups(cx, "dialog", || recorder.menu.into_iter().collect()))
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }

/// The app with the focus in the field.
fn open() -> Runtime<App> { open_in(false) }

fn open_in(dark: bool) -> Runtime<App> {
    let mut actions = Actions::new();
    for (id, keys) in [("save", "ctrl+s"), ("comment", "ctrl+t ctrl+u")] { actions.register(Action::new(id, id).with_shortcuts(&[keys])).unwrap(); }
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), Os::Linux));
    let rune = keys.rune();
    let app = App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), keys, field: ShortcutField::new("field", Os::Linux), dark, log: vec![], texts: AppTexts::default() };
    let mut rt = fonts::runtime(app, view, (400.0, 300.0), Env::new(false, 2.0)).with_keymap(rune);
    rt.set_key_platform(KeyPlatform::Linux);
    rt.update(|s, _| dialog::opened(s, "dialog"));
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("field", false));
    settle(&mut rt);
    rt
}

const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, logo: false, cmd: false };
const CTRL: Mods = Mods { ctrl: true, cmd: cfg!(not(target_os = "macos")), ..NONE };
const SHIFT: Mods = Mods { shift: true, ..NONE };

fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    settle(rt);
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}
fn ctrl(rt: &mut Runtime<App>, c: char) { press(rt, Key::Command(c), CTRL) }

/// The shortcut in the field, and what else ran.
fn got(rt: &mut Runtime<App>) -> (String, String) {
    (rt.state.field.shortcut().map(|s| s.to_string()).unwrap_or_default(), std::mem::take(&mut rt.state.log).join(" "))
}
fn pair(shortcut: &str, ran: &str) -> (String, String) { (shortcut.into(), ran.into()) }

#[test]
fn the_field_records_one_or_two_strokes_and_the_apps_own_shortcuts_dont_run() {
    let mut rt = open();
    ctrl(&mut rt, 's');
    assert_eq!(got(&mut rt), pair("mod+s", ""), "a shortcut of the app");
    ctrl(&mut rt, 't');
    assert_eq!(got(&mut rt), pair("mod+s mod+t", ""), "and the start of a sequence, as the second stroke");
    assert_eq!(rt.state.field.shortcut().unwrap().label(Os::Linux), "Ctrl+S Ctrl+T");
    press(&mut rt, Key::Function(8), NONE);
    assert_eq!(got(&mut rt), pair("f8", ""), "a third stroke starts again, here with a key that something claims");
    press(&mut rt, Key::Text("x".into()), NONE);
    assert_eq!(got(&mut rt), pair("f8 x", ""));

    let key = KeyEvent { key: Key::Text("y".into()), mods: NONE };
    for repeat in [false, true] {
        rt.physical_key_input(PhysicalInput::Key { key: PhysicalKeyCode::KeyY, mods: NONE, pressed: true, repeat, text: None, consumed_mods: Default::default() }, key.clone(), Some('y'));
        settle(&mut rt);
    }
    assert_eq!(got(&mut rt), pair("y", ""), "a key held down is one stroke");
}

/// The key of the element with the focus. A text field's own is around the one that has it.
fn focus(rt: &Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.path.split('/').rev().find(|part| !part.starts_with('#')).map(str::to_owned))
}

/// As in IntelliJ: a dialog closes on Escape, and on Return once there is a shortcut, and Tab moves on.
#[test]
fn escape_return_and_tab_leave_the_field_unless_a_modifier_makes_a_shortcut_of_them() {
    let mut rt = open();
    press(&mut rt, Key::Escape, NONE);
    assert_eq!(got(&mut rt), pair("", "cancel"));
    press(&mut rt, Key::Escape, SHIFT);
    assert_eq!(got(&mut rt), pair("shift+escape", ""));
    press(&mut rt, Key::Enter, NONE);
    assert_eq!(got(&mut rt), pair("shift+escape", "ok"));
    press(&mut rt, Key::Enter, CTRL);
    assert_eq!(got(&mut rt), pair("shift+escape mod+enter", ""));

    let mut rt = open();
    press(&mut rt, Key::Enter, NONE);
    assert_eq!(got(&mut rt), pair("enter", ""), "the first stroke can be Return");
    press(&mut rt, Key::Tab, CTRL);
    assert_eq!(got(&mut rt), pair("enter mod+tab", ""));
    for mods in [NONE, SHIFT] {
        rt.update(|_, tx| tx.focus("field", false));
        settle(&mut rt);
        press(&mut rt, Key::Tab, mods);
        assert_ne!(focus(&rt).as_deref(), Some("field"), "{mods:?}");
        assert_eq!(rt.state.field.shortcut().unwrap().as_str(), "enter mod+tab");
    }
}

fn node<'a>(tree: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    if tree["key"] == key { return Some(tree) }
    match tree {
        serde_json::Value::Array(list) => list.iter().find_map(|n| node(n, key)),
        serde_json::Value::Object(fields) => fields.values().find_map(|n| node(n, key)),
        _ => None,
    }
}

/// With the keyboard only: Tab goes to the button, and the arrows to the menu's items.
#[test]
fn the_menu_adds_the_keys_that_leave_the_field_and_clears_it() {
    for (i, (name, shortcut)) in [("Enter", "mod+k enter"), ("Esc", "mod+k escape"), ("Tab", "mod+k tab"), ("Shift+Tab", "mod+k shift+tab"), ("Clear", "")].into_iter().enumerate() {
        let mut rt = open();
        ctrl(&mut rt, 'k');
        press(&mut rt, Key::Tab, NONE);
        assert_eq!(focus(&rt).as_deref(), Some("field.add"));
        press(&mut rt, Key::Text(" ".into()), NONE);
        for _ in 0..=i { press(&mut rt, Key::Down, NONE); }
        let tree = serde_json::from_str(&rt.accessibility_json().to_string()).unwrap();
        assert_eq!(node(&tree, "field.add").unwrap()["name"], "Add a key");
        assert_eq!(node(&tree, &focus(&rt).unwrap()).unwrap()["name"], name);
        press(&mut rt, Key::Enter, NONE);
        assert_eq!(got(&mut rt), pair(shortcut, ""), "{name}");
        assert_eq!(focus(&rt).as_deref(), Some("field"), "{name}");
    }
}

type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// A size in points, a fill, and the width and the colour of a border.
type Shape = ([f32; 2], Rgba, f32, Rgba);
/// The rectangles about as wide as the field, with or without its button, and the colours of all letters.
fn drawing(rt: &Runtime<App>) -> (Vec<Shape>, Vec<Rgba>) {
    let drawn = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    let of = |kind| rt.instances.iter().filter(move |i| i.params[1] == kind);
    let shapes = of(rune::render::KIND_RECT).map(|i| ([i.rect[2] / 2.0, i.rect[3] / 2.0], drawn(i.fill), i.params[0] / 2.0, drawn(i.border)));
    (shapes.filter(|(size, ..)| (150.0..210.0).contains(&size[0])).collect(), of(rune::render::KIND_GLYPH).map(|i| drawn(i.fill)).collect())
}

/// The field only looks like a text field, so nothing else says that it shows where the focus is.
#[test]
fn the_field_is_drawn_as_a_text_field_of_the_theme() {
    for dark in [false, true] {
        let mut rt = open_in(dark);
        let c = theme(dark).text_field.colors;
        let letters = |rt: &Runtime<App>, c| drawing(rt).1.into_iter().filter(|drawn| *drawn == colour(c)).count();
        let ring = ([202.0, 30.0], [0; 4], 2.0, colour(c.border_focused));
        let focused = [([200.0, 28.0], colour(c.background_focused), 1.0, colour(c.border_focused)), ring];
        assert_eq!(drawing(&rt).0, focused, "dark: {dark}");
        let (hint, others) = (letters(&rt, c.placeholder), letters(&rt, c.content));
        assert_eq!(hint, "Pressashortcut".len(), "dark: {dark}");
        ctrl(&mut rt, 'k');
        assert_eq!((letters(&rt, c.placeholder), letters(&rt, c.content) - others), (0, "Ctrl+K".len()), "dark: {dark}");
        press(&mut rt, Key::Tab, NONE);
        assert_eq!(drawing(&rt).0, [([200.0, 28.0], colour(c.background), 1.0, colour(c.border))], "dark: {dark}, with the focus on the button");
        press(&mut rt, Key::Tab, SHIFT);
        assert_eq!(drawing(&rt).0, focused, "dark: {dark}, back with the keyboard, for which Rune has a ring of its own");
    }
}

#[test]
fn the_app_translates_the_field_and_its_menu() {
    // On macOS the menu has words for the keys, and elsewhere it has Rune's names, as the field.
    for (os, keys) in [(Os::MacOs, ["Invio", "Esci", "Tabulazione", "Maiuscole+Tabulazione"]), (Os::Linux, ["Enter", "Esc", "Tab", "Shift+Tab"])] {
        let mut rt = open();
        rt.update(|s, _| {
            s.field = ShortcutField::new("field", os);
            s.texts.shortcut_field = ShortcutFieldTexts {
                placeholder: "Premi una scorciatoia".into(), add_key: "Aggiungi un tasto".into(), return_key: "Invio".into(), escape_key: "Esci".into(), tab_key: "Tabulazione".into(),
                shift_tab_keys: "Maiuscole+Tabulazione".into(), clear: "Svuota".into(),
            };
        });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Premi una scorciatoia")));
        let tree = |rt: &Runtime<App>| serde_json::from_str::<serde_json::Value>(&rt.accessibility_json().to_string()).unwrap();
        assert_eq!(node(&tree(&rt), "field").unwrap()["value"], "Premi una scorciatoia");
        assert_eq!(node(&tree(&rt), "field.add").unwrap()["name"], "Aggiungi un tasto");
        press(&mut rt, Key::Tab, NONE);
        press(&mut rt, Key::Text(" ".into()), NONE);
        let tree = tree(&rt);
        let items = ["enter", "escape", "tab", "shift_tab", "clear"].map(|id| node(&tree, &format!("field.add.{id}")).unwrap()["name"].as_str().unwrap().to_owned());
        assert_eq!(items[..4], keys);
        assert_eq!(items[4], "Svuota");
    }
}
