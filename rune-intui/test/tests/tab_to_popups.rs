//! Tab goes from the window to the controls of its popups that aren't focusable, and back, in the same order with both ways to show a popup.
use rune::{Align, AppSpec, Cx, El, Key, KeyEvent, Mods, Side, col};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};

/// How many controls the window and each open popup have.
struct App { ix: Ix, window: usize, popups: Vec<Option<usize>> }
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
        .child(col().key("anchor").child(controls(s, "window", s.window)).w(90.0).h(70.0));
    for (i, name) in ["a", "b"].into_iter().enumerate() {
        let Some(n) = s.popups.get(i).copied().flatten() else { continue };
        let place = PopupPlacement::Anchored { anchor: "anchor".into(), side: if i == 0 { Side::Right } else { Side::Bottom }, align: Align::Start, gap: 4.0 };
        root = root.child(popup_view(s, cx, name, TIP, PopupHandlers::dismiss(|_: &mut App, _| {}), place, move |s, _| {
            col().w(100.0).h(80.0).fill(Theme::light().global_colors.panel_background).child(controls(s, name, n))
        }));
    }
    root
}

fn open(connect: bool, window: usize, popups: &[Option<usize>]) -> Ui<App> {
    let popups = popups.to_vec();
    let start = || App { ix: Ix::default(), window: 0, popups: Vec::new() };
    let app = ruwel::fonts::app(AppSpec::new("Test", (300.0, 260.0), start, view));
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

/// The popup closes after the key, before the focus got to its control.
#[test]
fn tab_goes_on_in_the_window_when_the_popup_closes_meanwhile() {
    for frames in 0..6 {
        for (shift, last, first) in [(false, "window1", "window0"), (true, "window0", "window1")] {
            let mut ui = open(true, 2, &[Some(2)]);
            ui.update(move |_, tx| tx.focus(last, true));
            ui.rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } });
            for _ in 0..frames { ui.rt.frame(1.0 / 60.0); }
            ui.update(|s, _| s.popups.clear());
            let now = ui.focused();
            // In the popup already, the focus goes with it. So the next Tab starts at the window's first control.
            if now.is_none() { ui.press(if shift { "shift+tab" } else { "tab" }) }
            assert_eq!(ui.focused().as_deref(), Some(first), "after {frames} frames, shift: {shift}, the focus was on {now:?}");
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
