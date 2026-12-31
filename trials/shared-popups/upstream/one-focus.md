Let the focus and the keys of a window go to its shared popups, also without a grab

## Goal

A search field in a popup, a dialog, or a completion list belongs to its window. A press on the field, or `tx.focus`, puts the focus in it, and then it gets the text that the person types. A click in the popup can also give the focus back to a field in the window.

## Gap

`PopupHost::open_shared` shares the app's state, but not the focus:

- `tx.focus(key)` in a handler of the window doesn't find an element in the popup, and a handler in the popup doesn't find one in the window. Nothing happens.
- A popup without a grab gets no keys. A click in its text field focuses the field, but the letters don't arrive. The window still has the focus of the system, and its keys go to its own focused element.

A grab isn't always the answer. It gives the popup the keys, but only while the popup is the topmost one. A popup that opens later than the press, or that must leave the first click outside to the window, can't rely on one.

The app can build the content a second time in its own window, hidden, and give that copy the focus. That works for a menu. It doesn't work for a text field: the caret and the input method are then those of the hidden copy.

## Request

Let the window and its shared popups have one focus:

1. `tx.focus(key)` finds the element in the window or in any of its shared popups.
2. While the focused element is in a shared popup and the window has the focus of the system, its keys, text and input method go to that element.

## Steps

Without a desktop: `cargo test`.

On a desktop, `cargo run`:

1. Press "Plain". It opens a popup without a grab. Click the text field in the popup and type `b`.
2. Press "focus-window" in the popup and type `c`.
3. Start again. Press "Grab", then "focus-window" in the popup, and type `c`.

## Expected

After step 1 the popup's field shows `b`. After steps 2 and 3 the window's field shows `c`.

## Actual

Step 1, the same on X11 and on Wayland. No text arrives anywhere:

```
popup opened, grab_attached = false
focus popup-field true          the click in the popup's field
                                type b: nothing
```

Steps 2 and 3, the same on X11 and on Wayland:

```
popup asks: focus window-field
                                type c: nothing, and no focus change
```

`cargo test`:

```
test tests::a_popup_focuses_its_own_field ... ok
test tests::a_key_in_the_window_reaches_the_open_popup ... FAILED
test tests::a_popup_handler_focuses_a_window_element ... FAILED
test tests::a_window_handler_focuses_a_popup_element ... FAILED
```

## Environment

Rune `dev` at `7dac7a870bb9a83b110a20db066ace985d8984e9`, Rust 1.99.1, Linux. X11: Xvfb with openbox. Wayland: GNOME Shell with `--headless`. Not measured on macOS or Windows.

## Repro

<details>
<summary>Cargo.toml</summary>

```toml
[package]
name = "shared-popup-probe"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "7dac7a870bb9a83b110a20db066ace985d8984e9" }

[profile.dev]
debug = false
incremental = false
```

</details>

<details>
<summary>src/main.rs</summary>

