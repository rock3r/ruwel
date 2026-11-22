//! The border of a native popup window, as the IntelliJ Platform's Swing popups draw it (#389).
//!
//! Jewel draws no border in a native popup (`popupShadowAndBorder` draws nothing with
//! `useCustomPopupRenderer`, docs/JEWEL_FINDINGS.md). Ruwel follows the IntelliJ Platform instead,
//! read in its source: `PopupBorder.java:39`, `Popup.paintBorder` in `intellijlaf.theme.json` (on
//! Windows and Linux only), and `AbstractPopup.java:1307` (the JBR's rounded corners with a border
//! colour). A popup draws a 1 pt border on Windows (10 and 11) and Linux (X11 and Wayland), and on
//! macOS only in the dark theme, where the platform draws the window's border as the system does not.
//! The tokens keep the IntelliJ Platform's key names. They are not in Jewel's styling dump.
use rune::Color;

/// `Popup.borderColor` and `Popup.paintBorder` of the IntelliJ Platform's Int UI themes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativePopupBorder {
    /// `Popup.borderColor`: light `#B9BDC9`, dark `#43454A`.
    pub popup_border_color: Color,
    /// `Popup.paintBorder` on macOS: the light theme draws none, the dark theme draws one.
    pub popup_paint_border_mac: bool,
    /// `Popup.paintBorder` on Windows and Linux: always.
    pub popup_paint_border_other: bool,
    /// The border's width in points: Swing's 1 px, a logical pixel (`JBUI.scale(1)`), is a point.
    pub width: f32,
}

impl NativePopupBorder {
    pub fn light() -> Self {
        NativePopupBorder { popup_border_color: rune::color::hex("#B9BDC9").expect("valid hex"), popup_paint_border_mac: false,
                            popup_paint_border_other: true, width: 1.0 }
    }
    pub fn dark() -> Self {
        NativePopupBorder { popup_border_color: rune::color::hex("#43454A").expect("valid hex"), popup_paint_border_mac: true,
                            popup_paint_border_other: true, width: 1.0 }
    }

    /// The border a native popup draws on this platform: its width in points and its colour, or
    /// `None` where the platform draws none (macOS, light theme).
    pub fn on_this_platform(&self) -> Option<(f32, Color)> { self.on(cfg!(target_os = "macos")) }

    /// [`Self::on_this_platform`], on macOS (`mac`) or elsewhere.
    pub fn on(&self, mac: bool) -> Option<(f32, Color)> {
        let paint = if mac { self.popup_paint_border_mac } else { self.popup_paint_border_other };
        paint.then_some((self.width, self.popup_border_color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The IntelliJ Platform's rule: no border on light macOS; a 1 px border on dark macOS, and on
    /// Windows and Linux in both themes, in `Popup.borderColor`.
    #[test]
    fn the_border_follows_the_intellij_platform() {
        let (light, dark) = (NativePopupBorder::light(), NativePopupBorder::dark());
        assert_eq!(light.on(true), None);
        assert_eq!(dark.on(true), Some((1.0, rune::color::hex("#43454A").unwrap())));
        assert_eq!(light.on(false), Some((1.0, rune::color::hex("#B9BDC9").unwrap())));
        assert_eq!(dark.on(false), Some((1.0, rune::color::hex("#43454A").unwrap())));
    }
}
