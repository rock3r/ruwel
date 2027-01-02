//! Actions and shortcuts with a popup open. A popup is a tree of its own, so Rune finds there neither the window's actions nor its keymap.
use rune::{Align, AppSpec, Cx, El, Keymap, Side, Tx, col};
use ruwel::popup::{self, PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};

/// `before`: whether something is before the popup in the view.
struct App { ix: Ix, open: bool, before: bool, log: Vec<&'static str> }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const PROPS: PopupProperties = PopupProperties {
    focusable: true, dismiss_on_back_press: true, dismiss_on_click_outside: true, clipping_enabled: true,
    consume_pointer_input_outside: false, dismissed_by_content: false, modal: false,
};

/// A button that asks for the action `id`, and closes the popup if it is in one that `closes`.
fn asks(s: &App, key: &'static str, id: &'static str, closes: bool) -> El {
    button(s, &Theme::light(), key, key, ButtonKind::Outlined, true, |_: &mut App| {}).on_press(move |s: &mut App, tx: &mut Tx| {
        popup::dispatch_action(s, id, tx);
        if closes { close(s, tx) }
    })
}

fn close(s: &mut App, tx: &mut Tx) { s.open = false; popup::closed(s, tx) }

/// The pane and the window have a Copy each. The popup has a Paste of its own, as the window does.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let pane = col().key("pane").on_action_id("copy", |s: &mut App, _| { s.log.push("pane copy"); true })
        .child(button(s, &t, "field", "Field", ButtonKind::Outlined, true, |_: &mut App| {}).w(90.0));
    let root = col().w_full().h_full().fill(t.global_colors.panel_background)
        .on_action_id("copy", |s: &mut App, _| { s.log.push("window copy"); true })
        .on_action_id("paste", |s: &mut App, _| { s.log.push("window paste"); true })
        .child(pane);
    if !s.open { return root }
    let place = PopupPlacement::Anchored { anchor: "field".into(), side: Side::Bottom, align: Align::Start, gap: 4.0 };
    let root = if s.before { root.child(col()) } else { root };
    root.child(col().child(popup_view(s, cx, "popup", PROPS, PopupHandlers::dismiss(close), place, |s, _| {
        col().w(120.0).fill(Theme::light().global_colors.panel_background)
            .on_action_id("paste", |s: &mut App, _| { s.log.push("popup paste"); true })
            .child(asks(s, "copy", "copy", true)).child(asks(s, "stays", "copy", false)).child(asks(s, "paste", "paste", true))
            .child(button(s, &Theme::light(), "keys", "Keys", ButtonKind::Outlined, true, |_: &mut App| {})
                .on_press(|s: &mut App, tx: &mut Tx| popup::set_keymap(s, Keymap::new().bind("f8", "paste"), tx)))
    })))
}

/// The popup is open, and the focus is on the element keyed `focus`: in the window, or in the popup.
fn open(focus: &'static str) -> Ui<App> {
    let app = ruwel::fonts::app(AppSpec::new("Test", (300.0, 260.0), || App { ix: Ix::default(), open: false, before: false, log: Vec::new() }, view))
        .keymap(Keymap::new().bind("f6", "copy").bind("f7", "paste"));
    let mut ui = TestWindow::new(300.0, 260.0).open_app(app);
    ui.update(|_, tx| tx.focus("field", false));
    ui.update(|s, _| { s.open = true; popup::opened(s, "popup") });
    ui.update(move |_, tx| tx.focus(focus, false));
    ui
}

#[test]
fn an_action_of_a_popup_that_closes_runs_once_where_the_focus_goes_back_to() {
    for focus in ["field", "copy"] {
        for (button, runs) in [("copy", "pane copy"), ("paste", "window paste")] {
            let mut ui = open(focus);
            ui.click(button);
            assert_eq!((ui.rt.state.log.as_slice(), ui.focused().as_deref()), (&[runs][..], Some("field")), "{button} with the focus on {focus}");
        }
    }
}

/// What is under an open popup does nothing for it, as under a dialog.
#[test]
fn an_action_of_a_popup_that_stays_open_is_looked_for_in_the_popup() {
    let mut ui = open("copy");
    ui.click("stays");
    assert_eq!(ui.rt.state.log, [""; 0]);
    ui.press("f6");
    assert_eq!(ui.rt.state.log, [""; 0]);
    ui.press("f7");
    assert_eq!(ui.rt.state.log, ["popup paste"]);
}

#[test]
fn a_keymap_set_in_a_popup_is_the_windows_and_the_popups() {
    let mut ui = open("copy");
    ui.click("keys");
    ui.press("f7");
    assert_eq!(ui.rt.state.log, [""; 0], "the old shortcut, in the popup");
    ui.press("f8");
    assert_eq!(std::mem::take(&mut ui.rt.state.log), ["popup paste"]);
    ui.update(close);
    ui.press("f7");
    assert_eq!(ui.rt.state.log, [""; 0], "the old shortcut, in the window");
    ui.press("f8");
    assert_eq!(ui.rt.state.log, ["window paste"]);
}

/// An element without a key that goes moves the ones after it, and Rune makes those anew. The popup in one of them stays open.
#[test]
fn an_action_runs_in_a_popup_that_moved_in_the_view() {
    let mut ui = open("copy");
    ui.update(|s, _| s.before = true);
    ui.update(|s, _| s.before = false);
    ui.update(|_, tx| tx.focus("copy", false));
    ui.update(|s, tx| popup::dispatch_action(s, "paste", tx));
    assert_eq!(ui.rt.state.log, ["popup paste"]);
}
