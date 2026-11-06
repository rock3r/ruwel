//! Link (Jewel's `Link.kt`, styled by `theme.link`): link-coloured text, underlined while hovered.
use super::theme::UnderlineBehavior;
use super::{BASELINE_SHIM, HasIx, Theme, interactive};
use rune::{El, Span, text};

pub fn link<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str, enabled: bool,
                      on_click: fn(&mut S)) -> El {
    let f = s.ix().flags(key, enabled);
    let (c, m) = (&t.link.colors, &t.link.metrics);
    // LinkColors.contentFor: disabled > pressed > hovered > focused > normal. Ruwel has no visited state yet.
    let color = if !enabled { c.content_disabled } else if f.pressed { c.content_pressed } else if f.hovered { c.content_hovered }
        else if f.focused { c.content_focused } else { c.content };
    let mut l = text(label).font(t.body()).color(color).offset(0.0, BASELINE_SHIM);
    let underline = match t.link.underline_behavior { UnderlineBehavior::ShowAlways => true, UnderlineBehavior::ShowOnHover => f.hovered };
    if underline && enabled { l = l.spans(vec![Span::new(0, label.len()).underline(color)]); }
    // Size to the text (a column would otherwise stretch it), so the focus halo hugs the label.
    let mut l = l.key(key).role("link").label(label).focusable(enabled).disabled(!enabled).no_focus_ring().self_start();
    // Focus halo: an outline as wide as the theme's, with focusHaloCornerSize corners, just outside the text.
    if f.focused && enabled {
        let w = t.global_metrics.outline_width;
        l = l.radius(m.focus_halo_corner_size).outline(w, w / 2.0, t.global_colors.outlines.focused);
    }
    let l = interactive::<S>(l, key, enabled);
    if enabled { l.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) }) } else { l }
}
