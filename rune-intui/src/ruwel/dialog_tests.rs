//! The dialog shell's tests (#492). The headless runtime stands in for a native host
//! (`fonts::runtime` calls `popup::headless_host`).
use super::*;
use crate::ruwel::{ButtonKind, Ix, Theme, button, button::button_tx};
use rune::{Env, Key, KeyEvent, Mods, Runtime, col, row};

#[derive(Default)]
struct St { ix: Ix, open: bool, behind: u32, saved: u32, dismissed: u32, wheel: u32 }
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn close(s: &mut St, tx: &mut Tx) { s.open = false; closed(s, tx) }

/// An Open button and a Behind button on a 400 × 300 window, and a 300 pt dialog with three
/// buttons, the last of which focuses itself when the dialog opens.
fn view(s: &St, cx: &mut Cx<St>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().padding(16.0).on_wheel(|s: &mut St, _, _| { s.wheel += 1; true })
        .child(row().gap(100.0)
            .child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "dlg") }))
            .child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut St| s.behind += 1)));
    if s.open {
        root = root.child(dialog(cx, t, DialogSpec::new("dlg", "Save changes?", 300.0), |s: &mut St, tx| { s.dismissed += 1; close(s, tx) },
            || col().key("dlg_body").w_full().h(20.0),
            || vec![
                button_tx(s, t, "dlg_discard", "Discard", ButtonKind::Outlined, true, close),
                button_tx(s, t, "dlg_cancel", "Cancel", ButtonKind::Outlined, true, close),
                button_tx(s, t, "dlg_save", "Save", ButtonKind::Default, true, |s: &mut St, tx: &mut Tx| { s.saved += 1; close(s, tx) }).autofocus(),
            ]));
    }
    root
}

fn runtime() -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (400.0, 300.0), Env::new(false, 2.0));
    settle(&mut rt);
    rt
}
fn settle<T>(rt: &mut Runtime<T>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
fn click(rt: &mut Runtime<St>, k: &str) {
    let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
    rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
}
fn key(rt: &mut Runtime<St>, k: Key, shift: bool) {
    let mods = Mods { shift, ..Mods::default() };
    rt.key(KeyEvent { key: k.clone(), mods }); rt.key_up(KeyEvent { key: k, mods }); settle(rt);
}
fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }
fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no element {k}")).rect }

/// The dialog is a native popup window, centred in the window and rounded down to whole points,
/// with its title, body and buttons inside it.
#[test]
fn the_dialog_is_a_native_popup_centred_in_the_window() {
    let mut rt = runtime();
    click(&mut rt, "open");
    let d = rect(&rt, "dlg");
    assert_eq!(d[2], 300.0);
    assert_eq!((d[0], d[1]), (((400.0 - d[2]) / 2.0).floor(), ((300.0 - d[3]) / 2.0).floor()), "{d:?}");
    let paints: Vec<(String, [f32; 4])> = rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| (p.name.clone(), p.rect)).collect();
    assert_eq!(paints, vec![("dlg".to_string(), d)], "one native popup, at the dialog's rect");
    let inside = |k: &str| { let r = rect(&rt, k); r[0] >= d[0] && r[1] >= d[1] && r[0] + r[2] <= d[0] + d[2] && r[1] + r[3] <= d[1] + d[3] };
    for k in ["dlg_title", "dlg_body", "dlg_discard", "dlg_cancel", "dlg_save"] { assert!(inside(k), "{k} is inside the dialog"); }
    let (title, body, save) = (rect(&rt, "dlg_title"), rect(&rt, "dlg_body"), rect(&rt, "dlg_save"));
    assert_eq!((title[0], title[1]), (d[0] + PADDING, d[1] + PADDING), "the title is at the padding");
    assert_eq!(body[1], title[1] + title[3] + TITLE_GAP);
    assert_eq!(save[1], body[1] + body[3] + BUTTONS_GAP);
    assert_eq!(save[0] + save[2], d[0] + d[2] - PADDING, "the buttons end at the padding");
}

/// A screen reader says the title when the focus goes into the dialog.
#[test]
fn the_dialog_has_its_title_as_its_name() {
    use crate::ruwel::AccessibilityValue;
    fn dialogs(node: &serde_json::Value, found: &mut Vec<String>) {
        let text = |field: &str| node.get(field).and_then(|value| value.as_str()).unwrap_or_default();
        if text("role") == "dialog" { found.push(text("name").to_owned()) }
        for child in node.get("children").and_then(|children| children.as_array()).into_iter().flatten() { dialogs(child, found) }
    }
    let mut rt = runtime();
    click(&mut rt, "open");
    let mut found = vec![];
    dialogs(&rt.accessibility_value(), &mut found);
    assert_eq!(found, ["Save changes?"]);
}

