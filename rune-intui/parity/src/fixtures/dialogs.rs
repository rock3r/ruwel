//! Dialogs: the dialog shell (#492), the same layout as the Jewel oracle's `DialogsFixture.kt`. An
//! Open button opens `ruwel::dialog`, a modal native popup centred in the window, with a title, a
//! body text and three buttons; the Save button focuses itself when the dialog opens. An Other
//! button sits behind the dialog, to check that the content behind is inert. An Options button
//! opens a second dialog with a list combo box and a menu button, whose popups open over the dialog
//! and take the pointer and the keys (#662). Jewel has no dialog component, so the oracle builds the
//! same dialogs by hand from Jewel's `PopupContainer`. Scenarios: `scenarios/dialogs/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, dialog_popups, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, ComponentState, HasIx, Ix, ListComboBoxProps, ListComboState, Theme, button, list_combo_box, list_combo_box_popup, track_window_activation};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub open: bool,
    pub result: &'static str,
    pub other_clicks: u32,
    /// Whether the Options dialog is open.
    pub options: bool,
    pub list: ListComboState,
    pub menu: MenuButtonState,
    /// The Options dialog's menu items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The dialog's width, in points, with its padding.
pub const WIDTH: f32 = 300.0;
pub const BODY: &str = "Your changes will be lost if you close the file without saving.";

fn close(s: &mut State, how: &'static str, tx: &mut rune::Tx) { s.result = how; s.open = false; closed(s, tx) }
fn close_options(s: &mut State, tx: &mut rune::Tx) { s.options = false; closed(s, tx) }

/// The Options dialog's list combo box.
const COLOURS: &[&str] = &["Red", "Green", "Blue"];
const LIST: ListComboBoxProps<State> = ListComboBoxProps::new("opt_list", "opt_list_popup", true, COLOURS, |s| &s.list, |s| &mut s.list);
/// The Options dialog's width, in points, with its padding.
pub const OPTIONS_WIDTH: f32 = 260.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.palette.gray(14)).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let open = button(s, t, "dlg_open", "Open", ButtonKind::Outlined, true, |s: &mut State| { s.open = true; opened(s, "dlg") });
    let other = button(s, t, "dlg_other", "Other", ButtonKind::Outlined, true, |s: &mut State| s.other_clicks += 1);
    let options = button(s, t, "opt_open", "Options", ButtonKind::Outlined, true, |s: &mut State| { s.options = true; opened(s, "opt") });
    let mut root = track_window_activation::<State>(root.gap(8.0)).child(row().gap(100.0).child(open).child(other)).child(row().child(options));
    if s.open {
        let body = || col().key("dlg_body").label(BODY).w_full()
            .child(ruwel::wrapping::wrapping_text(&t.default_text_style, scale, BODY).color(t.content_color));
        let action = |key: &'static str, label: &'static str, kind: ButtonKind, how: &'static str| {
            ruwel::button::button_tx(s, t, key, label, kind, true, move |s: &mut State, tx: &mut rune::Tx| close(s, how, tx))
        };
        root = root.child(dialog(cx, t, DialogSpec::new("dlg", "Save changes?", WIDTH), |s: &mut State, tx| close(s, "escape", tx), body, || vec![
            action("dlg_discard", "Don't Save", ButtonKind::Outlined, "discard"),
            action("dlg_cancel", "Cancel", ButtonKind::Outlined, "cancel"),
            action("dlg_save", "Save", ButtonKind::Default, "save").autofocus(),
        ]));
    }
    if s.options { root = options_dialog(s, cx, t, root) }
    root
}

/// The Options dialog, and the popups its list combo box and its menu button open, attached with
/// `dialog_popups` so that they take the pointer and the keys.
fn options_dialog(s: &State, cx: &mut Cx<State>, t: &Theme, root: El) -> El {
    // The button and the field go in the dialog, so they are built in the dialog's popup scope, as
    // the body is.
    let menu = ruwel::interaction::in_popup_scope("opt", || MenuButton::new("opt_more", "More", |s: &State| &s.menu, |s: &mut State| &mut s.menu)
        .menu_key("opt_menu").container_key("opt_menu_box")
        .entries(vec![
            MenuEntry::Item(MenuItem::new("opt_first", "First", |s: &mut State| s.clicked.push("opt_first"))),
            MenuEntry::Item(MenuItem::new("opt_second", "Second", |s: &mut State| s.clicked.push("opt_second"))),
        ])
        .view(s, cx, t));
    let field = ruwel::interaction::in_popup_scope("opt", || list_combo_box(s, t, None, cx.env().scale, LIST).w(120.0));
    let body = || row().gap(8.0).center_y().child(field).child(menu.button);
    let close = || vec![ruwel::button::button_tx(s, t, "opt_close", "Close", ButtonKind::Default, true, close_options).autofocus()];
    let popups = || [s.list.open.then(|| list_combo_box_popup(s, cx, t, LIST)), menu.menu].into_iter().flatten().collect::<Vec<_>>();
    root.child(dialog(cx, t, DialogSpec::new("opt", "Options", OPTIONS_WIDTH), close_options, body, close))
        .child(dialog_popups(cx, "opt", popups))
}

