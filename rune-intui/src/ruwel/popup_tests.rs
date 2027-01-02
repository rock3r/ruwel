//! The native popup host's tests (#389). The headless runtime stands in for a native host
//! (`fonts::runtime` calls [`headless_host`]): popups are placed on a virtual screen around the
//! window, and the window draws none of them.
use super::*;
use crate::ruwel::AccessibilityValue;
use crate::ruwel::{ButtonKind, Ix, Theme, button};
use rune::{Align, Env, KeyEvent, Mods, Runtime, Side, col, row, text};

#[derive(Default)]
struct St { ix: Ix, open: bool, item: u32, behind: u32, dismissed: u32, keys: Vec<String> }
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn handlers() -> PopupHandlers<St> {
    PopupHandlers::dismiss(|s: &mut St, tx| { s.open = false; s.dismissed += 1; closed(s, tx); })
        .key(|s: &mut St, k, _| { s.keys.push(format!("{:?}", k.key)); k.key == Key::Down })
}

/// An Open button and, to its right, a Behind button, and the popup below Open with an Item button
/// inside.
fn view(s: &St, cx: &mut rune::Cx<St>) -> El {
    let t = &Theme::light();
    let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }),
        "open", |s: &St| s.open, PopupProperties::FOCUSABLE, handlers());
    let mut root = col().w_full().h_full().padding(16.0)
        .child(row().gap(100.0).child(open).child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut St| s.behind += 1)));
    if s.open {
        let panel = || col().padding(8.0).fill(t.palette.gray(14))
            .child(button(s, t, "item", "Item", ButtonKind::Outlined, true, |s: &mut St| s.item += 1));
        root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
            PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 }, panel));
    }
    root
}

fn runtime_with(view: fn(&St, &mut rune::Cx<St>) -> El, size: (f32, f32)) -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St::default(), view, size, Env::new(false, 2.0));
    settle(&mut rt);
    rt
}
fn runtime() -> Runtime<St> { runtime_with(view, (320.0, 120.0)) }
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
fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no element {k}")).rect }
/// The popups the last frame painted, by name, with their rects: what a native host shows.
fn painted(rt: &Runtime<St>) -> Vec<(String, [f32; 4])> { rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| (p.name.clone(), p.rect)).collect() }

/// The popup is a native popup: Rune paints it as one (a surface of its own, which the window does
/// not draw), and the accessibility tree has its content, keyed as before, under its native root.
#[test]
fn the_popup_is_a_native_popup_window() {
    let mut rt = runtime();
    assert!(rt.popups_hosted(), "the headless runtime stands in for a native host");
    assert!(painted(&rt).is_empty());
    click(&mut rt, "open");
    let r = rect(&rt, "popup");
    assert_eq!(painted(&rt), vec![("popup".to_string(), r)], "one native popup, at the panel's rect");
    let tree = rt.accessibility_value();
    fn find<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if v["key"] == key { return Some(v) }
        v["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let root = find(&tree, "rune.native_popup/popup").expect("the native root is in the tree");
    assert!(find(root, "popup").is_some_and(|p| find(p, "item").is_some()), "its content is under it: {root}");
    assert!(find(&tree, "popup__layer").is_none(), "the layer isn't in the tree");
    key(&mut rt, Key::Escape);
    assert!(painted(&rt).is_empty(), "closed: no native popup is left");
}

/// Where Rune draws a title bar of its own inside the window, as on GNOME's Wayland, the app's root
/// starts below it (#497). A popup still goes to its anchor, and so does one that a control inside
/// it opens.
#[test]
fn a_popup_goes_to_its_anchor_below_a_bar_that_rune_draws() {
    fn below_a_bar(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let place = |anchor: &'static str| PopupPlacement::Anchored { anchor: anchor.into(), side: Side::Bottom, align: Align::Start, gap: 2.0 };
        let mut root = col().w_full().h_full()
            .child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }));
        if s.open {
            root = root
                .child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(), place("open"),
                    || button(s, t, "item", "Item", ButtonKind::Outlined, true, |_: &mut St| ())))
                .child(popup_layer(cx, "inner", PopupProperties::NOT_FOCUSABLE, handlers(), place("item"), || text("Inner")));
        }
        col().w_full().h_full().child(el().h(36.0)).child(root)
    }
    let mut rt = runtime_with(below_a_bar, (320.0, 160.0));
    click(&mut rt, "open");
    let below = |anchor: &str| { let a = rect(&rt, anchor); [a[0].floor(), (a[1] + a[3] + 2.0).floor()] };
    let at: Vec<_> = painted(&rt).into_iter().map(|(name, r)| (name, [r[0], r[1]])).collect();
    assert_eq!(at, vec![("popup".to_string(), below("open")), ("inner".to_string(), below("item"))]);
}

