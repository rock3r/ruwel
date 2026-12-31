//! Badge (Jewel's `Badge.kt`, styled by `theme.badge`): a small pill with a short label, in one of
//! Int UI's badge colours.
//!
//! As Jewel's `BadgeImpl`: a row at least `min_height` tall with the style's padding, filled with the
//! state's background in a 100% rounded shape, the label in the `small` typography and the state's
//! content colour. A [`clickable_badge`], Jewel's `Badge` given an `onClick`, is clickable with the button role: the pointer
//! activates it on release, and Space or Enter once when the key comes up. It takes focus, and draws
//! the focus outline only when the keyboard focuses it. A [`badge`] takes no input.
use super::UiKey;
use super::activation::on_activation_keys;
use super::theme::BadgeStyle;
use super::{HasIx, Label, Theme, interactive};
use rune::{Cx, El, row, text};

/// A Jewel `Badge` keyed `key` showing `label` in `style` (Jewel's default is
/// `theme.badge.blue_secondary`), without an action: it takes no input. `enabled` picks its colours.
#[track_caller]
pub fn badge<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, style: &BadgeStyle, enabled: bool) -> El {
    badge_impl(s, cx, t, key, label.into(), style, enabled, None::<fn(&mut S)>)
}

/// A Jewel `Badge` given an `onClick`: a button that calls `on_click`, which may capture what it
/// needs, such as the row the badge is in (#487).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn clickable_badge<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, style: &BadgeStyle,
                                 enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    badge_impl(s, cx, t, key, label.into(), style, enabled, Some(on_click))
}

#[allow(clippy::too_many_arguments)]
fn badge_impl<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: Label, style: &BadgeStyle,
                        enabled: bool, on_click: Option<impl Fn(&mut S) + Clone + 'static>) -> El {
    let key: UiKey = key.into();
    // A badge without an action is still enabled, and draws its normal colours, as in Jewel.
    let st = s.ix().state(&key, enabled);
    let (m, c) = (&style.metrics, &style.colors);
    let mut b = row().key(key.as_str()).min_h(m.min_height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom).center();
    // The pill: a percentage corner is taken of the laid-out size, as Compose does, and Rune clamps a
    // radius to half the shorter side, so 100% is a pill.
    let [w, h] = cx.layout_size(&key).unwrap_or([m.min_height, m.min_height]);
    b = b.radius(m.corner_size.resolve(w, h)).fill(c.background_for(st))
        .child(text(label.clone()).font(t.typography.small.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(c.content_for(st)));
    let Some(on_click) = on_click else { return b.no_focus_ring() };
    b = b.label(label).role("button").focusable(enabled).disabled(!enabled);
    // Jewel's `focusOutline`: the global outline width, outside the shape, in the focused outline
    // colour, and only when the keyboard moved focus (`InputMode.Keyboard`), as Rune's focus ring is.
    b = super::interaction::focus_ring(b, &key, st, t.global_metrics.outline_width, t.global_colors.outlines.focused);
    let b = interactive::<S>(b, key.clone(), enabled);
    if !enabled { return b; }
    let press = on_click.clone();
    let b = b.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s) });
    on_activation_keys::<S>(b, key, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Badges built in a loop, each click capturing its row's index (#487): a click on a badge
    /// acts on its own row only.
    #[test]
    fn a_badge_callback_captures_its_row() {
        #[derive(Default)]
        struct Rows { ix: crate::ruwel::Ix, clicks: [u32; 3] }
        impl HasIx for Rows {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        const KEYS: [&str; 3] = ["row_0", "row_1", "row_2"];
        fn view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = rune::col().padding(8.0).gap(8.0);
            for (i, key) in KEYS.into_iter().enumerate() {
                c = c.child(row().child(clickable_badge(s, cx, &t, key, "New", &t.badge.blue_secondary, true, move |s: &mut Rows| s.clicks[i] += 1)));
            }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), view, (120.0, 120.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        for key in ["row_1", "row_2", "row_1"] {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..3 { rt.frame(1.0 / 60.0); }
        }
        assert_eq!(rt.state.clicks, [0, 2, 1]);
    }

    #[test]
    fn the_default_badge_style_is_blue_secondary() {
        let t = Theme::light();
        let b = &t.badge.blue_secondary;
        assert_eq!(b.colors.content, t.palette.blue(1));
        assert_eq!(b.colors.background, t.palette.blue(4).alpha(0x29 as f32 / 255.0));
        assert_eq!(b.metrics.min_height, 16.0);
    }
}
