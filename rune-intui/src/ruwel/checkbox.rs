//! Checkbox and RadioButton (Jewel's `Checkbox.kt` and `RadioButton.kt`, styled by `theme.checkbox`
//! and `theme.radio_button`). The boxes follow the `checkBox*.svg` and `radio*.svg` icons Jewel draws
//! (geometry in `theme::icon_art`, colours in `theme.extras.checkbox_icons`).
use super::theme::{CheckboxIconColors, icon_art};
use super::{BASELINE_SHIM, ComponentState, HasIx, Theme, interactive};
use rune::{Color, El, Shape, el, row, text};

struct BoxColors { bg: Color, border: Color, mark: Color }

/// The icon colours for a state: `Checkbox.{Background,Border,Foreground}.{Default,Selected,Disabled}`.
fn box_colors(c: &CheckboxIconColors, s: ComponentState) -> BoxColors {
    match (s.enabled, s.is_selected_or_indeterminate()) {
        (true, true) => BoxColors { bg: c.background_selected, border: c.border_selected, mark: c.foreground_selected },
        (true, false) => BoxColors { bg: c.background_default, border: c.border_default, mark: c.background_default },
        (false, _) => BoxColors { bg: c.background_disabled, border: c.border_disabled, mark: c.foreground_disabled },
    }
}

fn label_el(t: &Theme, label: &'static str, color: Color) -> El {
    text(label).font(t.body()).color(color).offset(0.0, BASELINE_SHIM)
}

/// A Jewel checkbox: the box in its icon cell, then the label.
pub fn checkbox<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str, checked: bool,
                          enabled: bool, on_toggle: fn(&mut S)) -> El {
    let f = s.ix().state(key, enabled).with_selected(checked);
    let (m, cs) = (&t.checkbox.metrics, &t.checkbox.colors);
    let c = box_colors(&t.extras.checkbox_icons, f);
    let focus = f.focused && enabled;
    let ring = t.extras.checkbox_icons.focus_wide;
    let w = icon_art::FOCUS_WIDTH;
    // Unchecked + focused (checkBoxFocused.svg): a larger box whose wider border is the focus colour.
    let (size, corner, border, border_color) = if focus && !checked {
        (icon_art::CHECKBOX_FOCUSED_BOX, icon_art::CHECKBOX_FOCUSED_CORNER, w, ring)
    } else {
        (icon_art::CHECKBOX_BOX, icon_art::CHECKBOX_CORNER, icon_art::BORDER_WIDTH, c.border)
    };
    let mut bx = el().size(size, size).radius(corner).fill(c.bg).border(border, border_color);
    if checked {
        bx = bx.shape(Shape::new().stroke(icon_art::CHECK_MARK.to_vec(), icon_art::CHECK_MARK_WIDTH, c.mark));
        // Checked + focused (checkBoxSelectedFocused.svg): a ring around the box, with the SVG's own
        // corner (see icon_art::CHECKBOX_RING).
        if focus {
            let r = icon_art::CHECKBOX_RING;
            bx = el().size(r, r).radius(icon_art::CHECKBOX_RING_CORNER).border(w, ring).center().child(bx);
        }
    }
    let cell = row().size(m.checkbox_size.width, m.checkbox_size.height).center().child(bx);
    let content = cs.content_for(f).unwrap_or(t.content_color);
    let r = row().key(key).role("checkbox").label(label).checked(checked).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(m.icon_content_gap).center_y().child(cell).child(label_el(t, label, content));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_toggle(s) }) } else { r }
}

