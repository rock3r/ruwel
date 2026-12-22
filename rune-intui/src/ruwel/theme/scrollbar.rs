//! Scrollbar styles: Jewel's `IntUiScrollbarStyling.kt`.
//!
//! Jewel's `JewelTheme.scrollbarStyle` depends on the host: macOS styles on macOS, with the
//! visibility and track click behaviour read from the system preferences, and Windows and Linux
//! styles elsewhere. So the theme keeps every piece on its own, under the dump keys
//! `scrollbar.macOs`, `scrollbar.windowsAndLinux`, `scrollbar.alwaysVisible.*` and
//! `scrollbar.whenScrolling.*`, and a component puts a [`ScrollbarStyle`] together from them with
//! [`ScrollbarStyles::style`].
use super::palette::Palette;
use super::tokens::{CornerSize, Padding, tokens};
use rune::Color;

tokens! {
    /// Jewel's `ScrollbarColors`. "Opaque" colours are for [`Visibility::AlwaysVisible`], the
    /// others for [`Visibility::WhenScrolling`].
    pub struct ScrollbarColors {
        thumb_background: Color, thumb_background_active: Color,
        thumb_opaque_background: Color, thumb_opaque_background_hovered: Color,
        thumb_border: Color, thumb_border_active: Color,
        thumb_opaque_border: Color, thumb_opaque_border_hovered: Color,
        track_background: Color, track_background_expanded: Color,
        track_opaque_background: Color, track_opaque_background_hovered: Color,
    }
    /// Jewel's `ScrollbarMetrics`.
    pub struct ScrollbarMetrics { thumb_corner_size: CornerSize, min_thumb_length: f32 }
    /// The colours and metrics of one platform's scrollbars.
    pub struct ScrollbarLook { colors: ScrollbarColors, metrics: ScrollbarMetrics }

    /// Jewel's `ScrollbarVisibility.AlwaysVisible`: the track takes room next to the content on
    /// macOS, and the thumb shows whenever the content overflows. Durations are in milliseconds.
    pub struct AlwaysVisible {
        track_thickness: f32, track_thickness_expanded: f32,
        track_padding: Padding, track_padding_expanded: Padding, track_padding_with_border: Padding,
        thumb_color_animation_duration: i32, track_color_animation_duration: i32,
        expand_animation_duration: i32, linger_duration: i32,
        /// How long the pointer rests on the track before it expands, and how long the track stays
        /// expanded after the pointer leaves. Only Jewel's `ScrollIndicator` waits for them; its
        /// scrollbar, and Ruwel's, expand at once.
        expand_delay: i32, collapse_delay: i32,
        /// Kept for Jewel's API; Jewel draws nothing with these two.
        scrollbar_background_color_light: Option<Color>, scrollbar_background_color_dark: Option<Color>,
    }
    /// Jewel's `ScrollbarVisibility.WhenScrolling`: the track lies over the content, and the
    /// thumb shows while the content scrolls and for `linger_duration` after.
    pub struct WhenScrolling {
        track_thickness: f32, track_thickness_expanded: f32,
        track_padding: Padding, track_padding_expanded: Padding, track_padding_with_border: Padding,
        thumb_color_animation_duration: i32, track_color_animation_duration: i32,
        expand_animation_duration: i32, linger_duration: i32,
        /// How long the pointer rests on the track before it expands, and how long the track stays
        /// expanded after the pointer leaves. Only Jewel's `ScrollIndicator` waits for them; its
        /// scrollbar, and Ruwel's, expand at once.
        expand_delay: i32, collapse_delay: i32,
    }
    /// `AlwaysVisible.macOs()` and `AlwaysVisible.windowsAndLinux()`.
    pub struct AlwaysVisibleStyles { mac_os: AlwaysVisible, windows_and_linux: AlwaysVisible }
    /// `WhenScrolling.macOs()` and `WhenScrolling.windowsAndLinux()`.
    pub struct WhenScrollingStyles { mac_os: WhenScrolling, windows_and_linux: WhenScrolling }

    /// The tab strip's scrollbar pieces (`IntUiTabStripScrollbarStyling.kt`): its own metrics for
    /// both platforms, and the thin `AlwaysVisible.tabStrip()` and `WhenScrolling.tabStrip()`
    /// that macOS uses. Windows and Linux use the ordinary visibilities.
    pub struct TabStripScrollbars {
        mac_os: ScrollbarMetrics, windows_and_linux: ScrollbarMetrics,
        always_visible: AlwaysVisible, when_scrolling: WhenScrolling,
    }

    /// Every Int UI scrollbar style piece, for both platforms.
    pub struct ScrollbarStyles {
        mac_os: ScrollbarLook, windows_and_linux: ScrollbarLook,
        always_visible: AlwaysVisibleStyles, when_scrolling: WhenScrollingStyles,
        tab_strip: TabStripScrollbars,
    }
}

