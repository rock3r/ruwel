//! Checkbox and RadioButton (Jewel's `Checkbox.kt` and `RadioButton.kt`, styled by `theme.checkbox`
//! and `theme.radio_button`). `checkbox` is Jewel's `CheckboxRow`, `bare_checkbox` its `Checkbox`
//! without a label, and `tri_state_checkbox` and `bare_tri_state_checkbox` its `TriStateCheckboxRow`
//! and `TriStateCheckbox`, whose state can also be indeterminate. `radio` is Jewel's
//! `RadioButtonRow` and `bare_radio` its `RadioButton` without a label. The box and the circle are the IntelliJ Platform's `checkBox*.svg` and
//! `radio*.svg` icons, drawn through the theme's icon data as Jewel draws them: the theme's path
//! overrides send the old `laf/icons` paths to the new UI's files, and the light theme recolours
//! them with its palette (see `icons::theme_data`).
use super::UiKey;
use super::activation::on_activation_keys;
use super::icons::IconHints;
use super::content::{Content, Label};
use super::{ComponentState, HasIx, Icons, Theme, interactive};
use rune::{El, row};

/// No content slot: a checkbox or radio button without a label.
const BARE: Option<fn(&Content) -> El> = None;

/// The state suffix Jewel's `Stateful` painter hint adds to an icon's file name: `Disabled` when
/// disabled, otherwise `Focused`, `Pressed` or `Hovered`, in that order, or nothing at rest.
pub(crate) fn stateful_suffix(s: ComponentState) -> &'static str {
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
pub(crate) fn pick(icons: &Icons, hints: &IconHints, base: &str, suffixes: &[&str], size: f32, scale: f32) -> String {
    let all = candidates(base, suffixes);
    let exists = |p: &str| icons.resolve(hints.path(p), hints.is_dark(), size, scale, false).is_some()
        || icons.resolve(p, hints.is_dark(), size, scale, false).is_some();
    all.iter().find(|p| exists(p)).cloned().unwrap_or_else(|| all.last().cloned().unwrap_or_default())
}

/// The theme's icon hints. Ruwel's themes are Int UI's, whose icon data depends only on darkness.
fn hints(t: &Theme) -> IconHints { IconHints::int_ui(t.is_dark) }

/// A checkbox's state (Compose's `ToggleableState`): on, off, or indeterminate, which a checkbox
/// shows when some of what it controls is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleableState { On, Off, Indeterminate }

impl From<bool> for ToggleableState {
    fn from(on: bool) -> Self { if on { ToggleableState::On } else { ToggleableState::Off } }
}

/// The file suffix hints Jewel's checkbox passes, in order: `Indeterminate` for that state, then
/// `Selected` for on and indeterminate, then the state suffix (`CheckboxImpl`).
fn checkbox_suffixes(state: ToggleableState, f: ComponentState) -> [&'static str; 3] {
    [
        if state == ToggleableState::Indeterminate { "Indeterminate" } else { "" },
        if state == ToggleableState::Off { "" } else { "Selected" },
        stateful_suffix(f),
    ]
}

/// A control's row: with content, the icon at the left and then the content.
///
/// The content is then the first child of a reversed row. A row takes its baseline from its first
/// child, so a text beside the control in an `items_baseline` row sits on the content's baseline, as
/// in Compose, and not on the icon's bottom edge (#570). `justify_end` keeps both at the left in a row
/// that is wider than they are.
fn control_row(has_content: bool) -> El {
    if has_content { rune::row_reverse().justify_end() } else { row() }
}

