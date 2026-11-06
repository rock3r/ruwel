//! Link (Jewel's IntUiLinkStyling.kt): blue text, underlined only while hovered.
use super::{BASELINE_SHIM, BODY, HasIx, Theme, interactive};
use rune::{El, Span, text};

pub fn link<S: HasIx>(s: &S, t: Theme, key: &'static str, label: &'static str, enabled: bool,
                      on_click: fn(&mut S)) -> El {
    let f = s.ix().flags(key, enabled);
    let color = match (enabled, t.dark) { (false, false) => t.gray(8), (false, true) => t.gray(7),
        (true, false) => t.blue(2), (true, true) => t.blue(9) };
    let mut l = text(label).font(BODY).color(color).offset(0.0, BASELINE_SHIM);
    if f.hovered && enabled { l = l.spans(vec![Span::new(0, label.len()).underline(color)]); }
    // Size to the text (a column would otherwise stretch it), so the focus halo hugs the label.
    let mut l = l.key(key).role("link").label(label).focusable(enabled).disabled(!enabled).no_focus_ring().self_start();
    // Focus halo: a 2 dp outline with 2 dp corners.
    if f.focused && enabled { l = l.radius(2.0).outline(2.0, 1.0, t.focus()); }
    let l = interactive::<S>(l, key, enabled);
    if enabled { l.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) }) } else { l }
}
