//! Jewel's `AnchorVerticalMenuPositionProvider` (J `Popup.kt:533-591`),
//! `AnchorHorizontalMenuPositionProvider` (J `Popup.kt:593-643`) and `IntRect.constrainedIn`
//! (J `Popup.kt:645-663`), ported line for line: where a menu or a combo box's list goes, below its
//! anchor or above it, and where a submenu goes, beside its item, kept inside the window less a
//! margin.
//!
//! Compose works in whole device pixels: the anchor's and the popup's bounds are integer pixels, and
//! the offset and the margins are rounded with `roundToPx`. So the provider turns its inputs into
//! device pixels at its `scale`, decides there, and gives the position back in points.
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
//!
//! Jewel is Copyright 2000-2026 JetBrains s.r.o. and contributors, under the Apache License 2.0.
use super::popup::PopupPositionProvider;

/// Compose's `Dp.roundToPx`: `roundToInt`, which rounds half up.
fn round_px(v: f32) -> i32 { (v + 0.5).floor() as i32 }

/// Jewel's `roundToPxSymmetric`: a half pixel rounds away from zero, on either side of it.
fn round_px_symmetric(v: f32) -> i32 { if v < 0.0 { -round_px(-v) } else { round_px(v) } }

/// A horizontal alignment as Compose's `BiasAlignment.Horizontal`: -1 is start, 0 the centre, 1 the
/// end, mirrored in right-to-left layouts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorizontalAlignment(pub f32);
impl HorizontalAlignment {
    pub const START: HorizontalAlignment = HorizontalAlignment(-1.0);
    pub const CENTER: HorizontalAlignment = HorizontalAlignment(0.0);
    pub const END: HorizontalAlignment = HorizontalAlignment(1.0);

    /// `BiasAlignment.Horizontal.align`: the offset of `size` inside `space`, rounded half up as
    /// Kotlin's `roundToInt`.
    fn align(self, size: i32, space: i32, rtl: bool) -> i32 {
        let center = (space - size) as f32 / 2.0;
        let bias = if rtl { -self.0 } else { self.0 };
        round_px(center * (1.0 + bias))
    }
}

/// The margin the popup keeps from the window's edges (`contentMargin`), in points, by side:
/// start and end follow the layout direction, as Compose's `PaddingValues`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margin { pub start: f32, pub top: f32, pub end: f32, pub bottom: f32 }

/// `AnchorVerticalMenuPositionProvider`: below the anchor when the popup fits there or there is at
/// least as much room below as above, otherwise above it; aligned with the anchor horizontally;
/// then kept inside the window less `margin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorVerticalMenuPositionProvider {
    /// `contentOffset`, in points: x moves the popup toward the end, y away from the anchor.
    pub offset: (f32, f32),
    pub margin: Margin,
    pub alignment: HorizontalAlignment,
    /// The display scale: device pixels per point (Compose's density).
    pub scale: f32,
}

impl AnchorVerticalMenuPositionProvider {
    /// The same decision in device pixels, as Compose takes it. Returns the popup's top-left corner
    /// and whether it went below the anchor (`onPopupPositionDecided`).
    pub fn position_px(&self, anchor: [i32; 4], window: (i32, i32), rtl: bool, content: (i32, i32)) -> ((i32, i32), bool) {
        let px = |v: f32| round_px(v * self.scale);
        let (left_margin, right_margin) = if rtl { (px(self.margin.end), px(self.margin.start)) } else { (px(self.margin.start), px(self.margin.end)) };
        let (top_margin, bottom_margin) = (px(self.margin.top), px(self.margin.bottom));
        let bounds = [left_margin, top_margin, window.0 - right_margin, window.1 - bottom_margin];

        let offset_x = px(self.offset.0) * if rtl { -1 } else { 1 };
        let offset_y = px(self.offset.1);

        let [anchor_left, anchor_top, anchor_width, anchor_height] = anchor;
        let anchor_bottom = anchor_top + anchor_height;
        let x = anchor_left + self.alignment.align(content.0, anchor_width, rtl) + offset_x;

        let above = anchor_top - offset_y - top_margin;
        let below = window.1 - anchor_bottom - offset_y - bottom_margin;
        let goes_below = below > content.1 || below >= above;
        let y = if goes_below { anchor_bottom + offset_y } else { anchor_top - offset_y - content.1 };

        (constrained_in([x, y, x + content.0, y + content.1], bounds), goes_below)
    }
}