/// Jewel's `TrackClickBehavior`: what a press on the track outside the thumb does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrackClickBehavior { NextPage, JumpToSpot }

/// The platform whose scrollbars to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollbarPlatform {
    /// macOS: rounded thumbs, and an always visible track that takes room next to the content.
    MacOs,
    /// Windows and Linux: square thumbs over the content.
    WindowsAndLinux,
}
impl ScrollbarPlatform {
    /// The platform Ruwel runs on, as Jewel's `hostOs.isMacOS` picks it.
    pub fn host() -> ScrollbarPlatform {
        if cfg!(target_os = "macos") { ScrollbarPlatform::MacOs } else { ScrollbarPlatform::WindowsAndLinux }
    }
}

/// When the scrollbar shows: Jewel's `ScrollbarVisibility`.
#[derive(Clone, Debug, PartialEq)]
pub enum Visibility { AlwaysVisible(AlwaysVisible), WhenScrolling(WhenScrolling) }

/// The values of a [`Visibility`] that the scrollbar reads, whichever kind it is.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityMetrics {
    pub track_thickness: f32,
    pub track_thickness_expanded: f32,
    pub track_padding: Padding,
    pub track_padding_expanded: Padding,
    pub track_padding_with_border: Padding,
    pub linger_duration: i32,
}
impl Visibility {
    pub fn is_always_visible(&self) -> bool { matches!(self, Visibility::AlwaysVisible(_)) }
    pub fn metrics(&self) -> VisibilityMetrics {
        match self {
            Visibility::AlwaysVisible(v) => VisibilityMetrics {
                track_thickness: v.track_thickness, track_thickness_expanded: v.track_thickness_expanded,
                track_padding: v.track_padding.clone(), track_padding_expanded: v.track_padding_expanded.clone(),
                track_padding_with_border: v.track_padding_with_border.clone(), linger_duration: v.linger_duration,
            },
            Visibility::WhenScrolling(v) => VisibilityMetrics {
                track_thickness: v.track_thickness, track_thickness_expanded: v.track_thickness_expanded,
                track_padding: v.track_padding.clone(), track_padding_expanded: v.track_padding_expanded.clone(),
                track_padding_with_border: v.track_padding_with_border.clone(), linger_duration: v.linger_duration,
            },
        }
    }
}

/// Jewel's `ScrollbarStyle`: what a scrollable container draws its scrollbars with.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollbarStyle {
    pub platform: ScrollbarPlatform,
    pub colors: ScrollbarColors,
    pub metrics: ScrollbarMetrics,
    pub track_click_behavior: TrackClickBehavior,
    pub visibility: Visibility,
}

/// Which [`Visibility`] to take from the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VisibilityKind { AlwaysVisible, WhenScrolling }

