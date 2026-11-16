//! Tooltip (#280): Jewel's `Tooltip` (`Tooltip.kt`) and the `JewelTooltipArea` it builds on
//! (`TooltipArea.kt`), jewel-ui 0.42.0-263.7307.200, drawn in the window as Jewel draws its popups by
//! default.
//!
//! What Jewel's tooltip area does, and how this module does it:
//!
//! - **The wait.** When the pointer enters or moves over the area with no button held, and the
//!   tooltip isn't shown, a wait of `show_delay` starts, unless one is under way: moving doesn't
//!   start it again. Here [`tooltip_area`] starts it from the area's pointer moves, and the app's
//!   poll calls [`TooltipState::poll`], which shows the tooltip once the wait is over.
//! - **The place.** The tooltip opens at the pointer's position when it shows, and stays there
//!   while the pointer moves (`FixedCursorPoint`, Compose's `PopupPositionProviderAtPosition`):
//!   moved by the placement's offset, aligned to that point, flipped back over it where it would
//!   cross the window's margin, and kept that margin from the window's top and left edges.
//! - **Hiding.** The pointer leaving the area hides it and stops the wait, and so does a press
//!   inside the area, of any button: Compose shows the area the press before the control under it
//!   (`PointerEventPass.Initial`). Rune doesn't, so the area sees the press count of `Ix`
//!   ([`super::Ix::presses`]), which every Ruwel control's press moves on
//!   ([`super::interaction::note_press`]), and takes the presses on content that takes none, as a
//!   label. While a press is held ([`super::Ix::held`]) no wait starts, as Jewel's area starts none
//!   while a button is down. A press on a control that isn't Ruwel's, or in a text field, whose
//!   presses Rune's text input takes itself, doesn't hide it (#285). After the release, the next move
//!   starts the wait again.
//! - **Auto-hide.** Jewel's tooltip hides its content `regular_disappear_delay` after it shows
//!   (`full_disappear_delay` for a long one, never for `Never`), and the area keeps its popup until
//!   the pointer leaves or presses: the tooltip doesn't come back while the pointer stays.
//! - **The popup** isn't focusable: the keys, the focus and the presses stay with the content. Its
//!   look is `TooltipStyle`: `popupShadowAndBorder` (shadow, border, corner), the background and the
//!   content padding, with the text in the content colour.
//!
//! Not done here: the tooltip on keyboard focus (Jewel's area shows it on hover only), and
//! Jewel's `OverrideDarkMode` for the content of a tooltip whose background is dark in a light
//! theme: the content gets the colour, not a dark theme. A pointer that moves from the area onto
//! the tooltip itself leaves the area in Rune and hides it; Jewel keeps it while the pointer is
//! still within the area's bounds, which a tooltip at its usual offset never covers.
use super::popup::{PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties, popup_layer};
use super::theme::{FixedCursorPoint, TooltipAutoHideBehavior, TooltipStyle};
use super::{HasIx, Theme};
use rune::{Cx, El, col, el};
use std::rc::Rc;

/// One tooltip area's state: Jewel's `job`, `cursorPosition` and `isVisible`, and the tooltip's
/// own auto-hide. Keep one per area in the app's state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TooltipState {
    /// When the wait to show ends, on the clock in seconds: Jewel's job.
    due: Option<f64>,
    /// The pointer's latest position over the area, in the area's points.
    cursor: (f32, f32),
    /// Since when, on the clock, the tooltip shows, and the pointer's position then, where it opens.
    shown: Option<(f64, (f32, f32))>,
    /// The tooltip hid itself after its disappear delay, while the area still shows it.
    expired: bool,
    /// `Ix::presses` when the state last looked: a press since then hides the tooltip.
    presses: u32,
}

impl TooltipState {
    /// A tooltip shown since the clock's start, opened at `cursor` in the area's points, with no
    /// press seen: for a snapshot of an open tooltip, such as a showcase scene.
    pub fn showing(cursor: (f32, f32)) -> Self { TooltipState { shown: Some((0.0, cursor)), cursor, ..Default::default() } }

    /// Whether the tooltip is open, with its content, for the press count `presses` (`Ix::presses`).
    pub fn visible(&self, presses: u32) -> bool { self.shown.is_some() && !self.expired && presses == self.presses }

    /// Jewel's `hide`: the wait stops, and the tooltip closes.
    fn hide(&mut self) {
        self.due = None;
        self.shown = None;
        self.expired = false;
    }

    /// A press since the last look hides the tooltip.
    fn see_presses(&mut self, presses: u32) -> bool {
        if presses == self.presses { return false }
        self.presses = presses;
        let was = self.due.is_some() || self.shown.is_some();
        self.hide();
        was
    }