/// Jewel's `JDialogRenderer` rounds the popup window's size down to whole points and cuts its
/// content (#550): so does the native root, around a panel that keeps its own size, with its text on
/// one line.
#[test]
fn the_popup_window_is_cut_to_whole_points() {
    fn with_padding<const QUARTERS: u32>(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let mut root = col().w_full().h_full()
            .child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }));
        if s.open {
            root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
                PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 },
                || col().padding(QUARTERS as f32 / 4.0).child(text("Another template, longer still"))));
        }
        root
    }
    // The two paddings make panels half a point apart in both directions.
    let panels = [with_padding::<32>, with_padding::<33>].map(|view| {
        let mut rt = runtime_with(view, (120.0, 60.0));
        click(&mut rt, "open");
        let (panel, window) = (rect(&rt, "popup"), painted(&rt)[0].1);
        assert_eq!([window[0], window[1]], [panel[0], panel[1]], "the panel starts at the window's corner");
        assert_eq!([window[2], window[3]], [panel[2].floor(), panel[3].floor()], "the window is cut to whole points: {panel:?}");
        panel
    });
    assert_eq!([panels[1][2] - panels[0][2], panels[1][3] - panels[0][3]], [0.5, 0.5], "neither panel's text wraps: {panels:?}");
}

/// Below its anchor, 2 pt away, left edges aligned: `PopupPlacement::Anchored` as Rune's position.
#[test]
fn an_anchored_popup_goes_below_its_anchor() {
    let mut rt = runtime();
    click(&mut rt, "open");
    let (a, p) = (rect(&rt, "open"), rect(&rt, "popup"));
    assert_eq!((p[0], p[1]), (a[0], a[1] + a[3] + 2.0));
}

/// A native popup is placed on the screen, not in the window: near the window's bottom edge it does
/// not flip above, and it lies past the window's edge, unclipped, as Jewel's native popup.
#[test]
fn a_popup_reaches_past_the_windows_edge() {
    let mut rt = runtime_with(view, (240.0, 60.0));
    click(&mut rt, "open");
    let (a, p) = (rect(&rt, "open"), rect(&rt, "popup"));
    assert_eq!(p[1], a[1] + a[3] + 2.0, "still below its anchor");
    assert!(p[1] + p[3] > 60.0, "past the window's bottom edge: {p:?}");
}

/// At the screen's edge it flips above its anchor, still 2 pt away.
#[test]
fn at_the_screens_edge_an_anchored_popup_flips() {
    // The Open button low in the window.
    fn low(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let mut root = col().w_full().h_full().padding(16.0).child(el().h(60.0))
            .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") })));
        if s.open {
            root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
                PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 },
                || col().padding(8.0).child(text("Item").h(20.0))));
        }
        root
    }
    let mut rt = runtime_with(low, (240.0, 120.0));
    // A screen that ends 4 pt under the window.
    rt.set_popup_screen(Some(ScreenGeometry { origin: [0.0, 0.0], monitors: vec![popup_api::Monitor::new([0.0, 0.0, 240.0, 124.0], 2.0)] }), true, false);
    click(&mut rt, "open");
    let (a, p) = (rect(&rt, "open"), rect(&rt, "popup"));
    assert_eq!(p[1] + p[3], a[1] - 2.0, "flipped above, 2 pt clear of the anchor: {a:?} {p:?}");
}