/// The scrollbar the system asks for, as Jewel standalone's `ScrollbarHelper` reads it.
///
/// On macOS, `MacPlatformServices` takes the visibility from `NSScroller.preferredScrollerStyle`
/// (overlay scrollers show when scrolling, legacy ones always), which follows the "Show scroll
/// bars" preference and, under "Automatic", the pointing device. It takes the track click from
/// `AppleScrollerPagingBehavior`, the "Click in the scroll bar to" preference: "Jump to the spot
/// that's clicked" or the next page. Elsewhere `DummyScrollbarHelper` gives an always visible
/// scrollbar that jumps to the spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SystemScrollbars { pub visibility: VisibilityKind, pub track_click_behavior: TrackClickBehavior }

impl SystemScrollbars {
    /// What `platform`'s preferences ask for, given whether its scrollers overlay the content and
    /// whether a track click jumps to the spot. Off macOS, both are ignored, as in Jewel.
    pub fn from_preferences(platform: ScrollbarPlatform, overlay: bool, jumps: bool) -> SystemScrollbars {
        match platform {
            ScrollbarPlatform::MacOs => SystemScrollbars {
                visibility: if overlay { VisibilityKind::WhenScrolling } else { VisibilityKind::AlwaysVisible },
                track_click_behavior: if jumps { TrackClickBehavior::JumpToSpot } else { TrackClickBehavior::NextPage },
            },
            ScrollbarPlatform::WindowsAndLinux => SystemScrollbars { visibility: VisibilityKind::AlwaysVisible, track_click_behavior: TrackClickBehavior::JumpToSpot },
        }
    }

    /// What the host's preferences ask for, as the window that builds the view reads them. Rune
    /// re-runs the view when the scroller style changes, and reads the track click preference
    /// again when the window takes focus.
    pub fn read<S>(cx: &rune::Cx<S>) -> SystemScrollbars {
        SystemScrollbars::from_preferences(ScrollbarPlatform::host(), cx.overlay_scroll_bars(), rune::system_scroller_jumps())
    }

    /// What the host's own preferences ask for, read outside a view on the main thread. Rune gives
    /// headless runs fixed preferences, so [`Self::read`] there doesn't see the host's. On a thread
    /// that can't ask AppKit, macOS reads as Rune's headless defaults: overlay, and paging.
    pub fn from_host() -> SystemScrollbars {
        SystemScrollbars::from_preferences(ScrollbarPlatform::host(), rune::system_scroller_overlay(), rune::system_scroller_jumps())
    }
}

impl ScrollbarStyles {
    /// The style that `ScrollbarStyle.macOsLight(trackClickBehavior = …, scrollbarVisibility = …)`
    /// (or its dark and Windows and Linux siblings) builds, with the platform's own visibility.
    pub fn style(&self, platform: ScrollbarPlatform, visibility: VisibilityKind, track_click_behavior: TrackClickBehavior) -> ScrollbarStyle {
        let look = match platform { ScrollbarPlatform::MacOs => &self.mac_os, ScrollbarPlatform::WindowsAndLinux => &self.windows_and_linux };
        let visibility = match (visibility, platform) {
            (VisibilityKind::AlwaysVisible, ScrollbarPlatform::MacOs) => Visibility::AlwaysVisible(self.always_visible.mac_os.clone()),
            (VisibilityKind::AlwaysVisible, ScrollbarPlatform::WindowsAndLinux) => Visibility::AlwaysVisible(self.always_visible.windows_and_linux.clone()),
            (VisibilityKind::WhenScrolling, ScrollbarPlatform::MacOs) => Visibility::WhenScrolling(self.when_scrolling.mac_os.clone()),
            (VisibilityKind::WhenScrolling, ScrollbarPlatform::WindowsAndLinux) => Visibility::WhenScrolling(self.when_scrolling.windows_and_linux.clone()),
        };
        ScrollbarStyle { platform, colors: look.colors.clone(), metrics: look.metrics.clone(), track_click_behavior, visibility }
    }

