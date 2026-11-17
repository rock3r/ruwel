//! The Got It tooltip's balloon: Jewel's `GotItTooltip` (J `gotit/GotItTooltip.kt` and
//! `GotItTooltipBalloonInternals.kt`, jewel-ui 0.42.0-263.7307.200), the outline with its arrow, its
//! shadow and border, and where it goes.
//!
//! - **Placement.** Jewel's `GotItTooltipBalloonPopupPositionProvider` ([`GotItBalloonProvider`]):
//!   the arrow points at `anchor`'s point of the anchor and sits 24 pt from the balloon's leading
//!   edge, or its top edge for `Start` and `End`, so the balloon goes 24 pt before that point, past
//!   its side by its own size (J `calculateBalloonPosition`, BI:32-53). `offset` pushes it further
//!   away. Nothing flips it: Compose keeps the popup inside the window (`clipPosition`), and the
//!   arrow stays 24 pt in, so near an edge it no longer points at the anchor, as in Jewel.
//! - **Outline.** A rounded rectangle with the theme's 8 pt corners, set in by the arrow's 8 pt on its
//!   side, and a triangle 16 pt wide and 8 pt tall on that side, centred 24 pt in, kept clear of the
//!   corners (J `createBalloonOutline`, BI:66-142). The rectangle is an element with Rune's rounded
//!   corners; the arrow is a filled triangle over it.
//! - **Shadow and border.** `popupShadowAndBorder` with a 1 pt shadow in the balloon's own colour and
//!   a 1 pt border in `balloon_border_color`, which Int UI makes the background's in both themes. Rune
//!   draws an element's shadow around its rounded rectangle only, so the arrow has none: the
//!   `got_it_balloon` fixture measures what that leaves.
//! - **Behaviour.** The popup isn't focusable, and neither a press outside it nor Escape closes it
//!   (J GT:279-281): the app hides it.
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version the oracle runs.
use super::popup::{PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties, popup_layer};
use super::theme::GotItTooltipStyle;
use super::HasIx;
use rune::{Cx, El, Shape, col, el};
use std::rc::Rc;

/// Jewel's `GotItBalloonPosition`: the side of the anchor the balloon goes on. Its arrow is on the
/// opposite side of the balloon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GotItBalloonPosition {
    /// Below the anchor, the arrow on the balloon's top: Jewel's default.
    #[default]
    Below,
    /// Above the anchor, the arrow on the balloon's bottom.
    Above,
    /// Before the anchor (left in a left-to-right layout), the arrow on the balloon's right.
    Start,
    /// After the anchor, the arrow on the balloon's left.
    End,
}

/// The arrow: 16 pt wide, 8 pt tall, centred 24 pt from the balloon's leading or top edge (J GT:895-897).
const ARROW_WIDTH: f32 = 16.0;
const ARROW_HEIGHT: f32 = 8.0;
const ARROW_OFFSET: f32 = 24.0;

/// `(v + 0.5).floor()`: Compose's `roundToInt` for the positive values here.
fn round_px(v: f32) -> i32 { (v + 0.5).floor() as i32 }

/// Jewel's `GotItTooltipBalloonPopupPositionProvider`, as `rememberGotItTooltipBalloonPopupPositionProvider`
/// builds it with its default 24 dp arrow offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GotItBalloonProvider {
    /// The side of the anchor the balloon goes on.
    pub position: GotItBalloonPosition,
    /// The point of the anchor the arrow points at, as Compose's `BiasAlignment` biases: -1 at the
    /// start or top, 1 at the end or bottom.
    pub anchor: (f32, f32),
    /// Jewel's `offset` (`padding`): the extra gap between the arrow's tip and the anchor's point.
    pub offset: f32,
    /// The display scale: device pixels per point (Compose's density).
    pub scale: f32,
}