/// A vertical alignment as Compose's `BiasAlignment.Vertical`: -1 is the top, 0 the centre, 1 the
/// bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VerticalAlignment(pub f32);
impl VerticalAlignment {
    pub const TOP: VerticalAlignment = VerticalAlignment(-1.0);
    pub const CENTER: VerticalAlignment = VerticalAlignment(0.0);
    pub const BOTTOM: VerticalAlignment = VerticalAlignment(1.0);

    /// `BiasAlignment.Vertical.align`: the offset of `size` inside `space`, rounded half up.
    fn align(self, size: i32, space: i32) -> i32 { round_px((space - size) as f32 / 2.0 * (1.0 + self.0)) }
}

/// `AnchorHorizontalMenuPositionProvider`, where a submenu goes: to the anchor's end when it fits
/// there or there is at least as much room there as at its start, otherwise to its start; aligned
/// with the anchor vertically, moved by the offset; then kept inside the window less `margin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorHorizontalMenuPositionProvider {
    /// `contentOffset`, in points: x moves the popup away from the side of the anchor it goes to, in
    /// either layout direction, and y moves it down.
    pub offset: (f32, f32),
    pub margin: Margin,
    pub alignment: VerticalAlignment,
    /// The display scale: device pixels per point (Compose's density).
    pub scale: f32,
}

impl AnchorHorizontalMenuPositionProvider {
    /// The same decision in device pixels, as Compose takes it: the popup's top-left corner.
    pub fn position_px(&self, anchor: [i32; 4], window: (i32, i32), rtl: bool, content: (i32, i32)) -> (i32, i32) {
        let px = |v: f32| round_px(v * self.scale);
        let (left_margin, right_margin) = if rtl { (px(self.margin.end), px(self.margin.start)) } else { (px(self.margin.start), px(self.margin.end)) };
        let (top_margin, bottom_margin) = (px(self.margin.top), px(self.margin.bottom));
        let bounds = [left_margin, top_margin, window.0 - right_margin, window.1 - bottom_margin];

        let offset_x = round_px_symmetric(self.offset.0 * self.scale);
        let offset_y = round_px_symmetric(self.offset.1 * self.scale);

        let [anchor_left, anchor_top, anchor_width, anchor_height] = anchor;
        let anchor_right = anchor_left + anchor_width;
        let y = anchor_top + self.alignment.align(content.1, anchor_height) + offset_y;

        // Jewel compares the room on each side of the anchor in the window, not in the layout's
        // direction, and the offset counts against both.
        let left_spacing = anchor_left - offset_x - bounds[0];
        let right_spacing = bounds[2] - anchor_right - offset_x;
        let x = if right_spacing > content.0 || right_spacing >= left_spacing { anchor_right + offset_x } else { anchor_left - offset_x - content.0 };

        constrained_in([x, y, x + content.0, y + content.1], bounds)
    }
}

impl PopupPositionProvider for AnchorHorizontalMenuPositionProvider {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let px = |v: f32| round_px(v * self.scale);
        let anchor = [px(anchor[0]), px(anchor[1]), px(anchor[2]), px(anchor[3])];
        let (x, y) = self.position_px(anchor, (px(window.0), px(window.1)), rtl, (px(content.0), px(content.1)));
        (x as f32 / self.scale, y as f32 / self.scale)
    }
}

