//! Every state combination of the spike components against Jewel's styling dump.
//!
//! The tables below are Jewel's priority rules written out row by row, one row per combination of
//! the flags a rule reads. Each row names the dump key suffix that Jewel picks for that state (for
//! example `Hovered` picks `button.default.colors.backgroundHovered`; empty picks the normal key).
//! The tests resolve the same state through Ruwel and compare the colour with the dump value, for
//! every theme in the dump. The rows come from these Jewel sources:
//!
//! - `FocusableComponentState.chooseValue` (backgrounds, content, text field borders and caret);
//! - `ButtonColors.borderFor` outside Swing compatibility mode (button borders);
//! - `CheckboxColors.contentFor`, `RadioButtonColors.contentFor`;
//! - `TitleBarColors.backgroundFor`, `DecoratedWindowColors.borderFor` (window activation).
//!
//! Every spike style passes its normal value as chooseValue's `active` value, so an inactive window
//! picks the same keys as an active one. The rows with and without `A` show that.
use super::compare::{Dump, same};
use super::Theme;
use crate::ruwel::{ButtonKind, ComponentState, HasIx, Ix, button, checkbox, link, radio, track_window_activation};
use rune::{Color, Cx, El, Env, Runtime, col};
use serde_json::{Value, json};
use std::path::PathBuf;

/// Flags `E`nabled, `F`ocused, `H`overed, `P`ressed, `A`ctive (`-` is off), then the key suffix for
/// chooseValue and for the button border rule.
const FOCUSABLE: [(&str, &str, &str); 32] = [
    ("-----", "Disabled", "Disabled"),
    ("E----", "", ""),
    ("-F---", "Disabled", "Disabled"),
    ("EF---", "Focused", "Focused"),
    ("--H--", "Disabled", "Disabled"),
    ("E-H--", "Hovered", "Hovered"),
    ("-FH--", "Disabled", "Disabled"),
    ("EFH--", "Hovered", "Focused"),
    ("---P-", "Disabled", "Disabled"),
    ("E--P-", "Pressed", "Pressed"),
    ("-F-P-", "Disabled", "Disabled"),
    ("EF-P-", "Pressed", "Focused"),
    ("--HP-", "Disabled", "Disabled"),
    ("E-HP-", "Pressed", "Pressed"),
    ("-FHP-", "Disabled", "Disabled"),
    ("EFHP-", "Pressed", "Focused"),
    ("----A", "Disabled", "Disabled"),
    ("E---A", "", ""),
    ("-F--A", "Disabled", "Disabled"),
    ("EF--A", "Focused", "Focused"),
    ("--H-A", "Disabled", "Disabled"),
    ("E-H-A", "Hovered", "Hovered"),
    ("-FH-A", "Disabled", "Disabled"),
    ("EFH-A", "Hovered", "Focused"),
    ("---PA", "Disabled", "Disabled"),
    ("E--PA", "Pressed", "Pressed"),
    ("-F-PA", "Disabled", "Disabled"),
    ("EF-PA", "Pressed", "Focused"),
    ("--HPA", "Disabled", "Disabled"),
    ("E-HPA", "Pressed", "Pressed"),
    ("-FHPA", "Disabled", "Disabled"),
    ("EFHPA", "Pressed", "Focused"),
];

/// Flags `E`nabled, `S`elected, `I`ndeterminate, `H`overed, then the checkbox and radio button
/// content key suffixes. As in Jewel's bit mask, an indeterminate checkbox also has the selected
/// bit; a radio button is never indeterminate, so those rows are checkbox only (`*` marks no row).
const TOGGLEABLE: [(&str, &str, &str); 12] = [
    ("----", "Disabled", "Disabled"),
    ("E---", "", ""),
    ("-S--", "Disabled", "SelectedDisabled"),
    ("ES--", "Selected", "Selected"),
    ("-SI-", "Disabled", "*"),
    ("ESI-", "", "*"),
    ("---H", "Disabled", "Disabled"),
    ("E--H", "", "Hovered"),
    ("-S-H", "Disabled", "SelectedDisabled"),
    ("ES-H", "Selected", "SelectedHovered"),
    ("-SIH", "Disabled", "*"),
    ("ESIH", "", "*"),
];

fn state(flags: &str) -> ComponentState {
    let on = |c| flags.contains(c);
    ComponentState {
        enabled: on('E'), focused: on('F'), hovered: on('H'), pressed: on('P'), active: on('A'),
        selected: on('S'), indeterminate: on('I'),
    }
}