    /// Steps the tooltip's timers to `clock` (seconds, `Tx::clock`) with the press count `presses`
    /// (`Ix::presses`). Call it from the app's poll; it returns whether the state changed, and when
    /// to wake next, for `Tx::wake_at`.
    pub fn poll(&mut self, style: &TooltipStyle, clock: f64, presses: u32) -> (bool, Option<f64>) {
        let mut changed = self.see_presses(presses);
        if let Some(due) = self.due && due <= clock + 1e-9 {
            self.due = None;
            self.shown = Some((clock, self.cursor));
            changed = true;
        }
        let hide_at = self.shown.and_then(|(at, _)| disappear_delay(style).map(|d| at + d));
        if let Some(at) = hide_at && !self.expired && at <= clock + 1e-9 {
            self.expired = true;
            changed = true;
        }
        let next = self.due.or(hide_at.filter(|_| !self.expired));
        (changed, next)
    }
}

/// How long a shown tooltip keeps its content, in seconds: `TooltipImpl`'s auto-hide.
fn disappear_delay(style: &TooltipStyle) -> Option<f64> {
    let m = &style.metrics;
    match style.auto_hide_behavior {
        TooltipAutoHideBehavior::Normal => Some(f64::from(m.regular_disappear_delay) / 1000.0),
        TooltipAutoHideBehavior::Long => Some(f64::from(m.full_disappear_delay) / 1000.0),
        TooltipAutoHideBehavior::Never => None,
    }
}

/// `content` in a tooltip area, whose state `state_mut` gives: Jewel's `Tooltip` without its popup,
/// which [`tooltip_popup`] draws at the window root. The area has no key of its own, as Jewel's
/// `Box` has no semantics; it is as large as `content`, which the popup is anchored to by its key.
pub fn tooltip_area<S: HasIx>(style: &TooltipStyle, state_mut: fn(&mut S) -> &mut TooltipState, content: El) -> El {
    let delay = f64::from(style.metrics.show_delay) / 1000.0;
    el().child(content)
        // Jewel's Enter and Move: the pointer's position, and the wait when none is under way.
        .on_pointer_move_local(move |s: &mut S, p, tx| {
            let (presses, held) = (s.ix().presses, s.ix().held);
            let st = state_mut(s);
            st.see_presses(presses);
            st.cursor = (p.x, p.y);
            if st.shown.is_none() && st.due.is_none() && !held {
                let due = tx.clock() + delay;
                st.due = Some(due);
                tx.wake_at(due);
            }
        })
        // Jewel's Exit: the pointer is outside the area's bounds.
        .on_hover_change(move |s: &mut S, inside, _| if !inside { state_mut(s).hide() })
        // A press of any button on the content that no control takes, as on a label, is noted as
        // a control's press is (`note_press`), so it hides the tooltip too, and its hold starts no
        // wait. The press keeps the focus where it is, as a press on content that takes none does
        // in Compose. The area is no control for accessibility tools.
        .role("presentation").preserve_focus_on_press(true)
        .pointer_buttons([rune::PointerButton::Primary, rune::PointerButton::Secondary, rune::PointerButton::Middle])
        .on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase))
}

/// `FixedCursorPoint` (Compose's `PopupPositionProviderAtPosition`), in device pixels as Compose
/// computes it: `cursor` is the pointer's position in the area when the tooltip showed.
struct AtCursor { cursor: (f32, f32), offset: (f32, f32), bias: (f32, f32), margin: f32, scale: f32 }

impl PopupPositionProvider for AtCursor {
    fn calculate_position(&self, anchor: [f32; 4], window: (f32, f32), _rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let s = self.scale;
        let px = |v: f32| (v * s).round();
        let (cw, ch) = (px(content.0), px(content.1));
        let (ww, wh) = (px(window.0), px(window.1));
        let margin = px(self.margin);
        // The point, with no size, and the area twice the popup's size around it.
        let (ax, ay) = (px(self.cursor.0) + px(anchor[0]), px(self.cursor.1) + px(anchor[1]));
        // `BiasAlignment.align`: (space - size) / 2 × (1 + bias), rounded.
        let align = |size: f32, bias: f32| ((2.0 * size - size) / 2.0 * (1.0 + bias)).round();
        let mut x = ax - cw + align(cw, self.bias.0) + self.offset.0 * s;
        let mut y = ay - ch + align(ch, self.bias.1) + self.offset.1 * s;
        if x + cw > ww - margin { x -= cw }
        if y + ch > wh - margin { y -= ch }
        x = x.max(margin);
        y = y.max(margin);
        (x.round() / s, y.round() / s)
    }
}

