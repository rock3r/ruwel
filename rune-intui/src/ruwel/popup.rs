//! The popup host (#389, epic #8): every Ruwel component's popup is a native popup window. Popup
//! menus and submenus, context menus, combo box lists, tooltips, Got It balloons and the speed
//! search's input all open through [`popup_layer`] (the speed search through [`native_root`]),
//! which draws the popup on a surface of its own with Rune's native popup API
//! (`rune::runtime::popup_api`, docs/POPUP_HOSTS.md). No Ruwel component draws a popup inside its
//! window, and nothing switches them to that: a native popup that cannot open is a bug to fix.
//! [`super::in_window_popup`] keeps the in-window popup as a separate primitive, for an app's own
//! special cases only. It is not recommended, and no Ruwel component uses it.
//!
//! The popup's content stays part of the window's element tree, keyed as before, inside a root
//! that `El::native_popup` marks: Rune lays it out at the place [`popup_layer`] computes, draws it
//! on the popup's surface, and routes the pointer events on that surface to the content's own
//! handlers. Keys and the focus stay in the window, as before.
//!
//! The rules are those of Jewel 0.43's native popups (`JewelFlags.useCustomPopupRenderer`, Jewel's
//! `JDialogRenderer`), as docs/NATIVE_POPUPS.md reads them in Jewel's sources and measures them on
//! screen, for Jewel's `PopupContainer`, `Popup` with `PopupProperties(focusable = true)`. Where they
//! are Compose's, C is Compose ui-desktop 1.12.1: `window/Popup.skiko.kt` (P) and
//! `scene/CanvasLayersComposeScene.skiko.kt` (L), under `skikoMain/androidx/compose/ui/`. Each rule,
//! and how the native popup keeps it:
//!
//! - **The content behind keeps its focus.** The popup can't move the window's focus (L:570), so
//!   the opener stays focused and keeps its outline, and the popup has a focus of its own: a press
//!   on the popup's button focuses it too. Rune has one focus, and the popup's content is in the
//!   window's tree, so a press inside the popup moves Rune's focus into it, and the opener keeps its
//!   focus look in `Ix` until the popup closes and it takes Rune's focus back ([`opened`],
//!   [`closed`]).
//! - **Every key goes to the topmost focusable popup**: none reaches the content behind, not even
//!   Tab, which moves the focus between the popup's own controls and wraps at the ends (#982).
//!   Jewel's popup windows never take the OS focus, and an AWT listener passes each key of the
//!   main window to the topmost focusable popup's content. Keys come through the parent window on
//!   every platform (docs/POPUP_HOSTS.md, "Input and grabs"), and a focusable popup is a Rune key layer (`El::key_layer`,
//!   #225): while the focus is outside it, every key goes to [`outer_keys`] and no further. While
//!   a control in the popup has the focus, the popup's own `on_key` calls [`inner_keys`]. Escape
//!   that the popup leaves dismisses it (P:423-436). On a native host Rune itself takes an Escape
//!   in the parent window and dismisses the topmost popup (`DismissReason::Escape`), which
//!   [`popup_layer`] passes to the popup's `on_dismiss`.
//! - **A click outside reaches what it lands on, then dismisses the popup**, of any button: the
//!   popup closes after the release, and only when it saw that click's press while it was open
//!   (Jewel's `PopupOutsidePressTracker`). So the release of the right button that opened a context
//!   menu leaves it open. A click in a menu outside its submenus closes them. The popup asks Rune to
//!   leave such a press to the window (`PopupInput::AfterClick`), and an observer in its layer
//!   dismisses it ([`outside_clicks`], with `El::on_any_press` and [`release`](super::release)).
//! - **The content behind keeps its hover** while the pointer is outside the popup, and has none
//!   while the pointer is on it, as Jewel's main window and popup windows each track the pointer
//!   (`Ix::on_popup`, `interaction::settle_native_hover`).
//! - **The content stays in the accessibility tree** (P:456): the popup's own content is in it,
//!   under its native root (`rune.native_popup/<key>`).
//! - **The popup is placed on the screen** (Jewel's `JDialogRenderer`): a [`PopupPositionProvider`]
//!   gets the anchor on the screen and the screen's size, so a popup can lie past the window's
//!   edge, flips only at the screen's edge, and is at most as large as the screen. Rune tells the
//!   screen ([`popup_api::screen`]): the display a native host reports, or, in a headless run, a
//!   virtual screen that reaches [`HEADLESS_SCREEN_MARGIN`] points past each edge of the window,
//!   as the headless oracle's (`NativePopups.kt`).
//!
//! A popup that isn't focusable (Compose's default, and what Jewel's combo boxes and tooltips ask
//! for) leaves the window alone: the focus and the keys stay where they are, the content behind
//! keeps its hover and takes its presses, and Rune grabs nothing (`PopupInput::None`). On a native
//! host Rune dismisses it on a press outside, and the press reaches the window, as Jewel's
//! `JDialogRenderer` does. Its opener doesn't call [`opened`] and [`closed`], and handles the keys
//! itself.
//!
//! In a browser a popup is an element of the page, and Ruwel uses no patch to Rune for it ([`IN_PAGE`]). The page is the screen.
//!
//! Where Jewel's native popups have a bug, Ruwel does not copy it (docs/JEWEL_FINDINGS.md, #388).
//! Jewel draws no border in a native popup (JEWEL-1481); Ruwel draws the IntelliJ Platform's
//! ([`native_border`]): none on light macOS, 1 pt elsewhere. Jewel's dropdown link skips the click
//! after one that closed its menu (JEWEL-1482, still in 0.45); Ruwel's does not.
use super::{ChainHandlers, HasIx, UiKey};
use rune::runtime::popup_api::{self, Adjust, Anchor, DismissReason, Edge, PopupEvent, PopupInput, PopupPosition, PopupRequest, ScreenGeometry};
use rune::{Cx, El, KeyEvent, Key, Mods, PointerButton, Tx, el};
use std::rc::Rc;

/// How far the virtual screen of a headless run reaches past each edge of the window, in points:
/// the headless oracle's `VIRTUAL_SCREEN_MARGIN_DP` (`NativePopups.kt`). No fixture's popup reaches
/// this far, so no popup moves because of the virtual screen's edge.
pub const HEADLESS_SCREEN_MARGIN: f32 = 1000.0;

/// The border of a native popup in theme `t`, as the IntelliJ Platform's popups draw it
/// (`Theme::native_popup_border`): 1 pt in `Popup.borderColor` on Windows and Linux, and on macOS in
/// the dark theme only; on light macOS none (width 0). Jewel draws none in a native popup, on every
/// platform (docs/JEWEL_FINDINGS.md); Ruwel follows the platform.
pub fn native_border(t: &super::Theme) -> (f32, rune::Color) {
    t.native_popup_border.on_this_platform().unwrap_or((0.0, t.native_popup_border.popup_border_color))
}

/// Whether a native popup draws a border on this platform in a dark (`dark`) or light theme, for a
/// popup with a border colour of its own (a tooltip, a Got It balloon), by the same rule as
/// [`native_border`].
pub fn paints_border(dark: bool) -> bool {
    let b = if dark { super::theme::native_popup::NativePopupBorder::dark() } else { super::theme::native_popup::NativePopupBorder::light() };
    b.on_this_platform().is_some()
}

/// Whether a popup with the background `c` belongs to a dark theme: its relative luminance is under
/// one half. For the styles that do not say which theme they are in (`TooltipStyle`,
/// `GotItTooltipStyle`).
pub fn on_dark(c: rune::Color) -> bool { 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b < 0.5 }

/// Compose's `PopupProperties`, for the parts Ruwel's popups use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupProperties {
    /// Takes the keys, and the pointer outside it (`consumePointerInputOutside`).
    pub focusable: bool,
    /// Escape dismisses it (`dismissOnBackPress`).
    pub dismiss_on_back_press: bool,
    /// A press outside dismisses it (`dismissOnClickOutside`).
    pub dismiss_on_click_outside: bool,
    /// The position is kept inside the window (`clippingEnabled`). Only the in-window primitive
    /// ([`super::in_window_popup`]) reads it: a native popup is placed on the screen and is never
    /// clipped to the window, as the oracle's (`NativePopups.kt`, `asNative`).
    pub clipping_enabled: bool,
    /// A focusable popup takes the presses, the hover and the wheel outside it
    /// (`consumePointerInputOutside`, true by default). Jewel's submenus set it false: a press
    /// outside reaches the menu under them, and they dismiss themselves (`ruwel::menu`).
    pub consume_pointer_input_outside: bool,
    /// The popup's content closes the popup on a press outside it itself, as a combo box's list
    /// does, which keeps a press on its field for the field (`ruwel::combo_box`). Rune then leaves
    /// a press in the window to the window (`PopupInput::AfterClick`) and dismisses nothing.
    pub dismissed_by_content: bool,
    /// A modal popup, as a dialog is (`ruwel::dialog`): the content behind is inert while it is open
    /// (no hover, no press, no wheel, no focus), the focus stays inside it, and Tab and Shift+Tab move
    /// the focus among its controls and wrap at the ends, as Compose moves the focus inside a popup's
    /// own focus owner. Rune's `El::modal` makes the content behind inert and traps the focus; it
    /// also focuses the popup's `El::autofocus` control, or its first control, when it opens.
    pub modal: bool,
}
impl PopupProperties {
    /// What Jewel's `PopupContainer` passes: focusable, with Compose's other defaults.
    pub const FOCUSABLE: PopupProperties = PopupProperties { focusable: true, dismiss_on_back_press: true, dismiss_on_click_outside: true, clipping_enabled: true,
        consume_pointer_input_outside: true, dismissed_by_content: false, modal: false };
    /// What Jewel's combo boxes pass: `PopupProperties(focusable = false)`, Compose's default.
    pub const NOT_FOCUSABLE: PopupProperties = PopupProperties { focusable: false, ..PopupProperties::FOCUSABLE };
}