fn dump(theme: &str) -> Dump {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../parity/jewel_styling/styling_{theme}.json"));
    Dump::parse(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}

fn hex(c: Color) -> Value { json!(c.hex().to_uppercase()) }
fn opt(c: Option<Color>) -> Value { c.map_or(json!("unspecified"), hex) }

/// Asserts that Ruwel's `ruwel` equals the dump value at `key`.
fn check(d: &Dump, key: String, ruwel: Value, row: &str) {
    let jewel = d.values.get(&key).unwrap_or_else(|| panic!("{}: no dump key {key}", d.theme));
    assert!(same(jewel, &ruwel), "{} {row}: {key} is {jewel} in Jewel, Ruwel picks {ruwel}", d.theme);
}

#[test]
fn buttons_pick_jewels_colour_in_every_state() {
    for (id, theme) in Theme::VARIANTS {
        let (t, d) = (theme(), dump(id));
        for (name, style) in [("default", &t.button.default), ("outlined", &t.button.outlined)] {
            let c = &style.colors;
            for (flags, fill, border) in FOCUSABLE {
                let s = state(flags);
                let k = |what: &str, suffix: &str| format!("button.{name}.colors.{what}{suffix}");
                check(&d, k("background", fill), opt(c.background_for(s)), flags);
                check(&d, k("content", fill), hex(c.content_for(s)), flags);
                check(&d, k("border", border), hex(c.border_for(s)), flags);
            }
        }
    }
}

#[test]
fn links_and_text_fields_pick_jewels_colour_in_every_state() {
    for (id, theme) in Theme::VARIANTS {
        let (t, d) = (theme(), dump(id));
        let (l, f) = (&t.link.colors, &t.text_field.colors);
        for (flags, fill, _) in FOCUSABLE {
            let s = state(flags);
            check(&d, format!("link.colors.content{fill}"), hex(l.content_for(s, false)), flags);
            check(&d, format!("textField.colors.background{fill}"), opt(f.background_for(s)), flags);
            check(&d, format!("textField.colors.content{fill}"), hex(f.content_for(s)), flags);
            // A text field's border follows chooseValue, not the button border rule.
            check(&d, format!("textField.colors.border{fill}"), hex(f.border_for(s)), flags);
            check(&d, format!("textField.colors.caret{fill}"), hex(f.caret_for(s)), flags);
        }
    }
}

#[test]
fn checkboxes_and_radio_buttons_pick_jewels_label_colour_in_every_state() {
    for (id, theme) in Theme::VARIANTS {
        let (t, d) = (theme(), dump(id));
        for (flags, checkbox, radio) in TOGGLEABLE {
            for active in ["", "A"] {
                let s = state(&format!("{flags}{active}"));
                check(&d, format!("checkbox.colors.content{checkbox}"), opt(t.checkbox.colors.content_for(s)), flags);
                if radio != "*" {
                    check(&d, format!("radioButton.colors.content{radio}"), opt(t.radio_button.colors.content_for(s)), flags);
                }
            }
        }
    }
}

/// `IconButtonColors.selectableBackgroundFor`, `selectableBorderFor` and `selectableForegroundFor`
/// (the toggleable ones read "on" where these read "selected"), in every combination of `E`nabled,
/// `F`ocused, `H`overed, `P`ressed, `A`ctive and `S`elected. The rules, from Jewel 0.42's bytecode:
/// the background picks disabled, selected and active, selected, pressed, hovered, focused; the
/// border picks disabled, selected and active, selected, focused, pressed, hovered; the foreground
/// is the selected-and-activated one only when selected and active.
#[test]
fn selectable_icon_buttons_pick_jewels_colours_in_every_state() {
    for theme in ["light", "dark", "light_header"] {
        let d = dump(theme);
        let t = Theme::VARIANTS.iter().find(|(id, _)| *id == theme).unwrap().1();
        let c = &t.icon_button.colors;
        for bits in 0..64u32 {
            let flags: String = "EFHPAS".chars().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, f)| f).collect();
            let s = state(&flags);
            let on = |f| flags.contains(f);
            let activated = on('S') && on('A');
            let background = if !on('E') { "Disabled" } else if activated { "SelectedActivated" } else if on('S') { "Selected" }
                else if on('P') { "Pressed" } else if on('H') { "Hovered" } else if on('F') { "Focused" } else { "" };
            let border = if !on('E') { "Disabled" } else if activated { "SelectedActivated" } else if on('S') { "Selected" }
                else if on('F') { "Focused" } else if on('P') { "Pressed" } else if on('H') { "Hovered" } else { "" };
            check(&d, format!("iconButton.colors.background{background}"), opt(c.selectable_background_for(s)), &flags);
            check(&d, format!("iconButton.colors.border{border}"), opt(c.selectable_border_for(s)), &flags);
            let foreground = if activated { opt(c.foreground_selected_activated) } else { json!("unspecified") };
            assert_eq!(opt(c.selectable_foreground_for(s)), foreground, "{theme} {flags}: foreground");
        }
    }
}