    /// The host's style with the visibility and track click its system asks for: Jewel standalone's
    /// `JewelTheme.scrollbarStyle`.
    pub fn system_style<S>(&self, cx: &rune::Cx<S>) -> ScrollbarStyle { self.style_for(SystemScrollbars::read(cx)) }

    /// The host's style with the visibility and track click behaviour of `system`.
    pub fn style_for(&self, system: SystemScrollbars) -> ScrollbarStyle {
        self.style(ScrollbarPlatform::host(), system.visibility, system.track_click_behavior)
    }

    /// [`Self::tab_strip_style`] for the host, as its system asks: Jewel standalone's tab strip
    /// scrollbar.
    pub fn system_tab_strip_style<S>(&self, cx: &rune::Cx<S>) -> ScrollbarStyle {
        let system = SystemScrollbars::read(cx);
        self.tab_strip_style(ScrollbarPlatform::host(), system.visibility, system.track_click_behavior)
    }

    /// `ScrollbarStyle.tabStripMacOsLight(…)` and its dark and Windows and Linux siblings: the
    /// platform's colours with the tab strip's metrics, and on macOS its thin visibility.
    pub fn tab_strip_style(&self, platform: ScrollbarPlatform, visibility: VisibilityKind, track_click_behavior: TrackClickBehavior) -> ScrollbarStyle {
        let mut s = self.style(platform, visibility, track_click_behavior);
        match platform {
            ScrollbarPlatform::MacOs => {
                s.metrics = self.tab_strip.mac_os.clone();
                s.visibility = match visibility {
                    VisibilityKind::AlwaysVisible => Visibility::AlwaysVisible(self.tab_strip.always_visible.clone()),
                    VisibilityKind::WhenScrolling => Visibility::WhenScrolling(self.tab_strip.when_scrolling.clone()),
                };
            }
            ScrollbarPlatform::WindowsAndLinux => s.metrics = self.tab_strip.windows_and_linux.clone(),
        }
        s
    }