/// A Jewel checkbox in any state, with a label (`TriStateCheckboxRow`) or without (`TriStateCheckbox`).
/// Without one, `label` is only the accessibility name. Activation calls `on_click`; the app decides
/// the next state, as in Jewel.
#[allow(clippy::too_many_arguments)]
#[track_caller]
fn checkbox_impl<S: HasIx>(comp: &'static str, s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: Label,
                           slot: Option<impl FnOnce(&Content) -> El>, state: ToggleableState, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let shows_label = slot.is_some();
    let caller = std::panic::Location::caller();
    let mut f = s.ix().state(&key, enabled).with_selected(state != ToggleableState::Off);
    f.indeterminate = state == ToggleableState::Indeterminate;
    let (m, cs) = (&t.checkbox.metrics, &t.checkbox.colors);
    let size = m.checkbox_size.width;
    let h = hints(t);
    let path = pick(icons, &h, t.checkbox.icons.checkbox.new_ui_path, &checkbox_suffixes(state, f), size, scale);
    super::inspector::record_component(&key, comp, caller, Some(f), || vec![
        ("toggle_state", format!("{state:?}")),
        ("shows_label", shows_label.to_string()),
        ("icon_asset", path.clone()),
    ]);
    let cell = row().size(m.checkbox_size.width, m.checkbox_size.height).child(icons.icon_themed(&path, &h, size, scale));
    let r = control_row(slot.is_some()).key(key.as_str()).role("checkbox").label(label).focusable(enabled).disabled(!enabled).no_focus_ring().center_y();
    let r = match state { ToggleableState::Indeterminate => r.checked_mixed(), _ => r.checked(state == ToggleableState::On) };
    let r = match slot {
        Some(slot) => {
            let color = cs.content_for(f).unwrap_or(t.content_color);
            r.gap(m.icon_content_gap).child(slot(&Content { color, font: t.body(), state: f, theme: t })).child(cell)
        }
        None => r.child(cell),
    };
    let r = interactive::<S>(r, key.clone(), enabled);
    if !enabled { return r }
    let press = on_click.clone();
    let r = r.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s) });
    // The keyboard, as Compose's `triStateToggleable`.
    on_activation_keys::<S>(r, key, on_click)
}

/// A Jewel checkbox (`CheckboxRow`): the `checkBox*.svg` icon in its cell, then the label.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn checkbox<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                          checked: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    checkbox_impl("Checkbox", s, t, icons, scale, key, label.clone(), Some(move |c: &Content| c.text(label)), checked.into(), enabled, on_toggle)
}

/// [`checkbox`] with `content` in a slot in place of the label, as Jewel's
/// `CheckboxRow(checked, onCheckedChange) { content }` (#513): a function of the checkbox's
/// [`Content`], the content colour and text style for its state. `label` names it for accessibility.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn checkbox_with<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                               checked: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static,
                               content: impl FnOnce(&Content) -> El) -> El {
    checkbox_impl("Checkbox", s, t, icons, scale, key, label.into(), Some(content), checked.into(), enabled, on_toggle)
}

/// [`tri_state_checkbox`] with `content` in a slot, as [`checkbox_with`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn tri_state_checkbox_with<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                         state: ToggleableState, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static,
                                         content: impl FnOnce(&Content) -> El) -> El {
    checkbox_impl("TriStateCheckbox", s, t, icons, scale, key, label.into(), Some(content), state, enabled, on_click)
}

/// [`radio`] with `content` in a slot in place of the label, as Jewel's `RadioButtonRow { content }`
/// (#513). `label` names it for accessibility.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio_with<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                            selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static,
                            content: impl FnOnce(&Content) -> El) -> El {
    radio_impl(s, t, icons, scale, key, label.into(), Some(content), selected, enabled, on_select)
}

/// A Jewel checkbox without a label (`Checkbox`): the icon in its cell. `label` names it for
/// accessibility only.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn bare_checkbox<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                               checked: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    checkbox_impl("Checkbox", s, t, icons, scale, key, label.into(), BARE, checked.into(), enabled, on_toggle)
}

/// A Jewel checkbox that can also be indeterminate (`TriStateCheckboxRow`), with its label.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn tri_state_checkbox<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                    state: ToggleableState, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    checkbox_impl("TriStateCheckbox", s, t, icons, scale, key, label.clone(), Some(move |c: &Content| c.text(label)), state, enabled, on_click)
}

/// A Jewel checkbox that can also be indeterminate, without a label (`TriStateCheckbox`).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn bare_tri_state_checkbox<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                         state: ToggleableState, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    checkbox_impl("TriStateCheckbox", s, t, icons, scale, key, label.into(), BARE, state, enabled, on_click)
}

/// A Jewel radio button (`RadioButtonRow`): the `radio*.svg` icon in its cell, then the label.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                       selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    radio_impl(s, t, icons, scale, key, label.clone(), Some(move |c: &Content| c.text(label)), selected, enabled, on_select)
}

