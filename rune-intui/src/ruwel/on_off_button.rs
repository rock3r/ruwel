//! OnOffButton (Jewel 0.43's `OnOffButton.kt`, styled by `OnOffButtonStyle`): the IntelliJ Platform
//! toggle switch. It draws the platform's `toggle*.svg` images, recoloured by the theme's `toggle-*`
//! colours (`icons::theme_data`), in the 32 by 22 point box of `theme.on_off_button`: `toggleOn` or `toggleOff`, then
//! `Disabled` or `Focused` as Jewel's `Stateful` hint adds them. The images are rasterized as
//! Skia rasterizes them for Jewel, with analytic anti-aliasing (`icons::analytic`). The images leave room for the
//! focus ring, so the button keeps its size when it gains the focus; Jewel has no hovered or pressed
//! images, so those states draw the image at rest.
//!
//! As Compose's `toggleable` with `Role.Switch`: a click, or Space or Enter while it has the focus,
//! calls `on_checked_change` with the new value, and the app decides. A disabled button can't be
//! focused. Jewel gives the button no accessible name; give it one with `.label(..)` on the result.
use super::UiKey;
use super::checkbox::{pick, stateful_suffix};
use super::icons::IconHints;
use super::{HasIx, Icons, Theme, interactive};
use super::activation::on_activation_keys;
use rune::{El, row};

/// A Jewel `OnOffButton` keyed `key`, on when `checked`. Activation calls `on_checked_change` with
/// `!checked`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn on_off_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, checked: bool, enabled: bool,
                               on_checked_change: impl Fn(&mut S, bool) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let caller = std::panic::Location::caller();
    let f = s.ix().state(&key, enabled).with_selected(checked);
    let hints = IconHints::int_ui(t.is_dark);
    let (m, base) = (&t.on_off_button.metrics.size, t.on_off_button.icons.on_off_button.new_ui_path);
    let (w, h) = (m.width, m.height);
    let path = pick(icons, &hints, base, &[if checked { "On" } else { "Off" }, stateful_suffix(f)], w.max(h), scale);
    super::inspector::record_component(&key, "OnOffButton", caller, Some(f), || vec![
        ("checked", checked.to_string()),
        ("icon_asset", path.clone()),
    ]);
    let r = row().key(key.as_str()).role("switch").checked(checked).focusable(enabled).disabled(!enabled).no_focus_ring()
        .size(w, h)
        // Icons rasterize an SVG at its longer side in a square; the image is 32 by 22, so it is
        // drawn at 32 points into a box of its own shape, a texel to a device pixel. Rasterized
        // with Skia's analytic anti-aliasing, as Jewel's are, so the curved edges match (#505).
        .child(icons.icon_themed_analytic(&path, &hints, w.max(h), scale).size(w, h));
    let r = interactive::<S>(r, key.clone(), enabled);
    if !enabled { return r }
    let (press, keys) = (on_checked_change.clone(), on_checked_change);
    let r = r.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s, !checked) });
    on_activation_keys::<S>(r, key, move |s: &mut S| keys(s, !checked))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Key, KeyEvent, Mods};
    use std::sync::Arc;

    struct App { ix: Ix, icons: Icons, on: bool, enabled: bool, changes: Vec<bool> }
    impl HasIx for App {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        rune::col().padding(8.0).child(on_off_button(s, &t, &s.icons, cx.env().scale, "sw", s.on, s.enabled,
            |s: &mut App, v| { s.changes.push(v); s.on = v }))
    }
    fn runtime(on: bool, enabled: bool) -> rune::Runtime<App> {
        let app = App { ix: Ix::tracking_activation(), icons: Icons::new(Arc::new(|| {})).blocking(), on, enabled, changes: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (100.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }

    /// A click and Space each flip it, as Compose's `toggleable` with the new value.
    #[test]
    fn a_click_or_space_flips_it() {
        let mut rt = runtime(false, true);
        let (x, y) = rt.find("sw").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
        assert_eq!(rt.state.changes, [true]);
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.key_up(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.changes, [true, false]);
    }

    /// A disabled button takes no click and no focus.
    #[test]
    fn a_disabled_one_does_nothing() {
        let mut rt = runtime(true, false);
        let (x, y) = rt.find("sw").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() }); rt.frame(0.0);
        assert!(rt.state.changes.is_empty());
        assert_eq!(rt.state.ix.focused.as_deref(), None);
    }

    /// Its image is Jewel's for each state: on or off, then disabled or focused.
    #[test]
    fn it_draws_the_toggle_image_of_its_state() {
        let h = IconHints::int_ui(false);
        let icons = Icons::new(Arc::new(|| {})).blocking();
        let base = Theme::light().on_off_button.icons.on_off_button.new_ui_path;
        let path = |checked: bool, suffix: &str| pick(&icons, &h, base, &[if checked { "On" } else { "Off" }, suffix], 32.0, 2.0);
        assert_eq!(path(true, ""), "com/intellij/ide/ui/laf/icons/toggleOn.svg");
        assert_eq!(path(false, "Focused"), "com/intellij/ide/ui/laf/icons/toggleOffFocused.svg");
        assert_eq!(path(true, "Disabled"), "com/intellij/ide/ui/laf/icons/toggleOnDisabled.svg");
        assert_eq!(path(false, "Hovered"), "com/intellij/ide/ui/laf/icons/toggleOff.svg", "no hovered image: the one at rest");
    }

    /// Its image is rasterized with Skia's analytic anti-aliasing, as Jewel's is (#505), not by
    /// resvg through Rune's image cache: 64 by 44 device pixels at 2x.
    #[test]
    fn it_draws_its_image_as_skia_does() {
        let rt = runtime(false, true);
        assert_eq!(rt.state.icons.analytic_rasters(), [("com/intellij/ide/ui/laf/icons/toggleOff.svg".to_string(), [64, 44])]);
        assert!(rt.state.icons.rasters().iter().all(|r| !r.0.contains("toggle")), "{:?}", rt.state.icons.rasters());
    }

    /// The light theme's `toggle-off-bg`, 19% black, replaces the white fill of `toggleOff.svg`'s
    /// track, as Jewel's `ColorKeyPaletteReplacement` writes it.
    #[test]
    fn the_theme_recolours_the_track() {
        let svg = br##"<svg><path d="M0 0" fill="white" color-fill-key="toggle-off-bg" fill-opacity="0.23"/></svg>"##;
        let out = String::from_utf8(IconHints::int_ui(false).patch("com/intellij/ide/ui/laf/icons/toggleOff.svg", svg).unwrap()).unwrap();
        assert!(out.contains(r##"fill="#000000""##) && out.contains(r#"fill-opacity="0.1882353""#), "{out}");
    }
}