    pub fn light(_p: &Palette) -> ScrollbarStyles {
        ScrollbarStyles::new(
            ScrollbarColors::mac_os(rgba(0x00000000), rgba(0x80000000), rgba(0x33000000), rgba(0x00000000), rgba(0x80000000), rgba(0x33000000)),
            ScrollbarColors::windows_and_linux(rgba(0x33737373), rgba(0x47737373), rgba(0x33595959), rgba(0x47595959)),
            false,
        )
    }
    pub fn dark(_p: &Palette) -> ScrollbarStyles {
        ScrollbarStyles::new(
            ScrollbarColors::mac_os(rgba(0x00808080), rgba(0x8C808080), rgba(0x59808080), rgba(0x00262626), rgba(0x8C262626), rgba(0x59262626)),
            ScrollbarColors::windows_and_linux(rgba(0x47A6A6A6), rgba(0x59A6A6A6), rgba(0x47383838), rgba(0x59383838)),
            true,
        )
    }
    fn new(mac_os: ScrollbarColors, windows_and_linux: ScrollbarColors, _dark: bool) -> ScrollbarStyles {
        ScrollbarStyles {
            mac_os: ScrollbarLook { colors: mac_os, metrics: ScrollbarMetrics { thumb_corner_size: CornerSize::Percent(100.0), min_thumb_length: 24.0 } },
            windows_and_linux: ScrollbarLook { colors: windows_and_linux, metrics: ScrollbarMetrics { thumb_corner_size: CornerSize::Percent(0.0), min_thumb_length: 24.0 } },
            always_visible: AlwaysVisibleStyles {
                // `AlwaysVisible.macOs()`.
                mac_os: AlwaysVisible::new(14.0, all(2.0), 330, 0, Some(rgba(0xFFF5F5F5)), Some(rgba(0xFF3F4244))),
                // `AlwaysVisible.windowsAndLinux()`.
                windows_and_linux: AlwaysVisible::new(10.0, all(0.0), 330, 330, None, None),
            },
            when_scrolling: WhenScrollingStyles {
                // `WhenScrolling.macOs()`.
                mac_os: WhenScrolling {
                    track_thickness: 11.0, track_thickness_expanded: 14.0,
                    track_padding: all(2.0), track_padding_expanded: all(2.0), track_padding_with_border: all(1.0),
                    thumb_color_animation_duration: 125, track_color_animation_duration: 125,
                    expand_animation_duration: 125, linger_duration: 700,
                    expand_delay: 150, collapse_delay: 300,
                },
                // `WhenScrolling.windowsAndLinux()`.
                windows_and_linux: WhenScrolling {
                    track_thickness: 10.0, track_thickness_expanded: 10.0,
                    track_padding: all(0.0), track_padding_expanded: all(0.0), track_padding_with_border: all(0.0),
                    thumb_color_animation_duration: 330, track_color_animation_duration: 330,
                    expand_animation_duration: 0, linger_duration: 200,
                    expand_delay: 150, collapse_delay: 300,
                },
            },
            tab_strip: TabStripScrollbars {
                // `ScrollbarMetrics.tabStripMacOs()` and `tabStripWindowsAndLinux()`.
                mac_os: ScrollbarMetrics { thumb_corner_size: CornerSize::Percent(100.0), min_thumb_length: 20.0 },
                windows_and_linux: ScrollbarMetrics { thumb_corner_size: CornerSize::Percent(0.0), min_thumb_length: 20.0 },
                // `AlwaysVisible.tabStrip()`.
                always_visible: AlwaysVisible {
                    track_thickness: 5.0, track_thickness_expanded: 5.0,
                    track_padding: all(1.0), track_padding_expanded: all(0.0), track_padding_with_border: all(1.0),
                    thumb_color_animation_duration: 125, track_color_animation_duration: 125,
                    expand_animation_duration: 125, linger_duration: 700,
                    expand_delay: 0, collapse_delay: 0,
                    scrollbar_background_color_light: None, scrollbar_background_color_dark: None,
                },
                // `WhenScrolling.tabStrip()`.
                when_scrolling: WhenScrolling {
                    track_thickness: 5.0, track_thickness_expanded: 5.0,
                    track_padding: all(1.0), track_padding_expanded: all(1.0), track_padding_with_border: all(1.0),
                    thumb_color_animation_duration: 125, track_color_animation_duration: 125,
                    expand_animation_duration: 125, linger_duration: 700,
                    expand_delay: 0, collapse_delay: 0,
                },
            },
        }
    }
}

impl AlwaysVisible {
    /// Jewel's `AlwaysVisible` constructor with its defaults: the expanded track is the track,
    /// nothing expands, and nothing lingers.
    fn new(track_thickness: f32, track_padding: Padding, thumb_ms: i32, track_ms: i32, light: Option<Color>, dark: Option<Color>) -> AlwaysVisible {
        AlwaysVisible {
            track_thickness, track_thickness_expanded: track_thickness,
            track_padding_expanded: track_padding.clone(), track_padding_with_border: track_padding.clone(), track_padding,
            thumb_color_animation_duration: thumb_ms, track_color_animation_duration: track_ms,
            expand_animation_duration: 0, linger_duration: 0, expand_delay: 0, collapse_delay: 0,
            scrollbar_background_color_light: light, scrollbar_background_color_dark: dark,
        }
    }
}

