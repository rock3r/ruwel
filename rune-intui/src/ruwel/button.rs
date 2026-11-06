//! DefaultButton and OutlinedButton (Jewel's `Button.kt`, styled by `theme.button`).
use super::{BASELINE_SHIM, Flags, HasIx, Theme, interactive};
use super::theme::{ButtonColors, ButtonStyle, StrokeAlignment};
use rune::{Color, El, row, text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind { Default, Outlined }

impl ButtonKind {
    /// The style of this kind of button in `t`.
    pub fn style(self, t: &Theme) -> &ButtonStyle {
        match self { ButtonKind::Default => &t.button.default, ButtonKind::Outlined => &t.button.outlined }
    }
}

/// `ButtonColors.backgroundFor` and `contentFor`, through FocusableComponentState.chooseValue:
/// disabled > pressed > hovered > focused > normal.
fn background_and_content(c: &ButtonColors, s: Flags) -> (Option<Color>, Color) {
    if !s.enabled { (c.background_disabled, c.content_disabled) }
    else if s.pressed { (c.background_pressed, c.content_pressed) }
    else if s.hovered { (c.background_hovered, c.content_hovered) }
    else if s.focused { (c.background_focused, c.content_focused) }
    else { (c.background, c.content) }
}

/// `ButtonColors.borderFor`: disabled > focused > pressed > hovered > normal (differs on purpose).
fn border(c: &ButtonColors, s: Flags) -> Color {
    if !s.enabled { c.border_disabled } else if s.focused { c.border_focused } else if s.pressed { c.border_pressed }
    else if s.hovered { c.border_hovered } else { c.border }
}

/// A Jewel button, sized and coloured by `kind`'s style in `t`.
pub fn button<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str, kind: ButtonKind,
                        enabled: bool, on_click: fn(&mut S)) -> El {
    let st = s.ix().flags(key, enabled);
    let style = kind.style(t);
    let (m, c) = (&style.metrics, &style.colors);
    let (bg, content) = background_and_content(c, st);
    let mut b = row().key(key).role("button").label(label).focusable(enabled).disabled(!enabled)
        .min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(m.corner_size).border(m.border_width, border(c, st))
        .center().no_focus_ring()
        .child(text(label).font(t.body()).color(content).offset(0.0, BASELINE_SHIM));
    if st.focused && enabled {
        // Jewel: an outline of globalMetrics.outlineWidth on the shape grown by focusOutlineExpand,
        // aligned on that shape's edge by focusOutlineAlignment. Rune's offset is where the
        // stroke's inner edge sits, outside the button.
        let w = t.global_metrics.outline_width;
        let inside = match style.focus_outline_alignment {
            StrokeAlignment::Inside => w, StrokeAlignment::Center => w / 2.0, StrokeAlignment::Outside => 0.0,
        };
        b = b.outline(w, m.focus_outline_expand.unwrap_or(0.0) - inside, t.global_colors.outlines.focused);
    }
    if let Some(bg) = bg { b = b.fill(bg); }
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    b.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) }).on_key(move |s: &mut S, ev, tx| {
        // Compose activates the focused button on Enter; Rune sends Return to the window's
        // default button (AppKit), so the button claims it. Auto-repeat must not re-click.
        if !matches!(ev.key, rune::Key::Enter) { return false; }
        tx.instant();
        if !tx.key_repeat() { on_click(s); }
        true
    })
}
