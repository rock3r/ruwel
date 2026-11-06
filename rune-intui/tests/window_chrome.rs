//! Checks the Rune behaviour that a Ruwel title bar on Windows and Linux relies on (issue #39).
//! Needs `rune-window-chrome.patch` applied to `vendor/rune`:
//! `cargo test --features window-chrome-patch --test window_chrome`.
#![cfg(feature = "window-chrome-patch")]

use rune::{Cursor, Cx, El, Env, Runtime, TitlebarAction, WindowEdge, col, el, row};

#[derive(Default)]
struct State { pressed: u32, menus: u32 }

/// A 200 × 200 window: a north resize edge, a 40 dp bar with a button and an element with its own
/// context menu, and a south-east corner with its own cursor.
fn view(_: &State, _: &mut Cx<State>) -> El {
    col().size(200.0, 200.0)
        .child(el().key("top").size(200.0, 4.0).window_resize(WindowEdge::North))
        .child(row().key("bar").size(200.0, 40.0).window_drag()
            .child(el().key("button").size(40.0, 40.0).on_press(|s: &mut State| s.pressed += 1))
            .child(el().key("menu").size(40.0, 40.0).on_secondary_press(|s: &mut State, _, _| s.menus += 1)))
        .child(el().key("corner").size(8.0, 8.0).window_resize(WindowEdge::SouthEast).cursor(Cursor::Crosshair))
}

fn runtime() -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (200.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, x: f32, y: f32) -> Option<TitlebarAction> {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    let action = rt.take_titlebar_action();
    rt.pointer_up(x, y);
    action
}

fn secondary(rt: &mut Runtime<State>, x: f32, y: f32) -> Option<TitlebarAction> {
    rt.pointer_move(x, y);
    rt.secondary_down(x, y);
    let action = rt.take_titlebar_action();
    rt.secondary_up(x, y);
    action
}

#[test]
fn resize_edges_ask_the_shell_to_resize_from_their_edge() {
    let mut rt = runtime();
    assert_eq!(press(&mut rt, 100.0, 2.0), Some(TitlebarAction::Resize(WindowEdge::North)));
    assert_eq!(press(&mut rt, 4.0, 48.0), Some(TitlebarAction::Resize(WindowEdge::SouthEast)));
    assert_eq!(press(&mut rt, 150.0, 20.0), Some(TitlebarAction::Drag), "the bar still drags");
    assert_eq!(press(&mut rt, 20.0, 20.0), None, "a button in the bar keeps its press");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.pressed, 1);
}

#[test]
fn resize_edges_show_their_cursor_unless_they_set_one() {
    let mut rt = runtime();
    rt.pointer_move(100.0, 2.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.cursor(), Cursor::WindowResize(WindowEdge::North));
    rt.pointer_move(4.0, 48.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.cursor(), Cursor::Crosshair);
}

#[test]
fn a_secondary_press_on_empty_bar_space_opens_the_window_menu() {
    let mut rt = runtime();
    assert_eq!(secondary(&mut rt, 150.0, 20.0), Some(TitlebarAction::WindowMenu));
    assert_eq!(secondary(&mut rt, 20.0, 20.0), None, "a button is not empty space");
    assert_eq!(secondary(&mut rt, 60.0, 20.0), None, "the app's own context menu wins");
    assert_eq!(secondary(&mut rt, 100.0, 120.0), None, "outside the bar");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menus, 1);
}

#[test]
fn the_view_reads_the_maximized_state_and_reruns_when_it_changes() {
    fn view(_: &u32, cx: &mut Cx<u32>) -> El {
        let key = if cx.window_maximized() { "restore" } else { "maximize" };
        col().size(200.0, 200.0)
            .child(el().key(key).size(40.0, 40.0).on_press_tx(|s: &mut u32, tx| { *s += 1; tx.toggle_maximize() }))
    }
    let mut rt = Runtime::new(0u32, view, (200.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.presented("maximize").is_some());
    rt.pointer_move(20.0, 20.0);
    rt.pointer_down(20.0, 20.0);
    rt.pointer_up(20.0, 20.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state, 1, "a handler can ask to toggle maximise");
    rt.set_window_maximized(true);
    rt.frame(1.0 / 60.0);
    assert!(rt.presented("restore").is_some(), "the view re-ran with the new state");
    for _ in 0..60 { rt.frame(1.0 / 60.0); }
    assert!(rt.presented("maximize").is_none(), "the old button is gone once its exit settles");
}
