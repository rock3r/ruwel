//! DefaultButton, OutlinedButton, DefaultSlimButton and OutlinedSlimButton (Jewel's `Button.kt`,
//! styled by `theme.button`). The slim buttons are the same button with smaller metrics.
//!
//! Each function has a `_with` variant whose content is a slot (#440), as Jewel's
//! `DefaultButton(onClick) { content }`: a function of the button's [`Content`], its content colour
//! and text style for its state, that returns the content, such as a spinner beside a label. The
//! `label` then names the button for accessibility only. The text functions show the label in a
//! slot, so there is one implementation.
use super::content::{Content, Label};
use super::{HasIx, Theme, UiKey, interactive};
use super::activation::on_activation_keys_tx;
use super::theme::{ButtonStyle, StrokeAlignment};
use rune::{El, row};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    /// `DefaultButton`.
    Default,
    /// `OutlinedButton`.
    Outlined,
    /// `DefaultSlimButton`: `Default` with the slim metrics.
    SlimDefault,
    /// `OutlinedSlimButton`: `Outlined` with the slim metrics.
    SlimOutlined,
}

impl ButtonKind {
    /// The style of this kind of button in `t`.
    pub fn style(self, t: &Theme) -> &ButtonStyle {
        match self {
            ButtonKind::Default => &t.button.default,
            ButtonKind::Outlined => &t.button.outlined,
            ButtonKind::SlimDefault => &t.button.slim_default,
            ButtonKind::SlimOutlined => &t.button.slim_outlined,
        }
    }
}

/// A Jewel button, sized and coloured by `kind`'s style in `t`.
#[track_caller]
pub fn button<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, kind: ButtonKind,
                        enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    button_with(s, t, key, label.clone(), kind, enabled, on_click, move |c| c.text(label))
}

/// [`button`] with `content` in a slot: a function of the button's [`Content`] for its state.
/// `label` names the button for accessibility.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn button_with<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, kind: ButtonKind,
                             enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static, content: impl FnOnce(&Content) -> El) -> El {
    button_tx_with(s, t, key, label, kind, enabled, move |s: &mut S, _: &mut rune::Tx| on_click(s), content)
}

/// [`button`], whose `on_click` also gets the transaction: for a click that must ask for more,
/// such as a poll (`Tx::wake_after`).
#[track_caller]
pub fn button_tx<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, kind: ButtonKind,
                           enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    let label = label.into();
    button_tx_with(s, t, key, label.clone(), kind, enabled, on_click, move |c| c.text(label))
}

/// [`button_tx`] with `content` in a slot, as [`button_with`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn button_tx_with<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, kind: ButtonKind,
                                enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static,
                                content: impl FnOnce(&Content) -> El) -> El {
    let comp = match kind {
        ButtonKind::Default => "DefaultButton",
        ButtonKind::Outlined => "OutlinedButton",
        ButtonKind::SlimDefault => "DefaultSlimButton",
        ButtonKind::SlimOutlined => "OutlinedSlimButton",
    };
    styled_button_named(comp, s, t, key, label, kind.style(t), enabled, on_click, content)
}

/// A Jewel button with a style of its own, as a `DefaultButton` given `style`: the Got It tooltip's
/// button takes `t.got_it_button`. The theme gives the font and the focus outline. `on_click` gets
/// the transaction, and may capture what it needs.
#[track_caller]
pub fn styled_button<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, style: &ButtonStyle,
                               enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    let label = label.into();
    styled_button_named("StyledButton", s, t, key, label.clone(), style, enabled, on_click, move |c| c.text(label))
}

