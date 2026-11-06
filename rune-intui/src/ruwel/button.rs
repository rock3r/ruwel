//! DefaultButton and OutlinedButton (Jewel's IntUiButtonStyling.kt).
use super::{BASELINE_SHIM, BODY, Flags, HasIx, Theme, interactive};
use rune::{Color, El, row, text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind { Default, Outlined }

struct Colors {
    // Order: normal, disabled, focused, pressed, hovered.
    bg: [Option<Color>; 5], content: [Color; 5], border: [Color; 5],
    /// Jewel's focusOutlineExpand: 1.5 dp for Default, Unspecified (0) for Outlined.
    expand: f32,
}
const N: usize = 0; const D: usize = 1; const F: usize = 2; const P: usize = 3; const HV: usize = 4;
/// FocusableComponentState.chooseValue: disabled > pressed > hovered > focused > normal.
fn choose(s: Flags) -> usize { if !s.enabled { D } else if s.pressed { P } else if s.hovered { HV } else if s.focused { F } else { N } }
/// ButtonColors.borderFor: disabled > focused > pressed > hovered > normal (differs on purpose).
fn choose_border(s: Flags) -> usize { if !s.enabled { D } else if s.focused { F } else if s.pressed { P } else if s.hovered { HV } else { N } }

fn colors(t: Theme, kind: ButtonKind) -> Colors {
    let (g, b) = (|i| t.gray(i), |i| t.blue(i));
    match (kind, t.dark) {
        (ButtonKind::Default, false) => Colors {
            bg: [Some(b(4)), None, Some(b(4)), Some(b(2)), Some(b(3))],
            content: [g(14), g(8), g(14), g(14), g(14)],
            border: [b(4), g(11), g(14), g(14), b(4)], expand: 1.5 },
        (ButtonKind::Default, true) => Colors {
            bg: [Some(b(6)), None, Some(b(6)), Some(b(4)), Some(b(5))],
            content: [g(14), g(6), g(14), g(14), g(14)],
            border: [b(6), g(4), g(1), g(1), b(6)], expand: 1.5 },
        (ButtonKind::Outlined, false) => Colors {
            bg: [Some(g(14)), None, Some(g(14)), Some(g(13)), Some(g(14))],
            content: [g(1), g(8), g(1), g(1), g(1)],
            border: [g(9), g(11), b(4), g(7), g(8)], expand: 0.0 },
        (ButtonKind::Outlined, true) => Colors {
            bg: [None, None, None, Some(g(2)), None],
            content: [g(12), g(6), g(12), g(12), g(12)],
            border: [g(5), g(4), g(2), g(7), g(7)], expand: 0.0 },
    }
}

/// A Jewel button: 72x28 dp minimum, 12x6 dp padding, 4 dp corners, 1 dp border, Inter 13.
pub fn button<S: HasIx>(s: &S, t: Theme, key: &'static str, label: &'static str, kind: ButtonKind,
                        enabled: bool, on_click: fn(&mut S)) -> El {
    let st = s.ix().flags(key, enabled);
    let cs = colors(t, kind);
    let (i, bi) = (choose(st), choose_border(st));
    let mut b = row().key(key).role("button").label(label).focusable(enabled).disabled(!enabled)
        .min_w(72.0).min_h(28.0).px(12.0).py(6.0).radius(4.0).border(1.0, cs.border[bi])
        .center().no_focus_ring()
        .child(text(label).font(BODY).color(cs.content[i]).offset(0.0, BASELINE_SHIM));
    if st.focused && enabled {
        // Jewel: 2 dp stroke, Stroke.Alignment.Center, on the shape grown by `expand`.
        b = b.outline(2.0, cs.expand - 1.0, t.focus());
    }
    if let Some(bg) = cs.bg[i] { b = b.fill(bg); }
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
