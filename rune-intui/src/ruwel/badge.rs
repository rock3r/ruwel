//! Badge (Jewel's `Badge.kt`, styled by `theme.badge`): a small pill with a short label, in one of
//! Int UI's badge colours.
//!
//! As Jewel's `BadgeImpl`: a row at least `min_height` tall with the style's padding, filled with the
//! state's background in a 100% rounded shape, the label in the `small` typography and the state's
//! content colour. A badge given an `on_click` is clickable with the button role: the pointer
//! activates it on release, and Space or Enter once when the key comes up. It takes focus, and draws
//! the focus outline only when the keyboard focuses it. A badge without `on_click` takes no input.
use super::activation::on_activation_keys;
use super::theme::BadgeStyle;
use super::{HasIx, Theme, interactive};
use rune::{Cx, El, row, text};

/// A Jewel `Badge` keyed `key` showing `label` in `style` (Jewel's default is
/// `theme.badge.blue_secondary`). With `on_click`, the badge is a button.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn badge<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: &'static str, label: &'static str, style: &BadgeStyle,
                       enabled: bool, on_click: Option<fn(&mut S)>) -> El {
    // A badge without an action is still enabled, and draws its normal colours, as in Jewel.
    let st = s.ix().state(key, enabled);
    let (m, c) = (&style.metrics, &style.colors);
    let mut b = row().key(key).min_h(m.min_height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom).center();
    // The pill: a percentage corner is taken of the laid-out size, as Compose does, and Rune clamps a
    // radius to half the shorter side, so 100% is a pill.
    let [w, h] = cx.layout_size(key).unwrap_or([m.min_height, m.min_height]);
    b = b.radius(m.corner_size.resolve(w, h)).fill(c.background_for(st))
        .child(text(label).font(t.typography.small.to_rune()).rounded_lines().trim_lines().color(c.content_for(st)));
    let Some(on_click) = on_click else { return b.no_focus_ring() };
    b = b.label(label).role("button").focusable(enabled).disabled(!enabled);
    // Jewel's `focusOutline`: the global outline width, outside the shape, in the focused outline
    // colour, and only when the keyboard moved focus (`InputMode.Keyboard`), as Rune's focus ring is.
    b = b.focus_ring(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused);
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    let b = b.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) });
    on_activation_keys::<S>(b, key, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_badge_style_is_blue_secondary() {
        let t = Theme::light();
        let b = &t.badge.blue_secondary;
        assert_eq!(b.colors.content, t.palette.blue(1));
        assert_eq!(b.colors.background, t.palette.blue(4).alpha(0x29 as f32 / 255.0));
        assert_eq!(b.metrics.min_height, 16.0);
    }
}
