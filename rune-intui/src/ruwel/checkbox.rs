//! Checkbox and RadioButton (Jewel's `Checkbox.kt` and `RadioButton.kt`, styled by `theme.checkbox`
//! and `theme.radio_button`). The box and the circle are the IntelliJ Platform's `checkBox*.svg` and
//! `radio*.svg` icons, drawn through the theme's icon data as Jewel draws them: the theme's path
//! overrides send the old `laf/icons` paths to the new UI's files, and the light theme recolours
//! them with its palette (see `icons::theme_data`).
use super::icons::IconHints;
use super::{BASELINE_SHIM, ComponentState, HasIx, Icons, Theme, interactive};
use rune::{Color, El, row, text};

fn label_el(t: &Theme, label: &'static str, color: Color) -> El {
    text(label).font(t.body()).color(color).offset(0.0, BASELINE_SHIM)
}

/// The state suffix Jewel's `Stateful` painter hint adds to an icon's file name: `Disabled` when
/// disabled, otherwise `Focused`, `Pressed` or `Hovered`, in that order, or nothing at rest.
fn stateful_suffix(s: ComponentState) -> &'static str {
    if !s.enabled { "Disabled" }
    else if s.focused { "Focused" }
    else if s.pressed { "Pressed" }
    else if s.hovered { "Hovered" }
    else { "" }
}

/// The files Jewel's `ResourcePainterProvider` tries for `base` with these suffix hints, in order.
/// Each hint either applies or not, and earlier hints weigh more: with hints A and B the order is
/// AB, A, B, none. `checkBox.svg` with `Selected` and `Focused` tries `checkBoxSelectedFocused.svg`,
/// `checkBoxSelected.svg`, `checkBoxFocused.svg` and `checkBox.svg`.
fn candidates(base: &str, suffixes: &[&str]) -> Vec<String> {
    let (stem, ext) = base.rsplit_once('.').unwrap_or((base, ""));
    let mut names = vec![String::new()];
    for s in suffixes.iter().filter(|s| !s.is_empty()) {
        names = names.into_iter().flat_map(|n| [format!("{n}{s}"), n]).collect();
    }
    names.into_iter().map(|n| format!("{stem}{n}.{ext}")).collect()
}

/// The first candidate that exists, read through the theme's path overrides (as Jewel's
/// `PathOverride` hint does) or as it is.
fn pick(icons: &Icons, hints: &IconHints, base: &str, suffixes: &[&str], size: f32, scale: f32) -> String {
    let all = candidates(base, suffixes);
    let exists = |p: &str| icons.resolve(hints.path(p), hints.is_dark(), size, scale, false).is_some()
        || icons.resolve(p, hints.is_dark(), size, scale, false).is_some();
    all.iter().find(|p| exists(p)).cloned().unwrap_or_else(|| all.last().cloned().unwrap_or_default())
}

/// The theme's icon hints. Ruwel's themes are Int UI's, whose icon data depends only on darkness.
fn hints(t: &Theme) -> IconHints { IconHints::int_ui(t.is_dark) }

/// A Jewel checkbox: the `checkBox*.svg` icon in its cell, then the label.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn checkbox<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                          checked: bool, enabled: bool, on_toggle: fn(&mut S)) -> El {
    let f = s.ix().state(key, enabled).with_selected(checked);
    let (m, cs) = (&t.checkbox.metrics, &t.checkbox.colors);
    let size = m.checkbox_size.width;
    let h = hints(t);
    let path = pick(icons, &h, t.checkbox.icons.checkbox.new_ui_path, &[if checked { "Selected" } else { "" }, stateful_suffix(f)], size, scale);
    let cell = row().size(m.checkbox_size.width, m.checkbox_size.height).child(icons.icon_themed(&path, &h, size, scale));
    let content = cs.content_for(f).unwrap_or(t.content_color);
    let r = row().key(key).role("checkbox").label(label).checked(checked).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(m.icon_content_gap).center_y().child(cell).child(label_el(t, label, content));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_toggle(s) }) } else { r }
}

