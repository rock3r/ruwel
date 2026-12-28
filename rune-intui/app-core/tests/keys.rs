//! How the keys of a window follow the keymap: the standalone cases of the shortcuts design, sequences and claims.
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{ClaimKey, Keys, TEXT_FIELD, UseKeys, stroke};
use ruwel_app_core::scope::{BindAction, Binding};
use rune::{Chord, Cx, El, Env, Key, KeyEvent, KeyModifierState, KeyPlatform, Mods, PhysicalKeyCode, Runtime, TextEdit, TextStyle, col, el, text_input};

/// Every test runs with the rules of each of them, whatever the test runs on.
const SYSTEMS: [(Os, KeyPlatform); 3] = [(Os::MacOs, KeyPlatform::Mac), (Os::Windows, KeyPlatform::Windows), (Os::Linux, KeyPlatform::Linux)];
type System = (Os, KeyPlatform);

/// `claims` are on the window, on the pane and on the field's own box.
struct App { os: Os, edit: TextEdit, keys: Keys, off: &'static str, pane: Binding, pane_disabled: bool, claims: [Option<&'static str>; 3], log: Vec<String> }

fn claim(el: El, claim: Option<&'static str>, at: &'static str) -> El {
    match claim {
        Some(key) => el.claim_key(Chord::parse(key).unwrap(), move |s: &mut App, _| s.log.push(format!("claim in {at}"))),
        None => el,
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let field = text_input(&s.edit, TextStyle::new(14.0, 400.0)).key("field").size(200.0, 30.0).on_edit(|s: &mut App| &mut s.edit);
    let pane = claim(col().aria_disabled(s.pane_disabled), s.claims[1], "pane").bind_action("run", s.pane, |s: &mut App, _| s.log.push("pane".into()))
        .child(claim(col().key_context(TEXT_FIELD), s.claims[2], "field").child(field));
    ["run", "line", "all", "short", "three"].into_iter().fold(claim(col().size(300.0, 200.0), s.claims[0], "window"), |root, id| {
        let binding = if id == s.off { Binding::Disabled } else { Binding::Enabled };
        root.bind_action(id, binding, move |s: &mut App, _| s.log.push(id.into()))
    }).use_keys::<App>(&s.keys).child(pane).child(el().key("beside").size(200.0, 30.0).focusable(true))
}

/// The field has the focus. Ctrl+K is a field's own key on macOS, so the sequences start with Ctrl+T.
fn open((os, platform): System, shortcuts: &[(&str, &str)], setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut actions = Actions::new();
    for (id, shortcut) in shortcuts { actions.register(Action::new(*id, *id).with_shortcuts(&[shortcut])).unwrap(); }
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), os));
    let mut edit = TextEdit::new("");
    edit.focused = true;
    let mut app = App { os, edit, keys: keys.clone(), off: "", pane: Binding::Disabled, pane_disabled: false, claims: [None; 3], log: Vec::new() };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (300.0, 200.0), Env::new(false, 1.0)).with_keymap(keys.rune());
    rt.set_key_platform(platform);
    rt.frame(0.0);
    println!("{os:?}"); // Shown when the test fails.
    rt
}

const DESIGN: [(&str, &str); 4] = [("run", "ctrl+g"), ("line", "ctrl+t ctrl+u"), ("all", "ctrl+j"), ("three", "ctrl+t ctrl+o ctrl+l")];

const CTRL: Mods = Mods { ctrl: true, alt: false, shift: false, logo: false, cmd: cfg!(not(target_os = "macos")) };

/// ⌘, or the Windows key. In a browser both this and Ctrl have `cmd`, whatever the system is.
const META: Mods = Mods { ctrl: false, alt: false, shift: false, logo: true, cmd: cfg!(target_os = "macos") };

/// The key that Rune's shell sends with Ctrl held: a command where Ctrl is the primary modifier.
fn ctrl_key(os: Os, c: &str) -> Key { if os == Os::MacOs { Key::Text(c.into()) } else { Key::Command(c.chars().next().unwrap()) } }

/// Presses keys such as `ctrl+t`, `x` or `escape`, and returns what ran and what was typed.
fn press(rt: &mut Runtime<App>, keys: &str) -> (String, String) {
    for key in keys.split(' ') {
        let (key, mods) = match key.strip_prefix("ctrl+") {
            Some(c) => (ctrl_key(rt.state.os, c), CTRL),
            None if key == "escape" => (Key::Escape, Mods::default()),
            None => (Key::Text(key.into()), Mods::default()),
        };
        rt.key(KeyEvent { key, mods });
        rt.frame(0.01);
    }
    did(rt)
}
fn did(rt: &mut Runtime<App>) -> (String, String) { (std::mem::take(&mut rt.state.log).join(", "), rt.state.edit.text.to_string()) }

fn check(what: &str, got: (String, String), ran: &str, typed: &str) { assert_eq!((got.0.as_str(), got.1.as_str()), (ran, typed), "{what}"); }

fn wait(rt: &mut Runtime<App>, seconds: f32) { for _ in 0..(seconds * 50.0) as usize { rt.frame(0.02); } }

