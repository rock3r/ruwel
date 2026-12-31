//! An app's own `on_window_focus` and `on_pointer_move_local` on the element that
//! `track_window_activation` wires, set before it, or after it with `chain_on_window_focus` and
//! `chain_on_pointer_move_local` (#561): `Ix` keeps following the window's activation and the
//! app's handlers run too, as with hover and focus handlers (#488).
use super::{ButtonKind, ChainHandlers, HasIx, Ix, Theme, button, title_bar::title_bar, track_window_activation};
use rune::{Color, El, PointerEvent, Tx};

#[derive(Default)]
struct App { ix: Ix, app_first: bool, window: Vec<bool>, moves: u32 }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, _: &mut rune::Cx<App>) -> El {
    let window = |s: &mut App, active: bool, _: &mut Tx| s.window.push(active);
    let moved = |s: &mut App, _: PointerEvent, tx: &mut Tx| { s.moves += 1; tx.live_only() };
    // A real control and a title bar, which read `Ix` as an app's controls do.
    let t = Theme::light();
    let root = rune::col().key("root").w_full().h_full()
        .child(title_bar(&t, "title", s.ix.window_active, None, |_| rune::el()))
        .child(button(s, &t, "b", "OK", ButtonKind::Default, true, |_: &mut App| {}));
    if s.app_first {
        track_window_activation::<App>(root.on_window_focus(window).on_pointer_move_local(moved))
    } else {
        track_window_activation::<App>(root).chain_on_window_focus(window).chain_on_pointer_move_local(moved)
    }
}

/// Deactivates and activates the window, then hovers a button, deactivates the window and moves the
/// pointer off the button. Checks what `Ix`, the app's handlers, the button and the title bar saw.
fn activation_both_ways(app_first: bool) {
    let t = Theme::light();
    let mut rt = super::fonts::runtime(App { app_first, ix: Ix::tracking_activation(), ..Default::default() }, view, (300.0, 150.0), rune::Env::new(false, 2.0));
    rt.frame(0.0);
    let frames = |rt: &mut rune::Runtime<App>| for _ in 0..3 { rt.frame(1.0 / 60.0); };
    rt.window_focus(false);
    frames(&mut rt);
    assert!(!rt.state.ix.window_active, "app_first {app_first}: Ix sees the window go inactive");
    rt.window_focus(true);
    frames(&mut rt);
    assert!(rt.state.ix.window_active, "app_first {app_first}: Ix sees the window become active");
    assert_eq!(rt.state.window, [false, true], "app_first {app_first}: the app's window focus handler runs");
    assert_eq!(fill(&rt, "title"), t.title_bar.colors.background, "app_first {app_first}: an active window's title bar");
    // The pointer hovers the button, then the window loses its focus. The button keeps its hover,
    // as in Compose, until the pointer moves.
    let (x, y) = rt.find("b").expect("the button");
    rt.pointer_move(x, y);
    frames(&mut rt);
    let (hovered, plain) = (t.button.default.colors.background_hovered, t.button.default.colors.background);
    assert_eq!(Some(fill(&rt, "b")), hovered, "app_first {app_first}: the hovered button's fill");
    rt.window_focus(false);
    frames(&mut rt);
    assert!(rt.state.ix.hover_kept, "app_first {app_first}: Ix keeps the hover of an inactive window");
    assert_eq!(Some(fill(&rt, "b")), hovered, "app_first {app_first}: the button keeps its hovered fill");
    assert_eq!(fill(&rt, "title"), t.title_bar.colors.inactive_background, "app_first {app_first}: an inactive window's title bar");
    // A move off the button ends the kept hover.
    rt.pointer_move(x, y + 40.0);
    frames(&mut rt);
    assert!(!rt.state.ix.hover_kept && rt.state.ix.hovered.is_none(), "app_first {app_first}: a move ends the kept hover");
    assert_eq!(Some(fill(&rt, "b")), plain, "app_first {app_first}: the button's fill goes back to the default");
    assert!(rt.state.moves > 0, "app_first {app_first}: the app's pointer move handler runs");
    rt.window_focus(true);
    frames(&mut rt);
    assert_eq!(fill(&rt, "title"), t.title_bar.colors.background, "app_first {app_first}: the title bar of the window active again");
    assert_eq!(rt.state.window, [false, true, false, true], "app_first {app_first}: the app's window focus handler runs each time");
}

/// The drawn fill of the element keyed `key`.
fn fill(rt: &rune::Runtime<App>, key: &str) -> Color {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no element {key}")).fill
}

#[test]
fn app_handlers_set_before_track_window_activation_run_with_it() { activation_both_ways(true) }

#[test]
fn app_handlers_set_after_track_window_activation_run_with_it() { activation_both_ways(false) }

/// A pointer that leaves the button one frame before the window loses its focus has left it. Only a leave that the loss
/// itself causes keeps the hover, and Rune reports that one in the same frame.
#[test]
fn a_leave_in_the_frame_before_the_window_goes_inactive_stays_a_leave() {
    let mut rt = super::fonts::runtime(App { ix: Ix::tracking_activation(), ..Default::default() }, view, (300.0, 150.0), rune::Env::new(false, 2.0));
    rt.frame(0.0);
    let (x, y) = rt.find("b").expect("the button");
    rt.pointer_move(x, y);
    for _ in 0..3 { rt.frame(1.0 / 60.0); }
    assert_eq!(rt.state.ix.hovered.as_deref(), Some("b"));
    rt.pointer_leave();
    rt.frame(1.0 / 60.0);
    rt.window_focus(false);
    for _ in 0..3 { rt.frame(1.0 / 60.0); }
    assert!(!rt.state.ix.hover_kept && rt.state.ix.hovered.is_none());
}
