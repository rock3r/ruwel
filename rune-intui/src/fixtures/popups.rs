//! Popups: the harness fixture for in-window popups (#206), the same layout as the Jewel oracle's
//! `PopupsFixture.kt`. A button opens a popup with one keyed button inside. Ruwel draws the popup in
//! the one window, under an element keyed `popup` at the window root, so its nodes sit where the
//! oracle puts the nodes of Jewel's popup root. Scenarios: `scenarios/popups/`.
//!
//! The popup is Ruwel's in-window popup layer (`ruwel::popup`, #224), focusable as Jewel's
//! `PopupContainer`: the Open button keeps its focus and outline while it is open, the content behind
//! loses its hover, a press outside dismisses it without reaching what is under it, and the keys go
//! to it. A press on the Open button while it is open is outside the popup, so it closes it, as in
//! Jewel. Its look follows Jewel's Int UI `PopupContainerStyle` (light): the values are here, not in
//! the theme, because only this fixture uses them until the popup container lands (#205).
use super::Spec;
use rune::{Align, Cx, El, Side, col, row};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, button_opener, closed, opened, popup_layer};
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

/// Jewel's `PopupContainerMetrics.defaults()`: the corner, the border and the shadow's size, in pt,
/// and the popup's offset below its anchor.
const CORNER: f32 = 8.0;
const BORDER: f32 = 1.0;
const SHADOW_SIZE: f32 = 12.0;
const OFFSET_Y: f32 = 2.0;

/// Jewel's drop shadow as Rune's box shadow. Compose blurs with a sigma of `0.57735 × radius + 0.5`
/// in device pixels (`BlurEffect.convertRadiusToSigma`), and Rune's blur is twice the sigma, in pt.
/// At 2x that is `(0.57735 × 24 + 0.5) / 2 × 2` pt. The shadow is offset down by half its size.
fn shadow_blur(scale: f32) -> f32 { (0.57735 * SHADOW_SIZE * scale + 0.5) / scale * 2.0 }

/// The popup's handlers: a dismissal closes it.
fn handlers() -> PopupHandlers<State> { PopupHandlers::dismiss(|s: &mut State, tx| { s.open = false; closed(s, tx) }) }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.palette.gray(14)).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let open = button(s, t, "popup_open", "Open", ButtonKind::Outlined, true, |s| { s.open = true; opened(s, "popup") });
    let mut root = track_window_activation::<State>(root)
        .child(row().child(button_opener(open, "popup_open", |s| s.open, PopupProperties::FOCUSABLE, handlers())));
    if s.open {
        // Jewel's light popup colours: background gray 14, border gray 9, shadow #78919191 (ARGB).
        let shadow = rune::color::hex("#91919178").expect("valid hex");
        let panel = || col().padding(8.0).fill(t.palette.gray(14)).border(BORDER, t.palette.gray(9)).radius(CORNER)
            .shadow(SHADOW_SIZE / 2.0, shadow_blur(2.0), shadow)
            .child(button(s, t, "popup_item", "Item", ButtonKind::Outlined, true, |s| s.item_clicks += 1));
        root = root.child(popup_layer(cx, "popup", PopupProperties::FOCUSABLE, handlers(),
            PopupPlacement::Anchored { anchor: "popup_open", side: Side::Bottom, align: Align::Start, gap: OFFSET_Y }, panel));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "popups";
    const SIZE: (f32, f32) = (240.0, 140.0);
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
        assert_eq!(popup, [16.0, 46.0, 88.0, 44.0], "the box the oracle dumps for Jewel's popup");
        let path = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap().path.clone();
        assert!(path("popup_item").starts_with(&format!("{}/", path("popup"))), "the item is inside the popup");
        assert!(item[1] > popup[1] && item[1] + item[3] < popup[1] + popup[3]);
    }

    /// A step reaches the popup's item by its key and focuses it, while the Open button keeps its
    /// focus look, as with Jewel's popup layer, which has a focus of its own. A press on the Open
    /// button is outside the popup: it closes it, the button doesn't see it, so it doesn't open the
    /// popup again, and the button takes the focus back.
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

    /// Compose blurs Jewel's 12 dp shadow with a sigma of 0.57735 × 24 + 0.5 px at 2x; Rune's blur
    /// is twice the sigma, in pt.
    #[test]
    fn the_shadow_blur_follows_composes_radius_to_sigma() {
        assert!((shadow_blur(2.0) - 14.3564).abs() < 1e-3, "{}", shadow_blur(2.0));
    }
}
