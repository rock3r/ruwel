//! Jewel's title bar (`decorated-window/.../window/TitleBar.kt`, `TitleBarImpl`): a bar of
//! `metrics.height` filled with the window-activation background, with an optional project-colour
//! gradient, and a 1 dp border under it.
//!
//! What changes when the window becomes inactive, as in Jewel 0.42:
//!
//! | What | Jewel source | Ruwel |
//! | --- | --- | --- |
//! | Bar fill | `TitleBar.kt` line 102: `style.colors.backgroundFor(state)` | `TitleBarColors::background_for(active)` |
//! | Gradient ends | `TitleBar.kt` lines 106-120: both ends are that same resolved background | the same resolved background |
//! | Dark mode of the content (icons) | `TitleBar.kt` line 141: `OverrideDarkMode(background.isDark())` | `TitleBarScope::dark`, from the resolved background |
//!
//! The content colour (`LocalContentColor provides style.colors.content`, line 137), the border
//! (line 156), the dropdown and the icon button styles do not depend on window activation.
//!
//! Jewel provides the style's icon button and dropdown styles to the content as composition locals
//! (`LocalIconButtonStyle provides style.iconButtonStyle` and `LocalDefaultDropdownStyle provides
//! style.dropdownStyle`, lines 138-139). Ruwel has no composition locals, so the scope carries them
//! (`TitleBarScope::icon_button_style` and `TitleBarScope::dropdown_style`) and the content passes
//! them on, for example with `IconButton::style`.
use super::Theme;
use super::theme::{DropdownStyle, IconButtonStyle, TitleBarStyle};
use rune::{Color, El, col, el, row};

/// What Jewel's `TitleBarImpl` provides to the title bar's content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarScope<'a> {
    /// The background for the window's activation: `TitleBarColors.backgroundFor`.
    pub background: Color,
    /// `LocalContentColor` inside the title bar: `TitleBarColors.content`.
    pub content: Color,
    /// `OverrideDarkMode(background.isDark())`: content such as icons uses its dark variant.
    pub dark: bool,
    /// `LocalIconButtonStyle` inside the title bar: `TitleBarStyle.iconButtonStyle`. Pass it to
    /// `IconButton::style` for the title bar's icon buttons.
    pub icon_button_style: &'a IconButtonStyle,
    /// `LocalDefaultDropdownStyle` inside the title bar: `TitleBarStyle.dropdownStyle`.
    pub dropdown_style: &'a DropdownStyle,
}

/// Jewel's `Color.isDark()` (`ui/.../util/ColorExtensions.kt`): the contrast ratio of the colour
/// against black is under 4.5, so `(luminance + 0.05) / 0.05 < 4.5`. Both sides use the relative
/// luminance of linear sRGB, which is what Rune's `Color::luminance` returns.
pub fn is_dark(c: Color) -> bool { (c.luminance() + 0.05) / 0.05 < 4.5 }