#[test]
fn a_sequence_runs_its_action_and_a_wrong_stroke_ends_it_and_does_nothing_else() {
    for system in SYSTEMS {
        let new = || open(system, &DESIGN, |_| ());
        check("the first stroke waits", press(&mut new(), "ctrl+t"), "", "");
        check("two strokes", press(&mut new(), "ctrl+t ctrl+u"), "line", "");
        check("three strokes", press(&mut new(), "ctrl+t ctrl+o ctrl+l"), "three", "");
        for wrong in ["ctrl+t ctrl+j", "ctrl+t x", "ctrl+t ctrl+o ctrl+u", "ctrl+t escape"] {
            let mut rt = new();
            check(wrong, press(&mut rt, wrong), "", "");
            check("the same stroke after it", press(&mut rt, "ctrl+j"), "all", "");
        }
    }
}

#[test]
fn a_press_a_loss_of_focus_and_two_seconds_end_a_sequence() {
    for system in SYSTEMS {
        let started = || { let mut rt = open(system, &DESIGN, |_| ()); press(&mut rt, "ctrl+t"); rt };
        let mut rt = started();
        wait(&mut rt, 1.8);
        check("in time", press(&mut rt, "ctrl+u"), "line", "");
        let mut rt = started();
        wait(&mut rt, 2.1);
        check("too late", press(&mut rt, "ctrl+j"), "all", "");
        let mut rt = started();
        rt.pointer_down(20.0, 15.0);
        rt.pointer_up(20.0, 15.0);
        rt.frame(0.01);
        check("after a press", press(&mut rt, "ctrl+j"), "all", "");
        let mut rt = started();
        rt.update(|_, tx| tx.focus("beside", false));
        rt.frame(0.01);
        check("after a focus move", press(&mut rt, "ctrl+j"), "all", "");
        let mut rt = open(system, &DESIGN, |_| ());
        rt.window_focus(true);
        press(&mut rt, "ctrl+t");
        for focused in [false, true] { rt.window_focus(focused); rt.frame(0.01); }
        check("back in the window", press(&mut rt, "ctrl+j"), "all", "");
    }
}

#[test]
fn a_short_shortcut_runs_at_once_where_it_can() {
    for system in SYSTEMS {
        let both = [("short", "ctrl+t"), ("line", "ctrl+t ctrl+u")];
        check("it can", press(&mut open(system, &both, |_| ()), "ctrl+t"), "short", "");
        check("it can't, so the longer one works", press(&mut open(system, &both, |s| s.off = "short"), "ctrl+t ctrl+u"), "line", "");
        let both = [("line", "ctrl+t ctrl+u"), ("three", "ctrl+t ctrl+u ctrl+l")];
        check("after a first stroke", press(&mut open(system, &both, |_| ()), "ctrl+t ctrl+u x"), "line", "x");
        check("after a first stroke, it can't", press(&mut open(system, &both, |s| s.off = "line"), "ctrl+t ctrl+u ctrl+l"), "three", "");
    }
}

#[test]
fn two_windows_with_the_same_keys_have_their_own_sequences() {
    for system in SYSTEMS {
        let mut first = open(system, &DESIGN, |_| ());
        let keys = first.state.keys.clone();
        let mut second = open(system, &DESIGN, |s| s.keys = keys);
        second.set_window_key(Some("second"));
        press(&mut first, "ctrl+t");
        check("in the other window", press(&mut second, "x"), "", "x");
        check("in the first one", press(&mut first, "ctrl+u"), "line", "");
    }
}

#[test]
fn a_first_stroke_that_is_held_down_still_waits() {
    for system in SYSTEMS {
        let mut rt = open(system, &DESIGN, |_| ());
        press(&mut rt, "ctrl+t");
        rt.repeat_key(KeyEvent { key: ctrl_key(rt.state.os, "t"), mods: CTRL });
        rt.frame(0.01);
        check("and then", press(&mut rt, "ctrl+u"), "line", "");
    }
}

#[test]
fn a_sequence_starts_only_when_it_can_run_something() {
    for system in SYSTEMS {
        let line = [("line", "ctrl+t ctrl+u")];
        check("disabled", press(&mut open(system, &line, |s| s.off = "line"), "ctrl+t x"), "", "x");
        let in_disabled_pane = |s: &mut App| { s.off = "run"; s.pane = Binding::Enabled; s.pane_disabled = true; };
        check("in a disabled element", press(&mut open(system, &[("run", "ctrl+t ctrl+u"), ("all", "ctrl+j")], in_disabled_pane), "ctrl+t ctrl+j"), "all", "");
        let blocked = |s: &mut App| { s.off = "run"; s.pane = Binding::Blocking; };
        check("blocked", press(&mut open(system, &[("run", "ctrl+t ctrl+u")], blocked), "ctrl+t ctrl+u x"), "", "x");
        let two = [("line", "ctrl+t ctrl+u"), ("three", "ctrl+t ctrl+o ctrl+l")];
        check("only the other one can run", press(&mut open(system, &two, |s| s.off = "line"), "ctrl+t ctrl+u x"), "", "x");
        check("a key of the field", press(&mut open(system, &[("line", "x ctrl+u")], |_| ()), "x"), "", "x");
        check("the other one", press(&mut open(system, &two, |s| s.off = "line"), "ctrl+t ctrl+o ctrl+l"), "three", "");
    }
}

