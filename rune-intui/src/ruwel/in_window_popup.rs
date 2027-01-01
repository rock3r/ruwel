//! The in-window popup: a popup drawn inside its window, over the window's content, as Compose's
//! `Popup` draws one (#224, for #205). **Not recommended, and not used by any Ruwel component.**
//!
//! Every Ruwel component's popup is a native popup window ([`super::popup`], #389): a popup menu, a
//! combo box's list, a tooltip and the others never draw inside their window, and nothing switches
//! them to do so. This primitive stays only for an app's own special cases, where a popup must stay
//! inside its window: a popup that must be clipped by the window, or a window in a host that can
//! show no native popup. Such a popup is clipped to the window, cannot reach past its edges, and
//! looks and behaves unlike Jewel's popups, which are windows of their own. Prefer
//! [`super::popup::popup_layer`].
//!
//! It keeps the same rules as the native popup, the ones of Compose's `Popup` with
//! `PopupProperties(focusable = true)` (see [`super::popup`] for the sources): the content behind
//! keeps its focus, every key goes to the popup, a press outside dismisses the popup and goes no
//! further, the hover and the wheel outside go to no control behind, and the content stays in the
//! accessibility tree. The differences:
//!
//! - **Placement.** The popup is placed in the window: by Rune's [`El::anchored`] or by a
//!   [`PopupPositionProvider`] given the window's size, with Compose's `clipPosition` (P:585-592)
//!   when `clipping_enabled`. It is at most as large as the window, as Compose measures a popup's
//!   content with the window's size as its constraints: a wider popup is as wide as the window, and
//!   its text wraps.
//! - **Dismissal.** Only the shield under a focusable popup dismisses it (a press outside), and
//!   Escape that the popup's handlers leave. Rune reports nothing about it.
//! - **A popup that isn't focusable** is only drawn over the content: a control that opens one
//!   closes it when it loses the focus. A press of another button, and a primary press on empty
//!   space in a window that keeps the focus there (`preserve_focus_on_press`, as Compose does),
//!   leave the popup open, where Compose closes it.
//!
//! P is Compose ui-desktop 1.12.1's `window/Popup.skiko.kt`, L its
//! `scene/CanvasLayersComposeScene.skiko.kt`.
use super::HasIx;
use super::popup::{PopupHandlers, PopupPlacement, PopupProperties, clip_position, layer_key, panel, shield};
#[cfg(doc)]
use super::popup::PopupPositionProvider;
use rune::{Cx, El, el};

/// Records that the in-window popup keyed `key` opened, as [`super::popup::opened`] does for a native
/// one, with Compose's rule for the hover: what was hovered goes behind the popup, as Compose's layer
/// takes the pointer from the window's content as soon as it opens (L:510-518), and the content
/// behind takes no hover while the popup is open. [`super::popup::closed`] records that it closed.
pub fn opened<S: HasIx>(s: &mut S, key: impl Into<super::UiKey>) {
    super::popup::opened(s, key);
    let ix = s.ix_mut();
    ix.popup_in_window = true;
    ix.hover_behind = ix.hovered.take();
}

