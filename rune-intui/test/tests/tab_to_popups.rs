//! Tab goes from the window to the controls of its popups that aren't focusable, and back, in the same order with both ways to show a popup.
use rune::{Align, AppSpec, Cx, El, Key, KeyEvent, Side, col};
use ruwel::dialog::{DialogSpec, closed, dialog_popups, dialog_view, opened};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};

/// How many controls the window and each open popup have.
struct App { ix: Ix, window: usize, popups: Vec<Option<usize>>, closes_on_tab: bool, dialog: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const TIP: PopupProperties = PopupProperties {
    focusable: false, dismiss_on_back_press: false, dismiss_on_click_outside: false, clipping_enabled: true,
    consume_pointer_input_outside: false, dismissed_by_content: false, modal: false,
};

fn controls(s: &App, of: &str, n: usize) -> El {
    let t = Theme::light();
    col().gap(4.0).children((0..n).map(|i| button(s, &t, format!("{of}{i}"), format!("{of} {i}"), ButtonKind::Outlined, true, |_: &mut App| {})))
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let mut root = col().w_full().h_full().fill(Theme::light().global_colors.panel_background)
        .on_key(|s: &mut App, e: &KeyEvent, _| { if s.closes_on_tab && e.key == Key::Tab { s.popups.clear() } false })
        .child(col().key("anchor").child(controls(s, "window", s.window)).w(90.0).h(70.0));
    let popups = |cx: &Cx<App>, anchor: &'static str| -> Vec<El> { ["a", "b"].into_iter().enumerate().filter_map(|(i, name)| {
        let n = s.popups.get(i).copied().flatten()?;
        let place = PopupPlacement::Anchored { anchor: anchor.into(), side: if i == 0 { Side::Right } else { Side::Bottom }, align: Align::Start, gap: 4.0 };
        Some(popup_view(s, cx, name, TIP, PopupHandlers::dismiss(|_: &mut App, _| {}), place, move |s, _| {
            col().w(100.0).h(80.0).fill(Theme::light().global_colors.panel_background).child(controls(s, name, n))
        }))
    }).collect() };
    if !s.dialog { root = root.children(popups(cx, "anchor")); return root }
    root.child(dialog_view(s, cx, &Theme::light(), DialogSpec::new("dlg", "Options", 150.0), |s: &mut App, tx| { s.dialog = false; closed(s, tx) },
            |s, _| col().key("in_dialog").child(controls(s, "dialog", 1)), |s, _| vec![button(s, &Theme::light(), "ok", "OK", ButtonKind::Outlined, true, |_: &mut App| {})]))
        .child(dialog_popups(cx, "dlg", || popups(cx, "in_dialog")))
}

fn open(connect: bool, window: usize, popups: &[Option<usize>]) -> Ui<App> {
    let popups = popups.to_vec();
    let start = || App { ix: Ix::default(), window: 0, popups: Vec::new(), closes_on_tab: false, dialog: false };
    let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (300.0, 260.0), start, view));
    let mut ui = TestWindow::new(300.0, 260.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
    ui.update(move |s, _| (s.window, s.popups) = (window, popups));
    ui
}

#[test]
fn tab_stops_at_the_same_controls_in_the_same_order() {
    let cases: [(usize, &[Option<usize>]); 7] = [(2, &[Some(2)]), (2, &[Some(0)]), (2, &[Some(2), Some(1)]), (1, &[Some(0), Some(2)]), (2, &[Some(1), Some(0)]), (0, &[Some(2)]), (0, &[Some(0)])];
    let stops = |connect: bool| cases.map(|(window, popups)| {
        ["tab", "shift+tab"].map(|keys| {
            let mut ui = open(connect, window, popups);
            let stops: Vec<_> = (0..7).map(|_| { ui.press(keys); ui.focused() }).collect();
            ui.check_accessibility();
            stops
        })
    });
    // The thread stays connected after the second one.
    let (patched, shared) = (stops(false), stops(true));
    for ((case, patched), shared) in cases.iter().zip(patched).zip(shared) { assert_eq!(shared, patched, "controls of the window and of the popups: {case:?}") }
}

/// The popups of a dialog: Tab in the dialog doesn't get to them, and Tab in one that got the focus some other way goes on.
#[test]
fn tab_in_a_dialog_with_popups_keeps_the_focus() {
    let cases: [(&[Option<usize>], &str); 6] = [(&[Some(2)], "dialog0"), (&[Some(2)], "a0"), (&[Some(2)], "a1"), (&[Some(1), Some(2)], "a0"), (&[Some(1), Some(2)], "b1"), (&[Some(0)], "ok")];
    let stops = |connect: bool| cases.map(|(popups, from)| {
        ["tab", "shift+tab"].map(|keys| {
            let mut ui = open(connect, 2, &[]);
            ui.update(|s, _| { s.dialog = true; opened(s, "dlg") });
            let popups = popups.to_vec();
            ui.update(move |s, _| s.popups = popups);
            ui.update(move |_, tx| tx.focus(from, true));
            assert_eq!(ui.focused().as_deref(), Some(from));
            (0..6).map(|_| { ui.press(keys); ui.focused() }).collect::<Vec<_>>()
        })
    });
    let (patched, shared) = (stops(false), stops(true));
    let bad: Vec<_> = cases.iter().zip(patched).zip(shared).filter(|((_, a), b)| a != b).map(|((case, a), b)| format!("{case:?}\n  {b:?} and not\n  {a:?}")).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The app closes the popup with the same Tab that goes to it. The focus is nowhere then, so the next Tab starts again.
#[test]
fn tab_starts_again_when_the_popup_closes_meanwhile() {
    for connect in [false, true] {
        for (keys, last, first) in [("tab", "window1", "window0"), ("shift+tab", "window0", "window1")] {
            let mut ui = open(connect, 2, &[Some(2)]);
            ui.update(move |s, tx| { s.closes_on_tab = true; tx.focus(last, true) });
            let stops = [keys; 2].map(|keys| { ui.press(keys); ui.focused() });
            assert_eq!(stops, [None, Some(first.to_owned())], "{keys}, connected: {connect}");
        }
    }
}

#[test]
fn a_popup_that_closes_takes_only_its_own_hover() {
    let hovered = |connect: bool| {
        let mut ui = open(connect, 2, &[Some(2), Some(1)]);
        ["a0", "b0", "window0"].map(|over| {
            ui.update(|s, _| s.popups = vec![Some(2), Some(1)]);
            ui.hover("a1");
            ui.hover(over);
            ui.update(|s, _| s.popups[0] = None);
            ui.rt.state.ix.hovered.clone()
        })
    };
    let (patched, shared) = (hovered(false), hovered(true));
    assert_eq!(shared, patched);
    assert_eq!(shared.map(|key| key.map(|key| key.to_string())), [None, Some("b0".to_owned()), Some("window0".to_owned())]);
}