/// Compose's `PopupPositionProvider`: where the popup goes, in points, from the anchor's rectangle
/// (`[x, y, w, h]`), the size of the area it is placed in, the layout direction and the popup's
/// size. For a native popup the anchor is on the screen and the area is the screen ([`popup_layer`]);
/// for the in-window primitive both are the window's.
pub trait PopupPositionProvider {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32);
}

/// `clipPosition` (P:585-592): the position moved inside the window on each axis where the popup is
/// smaller than the window, and 0 where it isn't. Only the in-window primitive uses it.
pub fn clip_position(position: (f32, f32), content: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let axis = |p: f32, c: f32, w: f32| if c < w { p.clamp(0.0, w - c) } else { 0.0 };
    (axis(position.0, content.0, window.0), axis(position.1, content.1, window.1))
}

/// How the popup is placed: on a side of the element keyed `anchor` (side, alignment, gap), or by a
/// position provider and the element keyed `anchor`.
pub enum PopupPlacement {
    /// On `side` of the anchor, aligned to its `align` edge, `gap` points away. A native popup flips
    /// to the other side at the screen's edge and slides along it (Rune's `PopupPosition`); the
    /// in-window primitive places it with Rune's `El::anchored`.
    Anchored { anchor: UiKey, side: rune::Side, align: rune::Align, gap: f32 },
    Provider { anchor: UiKey, provider: Rc<dyn PopupPositionProvider> },
}

pub(crate) type Dismiss<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
pub(crate) type KeyHandler<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

/// A popup's handlers: `on_dismiss` (Compose's `onDismissRequest`), and its key handlers, which
/// see each key before and after its content (`onPreviewKeyEvent` and `onKeyEvent`).
pub struct PopupHandlers<S> {
    pub on_dismiss: Dismiss<S>,
    /// A primary click inside the popup that no control in it takes, on its padding or on content
    /// that takes no press, as a Compose `Modifier.onClick` on the popup's container.
    pub on_click: Option<Dismiss<S>>,
    /// A press of any button inside the popup that no control in it takes, on its way down.
    pub on_press: Option<Dismiss<S>>,
    pub on_preview_key: Option<KeyHandler<S>>,
    pub on_key: Option<KeyHandler<S>>,
    /// The window rectangles of the popups open over this one, such as a menu's submenus: a press
    /// in one of them is theirs, not outside this popup.
    pub covered_by: Rc<Vec<[f32; 4]>>,
    /// The name of a modal popup for accessibility, such as a dialog's title.
    pub label: Option<String>,
}
impl<S> Clone for PopupHandlers<S> {
    fn clone(&self) -> Self {
        PopupHandlers { on_dismiss: self.on_dismiss.clone(), on_click: self.on_click.clone(), on_press: self.on_press.clone(),
                        on_preview_key: self.on_preview_key.clone(), on_key: self.on_key.clone(), covered_by: self.covered_by.clone(), label: self.label.clone() }
    }
}
impl<S> PopupHandlers<S> {
    pub fn dismiss(f: impl Fn(&mut S, &mut Tx) + 'static) -> PopupHandlers<S> {
        PopupHandlers { on_dismiss: Rc::new(f), on_click: None, on_press: None, on_preview_key: None, on_key: None, covered_by: Rc::new(Vec::new()), label: None }
    }
    pub fn click(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }
    pub fn press(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.on_press = Some(Rc::new(f)); self }
    pub fn preview_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self { self.on_preview_key = Some(Rc::new(f)); self }
    pub fn key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self { self.on_key = Some(Rc::new(f)); self }
    pub fn covered_by(mut self, rects: Rc<Vec<[f32; 4]>>) -> Self { self.covered_by = rects; self }
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = Some(label.into()); self }
}

/// Records that the native popup keyed `key` opened: the focused control keeps its focus look while
/// the popup is open, and what was hovered stays hovered, as Jewel's main window keeps the pointer
/// while it is outside the popup's window. Call it from the handler of the press or key that opens
/// the popup.
pub fn opened<S: HasIx>(s: &mut S, key: impl Into<UiKey>) {
    let key: UiKey = key.into();
    let ix = s.ix_mut();
    // A popup that a control in an open modal popup opens (a dialog's menu) goes over it: the modal's
    // record waits until this one closes ([`closed`]).
    if let Some(outer) = ix.popup.clone() && outer != key && MODALS.with(|m| m.borrow().contains(&outer)) {
        OUTER.with(|o| o.borrow_mut().push(Outer { key: outer, hover_behind: ix.hover_behind.clone(), focused_behind: ix.focused_behind.clone() }));
    }
    // An item of a menu that opens a dialog goes with its menu, so the focus goes back to what had it before the menu opened.
    let from_menu = ix.popup.as_ref().is_some_and(|open| *open != key) && ix.focus_scope.as_ref().is_some_and(|scope| !MODALS.with(|m| m.borrow().contains(scope)));
    ix.popup = Some(key.clone());
    ix.popup_in_window = false;
    ix.hover_behind = ix.hovered.clone();
    ix.hover_in_popup = None;
    ix.on_popup = 0;
    if !from_menu { ix.focused_behind = ix.focused.clone() }
    PENDING.with(|p| p.borrow_mut().remove(&key));
}

/// Whether a menu or another popup is open that gives the focus back as it closes. A modal popup, as a dialog is, doesn't
/// count: what is in it is what the user works in.
pub fn menu_open<S: HasIx>(s: &S) -> bool { s.ix().popup.as_ref().is_some_and(|key| !MODALS.with(|m| m.borrow().contains(key))) }

/// Whether the focus may be in a menu ([`menu_open`]), as the view is drawn: also right after it closed, because the focus
/// goes back in the commit after that, or a few later with Rune's own popup host.
pub fn menu_has_focus<S: HasIx>(s: &S) -> bool {
    menu_open(s) || CLOSED.get().is_some_and(|at| rune::commit_generation() <= at + 1) || s.ix().popups.is_returning()
}

/// Records that the open popup closed: the content behind takes the hover back, as Compose sends it
/// an `Enter` when the layer goes (L:523-529), and the control that had focus when it opened takes
/// Rune's focus back, which a control in the popup may have taken, or asked for in the same frame
/// (`Ix::focus_requested`): in Compose it never lost it. When nothing had it, nothing has it after:
/// the control in the popup leaves the tree, and Ruwel's runtimes keep no focus then
/// (`app_view`).
pub fn closed<S: HasIx>(s: &mut S, tx: &mut Tx) {
    let ix = s.ix_mut();
    let closing = ix.popup.clone();
    // A menu reports its close once per open level (`ruwel::menu`). The first call gave a modal
    // popup under the menu its record back in this commit: the others are the menu's, not the
    // modal's, and leave it open ([`closed_modal`] closes it).
    if closing.is_some() && RESTORED.with(|r| r.borrow().as_ref().is_some_and(|(k, at)| Some(k) == closing.as_ref() && *at == rune::commit_generation())) {
        return;
    }
    if closing.is_some() { CLOSED.set(Some(rune::commit_generation())) }
    if let Some(key) = &ix.popup { PENDING.with(|p| p.borrow_mut().remove(key.as_str())); }
    if ix.popup.is_some() { ix.hovered = ix.hover_behind.take(); }
    ix.popup = None;
    ix.popup_in_window = false;
    ix.hover_in_popup = None;
    ix.on_popup = 0;
    let requested = ix.focus_requested.take();
    let back = ix.focused_behind.take();
    // The tree of a popup that Rune's own host shows goes with the popup, and nothing in it hears that it lost the focus.
    if back.is_none() && closing.is_some() && ix.focus_scope == closing && super::shared_popup::connected::<S>() {
        (ix.focused, ix.focused_in, ix.focus_scope) = (None, None, None);
    }
    if let Some(k) = back.clone() && (ix.focused.as_ref() != Some(&k) || requested.is_some_and(|r| r != k)) { tx.focus(k, false) }
    let Some(closing) = closing else { return };
    ix.popups.note_closed(&closing);
    let was_modal = MODALS.with(|m| m.borrow_mut().remove(&closing));
    if was_modal { OUTER.with(|o| o.borrow_mut().retain(|r| r.key != closing)) }
    // A popup over a modal popup closed: the modal is the open popup again. The pointer can only be
    // on the modal's controls, since nothing behind a modal takes the hover, so the control hovered
    // now is the modal's own.
    let Some(outer) = OUTER.with(|o| o.borrow_mut().pop()) else { return };
    RESTORED.with(|r| *r.borrow_mut() = Some((outer.key.clone(), rune::commit_generation())));
    ix.popup = Some(outer.key);
    // The focus goes back to the control in the modal that opened the popup. Rune reports it later,
    // after the focused control of the closed popup, such as a submenu's item, reports its loss:
    // that control must not read as a control of the modal that lost the focus to a popup
    // (`interaction::focus_change`), so `Ix` holds the new focus already.
    if let Some(back) = back {
        if was_modal { ix.popups.give_back(back.clone(), tx) }
        ix.focused = Some(back);
        ix.focus_scope = ix.popup.clone();
    }
    ix.hover_in_popup = ix.hovered.clone();
    ix.hover_behind = outer.hover_behind;
    // Nothing behind a modal takes the hover, so the hover is the modal's own wherever the pointer
    // is: the count of panels under the pointer is at least one. Rune reports no new entry into the
    // modal's panel when the pointer is already on it, such as on its title, which takes no hover.
    ix.on_popup = 1;
    ix.focused_behind = outer.focused_behind;
    super::interaction::settle_native_hover(ix);
}