impl<'a> TitleBarScope<'a> {
    /// The scope for the theme's title bar style.
    pub fn new(t: &'a Theme, active: bool) -> TitleBarScope<'a> { TitleBarScope::with_style(&t.title_bar, active) }

    /// The scope for `style`, Jewel's `style:` parameter of `TitleBar`.
    pub fn with_style(style: &'a TitleBarStyle, active: bool) -> TitleBarScope<'a> {
        let background = style.colors.background_for(active);
        TitleBarScope { background, content: style.colors.content, dark: is_dark(background),
                        icon_button_style: &style.icon_button_style, dropdown_style: &style.dropdown_style }
    }
}

/// The title bar keyed `key` and its border, for a window that is `active` or not
/// (`Ix::window_active`, which `track_window_activation` keeps up to date). `gradient_start_color` is
/// Jewel's `gradientStartColor`: the app's own project colour in the middle of a horizontal gradient
/// from `metrics.gradient_start_x` to `metrics.gradient_end_x`, or `None` for a solid bar.
/// `content` builds the bar's content; it is placed over the background and should fill the bar.
/// The bar uses the theme's title bar style; `title_bar_with_style` takes another one.
pub fn title_bar(t: &Theme, key: impl Into<super::UiKey>, active: bool, gradient_start_color: Option<Color>, content: impl FnOnce(&TitleBarScope<'_>) -> El) -> El {
    title_bar_with_style(&t.title_bar, key, active, gradient_start_color, content)
}

/// `title_bar` with Jewel's `style:` parameter (`TitleBar.kt` line 79): the colours and metrics come
/// from `style` instead of the theme's `title_bar`.
pub fn title_bar_with_style(style: &TitleBarStyle, key: impl Into<super::UiKey>, active: bool, gradient_start_color: Option<Color>,
                            content: impl FnOnce(&TitleBarScope<'_>) -> El) -> El {
    let key: super::UiKey = key.into();
    let scope = TitleBarScope::with_style(style, active);
    let m = &style.metrics;
    let bg = scope.background;
    let mut bar = row().key(key.as_str()).h(m.height).w_full().fill(bg).window_drag();
    if let Some(g) = gradient_start_color {
        // The gradient sits behind the content and takes no input. Outside it the bar's fill shows,
        // which is the colour Compose's clamped gradient ends in.
        bar = bar.child(el().absolute(m.gradient_start_x, 0.0).w(m.gradient_end_x - m.gradient_start_x).h(m.height).inert()
            .linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, bg), (0.5, g), (1.0, bg)]));
    }
    col().w_full()
        .child(bar.child(content(&scope)))
        .child(el().h(1.0).w_full().fill(style.colors.border))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Color { rune::color::hex(s).unwrap() }

    /// Jewel's threshold is a relative luminance of 0.175, not 0.5. These greys sit between the
    /// two: Jewel calls them light, so title bar icons keep their light variants.
    #[test]
    fn is_dark_uses_jewels_contrast_threshold() {
        for (c, dark) in [("#000000", true), ("#27282E", true), ("#383A42", true), ("#717171", true), ("#757575", false),
                          ("#8C8C8C", false), ("#A0A0A0", false), ("#EBECF0", false), ("#FFFFFF", false)] {
            assert_eq!(is_dark(hex(c)), dark, "{c}");
        }
        assert!(hex("#8C8C8C").luminance() < 0.5, "a luminance test at 0.5 would call it dark");
    }

    /// Only the background (and so the dark mode) follows window activation; the content colour
    /// and the border stay.
    #[test]
    fn an_inactive_window_changes_only_the_background() {
        for (_, theme) in Theme::VARIANTS {
            let t = theme();
            let (a, i) = (TitleBarScope::new(&t, true), TitleBarScope::new(&t, false));
            assert_eq!(a.background, t.title_bar.colors.background);
            assert_eq!(i.background, t.title_bar.colors.inactive_background);
            assert_eq!(a.content, i.content);
            assert_eq!((a.icon_button_style, a.dropdown_style), (i.icon_button_style, i.dropdown_style));
            assert_eq!(i.dark, is_dark(t.title_bar.colors.inactive_background));
        }
    }

    /// The title bar takes its key from the caller (#541): two bars keyed apart are each found by
    /// their own key, and share no key.
    #[test]
    fn two_title_bars_take_their_own_keys() {
        fn view(_: &(), _: &mut rune::Cx<()>) -> El {
            let t = Theme::light();
            let bar = |key: &'static str| title_bar(&t, key, true, None, |_| rune::row().w_full().h_full());
            rune::col().w_full().child(bar("main_bar")).child(bar("tool_bar"))
        }
        let mut rt = crate::ruwel::fonts::runtime((), view, (400.0, 120.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let dups: Vec<_> = crate::ruwel::layout_lint::lint(&els, (400.0, 120.0)).into_iter().filter(|v| v.rule == "duplicate-key").collect();
        assert!(dups.is_empty(), "{dups:?}");
        for k in ["main_bar", "tool_bar"] { assert!(els.iter().any(|e| e.key.as_deref() == Some(k)), "{k} is found by its key") }
    }

    /// A style passed to `title_bar_with_style` is the one drawn (#563): its fill, inactive fill,
    /// border, content colour and height, not the theme's.
    #[test]
    fn a_custom_style_is_used_instead_of_the_theme() {
        #[derive(Clone)]
        struct S { active: bool }
        fn custom() -> TitleBarStyle {
            let mut st = Theme::light().title_bar;
            st.colors.background = hex("#123456");
            st.colors.inactive_background = hex("#654321");
            st.colors.border = hex("#ABCDEF");
            st.colors.content = hex("#FEDCBA");
            st.metrics.height = 30.0;
            st
        }
        fn view(s: &S, _: &mut rune::Cx<S>) -> El {
            let st = custom();
            title_bar_with_style(&st, "custom_bar", s.active, None, |tb| {
                assert_eq!(tb.content, hex("#FEDCBA"));
                rune::row().key("custom_content").w_full().h_full()
            })
        }
        for active in [true, false] {
            let mut rt = crate::ruwel::fonts::runtime(S { active }, view, (400.0, 120.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            let els = rt.elements();
            let bar = els.iter().find(|e| e.key.as_deref() == Some("custom_bar")).expect("the bar");
            assert_eq!(bar.fill, hex(if active { "#123456" } else { "#654321" }));
            assert_eq!(bar.rect[3], 30.0, "the style's height");
            assert!(els.iter().any(|e| e.rect[1] == 30.0 && e.rect[3] == 1.0 && e.fill == hex("#ABCDEF")), "the style's border");
            let (st, t) = (custom(), Theme::light());
            assert_ne!(TitleBarScope::with_style(&st, active).background, TitleBarScope::new(&t, active).background);
        }
    }

    /// The scope carries the style's icon button and dropdown styles (#607), as Jewel's
    /// `TitleBarImpl` provides `LocalIconButtonStyle` and `LocalDefaultDropdownStyle` (lines
    /// 138-139): with a custom style the content gets that style's, not the theme's, in both window
    /// states. An icon button in the bar that takes the scope's style draws its colours.
    #[test]
    fn the_scope_carries_the_styles_icon_button_and_dropdown_styles() {
        #[derive(Clone, Default)]
        struct S { ix: crate::ruwel::Ix, active: bool }
        impl crate::ruwel::HasIx for S {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn custom() -> TitleBarStyle {
            let mut st = Theme::light().title_bar;
            st.icon_button_style.colors.background = Some(hex("#13579B"));
            st.dropdown_style.colors.content = hex("#2468AC");
            st
        }
        let st = custom();
        for active in [true, false] {
            let scope = TitleBarScope::with_style(&st, active);
            assert_eq!(scope.icon_button_style, &st.icon_button_style);
            assert_eq!(scope.dropdown_style, &st.dropdown_style);
            let t = Theme::light();
            let themed = TitleBarScope::new(&t, active);
            assert_eq!(themed.icon_button_style, &t.title_bar.icon_button_style);
            assert_eq!(themed.dropdown_style, &t.title_bar.dropdown_style);
            assert_ne!(scope.icon_button_style, themed.icon_button_style);
            assert_ne!(scope.dropdown_style, themed.dropdown_style);
        }
        fn view(s: &S, _: &mut rune::Cx<S>) -> El {
            let (t, st) = (Theme::light(), custom());
            let icons = crate::ruwel::Icons::with_sources(std::sync::Arc::new(|| {}), vec![]);
            title_bar_with_style(&st, "custom_bar", s.active, None, |tb| {
                rune::row().w_full().h_full().center_y()
                    .child(rune::text("Project").color(tb.dropdown_style.colors.content))
                    .child(crate::ruwel::IconButton::<S>::new("bar_button", "Settings").style(tb.icon_button_style).view(s, &t, &icons, 2.0))
            })
        }
        for active in [true, false] {
            let mut rt = crate::ruwel::fonts::runtime(S { active, ..S::default() }, view, (400.0, 120.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            let els = rt.elements();
            let button = els.iter().find(|e| e.key.as_deref() == Some("bar_button")).expect("the button");
            assert_eq!(button.fill, hex("#13579B"), "the title bar's icon button style, from the scope");
        }
    }
}
