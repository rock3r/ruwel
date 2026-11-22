//! In-window popups as Compose draws them (#224, for #205): Compose's `Popup` with
//! `PopupProperties(focusable = true)`, which Jewel's `PopupContainer` uses, drawn in the window
//! over its content.
//!
//! C is Compose ui-desktop 1.12.1, the version the oracle runs: `window/Popup.skiko.kt` (P) and
//! `scene/CanvasLayersComposeScene.skiko.kt` (L), under `skikoMain/androidx/compose/ui/`.
//!
//! What a focusable popup does, and how this module does it in Rune:
//!
//! - **The content behind keeps its focus.** The popup's layer can't move the window's focus (L:570),
//!   so the opener stays focused and keeps its outline, and the popup has a focus of its own: a press
//!   on the popup's button focuses it too. Rune has one focus, so a press outside the popup, on the
//!   layer under it, leaves Rune's focus where it is (`keeps_text_selection`), a press inside moves
//!   it into the popup, and the opener keeps its focus look in `Ix` until the popup closes and it
//!   takes Rune's focus back.
//! - **Every key goes to the popup** (L:292-293, 510-515): none reaches the content behind, not even
//!   Tab. A focusable popup is a Rune key layer (`El::key_layer`, rune-ruwel-input.patch, #225):
//!   while the focus is outside it, on the opener or on any control behind it, a text field
//!   included, every key goes to [`forward_keys`] and no further, and the focus stays where it is.
//!   While a control in the popup has the focus, the popup's own `on_key` calls [`forward_keys`],
//!   and a key a text field in the popup leaves, Escape among them, comes to the layer.
//!   Escape that the popup leaves dismisses it (P:423-436, Compose's back navigation).
//! - **A press outside dismisses the popup** on press, of any button (P:440-452), **and goes no
//!   further** (L:358-382): a layer that fills the window, under the popup, takes it. Rune sends a
//!   secondary press to no drag, so the layer observes that one as it goes down (`El::on_any_press`,
//!   rune-ruwel-input.patch, #234). That layer also takes hover and the wheel, as the content under
//!   a focusable layer isn't interactive (L:322-335, 421-423, 464-471): opening the popup ends the
//!   hover of what is under the pointer.
//! - **The content stays in the accessibility tree** (P:456): the layer is left out of it, and the
//!   popup's own content is in it. Rune's `El::modal` would hide the content behind and move the
//!   focus, which is why this isn't one.
//!
//! The popup is placed by Rune's [`El::anchored`] or by a [`PopupPositionProvider`] (Compose's
//! interface, with `clipPosition`, P:585-592), which reads the anchor's and the popup's rectangles
//! with `Cx::layout`.
//!
//! A popup that isn't focusable (Compose's default, and what Jewel's combo boxes ask for, J
//! `ComboBox.kt:250`) leaves the window alone: the focus and the keys stay where they are, the
//! content behind keeps its hover and takes its presses, and the popup is only drawn over it. Its
//! opener doesn't call [`opened`] and [`closed`], and handles the keys itself. Compose still
//! dismisses it on a press outside, of any button, without taking the press (P:440-452,
//! L:376-382). This layer leaves that to the popup's content: the combo boxes' popup sees each
//! press with `El::on_any_press` (rune-ruwel-input.patch, #234) and closes on one outside it
//! (#490).
//!
use super::HasIx;
use rune::{Cx, El, KeyEvent, Key, PointerButton, Tx, el};
use std::rc::Rc;

/// Compose's `PopupProperties`, for the parts this module does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupProperties {
    /// Takes the keys, and the pointer outside it (`consumePointerInputOutside`).
    pub focusable: bool,
    /// Escape dismisses it (`dismissOnBackPress`).
    pub dismiss_on_back_press: bool,
    /// A press outside dismisses it (`dismissOnClickOutside`).
    pub dismiss_on_click_outside: bool,
    /// The position is kept inside the window (`clippingEnabled`).
    pub clipping_enabled: bool,
    /// A focusable popup takes the presses, the hover and the wheel outside it
    /// (`consumePointerInputOutside`, true by default). Jewel's submenus set it false: a press
    /// outside reaches the menu under them, and they dismiss themselves (`ruwel::menu`).
    pub consume_pointer_input_outside: bool,
}
impl PopupProperties {
    /// What Jewel's `PopupContainer` passes: focusable, with Compose's other defaults.
    pub const FOCUSABLE: PopupProperties = PopupProperties { focusable: true, dismiss_on_back_press: true, dismiss_on_click_outside: true, clipping_enabled: true,
        consume_pointer_input_outside: true };
    /// What Jewel's combo boxes pass: `PopupProperties(focusable = false)`, Compose's default.
    pub const NOT_FOCUSABLE: PopupProperties = PopupProperties { focusable: false, ..PopupProperties::FOCUSABLE };
}

/// Compose's `PopupPositionProvider`: where the popup goes, in window points, from the anchor's
/// rectangle (`[x, y, w, h]`), the window's size, the layout direction and the popup's size.
pub trait PopupPositionProvider {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32);
}

