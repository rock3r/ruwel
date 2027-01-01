//! Popups: the harness fixture for popups (#206), the same layout as the Jewel oracle's
//! `PopupsFixture.kt`. A button opens a popup with three keyed buttons inside. Ruwel draws the popup in
//! a native popup window (#389), whose panel is keyed `popup`, so its nodes sit where the oracle
//! puts the nodes of Jewel's popup root. Scenarios: `scenarios/popups/`.
//!
//! The popup is Ruwel's native popup (`ruwel::popup`), focusable as Jewel's
//! `PopupContainer`: the Open button keeps its focus and outline while it is open, the content behind
//! keeps its hover while the pointer is outside the popup, a click outside reaches what is under it
//! and then dismisses the popup, and the keys go to it. Jewel's Open button toggles the popup: a
//! click on it while the popup is open reaches it, and the popup's dismissal after the click closes
//! the popup, so Ruwel's Open button opens the popup only while it is closed. Its look follows Jewel's Int UI `PopupContainerStyle` (light): the values are here, not in
//! the theme, because only this fixture uses them until the popup container lands (#205).
use super::Spec;
use rune::{Align, Cx, El, Side, col, row};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, button_opener, closed, opened, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub open: bool,
    pub item_clicks: u32,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Jewel's `PopupContainerMetrics.defaults()`: the corner, in pt, and the popup's offset below its
/// anchor. A native popup draws no shadow in its content: the system draws its window's shadow, and
/// its border is the platform's (`popup::native_border`, #389).
const CORNER: f32 = 8.0;
const OFFSET_Y: f32 = 2.0;

/// The popup's handlers: a dismissal closes it.
fn handlers() -> PopupHandlers<State> { PopupHandlers::dismiss(|s: &mut State, tx| { s.open = false; closed(s, tx) }) }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.palette.gray(14)).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let open = button(s, t, "popup_open", "Open", ButtonKind::Outlined, true, |s| if !s.open { s.open = true; opened(s, "popup") });
    let mut root = track_window_activation::<State>(root)
        .child(row().child(button_opener(open, "popup_open", |s| s.open, PopupProperties::FOCUSABLE, handlers())));
    if s.open {
        // Jewel's light popup background: gray 14.
        let panel = |s: &State, _: &Cx<State>| {
            let t = &Theme::light();
            let (width, colour) = ruwel::popup::native_border(t);
            col().padding(8.0).fill(t.palette.gray(14)).border(width, colour).radius(CORNER).gap(4.0).items_start()
                .child(button(s, t, "popup_item", "Item", ButtonKind::Outlined, true, |s| s.item_clicks += 1))
                .child(button(s, t, "popup_second", "Second", ButtonKind::Outlined, true, |_| {}))
                .child(button(s, t, "popup_third", "Third", ButtonKind::Outlined, true, |_| {}))
        };
        root = root.child(popup_view(s, cx, "popup", PopupProperties::FOCUSABLE, handlers(),
            PopupPlacement::Anchored { anchor: "popup_open".into(), side: Side::Bottom, align: Align::Start, gap: OFFSET_Y }, panel));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "popups";
    const SIZE: (f32, f32) = (240.0, 180.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("popup_shown".into(), self.open.into());
        into.insert("item_clicks".into(), self.item_clicks.into());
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

    /// The popup sits where Jewel's PopupContainer does: at the start of its anchor, 2 pt below it,
    /// keyed `popup` in the one window, with its item inside it.
    #[test]
    fn the_popup_opens_below_its_anchor_with_its_item_inside() {
        let mut rt = runtime::<State>();
        assert!(rt.find("popup").is_none(), "closed at the start");
        click(&mut rt, "popup_open");
        let els = rt.elements();
        let rect = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect;
        let (anchor, popup, item) = (rect("popup_open"), rect("popup"), rect("popup_item"));
        assert_eq!((popup[0], popup[1]), (anchor[0], anchor[1] + anchor[3] + OFFSET_Y), "{popup:?} under {anchor:?}");
        assert_eq!(popup, [16.0, 46.0, 88.0, 108.0], "the box the oracle dumps for Jewel's popup");
        let path = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap().path.clone();
        assert!(path("popup_item").starts_with(&format!("{}/", path("popup"))), "the item is inside the popup");
        assert!(item[1] > popup[1] && item[1] + item[3] < popup[1] + popup[3]);
    }

    /// A step reaches the popup's item by its key and focuses it, while the Open button keeps its
    /// focus look, as with Jewel's popup layer, which has a focus of its own. A click on the Open
    /// button is outside the popup: it reaches the button, which leaves the open popup alone, then
    /// closes the popup, and the button takes the focus back.
    #[test]
    fn the_item_is_clicked_by_its_key_and_a_press_outside_closes_the_popup() {
        let mut rt = runtime::<State>();
        click(&mut rt, "popup_open");
        click(&mut rt, "popup_item");
        assert_eq!((rt.state.item_clicks, rt.state.open), (1, true));
        assert_eq!(rt.state.ix.focused.as_deref(), Some("popup_item"));
        assert!(rt.state.ix.state("popup_open", true).focused, "the Open button keeps its focus look");
        click(&mut rt, "popup_open");
        assert!(!rt.state.open);
        assert!(rt.find("popup_item").is_none());
        assert_eq!(rt.state.ix.focused.as_deref(), Some("popup_open"));
    }

    /// The popup is a native popup window (#389): Rune paints it on a surface of its own, below the
    /// Open button, and the accessibility tree has it under its native root.
    #[test]
    fn the_popup_is_a_native_window() {
        let mut rt = runtime::<State>();
        click(&mut rt, "popup_open");
        let paints: Vec<String> = rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| p.name.clone()).collect();
        assert_eq!(paints, ["popup"]);
        assert!(rt.accessibility_json().to_string().contains("rune.native_popup/popup"));
    }
}