/// [`styled_button`] with `content` in a slot, as [`button_with`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn styled_button_with<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, style: &ButtonStyle,
                                    enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static,
                                    content: impl FnOnce(&Content) -> El) -> El {
    styled_button_named("StyledButton", s, t, key, label, style, enabled, on_click, content)
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn styled_button_named<S: HasIx>(comp: &'static str, s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, style: &ButtonStyle,
                                 enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static,
                                 content_slot: impl FnOnce(&Content) -> El) -> El {
    let caller = std::panic::Location::caller();
    let (key, label): (UiKey, Label) = (key.into(), label.into());
    let st = s.ix().state(&key, enabled);
    let (m, c) = (&style.metrics, &style.colors);
    let (bg, content, border_col) = (c.background_for(st), c.content_for(st), c.border_for(st));
    super::inspector::record_component(&key, comp, caller, Some(st), || vec![
        ("label", label.to_string()),
        ("background", bg.map_or_else(|| "None".into(), super::inspector::format_color)),
        ("border", format!("{} ({:.1} pt)", super::inspector::format_color(border_col), m.border_width)),
        ("content", super::inspector::format_color(content)),
        ("min_size", format!("{:.0}×{:.0} pt", m.min_size.width, m.min_size.height)),
    ]);
    let mut b = row().key(key.as_str()).role("button").label(label).focusable(enabled).disabled(!enabled)
        .min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(m.corner_size).border(m.border_width, border_col)
        .center().no_focus_ring()
        .child(content_slot(&Content { color: content, font: t.body(), state: st, theme: t }));
    if st.focused && st.enabled {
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
    let b = interactive::<S>(b, key.clone(), enabled);
    if !enabled { return b; }
    let press = on_click.clone();
    let b = b.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s, tx) });
    // The keyboard, as Compose's `clickable`: Space and Enter activate the button on release.
    on_activation_keys_tx::<S>(b, key, on_click)
}

#[cfg(test)]
mod tests {