/// A Jewel radio button: the circle in its icon cell, a dot when selected, then the label.
pub fn radio<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str, selected: bool,
                       enabled: bool, on_select: fn(&mut S)) -> El {
    let f = s.ix().state(key, enabled).with_selected(selected);
    let (m, cs) = (&t.radio_button.metrics, &t.radio_button.colors);
    let c = box_colors(&t.extras.checkbox_icons, f);
    let focus = f.focused && enabled;
    let ring = t.extras.checkbox_icons.focus_wide;
    let w = icon_art::FOCUS_WIDTH;
    // Unselected + focused (radioFocused.svg): a larger circle whose wider border is the focus colour.
    let (d, border, border_color) = if focus && !selected {
        (icon_art::RADIO_FOCUSED_DIAMETER, w, ring)
    } else {
        (icon_art::RADIO_DIAMETER, icon_art::BORDER_WIDTH, c.border)
    };
    let mut dot = el().size(d, d).radius(d / 2.0).fill(c.bg).center().border(border, border_color);
    if selected {
        let r = icon_art::RADIO_DOT;
        dot = dot.child(el().size(r, r).radius(r / 2.0).fill(c.mark));
        // Selected + focused (radioSelectedFocused.svg): a ring, its stroke centred on the
        // outlineSelectedFocusedSize circle.
        if focus { dot = dot.outline(w, (m.outline_selected_focused_size.width - d) / 2.0 - w / 2.0, ring); }
    }
    let cell = row().size(m.radio_button_size.width, m.radio_button_size.height).center().child(dot);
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

    #[derive(Default)]
    struct S { ix: Ix, dark: bool }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let t = if s.dark { Theme::dark() } else { Theme::light() };
        col().child(radio(s, &t, "r_off", "Radio off", false, false, |_| {}))
            .child(radio(s, &t, "r_on_off", "Radio on off", true, false, |_| {}))
            .child(checkbox(s, &t, "cb_off", "Checkbox off", false, false, |_| {}))
    }
    /// The colour Rune draws each label with, by label text.
    fn label_colors(dark: bool) -> Vec<(String, String)> {
        let mut rt = Runtime::new(S { dark, ..S::default() }, view, (240.0, 112.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.elements().into_iter().filter_map(|e| Some((e.text?, e.text_color?.hex().to_uppercase()))).collect()
    }

    /// The width and corner radius of the box, circle or focus ring drawn for `key` (the element
    /// inside its 24 pt icon cell), with `focused` forced on or off. `cb_on` is a checked checkbox.
    fn icon(key: &'static str, focused: bool) -> (f32, f32) {
        fn icons(s: &S, _: &mut Cx<S>) -> El {
            let t = Theme::light();
            col().child(radio(s, &t, "r", "Radio", false, true, |_| {}))
                .child(checkbox(s, &t, "cb", "Checkbox", false, true, |_| {}))
                .child(checkbox(s, &t, "cb_on", "Checked", true, true, |_| {}))
        }
        let mut rt = Runtime::new(S::default(), icons, (240.0, 112.0), Env::new(false, 2.0));
        if focused { rt.state.ix.forced = Some((key, ComponentState { focused: true, ..Default::default() })); }
        rt.frame(0.0);
        let els = rt.elements();
        let row = els.iter().position(|e| e.key.as_deref() == Some(key)).unwrap();
        let cell = els.iter().position(|e| e.parent == Some(row)).unwrap();
        let e = els.iter().find(|e| e.parent == Some(cell)).unwrap();
        (e.rect[2], e.radius)
    }
    fn icon_width(key: &'static str, focused: bool) -> f32 { icon(key, focused).0 }

    /// The sizes come from the SVGs, whose strokes are centred on the shape's edge: `radio.svg` is a
    /// circle of radius 8 with a 1 pt stroke (17 pt across), `radioFocused.svg` one of radius 8.5
    /// with a 2 pt stroke (19 pt), and `checkBoxFocused.svg` a 16 pt box with a 2 pt stroke (18 pt).
    #[test]
    fn boxes_and_circles_have_the_svg_icons_outer_size() {
        assert_eq!(icon_width("r", false), 17.0);
        assert_eq!(icon_width("r", true), 19.0);
        assert_eq!(icon_width("cb", false), 16.0);
        assert_eq!(icon_width("cb", true), 18.0);
    }

    /// `checkBoxSelectedFocused.svg` rings the checked box with a rect 20 pt across, `rx="4.5"` and a
    /// 2 pt stroke: 22 pt across with a 5.5 pt outer corner. An outline on the box would round it to 6.
    #[test]
    fn the_checked_focus_ring_has_the_svg_corner() {
        assert_eq!(icon("cb_on", false), (16.0, 3.0));
        assert_eq!(icon("cb_on", true), (22.0, 5.5));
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
