//! How the keys of a window follow the keymap: the standalone cases of the shortcuts design, sequences and claims.
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{ClaimKey, Keys, TEXT_FIELD, UseKeys};
use ruwel_app_core::scope::{BindAction, Binding};
use rune::{Chord, Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, TextStyle, col, el, text_input};

const OS: Os = if cfg!(target_os = "macos") { Os::MacOs } else if cfg!(windows) { Os::Windows } else { Os::Linux };

/// `claims` are on the window, on the pane and on the field's own box.
struct App { edit: TextEdit, keys: Keys, off: &'static str, pane: Binding, pane_disabled: bool, claims: [Option<&'static str>; 3], log: Vec<String> }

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
fn open(shortcuts: &[(&str, &str)], setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut actions = Actions::new();
    for (id, shortcut) in shortcuts { actions.register(Action::new(*id, *id).with_shortcuts(&[shortcut])).unwrap(); }
    let keys = Keys::new(&Keymap::new(&actions, &UserKeymap::new(), OS));
    let mut edit = TextEdit::new("");
    edit.focused = true;
    let mut app = App { edit, keys: keys.clone(), off: "", pane: Binding::Disabled, pane_disabled: false, claims: [None; 3], log: Vec::new() };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (300.0, 200.0), Env::new(false, 1.0)).with_keymap(keys.rune());
    rt.frame(0.0);
    rt
}

const DESIGN: [(&str, &str); 4] = [("run", "ctrl+g"), ("line", "ctrl+t ctrl+u"), ("all", "ctrl+j"), ("three", "ctrl+t ctrl+o ctrl+l")];

/// Presses keys such as `ctrl+t`, `x` or `escape`, and returns what ran and what was typed.
fn press(rt: &mut Runtime<App>, keys: &str) -> (String, String) {
    for key in keys.split(' ') {
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        let (key, mods) = match key.strip_prefix("ctrl+") {
            Some(c) => (Key::Command(c.chars().next().unwrap()), ctrl),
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
    let new = || open(&DESIGN, |_| ());
    check("the first stroke waits", press(&mut new(), "ctrl+t"), "", "");
    check("two strokes", press(&mut new(), "ctrl+t ctrl+u"), "line", "");
    check("three strokes", press(&mut new(), "ctrl+t ctrl+o ctrl+l"), "three", "");
    for wrong in ["ctrl+t ctrl+j", "ctrl+t x", "ctrl+t ctrl+o ctrl+u", "ctrl+t escape"] {
        let mut rt = new();
        check(wrong, press(&mut rt, wrong), "", "");
        check("the same stroke after it", press(&mut rt, "ctrl+j"), "all", "");
    }
}

#[test]
fn a_press_a_focus_move_and_two_seconds_end_a_sequence() {
    let started = || { let mut rt = open(&DESIGN, |_| ()); press(&mut rt, "ctrl+t"); rt };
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
}

#[test]
fn a_short_shortcut_runs_at_once_where_it_can() {
    let both = [("short", "ctrl+t"), ("line", "ctrl+t ctrl+u")];
    check("it can", press(&mut open(&both, |_| ()), "ctrl+t"), "short", "");
    check("it can't, so the longer one works", press(&mut open(&both, |s| s.off = "short"), "ctrl+t ctrl+u"), "line", "");
    let both = [("line", "ctrl+t ctrl+u"), ("three", "ctrl+t ctrl+u ctrl+l")];
    check("after a first stroke", press(&mut open(&both, |_| ()), "ctrl+t ctrl+u x"), "line", "x");
    check("after a first stroke, it can't", press(&mut open(&both, |s| s.off = "line"), "ctrl+t ctrl+u ctrl+l"), "three", "");
}

#[test]
fn two_windows_with_the_same_keys_have_their_own_sequences() {
    let mut first = open(&DESIGN, |_| ());
    let keys = first.state.keys.clone();
    let mut second = open(&DESIGN, |s| s.keys = keys);
    second.set_window_key(Some("second"));
    press(&mut first, "ctrl+t");
    check("in the other window", press(&mut second, "x"), "", "x");
    check("in the first one", press(&mut first, "ctrl+u"), "line", "");
}

#[test]
fn a_first_stroke_that_is_held_down_still_waits() {
    let mut rt = open(&DESIGN, |_| ());
    press(&mut rt, "ctrl+t");
    rt.repeat_key(KeyEvent { key: Key::Command('t'), mods: Mods { ctrl: true, ..Mods::default() } });
    rt.frame(0.01);
    check("and then", press(&mut rt, "ctrl+u"), "line", "");
}

#[test]
fn a_sequence_starts_only_when_it_can_run_something() {
    let line = [("line", "ctrl+t ctrl+u")];
    check("disabled", press(&mut open(&line, |s| s.off = "line"), "ctrl+t x"), "", "x");
    let in_disabled_pane = |s: &mut App| { s.off = "run"; s.pane = Binding::Enabled; s.pane_disabled = true; };
    check("in a disabled element", press(&mut open(&[("run", "ctrl+t ctrl+u"), ("all", "ctrl+j")], in_disabled_pane), "ctrl+t ctrl+j"), "all", "");
    let blocked = |s: &mut App| { s.off = "run"; s.pane = Binding::Blocking; };
    check("blocked", press(&mut open(&[("run", "ctrl+t ctrl+u")], blocked), "ctrl+t ctrl+u x"), "", "x");
    let two = [("line", "ctrl+t ctrl+u"), ("three", "ctrl+t ctrl+o ctrl+l")];
    check("only the other one can run", press(&mut open(&two, |s| s.off = "line"), "ctrl+t ctrl+u x"), "", "x");
    check("a key of the field", press(&mut open(&[("line", "x ctrl+u")], |_| ()), "x"), "", "x");
    check("the other one", press(&mut open(&two, |s| s.off = "line"), "ctrl+t ctrl+o ctrl+l"), "three", "");
}

#[test]
fn a_claimed_key_goes_to_the_nearest_claim() {
    let new = |claims| open(&DESIGN, |s| { s.claims = claims; s.pane = Binding::Enabled; });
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

#[test]
fn a_claim_ends_a_sequence_also_with_a_key_that_goes_on_with_it() {
    for key in ["q", "ctrl+u"] {
        let mut rt = open(&DESIGN, |s| s.claims = [Some(key), Some(key), None]);
        check(key, press(&mut rt, &format!("ctrl+t {key}")), "claim in pane", "");
        check("and then", press(&mut rt, "ctrl+j"), "all", "");
    }
}
