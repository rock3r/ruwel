//! Context menu: Jewel's `ContextMenuRepresentation` (J `ContextMenu.kt`), which shows the items of
//! Compose's `ContextMenuArea` as a Jewel menu at the press point (#299).
//!
//! - **Opening.** A secondary press in the area opens the menu at the press point, which the app
//!   keeps in window points ([`context_menu_area`]), as the button goes down, as Compose's `contextMenuOpenDetector`
//!   does (foundation-desktop 1.12.1): the area hears the press (`landed_press`), because Rune's `on_secondary_press` runs only as the button comes up.
//!   So no key opens it either, as in Compose, where Rune's would with the Menu key and Shift+F10.
//!   While a popup is open the press is the popup's, so it only closes it (`popup::popup_layer`).
//! - **Placement.** Compose's `PopupPositionProviderAtPosition` with `MenuMetrics.offset`, as J
//!   `ContextMenu` passes it ([`PopupPositionProviderAtPosition`]): the menu's top-left corner at the
//!   point moved by the offset, on the point's other side near the window's right or bottom edge,
//!   and at least 4 pt from its left and top edges. Like every Ruwel popup it stays in the window.
//! - **The rest is the menu's** (`ruwel::menu`): its items, keys, hover, submenus and dismissal.
//!   The menu is a key layer (`popup::popup_layer`), so its keys reach it with the focus anywhere,
//!   or nowhere, as after a right-click on content that takes no focus.
//! - **No items.** J closes a context menu that has none at once; an app opens no menu then.
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
use super::landed_press::on_landed_press;
use super::menu::{MenuEntry, MenuProps, MenuStateMut, MenuStateRef, popup_menu_placed};
use super::menu_position::PopupPositionProviderAtPosition;
use super::{HasIx, Icons, Theme};
use rune::{Cx, El, PointerButton};
use std::rc::Rc;

/// Compose's `windowMargin` default for `rememberPopupPositionProviderAtPosition`, in points.
const WINDOW_MARGIN: f32 = 4.0;

/// `el`, keyed `key`, as a context menu's area: a secondary press in it calls `open`, as the button
/// goes down, with the press point in window points. `open` opens the menu (and calls
/// `popup::opened`). The change commits at once, as every Ruwel handler's does (`interaction`): Int
/// UI animates nothing.
///
/// The area reads whether a popup is open as the view was built: the observers run at the start of
/// the frame's input, the open menu's layer first, which closes the menu on a secondary press
/// outside it. A press that a popup took that way doesn't open the menu again, as Compose's layer
/// above takes it before the area could see it.
///
/// The area counts only the presses that land on it (`landed_press`): on its part a scrolling viewport's clip
/// leaves visible, and not on something drawn over it.
pub fn context_menu_area<S: HasIx>(_cx: &Cx<S>, s: &S, el: El, key: impl Into<super::UiKey>, open: impl Fn(&mut S, (f32, f32)) + 'static) -> El {
    let popup_open = super::popup::another_open(s);
    // The window point, not one in the area: the area's rect as the view was built can be stale by
    // the press, as a viewport that scrolled without the view running again leaves it.
    let key = key.into();
    on_landed_press(el.key(key.as_str()), key.as_str(), PointerButton::Secondary, move |s: &mut S, press, tx| {
        if popup_open { return }
        tx.instant();
        open(s, press.at);
    })
}

