//! What an action does in each part of a window: a pane in a window, with the focus in the pane.
use ruwel_app_core::scope::{BindAction, Binding, CanRun, run_only};
use rune::{Cx, El, Env, Key, KeyEvent, Keymap, Mods, Runtime, col, el};
use std::cell::Cell;

struct App { window: Binding, pane: Binding, pane_disabled: bool, log: Vec<&'static str>, offered: Cell<bool> }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    s.offered.set(cx.can_run("copy"));
    let pane = col().key("pane").aria_disabled(s.pane_disabled).bind_action("copy", s.pane, |s: &mut App, _| s.log.push("pane"))
        .child(el().key("field").size(50.0, 20.0).focusable(true).on_key(|s: &mut App, _, _| { s.log.push("key"); true }));
    col().size(200.0, 100.0).bind_action("copy", s.window, |s: &mut App, _| s.log.push("window"))
        .child(pane)
        .child(el().key("beside").size(50.0, 20.0).focusable(true))
}

fn open(window: Binding, pane: Binding) -> Runtime<App> {
    let app = App { window, pane, pane_disabled: false, log: Vec::new(), offered: Cell::new(false) };
    let mut rt = Runtime::new(app, view, (200.0, 100.0), Env::new(false, 1.0)).with_keymap(Keymap::new().bind("ctrl+e", "copy"));
    rt.frame(0.0);
    focus(&mut rt, "field");
    rt
}

fn focus(rt: &mut Runtime<App>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, false));
    rt.frame(0.01);
}

fn press_shortcut(rt: &mut Runtime<App>) -> Vec<&'static str> {
    rt.key(KeyEvent { key: Key::Command('e'), mods: Mods { ctrl: true, ..Mods::default() } });
    rt.frame(0.01);
    std::mem::take(&mut rt.state.log)
}

fn dispatch(rt: &mut Runtime<App>) -> Vec<&'static str> {
    rt.update(|_, tx| tx.dispatch_action("copy"));
    rt.frame(0.01);
    std::mem::take(&mut rt.state.log)
}

/// Whether a menu, which asks while it is drawn, and a handler find the action available.
fn available(rt: &mut Runtime<App>) -> (bool, bool) {
    let in_handler = std::rc::Rc::new(Cell::new(false));
    let out = in_handler.clone();
    rt.update(move |_, tx| out.set(tx.can_run("copy")));
    rt.frame(0.01);
    (rt.state.offered.get(), in_handler.get())
}

#[test]
fn the_nearest_enabled_binding_runs_unless_a_blocking_one_is_nearer() {
    use Binding::*;
    for (window, pane, runs) in [
        (Enabled, Enabled, Some("pane")),
        (Enabled, Disabled, Some("window")),
        (Enabled, Blocking, None),
        (Blocking, Enabled, Some("pane")),
        (Disabled, Disabled, None),
    ] {
        let mut rt = open(window, pane);
        let case = format!("window {window:?}, pane {pane:?}");
        let runs: Vec<_> = runs.into_iter().collect();
        assert_eq!(dispatch(&mut rt), runs, "{case}, from code");
        assert_eq!(available(&mut rt), (!runs.is_empty(), !runs.is_empty()), "{case}, available");
        // The key goes on to the focused element only when no binding takes it.
        let from_key = if (window, pane) == (Disabled, Disabled) { vec!["key"] } else { runs };
        assert_eq!(press_shortcut(&mut rt), from_key, "{case}, from the shortcut");
    }
}

#[test]
fn a_binding_counts_only_while_the_focus_is_inside_its_element() {
    let mut rt = open(Binding::Enabled, Binding::Blocking);
    assert_eq!(available(&mut rt), (false, false));
    focus(&mut rt, "beside");
    assert_eq!(available(&mut rt), (true, true));
    assert_eq!(press_shortcut(&mut rt), ["window"]);
}

#[test]
fn a_menu_hears_that_a_binding_was_disabled() {
    let mut rt = open(Binding::Disabled, Binding::Enabled);
    assert_eq!(available(&mut rt), (true, true));
    rt.update(|s, _| s.pane = Binding::Disabled);
    rt.frame(0.01);
    assert_eq!(available(&mut rt), (false, false));
}

/// Rune skips the handlers of a disabled element.
#[test]
fn a_binding_on_a_disabled_element_does_not_count() {
    for (window, runs) in [(Binding::Enabled, vec!["window"]), (Binding::Disabled, vec![])] {
        let mut rt = open(window, Binding::Enabled);
        rt.update(|s, _| s.pane_disabled = true);
        rt.frame(0.01);
        assert_eq!(dispatch(&mut rt), runs, "window {window:?}");
        assert_eq!(available(&mut rt), (!runs.is_empty(), !runs.is_empty()), "window {window:?}");
    }
}

/// Not what a menu needs, but what Rune does today: it skips the handlers of a disabled element and still reads
/// its key context. `docs/actions.md` says so. If this fails, `can_run` may no longer need that exception.
#[test]
fn a_blocking_binding_on_a_disabled_element_hides_a_binding_that_runs() {
    let mut rt = open(Binding::Enabled, Binding::Blocking);
    rt.update(|s, _| s.pane_disabled = true);
    rt.frame(0.01);
    assert_eq!(dispatch(&mut rt), ["window"]);
    assert_eq!(available(&mut rt), (false, false));
}

#[test]
fn only_the_binding_that_was_asked_for_runs_also_when_two_actions_wait() {
    fn view(_: &Vec<&'static str>, _: &mut Cx<Vec<&'static str>>) -> El {
        ["one", "two"].into_iter().fold(col().size(100.0, 100.0), |el, id| el.bind_action(id, Binding::Enabled, move |ran: &mut Vec<_>, _| ran.push(id)))
            .child(el().key("field").size(50.0, 20.0).focusable(true))
    }
    let open = || {
        let mut rt = Runtime::new(vec![], view, (100.0, 100.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("field", false));
        rt.frame(0.01);
        rt
    };
    let (mut rt, mut other) = (open(), open());
    for (one, two, runs) in [(true, true, vec!["one", "two"]), (false, true, vec!["two"]), (true, false, vec!["one"]), (false, false, vec![])] {
        rt.update(move |s, tx| for (id, right) in [("one", one), ("two", two)] {
            let binding = if right { tx.running_binding(id).unwrap() } else { "another".into() };
            run_only(s, id, binding, tx);
        });
        for _ in 0..3 { rt.frame(0.01); }
        assert_eq!(std::mem::take(&mut rt.state), runs);
        // Plain starts of the same action beside it run.
        if !one {
            rt.update(|s, tx| { tx.dispatch_action("one"); run_only(s, "one", "another".into(), tx); tx.dispatch_action("two") });
            // Another window of the same thread has nothing to do with it.
            other.update(|_, tx| tx.dispatch_action("one"));
            other.frame(0.01);
            assert_eq!(std::mem::take(&mut other.state), ["one"]);
            for _ in 0..3 { rt.frame(0.01); }
            assert_eq!(std::mem::take(&mut rt.state), ["one", "two"]);
        }
        // A later start is free.
        rt.update(|_, tx| tx.dispatch_action("one"));
        for _ in 0..3 { rt.frame(0.01); }
        assert_eq!(std::mem::take(&mut rt.state), ["one"]);
    }
}