/// A Jewel radio button: the `radio*.svg` icon in its cell, then the label.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                       selected: bool, enabled: bool, on_select: fn(&mut S)) -> El {
    let f = s.ix().state(key, enabled).with_selected(selected);
    let (m, cs) = (&t.radio_button.metrics, &t.radio_button.colors);
    let size = m.radio_button_size.width;
    let h = hints(t);
    let path = pick(icons, &h, t.radio_button.icons.radio_button.new_ui_path, &[if selected { "Selected" } else { "" }, stateful_suffix(f)], size, scale);
    let cell = row().size(m.radio_button_size.width, m.radio_button_size.height).child(icons.icon_themed(&path, &h, size, scale));
    let content = cs.content_for(f).unwrap_or(t.content_color);
    let r = row().key(key).role("radio").label(label).checked(selected).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(m.icon_content_gap).center_y().child(cell).child(label_el(t, label, content));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_select(s) }) } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{ComponentState, Ix};
    use rune::{Cx, Env, Runtime, col};
    use std::sync::Arc;

    struct S { ix: Ix, dark: bool, icons: Icons }
    impl Default for S {
        fn default() -> Self { S { ix: Ix::default(), dark: false, icons: Icons::new(Arc::new(|| {})).blocking() } }
    }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let t = if s.dark { Theme::dark() } else { Theme::light() };
        let i = &s.icons;
        col().child(radio(s, &t, i, 2.0, "r_off", "Radio off", false, false, |_| {}))
            .child(radio(s, &t, i, 2.0, "r_on_off", "Radio on off", true, false, |_| {}))
            .child(checkbox(s, &t, i, 2.0, "cb_off", "Checkbox off", false, false, |_| {}))
    }
    /// The colour Rune draws each label with, by label text.
    fn label_colors(dark: bool) -> Vec<(String, String)> {
        let mut rt = Runtime::new(S { dark, ..S::default() }, view, (240.0, 112.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.elements().into_iter().filter_map(|e| Some((e.text?, e.text_color?.hex().to_uppercase()))).collect()
    }

    #[test]
    fn candidates_follow_jewels_hint_order() {
        assert_eq!(candidates("a/checkBox.svg", &["Selected", "Focused"]),
            ["a/checkBoxSelectedFocused.svg", "a/checkBoxSelected.svg", "a/checkBoxFocused.svg", "a/checkBox.svg"]);
        assert_eq!(candidates("a/radio.svg", &["", "Hovered"]), ["a/radioHovered.svg", "a/radio.svg"]);
        assert_eq!(candidates("a/radio.svg", &["", ""]), ["a/radio.svg"]);
    }

    /// The new UI's file each state reads. Hovered and pressed have no files of their own and fall
    /// back to the icon at rest, as in Jewel.
    #[test]
    fn each_state_reads_the_new_ui_file_jewel_reads() {
        let icons = Icons::new(Arc::new(|| {})).blocking();
        let st = |enabled, focused, pressed, hovered| ComponentState { enabled, focused, pressed, hovered, ..Default::default() };
        for dark in [false, true] {
            let t = if dark { Theme::dark() } else { Theme::light() };
            let h = hints(&t);
            let cb = t.checkbox.icons.checkbox.new_ui_path;
            let read = |base: &str, sel: bool, s: ComponentState| {
                let p = pick(&icons, &h, base, &[if sel { "Selected" } else { "" }, stateful_suffix(s)], 24.0, 2.0);
                h.path(&p).rsplit('/').next().unwrap().to_string()
            };
            assert_eq!(read(cb, false, st(true, false, false, false)), "checkBox.svg");
            assert_eq!(read(cb, true, st(true, false, false, true)), "checkBoxSelected.svg");
            assert_eq!(read(cb, false, st(true, true, true, true)), "checkBoxFocused.svg");
            assert_eq!(read(cb, true, st(true, true, false, false)), "checkBoxSelectedFocused.svg");
            assert_eq!(read(cb, true, st(false, false, false, false)), "checkBoxSelectedDisabled.svg");
            let r = t.radio_button.icons.radio_button.new_ui_path;
            assert_eq!(read(r, true, st(true, true, true, false)), "radioSelectedFocused.svg");
            assert_eq!(read(r, false, st(false, false, false, false)), "radioDisabled.svg");
            assert!(h.path(&pick(&icons, &h, cb, &["", ""], 24.0, 2.0)).starts_with("themes/expUI/icons/dark/"), "dark {dark}");
        }
    }

    /// The glyph follows the window's scale: drawn at 1x and then at 2x through the same icons, it
    /// is rasterized again at 48 px, and the 2x frame does not reuse the 24 px raster.
    #[test]
    fn a_new_scale_rasterizes_the_glyph_again() {
        let icons = Icons::new(Arc::new(|| {})).blocking();
        let s = S::default();
        let t = Theme::light();
        let glyphs = |scale: f32| -> Vec<[u32; 2]> {
            let _ = checkbox(&s, &t, &icons, scale, "cb", "Box", true, true, |_| {});
            let mut v: Vec<[u32; 2]> = icons.rasters().into_iter()
                .filter(|(p, sc, _)| p.ends_with("checkBoxSelected.svg") && *sc == scale).map(|(_, _, px)| px).collect();
            v.sort();
            v
        };
        assert_eq!(glyphs(1.0), [[24, 24]]);
        assert_eq!(glyphs(2.0), [[48, 48]]);
        assert_eq!(glyphs(1.0), [[24, 24]], "going back to 1x reuses the 1x raster");
    }

    /// Jewel's dark radio button draws disabled labels in gray 8 and the dark checkbox in gray 7.
    #[test]
    fn disabled_labels_use_each_controls_own_colour() {
        let dark = label_colors(true);
        assert_eq!(dark, vec![
            ("Radio off".into(), "#868A91FF".into()),
            ("Radio on off".into(), "#868A91FF".into()),
            ("Checkbox off".into(), "#6F737AFF".into()),
        ]);
        let light = label_colors(false);
        assert!(light.iter().all(|(_, c)| c == "#A8ADBDFF"), "{light:?}");
    }
}