/// Runs `close`, which closes the popup keyed `key`. When something in that popup opened another one before, as an item of a menu opens a
/// dialog, the other one stays the open popup: [`closed`] would take it for the one that closes.
pub(super) fn close_under<S: HasIx>(s: &mut S, key: &UiKey, close: impl FnOnce(&mut S, &mut Tx), tx: &mut Tx) {
    let ix = s.ix_mut();
    if ix.popup.as_ref().is_none_or(|open| open == key) { return close(s, tx) }
    let (open, behind) = (ix.popup.take(), ix.focused_behind.take());
    ix.popups.note_closed(key);
    close(s, tx);
    let ix = s.ix_mut();
    (ix.popup, ix.focused_behind) = (open, behind);
}

/// Runs the action `id` from the element with the focus to the root, as `Tx::dispatch_action` does, also for a handler in a popup that
/// closes. With Rune's own popup host a popup is a tree of its own, and `Tx::dispatch_action` looks for the action only there. This waits
/// until the focus is back in the window, or in the dialog that the popup belongs to. An item of a menu does it by itself.
pub fn dispatch_action<S: HasIx>(s: &mut S, id: impl Into<String>, tx: &mut Tx) {
    let id = id.into();
    when_back(s, move |_, tx| tx.dispatch_action(id), tx)
}

/// Does [`dispatch_action`] for the actions that a handler asked `tx` for.
pub(crate) fn pass_actions<S: HasIx>(s: &mut S, tx: &mut Tx) {
    for id in tx.take_cold(|cold| &mut cold.dispatch_actions) { dispatch_action(s, id, tx) }
}

/// Runs `job` once the popups that close now are gone and the focus is back, in a handler of the tree that has the focus then: the window's,
/// or an open dialog's. Without an open popup it runs at once.
pub fn when_back<S: HasIx>(s: &mut S, job: impl FnOnce(&mut S, &mut Tx) + 'static, tx: &mut Tx) {
    if let Some(job) = super::shared_popup::when_back(s, Box::new(job), tx) { job(s, tx) }
}

/// Runs `job` in a handler of the window, also for a handler in one of its popups, which stay open. Rune gives what some functions of `Tx` ask
/// for only to the window: `Tx::capture_frame` in a popup or a dialog never gets a picture. Without an open popup it runs at once.
pub fn in_window<S: HasIx>(s: &mut S, job: impl FnOnce(&mut S, &mut Tx) + 'static, tx: &mut Tx) {
    if let Some(job) = super::shared_popup::in_window(s, Box::new(job), tx) { job(s, tx) }
}

/// Changes the keymap of the window, also for a handler in one of its popups, such as a dialog with the app's settings. `Tx::set_keymap` changes only
/// the one of the tree that the handler is in. The open popups follow the window.
pub fn set_keymap<S: HasIx>(s: &S, keymap: rune::Keymap, tx: &mut Tx) {
    super::shared_popup::set_keymap(s, &keymap, tx);
    tx.set_keymap(keymap)
}

/// Records that the popup keyed `key` took the place of the open one, whose controls are keyed
/// `controls`, as a menu bar's next menu does. What [`opened`] recorded of the content behind
/// stays, and a control of the old popup gives the focus back to it: [`closed`] for the old popup
/// and [`opened`] for the new one would record that control, which goes, as the one behind.
pub(crate) fn switched<S: HasIx>(s: &mut S, key: impl Into<UiKey>, controls: &[UiKey], tx: &mut Tx) {
    let key: UiKey = key.into();
    let ix = s.ix_mut();
    if let Some(old) = ix.popup.replace(key) { PENDING.with(|p| p.borrow_mut().remove(&old)); }
    ix.hover_in_popup = None;
    ix.on_popup = 0;
    ix.focus_requested = None;
    if !ix.focused.as_ref().is_some_and(|f| controls.contains(f)) { return }
    ix.focused = ix.focused_behind.clone();
    ix.focus_scope = None;
    match ix.focused.clone() { Some(k) => tx.focus(k, false), None => tx.blur() }
}

/// Whether `key` is the control that had the focus when a modal popup under the open popup opened,
/// such as the button that opened a dialog while the dialog's menu is open: it keeps its focus look,
/// as Jewel's main window keeps its focused control under every popup over it.
pub(crate) fn retained_focus(key: &str) -> bool {
    OUTER.with(|o| o.borrow().iter().any(|r| r.focused_behind.as_deref() == Some(key)))
}

/// Closes the popups open over the open modal popup, such as a dialog's menu, through their own
/// `on_dismiss`, so that the modal can close next: each gives its record back ([`closed`]). Jewel's
/// popup over a dialog closes on the click outside it that closes the dialog. Call it before
/// [`closed`] for a modal popup (`ruwel::dialog::closed` does).
pub fn close_popups_over_modal<S: HasIx>(s: &mut S, tx: &mut Tx) {
    while let Some(open) = s.ix().popup.clone() {
        if MODALS.with(|m| m.borrow().contains(&open)) || OUTER.with(|o| o.borrow().is_empty()) { return }
        let dismiss = DISMISSALS.with(|d| d.borrow().get(open.as_str()).map(|(f, _)| f.clone()));
        match dismiss.as_ref().and_then(|f| f.downcast_ref::<Dismiss<S>>()) {
            Some(f) => f(s, tx),
            None => closed(s, tx),
        }
        // An `on_dismiss` that did not record the close still ends the popup's record here.
        if s.ix().popup.as_ref() == Some(&open) { closed(s, tx) }
        PENDING.with(|p| p.borrow_mut().remove(&open));
    }
}

/// Records that the open modal popup closed, as [`closed`] does, even in the commit in which a popup
/// over it closed and gave it its record back. A dialog closes through it (`ruwel::dialog::closed`).
pub fn closed_modal<S: HasIx>(s: &mut S, tx: &mut Tx) {
    RESTORED.with(|r| *r.borrow_mut() = None);
    closed(s, tx)
}

/// What a modal popup's record in `Ix` was when a popup opened over it ([`opened`]).
struct Outer {
    key: UiKey,
    hover_behind: Option<UiKey>,
    focused_behind: Option<UiKey>,
}

/// A native popup's `on_dismiss` (a [`Dismiss`] of the app's state), and its properties.
type Dismissal = (Rc<dyn std::any::Any>, PopupProperties);

/// The key of a window. Two windows can each have a popup with the same key.
type Window = Option<String>;

/// A popup that saw `buttons` go down outside it: its window, and what dismisses it there. What opens from a popup of Rune's own host
/// has no window key, but it shares `host` with its window.
#[derive(Clone)]
struct Pending { window: Window, host: Option<std::rc::Weak<std::cell::RefCell<super::shared_popup::Shared>>>, dismissal: Dismissal, buttons: Vec<PointerButton> }