impl Spec for State {
    const NAME: &'static str = "dialogs";
    const SIZE: (f32, f32) = (400.0, 260.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("open_hovered", |s| s.ix.forced = Some(("dlg_open".into(), ComponentState { hovered: true, ..Default::default() }))),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("dialog_shown".into(), self.open.into());
        into.insert("result".into(), self.result.into());
        into.insert("other_clicks".into(), self.other_clicks.into());
        into.insert("options_shown".into(), self.options.into());
        into.insert("list_selected".into(), self.list.selected.into());
        into.insert("list_open".into(), self.list.open.into());
        into.insert("menu_shown".into(), self.menu.open.into());
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};

    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }

    /// The dialog opens in the middle of the window, as a native popup, with Save focused and the
    /// Open button keeping its focus look; a click on the Other button behind it reaches nothing.
    #[test]
    fn the_dialog_opens_centred_and_modal() {
        let mut rt = runtime::<State>();
        click(&mut rt, "dlg_open");
        let els = rt.elements();
        let rect = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect;
        let d = rect("dlg");
        assert_eq!((d[0], d[2]), (50.0, WIDTH), "{d:?}");
        assert_eq!(d[1], ((260.0 - d[3]) / 2.0).floor());
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dlg_save"));
        assert!(rt.state.ix.state("dlg_open", true).focused);
        click(&mut rt, "dlg_other");
        assert_eq!((rt.state.other_clicks, rt.state.open), (0, true));
        let paints: Vec<String> = rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| p.name.clone()).collect();
        assert_eq!(paints, ["dlg"]);
    }

    /// The `popups_in_dialog` scenario (#662): the list combo box's list and the menu open over the
    /// Options dialog as native popups, and take the pointer and the keys as they do outside a dialog.
    /// Each step's observation, as the oracle records it.
    #[test]
    fn popups_in_the_options_dialog_take_input() {
        let sc: Value = serde_json::from_str(include_str!("../../../../scenarios/dialogs/popups_in_dialog.json")).unwrap();
        let obs = crate::tests::run::<State>(&sc);
        let at = |i: usize, k: &str| obs[i][k].clone();
        let row = |i: usize| (at(i, "options_shown"), at(i, "list_open"), at(i, "list_selected"), at(i, "menu_shown"));
        let t = Value::Bool(true);
        let f = Value::Bool(false);
        let n = |v: u64| Value::from(v);
        let expected = [
            (t.clone(), f.clone(), n(0), f.clone()), // the dialog opens
            (t.clone(), t.clone(), n(0), f.clone()), // a click opens the list
            (t.clone(), t.clone(), n(0), f.clone()), // the pointer onto Blue
            (t.clone(), t.clone(), n(0), f.clone()), // a move over Blue previews it
            (t.clone(), f.clone(), n(2), f.clone()), // a click picks Blue
            (t.clone(), t.clone(), n(2), f.clone()), // Space opens the list
            (t.clone(), t.clone(), n(1), f.clone()), // Up moves to Green
            (t.clone(), f.clone(), n(1), f.clone()), // Enter picks it
            (t.clone(), t.clone(), n(1), f.clone()), // Space opens the list
            (t.clone(), f.clone(), n(1), f.clone()), // Escape closes only the list
            (t.clone(), f.clone(), n(1), f.clone()), // Tab to More
            (t.clone(), f.clone(), n(1), t.clone()), // Space opens the menu
            (t.clone(), f.clone(), n(1), t.clone()), // the pointer on Second
            (t.clone(), f.clone(), n(1), f.clone()), // a click runs it
            (t.clone(), f.clone(), n(1), f.clone()), // the pointer onto the title
            (t.clone(), f.clone(), n(1), t.clone()), // Space opens the menu
            (t.clone(), f.clone(), n(1), t.clone()), // Down focuses First
            (t.clone(), f.clone(), n(1), f.clone()), // Enter runs it
            (t.clone(), f.clone(), n(1), t.clone()), // Space opens the menu
            (t.clone(), f.clone(), n(1), f.clone()), // Escape closes only the menu
            (f.clone(), f.clone(), n(1), f.clone()), // a second Escape closes the dialog
        ];
        let focus = |i: usize| at(i, "focused");
        assert_eq!((focus(10), focus(12), focus(13), focus(16), focus(19), focus(20)),
            (Value::from("opt_more"), Value::from("opt_second"), Value::from("opt_more"), Value::from("opt_first"), Value::from("opt_more"), Value::from("opt_open")));
        // The pointer is on a menu item only at the step that moves it onto Second.
        let hovered: Vec<usize> = (0..obs.len()).filter(|&i| at(i, "hovered").as_str().is_some_and(|h| h == "opt_first" || h == "opt_second")).collect();
        assert_eq!(hovered, [12]);
        for (i, e) in expected.iter().enumerate() { assert_eq!(&row(i), e, "step {i}: {}", obs[i]); }
        assert_eq!(at(20, "clicked"), serde_json::json!(["opt_second", "opt_first"]));
        assert_eq!(at(20, "other_clicks"), n(0));
    }
}