/// A position provider gets the anchor on the screen and the screen's size, as Jewel's
/// `JDialogRenderer` gives them, and its answer comes back in window points, unclipped.
#[test]
fn a_position_provider_works_on_the_screen() {
    use std::cell::RefCell;
    type Seen = Option<([f32; 4], (f32, f32))>;
    thread_local! { static SEEN: RefCell<Seen> = const { RefCell::new(None) }; }
    struct FarRight;
    impl PopupPositionProvider for FarRight {
        fn calculate_position(&self, a: [f32; 4], screen: (f32, f32), _: bool, _: (f32, f32)) -> (f32, f32) {
            SEEN.with(|s| *s.borrow_mut() = Some((a, screen)));
            (a[0] + a[2] + 400.0, a[1])
        }
    }
    fn v(_: &St, cx: &mut rune::Cx<St>) -> El {
        col().w_full().h_full().child(el().key("anchor").size(40.0, 20.0))
            .child(popup_layer(cx, "p", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|_: &mut St, _| {}),
                PopupPlacement::Provider { anchor: "anchor".into(), provider: Rc::new(FarRight) }, || el().size(50.0, 30.0)))
    }
    let rt = runtime_with(v, (320.0, 240.0));
    let m = HEADLESS_SCREEN_MARGIN;
    assert_eq!(SEEN.with(|s| *s.borrow()), Some(([m, m, 40.0, 20.0], (320.0 + 2.0 * m, 240.0 + 2.0 * m))));
    let r = rect(&rt, "p");
    assert_eq!((r[0], r[1], r[2], r[3]), (440.0, 0.0, 50.0, 30.0), "past the 320 pt window, not clipped into it");
    assert_eq!(painted(&rt), vec![("p".to_string(), r)]);
}

/// A native popup is at most as large as the screen, not the window: a popup wider than the window
/// keeps its width.
#[test]
fn a_popup_wider_than_the_window_keeps_its_width() {
    fn v(_: &St, cx: &mut rune::Cx<St>) -> El {
        col().w_full().h_full().child(el().key("anchor").size(40.0, 20.0))
            .child(popup_layer(cx, "p", PopupProperties::NOT_FOCUSABLE, PopupHandlers::dismiss(|_: &mut St, _| {}),
                PopupPlacement::Anchored { anchor: "anchor".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 }, || el().size(500.0, 30.0)))
    }
    let rt = runtime_with(v, (200.0, 100.0));
    assert_eq!(rect(&rt, "p")[2], 500.0);
}

/// What was clicked outside can take the popup away itself. Then there is nothing left to dismiss.
#[test]
fn a_click_outside_that_takes_the_popup_away_does_not_dismiss_it_again() {
    fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
        let root = col().w_full().h_full().child(el().key("away").size(40.0, 20.0).on_press(|s: &mut St| s.open = false));
        if !s.open { return root }
        root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
            PopupPlacement::Anchored { anchor: "away".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 }, || el().size(50.0, 30.0)))
    }
    let mut rt = runtime_with(v, (200.0, 100.0));
    rt.update(|s, _| { s.open = true; opened(s, "popup") });
    settle(&mut rt);
    click(&mut rt, "away");
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 0));
}