#[test]
fn a_claimed_key_goes_to_the_nearest_claim() {
    for system in SYSTEMS {
        let new = |claims| open(system, &DESIGN, |s| { s.claims = claims; s.pane = Binding::Enabled; });
        check("before the keymap", press(&mut new([None, Some("ctrl+g"), None]), "ctrl+g"), "claim in pane", "");
        check("before the field", press(&mut new([None, Some("q"), None]), "q"), "claim in pane", "");
        check("another key", press(&mut new([None, Some("q"), None]), "b"), "", "b");
        check("three claims", press(&mut new([Some("q"), Some("q"), Some("q")]), "q"), "claim in field", "");
        check("two claims", press(&mut new([Some("q"), Some("q"), None]), "q"), "claim in pane", "");
        let mut rt = new([None, None, Some("q")]);
        rt.update(|_, tx| tx.focus("beside", false));
        rt.frame(0.01);
        check("the focus is elsewhere", press(&mut rt, "q"), "", "");
    }
}

#[test]
fn a_claim_ends_a_sequence_also_with_a_key_that_goes_on_with_it() {
    for system in SYSTEMS {
        for key in ["q", "ctrl+u"] {
            let mut rt = open(system, &DESIGN, |s| s.claims = [Some(key), Some(key), None]);
            check(key, press(&mut rt, &format!("ctrl+t {key}")), "claim in pane", "");
            check("and then", press(&mut rt, "ctrl+j"), "all", "");
        }
    }
}

/// A key as Rune's shell sends it: what it types, the physical key, and what it types without modifiers.
fn stroke_of(os: Os, platform: KeyPlatform, (key, mods): (Key, Mods), at: PhysicalKeyCode, base: Option<char>, alt_graph: bool) -> Option<String> {
    let view = |_: &Option<String>, _: &mut Cx<Option<String>>| {
        el().size(100.0, 100.0).key("recorder").focusable(true).on_key(|got: &mut Option<String>, ev, tx| {
            *got = stroke(ev, tx).map(|s| s.to_string());
            true
        })
    };
    let mut rt = Runtime::new(Some("no key came".to_owned()), view, (100.0, 100.0), Env::new(false, 1.0));
    rt.set_key_platform(platform);
    rt.frame(0.0);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    rt.frame(0.01);
    rt.set_key_modifier_state(KeyModifierState::default().with_alt_graph(alt_graph));
    rt.key_with(KeyEvent { key, mods }, at, base);
    rt.frame(0.01);
    println!("{os:?}"); // Shown when the test fails.
    rt.state
}

#[test]
fn a_key_press_reads_as_the_stroke_that_a_shortcut_would_name() {
    use PhysicalKeyCode::*;
    let none = Mods::default();
    let shift = Mods { shift: true, ..none };
    let alt = Mods { alt: true, ..none };
    let text = |t: &str| Key::Text(t.into());
    for (os, platform) in SYSTEMS {
        let read = |key, mods, at, base| stroke_of(os, platform, (key, mods), at, base, false);
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(read(text("k"), none, KeyK, Some('k')), some("k"));
        assert_eq!(read(ctrl_key(os, "k"), CTRL, KeyK, Some('k')), some(if os == Os::MacOs { "ctrl+k" } else { "mod+k" }));
        let (key, name) = if os == Os::MacOs { (Key::Command('k'), "mod+k") } else { (text("k"), "super+k") };
        assert_eq!(read(key, META, KeyK, Some('k')), some(name));
        assert_eq!(read(Key::Function(5), shift, F5, None), some("shift+f5"));
        assert_eq!(read(Key::PageUp, none, PageUp, None), some("pageup"));
        assert_eq!(read(text(" "), shift, Space, Some(' ')), some("shift+space"));
        assert_eq!(read(text(","), alt, Comma, Some(',')), some("alt+comma"));
        assert_eq!(read(text("!"), shift, Digit1, Some('1')), some("shift+1"), "named by the key, not by what Shift makes of it");
        assert_eq!(read(text("å"), alt, KeyA, Some('a')), some("alt+a"), "Option on a Mac types another letter");
        assert_eq!(read(text("о"), none, KeyJ, Some('о')), some("j"), "a Russian layout uses the US key in its place");
        assert_eq!(read(text("é"), none, KeyE, Some('e')), some("e"), "after a dead key");
        assert_eq!(read(Key::CapsLock, none, CapsLock, None), None, "a key that no shortcut can have");
        assert_eq!(read(Key::Text(String::new()), none, Quote, None), None, "a key that types nothing yet");
    }
    // AltGr isn't in the modifiers, so naming the key would say that Q alone was pressed.
    assert_eq!(stroke_of(Os::Linux, KeyPlatform::Linux, (text("@"), none), KeyQ, Some('q'), true).as_deref(), Some("@"));
}