thread_local! {
    /// Each popup's preview key handler, by the popup's key, for the controls built inside it.
    static PREVIEWS: std::cell::RefCell<std::collections::HashMap<UiKey, Rc<dyn std::any::Any>>> = Default::default();
    /// Whether the key now being routed has been through its popup's preview handler, which a
    /// control inside the popup runs first: the popup's own `on_key` then doesn't run it again.
    static PREVIEWED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The keys of the open focusable native popups that saw a press outside them: its release dismisses them ([`outside_clicks`]).
    static PENDING: std::cell::RefCell<std::collections::HashMap<UiKey, Pending>> = Default::default();
    /// How many observers of each popup shown with the patches are in the window's tree ([`mounted`]): what was clicked may have
    /// closed the popup before the button went up.
    static MOUNTED: std::cell::RefCell<std::collections::HashMap<(Window, UiKey), i32>> = Default::default();
    /// What a native popup does with the dismissals Rune reports ([`on_popup`]), by the popup's
    /// key, while the view builds it: its `on_dismiss` and whether a press outside and Escape
    /// dismiss it.
    static DISMISSALS: std::cell::RefCell<std::collections::HashMap<String, Dismissal>> = Default::default();
    /// Why Rune dismissed the native popup whose `on_dismiss` is running now ([`on_popup`]), or
    /// `None` outside such a call: a menu reports an app switch in the `Keyboard` mode (#623).
    static DISMISSING: std::cell::Cell<Option<DismissReason>> = const { std::cell::Cell::new(None) };
    /// The commit in which a popup closed last ([`menu_has_focus`]).
    static CLOSED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// The modal popups that are open (`PopupProperties::modal`), by key.
    static MODALS: std::cell::RefCell<std::collections::HashSet<UiKey>> = Default::default();
    /// The records of the modal popups under the open popup, innermost last ([`opened`], [`closed`]).
    static OUTER: std::cell::RefCell<Vec<Outer>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The modal popup that a popup over it gave its record back to, and the commit in which it did
    /// ([`closed`]).
    static RESTORED: std::cell::RefCell<Option<(UiKey, u64)>> = const { std::cell::RefCell::new(None) };
    /// The modal popup whose child popups are being built ([`child_popups`]), if any.
    static MODAL_PARENT: std::cell::RefCell<Option<UiKey>> = const { std::cell::RefCell::new(None) };
    /// The popups that Rune drew inside their window, each warned about once.
    static IN_WINDOW_WARNED: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}

/// Compose calls a popup's `onPreviewKeyEvent` before its content (L:652-656), while Rune calls the
/// focused control's handler before its ancestors'. So a control built inside the popup calls this
/// first: the popup keyed `popup`'s preview handler, if it has one. True when it took the key.
pub(crate) fn preview_in_popup<S: 'static>(popup: &str, s: &mut S, k: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(f) = PREVIEWS.with(|m| m.borrow().get(popup).cloned()) else { return false };
    let Some(f) = f.downcast_ref::<KeyHandler<S>>() else { return false };
    if f(s, k, tx) { return true }
    PREVIEWED.with(|c| c.set(true));
    false
}

/// The control that ran the preview took the key, so it goes no further and the note can go.
pub(crate) fn clear_previewed() { PREVIEWED.with(|c| c.set(false)) }

/// Records the popup keyed `key`'s preview handler, for [`preview_in_popup`].
pub(crate) fn register_preview<S: 'static>(key: &UiKey, handlers: &PopupHandlers<S>) {
    PREVIEWS.with(|m| match &handlers.on_preview_key {
        Some(f) => { m.borrow_mut().insert(key.clone(), Rc::new(f.clone()) as Rc<dyn std::any::Any>); }
        None => { m.borrow_mut().remove(key); }
    });
}

/// The key of the element that fills the window under the popup keyed `key`. Give it as the `anchor` of a
/// [`PopupPlacement::Provider`] to place a popup by the window's size, when no element opens it.
pub fn layer_key(key: &str) -> String { format!("{key}__layer") }

/// The popup's panel, keyed `key`, around `content`: a press inside its bounds stays in it, of any
/// button, as Compose's layer calls its outside listener only for a press outside the popup, and
/// its keys go to the popup's handlers. Shared by the native popup and the in-window primitive. `shared` is whether Rune's own
/// host shows it.
pub(crate) fn panel<S: HasIx>(key: &UiKey, props: PopupProperties, handlers: &PopupHandlers<S>, content: El, shared: bool) -> El {
    // A press on what takes none, such as the padding, stops at an element under the content that
    // fills the panel: it moves no focus. It is a child of its own, hidden from accessibility, so
    // the panel takes no role, as Jewel's popup has none. Rune's drag doesn't say which button is
    // down, so the primary button has an element of its own, over the one for the others: a primary
    // click there is `on_click`.
    let fill = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().preserve_focus_on_press(true);
    let press = handlers.on_press.clone();
    let others = fill().pointer_buttons([PointerButton::Secondary, PointerButton::Middle]).on_drag(move |s: &mut S, d, tx| {
        super::interaction::note_press(s, d.phase);
        if d.phase == rune::Phase::Down && let Some(f) = &press { f(s, tx) }
    });
    let (click, press) = (handlers.on_click.clone(), handlers.on_press.clone());
    let primary = fill().on_drag(move |s: &mut S, d, tx| {
        super::interaction::note_press(s, d.phase);
        let inside = d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h;
        if d.phase == rune::Phase::Down && let Some(f) = &press { f(s, tx) }
        if d.phase == rune::Phase::Up && inside && let Some(f) = &click { f(s, tx) }
    });
    let (keys, layer_keys) = (handlers.clone(), handlers.clone());
    let panel = el().key(key.as_str()).child(others).child(primary).child(content)
        .on_key(move |s: &mut S, k, tx| inner_keys(s, k, tx, props, &keys));
    // A modal popup makes the content behind inert and keeps the focus inside it (Rune's `El::modal`,
    // on an element around the panel). Its panel's own key handler takes Escape, so Rune's dismissal
    // of the modal runs only for an Escape that nothing in the popup handled: it closes the popup the
    // same way. Rune names the modal element a `dialog` for accessibility; the keyed panel keeps the
    // plain role of every popup's panel, as Jewel's popup has no role.
    // With Rune's own popup host the popup is a tree of its own, so `app_view` makes the window inert instead. `El::modal`
    // would take the focus away from the popups that this one opens, because they are in trees of their own too.
    let panel = if props.modal {
        let modal = if shared { super::shared_popup::dialog::<S>(key).child(panel) } else {
            let dismiss = handlers.on_dismiss.clone();
            el().modal_tx(props.dismiss_on_click_outside, move |s: &mut S, tx| dismiss(s, tx)).child(panel)
        };
        match &handlers.label { Some(label) => modal.label(label.clone()), None => modal }
    } else { panel };
    // A focusable popup takes the keys while it is open, wherever the focus is (#225); one that
    // isn't leaves them where they go.
    let scope = key.clone();
    if props.focusable { panel.key_layer(move |s: &mut S, k, tx| outer_keys(s, k, tx, props, &layer_keys, &scope)) } else { panel }
}

/// The shield under a focusable in-window popup (`ruwel::in_window_popup`, Compose's rules) that
/// consumes the pointer outside it: an element that fills
/// the window, under the popup, and takes every press outside the popup, of any button, and the
/// hover and the wheel there, and keeps the focus where it is. Accessibility doesn't see it. A
/// press outside dismisses the popup (when `dismiss_on_click_outside`) and goes no further. `None`
/// for any other popup, which takes nothing outside itself.
pub(crate) fn shield<S: HasIx>(cx: &Cx<S>, key: &UiKey, props: PopupProperties, handlers: &PopupHandlers<S>) -> Option<El> {
    if !(props.focusable && props.consume_pointer_input_outside) { return None }
    let dismiss = handlers.on_dismiss.clone();
    let outside = props.dismiss_on_click_outside;
    // Rune sends a secondary press to the element that opens a menu for it (`on_secondary_press`, on
    // the release), and to a drag only where `pointer_buttons` asks for it. So the shield observes it
    // as it goes down instead
    // (`El::on_any_press`), and a secondary press outside the popup and
    // outside every popup over it dismisses it, as Compose's outside listener does (P:440-452).
    let (secondary_dismiss, panel_rect, covered_by) = (handlers.on_dismiss.clone(), cx.layout(key), handlers.covered_by.clone());
    let within = |r: &[f32; 4], [x, y]: [f32; 2]| x >= r[0] && y >= r[1] && x <= r[0] + r[2] && y <= r[1] + r[3];
    Some(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().keeps_text_selection()
        .pointer_buttons([PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle])
        .on_drag(move |s: &mut S, d, tx| {
            super::interaction::note_press(s, d.phase);
            // Since Rune 4918969f a secondary press reaches the drag too; the observer below
            // dismisses for it, once.
            if d.phase == rune::Phase::Down && outside && tx.button() != PointerButton::Secondary { dismiss(s, tx) }
        })
        .on_any_press(move |s: &mut S, button: PointerButton, p: rune::PointerEvent, tx| {
            if super::inspector::is_picking_active() { return }
            let at = [p.window_x, p.window_y];
            if button != PointerButton::Secondary || !outside { return }
            if panel_rect.is_some_and(|r| within(&r, at)) || covered_by.iter().any(|r| within(r, at)) { return }
            super::interaction::note_press(s, rune::Phase::Down);
            secondary_dismiss(s, tx);
        })
        .on_wheel(|_: &mut S, _, _| true))
}