/// A click outside the popup reaches what it lands on, then dismisses the popup on the release, of
/// any button, as Jewel's native popups (`JDialogRenderer`): the popup is still open while the
/// button is down.
#[test]
fn a_click_outside_reaches_what_it_lands_on_then_dismisses() {
    let mut rt = runtime();
    click(&mut rt, "open");
    click(&mut rt, "behind");
    assert_eq!((rt.state.open, rt.state.behind, rt.state.dismissed), (false, 1, 1));
    click(&mut rt, "open");
    let (x, y) = centre(&rt, "behind");
    rt.pointer_move(x, y);
    rt.button_down(x, y, PointerButton::Secondary);
    settle(&mut rt);
    assert_eq!((rt.state.open, rt.state.dismissed), (true, 1), "open while the secondary button is down");
    rt.button_up(x, y, PointerButton::Secondary);
    settle(&mut rt);
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 2), "dismissed as it comes up");
}

/// A release whose press the popup did not see while it was open leaves it open, as the release of
/// the right button that opened a context menu does.
#[test]
fn a_release_without_a_press_seen_while_open_leaves_the_popup_open() {
    let mut rt = runtime();
    let (x, y) = centre(&rt, "behind");
    rt.pointer_move(x, y);
    rt.button_down(x, y, PointerButton::Secondary);
    settle(&mut rt);
    rt.update(|s, _| { s.open = true; opened(s, "popup") });
    settle(&mut rt);
    rt.button_up(x, y, PointerButton::Secondary);
    settle(&mut rt);
    assert_eq!((rt.state.open, rt.state.dismissed), (true, 0));
}

/// The content behind the popup keeps its hover while the pointer is outside the popup, and has
/// none while the pointer is on it, as Jewel's main window and popup window each track the pointer.
#[test]
fn the_content_behind_keeps_its_hover_outside_the_popup() {
    let mut rt = runtime();
    click(&mut rt, "open");
    assert_eq!(rt.state.ix.hovered.as_deref(), Some("open"), "the opener stays hovered");
    let (x, y) = centre(&rt, "item");
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.ix.hovered.as_deref(), Some("item"));
    let (x, y) = centre(&rt, "behind");
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.ix.hovered.as_deref(), Some("behind"));
}

/// Two openers, each with a popup of its own.
#[derive(Default)]
struct Two { ix: Ix, open: [bool; 2], dismissed: [u32; 2] }
impl HasIx for Two {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
const TWO: [&str; 2] = ["a", "b"];
const TWO_POPUPS: [&str; 2] = ["a_popup", "b_popup"];
fn two(s: &Two, cx: &mut rune::Cx<Two>) -> El {
    let t = &Theme::light();
    let mut r = row().gap(40.0).padding(16.0);
    for i in 0..2 {
        r = r.child(button(s, t, TWO[i], "Open", ButtonKind::Outlined, true, move |s: &mut Two| { s.open[i] = true; opened(s, TWO_POPUPS[i]) }));
    }
    let mut root = col().w_full().h_full().child(r);
    for i in 0..2 {
        if !s.open[i] { continue }
        let handlers = PopupHandlers::dismiss(move |s: &mut Two, tx| { s.open[i] = false; s.dismissed[i] += 1; closed(s, tx) });
        root = root.child(popup_layer(cx, TWO_POPUPS[i], PopupProperties::FOCUSABLE, handlers,
            PopupPlacement::Anchored { anchor: TWO[i].into(), side: Side::Bottom, align: Align::Start, gap: 2.0 }, || el().size(60.0, 40.0)));
    }
    root
}

/// A click on another popup's opener opens that popup, then the first popup's dismissal closes only
/// the first: the second stays the open one, as in Jewel, where the click reaches the other opener.
#[test]
fn a_click_on_another_opener_opens_it_and_closes_the_first() {
    let mut rt = crate::ruwel::fonts::runtime(Two::default(), two, (320.0, 160.0), Env::new(false, 2.0));
    for _ in 0..10 { rt.frame(1.0 / 60.0); }
    for k in TWO {
        let (x, y) = rt.find(k).unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
    }
    assert_eq!((rt.state.open, rt.state.dismissed), ([false, true], [1, 0]));
    assert_eq!(rt.state.ix.popup.as_deref(), Some("b_popup"));
    assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some("b"));
}