/// `IntRect.constrainedIn`: `rect` (`[left, top, right, bottom]`) moved inside `bounds`, its right
/// and bottom edges first, then its left and top edges, which win when it is larger. Returns its
/// top-left corner.
pub fn constrained_in(rect: [i32; 4], bounds: [i32; 4]) -> (i32, i32) {
    let [left, top, right, bottom] = rect;
    let (width, height) = (right - left, bottom - top);
    let mut x = left;
    if right > bounds[2] { x = bounds[2] - width }
    if x < bounds[0] { x = bounds[0] }
    let mut y = top;
    if bottom > bounds[3] { y = bounds[3] - height }
    if y < bounds[1] { y = bounds[1] }
    (x, y)
}

impl PopupPositionProvider for AnchorVerticalMenuPositionProvider {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let px = |v: f32| round_px(v * self.scale);
        let anchor = [px(anchor[0]), px(anchor[1]), px(anchor[2]), px(anchor[3])];
        let ((x, y), _) = self.position_px(anchor, (px(window.0), px(window.1)), rtl, (px(content.0), px(content.1)));
        (x as f32 / self.scale, y as f32 / self.scale)
    }
}

/// Compose's `PopupPositionProviderAtPosition` (ui-desktop 1.12.1, `DesktopPopup.desktop.kt`), as
/// `rememberPopupPositionProviderAtPosition` builds it: where a context menu goes. Its top-left corner
/// is at `position` in the anchor, moved by `offset`, with `Alignment.BottomEnd`; it goes to the
/// point's other side on an axis where it would pass the window's edge less `window_margin`, and is
/// kept at least `window_margin` from the window's left and top edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPositionProviderAtPosition {
    /// The point in the anchor, in points from its top-left corner (`positionPx`).
    pub position: (f32, f32),
    /// `offset`, in points: Jewel's context menu passes `MenuMetrics.offset`.
    pub offset: (f32, f32),
    /// `windowMargin`, in points: Compose's default is 4 dp.
    pub window_margin: f32,
    /// The display scale: device pixels per point (Compose's density).
    pub scale: f32,
}

impl PopupPositionProviderAtPosition {
    /// The same decision in device pixels, as Compose takes it: the popup's top-left corner.
    pub fn position_px(&self, anchor: [i32; 4], window: (i32, i32), rtl: bool, content: (i32, i32)) -> (i32, i32) {
        // `positionPx.round()`: the point rounds to whole pixels; the offset (`offsetPx`) is a float
        // that stays one until the end, and the margin is `roundToPx`.
        let (ax, ay) = (anchor[0] + round_px(self.position.0 * self.scale), anchor[1] + round_px(self.position.1 * self.scale));
        let (off_x, off_y) = (self.offset.0 * self.scale, self.offset.1 * self.scale);
        let margin = round_px(self.window_margin * self.scale);
        let (cw, ch) = content;
        // The area is the content's size on each side of the point; `BottomEnd` puts the popup in
        // its bottom-end quarter: at the point, or left of it in a right-to-left layout.
        let end = if rtl { 0 } else { cw };
        let mut x = (ax - cw + end) as f32 + off_x;
        let mut y = (ay - ch + ch) as f32 + off_y;
        if x + cw as f32 > (window.0 - margin) as f32 { x -= cw as f32; }
        // The anchor is the point, 0 px tall.
        if y + ch as f32 > (window.1 - margin) as f32 { y -= ch as f32; }
        x = x.max(margin as f32);
        y = y.max(margin as f32);
        // `roundToInt`, half up.
        (round_px(x), round_px(y))
    }
}

