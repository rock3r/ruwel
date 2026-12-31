//! What a handler in the window reaches in a popup of `PopupHost::open_shared`: `Tx::focus` finds an element there, but
//! `Tx::focus_next_in` and `Tx::scroll_to_y` don't. `cargo test --bin reach` shows it without a desktop.
//!
//! A screen reader doesn't hear of the focus in the popup either: `../screen_reader.py reach` shows it on X11.
use rune::*;

#[derive(Default)]
struct State { host: PopupHost, popup: Option<PopupId> }

fn popup_view(_: &State, _: &mut Cx<State>) -> El {
    el().key("scope").w_full().h_full()
        .child(col().key("list").absolute(0.0, 0.0).size(100.0, 50.0).scroll(ScrollSpec::default()).children((0..20).map(|n| el().key(format!("row {n}")).h(20.0).w_full())))
        .child(el().key("in-popup").absolute(0.0, 60.0).size(50.0, 20.0).role("button").label("in-popup").focusable(true))
}

fn button(key: &'static str, y: f32, f: fn(&mut State, &mut Tx)) -> El { el().key(key).role("button").absolute(10.0, y).size(90.0, 30.0).focusable(true).child(text(key)).on_press(f) }

fn view(_: &State, _: &mut Cx<State>) -> El {
    el().w_full().h_full()
        .child(el().absolute(0.0, 0.0).size(12.0, 12.0).fill(Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 }))
        .child(button("open", 10.0, |s, _| {
            if let PopupOutcome::Native(h) = s.host.open_shared(&PopupSpec::new(PopupPlacement::at_point(200.0, 10.0, (100.0, 100.0))), popup_view) { s.popup = Some(h.id()) }
        }))
        .child(button("focus", 50.0, |_, tx| tx.focus("in-popup", true)))
        .child(button("step", 90.0, |_, tx| tx.focus_next_in("scope", true)))
        .child(button("scroll", 130.0, |_, tx| tx.scroll_to_y("list", 100.0)))
}

fn app() -> App<State> {
    let app = App::new(AppSpec::new("reach", (420.0, 260.0), State::default, view)).popup_host(|s| &mut s.host);
    let handle = app.handle();
    app.on_window(move |window| {
        let (window, wake) = (window.clone(), handle.clone());
        handle.update(move |s: &mut State, _| { s.host.bind_window(window); s.host.set_waker(move || wake.wake()) });
    })
}

fn main() {
    println!("RECT open 10 10 90 30\nRECT focus 10 50 90 30");
    app().run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(button: &str) -> (bool, f32) {
        let mut rt = app().headless_runtime((420.0, 260.0), Env::default());
        for b in ["open", button] { for _ in 0..5 { rt.frame(1.0 / 60.0); } rt.click(b); }
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        let id = rt.state.popup.expect("a popup");
        let all = rt.state.host.popup_elements(id);
        let get = |k: &str| all.iter().find(|e| e.key.as_deref() == Some(k)).expect("an element");
        // A list's offset shows in what it scrolls.
        (get("in-popup").focused, get("row 5").scrolled[1])
    }

    #[test]
    fn focus_reaches_the_popup() { assert!(after("focus").0) }
    #[test]
    fn focus_next_in_reaches_the_popup() { assert!(after("step").0) }
    #[test]
    fn scroll_to_y_reaches_the_popup() { assert_eq!(after("scroll").1, 100.0) }
}