/// The popup keyed `key`, with the content `content` builds inside it, as a native popup window,
/// to attach at the window root after everything it covers. Keep it mounted only while the popup is
/// open, between [`opened`] and [`closed`] for a focusable popup. An app uses [`popup_view`].
///
/// What it builds: an element keyed `<key>__layer` that fills the window, holding the observer that
/// dismisses a focusable popup after a click outside it ([`outside_clicks`]) and, last, the popup's
/// native root (`El::native_popup(key)`), which
/// holds the panel keyed `key`. The panel is at most as large as the screen, as Jewel's native popup
/// is, and is placed on the screen by `placement` ([`place`]).
pub(crate) fn popup_layer<S: HasIx>(cx: &Cx<S>, key: impl Into<UiKey>, props: PopupProperties, handlers: PopupHandlers<S>,
                               placement: PopupPlacement, content: impl FnOnce() -> El) -> El {
    layer(cx, key.into(), props, handlers, placement, content, None, None)
}

/// What builds the content of a popup from the app's state.
type Content<S> = Rc<dyn Fn(&S, &Cx<S>) -> El>;

/// The popup keyed `key`, with the content that `content` builds inside it, as a native popup window, to attach at the window root
/// after everything it covers. Keep it mounted only while the popup is open, between [`opened`] and [`closed`] for a focusable popup.
///
/// The content can be built at any time, also after the window's view ran. In an app that
/// `ruwel::shared_popup::connect` got, Rune's own host shows the popup, unless a modal popup of the patches opens it.
///
/// There the popup runs a view of its own. Rune keeps the focus and the text of a field in the app's state, so a popup with a
/// text field has to build its content from the state of that moment. `cx` is then the popup's own.
pub fn popup_view<S: HasIx>(s: &S, cx: &Cx<S>, key: impl Into<UiKey>, props: PopupProperties, handlers: PopupHandlers<S>,
                              placement: PopupPlacement, content: impl Fn(&S, &Cx<S>) -> El + 'static) -> El {
    view_layer(s, cx, key, props, handlers, placement, !props.focusable && !props.modal, content)
}

/// [`popup_view`] for content that says itself where Tab goes from it if not `tab`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn view_layer<S: HasIx>(s: &S, cx: &Cx<S>, key: impl Into<UiKey>, props: PopupProperties, handlers: PopupHandlers<S>,
                                   placement: PopupPlacement, tab: bool, content: impl Fn(&S, &Cx<S>) -> El + 'static) -> El {
    if !shares::<S>() { return popup_layer(cx, key, props, handlers, placement, || content(s, cx)) }
    let content: Content<S> = Rc::new(content);
    let own = super::shared_popup::of::<S>().map(|p| super::shared_popup::Opener(p, true, tab));
    layer(cx, key.into(), props, handlers, placement, || content(s, cx), own, Some(content.clone()))
}

/// [`popup_layer`] for a popup without a text field: in an app that `ruwel::shared_popup::connect` got, Rune's own host shows it.
pub(crate) fn shared_layer<S: HasIx>(cx: &Cx<S>, key: impl Into<UiKey>, props: PopupProperties, handlers: PopupHandlers<S>,
                                     placement: PopupPlacement, content: impl FnOnce() -> El) -> El {
    let own = shares::<S>().then(super::shared_popup::of::<S>).flatten().map(|p| super::shared_popup::Opener(p, true, false));
    layer(cx, key.into(), props, handlers, placement, content, own, None)
}

/// Whether Rune's own host shows what the view opens now with [`shared_layer`]. What opens from a modal popup of the patches stays
/// with them: its `El::modal` would take the focus away from a tree of its own.
pub(crate) fn shares<S: HasIx>() -> bool {
    let opener = MODAL_PARENT.with(|m| m.borrow().clone()).or_else(super::interaction::current_popup_scope);
    let patched = opener.is_some_and(|key| MODALS.with(|m| m.borrow().contains(&key)) && !super::shared_popup::shows::<S>(&key));
    !patched && super::shared_popup::connected::<S>()
}

#[allow(clippy::too_many_arguments)]
fn layer<S: HasIx>(cx: &Cx<S>, key: UiKey, props: PopupProperties, handlers: PopupHandlers<S>, placement: PopupPlacement,
                   content: impl FnOnce() -> El, own: Option<super::shared_popup::Opener>, later: Option<Content<S>>) -> El {
    register_preview(&key, &handlers);
    let screen = match &own { Some(own) => own.0.borrow().screen(cx.env().scale), None => screen(cx) };
    let size = match &own { Some(own) => own.0.borrow().size(cx, &key), None => cx.layout(&key).map(|r| [r[2], r[3]]) }.unwrap_or([0.0, 0.0]);
    let anchor = match &placement { PopupPlacement::Anchored { anchor, .. } | PopupPlacement::Provider { anchor, .. } => anchor };
    // A submenu's item is in the tree of its menu's popup. The popup's own view can build this too, and then `cx` has the item's
    // place in that popup, not in the window.
    let anchor_rect = own.as_ref().and_then(|own| own.0.borrow_mut().anchor(anchor)).or_else(|| cx.window_layout(anchor));
    let own = own.map(|own| super::shared_popup::Opener(own.0, anchor_rect.is_some(), own.2));
    // Until the anchor is laid out, the popup waits at the window's origin, unmeasured; the view runs
    // again in the same commit once it is.
    let (request, work) = match (&placement, anchor_rect) {
        (PopupPlacement::Provider { provider, .. }, Some(a)) => {
            let (at, work) = on_screen(&screen, provider.as_ref(), a, size);
            (PopupRequest::new(Anchor::Rect([at.0, at.1, 0.0, 0.0]), exactly(), size), work)
        }
        (PopupPlacement::Anchored { side, align, gap, .. }, Some(a)) => {
            let work = work_area(&screen, a);
            (PopupRequest::new(Anchor::Rect(a), beside(*side, *align, *gap), size), work)
        }
        (_, None) => (PopupRequest::new(Anchor::Rect([0.0; 4]), exactly(), size), work_area(&screen, [0.0; 4])),
    };
    let request = request.input(input(props));
    native_root(cx, &key, props, handlers, &request, (work[2], work[3]), content, own, later)
}

/// The native popup keyed `key` at the place `request` asks for, with the content `content` builds
/// in the popup's scope, its panel at most `max` points large: the layer [`popup_layer`] builds,
/// or, with `own`, as a popup of Rune's own host. That one builds its content again with `later`, if there is one.
#[allow(clippy::too_many_arguments)]
fn native_root<S: HasIx>(cx: &Cx<S>, key: &UiKey, props: PopupProperties, handlers: PopupHandlers<S>,
                  request: &PopupRequest, max: (f32, f32), content: impl FnOnce() -> El, own: Option<super::shared_popup::Opener>, later: Option<Content<S>>) -> El {
    register_preview(key, &handlers);
    DISMISSALS.with(|d| d.borrow_mut().insert(key.to_string(), (Rc::new(handlers.on_dismiss.clone()) as Rc<dyn std::any::Any>, props)));
    // Jewel's `JDialogRenderer` rounds the popup window's position down to whole points
    // (docs/NATIVE_POPUPS.md, "Placement"), so the popup does too.
    let at = match &own {
        Some(_) => [0.0, 0.0],
        None => place(cx, key, request, on_popup::<S>).map_or([0.0, 0.0], |r| [r[0].floor(), r[1].floor()]),
    };
    let shared = own.is_some();
    if props.modal { MODALS.with(|m| m.borrow_mut().insert(key.clone())); }
    // A popup that isn't focusable, opened by a control in a modal popup (a dialog's combo box list),
    // is part of the modal: its controls take the hover as the modal's own do. A focusable one (a
    // menu) is the open popup itself while it is open ([`opened`]).
    let scope = match MODAL_PARENT.with(|m| m.borrow().clone()) {
        Some(modal) if !props.focusable => modal,
        _ => key.clone(),
    };
    let panel = native_panel(key, props, &handlers, max, scope.clone(), content, shared);
    let later = later.map(|content| {
        let (key, handlers) = (key.clone(), handlers.clone());
        Rc::new(move |s: &S, cx: &Cx<S>| native_panel(&key, props, &handlers, max, scope.clone(), || content(s, cx), shared)) as Content<S>
    });
    if let Some(own) = own {
        let (scope, shown) = (key.clone(), handlers.clone());
        // Nobody sees a dialog that Rune refused, so what is under it stays usable. Only Escape is still the dialog's.
        let unseen = props.modal && own.refused(key);
        let keys = props.focusable.then(|| el().key(format!("{key}__keys")).absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden()
            .key_layer(move |s: &mut S, k, tx| (!unseen || k.key == Key::Escape) && outer_keys(s, k, tx, props, &handlers, &scope)));
        let layer = el().key(layer_key(key)).role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(rune::Transition::none());
        // The dialog is in a tree of its own, so nothing in the window's tree may take input while it is there. Not before: Rune
        // can still refuse it, and what is inert loses the focus.
        if props.modal && own.is_open(key) { super::app_view::note_modal() }
        let native = own.root(cx, key, request, max, panel, keys, props.modal, later);
        let tab = own.2 && super::shared_popup::takes_tab::<S>(key, MODAL_PARENT.with(|m| m.borrow().clone()));
        return match outside_clicks(cx, key, props, &shown, Some(&own)) { Some(observer) => layer.child(observer).child(native), None => layer.child(native) }
            .children(tab.then(|| super::shared_popup::tab_stop::<S>(key)));
    }
    // Jewel rounds the window's size down too, and the window cuts the content (#550). So the root is
    // cut to whole points, and the panel lies in a box that draws nothing and is as large as the
    // popup may be: it keeps its content's size, where a root smaller than it would wrap its text.
    let holder = el().absolute(0.0, 0.0).size(max.0, max.1).child(panel.absolute(0.0, 0.0));
    // `at` counts from the window's corner and the root from the layer's, which is lower where Rune
    // draws a title bar inside the window, as on GNOME's Wayland (#497).
    let from = cx.window_layout(&layer_key(key)).map_or([0.0, 0.0], |l| [l[0], l[1]]);
    let root = native(key.as_str()).absolute(at[0] - from[0], at[1] - from[1]).child(holder);
    // Until the panel is laid out, the root has no size; the view runs again in the same commit
    // once it is.
    let root = match cx.layout(key) {
        Some(r) => root.size(r[2].floor().max(1.0), r[3].floor().max(1.0)),
        None => root,
    };
    // The layer goes the frame the popup closes, with no exit fade: Rune marks a popup as leaving
    // only by its own root, so a layer that faded out would keep the popup's surface on screen.
    let layer = el().key(layer_key(key)).role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(rune::Transition::none());
    match outside_clicks(cx, key, props, &handlers, None) {
        Some(observer) => layer.child(observer).child(root),
        None => layer.child(root),
    }
}