/// `ChipColors.backgroundFor`, `contentFor` and `borderFor`, in every combination of `E`nabled,
/// `F`ocused, `H`overed, `P`ressed and `S`elected. The rule, from Jewel 0.42's bytecode: a selected
/// chip picks the `Selected` values, any other the plain ones, each by disabled, pressed, focused,
/// hovered, then at rest.
#[test]
fn chips_pick_jewels_colours_in_every_state() {
    for theme in ["light", "dark", "light_header"] {
        let d = dump(theme);
        let t = Theme::VARIANTS.iter().find(|(id, _)| *id == theme).unwrap().1();
        let c = &t.chip.colors;
        for bits in 0..32u32 {
            let flags: String = "EFHPS".chars().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, f)| f).collect();
            let s = state(&flags);
            let on = |f| flags.contains(f);
            let suffix = format!("{}{}", if on('S') { "Selected" } else { "" },
                if !on('E') { "Disabled" } else if on('P') { "Pressed" } else if on('F') { "Focused" } else if on('H') { "Hovered" } else { "" });
            check(&d, format!("chip.colors.background{suffix}"), hex(c.background_for(s)), &flags);
            check(&d, format!("chip.colors.content{suffix}"), hex(c.content_for(s)), &flags);
            check(&d, format!("chip.colors.border{suffix}"), hex(c.border_for(s)), &flags);
        }
    }
}

/// `SegmentedControlButtonColors.backgroundFor`, `borderFor` and `contentFor` in every combination of
/// `E`nabled, `H`overed, `P`ressed, `S`elected and the whole control having focus (`C`), and
/// `SegmentedControlColors.borderFor` in every combination of `E`, `F`ocused, `H` and `P`. The rules
/// come from Jewel 0.42's bytecode.
#[test]
fn segmented_controls_pick_jewels_colours_in_every_state() {
    for theme in ["light", "dark", "light_header"] {
        let d = dump(theme);
        let t = Theme::VARIANTS.iter().find(|(id, _)| *id == theme).unwrap().1();
        let b = &t.segmented_control_button.colors;
        for bits in 0..32u32 {
            let flags: String = "EHPSC".chars().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, f)| f).collect();
            let on = |f| flags.contains(f);
            let s = state(&flags.replace('C', ""));
            let background = if !on('E') { "" } else if on('S') && on('C') { "SelectedFocused" } else if on('S') { "Selected" }
                else if on('P') { "Pressed" } else if on('H') { "Hovered" } else { "" };
            let border = if !on('S') { "" } else if !on('E') { "SelectedDisabled" } else if on('C') { "SelectedFocused" } else { "Selected" };
            let content = if on('E') { "" } else { "Disabled" };
            check(&d, format!("segmentedControlButton.colors.background{background}"), hex(b.background_for(s, on('C'))), &flags);
            check(&d, format!("segmentedControlButton.colors.border{border}"), hex(b.border_for(s, on('C'))), &flags);
            check(&d, format!("segmentedControlButton.colors.content{content}"), hex(b.content_for(s)), &flags);
        }
        let c = &t.segmented_control.colors;
        for bits in 0..16u32 {
            let flags: String = "EFHP".chars().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, f)| f).collect();
            let on = |f| flags.contains(f);
            let border = if on('F') && on('E') { "Focused" } else if !on('E') { "Disabled" } else if on('P') { "Pressed" }
                else if on('H') { "Hovered" } else { "" };
            check(&d, format!("segmentedControl.colors.border{border}"), hex(c.border_for(state(&flags))), &flags);
        }
    }
}

/// `SliderColors.thumbFillFor` and `thumbBorderFor`: Jewel's `chooseColor`, the rule of the fill
/// column, in every state, for every theme.
#[test]
fn sliders_pick_jewels_thumb_colours_in_every_state() {
    for theme in ["light", "dark", "light_header"] {
        let d = dump(theme);
        let t = Theme::VARIANTS.iter().find(|(id, _)| *id == theme).unwrap().1();
        let c = &t.slider.colors;
        for (flags, fill, _) in FOCUSABLE {
            check(&d, format!("slider.colors.thumbFill{fill}"), hex(c.thumb_fill_for(state(flags))), flags);
            check(&d, format!("slider.colors.thumbBorder{fill}"), hex(c.thumb_border_for(state(flags))), flags);
        }
    }
}

#[test]
fn an_inactive_window_changes_the_title_bar_and_the_window_border() {
    for (id, theme) in Theme::VARIANTS {
        let (t, d) = (theme(), dump(id));
        for (active, title_bar, border) in [(true, "background", "border"), (false, "inactiveBackground", "borderInactive")] {
            let row = if active { "active" } else { "inactive" };
            check(&d, format!("titleBar.colors.{title_bar}"), hex(t.title_bar.colors.background_for(active)), row);
            check(&d, format!("decoratedWindow.colors.{border}"), hex(t.decorated_window.colors.border_for(active)), row);
        }
    }
}

