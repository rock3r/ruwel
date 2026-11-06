//! Checkbox and RadioButton (Jewel's IntUiCheckboxStyling.kt / IntUiRadioButtonStyling.kt, and the
//! expUI checkBox*.svg / radio*.svg icons they draw).
use super::{BASELINE_SHIM, BODY, HasIx, Theme, interactive};
use rune::{Color, El, Shape, el, row, text};

struct BoxColors { bg: Color, border: Color, mark: Color }

/// The `Checkbox.*` icon colours: Light patches the SVGs through IntUiLightTheme's palette keys;
/// Dark uses the SVGs' own colours.
fn box_colors(t: Theme, checked: bool, enabled: bool) -> BoxColors {
    let h = |s: &str| rune::color::hex(s).expect("hex");
    match (t.dark, enabled, checked) {
        (_, true, true) => BoxColors { bg: h("#3574F0"), border: h("#3574F0"), mark: h("#FFFFFF") },
        (false, true, false) => BoxColors { bg: t.gray(14), border: t.gray(8), mark: t.gray(14) },
        (false, false, _) => BoxColors { bg: t.gray(13), border: t.gray(11), mark: t.gray(9) },
        (true, true, false) => BoxColors { bg: h("#2B2D30"), border: h("#5A5D63"), mark: h("#2B2D30") },
        (true, false, _) => BoxColors { bg: h("#393B40"), border: h("#5A5D63"), mark: h("#6F737A") },
    }
}

fn label_el(t: Theme, label: &'static str, enabled: bool) -> El {
    let disabled = if t.dark { t.gray(7) } else { t.gray(8) };
    text(label).font(BODY).color(if enabled { t.text() } else { disabled }).offset(0.0, BASELINE_SHIM)
}

/// A Jewel checkbox: a 16 dp box (3 dp corners, 1 dp border) in a 24 dp cell, 5 dp before the label.
pub fn checkbox<S: HasIx>(s: &S, t: Theme, key: &'static str, label: &'static str, checked: bool,
                          enabled: bool, on_toggle: fn(&mut S)) -> El {
    let f = s.ix().flags(key, enabled);
    let c = box_colors(t, checked, enabled);
    let focus = f.focused && enabled;
    let mut bx = el().size(16.0, 16.0).radius(3.0).fill(c.bg)
        // Unchecked + focused: the border becomes 2 px blue (checkBoxFocused.svg).
        .border(if focus && !checked { 2.0 } else { 1.0 }, if focus && !checked { t.focus() } else { c.border });
    if checked {
        // checkBoxSelected.svg: M8 12.5 L11 15.5 L16.5 9 in the 24 px cell, 2 px, round caps.
        bx = bx.shape(Shape::new().stroke(vec![[4.0, 8.5], [7.0, 11.5], [12.5, 5.0]], 2.0, c.mark));
        // Checked + focused: an extra 2 px ring 1 px outside the box (rect 2,2 20x20 r4.5).
        if focus { bx = bx.outline(2.0, 1.0, t.focus()); }
    }
    let cell = row().size(24.0, 24.0).center().child(bx);
    let r = row().key(key).role("checkbox").label(label).checked(checked).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(5.0).center_y().child(cell).child(label_el(t, label, enabled));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_toggle(s) }) } else { r }
}

/// A Jewel radio button: a 16 dp circle in a 24 dp cell, a 6 dp dot when selected, 4 dp gap.
pub fn radio<S: HasIx>(s: &S, t: Theme, key: &'static str, label: &'static str, selected: bool,
                       enabled: bool, on_select: fn(&mut S)) -> El {
    let f = s.ix().flags(key, enabled);
    let c = box_colors(t, selected, enabled);
    let focus = f.focused && enabled;
    let mut dot = el().size(16.0, 16.0).radius(8.0).fill(c.bg).center()
        .border(if focus && !selected { 2.0 } else { 1.0 }, if focus && !selected { t.focus() } else { c.border });
    if selected {
        dot = dot.child(el().size(6.0, 6.0).radius(3.0).fill(c.mark));
        // Selected + focused: an extra 2 px ring (circle r=11 in the 24 px cell).
        if focus { dot = dot.outline(2.0, 2.0, t.focus()); }
    }
    let cell = row().size(24.0, 24.0).center().child(dot);
    let r = row().key(key).role("radio").label(label).checked(selected).focusable(enabled).disabled(!enabled)
        .no_focus_ring().gap(4.0).center_y().child(cell).child(label_el(t, label, enabled));
    let r = interactive::<S>(r, key, enabled);
    if enabled { r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_select(s) }) } else { r }
}