/// A press inside the native popup reaches its control, and leaves it open.
#[test]
fn a_press_in_the_popup_reaches_its_control() {
    let mut rt = runtime();
    click(&mut rt, "open");
    click(&mut rt, "item");
    assert_eq!((rt.state.item, rt.state.open, rt.state.dismissed), (1, true, 0));
    assert_eq!(focused(&rt).as_deref(), Some("item"));
    assert!(rt.state.ix.state("open", true).focused, "the opener keeps its focus look");
}

/// The dismissals a native host reports reach the popup's `on_dismiss`: a press outside, Escape,
/// the parent window losing its focus.
#[test]
fn a_dismissal_the_host_reports_closes_the_popup() {
    for reason in [DismissReason::OutsideClick, DismissReason::Escape, DismissReason::ParentDeactivated] {
        let mut rt = runtime();
        click(&mut rt, "open");
        // A host's frame starts the popup's opening.
        rt.popup_turn();
        assert!(rt.popup_dismissed(Some("popup"), reason), "{reason:?}");
        rt.popup_turn();
        settle(&mut rt);
        assert_eq!((rt.state.open, rt.state.dismissed), (false, 1), "{reason:?}");
        assert!(painted(&rt).is_empty(), "{reason:?}");
    }
}

/// A popup whose properties keep it open on a press outside, or on Escape, stays open when the host
/// reports one; any other dismissal closes it.
#[test]
fn a_popup_that_a_press_outside_does_not_dismiss_ignores_the_hosts_report() {
    #[derive(Default)]
    struct Q { ix: Ix, open: bool, dismissed: u32 }
    impl HasIx for Q {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const KEEP: PopupProperties = PopupProperties { dismiss_on_click_outside: false, dismiss_on_back_press: false, ..PopupProperties::NOT_FOCUSABLE };
    fn v(s: &Q, cx: &mut rune::Cx<Q>) -> El {
        let root = col().w_full().h_full().child(el().key("anchor").size(40.0, 20.0));
        if !s.open { return root }
        root.child(popup_layer(cx, "p", KEEP, PopupHandlers::dismiss(|s: &mut Q, _| { s.open = false; s.dismissed += 1 }),
            PopupPlacement::Anchored { anchor: "anchor".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 }, || el().size(50.0, 30.0)))
    }
    let mut rt = crate::ruwel::fonts::runtime(Q { open: true, ..Q::default() }, v, (200.0, 100.0), Env::new(false, 2.0));
    for _ in 0..10 { rt.frame(1.0 / 60.0); }
    rt.popup_turn();
    for reason in [DismissReason::OutsideClick, DismissReason::Escape] {
        rt.popup_dismissed(Some("p"), reason);
        rt.popup_turn();
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert_eq!((rt.state.open, rt.state.dismissed), (true, 0), "{reason:?}");
    }
    rt.popup_dismissed(Some("p"), DismissReason::ParentClosed);
    rt.popup_turn();
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 1));
}

/// A window that no native host stands behind makes Rune draw the popup inside it: Ruwel prints
/// one warning for it, once, as that is a bug to fix.
#[test]
fn a_popup_drawn_in_the_window_is_warned_about_once() {
    let mut rt = Runtime::with_text(St::default(), view, (240.0, 120.0), Env::new(false, 2.0), crate::ruwel::fonts::text_system());
    settle(&mut rt);
    WARNINGS.with(|w| w.borrow_mut().clear());
    IN_WINDOW_WARNED.with(|w| w.borrow_mut().clear());
    click(&mut rt, "open");
    rt.popup_turn();
    key(&mut rt, Key::Escape);
    click(&mut rt, "open");
    rt.popup_turn();
    assert_eq!(WARNINGS.with(|w| w.borrow().clone()), vec![in_window_warning("popup")]);
}