/// The components themselves resolve through the rules: a button and a link drawn in every forced
/// state show the fill and text colour the table picks.
#[derive(Default)]
struct S { ix: Ix, dark: bool, checked: bool }
impl HasIx for S {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &S, _: &mut Cx<S>) -> El {
    let t = if s.dark { Theme::dark() } else { Theme::light() };
    let enabled = s.ix.forced.as_ref().is_none_or(|(_, f)| f.enabled);
    let icons = crate::ruwel::Icons::new(std::sync::Arc::new(|| {})).blocking();
    let root = col()
        .child(button(s, &t, "ok", "OK", ButtonKind::Default, enabled, |_| {}))
        .child(button(s, &t, "cancel", "Cancel", ButtonKind::Outlined, enabled, |_| {}))
        .child(link(s, &t, 2.0, "lnk", "Link", enabled, |_| {}))
        .child(checkbox(s, &t, &icons, 2.0, "cb", "Box", s.checked, enabled, |_| {}))
        .child(radio(s, &t, &icons, 2.0, "rb", "Radio", s.checked, enabled, |_| {}));
    track_window_activation::<S>(root)
}

fn drawn(rt: &Runtime<S>, key: &str) -> (Value, Value) {
    let els = rt.elements();
    let i = els.iter().position(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no element {key}"));
    let text = els.iter().find(|e| e.parent == Some(i) && e.text.is_some()).or(Some(&els[i])).and_then(|e| e.text_color);
    (hex(els[i].fill), text.map_or(Value::Null, hex))
}

#[test]
fn drawn_components_follow_the_table_in_every_state() {
    for (dark, id) in [(false, "light"), (true, "dark")] {
        let d = dump(id);
        for (flags, fill, _) in FOCUSABLE {
            for (key, prefix) in [("ok", "button.default"), ("cancel", "button.outlined")] {
                let mut rt = crate::ruwel::fonts::runtime(S { dark, ..S::default() }, view, (240.0, 200.0), Env::new(false, 2.0));
                rt.state.ix.forced = Some((key.into(), state(flags)));
                rt.frame(0.0);
                let (bg, text) = drawn(&rt, key);
                let want_bg = d.values[&format!("{prefix}.colors.background{fill}")].clone();
                // Rune draws an element without a fill as transparent.
                let want_bg = if want_bg == json!("unspecified") { json!("#00000000") } else { want_bg };
                assert!(same(&want_bg, &bg), "{id} {key} {flags}: fill {bg}, Jewel {want_bg}");
                check(&d, format!("{prefix}.colors.content{fill}"), text, flags);
            }
            let mut rt = crate::ruwel::fonts::runtime(S { dark, ..S::default() }, view, (240.0, 200.0), Env::new(false, 2.0));
            rt.state.ix.forced = Some(("lnk".into(), state(flags)));
            rt.frame(0.0);
            check(&d, format!("link.colors.content{fill}"), drawn(&rt, "lnk").1, flags);
        }
        // Ruwel's checkbox has no indeterminate state yet, so the drawn check skips those rows.
        for (flags, checkbox, radio) in TOGGLEABLE.iter().filter(|r| !r.0.contains('I')) {
            for (key, prefix, suffix) in [("cb", "checkbox", checkbox), ("rb", "radioButton", radio)] {
                let mut rt = crate::ruwel::fonts::runtime(S { dark, checked: flags.contains('S'), ..S::default() }, view, (240.0, 200.0),
                    Env::new(false, 2.0));
                rt.state.ix.forced = Some((key.into(), state(flags)));
                rt.frame(0.0);
                let t = if dark { Theme::dark() } else { Theme::light() };
                // An unspecified label colour is the theme's content colour.
                let want = match &d.values[&format!("{prefix}.colors.content{suffix}")] {
                    v if v == "unspecified" => hex(t.content_color),
                    v => v.clone(),
                };
                let got = drawn(&rt, key).1;
                assert!(same(&want, &got), "{id} {key} {flags}: label {got}, Jewel {want}");
            }
        }
    }
}

#[test]
fn the_window_reports_its_activation_to_ix() {
    let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 200.0), Env::new(false, 2.0));
    rt.frame(0.0);
    assert!(rt.state.ix.window_active, "headless runs start active");
    let active = |rt: &Runtime<S>| (drawn(rt, "ok"), drawn(rt, "cancel"));
    let before = active(&rt);
    rt.window_focus(false);
    rt.frame(0.016);
    assert!(!rt.state.ix.window_active);
    assert!(!rt.state.ix.state("ok", true).active);
    // Every spike style passes its normal colour as the active one, so nothing changes.
    assert_eq!(active(&rt), before);
    rt.window_focus(true);
    rt.frame(0.032);
    assert!(rt.state.ix.window_active);
}