/// The tooltip of the area around the content keyed `area` while it is open: a popup keyed `key` at
/// the pointer, placed by `placement` (Jewel's `tooltipPlacement`: `style.metrics.placement` for a
/// `Tooltip`), drawn with `style`, around what `content` builds. Attach it at the window root, after
/// everything it covers; it is `None` while the tooltip is closed.
#[allow(clippy::too_many_arguments)]
pub fn tooltip_popup<S: HasIx>(s: &S, cx: &Cx<S>, style: &TooltipStyle, placement: &FixedCursorPoint, area: &'static str, key: &'static str,
                               state: &TooltipState, content: impl FnOnce() -> El) -> Option<El> {
    if !state.visible(s.ix().presses) { return None }
    let (_, cursor) = state.shown?;
    let (m, c) = (&style.metrics, &style.colors);
    let scale = cx.env().scale;
    let p = placement;
    let provider = AtCursor { cursor, offset: (p.offset.x, p.offset.y), bias: (p.alignment.horizontal_bias, p.alignment.vertical_bias),
                              margin: p.window_margin, scale };
    // `popupShadowAndBorder`, as the combo box's and the menu's popups: a drop shadow of radius
    // `shadow_size`, offset half of it down; Compose blurs with a sigma of 0.57735 × radius + 0.5
    // device pixels, and Rune's blur is twice the sigma.
    let blur = (0.57735 * m.shadow_size * scale + 0.5) / scale * 2.0;
    let corner = m.corner_size.resolve(0.0, 0.0);
    let pad = &m.content_padding;
    let panel = || col().fill(c.background).border(m.border_width, c.border).radius(corner).shadow(m.shadow_size / 2.0, blur, c.shadow)
        .pl(pad.start).pt(pad.top).pr(pad.end).pb(pad.bottom).child(content());
    // Nothing dismisses it from inside the popup: the area hides it.
    let handlers = PopupHandlers::dismiss(|_: &mut S, _| {});
    Some(popup_layer(cx, key, PopupProperties::NOT_FOCUSABLE, handlers, PopupPlacement::Provider { anchor: area, provider: Rc::new(provider) }, panel))
}

/// A tooltip's text: the theme's default text style in the tooltip's content colour, wrapping at
/// the window's width as Jewel's `Text` does, with the default style's line height between lines
/// ([`super::wrapping::wrapping_text`] trims the first and last lines, so one line is 15.5 pt).
pub fn tooltip_text(t: &Theme, style: &TooltipStyle, label: &str) -> El {
    // It shrinks to the width the popup gives it, the window's at most, and wraps there.
    super::wrapping::wrapping_text(&t.default_text_style, label).color(style.colors.content).shrink()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> TooltipStyle { Theme::light().tooltip }

    #[test]
    fn it_shows_once_the_wait_is_over_and_hides_itself_10_s_later() {
        let mut st = TooltipState { due: Some(0.5), cursor: (10.0, 5.0), ..Default::default() };
        assert_eq!(st.poll(&style(), 0.496, 0), (false, Some(0.5)));
        assert!(!st.visible(0));
        assert_eq!(st.poll(&style(), 0.512, 0), (true, Some(10.512)));
        assert!(st.visible(0));
        assert_eq!(st.shown, Some((0.512, (10.0, 5.0))));
        assert_eq!(st.poll(&style(), 10.512, 0), (true, None));
        assert!(!st.visible(0) && st.shown.is_some(), "the content hides, the area keeps its popup");
    }

    #[test]
    fn a_press_hides_it_at_once_and_the_next_poll_forgets_it() {
        let mut st = TooltipState { shown: Some((0.5, (0.0, 0.0))), ..Default::default() };
        assert!(st.visible(0) && !st.visible(1));
        assert_eq!(st.poll(&style(), 0.6, 1), (true, None));
        assert_eq!(st.shown, None);
    }

    #[test]
    fn it_opens_below_and_right_of_the_pointer_and_flips_at_the_margin() {
        let p = AtCursor { cursor: (20.0, 10.0), offset: (4.0, 24.0), bias: (1.0, 1.0), margin: 4.0, scale: 2.0 };
        assert_eq!(p.calculate_position([16.0, 16.0, 80.0, 30.0], (360.0, 240.0), false, (100.0, 30.0)), (40.0, 50.0));
        // Too far right: it goes left of the point by its width, still moved by the offset.
        assert_eq!(p.calculate_position([300.0, 16.0, 40.0, 30.0], (360.0, 240.0), false, (100.0, 30.0)), (224.0, 50.0));
        // Too low: it goes above the point by its height.
        assert_eq!(p.calculate_position([16.0, 200.0, 80.0, 30.0], (360.0, 240.0), false, (100.0, 30.0)), (40.0, 204.0));
    }
}