/// The panel of the native popup keyed `key`, at most `max` points large, with what `content` builds in the popup scope `scope`.
fn native_panel<S: HasIx>(key: &UiKey, props: PopupProperties, handlers: &PopupHandlers<S>, max: (f32, f32), scope: UiKey, content: impl FnOnce() -> El, shared: bool) -> El {
    let content = super::interaction::in_popup_scope(scope, content).max_w(max.0).max_h(max.1);
    // The pointer on the panel takes the hover from the content behind (`Ix::on_popup`). A modal
    // popup under another popup is content behind that one, and its panel counts for nothing then.
    let me = key.clone();
    panel(key, props, handlers, content, shared).max_w(max.0).max_h(max.1)
        .chain_on_hover_change(move |s: &mut S, inside, tx| {
            let ix = s.ix_mut();
            if ix.popup.is_none() || ix.popup_in_window { return }
            if props.modal && ix.popup.as_ref() != Some(&me) { return }
            tx.instant();
            ix.on_popup = if inside { ix.on_popup.saturating_add(1) } else { ix.on_popup.saturating_sub(1) };
            super::interaction::settle_native_hover(ix);
        })
}

/// The popups that controls inside the open modal popup keyed `modal` open, such as a dialog's
/// combo box list or menu, built by `popups`: attach the element this returns at the window root,
/// right after the modal popup. Each popup is a native popup window, as everywhere. Build the popups
/// inside `popups`: one that isn't focusable then belongs to the modal (see [`native_root`]).
///
/// Rune keeps the input inside the modal (`El::modal`): it hit-tests nothing outside the modal's
/// subtree, and a key layer outside it is not active. A native popup root has to be a trailing
/// child of the window root, not a child of another popup's root, so the popups cannot go inside the
/// modal's subtree. Rune also counts as part of the modal an overlay anchored to an element inside
/// it (`El::anchored`, the way a portal inside a modal works), and so does everything in that overlay.
/// So the popups go in an overlay of no size, anchored to the modal's panel, with a box that puts
/// them back on the window's origin. The overlay sits in layout exactly where Rune places it, so it
/// moves nothing on screen.
pub fn child_popups<S: HasIx>(cx: &Cx<S>, modal: impl Into<UiKey>, popups: impl FnOnce() -> Vec<El>) -> El {
    let modal: UiKey = modal.into();
    let before = MODAL_PARENT.with(|m| m.replace(Some(modal.clone())));
    let children = popups();
    MODAL_PARENT.with(|m| *m.borrow_mut() = before);
    // A modal popup of Rune's own host isn't in the window's tree, and its popups are trees of their own.
    if super::shared_popup::shows::<S>(&modal) {
        return el().key(format!("{modal}__popups")).role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).children(children);
    }
    // Where Rune places an overlay of no size on the panel's top-left corner: on it, unless that is
    // less than 8 points from the window's edge.
    let window = cx.window_layout(&layer_key(&modal)).map_or((0.0, 0.0), |w| (w[2], w[3]));
    let (side, align) = (rune::Side::Top, rune::Align::Start);
    let at = cx.window_layout(&modal).map_or([0.0; 4], |p| rune::anchor_rect([p[0], p[1], p[0] + p[2], p[1] + p[3]], (0.0, 0.0), side, align, 0.0, window));
    // A press on what takes no focus in these popups (a combo box list's item) leaves the focus where
    // it is, as a press in a popup that isn't focusable does in Compose. Outside a modal, the app's
    // root does that (`El::preserve_focus_on_press`), but Rune looks for it only inside the modal.
    el().key(format!("{modal}__popups")).role("presentation").preserve_focus_on_press(true)
        .anchored(modal.as_str(), side, align, 0.0).absolute(at[0], at[1]).size(0.0, 0.0)
        .child(el().absolute(-at[0], -at[1]).size(window.0, window.1).children(children))
}

/// What dismisses the focusable native popup keyed `key` on a click outside it, as Jewel's
/// `JDialogRenderer` does (docs/NATIVE_POPUPS.md): an element that observes each press
/// in the window without taking it (`El::on_any_press`). A press outside the popup and outside the
/// popups over it (`PopupHandlers::covered_by`, such as a menu's submenus) reaches what it lands on,
/// and the popup notes it. Its release ([`release`](super::release)) dismisses the popup, once the
/// click has reached what it landed on and moved the focus, as Jewel's `invokeLater` does. The
/// element is keyed, so Rune finds it again if the click opened another popup before it. So the release that opened a context
/// menu, whose press the menu never saw, leaves it open. `None` for a popup that a click outside
/// does not dismiss, or that leaves that to the popup under it (a submenu, which its menu closes).
///
/// A popup that isn't focusable goes as the button goes down ([`input`]). With the patches Rune does that, and a popup of
/// `ruwel::shared_popup` or of a page needs the observer for it too ([`went_down`]).
fn outside_clicks<S: HasIx>(cx: &Cx<S>, key: &UiKey, props: PopupProperties, handlers: &PopupHandlers<S>,
                            own: Option<&super::shared_popup::Opener>) -> Option<El> {
    let waits = props.focusable && props.consume_pointer_input_outside;
    if !props.dismiss_on_click_outside || !(waits || (own.is_some() || IN_PAGE) && closes_on_press(props)) { return None }
    super::release::waits::<S>();
    super::release::check::<S>(cx.window_key());
    let (panel_rect, covered_by) = (layout(cx, key), handlers.covered_by.clone());
    let within = |r: &[f32; 4], [x, y]: [f32; 2]| x >= r[0] && y >= r[1] && x <= r[0] + r[2] && y <= r[1] + r[3];
    let (press_key, window) = (key.clone(), cx.window_key().map(str::to_owned));
    let pending = Pending { window: window.clone(), host: own.map(|own| Rc::downgrade(&own.0)), dismissal: (Rc::new(handlers.on_dismiss.clone()), props), buttons: Vec::new() };
    let pressed: Rc<dyn Fn([f32; 2], PointerButton)> = Rc::new(move |at, button| {
        if super::inspector::is_picking_active() { return }
        let inside = panel_rect.is_some_and(|r| within(&r, at)) || covered_by.iter().any(|r| within(r, at));
        PENDING.with(|p| {
            let mut p = p.borrow_mut();
            let mut buttons = p.remove(&press_key).map_or_else(Vec::new, |before| before.buttons);
            buttons.retain(|b| *b != button);
            if !inside { buttons.push(button) }
            if !buttons.is_empty() { p.insert(press_key.clone(), Pending { buttons, ..pending.clone() }); }
        });
    });
    let observer = el().key(format!("{key}__outside")).a11y_hidden();
    if let Some(own) = own {
        own.0.borrow_mut().observe(key, pressed.clone());
        return Some(observer.on_any_press(move |s: &mut S, button, p: rune::PointerEvent, tx| {
            pressed([p.window_x, p.window_y], button);
            went_down(s, tx);
        }));
    }
    let came = (window, key.clone());
    let left = came.clone();
    Some(observer
        .on_any_press(move |s: &mut S, button, p: rune::PointerEvent, tx| {
            pressed([p.window_x, p.window_y], button);
            if IN_PAGE { went_down(s, tx) }
        })
        .on_mount_any(move |tx| { mounted(&came, 1); tx.live_only() })
        .on_unmount_any(move |tx| { mounted(&left, -1); tx.live_only() }))
}