impl GotItBalloonProvider {
    /// The balloon's top-left corner in device pixels, for the anchor `[x, y, w, h]` and the
    /// balloon's size in device pixels (J BI:32-53 and GT:963-984).
    pub fn position_px(&self, anchor: [i32; 4], rtl: bool, size: (i32, i32)) -> (i32, i32) {
        // `Alignment.align(IntSize.Zero, anchorSize, layoutDirection)`, a `BiasAlignment`.
        let h_bias = if rtl { -self.anchor.0 } else { self.anchor.0 };
        let ax = anchor[0] + round_px(anchor[2] as f32 / 2.0 * (1.0 + h_bias));
        let ay = anchor[1] + round_px(anchor[3] as f32 / 2.0 * (1.0 + self.anchor.1));
        let arrow = round_px(ARROW_OFFSET * self.scale);
        let pad = round_px(self.offset * self.scale);
        match self.position {
            GotItBalloonPosition::Below => (ax - arrow, ay + pad),
            GotItBalloonPosition::Above => (ax - arrow, ay - size.1 - pad),
            GotItBalloonPosition::Start => (ax - size.0 - pad, ay - arrow),
            GotItBalloonPosition::End => (ax + pad, ay - arrow),
        }
    }
}

impl PopupPositionProvider for GotItBalloonProvider {
    fn calculate_position(&self, anchor: [f32; 4], _window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let px = |v: f32| round_px(v * self.scale);
        let (x, y) = self.position_px([px(anchor[0]), px(anchor[1]), px(anchor[2]), px(anchor[3])], rtl, (px(content.0), px(content.1)));
        (x as f32 / self.scale, y as f32 / self.scale)
    }
}

/// What Jewel's `GotItTooltip` passes its `Popup`: not focusable, and neither Escape nor a press
/// outside dismisses it (J GT:279-281). Compose keeps it inside the window.
pub const GOT_IT_POPUP: PopupProperties = PopupProperties {
    focusable: false, dismiss_on_back_press: false, dismiss_on_click_outside: false, clipping_enabled: true,
    consume_pointer_input_outside: false,
};

/// The arrow's centre along its side of a balloon `len` long: 24 pt in, kept clear of the corners
/// (J BI:95-99 and 117-121). In a right-to-left layout an arrow on the top or bottom is 24 pt from
/// the right.
fn arrow_centre(len: f32, corner: f32, from_end: bool) -> f32 {
    let wanted = if from_end { len - ARROW_OFFSET } else { ARROW_OFFSET };
    let (lo, hi) = (corner + ARROW_WIDTH / 2.0, len - corner - ARROW_WIDTH / 2.0);
    if hi < lo { lo } else { wanted.clamp(lo, hi) }
}