/// A focusable popup that a click outside dismisses asks Rune to leave the press in the window to
/// the window (`PopupInput::AfterClick`), and dismisses itself; any other popup asks for nothing.
#[test]
fn a_focusable_popup_dismisses_itself_after_a_click() {
    assert_eq!(input(PopupProperties::FOCUSABLE), PopupInput::AfterClick);
    assert_eq!(input(PopupProperties::NOT_FOCUSABLE), PopupInput::None);
    assert_eq!(input(PopupProperties { dismiss_on_click_outside: false, ..PopupProperties::FOCUSABLE }), PopupInput::None);
}

/// While the popup is open, every key goes to it through the opener, and Escape dismisses it; the
/// opener takes the focus back.
#[test]
fn keys_go_to_the_native_popup_and_escape_dismisses_it() {
    let mut rt = runtime();
    click(&mut rt, "open");
    key(&mut rt, Key::Tab);
    assert_eq!((focused(&rt).as_deref(), rt.state.open), (Some("item"), true));
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.keys, vec!["Tab", "Down"]);
    click(&mut rt, "item");
    key(&mut rt, Key::Escape);
    assert_eq!((rt.state.open, rt.state.dismissed, focused(&rt).as_deref()), (false, 1, Some("open")));
}

/// `PopupPlacement::Anchored` as Rune's position, on each side.
#[test]
fn anchored_sides_map_to_rune_positions() {
    let p = beside(Side::Bottom, Align::Start, 2.0);
    assert_eq!((p.anchor_edge, p.gravity, p.gap), (Edge::BottomLeft, Edge::BottomRight, [0.0, 2.0]));
    let p = beside(Side::Right, Align::Start, 3.0);
    assert_eq!((p.anchor_edge, p.gravity, p.gap), (Edge::TopRight, Edge::BottomRight, [3.0, 0.0]));
    let p = beside(Side::Top, Align::End, 0.0);
    assert_eq!((p.anchor_edge, p.gravity), (Edge::TopRight, Edge::TopLeft));
    let p = beside(Side::Left, Align::Center, 0.0);
    assert_eq!((p.anchor_edge, p.gravity), (Edge::Left, Edge::Left));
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

/// A popup with three buttons, of which the last can be off or gone.
fn three(s: &St, cx: &mut rune::Cx<St>) -> El {
    let t = &Theme::light();
    let b = |key: &'static str, on: bool| button(s, t, key, key, ButtonKind::Outlined, on, |_: &mut St| {});
    let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }),
        "open", |s: &St| s.open, PopupProperties::FOCUSABLE, handlers());
    let mut root = col().w_full().h_full().child(row().child(open).child(b("behind", true)));
    if s.open {
        let panel = || {
            let first = row().child(b("one", true)).child(b("two", true));
            if s.item == 2 { first } else { first.child(b("three", s.item == 0)) }
        };
        root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
            PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 }, panel));
    }
    root
}

/// Where each Tab takes the focus, or each Shift+Tab.
fn tabs(rt: &mut Runtime<St>, shift: bool, times: usize) -> Vec<String> {
    (0..times).map(|_| {
        let ev = KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } };
        rt.key(ev.clone()); rt.key_up(ev); settle(rt);
        focused(rt).unwrap_or_default()
    }).collect()
}

/// As measured in Jewel's `PopupContainer` (#982): the first Tab goes to the first control, the first
/// Shift+Tab to the last, and both go round in the popup. The opener shows its focus all along, and
/// has it when the popup closes.
#[test]
fn tab_goes_round_the_controls_of_a_focusable_popup() {
    for (shift, order) in [(false, ["one", "two", "three", "one"]), (true, ["three", "two", "one", "three"])] {
        let mut rt = runtime_with(three, (320.0, 120.0));
        click(&mut rt, "open");
        assert_eq!(tabs(&mut rt, shift, 4), order);
        assert!(rt.state.ix.state("open", true).focused, "the opener keeps its focus look");
        key(&mut rt, Key::Escape);
        assert_eq!((rt.state.open, focused(&rt).as_deref()), (false, Some("open")));
    }
}

