//! The app that `tools/wayland/popup_check.py` types into, to check on a real compositor that a
//! native popup with loops in it lives, and that it keeps its letters (#927). See "Checking loops
//! and text on a Linux host" in `docs/POPUP_HOSTS.md`.
//!
//! `cargo run --example popup_check` opens a 420x320 pt window with a pulsing square, and a dialog
//! over it with a text field, whose caret blinks, and another square. Page Up closes the dialog and
//! opens it again, with a new popup surface. Page Down opens and closes a second popup over the
//! dialog, with a square of its own. Insert quits the app, with its popups open. The squares are `El::cycle` loops, which Rune steps without
//! painting the window again, as it steps the caret. (Ruwel's spinners paint each frame.)
//!
//! It prints `RECT <name> x y w h` for each part when it moves, in window points, and `TEXT <the
//! field's text>` when that changes. The script finds the window by the magenta square in its corner.
use std::cell::RefCell;
use std::collections::HashMap;

use rune::{AppSpec, Cx, Cycle, El, Key, KeyEvent, TextEdit, Transition, Tx, col, el, row, text};
use ruwel::dialog::{DialogSpec, closed, dialog, dialog_popups, opened};
use ruwel::{ButtonKind, HasIx, Ix, TextField, Theme, button};

#[derive(Default)]
struct State { ix: Ix, field: TextEdit, dialog: bool, over: bool }

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The parts whose places the script reads.
const PARTS: [&str; 8] = ["corner", "window_pulse", "dialog", "dialog_title", "label", "field", "dialog_pulse", "over_pulse"];

thread_local! { static PRINTED: RefCell<HashMap<&'static str, String>> = RefCell::default(); }

/// Prints `line` for `name` when it is not the last one printed for it.
fn print_once(name: &'static str, line: String) {
    PRINTED.with_borrow_mut(|p| if p.get(name) != Some(&line) { println!("{line}"); p.insert(name, line); });
}

fn on_key(s: &mut State, k: &KeyEvent, tx: &mut Tx) -> bool {
    match k.key {
        Key::PageUp if s.dialog => { (s.dialog, s.over) = (false, false); closed(s, tx) }
        Key::PageUp => { s.dialog = true; opened(s, "dialog") }
        Key::PageDown => s.over = s.dialog && !s.over,
        Key::Insert => tx.quit(),
        _ => return false,
    }
    true
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    for name in PARTS {
        if let Some([x, y, w, h]) = cx.layout(name) { print_once(name, format!("RECT {name} {x} {y} {w} {h}")); }
    }
    print_once("text", format!("TEXT {}", s.field.text));
    let pulse = |key: &'static str| el().key(key).size(16.0, 16.0).fill(t.content_color).a11y_hidden()
        .cycle(Cycle { period: 1.0, phase: 0.0, stops: &[(0.0, 1.0), (1.0, 0.2)], still: 1.0, fps: 30.0 });
    let root = col().w_full().h_full().fill(t.global_colors.panel_background);
    let root = ruwel::window_keys::on_window_key(cx, root, on_key)
        .child(el().key("corner").size(12.0, 12.0).fill(rune::color::hex("#FF00FF").expect("a colour")))
        .child(pulse("window_pulse"));
    if !s.dialog { return root }
    let body = || col().gap(8.0).w_full()
        .child(el().key("label").child(text("Describe the problem").color(t.content_color)))
        .child(TextField::new("field").on_edit(|s: &mut State| &mut s.field).view(s, t, &s.field).w(260.0).autofocus())
        .child(row().child(pulse("dialog_pulse")));
    let buttons = || vec![button(s, t, "send", "Send", ButtonKind::Default, true, |_: &mut State| {})];
    let over = || s.over.then(|| el().key("over").absolute(20.0, 240.0).size(160.0, 60.0).fill(rune::color::hex("#FFFFFF").expect("a colour"))
        .child(pulse("over_pulse")).native_popup("over").transition(Transition::none())).into_iter().collect();
    root.child(dialog(cx, t, DialogSpec::new("dialog", "Report a bug", 300.0), |_: &mut State, _| {}, body, buttons))
        .child(dialog_popups(cx, "dialog", over))
}

fn main() {
    ruwel::fonts::app(AppSpec::<State> {
        fonts: ruwel::fonts::JEWEL_FONTS,
        families: ruwel::fonts::FAMILIES,
        setup: Some(|s, _| { s.dialog = true; opened(s, "dialog") }),
        ..AppSpec::new("popup_check", (420.0, 320.0), State::default, view)
    }).run();
}