/// The context menu `entries` builds, open at the window point `at` in its area `p.anchor`: attach
/// it at the window root, after everything it covers, while it is open.
pub fn context_menu<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, at: (f32, f32), entries: Vec<MenuEntry<S>>) -> El {
    let offset = &t.menu.metrics.offset;
    // Compose's position is in the area's points, and the placement adds the area's window origin
    // back: the area as drawn (`cx.window_layout`), as the popup layer reads its anchor (#306). The
    // view that builds the open menu runs after the press, so the rect is the one on screen. In a popup of Rune's own host both
    // `at` and the area count from that popup's corner.
    let origin = super::shared_popup::in_own_popup::<S>(&p.anchor).or_else(|| cx.window_layout(&p.anchor)).map_or((0.0, 0.0), |r| (r[0], r[1]));
    let position = (at.0 - origin.0, at.1 - origin.1);
    let provider = PopupPositionProviderAtPosition { position, offset: (offset.x, offset.y), window_margin: WINDOW_MARGIN, scale: cx.env().scale };
    popup_menu_placed(cx, s, t, icons, p, entries, 0.0, Rc::new(provider))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::menu::{Dismiss, MenuItem, MenuState};
    use crate::ruwel::menu_position::HorizontalAlignment;
    use crate::ruwel::{Ix, popup};
    use rune::{Env, PointerButton, Runtime, ScrollSpec, col, el};

    #[derive(Default)]
    struct St { ix: Ix, at: Option<(f32, f32)>, menu: MenuState }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    fn props() -> MenuProps<St> {
        let on_dismiss: Dismiss<St> = Rc::new(|s: &mut St, _, tx| { s.at = None; popup::closed(s, tx) });
        MenuProps { key: "m".into(), anchor: "area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                    state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
    }

    /// A 40 pt header over a 100 pt list that scrolls, holding a 200 pt context area.
    fn view(s: &St, cx: &mut Cx<St>) -> El {
        let t = Theme::light();
        let open = |s: &mut St, at: (f32, f32)| { s.at = Some(at); popup::opened(s, "m") };
        let area = context_menu_area(cx, s, el().w_full().h(200.0), "area", open);
        let mut root = col().w(200.0).h_full()
            .child(el().key("hdr").w_full().h(40.0))
            .child(col().key("list").w_full().h(100.0).scroll(ScrollSpec { stick_bottom: false }).child(area));
        if let Some(at) = s.at {
            let none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]);
            root = root.child(context_menu(cx, s, &t, &none, props(), at, vec![MenuEntry::Item(MenuItem::new("one", "One", |_| {}))]));
        }
        root
    }

    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }

    #[derive(Default)]
    struct Rows { ix: Ix, at: [Option<(f32, f32)>; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// Context menu areas built from rows, each opening through a closure that captures its row's
    /// index (#442): a secondary press opens the menu of its own row only.
    #[test]
    fn areas_capture_their_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let mut root = col().w(200.0).h_full();
            for (r, key) in ["area_0", "area_1"].into_iter().enumerate() {
                let open = move |s: &mut Rows, at: (f32, f32)| s.at[r] = Some(at);
                root = root.child(context_menu_area(cx, s, el().w_full().h(60.0), key, open));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (200.0, 160.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("area_1").unwrap();
        rt.pointer_move(x, y);
        rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(rt.state.at[0].is_none(), "row zero's menu stays shut");
        assert!(rt.state.at[1].is_some(), "row one's menu opened");
    }
    fn right_click(rt: &mut Runtime<St>, x: f32, y: f32) {
        rt.pointer_move(x, y); settle(rt);
        rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(rt);
    }

    /// A press on the part of the area its list scrolled out of view, under the header there, is
    /// not in the area: only the part the pointer can reach opens the menu.
    #[test]
    fn a_press_where_the_area_is_scrolled_out_of_view_opens_nothing() {
        let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (200.0, 200.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt.pointer_move(100.0, 90.0);
        rt.wheel_xy(100.0, 90.0, 0.0, -60.0);
        settle(&mut rt);
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("area")).unwrap().rect;
        assert!(r[1] < 0.0 + 1.0, "the area scrolled up under the header: {r:?}");
        right_click(&mut rt, 100.0, 20.0);
        assert_eq!(rt.state.at, None, "the header, over the part of the area the list scrolled away");
        right_click(&mut rt, 100.0, 170.0);
        assert_eq!(rt.state.at, None, "below the list, where the area's unscrolled layout reaches");
        right_click(&mut rt, 100.0, 90.0);
        assert!(rt.state.at.is_some(), "the area's visible part");
        let m = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("m")).expect("the menu").rect;
        assert_eq!((m[0], m[1]), (100.0, 92.0), "the menu at the press, 2 pt down");
    }

    /// A right press that ends a middle-click autoscroll, which Rune has on Windows and Linux, opens the menu too.
    #[test]
    fn a_press_that_ends_an_autoscroll_opens_the_menu() {
        let mut rt = Runtime::new(St::default(), view, (200.0, 300.0), Env::new(true, 1.0));
        rt.core_mut().set_autoscroll_enabled(true);
        rt.frame(0.0);
        rt.pointer_move(50.0, 90.0);
        rt.button_down(50.0, 90.0, PointerButton::Middle);
        rt.button_up(50.0, 90.0, PointerButton::Middle);
        rt.frame(0.0);
        assert!(rt.core().pointer.autoscroll_active(), "the middle click scrolls");
        rt.button_down(50.0, 90.0, PointerButton::Secondary);
        rt.frame(0.0);
        assert!(!rt.core().pointer.autoscroll_active(), "the press ends it");
        assert_eq!(rt.state.at, Some((50.0, 90.0)));
    }
}