/// A Jewel radio button without a label (`RadioButton`): the icon in its cell. `label` names it
/// for accessibility only.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn bare_radio<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                            selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    radio_impl(s, t, icons, scale, key, label.into(), BARE, selected, enabled, on_select)
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn radio_impl<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: Label,
                        slot: Option<impl FnOnce(&Content) -> El>, selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let shows_label = slot.is_some();
    let caller = std::panic::Location::caller();
    let f = s.ix().state(&key, enabled).with_selected(selected);
    let (m, cs) = (&t.radio_button.metrics, &t.radio_button.colors);
    let size = m.radio_button_size.width;
    let h = hints(t);
    let path = pick(icons, &h, t.radio_button.icons.radio_button.new_ui_path, &[if selected { "Selected" } else { "" }, stateful_suffix(f)], size, scale);
    super::inspector::record_component(&key, "RadioButton", caller, Some(f), || vec![
        ("selected", selected.to_string()),
        ("shows_label", shows_label.to_string()),
        ("icon_asset", path.clone()),
    ]);
    let cell = row().size(m.radio_button_size.width, m.radio_button_size.height).child(icons.icon_themed(&path, &h, size, scale));
    let r = control_row(slot.is_some()).key(key.as_str()).role("radio").label(label).checked(selected).focusable(enabled).disabled(!enabled)
        .no_focus_ring().center_y();
    let r = match slot {
        Some(slot) => {
            let color = cs.content_for(f).unwrap_or(t.content_color);
            r.gap(m.icon_content_gap).child(slot(&Content { color, font: t.body(), state: f, theme: t })).child(cell)
        }
        None => r.child(cell),
    };
    let r = interactive::<S>(r, key.clone(), enabled);
    if !enabled { return r }
    let press = on_select.clone();
    let r = r.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s) });
    // The keyboard, as Compose's `selectable`, which Jewel's radio buttons use.
    on_activation_keys::<S>(r, key, on_select)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{ComponentState, Ix};
    use rune::{Cx, Env, Runtime, col};
    use std::sync::Arc;

    /// Labels built at run time, from the app's data, name and show checkboxes and radio buttons
    /// (#523), with a label and without one.
    #[test]
    fn checkboxes_and_radios_take_labels_built_at_run_time() {
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let t = Theme::light();
            let scale = cx.env().scale;
            let n = 3;
            col().padding(8.0).gap(4.0)
                .child(checkbox(s, &t, &s.icons, scale, "cb", format!("{n} files"), true, true, |_: &mut S| {}))
                .child(tri_state_checkbox(s, &t, &s.icons, scale, "tri", format!("All {n}"), ToggleableState::Indeterminate, true, |_: &mut S| {}))
                .child(bare_checkbox(s, &t, &s.icons, scale, "bare", format!("Row {n}"), false, true, |_: &mut S| {}))
                .child(radio(s, &t, &s.icons, scale, "r", format!("Size {n}"), true, true, |_: &mut S| {}))
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 200.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        assert_eq!([name("cb"), name("tri"), name("bare"), name("r")], ["3 files", "All 3", "Row 3", "Size 3"]);
        for shown in ["3 files", "All 3", "Size 3"] {
            assert!(els.iter().any(|e| e.text.as_deref() == Some(shown)), "{shown} is shown");
        }
    }

    /// A checkbox's and a radio button's slot takes their content colour, enabled and disabled, as
    /// Jewel's `LocalContentColor` gives it (#513); the label names the control.
    #[test]
    fn a_slot_takes_the_content_colour_enabled_and_disabled() {
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let t = Theme::light();
            let scale = cx.env().scale;
            let slot = |key: &'static str| move |c: &Content| row().gap(4.0).child(c.text("Styled").key(key)).child(c.text("text"));
            col().padding(8.0).gap(4.0)
                .child(checkbox_with(s, &t, &s.icons, scale, "cb", "Remember me", true, true, |_: &mut S| {}, slot("cb_text")))
                .child(checkbox_with(s, &t, &s.icons, scale, "cb_off", "Remember me", false, false, |_: &mut S| {}, slot("cb_off_text")))
                .child(tri_state_checkbox_with(s, &t, &s.icons, scale, "tri", "All", ToggleableState::Indeterminate, true, |_: &mut S| {}, slot("tri_text")))
                .child(radio_with(s, &t, &s.icons, scale, "rb", "Small", true, true, |_: &mut S| {}, slot("rb_text")))
                .child(radio_with(s, &t, &s.icons, scale, "rb_off", "Small", false, false, |_: &mut S| {}, slot("rb_off_text")))
        }
        let t = Theme::light();
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 200.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let color = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.text_color).expect(k);
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        let cb = &t.checkbox.colors;
        assert_eq!(color("cb_text"), cb.content.unwrap_or(t.content_color));
        assert_eq!(color("tri_text"), cb.content.unwrap_or(t.content_color));
        assert_eq!(color("cb_off_text"), cb.content_disabled);
        let rb = &t.radio_button.colors;
        assert_eq!(color("rb_text"), rb.content_selected.or(rb.content).unwrap_or(t.content_color));
        assert_eq!(color("rb_off_text"), rb.content_disabled);
        assert_eq!((name("cb").as_str(), name("rb").as_str()), ("Remember me", "Small"));
    }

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
        let mut rt = crate::ruwel::fonts::runtime(S { dark, ..S::default() }, view, (240.0, 112.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.elements().into_iter().filter_map(|e| Some((e.text?, e.text_color?.hex().to_uppercase()))).collect()
    }

    struct Rows { ix: Ix, icons: Icons, checked: [bool; 3], picked: Option<usize> }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const CHECKS: [&str; 3] = ["check_0", "check_1", "check_2"];
    const PICKS: [&str; 3] = ["pick_0", "pick_1", "pick_2"];

    /// Checkboxes and radio buttons built from rows, each callback capturing its row's index
    /// (#442): a press toggles or picks its own row only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(4.0);
            for i in 0..3 {
                c = c.child(checkbox(s, &t, &s.icons, 2.0, CHECKS[i], "Row", s.checked[i], true, move |s: &mut Rows| s.checked[i] ^= true))
                    .child(radio(s, &t, &s.icons, 2.0, PICKS[i], "Pick", s.picked == Some(i), true, move |s: &mut Rows| s.picked = Some(i)));
            }
            c
        }
        let rows = Rows { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), checked: [false; 3], picked: None };
        let mut rt: Runtime<Rows> = crate::ruwel::fonts::runtime(rows, rows_view, (240.0, 240.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let click = |rt: &mut Runtime<Rows>, key: &str, t: f64| {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(t);
            rt.pointer_up(x, y);
            rt.frame(t + 0.05);
        };
        click(&mut rt, "check_2", 0.1);
        click(&mut rt, "pick_1", 0.2);
        assert_eq!((rt.state.checked, rt.state.picked), ([false, false, true], Some(1)));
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
            let tri = |state, s: ComponentState| {
                let p = pick(&icons, &h, cb, &checkbox_suffixes(state, s), 24.0, 2.0);
                h.path(&p).rsplit('/').next().unwrap().to_string()
            };
            assert_eq!(tri(ToggleableState::Indeterminate, st(true, false, false, false)), "checkBoxIndeterminateSelected.svg");
            assert_eq!(tri(ToggleableState::Indeterminate, st(true, true, false, true)), "checkBoxIndeterminateSelectedFocused.svg");
            assert_eq!(tri(ToggleableState::Indeterminate, st(false, false, false, false)), "checkBoxIndeterminateSelectedDisabled.svg");
            assert_eq!(tri(ToggleableState::On, st(true, true, false, false)), "checkBoxSelectedFocused.svg");
            assert_eq!(tri(ToggleableState::Off, st(true, false, false, false)), "checkBox.svg");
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

    /// Two checkboxes that count their activations.
    #[derive(Default)]
    struct Two { ix: Ix, icons: Option<Icons>, a: u32, b: u32 }
    impl HasIx for Two {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn two(s: &Two, _: &mut Cx<Two>) -> El {
        let t = Theme::light();
        let i = s.icons.as_ref().unwrap();
        col().child(checkbox(s, &t, i, 1.0, "a", "A", s.a % 2 == 1, true, |s| s.a += 1))
            .child(checkbox(s, &t, i, 1.0, "b", "B", s.b % 2 == 1, true, |s| s.b += 1))
    }
    fn key(name: &str) -> rune::KeyEvent {
        let key = match name { "Tab" => rune::Key::Tab, "Enter" => rune::Key::Enter, _ => rune::Key::Text(" ".into()) };
        rune::KeyEvent { key, mods: rune::Mods::default() }
    }

    #[test]
    fn space_and_enter_press_on_the_way_down_and_activate_once_on_release() {
        let state = Two { icons: Some(Icons::new(Arc::new(|| {})).blocking()), ..Two::default() };
        let mut rt = crate::ruwel::fonts::runtime(state, two, (240.0, 112.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let step = |rt: &mut Runtime<Two>, f: &dyn Fn(&mut Runtime<Two>)| { f(rt); rt.frame(1.0 / 60.0); };
        step(&mut rt, &|rt| rt.key(key("Tab")));
        for name in ["Space", "Enter"] {
            let before = rt.state.a;
            step(&mut rt, &|rt| rt.key(key(name)));
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before, Some("a")), "{name} down presses and does not activate");
            for _ in 0..3 { step(&mut rt, &|rt| rt.repeat_key(key(name))); }
            assert_eq!(rt.state.a, before, "{name} repeats do nothing");
            step(&mut rt, &|rt| { rt.key_up(key(name)); });
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before + 1, None), "{name} release activates once");
        }
        // Focus moves on while Space is down: neither checkbox activates.
        let (a, b) = (rt.state.a, rt.state.b);
        step(&mut rt, &|rt| rt.key(key("Space")));
        step(&mut rt, &|rt| rt.key(key("Tab")));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ix.pressed.as_deref(), None, "moving focus on ends the press: nothing shows pressed");
        step(&mut rt, &|rt| { rt.key_up(key("Space")); });
        assert_eq!((rt.state.a, rt.state.b, rt.state.ix.pressed.as_deref()), (a, b, None), "the release ends the press without activating");
    }

    /// A group of two radio buttons without a label that count their activations.
    #[derive(Default)]
    struct Radios { ix: Ix, icons: Option<Icons>, a: u32, b: u32 }
    impl HasIx for Radios {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn radios(s: &Radios, _: &mut Cx<Radios>) -> El {
        let t = Theme::light();
        let i = s.icons.as_ref().unwrap();
        row().child(bare_radio(s, &t, i, 1.0, "a", "A", s.a > s.b, true, |s| s.a += 1))
            .child(bare_radio(s, &t, i, 1.0, "b", "B", s.b >= s.a, true, |s| s.b += 1))
    }

    /// As Jewel's `selectable`: Space or Enter going down shows the press, repeats do nothing, the
    /// release selects once, and a press whose focus moves on ends without selecting anything.
    #[test]
    fn radio_space_and_enter_press_on_the_way_down_and_select_once_on_release() {
        let state = Radios { icons: Some(Icons::new(Arc::new(|| {})).blocking()), ..Radios::default() };
        let mut rt = crate::ruwel::fonts::runtime(state, radios, (240.0, 112.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let step = |rt: &mut Runtime<Radios>, f: &dyn Fn(&mut Runtime<Radios>)| { f(rt); rt.frame(1.0 / 60.0); };
        step(&mut rt, &|rt| rt.key(key("Tab")));
        for name in ["Space", "Enter"] {
            let before = rt.state.a;
            step(&mut rt, &|rt| rt.key(key(name)));
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before, Some("a")), "{name} down presses and does not select");
            for _ in 0..3 { step(&mut rt, &|rt| rt.repeat_key(key(name))); }
            assert_eq!(rt.state.a, before, "{name} repeats do nothing");
            step(&mut rt, &|rt| { rt.key_up(key(name)); });
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before + 1, None), "{name} release selects once");
        }
        let (a, b) = (rt.state.a, rt.state.b);
        step(&mut rt, &|rt| rt.key(key("Space")));
        step(&mut rt, &|rt| rt.key(key("Tab")));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ix.pressed.as_deref(), None, "moving focus on ends the press");
        step(&mut rt, &|rt| { rt.key_up(key("Space")); });
        assert_eq!((rt.state.a, rt.state.b, rt.state.ix.pressed.as_deref()), (a, b, None), "the release ends the press without selecting");
    }
}