/// An observer of the popup `popup` of a window came into the window's tree (1) or left it (-1). One that moves in the tree does both.
fn mounted(popup: &(Window, UiKey), by: i32) {
    MOUNTED.with(|m| {
        let mut m = m.borrow_mut();
        let count = m.entry(popup.clone()).or_default();
        *count += by;
        if *count <= 0 { m.remove(popup); }
    });
}

/// Dismisses the popup keyed `key` if a button went down outside it. Returns whether it did.
fn release<S: HasIx>(s: &mut S, key: &UiKey, dismiss: &Dismiss<S>, tx: &mut Tx) -> bool {
    if PENDING.with(|p| p.borrow_mut().remove(key)).is_none() { return false }
    tx.instant();
    // The click may have opened another popup, which `Ix` now holds as the open one: this
    // popup's dismissal must not close that one's record (`closed` reads `Ix::popup`).
    let other = s.ix().popup.as_ref().is_some_and(|p| p != key);
    let kept = other.then(|| { let ix = s.ix(); (ix.popup.clone(), ix.popup_in_window, ix.hover_behind.clone(), ix.hover_in_popup.clone(), ix.on_popup, ix.focused_behind.clone()) });
    dismiss(s, tx);
    if let Some((popup, in_window, behind, in_popup, on, focused_behind)) = kept {
        let ix = s.ix_mut();
        (ix.popup, ix.popup_in_window, ix.hover_behind, ix.hover_in_popup, ix.on_popup, ix.focused_behind) = (popup, in_window, behind, in_popup, on, focused_behind);
    }
    true
}

/// `button` went up ([`release`](super::release)): dismisses the popups that saw it go down outside them.
pub(super) fn released<S: HasIx>(s: &mut S, button: Option<PointerButton>, tx: &mut Tx) {
    dismiss_pending(s, tx, |p| p.buttons.iter().any(|down| super::release::ends(button, *down)))
}

/// A button went down in the window or in a popup of `ruwel::shared_popup`: dismisses the popups that don't wait for its release.
pub(super) fn went_down<S: HasIx>(s: &mut S, tx: &mut Tx) { dismiss_pending(s, tx, |p| closes_on_press(p.dismissal.1)) }

fn closes_on_press(props: PopupProperties) -> bool { !props.focusable && !props.dismissed_by_content }

fn dismiss_pending<S: HasIx>(s: &mut S, tx: &mut Tx, which: impl Fn(&Pending) -> bool) {
    let pending: Vec<(UiKey, Pending)> = PENDING.with(|p| p.borrow().iter().map(|(key, p)| (key.clone(), p.clone())).collect());
    for (key, popup) in pending.into_iter().filter(|(_, popup)| which(popup)) {
        let Pending { window, host, dismissal: (f, _), .. } = popup;
        let popups = &s.ix().popups;
        let open = match host {
            Some(host) => popups.of(tx).is_some_and(|here| std::ptr::eq(Rc::as_ptr(here), host.as_ptr()) && here.borrow().id(key.as_str()).is_some()),
            None => popups.key(tx) == window.as_deref() && MOUNTED.with(|m| m.borrow().contains_key(&(window, key.clone()))),
        };
        if !open { continue }
        if let Some(f) = f.downcast_ref::<Dismiss<S>>() { release(s, &key, f, tx); }
    }
}

/// Where the popup keyed `popup` is in the window's points, wherever it is shown.
pub(crate) fn layout<S: 'static>(cx: &Cx<S>, popup: &UiKey) -> Option<[f32; 4]> { super::shared_popup::rect::<S>(popup).or_else(|| cx.layout(popup)) }

/// Whether a popup is open other than the one whose content is built now. A context menu opens in a dialog, and not behind one.
pub(crate) fn another_open<S: HasIx>(s: &S) -> bool { s.ix().popup.as_ref().is_some_and(|open| super::interaction::current_popup_scope().as_ref() != Some(open)) }

/// Where the control keyed `key` is in the window's points, also when it is in a popup of Rune's own host.
pub(crate) fn control<S: HasIx>(cx: &Cx<S>, key: &UiKey) -> Option<[f32; 4]> {
    super::shared_popup::of::<S>().and_then(|shared| shared.borrow_mut().anchor(key)).or_else(|| cx.window_layout(key))
}

/// Whether popups are elements of the page. A browser has no windows for them, so Ruwel needs none of its patches to Rune there.
const IN_PAGE: bool = cfg!(target_arch = "wasm32");

/// The place Rune gives the native popup `name`, in the window's points. In a page Ruwel calculates it, and the page is the screen.
#[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
pub(crate) fn place<S: 'static>(cx: &Cx<S>, name: &str, request: &PopupRequest, on_event: fn(&mut S, &str, PopupEvent, &mut Tx)) -> Option<[f32; 4]> {
    #[cfg(not(target_arch = "wasm32"))]
    return popup_api::place(cx, name, request, Some(on_event)).map(|p| p.rect);
    #[cfg(target_arch = "wasm32")]
    {
        let anchor = match &request.anchor { Anchor::Rect(r) => *r, Anchor::Key(key) => cx.layout(key)? };
        Some(popup_api::place_in_window(&screen(cx), anchor, request.size, request.min_size, &request.position).rect)
    }
}

/// The root of the native popup `name`. In a page it is a plain element with the same key.
pub(crate) fn native(name: &str) -> El {
    #[cfg(not(target_arch = "wasm32"))]
    return el().native_popup(name);
    #[cfg(target_arch = "wasm32")]
    el().key(format!("rune.native_popup/{name}")).instant_changes()
}

/// The screen Rune places popups against now ([`popup_api::screen`]), or the window alone outside a
/// commit and in a page.
fn screen<S>(cx: &Cx<S>) -> ScreenGeometry {
    if IN_PAGE { return ScreenGeometry::window(cx.window_size(), cx.env().scale) }
    popup_api::screen().unwrap_or_else(|| ScreenGeometry::window((0.0, 0.0), cx.env().scale))
}

/// The work area, in window points, of the display that holds the anchor `a` (window points).
fn work_area(screen: &ScreenGeometry, a: [f32; 4]) -> [f32; 4] {
    let [ox, oy] = screen.origin;
    popup_api::pick_monitor(&screen.monitors, [a[0] + ox, a[1] + oy, a[2], a[3]], Edge::TopLeft)
        .map_or([f32::MIN / 4.0, f32::MIN / 4.0, f32::MAX / 2.0, f32::MAX / 2.0], |m| [m.work[0] - ox, m.work[1] - oy, m.work[2], m.work[3]])
}

/// Where `provider` puts a popup of `size` points at the anchor `a` (window points) on the screen,
/// as Jewel's `JDialogRenderer` asks it: with the anchor relative to the screen of the display that
/// holds it, and that screen's size. The position comes back in window points, with the work area
/// it was computed in.
fn on_screen(screen: &ScreenGeometry, provider: &dyn PopupPositionProvider, a: [f32; 4], size: [f32; 2]) -> ((f32, f32), [f32; 4]) {
    let work = work_area(screen, a);
    let (x, y) = provider.calculate_position([a[0] - work[0], a[1] - work[1], a[2], a[3]], (work[2], work[3]), false, (size[0], size[1]));
    ((x + work[0], y + work[1]), work)
}

/// The work area, in window points, of the display that holds the anchor `a` (window points), from
/// the screen Rune places popups against now: for a popup that places itself, as the speed search's
/// input does.
pub(crate) fn work_area_at<S>(cx: &Cx<S>, a: [f32; 4]) -> [f32; 4] {
    match if IN_PAGE { Some(screen(cx)) } else { popup_api::screen() } {
        Some(screen) => work_area(&screen, a),
        None => [f32::MIN / 4.0, f32::MIN / 4.0, f32::MAX / 2.0, f32::MAX / 2.0],
    }
}

/// A popup whose top-left corner goes exactly on the anchor point, with nothing adjusted: the
/// position provider already placed it on the screen.
pub(crate) fn exactly() -> PopupPosition {
    PopupPosition { anchor_edge: Edge::TopLeft, gravity: Edge::BottomRight, offset: [0.0, 0.0], gap: [0.0, 0.0], adjust: Adjust::NONE, reactive: true }
}

