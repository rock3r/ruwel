//! Dialogs: the dialog shell (#492), the same layout as the Jewel oracle's `DialogsFixture.kt`. An
//! Open button opens `ruwel::dialog`, a modal native popup centred in the window, with a title, a
//! body text and three buttons; the Save button focuses itself when the dialog opens. An Other
//! button sits behind the dialog, to check that the content behind is inert. Jewel has no dialog
//! component, so the oracle builds the same dialog by hand from Jewel's `PopupContainer`.
//! Scenarios: `scenarios/dialogs/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, opened};
use ruwel::{ButtonKind, ComponentState, HasIx, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub open: bool,
    pub result: &'static str,
    pub other_clicks: u32,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The dialog's width, in points, with its padding.
pub const WIDTH: f32 = 300.0;
pub const BODY: &str = "Your changes will be lost if you close the file without saving.";

fn close(s: &mut State, how: &'static str, tx: &mut rune::Tx) { s.result = how; s.open = false; closed(s, tx) }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.palette.gray(14)).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let open = button(s, t, "dlg_open", "Open", ButtonKind::Outlined, true, |s: &mut State| { s.open = true; opened(s, "dlg") });
    let other = button(s, t, "dlg_other", "Other", ButtonKind::Outlined, true, |s: &mut State| s.other_clicks += 1);
    let mut root = track_window_activation::<State>(root).child(row().gap(100.0).child(open).child(other));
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
    root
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
}
