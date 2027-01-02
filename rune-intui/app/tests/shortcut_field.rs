//! The field that records a shortcut, in a dialog whose keys follow a keymap. See `docs/actions.md`.
use ruwel::ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, dialog::{self, DialogSpec, dialog, dialog_popups}, interaction::in_popup_scope, shared_popup, theme::{AppTexts, ShortcutFieldTexts, Texts}};
use ruwel_app::shortcut_field::ShortcutField;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, keys::{ClaimKey, Keys, UseKeys}, scope::{BindAction, Binding}};
use rune::{Color, Cx, El, Key, KeyEvent, Mods, PhysicalInput, PhysicalKeyCode, col};
use ruwel_test::{TestWindow, Ui, text};

struct App { ix: Ix, icons: Icons, keys: Keys, field: ShortcutField, dark: bool, log: Vec<String>, texts: AppTexts }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

/// A dialog that Escape cancels and Return confirms. It saves with Mod+S, comments with Mod+T Mod+U, and claims F8.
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

/// The app with the focus in the field.
fn open() -> Ui<App> { open_in(false) }

fn open_in(dark: bool) -> Ui<App> {
    let mut actions = Actions::new();
    for (id, keys) in [("save", "mod+s"), ("comment", "mod+t mod+u")] { actions.register(Action::new(id, id).with_shortcuts(&[keys])).unwrap(); }
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), HERE));
    let rune = keys.rune();
    let mut app = App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), keys, field: ShortcutField::new("field", Os::Linux), dark, log: vec![], texts: AppTexts::default() };
    dialog::opened(&mut app, "dialog");
    let mut ui = TestWindow::new(400.0, 300.0).open_with(app, view, |rt| rt.with_keymap(rune));
    ui.update(|_, tx| tx.focus("field", false));
    ui
}

const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, logo: false, cmd: false };
/// A popup's keys are always those of the computer, so `mod` is ⌘ on macOS here too.
const HERE: Os = if cfg!(target_os = "macos") { Os::MacOs } else if cfg!(windows) { Os::Windows } else { Os::Linux };
const PRIMARY: Mods = Mods { cmd: true, logo: cfg!(target_os = "macos"), ctrl: cfg!(not(target_os = "macos")), ..NONE };
const SHIFT: Mods = Mods { shift: true, ..NONE };

fn press(ui: &mut Ui<App>, key: Key, mods: Mods) {
    ui.rt.key(KeyEvent { key: key.clone(), mods });
    ui.settle();
    ui.rt.key_up(KeyEvent { key, mods });
    ui.settle();
}
fn primary(ui: &mut Ui<App>, c: char) { press(ui, Key::Command(c), PRIMARY) }

/// The shortcut in the field, and what else ran.
fn got(ui: &mut Ui<App>) -> (String, String) {
    (ui.rt.state.field.shortcut().map(|s| s.to_string()).unwrap_or_default(), std::mem::take(&mut ui.rt.state.log).join(" "))
}
fn pair(shortcut: &str, ran: &str) -> (String, String) { (shortcut.into(), ran.into()) }

#[test]
fn the_field_records_one_or_two_strokes_and_the_apps_own_shortcuts_dont_run() {
    let mut ui = open();
    primary(&mut ui, 's');
    assert_eq!(got(&mut ui), pair("mod+s", ""), "a shortcut of the app");
    primary(&mut ui, 't');
    assert_eq!(got(&mut ui), pair("mod+s mod+t", ""), "and the start of a sequence, as the second stroke");
    assert_eq!(ui.rt.state.field.shortcut().unwrap().label(Os::Linux), "Ctrl+S Ctrl+T");
    press(&mut ui, Key::Function(8), NONE);
    assert_eq!(got(&mut ui), pair("f8", ""), "a third stroke starts again, here with a key that something claims");
    press(&mut ui, Key::Text("x".into()), NONE);
    assert_eq!(got(&mut ui), pair("f8 x", ""));

    let key = KeyEvent { key: Key::Text("y".into()), mods: NONE };
    for repeat in [false, true] {
        ui.rt.physical_key_input(PhysicalInput::Key { key: PhysicalKeyCode::KeyY, mods: NONE, pressed: true, repeat, text: None, consumed_mods: Default::default() }, key.clone(), Some('y'));
        ui.settle();
    }
    assert_eq!(got(&mut ui), pair("y", ""), "a key held down is one stroke");
}

/// As in IntelliJ: a dialog closes on Escape, and on Return once there is a shortcut, and Tab moves on.
#[test]
fn escape_return_and_tab_leave_the_field_unless_a_modifier_makes_a_shortcut_of_them() {
    let mut ui = open();
    press(&mut ui, Key::Escape, NONE);
    assert_eq!(got(&mut ui), pair("", "cancel"));
    press(&mut ui, Key::Escape, SHIFT);
    assert_eq!(got(&mut ui), pair("shift+escape", ""));
    press(&mut ui, Key::Enter, NONE);
    assert_eq!(got(&mut ui), pair("shift+escape", "ok"));
    press(&mut ui, Key::Enter, PRIMARY);
    assert_eq!(got(&mut ui), pair("shift+escape mod+enter", ""));

    let mut ui = open();
    press(&mut ui, Key::Enter, NONE);
    assert_eq!(got(&mut ui), pair("enter", ""), "the first stroke can be Return");
    press(&mut ui, Key::Tab, PRIMARY);
    assert_eq!(got(&mut ui), pair("enter mod+tab", ""));
    for mods in [NONE, SHIFT] {
        ui.update(|_, tx| tx.focus("field", false));
        press(&mut ui, Key::Tab, mods);
        assert_ne!(ui.focused().as_deref(), Some("field"), "{mods:?}");
        assert_eq!(ui.rt.state.field.shortcut().unwrap().as_str(), "enter mod+tab");
    }
}