/// [`PopupPlacement::Anchored`] as Rune's position: on `side` of the anchor, `gap` points away, its
/// `align` edge on the anchor's. It flips to the other side at the screen's edge and slides along it.
fn beside(side: rune::Side, align: rune::Align, gap: f32) -> PopupPosition {
    use rune::{Align, Side};
    let cross = |a: Align| match a { Align::Start => -1, Align::Center => 0, Align::End => 1 };
    // The anchor point and gravity on the cross axis: the start edge grows towards the end.
    let (ce, cg) = match cross(align) { -1 => (-1, 1), 0 => (0, 0), _ => (1, -1) };
    let (anchor_edge, gravity, gap, adjust) = match side {
        Side::Bottom => (Edge::from_xy(ce, 1), Edge::from_xy(cg, 1), [0.0, gap], Adjust::FLIP_Y | Adjust::SLIDE_X),
        Side::Top => (Edge::from_xy(ce, -1), Edge::from_xy(cg, -1), [0.0, gap], Adjust::FLIP_Y | Adjust::SLIDE_X),
        Side::Right => (Edge::from_xy(1, ce), Edge::from_xy(1, cg), [gap, 0.0], Adjust::FLIP_X | Adjust::SLIDE_Y),
        Side::Left => (Edge::from_xy(-1, ce), Edge::from_xy(-1, cg), [gap, 0.0], Adjust::FLIP_X | Adjust::SLIDE_Y),
    };
    PopupPosition { anchor_edge, gravity, offset: [0.0, 0.0], gap, adjust, reactive: true }
}

/// What the popup takes from its parent: nothing. A focusable popup that a click outside dismisses
/// asks Rune to leave a press in the window to the window (`PopupInput::AfterClick`), as Jewel's
/// `JDialogRenderer` does: the click reaches what it lands on, and the popup dismisses itself after
/// the release ([`outside_clicks`]). So does a popup whose content closes it itself
/// (`PopupProperties::dismissed_by_content`, a combo box's list). Any other popup Rune dismisses on a
/// press outside it, which still reaches the window, as Jewel's non-focusable popups
/// (`PopupInput::None`).
fn input(props: PopupProperties) -> PopupInput {
    // A modal popup is not dismissed by a press outside, and the press lands on the inert content.
    if (props.focusable && (props.dismiss_on_click_outside || props.modal)) || props.dismissed_by_content { PopupInput::AfterClick } else { PopupInput::None }
}

/// What Rune reports about a native popup (`popup_api::place`'s `on_event`). A dismissal goes to the
/// popup's `on_dismiss`, unless the popup's properties keep it open for that reason (a press outside,
/// Escape). A popup that Rune draws inside its window, because no native host shows the window's
/// popups, is a bug to fix: it prints one warning line on stderr, once per popup.
pub(super) fn on_popup<S: 'static>(s: &mut S, name: &str, event: PopupEvent, tx: &mut Tx) {
    match event {
        PopupEvent::Dismissed(reason) => {
            let Some((f, props)) = DISMISSALS.with(|d| d.borrow().get(name).cloned()) else { return };
            let keep = match reason {
                DismissReason::OutsideClick => !props.dismiss_on_click_outside,
                DismissReason::Escape => !props.dismiss_on_back_press,
                // Jewel closes a popup on an app switch only when a press outside would close it
                // (JDialogRenderer's `shouldDismissOnApplicationSwitch`, #623).
                DismissReason::ParentDeactivated => !props.dismiss_on_click_outside,
                _ => false,
            };
            if keep { return }
            if let Some(f) = f.downcast_ref::<Dismiss<S>>() {
                DISMISSING.with(|d| d.set(Some(reason)));
                f(s, tx);
                DISMISSING.with(|d| d.set(None));
            }
        }
        PopupEvent::InWindow => {
            if IN_WINDOW_WARNED.with(|w| w.borrow_mut().insert(name.to_owned())) { warn(&in_window_warning(name)) }
        }
        PopupEvent::Placed(_) => {}
    }
}

/// Whether the `on_dismiss` running now closes its popup because the app lost the focus: Rune
/// reports `DismissReason::ParentDeactivated` when the window loses focus. Jewel's
/// `JDialogRenderer` closes a popup on an application switch with `onDismissRequest(Keyboard)`
/// (`shouldDismissOnApplicationSwitch`, #623), so a menu reports that dismissal in `Keyboard`.
pub(crate) fn dismissing_for_app_switch() -> bool {
    DISMISSING.with(|d| d.get()) == Some(DismissReason::ParentDeactivated)
}

/// The warning line for a popup that Rune draws inside its window.
pub(crate) fn in_window_warning(name: &str) -> String {
    format!("ruwel: popup {name}: no native popup host shows this window's popups, so Rune draws it inside the window; Ruwel's popups are always native windows, so this is a bug to fix (docs/popups.md)")
}

#[cfg(test)]
thread_local! {
    /// The warnings printed on this thread, for the tests.
    pub(crate) static WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Prints `line` on stderr.
pub(super) fn warn(line: &str) {
    eprintln!("{line}");
    #[cfg(test)]
    WARNINGS.with(|w| w.borrow_mut().push(line.to_owned()));
}

/// Makes the headless runtime `rt` stand in for a native popup host, as the headless oracle does:
/// popups are placed on a virtual screen that reaches [`HEADLESS_SCREEN_MARGIN`] points past each
/// edge of the window, and the window does not draw them. Rune's tooling does the same for a
/// fixture's runs (`--popup-screen`, `fixtures::run_args`).
pub fn headless_host<S: 'static>(rt: &mut rune::Runtime<S>) {
    let (w, h) = rt.viewport;
    let m = HEADLESS_SCREEN_MARGIN;
    let screen = ScreenGeometry { origin: [m, m], monitors: vec![popup_api::Monitor::new([0.0, 0.0, w + 2.0 * m, h + 2.0 * m], rt.env.scale)] };
    rt.set_popup_screen(Some(screen), true, false);
}

/// What the opener's `on_key` returns while its popup is open: the key goes to the popup's
/// handlers, Escape that they leave dismisses the popup when `dismiss_on_back_press` is set, and the
/// key never reaches the content behind (`true`), as with Compose's focused layer.
pub fn forward_keys<S>(s: &mut S, ev: &KeyEvent, tx: &mut Tx, props: PopupProperties, handlers: &PopupHandlers<S>) -> bool {
    if !took(s, ev, tx, handlers) && ev.key == Key::Escape && props.dismiss_on_back_press { (handlers.on_dismiss)(s, tx) }
    true
}

/// Whether the popup's own handlers take the key.
fn took<S>(s: &mut S, ev: &KeyEvent, tx: &mut Tx, handlers: &PopupHandlers<S>) -> bool {
    // The preview handler runs once: here, unless a control inside the popup already ran it.
    let previewed = PREVIEWED.with(|c| c.replace(false));
    (!previewed && handlers.on_preview_key.as_ref().is_some_and(|f| f(s, ev, tx)))
        || handlers.on_key.as_ref().is_some_and(|f| f(s, ev, tx))
}

/// Tab or Shift+Tab, which move the focus.
fn moves_focus(ev: &KeyEvent) -> bool { ev.key == Key::Tab && !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo) }

/// [`forward_keys`] for a focusable popup keyed `popup`, with the focus outside it: Tab that the
/// popup's handlers leave moves the focus to the popup's first control, and Shift+Tab to its last,
/// as in Jewel's popup, which has a focus of its own (#982).
fn outer_keys<S>(s: &mut S, ev: &KeyEvent, tx: &mut Tx, props: PopupProperties, handlers: &PopupHandlers<S>, popup: &UiKey) -> bool {
    if !moves_focus(ev) { return forward_keys(s, ev, tx, props, handlers) }
    if took(s, ev, tx, handlers) { return true }
    if ev.mods.shift { tx.focus_previous_in(popup.as_str(), true) } else { tx.focus_next_in(popup.as_str(), true) }
    true
}

/// [`forward_keys`] with the focus inside the popup: Tab and Shift+Tab that the popup's handlers leave
/// go on to Rune, which moves the focus to the next or previous control. In a focusable popup it wraps
/// at the ends (`El::key_layer`); from one that isn't, it goes on to the
/// window's controls. In a modal popup Enter without modifiers goes on too, so that Rune presses the
/// popup's `El::default_button`. Rune looks for it only in the popup. Every other key stays in the popup.
fn inner_keys<S>(s: &mut S, ev: &KeyEvent, tx: &mut Tx, props: PopupProperties, handlers: &PopupHandlers<S>) -> bool {
    if !moves_focus(ev) && !(props.modal && ev.key == Key::Enter && ev.mods == Mods::default()) { return forward_keys(s, ev, tx, props, handlers) }
    took(s, ev, tx, handlers)
}

/// `el`, a Ruwel button keyed `key` that opens the popup: while `open(s)` holds, its keys go to the
/// popup ([`forward_keys`]); otherwise Space and Enter press it, as before. A Ruwel control keeps
/// one key handler, so this replaces the button's own, and the button's key release still
/// activates it only after a press it took. `open` may be a closure that captures what it needs,
/// such as the row the button is in.
pub fn button_opener<S: HasIx>(el: El, key: impl Into<UiKey>, open: impl Fn(&S) -> bool + 'static, props: PopupProperties, handlers: PopupHandlers<S>) -> El {
    let key: UiKey = key.into();
    el.on_key(move |s: &mut S, k, tx| {
        if open(s) { forward_keys(s, k, tx, props, &handlers) } else { super::activation::activation_key_down(s, &key, k, tx) }
    })
}

#[cfg(test)]
#[path = "popup_tests.rs"]
mod tests;
