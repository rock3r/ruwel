//! The dialog shell (#492, epic #8): a modal dialog in a native popup window, centred in the window.
//!
//! Jewel has no dialog component. A Jewel app builds one by hand from Compose's `Popup`: a
//! `PopupContainer` that is focusable and that a click outside does not close
//! (`PopupProperties(focusable = true, dismissOnClickOutside = false)`), placed in the middle of
//! the window by a position provider of its own, and a layer over the window's content that takes
//! every pointer event, so the content behind is inert. The `dialogs` parity fixture builds exactly
//! that in Jewel (`DialogsFixture.kt`), and this module is the same thing in one call.
//!
//! What the shell does, and where each rule comes from:
//!
//! - **It is a native popup window** (`ruwel::popup`), with the look of Jewel's `PopupContainer`
//!   (`PopupContainerStyle`: its background, its 8 pt corner, and the platform's border,
//!   `popup::native_border`). The system draws the window's shadow.
//! - **It is centred in the window**, as Compose's `Popup(alignment = Alignment.Center)` centres a
//!   popup in its parent: [`CentredInAnchor`] places it in the middle of the layer that fills the
//!   window, so an app needs no position provider of its own. The position is rounded down to
//!   whole points, as Jewel's `JDialogRenderer` rounds every popup window's.
//! - **The content behind is inert**: no hover, no press, no wheel, no focus
//!   (`PopupProperties::modal`, Rune's `El::modal`). A click outside the dialog does not close it.
//! - **It traps the focus.** It focuses its `El::autofocus` control when it opens, else its first
//!   control. Tab and Shift+Tab move the focus among its controls and wrap at the ends, as Compose
//!   moves the focus inside a popup's own focus owner. No key reaches the content behind.
//! - **Escape closes it** (`dismissOnBackPress`), unless a control in it takes Escape.
//! - **Enter presses the default button**, the one with Rune's `El::default_button`, from any
//!   control that has no use for Enter itself, as in IntelliJ's dialogs. A focused button takes Enter.
//! - **The focus goes back** to the control that had it before the dialog opened. That control
//!   keeps its focus look while the dialog is open, as in Jewel, where the main window never loses
//!   its focus to a popup.
//!
//! The chrome inside the container is Ruwel's, because Jewel has none: a title in the `h4` text
//! style, the body, and a row of buttons at the end, with the metrics below.
use super::popup::{self, PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties};
use super::{HasIx, Theme, UiKey};
use rune::{Cx, El, Tx, col, el, row};
use std::rc::Rc;

/// What a dialog passes to its popup: focusable, modal, closed by Escape and not by a click outside
/// (`PopupProperties(focusable = true, dismissOnClickOutside = false)` with the inert layer).
pub const DIALOG: PopupProperties = PopupProperties { modal: true, dismiss_on_click_outside: false, ..PopupProperties::FOCUSABLE };

/// The space between the container's edge and its content, in points.
pub const PADDING: f32 = 16.0;
/// The space between the title and the body, in points.
pub const TITLE_GAP: f32 = 12.0;
/// The space between the body and the row of buttons, in points.
pub const BUTTONS_GAP: f32 = 16.0;
/// The space between two buttons in the row, in points.
pub const BUTTON_GAP: f32 = 8.0;

/// A position provider that puts the popup in the middle of its anchor, as Compose's
/// `AlignmentOffsetPositionProvider` does for `Alignment.Center`. The dialog's anchor is the layer
/// that fills the window, so the dialog is centred in the window. On a screen smaller than the
/// dialog, it starts at the anchor's edge.
pub struct CentredInAnchor;
impl PopupPositionProvider for CentredInAnchor {
    fn calculate_position(&self, anchor: [f32; 4], _area: (f32, f32), _rtl: bool, content: (f32, f32)) -> (f32, f32) {
        (anchor[0] + ((anchor[2] - content.0) / 2.0).max(0.0), anchor[1] + ((anchor[3] - content.1) / 2.0).max(0.0))
    }
}

/// Records that the dialog keyed `key` opened. Call it from the handler that opens the dialog, as
/// for any focusable popup ([`popup::opened`]). The content behind is inert while the dialog is
/// open, so nothing behind it stays hovered.
pub fn opened<S: HasIx>(s: &mut S, key: impl Into<UiKey>) {
    popup::opened(s, key);
    let ix = s.ix_mut();
    ix.hover_behind = None;
    ix.hovered = None;
}

/// Records that the open dialog closed: a popup open over it, such as its menu, closes first
/// ([`popup::close_popups_over_modal`]), and the focus goes back to the control that had it before
/// ([`popup::closed_modal`]).
pub fn closed<S: HasIx>(s: &mut S, tx: &mut Tx) {
    popup::close_popups_over_modal(s, tx);
    popup::closed_modal(s, tx)
}