/// The open balloon keyed `key`, anchored to the element keyed `anchor`, on `position`'s side of it,
/// its arrow at `alignment`'s point (biases, as [`GotItBalloonProvider::anchor`]), `offset` further
/// away; `content` is what it holds. `container_key` keys the balloon itself, arrow included, as a
/// test tag in the `modifier` Jewel's `GotItTooltip` takes marks it. Attach it at the window root
/// while it is open.
#[allow(clippy::too_many_arguments)]
pub fn got_it_balloon<S: HasIx>(cx: &Cx<S>, style: &GotItTooltipStyle, key: &'static str, anchor: &'static str,
                                container_key: Option<&'static str>, position: GotItBalloonPosition, alignment: (f32, f32),
                                offset: f32, content: impl FnOnce() -> El) -> El {
    let scale = cx.env().scale;
    let provider = GotItBalloonProvider { position, anchor: alignment, offset, scale };
    let (c, m) = (&style.colors, &style.metrics);
    let corner = m.corner_radius;
    let size = cx.layout(key).map(|r| (r[2], r[3]));
    // `popupShadowAndBorder` with a 1 pt shadow, as the tooltip's: offset half of it down, and blurred
    // with Compose's sigma of 0.57735 × radius + 0.5 device pixels, which Rune's blur doubles.
    let shadow = 1.0;
    let blur = (0.57735 * shadow * scale + 0.5) / scale * 2.0;
    let pad = &m.content_padding;
    let body = col().fill(c.background).radius(corner).border(1.0, c.balloon_border_color).shadow(shadow / 2.0, blur, c.background)
        .pl(pad.start).pt(pad.top).pr(pad.end).pb(pad.bottom).child(content());
    // The panel leaves the arrow's height on its side, as Jewel's container pads it.
    let mut panel = match position {
        GotItBalloonPosition::Below => col().pt(ARROW_HEIGHT),
        GotItBalloonPosition::Above => col().pb(ARROW_HEIGHT),
        GotItBalloonPosition::Start => col().pr(ARROW_HEIGHT),
        GotItBalloonPosition::End => col().pl(ARROW_HEIGHT),
    }.child(body);
    // The arrow, once the balloon is measured: a triangle whose base reaches 1 pt into the body, so
    // no seam shows where the two meet, as the union of Jewel's outline has none.
    if let Some((w, h)) = size {
        // Ruwel lays out left to right only, as `popup_layer` places every popup.
        let rtl = false;
        let (half, tip) = (ARROW_WIDTH / 2.0, ARROW_HEIGHT + 1.0);
        let fill = c.background;
        let arrow = match position {
            GotItBalloonPosition::Below | GotItBalloonPosition::Above => {
                let x = arrow_centre(w, corner, rtl) - half;
                let points = if position == GotItBalloonPosition::Below {
                    vec![[0.0, tip], [half, 0.0], [ARROW_WIDTH, tip]]
                } else {
                    vec![[0.0, 0.0], [half, tip], [ARROW_WIDTH, 0.0]]
                };
                let top = if position == GotItBalloonPosition::Below { 0.0 } else { h - tip };
                el().pin(Some(x), Some(top), None, None).size(ARROW_WIDTH, tip).shape(Shape::new().fill(points, fill))
            }
            GotItBalloonPosition::Start | GotItBalloonPosition::End => {
                let y = arrow_centre(h, corner, false) - half;
                let points = if position == GotItBalloonPosition::End {
                    vec![[tip, 0.0], [0.0, half], [tip, ARROW_WIDTH]]
                } else {
                    vec![[0.0, 0.0], [tip, half], [0.0, ARROW_WIDTH]]
                };
                let left = if position == GotItBalloonPosition::End { 0.0 } else { w - tip };
                el().pin(Some(left), Some(y), None, None).size(tip, ARROW_WIDTH).shape(Shape::new().fill(points, fill))
            }
        };
        panel = panel.child(arrow.a11y_hidden());
    }
    if let Some(k) = container_key { panel = panel.key(k) }
    let handlers = PopupHandlers::dismiss(|_: &mut S, _| {});
    popup_layer(cx, key, GOT_IT_POPUP, handlers, PopupPlacement::Provider { anchor, provider: Rc::new(provider) }, move || panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The balloon's corner for each side, at 2x, for a 72 by 28 button at (40, 24) and a balloon
    /// 165 by 47.5, as the headless oracle places Jewel's: below at (52, 52), 24 pt left of the
    /// button's bottom centre; above, 47.5 pt higher than the top centre; at the start and the end,
    /// 24 pt above the side's centre.
    #[test]
    fn the_balloon_goes_where_jewels_does() {
        let at = |position, anchor: (f32, f32), button: [f32; 4], size: (f32, f32)| {
            GotItBalloonProvider { position, anchor, offset: 0.0, scale: 2.0 }.calculate_position(button, (520.0, 360.0), false, size)
        };
        assert_eq!(at(GotItBalloonPosition::Below, (0.0, 1.0), [40.0, 24.0, 72.0, 28.0], (165.0, 47.5)), (52.0, 52.0));
        assert_eq!(at(GotItBalloonPosition::Above, (0.0, -1.0), [40.0, 300.0, 72.0, 28.0], (165.0, 47.5)), (52.0, 252.5));
        assert_eq!(at(GotItBalloonPosition::Start, (-1.0, 0.0), [360.0, 150.0, 72.0, 28.0], (173.0, 39.5)), (187.0, 140.0));
        assert_eq!(at(GotItBalloonPosition::End, (1.0, 0.0), [40.0, 150.0, 72.0, 28.0], (173.0, 39.5)), (112.0, 140.0));
        // The offset pushes it further from the anchor.
        let pushed = GotItBalloonProvider { position: GotItBalloonPosition::Below, anchor: (0.0, 1.0), offset: 6.0, scale: 2.0 };
        assert_eq!(pushed.calculate_position([40.0, 24.0, 72.0, 28.0], (520.0, 360.0), false, (165.0, 47.5)), (52.0, 58.0));
    }

    /// The arrow 24 pt in, or as far in as the corners let it.
    #[test]
    fn the_arrow_keeps_clear_of_the_corners() {
        assert_eq!(arrow_centre(165.0, 8.0, false), 24.0);
        assert_eq!(arrow_centre(165.0, 8.0, true), 141.0);
        assert_eq!(arrow_centre(30.0, 8.0, false), 16.0);
    }
}