/// The dialog focuses its `autofocus` control when it opens, Tab and Shift+Tab move the focus among
/// its controls and wrap at the ends, and nothing behind it takes the focus. The Open button keeps
/// its focus look meanwhile.
#[test]
fn the_dialog_traps_the_focus() {
    let mut rt = runtime();
    click(&mut rt, "open");
    assert_eq!(focused(&rt).as_deref(), Some("dlg_save"), "the autofocus control");
    assert!(rt.state.ix.state("open", true).focused, "the Open button keeps its focus look");
    let mut seen = vec![];
    for _ in 0..4 { key(&mut rt, Key::Tab, false); seen.push(focused(&rt).unwrap_or_default()); }
    assert_eq!(seen, ["dlg_discard", "dlg_cancel", "dlg_save", "dlg_discard"], "Tab wraps inside the dialog");
    key(&mut rt, Key::Tab, true);
    assert_eq!(focused(&rt).as_deref(), Some("dlg_save"), "Shift+Tab wraps back");
    key(&mut rt, Key::Tab, true);
    assert_eq!(focused(&rt).as_deref(), Some("dlg_cancel"));
    assert!(rt.state.open);
}

/// Escape closes the dialog, once, and the focus goes back to the Open button.
#[test]
fn escape_closes_the_dialog_and_gives_the_focus_back() {
    let mut rt = runtime();
    click(&mut rt, "open");
    key(&mut rt, Key::Tab, false);
    key(&mut rt, Key::Escape, false);
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 1));
    assert!(rt.find("dlg").is_none());
    assert!(rt.popup_paints().iter().all(|p| p.exiting), "no native popup is left");
    assert_eq!(focused(&rt).as_deref(), Some("open"));
    assert_eq!(rt.state.ix.focused.as_deref(), Some("open"));
}

/// The content behind is inert: a click on it reaches nothing and leaves the dialog open, the
/// pointer on it hovers nothing, and the wheel over it scrolls nothing.
#[test]
fn the_content_behind_is_inert() {
    let mut rt = runtime();
    click(&mut rt, "open");
    click(&mut rt, "behind");
    assert_eq!((rt.state.behind, rt.state.open), (0, true));
    assert_eq!(rt.state.ix.hovered, None, "nothing behind is hovered");
    assert_eq!(focused(&rt).as_deref(), Some("dlg_save"), "the focus stays in the dialog");
    let (x, y) = rt.find("behind").unwrap();
    rt.pointer_move(x, y);
    rt.wheel_xy(x, y, 0.0, -10.0);
    settle(&mut rt);
    assert_eq!(rt.state.wheel, 0);
    key(&mut rt, Key::Text(" ".into()), false);
    assert_eq!(rt.state.saved, 1, "Space presses the focused Save button");
    assert!(!rt.state.open);
    assert_eq!(rt.state.behind, 0);
    click(&mut rt, "behind");
    assert_eq!(rt.state.behind, 1, "the content behind takes presses again once the dialog is closed");
}

/// A click in the dialog reaches its button, which closes it; the focus goes back to the Open
/// button.
#[test]
fn a_button_in_the_dialog_takes_its_click() {
    let mut rt = runtime();
    click(&mut rt, "open");
    click(&mut rt, "dlg_cancel");
    assert!(!rt.state.open);
    assert_eq!((rt.state.saved, rt.state.dismissed), (0, 0));
    settle(&mut rt);
    assert_eq!(rt.state.ix.focused.as_deref(), Some("open"));
}

/// The dialog's properties: focusable and modal, closed by Escape and not by a click outside, so
/// Rune leaves a press outside it to the window, where the content is inert.
#[test]
fn the_dialog_is_focusable_and_modal() {
    assert_eq!((DIALOG.focusable, DIALOG.modal, DIALOG.dismiss_on_back_press, DIALOG.dismiss_on_click_outside), (true, true, true, false));
    assert_eq!((PopupProperties::FOCUSABLE.modal, PopupProperties::NOT_FOCUSABLE.modal), (false, false));
    assert_eq!(CentredInAnchor.calculate_position([10.0, 20.0, 400.0, 300.0], (1000.0, 1000.0), false, (200.0, 100.0)), (110.0, 120.0));
    assert_eq!(CentredInAnchor.calculate_position([10.0, 20.0, 100.0, 50.0], (1000.0, 1000.0), false, (200.0, 100.0)), (10.0, 20.0));
}