/// `clipPosition` (P:585-592): the position moved inside the window on each axis where the popup is
/// smaller than the window, and 0 where it isn't.
pub fn clip_position(position: (f32, f32), content: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let axis = |p: f32, c: f32, w: f32| if c < w { p.clamp(0.0, w - c) } else { 0.0 };
    (axis(position.0, content.0, window.0), axis(position.1, content.1, window.1))
}

/// How the popup is placed: by Rune's `El::anchored` (`key`, side, alignment, gap), or by a
/// position provider and the element keyed `anchor`.
pub enum PopupPlacement {
    Anchored { anchor: &'static str, side: rune::Side, align: rune::Align, gap: f32 },
    Provider { anchor: &'static str, provider: Rc<dyn PopupPositionProvider> },
}

type Dismiss<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
type KeyHandler<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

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
}
impl<S> Clone for PopupHandlers<S> {
    fn clone(&self) -> Self {
        PopupHandlers { on_dismiss: self.on_dismiss.clone(), on_click: self.on_click.clone(), on_press: self.on_press.clone(),
                        on_preview_key: self.on_preview_key.clone(), on_key: self.on_key.clone(), covered_by: self.covered_by.clone() }
    }
}
impl<S> PopupHandlers<S> {
    pub fn dismiss(f: impl Fn(&mut S, &mut Tx) + 'static) -> PopupHandlers<S> {
        PopupHandlers { on_dismiss: Rc::new(f), on_click: None, on_press: None, on_preview_key: None, on_key: None, covered_by: Rc::new(Vec::new()) }
    }
    pub fn click(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }
    pub fn press(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.on_press = Some(Rc::new(f)); self }
    pub fn preview_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self { self.on_preview_key = Some(Rc::new(f)); self }
    pub fn key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self { self.on_key = Some(Rc::new(f)); self }
    pub fn covered_by(mut self, rects: Rc<Vec<[f32; 4]>>) -> Self { self.covered_by = rects; self }
}

/// Records that the popup keyed `key` opened: what was hovered goes behind it, as Compose's layer
/// takes the pointer from the window's content as soon as it opens (L:510-518), and the focused
/// control keeps its focus look while the popup is open.
pub fn opened<S: HasIx>(s: &mut S, key: &'static str) {
    let ix = s.ix_mut();
    ix.popup = Some(key.into());
    ix.hover_behind = ix.hovered.take();
    ix.focused_behind = ix.focused.clone();
}

/// Records that the open popup closed: the content behind takes the hover back, as Compose sends it
/// an `Enter` when the layer goes (L:523-529), and the control that had focus when it opened takes
/// Rune's focus back, which a control in the popup may have taken, or asked for in the same frame
/// (`Ix::focus_requested`): in Compose it never lost it. When nothing had it, nothing has it after:
/// the control in the popup leaves the tree, and Ruwel's runtimes keep no focus then
/// (`Runtime::set_focus_fallback`).
pub fn closed<S: HasIx>(s: &mut S, tx: &mut Tx) {
    let ix = s.ix_mut();
    if ix.popup.is_some() { ix.hovered = ix.hover_behind.take(); }
    ix.popup = None;
    let requested = ix.focus_requested.take();
    if let Some(k) = ix.focused_behind.take() && (ix.focused.as_ref() != Some(&k) || requested.is_some_and(|r| r != k)) { tx.focus(k, false) }
}

thread_local! {
    /// Each popup's preview key handler, by the popup's key, for the controls built inside it.
    static PREVIEWS: std::cell::RefCell<std::collections::HashMap<&'static str, Rc<dyn std::any::Any>>> = Default::default();
    /// Whether the key now being routed has been through its popup's preview handler, which a
    /// control inside the popup runs first: the popup's own `on_key` then doesn't run it again.
    static PREVIEWED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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

/// The key of the layer that fills the window under the popup keyed `key`.
fn layer_key(key: &str) -> String { format!("{key}__layer") }

/// The popup keyed `key`, with the content `content` builds inside it, to attach at the window root
/// after everything it covers. Keep it mounted only while the popup is open, between [`opened`] and
/// [`closed`].
pub fn popup_layer<S: HasIx>(cx: &Cx<S>, key: &'static str, props: PopupProperties, handlers: PopupHandlers<S>,
                               placement: PopupPlacement, content: impl FnOnce() -> El) -> El {
    // The popup. Its controls are built in its scope, so they take hover while the content behind
    // doesn't. A press on one of them focuses it, as Compose's popup has a focus of its own; the
    // opener keeps its focus look (`Ix::focused_behind`). While focus is inside the popup, the keys
    // go to the popup's handlers here, and none goes further.
    PREVIEWS.with(|m| match &handlers.on_preview_key {
        Some(f) => { m.borrow_mut().insert(key, Rc::new(f.clone()) as Rc<dyn std::any::Any>); }
        None => { m.borrow_mut().remove(key); }
    });
    let mut content = super::interaction::in_popup_scope(key, content);
    // The window's size, from the layer that fills it, is the popup's maximum, as Compose measures a
    // popup's content with the window's size as its constraints (P): a wider popup is as wide as the
    // window, and its text wraps. Until the layer is laid out, there is no maximum.
    let window = cx.layout(&layer_key(key)).map(|r| (r[2], r[3]));
    let max = window.filter(|(w, h)| *w > 0.0 && *h > 0.0);
    if let Some((w, h)) = max { content = content.max_w(w).max_h(h) }
    let window = window.unwrap_or((0.0, 0.0));
    let keys = handlers.clone();
    // A press inside the popup's bounds stays in it, of any button: Compose's layer calls its
    // outside listener only for a press outside the popup. So a press on what takes none, such as the
    // padding, stops at an element under the content that fills the panel: it doesn't reach the layer
    // under the popup and moves no focus. It is a child of its own, hidden from accessibility, so the
    // panel takes no role, as Jewel's popup has none.
    // Rune's drag doesn't say which button is down, so the primary button has an element of its own,
    // over the one for the others: a primary click there is `on_click`.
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
    let layer_keys = keys.clone();
    let mut panel = el().key(key).child(others).child(primary).child(content)
        .on_key(move |s: &mut S, k, tx| forward_keys(s, k, tx, props, &keys));
    // A focusable popup takes the keys while it is open, wherever the focus is (#225); one that
    // isn't leaves them where they go.
    if props.focusable { panel = panel.key_layer(move |s: &mut S, k, tx| forward_keys(s, k, tx, props, &layer_keys)) }
    if let Some((w, h)) = max { panel = panel.max_w(w).max_h(h) }
    panel = match placement {
        PopupPlacement::Anchored { anchor, side, align, gap } => panel.anchored(anchor, side, align, gap),
        PopupPlacement::Provider { anchor, provider } => {
            // The anchor's, the window's and the popup's rectangles from layout; until the popup is
            // measured it stays at the origin, and the view runs again in the same commit. The
            // anchor's is where it is drawn, after the scrolling of every viewport around it
            // (`Cx::window_layout`), as Compose places a popup from its anchor's window position
            // (#306); `Cx::layout` leaves the scrolling out.
            let size = cx.layout(key).map_or((0.0, 0.0), |r| (r[2], r[3]));
            let at = cx.window_layout(anchor).map_or((0.0, 0.0), |a| {
                let p = provider.calculate_position(a, window, false, size);
                if props.clipping_enabled { clip_position(p, size, window) } else { p }
            });
            panel.absolute(at.0, at.1)
        }
    };
    let dismiss = handlers.on_dismiss.clone();
    let outside = props.dismiss_on_click_outside;
    // Rune sends a secondary press to the element that opens a menu for it (`on_secondary_press`, on
    // the release), never to a drag. So the layer observes it as it goes down instead
    // (`El::on_any_press`, rune-ruwel-input.patch), and a secondary press outside the popup and
    // outside every popup over it dismisses it, as Compose's outside listener does (P:440-452).
    let (secondary_dismiss, panel_rect, covered_by) = (handlers.on_dismiss.clone(), cx.layout(key), handlers.covered_by.clone());
    let within = |r: &[f32; 4], [x, y]: [f32; 2]| x >= r[0] && y >= r[1] && x <= r[0] + r[2] && y <= r[1] + r[3];
    // The layer under the popup: it takes every press outside the popup, of any button, and the
    // hover and the wheel there, and keeps the focus where it is. Accessibility doesn't see it.
    let catcher = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().keeps_text_selection()
        .pointer_buttons([PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle])
        .on_drag(move |s: &mut S, d, tx| { super::interaction::note_press(s, d.phase); if d.phase == rune::Phase::Down && outside { dismiss(s, tx) } })
        .on_any_press(move |s: &mut S, seen: rune::el::PressSeen, tx| {
            if super::inspector::is_picking_active() { return }
            let (button, at) = (seen.button, seen.at);
            if button != PointerButton::Secondary || !outside { return }
            if panel_rect.is_some_and(|r| within(&r, at)) || covered_by.iter().any(|r| within(r, at)) { return }
            super::interaction::note_press(s, rune::Phase::Down);
            secondary_dismiss(s, tx);
        })
        .on_wheel(|_: &mut S, _, _| true);
    let layer = el().key(layer_key(key)).role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // A popup that isn't focusable, or that doesn't consume the pointer outside it, takes nothing
    // outside itself: the layer has no handler, so a press, the hover and the wheel go to the
    // content under it.
    if props.focusable && props.consume_pointer_input_outside { layer.child(catcher).child(panel) } else { layer.child(panel) }
}

/// What the opener's `on_key` returns while its popup is open: the key goes to the popup's
/// handlers, Escape that they leave dismisses the popup when `dismiss_on_back_press` is set, and the
/// key never reaches the content behind (`true`), as with Compose's focused layer.
pub fn forward_keys<S>(s: &mut S, ev: &KeyEvent, tx: &mut Tx, props: PopupProperties, handlers: &PopupHandlers<S>) -> bool {
    // The preview handler runs once: here, unless a control inside the popup already ran it.
    let previewed = PREVIEWED.with(|c| c.replace(false));
    let took = (!previewed && handlers.on_preview_key.as_ref().is_some_and(|f| f(s, ev, tx)))
        || handlers.on_key.as_ref().is_some_and(|f| f(s, ev, tx));
    if !took && ev.key == Key::Escape && props.dismiss_on_back_press { (handlers.on_dismiss)(s, tx) }
    true
}

/// `el`, a Ruwel button keyed `key` that opens the popup: while `open(s)` holds, its keys go to the
/// popup ([`forward_keys`]); otherwise Space and Enter press it, as before. A Ruwel control keeps
/// one key handler, so this replaces the button's own, and the button's key release still
/// activates it only after a press it took. `open` may be a closure that captures what it needs,
/// such as the row the button is in.
pub fn button_opener<S: HasIx>(el: El, key: &'static str, open: impl Fn(&S) -> bool + 'static, props: PopupProperties, handlers: PopupHandlers<S>) -> El {
    el.on_key(move |s: &mut S, k, tx| {
        if open(s) { forward_keys(s, k, tx, props, &handlers) } else { super::activation::activation_key_down(s, &key.into(), k, tx) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{ButtonKind, Ix, Theme, button};
    use rune::{Align, Env, KeyEvent, Mods, Runtime, ScrollSpec, Side, col, row, text};

    #[derive(Default)]
    struct St { ix: Ix, open: bool, item: u32, behind: u32, dismissed: u32, keys: Vec<String>, inside: u32 }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    fn handlers() -> PopupHandlers<St> {
        PopupHandlers::dismiss(|s: &mut St, tx| { s.open = false; s.dismissed += 1; closed(s, tx); })
            .key(|s: &mut St, k, _| { s.keys.push(format!("{:?}", k.key)); k.key == Key::Down })
            .click(|s: &mut St, _| s.inside += 1)
    }

    /// An Open button, a button and a scroll view behind the popup, and the popup below Open with an
    /// Item button inside.
    fn view(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }),
            "open", |s: &St| s.open, PopupProperties::FOCUSABLE, handlers());
        let content = col().key("scroll_content").children((0..20).map(|i| text(format!("Line {i}")).h(20.0)));
        let mut root = col().w_full().h_full().padding(16.0).gap(16.0)
            .child(row().child(open))
            .child(row().child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut St| s.behind += 1)))
            .child(col().key("scroller").w(120.0).h(60.0).scroll(ScrollSpec { stick_bottom: false }).child(content))
            // A row whose hover handler is written by hand, as an app's own list row.
            .child(crate::ruwel::interaction::track_hover::<St>(row().key("row").w(100.0).h(20.0), "row"));
        if s.open {
            let panel = || col().padding(8.0).fill(t.palette.gray(14))
                .child(button(s, t, "item", "Item", ButtonKind::Outlined, true, |s: &mut St| s.item += 1));
            root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
                PopupPlacement::Anchored { anchor: "open", side: Side::Right, align: Align::Start, gap: 2.0 }, panel));
        }
        root
    }

    fn runtime() -> Runtime<St> {
        let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle<T>(rt: &mut Runtime<T>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn centre(rt: &Runtime<St>, k: &str) -> (f32, f32) { rt.find(k).unwrap_or_else(|| panic!("no element {k}")) }
    fn click(rt: &mut Runtime<St>, k: &str) {
        let (x, y) = centre(rt, k);
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
    }
    fn key(rt: &mut Runtime<St>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt);
    }
    fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }

    /// The opener keeps its focus while the popup is open. A press inside the popup focuses its item,
    /// as Compose's popup has a focus of its own, while the opener keeps its focus look; when the
    /// popup closes, the opener takes the focus back.
    #[test]
    fn the_opener_keeps_its_focus_look_and_gets_the_focus_back() {
        let mut rt = runtime();
        click(&mut rt, "open");
        assert!(rt.state.open);
        assert_eq!(focused(&rt).as_deref(), Some("open"));
        click(&mut rt, "item");
        assert_eq!((rt.state.item, rt.state.open, focused(&rt).as_deref()), (1, true, Some("item")));
        assert!(rt.state.ix.state("open", true).focused && rt.state.ix.state("item", true).focused, "both look focused");
        key(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("item"), "Tab doesn't leave the popup");
        key(&mut rt, Key::Escape);
        assert_eq!((rt.state.open, focused(&rt).as_deref()), (false, Some("open")));
        assert!(rt.state.ix.state("open", true).focused);
    }

    /// A press inside the popup's bounds that lands on no control, here on its 8 pt padding, with
    /// any button, doesn't dismiss it, as in Jewel, and leaves the focus where it was.
    #[test]
    fn a_press_on_the_popups_padding_leaves_it_open() {
        let mut rt = runtime();
        click(&mut rt, "open");
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("popup")).expect("the panel").rect;
        let (x, y) = (r[0] + 3.0, r[1] + 3.0);
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        rt.button_down(x, y, PointerButton::Middle); rt.button_up(x, y, PointerButton::Middle); settle(&mut rt);
        rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        assert_eq!((rt.state.open, rt.state.dismissed), (true, 0));
        assert_eq!(focused(&rt).as_deref(), Some("open"));
    }

    /// A primary click inside the popup that no control takes is the popup's `on_click`, as a Compose
    /// `onClick` on its container: on the padding, yes; with the secondary or the middle button, or
    /// on the item, which takes it itself, no.
    #[test]
    fn a_primary_click_on_the_popup_outside_its_controls_is_its_on_click() {
        let mut rt = runtime();
        click(&mut rt, "open");
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("popup")).expect("the panel").rect;
        let (x, y) = (r[0] + 3.0, r[1] + 3.0);
        rt.button_down(x, y, PointerButton::Middle); rt.button_up(x, y, PointerButton::Middle); settle(&mut rt);
        rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        assert_eq!(rt.state.inside, 0);
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!((rt.state.inside, rt.state.open), (1, true));
        click(&mut rt, "item");
        assert_eq!((rt.state.inside, rt.state.item), (1, 1));
    }

    /// An element behind the popup whose hover handler is written by hand, with
    /// `interaction::track_hover`, takes no hover while the popup is open, and takes it back when it
    /// closes.
    #[test]
    fn a_hand_written_hover_handler_behind_the_popup_takes_no_hover() {
        let mut rt = runtime();
        click(&mut rt, "open");
        let (x, y) = centre(&rt, "row");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!((rt.state.ix.hovered.as_deref(), rt.state.ix.hover_behind.as_deref()), (None, Some("row")));
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("row"));
    }

    /// A popup that isn't focusable takes nothing outside itself: the button behind it keeps its
    /// hover and takes a press, and the opener keeps the focus.
    #[test]
    fn a_popup_that_isnt_focusable_leaves_the_content_behind_alone() {
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).gap(16.0)
                .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| s.open = true)))
                .child(row().child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut St| s.behind += 1)));
            if s.open {
                root = root.child(popup_layer(cx, "popup", PopupProperties::NOT_FOCUSABLE, handlers(),
                    PopupPlacement::Anchored { anchor: "open", side: Side::Right, align: Align::Start, gap: 2.0 },
                    || col().padding(8.0).child(text("Not focusable"))));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(St::default(), v, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        click(&mut rt, "open");
        assert!(rt.state.open);
        let (x, y) = centre(&rt, "behind");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("behind"));
        rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!((rt.state.behind, rt.state.dismissed), (1, 0), "the press reaches the button; nothing here dismisses");
    }

    /// A press on a control in a popup that isn't focusable focuses it, as Jewel's Got It tooltip
    /// does, and the control that had the focus keeps its focus look meanwhile: Compose's popup has
    /// a focus of its own (#332). The look goes when the focus moves on behind the popup, and when
    /// the popup's control loses the focus to nothing.
    #[test]
    fn the_focus_look_stays_behind_a_popup_that_isnt_focusable() {
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).gap(16.0)
                .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| s.open = true)))
                .child(row().child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut St| s.behind += 1)));
            if s.open {
                root = root.child(popup_layer(cx, "popup", PopupProperties::NOT_FOCUSABLE, handlers(),
                    PopupPlacement::Anchored { anchor: "open", side: Side::Right, align: Align::Start, gap: 2.0 },
                    || col().padding(8.0)
                        .child(button(s, t, "item", "Item", ButtonKind::Outlined, true, |s: &mut St| s.item += 1))
                        .child(button(s, t, "item2", "Item 2", ButtonKind::Outlined, true, |s: &mut St| s.item += 1))));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(St::default(), v, (360.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        click(&mut rt, "open");
        assert_eq!((rt.state.open, focused(&rt).as_deref()), (true, Some("open")));
        click(&mut rt, "item");
        assert_eq!((rt.state.item, focused(&rt).as_deref()), (1, Some("item")));
        assert!(rt.state.ix.state("item", true).focused && rt.state.ix.state("open", true).focused, "both look focused");
        click(&mut rt, "item2");
        assert_eq!(focused(&rt).as_deref(), Some("item2"));
        assert!(rt.state.ix.state("open", true).focused, "the focus moved inside the popup: Open keeps its look");
        assert!(!rt.state.ix.state("item", true).focused);
        rt.update(|_, tx| tx.focus("open", false));
        settle(&mut rt);
        assert!(rt.state.ix.state("open", true).focused && !rt.state.ix.state("item2", true).focused);
        click(&mut rt, "item");
        click(&mut rt, "behind");
        assert_eq!(focused(&rt).as_deref(), Some("behind"));
        assert!(!rt.state.ix.state("open", true).focused, "the focus moved on behind the popup");
        click(&mut rt, "item");
        assert!(rt.state.ix.state("behind", true).focused, "Behind keeps its look now");
        rt.update(|_, tx| tx.blur());
        settle(&mut rt);
        assert!(!rt.state.ix.state("behind", true).focused, "the popup's control lost the focus to nothing");
        // A control behind that loses the focus to nothing has no look to keep: a later press in the
        // popup doesn't give it one back, with the clock running or paused, as in a timed fixture.
        for dt in [1.0 / 60.0, 0.0] {
            let step = |rt: &mut Runtime<St>| for _ in 0..10 { rt.frame(dt); };
            rt.update(|_, tx| tx.focus("open", false));
            step(&mut rt);
            rt.update(|_, tx| tx.blur());
            step(&mut rt);
            let (x, y) = centre(&rt, "item");
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); step(&mut rt);
            assert_eq!(focused(&rt).as_deref(), Some("item"), "dt {dt}");
            assert!(!rt.state.ix.state("open", true).focused, "Open lost the focus to nothing before the press, dt {dt}");
        }
    }

    /// Closing the popup clears what Ix kept behind it: the hover and the focus look behind are
    /// None again, so a later popup starts clean.
    #[test]
    fn closing_clears_what_was_kept_behind_the_popup() {
        let mut rt = runtime();
        click(&mut rt, "open");
        click(&mut rt, "item");
        let (x, y) = centre(&rt, "behind");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!((rt.state.ix.hover_behind.as_deref(), rt.state.ix.focused_behind.as_deref()), (Some("behind"), Some("open")));
        key(&mut rt, Key::Escape);
        assert_eq!((rt.state.ix.popup.as_deref(), rt.state.ix.hover_behind.as_deref(), rt.state.ix.focused_behind.as_deref()), (None, None, None));
    }

    /// A control behind the popup that loses its focus to another control behind it, not to the
    /// popup, doesn't keep its focus look.
    #[test]
    fn a_focus_that_moves_behind_the_popup_takes_the_look_with_it() {
        let mut rt = runtime();
        click(&mut rt, "open");
        rt.update(|_, tx| tx.focus("behind", false));
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some("behind"));
        assert!(!rt.state.ix.state("open", true).focused, "the Open button lost its focus to Behind");
        assert!(rt.state.ix.state("behind", true).focused);
        assert_eq!(rt.state.ix.focused_behind.as_deref(), None);
    }

    /// With focus on a control inside the popup, the popup's preview handler sees each key before
    /// that control, as Compose calls `onPreviewKeyEvent` before the popup's content, and only once:
    /// a preview that takes Space keeps it from pressing the item, and one that leaves it lets the
    /// item be pressed, as Jewel's item is by Space and Enter.
    #[test]
    fn the_popups_preview_handler_sees_a_key_before_the_control_in_focus() {
        #[derive(Default)]
        struct P { ix: Ix, open: bool, item: u32, previews: u32, take_space: bool }
        impl HasIx for P {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn h() -> PopupHandlers<P> {
            PopupHandlers::dismiss(|s: &mut P, tx| { s.open = false; closed(s, tx) })
                .preview_key(|s: &mut P, k, _| { s.previews += 1; s.take_space && k.key == Key::Text(" ".into()) })
        }
        fn v(s: &P, cx: &mut rune::Cx<P>) -> El {
            let t = &Theme::light();
            let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut P| { s.open = true; opened(s, "popup") }),
                "open", |s: &P| s.open, PopupProperties::FOCUSABLE, h());
            let mut root = col().w_full().h_full().padding(16.0).child(row().child(open));
            if s.open {
                root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, h(),
                    PopupPlacement::Anchored { anchor: "open", side: Side::Right, align: Align::Start, gap: 2.0 },
                    || col().padding(8.0).child(button(s, t, "item", "Item", ButtonKind::Outlined, true, |s: &mut P| s.item += 1))));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(P { take_space: true, ..P::default() }, v, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        let click = |rt: &mut Runtime<P>, k: &str| { let (x, y) = rt.find(k).unwrap(); rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt); };
        let press = |rt: &mut Runtime<P>, k: Key| { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); };
        click(&mut rt, "open");
        click(&mut rt, "item");
        assert_eq!(rt.state.item, 1);
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!((rt.state.item, rt.state.previews), (1, 1), "the preview took Space before the item");
        rt.update(|s, _| s.take_space = false);
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!((rt.state.item, rt.state.previews), (2, 2), "the preview left Space: the item is pressed");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.previews, 3, "a key the item leaves goes through the preview once");
    }

    /// A press outside dismisses the popup, of any button, and reaches nothing behind it: the Open
    /// button doesn't toggle the popup open again, and Behind isn't pressed.
    #[test]
    fn a_press_outside_dismisses_and_goes_no_further() {
        let mut rt = runtime();
        click(&mut rt, "open");
        click(&mut rt, "behind");
        assert_eq!((rt.state.open, rt.state.behind, rt.state.dismissed), (false, 0, 1));
        click(&mut rt, "open");
        click(&mut rt, "open");
        assert_eq!((rt.state.open, rt.state.dismissed), (false, 2), "a press on the opener is outside the popup");
        click(&mut rt, "open");
        let (x, y) = centre(&rt, "behind");
        rt.button_down(x, y, PointerButton::Middle); rt.button_up(x, y, PointerButton::Middle); settle(&mut rt);
        assert_eq!((rt.state.open, rt.state.dismissed), (false, 3), "the middle button too");
        click(&mut rt, "open");
        rt.button_down(x, y, PointerButton::Secondary);
        settle(&mut rt);
        assert_eq!((rt.state.open, rt.state.dismissed), (false, 4), "the secondary button too, as it goes down");
        rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        assert_eq!((rt.state.open, rt.state.behind, rt.state.dismissed), (false, 0, 4), "and its release does nothing more");
    }

    /// Opening the popup ends the hover of what is under the pointer, the content behind gets no
    /// hover while it is open, the popup's own controls do, and closing it gives the hover back to
    /// what the pointer is over, as Compose's layer does.
    #[test]
    fn the_content_behind_loses_its_hover_and_gets_it_back() {
        let mut rt = runtime();
        click(&mut rt, "open");
        assert_eq!(rt.state.ix.hovered.as_deref(), None, "the Open button under the pointer");
        let (x, y) = centre(&rt, "behind");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), None, "Behind");
        let (ix, iy) = centre(&rt, "item");
        rt.pointer_move(ix, iy); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("item"), "the popup's own control");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), None);
        key(&mut rt, Key::Escape);
        assert_eq!((rt.state.open, rt.state.ix.hovered.as_deref()), (false, Some("behind")), "closed: Behind is hovered again");
    }

    /// The wheel outside the popup scrolls nothing behind it.
    #[test]
    fn the_wheel_outside_scrolls_nothing() {
        let mut rt = runtime();
        let top = |rt: &Runtime<St>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("scroll_content")).unwrap().rect[1];
        let (x, y) = centre(&rt, "scroller");
        let before = top(&rt);
        rt.pointer_move(x, y); rt.wheel_xy(x, y, 0.0, -30.0); settle(&mut rt);
        assert!(top(&rt) < before, "without the popup the wheel scrolls");
        let scrolled = top(&rt);
        click(&mut rt, "open");
        rt.pointer_move(x, y); rt.wheel_xy(x, y, 0.0, -30.0); settle(&mut rt);
        assert_eq!(top(&rt), scrolled);
    }

    /// While the popup is open, every key goes to it through the opener: Tab doesn't move the focus,
    /// Space doesn't press the opener, the popup's handler hears the keys, and Escape dismisses it.
    #[test]
    fn keys_go_to_the_popup_and_escape_dismisses_it() {
        let mut rt = runtime();
        click(&mut rt, "open");
        key(&mut rt, Key::Tab);
        assert_eq!((focused(&rt).as_deref(), rt.state.open), (Some("open"), true));
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!((rt.state.ix.pressed.as_deref(), rt.state.open), (None, true), "Space doesn't press the opener");
        key(&mut rt, Key::Down);
        assert_eq!(rt.state.keys.len(), 3);
        key(&mut rt, Key::Escape);
        assert_eq!((rt.state.open, rt.state.dismissed), (false, 1));
        key(&mut rt, Key::Text(" ".into()));
        assert!(rt.state.open, "with the popup closed, Space presses the opener again");
    }

    /// The content behind stays in the accessibility tree with the popup's content, and the layer
    /// under the popup isn't in it.
    #[test]
    fn the_content_behind_stays_in_the_accessibility_tree() {
        let mut rt = runtime();
        click(&mut rt, "open");
        let tree = rt.accessibility_json().to_string();
        for k in ["\"open\"", "\"behind\"", "\"item\"", "\"popup\""] { assert!(tree.contains(k), "{k} in {tree}") }
        assert!(!tree.contains("popup__layer"), "the layer isn't in the tree");
    }

    /// #225: a popup gets every key while it is open, also when the focus is on a control behind it
    /// that is not its opener. Compose sends each key to the focused layer only, and to the content
    /// behind only when no layer has focus (`CanvasLayersComposeScene.skiko.kt` 292-293), so here
    /// Down, Space, Return and a letter go to the popup, Escape dismisses it, and neither the Behind
    /// button nor the text field behind hears a key.
    mod key_layer {
        use super::*;
        use rune::TextEdit;

        #[derive(Default)]
        pub(super) struct K { pub ix: Ix, pub open: bool, pub behind: u32, pub dismissed: u32, pub keys: Vec<String>, pub field: TextEdit, pub pop_field: TextEdit }
        impl HasIx for K {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn h() -> PopupHandlers<K> {
            PopupHandlers::dismiss(|s: &mut K, tx| { s.open = false; s.dismissed += 1; closed(s, tx) })
                .key(|s: &mut K, k, _| { s.keys.push(format!("{:?}", k.key)); k.key != Key::Escape })
        }
        /// A text input keyed `key` itself, so the test can focus it: Ruwel's text field keys its box.
        fn field(t: &Theme, key: &'static str, edit: &TextEdit, access: fn(&mut K) -> &mut TextEdit) -> El {
            rune::text_input(edit, t.body()).rounded_lines().trim_lines().single_line().key(key).w(120.0).on_edit(move |s: &mut K| access(s))
        }
        fn v(s: &K, cx: &mut rune::Cx<K>) -> El {
            let t = &Theme::light();
            let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut K| { s.open = true; opened(s, "popup") }),
                "open", |s: &K| s.open, PopupProperties::FOCUSABLE, h());
            let mut root = col().w_full().h_full().padding(16.0).gap(8.0).child(row().child(open))
                .child(row().child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut K| s.behind += 1)))
                .child(field(t, "field", &s.field, |s: &mut K| &mut s.field));
            if s.open {
                root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, h(),
                    PopupPlacement::Anchored { anchor: "open", side: Side::Right, align: Align::Start, gap: 2.0 },
                    || col().padding(8.0).child(text("Item"))
                        .child(field(t, "pop_field", &s.pop_field, |s: &mut K| &mut s.pop_field))));
            }
            root
        }
        pub(super) fn rt() -> Runtime<K> {
            let mut rt = crate::ruwel::fonts::runtime(K::default(), v, (320.0, 240.0), Env::new(false, 2.0));
            settle(&mut rt);
            let (x, y) = rt.find("open").unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            assert!(rt.state.open);
            rt
        }
        pub(super) fn press(rt: &mut Runtime<K>, k: Key) {
            rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt);
        }
        pub(super) fn focus(rt: &mut Runtime<K>, k: &'static str) {
            rt.update(move |_, tx| tx.focus(k, false)); settle(rt);
            assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some(k));
        }
        /// What happened, as one line: the keys the popup heard, the Behind button's presses, the
        /// field's text, and whether the popup is still open.
        pub(super) fn seen(rt: &Runtime<K>) -> String {
            format!("popup heard {:?}; behind pressed {}; field text {:?}; open {}", rt.state.keys, rt.state.behind, rt.state.field.text, rt.state.open)
        }
    }

    #[test]
    fn keys_go_to_the_popup_while_a_control_behind_it_has_focus() {
        use key_layer::*;
        let mut rt = rt();
        focus(&mut rt, "behind");
        for k in [Key::Down, Key::Text(" ".into()), Key::Enter, Key::Escape] { press(&mut rt, k) }
        assert_eq!(seen(&rt), "popup heard [\"Down\", \"Text(\\\" \\\")\", \"Enter\", \"Escape\"]; behind pressed 0; field text \"\"; open false");
    }

    #[test]
    fn keys_go_to_the_popup_while_a_text_field_behind_it_has_focus() {
        use key_layer::*;
        let mut rt = rt();
        focus(&mut rt, "field");
        for k in [Key::Text("a".into()), Key::Down, Key::Escape] { press(&mut rt, k) }
        assert_eq!(seen(&rt), "popup heard [\"Text(\\\"a\\\")\", \"Down\", \"Escape\"]; behind pressed 0; field text \"\"; open false");
    }

    /// A text field inside the popup has the focus. Escape closes the popup, as in Compose: its text
    /// field leaves Escape, and an Escape nothing takes is a back event, which a focusable popup's
    /// back handler takes (`ComposeSceneMediator.desktop.kt` 605-608, `Popup.skiko.kt` 421-437).
    #[test]
    fn escape_in_a_text_field_inside_the_popup_closes_it() {
        use key_layer::*;
        let mut rt = rt();
        focus(&mut rt, "pop_field");
        press(&mut rt, Key::Text("a".into()));
        press(&mut rt, Key::Escape);
        assert_eq!(format!("{}; pop field text {:?}", seen(&rt), rt.state.pop_field.text),
            "popup heard [\"Escape\"]; behind pressed 0; field text \"\"; open false; pop field text \"a\"");
    }

    #[test]
    fn clip_position_keeps_the_popup_inside_the_window() {
        assert_eq!(clip_position((200.0, -10.0), (50.0, 40.0), (240.0, 140.0)), (190.0, 0.0));
        assert_eq!(clip_position((20.0, 30.0), (50.0, 40.0), (240.0, 140.0)), (20.0, 30.0));
        assert_eq!(clip_position((20.0, 30.0), (300.0, 200.0), (240.0, 140.0)), (0.0, 0.0), "wider than the window: 0");
    }

    /// A position provider places the popup from the anchor's and the popup's measured rectangles,
    /// clamped into the window.
    #[test]
    fn a_position_provider_places_the_popup_inside_the_window() {
        struct RightOf;
        impl PopupPositionProvider for RightOf {
            fn calculate_position(&self, a: [f32; 4], _: (f32, f32), _: bool, _: (f32, f32)) -> (f32, f32) { (a[0] + a[2] + 400.0, a[1]) }
        }
        fn v(_: &St, cx: &mut rune::Cx<St>) -> El {
            col().w_full().h_full().child(el().key("anchor").size(40.0, 20.0))
                .child(popup_layer(cx, "p", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|_: &mut St, _| {}),
                    PopupPlacement::Provider { anchor: "anchor", provider: Rc::new(RightOf) }, || el().size(50.0, 30.0)))
        }
        let mut rt = crate::ruwel::fonts::runtime(St::default(), v, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("p")).unwrap().rect;
        assert_eq!((r[0], r[1], r[2], r[3]), (270.0, 0.0, 50.0, 30.0));
    }

    #[derive(Default)]
    struct Openers { ix: Ix, open: [bool; 2], forwarded: [u32; 2] }
    impl HasIx for Openers {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// Openers built from rows, each `open` capturing its row's index (#442): a key on an opener
    /// goes to the popup only when its own row's popup is open.
    #[test]
    fn open_captures_its_row() {
        fn rows_view(s: &Openers, _: &mut rune::Cx<Openers>) -> El {
            let t = &Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (r, key) in ["open_0", "open_1"].into_iter().enumerate() {
                let handlers = PopupHandlers::dismiss(|_: &mut Openers, _| {}).key(move |s: &mut Openers, _, _| { s.forwarded[r] += 1; true });
                let b = button(s, t, key, "Open", ButtonKind::Outlined, true, |_: &mut Openers| {});
                c = c.child(row().child(button_opener(b, key, move |s: &Openers| s.open[r], PopupProperties::FOCUSABLE, handlers)));
            }
            c
        }
        let s = Openers { open: [false, true], ..Openers::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (200.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let down = KeyEvent { key: Key::Down, mods: Mods::default() };
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.1);
        rt.key(down.clone());
        rt.frame(0.2);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.3);
        rt.key(down);
        rt.frame(0.4);
        assert_eq!(rt.state.forwarded, [0, 1]);
    }
}