/// What a dialog is: its key, its title and its width in points, with its padding.
pub struct DialogSpec {
    pub key: UiKey,
    pub title: String,
    pub width: f32,
    around: Option<Around>,
}
type Around = Box<dyn FnOnce(El) -> El>;
impl DialogSpec {
    pub fn new(key: impl Into<UiKey>, title: impl Into<String>, width: f32) -> DialogSpec { DialogSpec { key: key.into(), title: title.into(), width, around: None } }
    /// Changes the element that holds everything in the dialog, its buttons too, for example to give it a key handler.
    /// The element that [`dialog`] returns is outside the modal part, so it gets no keys.
    pub fn around(self, change: impl FnOnce(El) -> El + 'static) -> DialogSpec { DialogSpec { around: Some(Box::new(change)), ..self } }
}

/// The dialog `spec.key`: a native popup window centred in the window, `spec.width` points wide,
/// with the title `spec.title` (keyed `<key>_title`), the body that `body` builds, and the row of buttons that
/// `buttons` builds, aligned to the end. Attach it at the window root, after everything it covers,
/// and keep it mounted only while the dialog is open, between [`opened`] and [`closed`].
/// `on_dismiss` runs on Escape; it should close the dialog and call [`closed`]. A button that
/// closes the dialog does the same. Give `El::default_button` to the button that Enter should press.
pub fn dialog<S: HasIx>(cx: &Cx<S>, t: &Theme, spec: DialogSpec, on_dismiss: impl Fn(&mut S, &mut Tx) + 'static,
                        body: impl FnOnce() -> El, buttons: impl FnOnce() -> Vec<El>) -> El {
    let DialogSpec { key, title, width, around } = spec;
    let style = &t.popup_container;
    let (m, c) = (&style.metrics, &style.colors);
    let corner = m.corner_size.resolve(width, 0.0);
    let border = popup::native_border(t);
    let scale = cx.env().scale;
    let title_key = format!("{key}_title");
    let handlers = PopupHandlers::dismiss(on_dismiss).label(title.clone());
    let content = move || {
        let title = col().key(title_key).label(title.clone())
            .child(super::wrapping::wrapping_text(&t.typography.h4_text_style, scale, title).color(t.content_color));
        let content = col().w(width).padding(PADDING).items_start().fill(c.background).radius(corner).border(border.0, border.1)
            .child(title)
            .child(el().h(TITLE_GAP))
            .child(body())
            .child(el().h(BUTTONS_GAP))
            .child(row().w_full().justify_end().gap(BUTTON_GAP).center_y().children(buttons()));
        match around { Some(change) => change(content), None => content }
    };
    // The anchor is the layer that fills the window under the popup (`popup::layer_key`): until it
    // is laid out, the dialog waits at the window's origin, and the view runs again in the same
    // commit once it is.
    popup::shared_layer(cx, key.clone(), DIALOG, handlers,
        PopupPlacement::Provider { anchor: popup::layer_key(&key).into(), provider: Rc::new(CentredInAnchor) }, content)
}

/// [`dialog`] for content that has to be built from the state of the moment, such as a text field. With Rune's own popup host
/// ([`super::shared_popup`]) the dialog's tree builds it, and `cx` is that tree's.
pub fn dialog_view<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, spec: DialogSpec, on_dismiss: impl Fn(&mut S, &mut Tx) + 'static,
                             body: impl Fn(&S, &Cx<S>) -> El + 'static, buttons: impl Fn(&S, &Cx<S>) -> Vec<El> + 'static) -> El {
    let DialogSpec { key, title, width, .. } = spec;
    let handlers = PopupHandlers::dismiss(on_dismiss).label(title.clone());
    let (t, title_key) = (t.clone(), format!("{key}_title"));
    popup::popup_view(s, cx, key.clone(), DIALOG, handlers, PopupPlacement::Provider { anchor: popup::layer_key(&key).into(), provider: Rc::new(CentredInAnchor) }, move |s, cx| {
        let (m, c, border) = (&t.popup_container.metrics, &t.popup_container.colors, popup::native_border(&t));
        col().w(width).padding(PADDING).items_start().fill(c.background).radius(m.corner_size.resolve(width, 0.0)).border(border.0, border.1)
            .child(col().key(title_key.clone()).label(title.clone()).child(super::wrapping::wrapping_text(&t.typography.h4_text_style, cx.env().scale, title.clone()).color(t.content_color)))
            .child(el().h(TITLE_GAP)).child(body(s, cx)).child(el().h(BUTTONS_GAP))
            .child(row().w_full().justify_end().gap(BUTTON_GAP).center_y().children(buttons(s, cx)))
    })
}

/// The popups that controls inside the dialog keyed `dialog` open, such as a combo box's list or a
/// menu, built by `popups`. Attach the element this returns at the window root, right after the
/// dialog, while the dialog is open. Build the popups inside `popups`: a popup that isn't focusable,
/// such as a combo box's list, then belongs to the dialog, and its controls take the hover. Each popup
/// takes the pointer and the keys as it does outside a dialog, and is a native popup window as always
/// ([`popup::child_popups`]). A popup that a control in the dialog opens and that is attached anywhere
/// else takes no input, because the dialog is modal.
///
/// ```ignore
/// root = root.child(dialog(cx, t, DialogSpec::new("dlg", "Options", 300.0), close, body, buttons))
///     .child(dialog_popups(cx, "dlg", || [s.list.open.then(|| list_combo_box_popup(s, cx, t, LIST)), menu.menu].into_iter().flatten().collect()));
/// ```
pub fn dialog_popups<S: HasIx>(cx: &Cx<S>, dialog: impl Into<UiKey>, popups: impl FnOnce() -> Vec<El>) -> El {
    popup::child_popups(cx, dialog, popups)
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dialog_popups_tests.rs"]
mod popups_tests;

#[cfg(test)]
#[path = "menu_dialog_focus_tests.rs"]
mod menu_focus_tests;