    /// A slot's content takes the button's content colour for each state, as Jewel's
    /// `LocalContentColor` gives it (#440): at rest, hovered, pressed, focused and disabled, for a
    /// default and an outlined button. Its label names the button.
    #[test]
    fn a_slot_takes_the_content_colour_of_each_state() {
        #[derive(Default)]
        struct St { ix: crate::ruwel::Ix }
        impl HasIx for St {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn view(s: &St, _: &mut rune::Cx<St>) -> El {
            let t = Theme::light();
            let slot = |key: &'static str| move |c: &Content| row().gap(4.0).child(c.text("Go").key(key));
            rune::col().padding(8.0).gap(8.0)
                .child(button_with(s, &t, "def", "Install", ButtonKind::Default, true, |_: &mut St| {}, slot("def_text")))
                .child(button_with(s, &t, "out", "Install", ButtonKind::Outlined, true, |_: &mut St| {}, slot("out_text")))
                .child(button_with(s, &t, "off", "Install", ButtonKind::Outlined, false, |_: &mut St| {}, slot("off_text")))
        }
        let t = Theme::light();
        let color = |rt: &rune::Runtime<St>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.text_color).expect(k);
        let mut rt = crate::ruwel::fonts::runtime(St { ix: crate::ruwel::Ix::tracking_activation() }, view, (200.0, 160.0), rune::Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let name = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("def")).and_then(|e| e.label.clone());
        assert_eq!(name.as_deref(), Some("Install"));
        for (key, kind) in [("def", ButtonKind::Default), ("out", ButtonKind::Outlined)] {
            let c = &kind.style(&t).colors;
            let text_key = format!("{key}_text");
            assert_eq!(color(&rt, &text_key), c.content, "{key} at rest");
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y); for _ in 0..3 { rt.frame(1.0 / 60.0); }
            assert_eq!(color(&rt, &text_key), c.content_hovered, "{key} hovered");
            rt.pointer_down(x, y); for _ in 0..3 { rt.frame(1.0 / 60.0); }
            assert_eq!(color(&rt, &text_key), c.content_pressed, "{key} pressed");
            rt.pointer_up(x, y); rt.pointer_move(190.0, 150.0); for _ in 0..3 { rt.frame(1.0 / 60.0); }
            assert_eq!(color(&rt, &text_key), c.content_focused, "{key} focused after its click");
        }
        assert_eq!(color(&rt, "off_text"), t.button.outlined.colors.content_disabled, "disabled");
    }

    /// Buttons built from rows, each clicking through a closure that captures the row's index
    /// (#442): a click runs its own row's action only.
    #[test]
    fn on_click_captures_its_row() {
        struct Rows { ix: crate::ruwel::Ix, clicks: [u32; 2] }
        impl HasIx for Rows {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn rows_view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = Theme::light();
            let mut root = rune::col().padding(8.0).gap(8.0);
            for (r, key) in ["go_0", "go_1"].into_iter().enumerate() {
                root = root.child(button(s, &t, key, "Go", ButtonKind::Outlined, true, move |s: &mut Rows| s.clicks[r] += 1));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows { ix: Default::default(), clicks: [0; 2] }, rows_view, (200.0, 120.0), rune::Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("go_1").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.2); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.3 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.clicks, [0, 1]);
    }
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Runtime, col};

    /// Two buttons that count their clicks.
    #[derive(Default)]
    struct Two { ix: Ix, a: u32, b: u32 }
    impl HasIx for Two {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn two(s: &Two, _: &mut Cx<Two>) -> El {
        let t = Theme::light();
        col().child(button(s, &t, "a", "A", ButtonKind::Default, true, |s| s.a += 1))
            .child(button(s, &t, "b", "B", ButtonKind::Outlined, true, |s| s.b += 1))
    }
    fn key(name: &str) -> rune::KeyEvent {
        let key = match name { "Tab" => rune::Key::Tab, "Enter" => rune::Key::Enter, _ => rune::Key::Text(" ".into()) };
        rune::KeyEvent { key, mods: rune::Mods::default() }
    }

    /// As Jewel's buttons: Space or Enter going down shows the press, repeats do nothing, the
    /// release clicks once, and a press whose focus moves on ends without a click.
    #[test]
    fn space_and_enter_press_on_the_way_down_and_click_once_on_release() {
        let mut rt = crate::ruwel::fonts::runtime(Two::default(), two, (240.0, 112.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let step = |rt: &mut Runtime<Two>, f: &dyn Fn(&mut Runtime<Two>)| { f(rt); rt.frame(1.0 / 60.0); };
        step(&mut rt, &|rt| rt.key(key("Tab")));
        for name in ["Space", "Enter"] {
            let before = rt.state.a;
            step(&mut rt, &|rt| rt.key(key(name)));
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before, Some("a")), "{name} down presses and does not click");
            for _ in 0..3 { step(&mut rt, &|rt| rt.repeat_key(key(name))); }
            assert_eq!(rt.state.a, before, "{name} repeats do nothing");
            step(&mut rt, &|rt| { rt.key_up(key(name)); });
            assert_eq!((rt.state.a, rt.state.ix.pressed.as_deref()), (before + 1, None), "{name} release clicks once");
        }
        let (a, b) = (rt.state.a, rt.state.b);
        step(&mut rt, &|rt| rt.key(key("Space")));
        step(&mut rt, &|rt| rt.key(key("Tab")));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ix.pressed.as_deref(), None, "moving focus on ends the press");
        step(&mut rt, &|rt| { rt.key_up(key("Space")); });
        assert_eq!((rt.state.a, rt.state.b, rt.state.ix.pressed.as_deref()), (a, b, None), "the release ends the press without a click");
    }

    /// A button given a style of its own is drawn with it, not with the theme's button styles: here
    /// the default button's with a green fill and red text.
    #[test]
    fn a_styled_button_takes_its_style() {
        #[derive(Default)]
        struct One { ix: Ix }
        impl HasIx for One {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn style() -> ButtonStyle {
            let (green, red) = (rune::Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 }, rune::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 });
            let mut st = Theme::light().button.default.clone();
            st.colors.background = Some(green);
            st.colors.content = red;
            st
        }
        fn view(s: &One, _: &mut Cx<One>) -> El {
            let t = Theme::light();
            col().child(styled_button(s, &t, "styled", "Styled", &style(), true, |_: &mut One, _: &mut rune::Tx| {}))
        }
        let mut rt = crate::ruwel::fonts::runtime(One::default(), view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let b = els.iter().find(|e| e.key.as_deref() == Some("styled")).unwrap();
        assert_eq!(b.fill, style().colors.background.unwrap());
        let label = els.iter().find(|e| e.text.as_deref() == Some("Styled")).unwrap();
        assert_eq!(label.text_color, Some(style().colors.content));
    }
}
