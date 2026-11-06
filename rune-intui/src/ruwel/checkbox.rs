//! Checkbox and RadioButton (Jewel's `Checkbox.kt` and `RadioButton.kt`, styled by `theme.checkbox`
//! and `theme.radio_button`). The boxes follow the `checkBox*.svg` and `radio*.svg` icons Jewel draws
//! (geometry in `theme::icon_art`, colours in `theme.extras.checkbox_icons`).
use super::theme::{CheckboxIconColors, icon_art};
use super::{BASELINE_SHIM, HasIx, Theme, interactive};
use rune::{Color, El, Shape, el, row, text};

struct BoxColors { bg: Color, border: Color, mark: Color }

/// The icon colours for a state: `Checkbox.{Background,Border,Foreground}.{Default,Selected,Disabled}`.
fn box_colors(c: &CheckboxIconColors, checked: bool, enabled: bool) -> BoxColors {
    match (enabled, checked) {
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
    let f = s.ix().flags(key, enabled);
    let (m, cs) = (&t.checkbox.metrics, &t.checkbox.colors);
    let c = box_colors(&t.extras.checkbox_icons, checked, enabled);
    let focus = f.focused && enabled;
    let ring = t.extras.checkbox_icons.focus_wide;
    let w = t.global_metrics.outline_width;
    let size = if focus { &m.outline_focused_size } else { &m.outline_size };
    let corner = if focus { m.outline_focused_corner_size } else { m.outline_corner_size };
    let mut bx = el().size(size.width, size.height).radius(corner).fill(c.bg)
        // Unchecked + focused (checkBoxFocused.svg): the border becomes the focus colour, as wide as an outline.
        .border(if focus && !checked { w } else { icon_art::BORDER_WIDTH }, if focus && !checked { ring } else { c.border });
    if checked {
        bx = bx.shape(Shape::new().stroke(icon_art::CHECK_MARK.to_vec(), icon_art::CHECK_MARK_WIDTH, c.mark));
        // Checked + focused (checkBoxSelectedFocused.svg): a ring around the box, its stroke centred
        // on the outlineSelectedFocusedSize rectangle.
        if focus { bx = bx.outline(w, (m.outline_selected_focused_size.width - size.width) / 2.0 - w / 2.0, ring); }
    }
    let cell = row().size(m.checkbox_size.width, m.checkbox_size.height).center().child(bx);
    let content = if !enabled { cs.content_disabled }
        else { (if checked { cs.content_selected } else { cs.content }).unwrap_or(t.content_color) };
    let r = row().key(key).role("checkbox").label(label).checked(checked).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(m.icon_content_gap).center_y().child(cell).child(label_el(t, label, content));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_toggle(s) }) } else { r }
}

/// A Jewel radio button: the circle in its icon cell, a dot when selected, then the label.
pub fn radio<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str, selected: bool,
                       enabled: bool, on_select: fn(&mut S)) -> El {
    let f = s.ix().flags(key, enabled);
    let (m, cs) = (&t.radio_button.metrics, &t.radio_button.colors);
    let c = box_colors(&t.extras.checkbox_icons, selected, enabled);
    let focus = f.focused && enabled;
    let ring = t.extras.checkbox_icons.focus_wide;
    let w = t.global_metrics.outline_width;
    let d = icon_art::RADIO_DIAMETER;
    let mut dot = el().size(d, d).radius(d / 2.0).fill(c.bg).center()
        .border(if focus && !selected { w } else { icon_art::BORDER_WIDTH }, if focus && !selected { ring } else { c.border });
    if selected {
        let r = icon_art::RADIO_DOT;
        dot = dot.child(el().size(r, r).radius(r / 2.0).fill(c.mark));
        // Selected + focused (radioSelectedFocused.svg): a ring, its stroke centred on the
        // outlineSelectedFocusedSize circle.
        if focus { dot = dot.outline(w, (m.outline_selected_focused_size.width - d) / 2.0 - w / 2.0, ring); }
    }
    let cell = row().size(m.radio_button_size.width, m.radio_button_size.height).center().child(dot);
    let content = match (enabled, selected, f.hovered) {
        (false, false, _) => cs.content_disabled,
        (false, true, _) => cs.content_selected_disabled,
        (true, false, false) => cs.content.unwrap_or(t.content_color),
        (true, false, true) => cs.content_hovered.unwrap_or(t.content_color),
        (true, true, false) => cs.content_selected.unwrap_or(t.content_color),
        (true, true, true) => cs.content_selected_hovered.unwrap_or(t.content_color),
    };
    let r = row().key(key).role("radio").label(label).checked(selected).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(m.icon_content_gap).center_y().child(cell).child(label_el(t, label, content));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_select(s) }) } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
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