/// The focus stays in the popup when the control that has it is disabled or goes away.
#[test]
fn tab_stays_in_the_popup_after_its_focused_control_is_gone() {
    for gone in [1, 2] {
        let mut rt = runtime_with(three, (320.0, 120.0));
        click(&mut rt, "open");
        assert_eq!(tabs(&mut rt, true, 1), ["three"]);
        rt.state.item = gone;
        rt.invalidate(); settle(&mut rt);
        let next = tabs(&mut rt, false, 2);
        assert!(next == ["one", "two"], "{next:?}");
    }
}

/// Tab has nowhere to go in a popup without controls, and doesn't get behind it.
#[test]
fn tab_does_not_leave_a_focusable_popup_without_controls() {
    fn empty(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let open = button_opener(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "popup") }),
            "open", |s: &St| s.open, PopupProperties::FOCUSABLE, handlers());
        let mut root = col().w_full().h_full().child(row().child(open).child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |_: &mut St| {})));
        if s.open {
            root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
                PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 }, || text("Nothing to press")));
        }
        root
    }
    let mut rt = runtime_with(empty, (320.0, 120.0));
    click(&mut rt, "open");
    assert_eq!(tabs(&mut rt, false, 2), ["open", "open"]);
    assert_eq!(tabs(&mut rt, true, 1), ["open"]);
}

/// On a native host, Escape in the window reaches the handlers before any popup closes: Rune's
/// host takes it only for a grabbing popup (`Runtime::popup_escape`), and Ruwel's popups grab
/// nothing. A popup that isn't focusable, as a tooltip, never takes it; a focusable one closes
/// when its handlers leave it (`forward_keys`).
#[test]
fn escape_on_a_native_host_reaches_the_handlers_first() {
    #[derive(Default)]
    struct T { ix: Ix, keys: u32, dismissed: u32 }
    impl HasIx for T {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn v(_: &T, cx: &mut rune::Cx<T>) -> El {
        col().w_full().h_full()
            .child(el().key("field").size(80.0, 20.0).focusable(true).on_key(|s: &mut T, k: &KeyEvent, _| { if k.key == Key::Escape { s.keys += 1 } true }))
            .child(popup_layer(cx, "tip", PopupProperties::NOT_FOCUSABLE, PopupHandlers::dismiss(|s: &mut T, _| s.dismissed += 1),
                PopupPlacement::Anchored { anchor: "field".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 }, || el().size(50.0, 20.0)))
    }
    let mut rt = crate::ruwel::fonts::runtime(T::default(), v, (200.0, 120.0), Env::new(false, 2.0));
    for _ in 0..10 { rt.frame(1.0 / 60.0); }
    rt.update(|_, tx| tx.focus("field", false));
    for _ in 0..5 { rt.frame(1.0 / 60.0); }
    rt.popup_turn();
    // The window's order on a native host: the host's Escape first, then the key.
    assert!(!rt.popup_escape(), "the tooltip doesn't take Escape");
    rt.deliver_popup_events();
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    for _ in 0..5 { rt.frame(1.0 / 60.0); }
    assert_eq!((rt.state.keys, rt.state.dismissed), (1, 0), "the focused field got Escape, the tooltip stays");

    let mut rt = runtime();
    click(&mut rt, "open");
    rt.popup_turn();
    assert!(!rt.popup_escape(), "a focusable popup leaves Escape to its handlers too");
    rt.deliver_popup_events();
    assert_eq!(rt.state.dismissed, 0);
    key(&mut rt, Key::Escape);
    assert_eq!((rt.state.open, rt.state.dismissed), (false, 1), "its handlers left it, so it closes");
}