impl PopupPositionProvider for PopupPositionProviderAtPosition {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let px = |v: f32| round_px(v * self.scale);
        let anchor = [px(anchor[0]), px(anchor[1]), px(anchor[2]), px(anchor[3])];
        let (x, y) = self.position_px(anchor, (px(window.0), px(window.1)), rtl, (px(content.0), px(content.1)));
        (x as f32 / self.scale, y as f32 / self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(position: (f32, f32)) -> PopupPositionProviderAtPosition {
        PopupPositionProviderAtPosition { position, offset: (0.0, 2.0), window_margin: 4.0, scale: 2.0 }
    }

    /// At the point plus the menu's 2 pt offset; to the point's left and above it where it would
    /// pass the right or bottom edge less 4 pt; never closer than 4 pt to the left or top edge.
    #[test]
    fn a_popup_at_a_position_goes_to_the_point_or_its_other_side_near_an_edge() {
        let (anchor, window, content) = ([16.0, 16.0, 328.0, 168.0], (360.0, 200.0), (120.0, 80.0));
        assert_eq!(at((40.0, 30.0)).calculate_position(anchor, window, false, content), (56.0, 48.0));
        assert_eq!(at((300.0, 30.0)).calculate_position(anchor, window, false, content), (196.0, 48.0), "flipped left of the point");
        assert_eq!(at((40.0, 150.0)).calculate_position(anchor, window, false, content), (56.0, 88.0), "flipped above the point");
        assert_eq!(at((-14.0, -14.0)).calculate_position(anchor, window, false, content), (4.0, 4.0), "kept 4 pt from the corner");
        assert_eq!(at((150.0, 30.0)).calculate_position(anchor, window, true, content), (46.0, 48.0), "left of the point in RTL");
    }

    /// Jewel's combo box defaults: offset 2 pt down, a 6 pt margin above and below, start aligned,
    /// at 2x.
    fn combo(scale: f32) -> AnchorVerticalMenuPositionProvider {
        AnchorVerticalMenuPositionProvider { offset: (0.0, 2.0), margin: Margin { top: 6.0, bottom: 6.0, ..Margin::default() },
            alignment: HorizontalAlignment::START, scale }
    }

    #[test]
    fn it_goes_below_the_anchor_when_it_fits_there() {
        // A 200x60 px field at (20, 20) in a 600x400 px window; a 200x100 px list.
        assert_eq!(combo(2.0).position_px([20, 20, 200, 60], (600, 400), false, (200, 100)), ((20, 84), true));
    }

    #[test]
    fn it_goes_above_when_it_doesnt_fit_below_and_there_is_more_room_above() {
        // Field at y 300..360: 400-360-4-12 = 24 px below, 300-4-12 = 284 px above.
        assert_eq!(combo(2.0).position_px([20, 300, 200, 60], (600, 400), false, (200, 100)), ((20, 196), false));
    }

    #[test]
    fn it_goes_below_on_a_tie_and_when_below_is_larger_though_it_doesnt_fit() {
        // Field at y 160..220 in a 396 px window: 396-220-4-12 = 160 below, 160-4-12 = 144 above,
        // and the list is 300 px: it fits neither way, and goes below, then up into the window.
        assert_eq!(combo(2.0).position_px([20, 160, 200, 60], (600, 396), false, (200, 300)), ((20, 84), true));
        // The same room both ways: 400-208-4-12 = 176 below, 192-4-12 = 176 above.
        assert!(combo(2.0).position_px([20, 192, 200, 16], (600, 400), false, (200, 300)).1);
    }

    #[test]
    fn it_is_kept_inside_each_edge_of_the_window() {
        let p = combo(2.0);
        // Past the right edge: moved left so its right edge is the window's (no side margin).
        assert_eq!(p.position_px([500, 20, 60, 60], (600, 400), false, (200, 100)).0, (400, 84));
        // Wider than the window: the left edge wins.
        assert_eq!(p.position_px([20, 20, 60, 60], (600, 400), false, (700, 100)).0, (0, 84));
        // Taller than the room below and above: the top margin wins.
        assert_eq!(p.position_px([20, 20, 60, 60], (600, 400), false, (200, 500)).0, (20, 12));
    }

    #[test]
    fn right_to_left_it_aligns_with_the_anchors_end_and_mirrors_the_offset() {
        let p = AnchorVerticalMenuPositionProvider { offset: (4.0, 2.0), ..combo(2.0) };
        // Start in RTL is the right: x = 300 + (100 - 160) - 8.
        assert_eq!(p.position_px([300, 20, 100, 60], (600, 400), true, (160, 100)).0, (232, 84));
        // Start and end margins swap sides.
        let m = AnchorVerticalMenuPositionProvider { margin: Margin { start: 10.0, end: 30.0, ..Margin::default() }, offset: (0.0, 0.0), ..combo(1.0) };
        assert_eq!(constrained_in([-50, 0, 50, 10], [30, 0, 590, 400]), (30, 0));
        assert_eq!(m.position_px([0, 0, 10, 10], (600, 400), true, (100, 10)).0, (30, 10));
    }

    #[test]
    fn the_offset_and_the_margins_round_to_whole_pixels_half_up() {
        // At 1.25x, 2 pt is 2.5 px, which rounds to 3; 6 pt is 7.5 px, which rounds to 8.
        let ((_, y), below) = combo(1.25).position_px([0, 0, 100, 25], (500, 400), false, (100, 50));
        assert_eq!((y, below), (28, true));
        assert_eq!(combo(1.25).position_px([0, 340, 100, 25], (500, 400), false, (100, 50)).0, (0, 287));
    }

    #[test]
    fn calculate_position_works_in_points() {
        // The first case in points at 2x.
        assert_eq!(combo(2.0).calculate_position([10.0, 10.0, 100.0, 30.0], (300.0, 200.0), false, (100.0, 50.0)), (10.0, 42.0));
    }

    /// Jewel's submenu: offset 2 pt away from the item and 7 pt up, the popup container's 6 pt margin above and below, top
    /// aligned, at 2x.
    fn submenu(scale: f32) -> AnchorHorizontalMenuPositionProvider {
        AnchorHorizontalMenuPositionProvider { offset: (2.0, -7.0), margin: Margin { top: 6.0, bottom: 6.0, ..Margin::default() },
            alignment: VerticalAlignment::TOP, scale }
    }

    #[test]
    fn a_submenu_goes_past_the_items_end_7_pt_up_when_it_fits() {
        // A 300x48 px item at (40, 100) in an 800x500 px window; a 200x150 px submenu.
        assert_eq!(submenu(2.0).position_px([40, 100, 300, 48], (800, 500), false, (200, 150)), (344, 86));
    }

    #[test]
    fn a_submenu_goes_to_the_start_when_it_doesnt_fit_at_the_end_and_there_is_more_room_there() {
        // Item from 500 to 700: 100 px at the end, 500 at the start; the submenu ends 2 pt before the item's start.
        assert_eq!(submenu(2.0).position_px([500, 100, 200, 48], (800, 500), false, (200, 150)), (296, 86));
        // The same room both ways: it goes to the end, and is moved back inside the window.
        assert_eq!(submenu(2.0).position_px([300, 100, 200, 48], (800, 500), false, (400, 150)), (400, 86));
    }

    #[test]
    fn a_submenu_is_kept_inside_the_windows_margin() {
        // Near the bottom: moved up so its bottom is 12 px (6 pt) above the window's.
        assert_eq!(submenu(2.0).position_px([40, 400, 300, 48], (800, 500), false, (200, 150)), (344, 338));
        // Near the top: the 7 pt offset would put it above the margin.
        assert_eq!(submenu(2.0).position_px([40, 10, 300, 48], (800, 500), false, (200, 150)), (344, 12));
    }

    #[test]
    fn right_to_left_a_submenu_keeps_its_offset_from_the_side_it_goes_to() {
        // Jewel decides the side by the room in the window, and moves the submenu away from that
        // side, whatever the direction.
        let p = AnchorHorizontalMenuPositionProvider { offset: (4.0, 0.0), ..submenu(1.0) };
        assert_eq!(p.position_px([40, 100, 300, 24], (800, 500), true, (200, 100)), (344, 100));
    }

    #[test]
    fn a_half_pixel_of_a_submenus_offset_rounds_away_from_zero() {
        // At 1.5x the offset is (3, -10.5) px, which rounds to 11 px up.
        assert_eq!(submenu(1.5).position_px([40, 100, 300, 36], (800, 500), false, (200, 150)), (343, 89));
    }
}