/// The popup keyed `key`, with the content `content` builds inside it, drawn inside the window, to
/// attach at the window root after everything it covers. Keep it mounted only while the popup is
/// open, between [`opened`] and [`super::popup::closed`]. Not recommended: see the
/// module's documentation, and use [`super::popup::popup_layer`], a native popup, instead.
pub fn in_window_popup_layer<S: HasIx>(cx: &Cx<S>, key: impl Into<super::UiKey>, props: PopupProperties, handlers: PopupHandlers<S>,
                                       placement: PopupPlacement, content: impl FnOnce() -> El) -> El {
    let key: super::UiKey = key.into();
    let key = &key;
    super::popup::register_preview(key, &handlers);
    let mut content = super::interaction::in_popup_scope(key.clone(), content);
    // The window's size, from the layer that fills it, is the popup's maximum. Until the layer is
    // laid out, there is no maximum.
    let window = cx.layout(&layer_key(key)).map(|r| (r[2], r[3]));
    let max = window.filter(|(w, h)| *w > 0.0 && *h > 0.0);
    if let Some((w, h)) = max { content = content.max_w(w).max_h(h) }
    let window = window.unwrap_or((0.0, 0.0));
    let mut panel = panel(key, props, &handlers, content, false);
    if let Some((w, h)) = max { panel = panel.max_w(w).max_h(h) }
    panel = match placement {
        PopupPlacement::Anchored { anchor, side, align, gap } => panel.anchored(anchor.as_str(), side, align, gap),
        PopupPlacement::Provider { anchor, provider } => {
            // The anchor's, the window's and the popup's rectangles from layout; until the popup is
            // measured it stays at the origin, and the view runs again in the same commit. The
            // anchor's is where it is drawn, after the scrolling of every viewport around it
            // (`Cx::window_layout`), as Compose places a popup from its anchor's window position
            // (#306); `Cx::layout` leaves the scrolling out.
            let size = cx.layout(key).map_or((0.0, 0.0), |r| (r[2], r[3]));
            let at = cx.window_layout(&anchor).map_or((0.0, 0.0), |a| {
                let p = provider.calculate_position(a, window, false, size);
                if props.clipping_enabled { clip_position(p, size, window) } else { p }
            });
            panel.absolute(at.0, at.1)
        }
    };
    let layer = el().key(layer_key(key)).role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // A popup that isn't focusable, or that doesn't consume the pointer outside it, takes nothing
    // outside itself: the layer has no handler, so a press, the hover and the wheel go to the
    // content under it.
    match shield(cx, key, props, &handlers) {
        Some(shield) => layer.child(shield).child(panel),
        None => layer.child(panel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::popup::{PopupPositionProvider, button_opener, closed};
    use rune::{Key, PointerButton};
    use std::rc::Rc;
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
            root = root.child(in_window_popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
                PopupPlacement::Anchored { anchor: "open".into(), side: Side::Right, align: Align::Start, gap: 2.0 }, panel));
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
    /// closes. Since Rune 4918969f, Rune gives the hover only to the topmost element under the
    /// pointer, here the popup's shield, so the element behind hears nothing while the popup is open,
    /// as Compose's content behind a popup layer does; Rune hovers it again when the popup closes.
    #[test]
    fn a_hand_written_hover_handler_behind_the_popup_takes_no_hover() {
        let mut rt = runtime();
        click(&mut rt, "open");
        let (x, y) = centre(&rt, "row");
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!((rt.state.ix.hovered.as_deref(), rt.state.ix.hover_behind.as_deref()), (None, None));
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
                root = root.child(in_window_popup_layer(cx, "popup", PopupProperties::NOT_FOCUSABLE, handlers(),
                    PopupPlacement::Anchored { anchor: "open".into(), side: Side::Right, align: Align::Start, gap: 2.0 },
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
                root = root.child(in_window_popup_layer(cx, "popup", PopupProperties::NOT_FOCUSABLE, handlers(),
                    PopupPlacement::Anchored { anchor: "open".into(), side: Side::Right, align: Align::Start, gap: 2.0 },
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
            // Since Rune 4918969f, `Tx::blur` takes effect with the view it rebuilds, and the
            // blurred control hears it at the next commit: an app's own change makes one, as here.
            rt.update(|_, _| {});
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
        // The control behind takes no hover under the popup's shield (Rune 4918969f hovers only the
        // topmost element), so only the hover it had when the popup opened would be kept.
        assert_eq!((rt.state.ix.hover_behind.as_deref(), rt.state.ix.focused_behind.as_deref()), (None, Some("open")));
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
                root = root.child(in_window_popup_layer(cx, "popup", PopupProperties::FOCUSABLE, h(),
                    PopupPlacement::Anchored { anchor: "open".into(), side: Side::Right, align: Align::Start, gap: 2.0 },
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

    /// While the popup is open, every key goes to it through the opener: Space doesn't press the
    /// opener, Tab moves the focus to the popup's control, the popup's handler hears the keys, and Escape
    /// dismisses it.
    #[test]
    fn keys_go_to_the_popup_and_escape_dismisses_it() {
        let mut rt = runtime();
        click(&mut rt, "open");
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!((rt.state.ix.pressed.as_deref(), rt.state.open), (None, true), "Space doesn't press the opener");
        key(&mut rt, Key::Tab);
        assert_eq!((focused(&rt).as_deref(), rt.state.open), (Some("item"), true));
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
            rune::text_input(edit, t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().key(key).w(120.0).on_edit(move |s: &mut K| access(s))
        }
        fn v(s: &K, cx: &mut rune::Cx<K>) -> El {
            let t = &Theme::light();
            let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut K| { s.open = true; opened(s, "popup") }),
                "open", |s: &K| s.open, PopupProperties::FOCUSABLE, h());
            let mut root = col().w_full().h_full().padding(16.0).gap(8.0).child(row().child(open))
                .child(row().child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut K| s.behind += 1)))
                .child(field(t, "field", &s.field, |s: &mut K| &mut s.field));
            if s.open {
                root = root.child(in_window_popup_layer(cx, "popup", PopupProperties::FOCUSABLE, h(),
                    PopupPlacement::Anchored { anchor: "open".into(), side: Side::Right, align: Align::Start, gap: 2.0 },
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
                .child(in_window_popup_layer(cx, "p", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|_: &mut St, _| {}),
                    PopupPlacement::Provider { anchor: "anchor".into(), provider: Rc::new(RightOf) }, || el().size(50.0, 30.0)))
        }
        let mut rt = crate::ruwel::fonts::runtime(St::default(), v, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("p")).unwrap().rect;
        assert_eq!((r[0], r[1], r[2], r[3]), (270.0, 0.0, 50.0, 30.0));
    }
}