impl ScrollbarColors {
    /// `ScrollbarColors.macOsLight()` and `macOsDark()`: the hovered opaque colours are the
    /// active ones, and the track is clear but for a faint tint when expanded.
    fn mac_os(thumb: Color, active: Color, opaque: Color, border: Color, border_active: Color, opaque_border: Color) -> ScrollbarColors {
        let track = rgba(0x00808080);
        ScrollbarColors {
            thumb_background: thumb, thumb_background_active: active,
            thumb_opaque_background: opaque, thumb_opaque_background_hovered: active,
            thumb_border: border, thumb_border_active: border_active,
            thumb_opaque_border: opaque_border, thumb_opaque_border_hovered: border_active,
            track_background: track, track_background_expanded: rgba(0x1A808080),
            track_opaque_background: track, track_opaque_background_hovered: track,
        }
    }
    /// `ScrollbarColors.windowsAndLinuxLight()` and `windowsAndLinuxDark()`: the opaque colours are
    /// the plain ones, and a hovered track takes the expanded tint.
    fn windows_and_linux(thumb: Color, active: Color, border: Color, border_active: Color) -> ScrollbarColors {
        let (track, hovered) = (rgba(0x00808080), rgba(0x1A808080));
        ScrollbarColors {
            thumb_background: thumb, thumb_background_active: active,
            thumb_opaque_background: thumb, thumb_opaque_background_hovered: active,
            thumb_border: border, thumb_border_active: border_active,
            thumb_opaque_border: border, thumb_opaque_border_hovered: border_active,
            track_background: track, track_background_expanded: hovered,
            track_opaque_background: track, track_opaque_background_hovered: hovered,
        }
    }
}

fn all(v: f32) -> Padding { Padding { start: v, top: v, end: v, bottom: v } }

/// A colour from Compose's `Color(0xAARRGGBB)`.
fn rgba(argb: u32) -> Color {
    let [a, r, g, b] = argb.to_be_bytes();
    rune::color::hex(&format!("#{r:02x}{g:02x}{b:02x}{a:02x}")).expect("valid hex")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(visibility: VisibilityKind, track_click_behavior: TrackClickBehavior) -> SystemScrollbars {
        SystemScrollbars { visibility, track_click_behavior }
    }

    #[test]
    fn macos_follows_the_scroller_style_and_the_paging_preference() {
        use {TrackClickBehavior::*, VisibilityKind::*};
        let mac = |overlay, jumps| SystemScrollbars::from_preferences(ScrollbarPlatform::MacOs, overlay, jumps);
        assert_eq!(mac(true, true), system(WhenScrolling, JumpToSpot));
        assert_eq!(mac(true, false), system(WhenScrolling, NextPage));
        assert_eq!(mac(false, true), system(AlwaysVisible, JumpToSpot));
        assert_eq!(mac(false, false), system(AlwaysVisible, NextPage));
    }

    #[test]
    fn windows_and_linux_always_show_a_scrollbar_that_jumps_to_the_spot() {
        for (overlay, jumps) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(SystemScrollbars::from_preferences(ScrollbarPlatform::WindowsAndLinux, overlay, jumps),
                system(VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot));
        }
    }

    /// The view reads the window's preferences, and runs again when they change.
    #[test]
    #[cfg(target_os = "macos")]
    fn the_system_style_follows_the_windows_preferences() {
        use rune::{Cx, El, Env, el};
        fn view(_: &(), cx: &mut Cx<()>) -> El {
            let style = crate::ruwel::Theme::light().scrollbar.system_style(cx);
            el().key(format!("{}-{:?}", style.visibility.is_always_visible(), style.track_click_behavior))
        }
        let mut rt = crate::ruwel::fonts::runtime((), view, (100.0, 100.0), Env::new(false, 1.0));
        let shown = |rt: &rune::Runtime<()>| rt.elements().into_iter().filter_map(|e| e.key).next().expect("keyed");
        rt.set_system_scroll_bars(rune::ScrollBars::Automatic);
        rt.set_system_scroller_overlay(false);
        rt.set_system_scroller_jumps(true);
        rt.frame(0.0);
        assert_eq!(shown(&rt), "true-JumpToSpot");
        rt.set_system_scroller_overlay(true);
        rt.set_system_scroller_jumps(false);
        rt.frame(1.0 / 60.0);
        assert_eq!(shown(&rt), "false-NextPage");
    }
}