```rust
//! What a popup of `PopupHost::open_shared` shares with its window, and what it doesn't: the focus,
//! the keys, the size of its content, and a press outside it. Everything goes to stdout.
//!
//! The window has a text field and three buttons. "Grab" opens the popup with `PreferGrab`, "Plain"
//! without a grab, and "Later" opens it 1.5 s after the press, as the answer to a slow request does.
use rune::*;
use std::time::Duration;

#[derive(Default)]
struct State {
    host: PopupHost,
    popup: Option<PopupId>,
    window_text: TextEdit,
    popup_text: TextEdit,
    clicks: u32,
    later: Option<f64>,
}

fn button(key: &'static str, x: f32, y: f32) -> El {
    el().key(key).role("button").absolute(x, y).size(90.0, 30.0).fill(oklch(0.42, 0.03, 255.0)).focusable(true).child(text(key))
        .on_focus_change(move |_: &mut State, on: bool, _: &mut Tx| println!("focus {key} {on}"))
}
fn field(edit: &TextEdit, key: &'static str, x: f32, y: f32, get: fn(&mut State) -> &mut TextEdit) -> El {
    text_input(edit, TextStyle::new(14.0, 400.0)).key(key).single_line().absolute(x, y).size(150.0, 28.0).fill(oklch(0.18, 0.01, 255.0)).on_edit(get)
        .on_focus_change(move |_: &mut State, on: bool, _: &mut Tx| println!("focus {key} {on}"))
}

fn popup_view(s: &State, _: &mut Cx<State>) -> El {
    el().w_full().h_full().fill(oklch(0.30, 0.05, 150.0))
        .child(field(&s.popup_text, "popup-field", 10.0, 10.0, |s| &mut s.popup_text))
        .child(button("focus-window", 10.0, 50.0).on_press(|_: &mut State, tx: &mut Tx| { println!("popup asks: focus window-field"); tx.focus("window-field", true) }))
        .child(button("focus-popup-too", 110.0, 50.0).on_press(|_: &mut State, tx: &mut Tx| { println!("popup asks: focus popup-field"); tx.focus("popup-field", true) }))
}

fn open(s: &mut State, grab: PopupGrabPolicy) {
    let spec = PopupSpec::new(PopupPlacement::at_point(40.0, 100.0, (220.0, 100.0))).grab(grab)
        .dismiss_on_outside_click(std::env::var("PROBE_KEEP").is_err());
    match s.host.open_shared(&spec, popup_view) {
        PopupOutcome::Native(h) => { println!("popup opened, grab_attached = {}", h.grab_attached()); s.popup = Some(h.id()) }
        PopupOutcome::FallbackInWindow(why) => println!("popup refused: {why:?}"),
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    el().w_full().h_full().fill(oklch(0.25, 0.02, 255.0))
        .child(button("Grab", 10.0, 10.0).on_press(|s: &mut State, _: &mut Tx| open(s, PopupGrabPolicy::PreferGrab)))
        .child(button("Plain", 110.0, 10.0).on_press(|s: &mut State, _: &mut Tx| open(s, PopupGrabPolicy::None)))
        .child(button("Later", 210.0, 10.0).on_press(|s: &mut State, tx: &mut Tx| { s.later = Some(tx.clock() + 1.5); tx.wake_after(Duration::from_millis(1500)) }))
        .child(button("Count", 310.0, 10.0).on_press(|s: &mut State, _: &mut Tx| { s.clicks += 1; println!("Count: {}", s.clicks) }))
        .child(button("focus-popup", 310.0, 50.0).on_press(|_: &mut State, tx: &mut Tx| { println!("window asks: focus popup-field"); tx.focus("popup-field", true) }))
        .child(field(&s.window_text, "window-field", 10.0, 50.0, |s| &mut s.window_text))
}

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    if s.later.is_some_and(|at| at <= clock + 0.01) { s.later = None; open(s, PopupGrabPolicy::PreferGrab) }
    for note in s.host.poll_events() {
        match note {
            PopupNotification::Dismissed { reason, .. } => { println!("popup dismissed: {reason:?}"); s.popup = None }
            PopupNotification::Placed { rect, .. } => println!("popup placed {} {} {} {}", rect.x(), rect.y(), rect.width(), rect.height()),
            PopupNotification::RestoreParentFocus => println!("note RestoreParentFocus"),
            other => println!("note {other:?}"),
        }
    }
    thread_local! { static SAID: std::cell::RefCell<(String, String)> = Default::default() }
    let now = (s.window_text.text.to_string(), s.popup_text.text.to_string());
    if SAID.replace(now.clone()) != now { println!("text window {:?} popup {:?}", now.0, now.1) }
    let _ = s.host.schedule_retry_wake(tx);
    false
}

fn app() -> App<State> {
    let app = App::new(AppSpec { poll: Some(poll), ..AppSpec::new("popup repro", (420.0, 260.0), State::default, view) }).popup_host(|s| &mut s.host);
    let handle = app.handle();
    app.on_window(move |window| {
        let (window, wake) = (window.clone(), handle.clone());
        handle.update(move |s: &mut State, _| {
            s.host.bind_window(window);
            s.host.set_waker(move || wake.wake());
        });
    })
    .on_focus(|s: &mut State, on, _: &mut Tx| { println!("window focus {on}"); s.host.handle_parent_focus_changed(on) })
}

fn main() { app().run() }

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> Runtime<State> {
        let mut rt = app().headless_runtime((420.0, 260.0), Env::default());
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        rt.click("Grab");
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        rt
    }
    fn focused(rt: &Runtime<State>, key: &str) -> bool {
        let id = rt.state.popup.expect("a popup");
        rt.state.host.popup_elements(id).iter().chain(rt.elements().iter()).any(|e| e.key.as_deref() == Some(key) && e.focused)
    }

    #[test]
    fn a_popup_focuses_its_own_field() {
        let mut rt = started();
        let id = rt.state.popup.unwrap();
        rt.state.host.simulate_click_key(id, "focus-popup-too").unwrap();
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert!(focused(&rt, "popup-field"));
    }

    #[test]
    fn a_window_handler_focuses_a_popup_element() {
        let mut rt = started();
        rt.click("focus-popup");
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert!(focused(&rt, "popup-field"));
    }

    #[test]
    fn a_popup_handler_focuses_a_window_element() {
        let mut rt = started();
        let id = rt.state.popup.unwrap();
        rt.state.host.simulate_click_key(id, "focus-window").unwrap();
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert!(focused(&rt, "window-field"));
    }

    #[test]
    fn a_key_in_the_window_reaches_the_open_popup() {
        let mut rt = started();
        let id = rt.state.popup.unwrap();
        rt.state.host.simulate_click_key(id, "focus-popup-too").unwrap();
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        rt.key(KeyEvent { key: Key::Text("a".into()), mods: Mods::default() });
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.popup_text.text.to_string(), "a");
    }
}
```

</details>