/// With the keyboard only: Tab goes to the button, and the arrows to the menu's items.
#[test]
fn the_menu_adds_the_keys_that_leave_the_field_and_clears_it() {
    for (i, (name, shortcut)) in [("Enter", "mod+k enter"), ("Esc", "mod+k escape"), ("Tab", "mod+k tab"), ("Shift+Tab", "mod+k shift+tab"), ("Clear", "")].into_iter().enumerate() {
        let mut ui = open();
        primary(&mut ui, 'k');
        press(&mut ui, Key::Tab, NONE);
        assert_eq!(ui.focused().as_deref(), Some("field.add"));
        press(&mut ui, Key::Text(" ".into()), NONE);
        for _ in 0..=i { press(&mut ui, Key::Down, NONE); }
        assert_eq!(ui.get("field.add").name, "Add a key");
        assert_eq!(ui.get(ui.focused().unwrap().as_str()).name, name);
        press(&mut ui, Key::Enter, NONE);
        assert_eq!(got(&mut ui), pair(shortcut, ""), "{name}");
        assert_eq!(ui.focused().as_deref(), Some("field"), "{name}");
    }
}

type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// A size in points, a fill, and the width and the colour of a border.
type Shape = ([f32; 2], Rgba, f32, Rgba);
/// The rectangles about as wide as the field, with or without its button, and the colours of all letters.
fn drawing(ui: &Ui<App>) -> (Vec<Shape>, Vec<Rgba>) {
    let drawn = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    // What the dialog draws, in its own window.
    let host = shared_popup::host_in(&ui.rt.state).unwrap();
    let scene = host.popup_scene(shared_popup::id(&ui.rt.state, "dialog").unwrap()).unwrap();
    let of = |kind| scene.instances.iter().filter(move |i| i.params[1] == kind);
    let shapes = of(rune::render::KIND_RECT).map(|i| ([i.rect[2] / 2.0, i.rect[3] / 2.0], drawn(i.fill), i.params[0] / 2.0, drawn(i.border)));
    (shapes.filter(|(size, ..)| (150.0..210.0).contains(&size[0])).collect(), of(rune::render::KIND_GLYPH).map(|i| drawn(i.fill)).collect())
}

/// The field only looks like a text field, so nothing else says that it shows where the focus is.
#[test]
fn the_field_is_drawn_as_a_text_field_of_the_theme() {
    for dark in [false, true] {
        let mut ui = open_in(dark);
        let c = theme(dark).text_field.colors;
        let letters = |ui: &Ui<App>, c| drawing(ui).1.into_iter().filter(|drawn| *drawn == colour(c)).count();
        let ring = ([202.0, 30.0], [0; 4], 2.0, colour(c.border_focused));
        let focused = [([200.0, 28.0], colour(c.background_focused), 1.0, colour(c.border_focused)), ring];
        assert_eq!(drawing(&ui).0, focused, "dark: {dark}");
        let (hint, others) = (letters(&ui, c.placeholder), letters(&ui, c.content));
        assert_eq!(hint, "Pressashortcut".len(), "dark: {dark}");
        primary(&mut ui, 'k');
        assert_eq!((letters(&ui, c.placeholder), letters(&ui, c.content) - others), (0, "Ctrl+K".len()), "dark: {dark}");
        press(&mut ui, Key::Tab, NONE);
        assert_eq!(drawing(&ui).0, [([200.0, 28.0], colour(c.background), 1.0, colour(c.border))], "dark: {dark}, with the focus on the button");
        press(&mut ui, Key::Tab, SHIFT);
        assert_eq!(drawing(&ui).0, focused, "dark: {dark}, back with the keyboard, for which Rune has a ring of its own");
    }
}

#[test]
fn the_app_translates_the_field_and_its_menu() {
    // On macOS the menu has words for the keys, and elsewhere it has Rune's names, as the field.
    for (os, keys) in [(Os::MacOs, ["Invio", "Esci", "Tabulazione", "Maiuscole+Tabulazione"]), (Os::Linux, ["Enter", "Esc", "Tab", "Shift+Tab"])] {
        let mut ui = open();
        ui.update(|s, _| {
            s.field = ShortcutField::new("field", os);
            s.texts.shortcut_field = ShortcutFieldTexts {
                placeholder: "Premi una scorciatoia".into(), add_key: "Aggiungi un tasto".into(), return_key: "Invio".into(), escape_key: "Esci".into(), tab_key: "Tabulazione".into(),
                shift_tab_keys: "Maiuscole+Tabulazione".into(), clear: "Svuota".into(),
            };
        });
        assert!(ui.has(text("Premi una scorciatoia")));
        assert_eq!(ui.get("field").value, "Premi una scorciatoia");
        assert_eq!(ui.get("field.add").name, "Aggiungi un tasto");
        press(&mut ui, Key::Tab, NONE);
        press(&mut ui, Key::Text(" ".into()), NONE);
        let items = ["enter", "escape", "tab", "shift_tab", "clear"].map(|id| ui.get(format!("field.add.{id}").as_str()).name);
        assert_eq!(items[..4], keys);
        assert_eq!(items[4], "Svuota");
    }
}
