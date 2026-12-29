//! Chip, ToggleableChip and RadioButtonChip (Jewel's `Chip.kt`, styled by `theme.chip`): a pill with a
//! label that shows its state through its fill, border and label colour. All three share `ChipImpl`
//! in Jewel; they differ in what an activation means and in the role accessibility tools see.
use super::UiKey;
use super::activation::on_activation_keys;
use super::content::{Content, Label};
use super::theme::CornerSize;
use super::{HasIx, Theme, interactive};
use rune::{Cx, El, row};

/// A Jewel chip (`Chip`): a button. `selected` only changes its look. `on_click` may capture, for
/// example the index of the row the chip is in; a `fn` works too.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, selected: bool, enabled: bool,
                      on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    chip_impl(s, cx, t, key, label.clone(), Kind::Button, selected, enabled, on_click, move |c| c.text(label))
}

/// [`chip`] with `content` in a slot, as Jewel's `Chip { content }` (#514): a function of the chip's
/// [`Content`], its content colour and text style for its state. `label` names it for accessibility.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn chip_with<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, selected: bool, enabled: bool,
                           on_click: impl Fn(&mut S) + Clone + 'static, content: impl FnOnce(&Content) -> El) -> El {
    chip_impl(s, cx, t, key, label.into(), Kind::Button, selected, enabled, on_click, content)
}

/// Jewel's `ToggleableChip`: on or off, as a checkbox is. `on_toggle` runs on each activation; the app
/// flips its value, as Jewel's `onClick(Boolean)` asks it to.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, checked: bool, enabled: bool,
                                 on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    chip_impl(s, cx, t, key, label.clone(), Kind::Toggleable, checked, enabled, on_toggle, move |c| c.text(label))
}

/// [`toggleable_chip`] with `content` in a slot, as [`chip_with`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_chip_with<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, checked: bool, enabled: bool,
                                      on_toggle: impl Fn(&mut S) + Clone + 'static, content: impl FnOnce(&Content) -> El) -> El {
    chip_impl(s, cx, t, key, label.into(), Kind::Toggleable, checked, enabled, on_toggle, content)
}

/// Jewel's `RadioButtonChip`: one option of a group, as a radio button is. `on_select` runs on each
/// activation, selected or not, as Jewel's `onClick` does.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio_button_chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, selected: bool, enabled: bool,
                                   on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    let label = label.into();
    chip_impl(s, cx, t, key, label.clone(), Kind::Radio, selected, enabled, on_select, move |c| c.text(label))
}

/// [`radio_button_chip`] with `content` in a slot, as [`chip_with`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio_button_chip_with<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>, selected: bool, enabled: bool,
                                        on_select: impl Fn(&mut S) + Clone + 'static, content: impl FnOnce(&Content) -> El) -> El {
    chip_impl(s, cx, t, key, label.into(), Kind::Radio, selected, enabled, on_select, content)
}

/// Jewel's roles: `clickable` with the button role, `toggleable` with the checkbox role and
/// `selectable` with the radio button role.
#[derive(Clone, Copy)]
enum Kind { Button, Toggleable, Radio }

/// The radius Rune draws a corner of `size` with, on a chip whose laid-out size is `laid_out`, as
/// Compose resolves a percentage corner against the shape's real size. Before the first layout the
/// chip's minimum size stands in; `Cx::layout_size` runs the view again once the size is known, in
/// the same commit. Rune clamps a radius to half the shorter side, as Compose does, so a 100% corner
/// is a pill.
fn radius(size: CornerSize, laid_out: Option<[f32; 2]>, min_w: f32, min_h: f32) -> f32 {
    let [w, h] = laid_out.unwrap_or([min_w, min_h]);
    size.resolve(w, h)
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn chip_impl<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, label: Label, kind: Kind, selected: bool, enabled: bool,
                       on_click: impl Fn(&mut S) + Clone + 'static, content: impl FnOnce(&Content) -> El) -> El {
    let key: UiKey = key.into();
    let st = s.ix().state(&key, enabled).with_selected(selected);
    let (m, c) = (&t.chip.metrics, &t.chip.colors);
    let b = row().key(key.as_str()).label(label).focusable(enabled).disabled(!enabled);
    let b = match kind {
        Kind::Button => b.role("button"),
        Kind::Toggleable => b.role("checkbox").checked(selected),
        Kind::Radio => b.role("radio").checked(selected),
    };
    let mut b = b.min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(radius(m.corner_size, cx.layout_size(&key), m.min_size.width, m.min_size.height)).center().no_focus_ring()
        .fill(c.background_for(st))
        .child(content(&Content { color: c.content_for(st), font: t.body(), state: st, theme: t }));
    // Jewel draws the border inside the shape, wider when selected, and only while the chip does not
    // have focus. With focus it draws its focus outline instead: the global outline width, outside
    // the shape, in the focused outline colour.
    if st.focused && st.enabled {
        b = b.outline(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused);
    } else {
        b = b.border(if selected { m.border_width_selected } else { m.border_width }, c.border_for(st));
    }
    let b = interactive::<S>(b, key.clone(), enabled);
    if !enabled { return b; }
    let press = on_click.clone();
    let b = b.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s) });
    // The keyboard, as Compose's `clickable`, `toggleable` and `selectable`: Space and Enter activate
    // the chip on release.
    on_activation_keys::<S>(b, key, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Env, col};

    struct S { ix: Ix, theme: Theme }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, cx: &mut Cx<S>) -> El { col().child(chip(s, cx, &s.theme, "c", "Chip", false, true, |_| {})) }

    #[derive(Default)]
    struct Rows { ix: Ix, on: [bool; 3] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const KEYS: [&str; 3] = ["row_0", "row_1", "row_2"];

    /// A chip's slot and a segmented control button's slot take their content colour, as Jewel's
    /// `LocalContentColor` gives it (#514): plain, selected and disabled chips, and the selected and
    /// the other segment. Each control keeps its label as its name.
    #[test]
    fn a_slot_takes_the_content_colour_of_its_state() {
        fn slots_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let slot = |key: &'static str| move |c: &Content| row().child(c.text("Slot").key(key));
            col().padding(8.0).gap(8.0)
                .child(chip_with(s, cx, &t, "plain", "Plain", false, true, |_: &mut Rows| {}, slot("plain_text")))
                .child(toggleable_chip_with(s, cx, &t, "on", "On", true, true, |_: &mut Rows| {}, slot("on_text")))
                .child(radio_button_chip_with(s, cx, &t, "off", "Off", false, false, |_: &mut Rows| {}, slot("off_text")))
                .child(crate::ruwel::segmented_control_with(s, &t, "seg", &[("seg_a", "A"), ("seg_b", "B")], 0, true, |_: &mut Rows, _| {},
                    |i, c| row().child(c.text("Seg").key(["seg_a_text", "seg_b_text"][i]))))
        }
        let t = Theme::light();
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), slots_view, (240.0, 220.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let color = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.text_color).expect(k);
        let state = |selected: bool, enabled: bool| crate::ruwel::ComponentState { selected, enabled, ..Default::default() };
        assert_eq!(color("plain_text"), t.chip.colors.content_for(state(false, true)));
        assert_eq!(color("on_text"), t.chip.colors.content_for(state(true, true)));
        assert_eq!(color("off_text"), t.chip.colors.content_for(state(false, false)));
        let sc = &t.segmented_control_button.colors;
        assert_eq!(color("seg_a_text"), sc.content_for(state(true, true)));
        assert_eq!(color("seg_b_text"), sc.content_for(state(false, true)));
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        assert_eq!((name("plain").as_str(), name("on").as_str()), ("Plain", "On"));
    }

    /// Labels built at run time, from the app's data, name and show chips and segmented control
    /// buttons (#523): a chip of each kind with a `format!` label, and segments from `String`s.
    #[test]
    fn chips_and_segments_take_labels_built_at_run_time() {
        fn labels_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let n = s.on.len();
            let segments: Vec<(&'static str, String)> = vec![("seg_a", format!("{n} rows")), ("seg_b", "None".to_string())];
            col().padding(8.0).gap(8.0)
                .child(chip(s, cx, &t, "plain", format!("Plain {n}"), false, true, |_: &mut Rows| {}))
                .child(toggleable_chip(s, cx, &t, "on", format!("On {n}"), true, true, |_: &mut Rows| {}))
                .child(radio_button_chip(s, cx, &t, "off", format!("Off {n}"), false, true, |_: &mut Rows| {}))
                .child(crate::ruwel::segmented_control(s, &t, "seg", &segments, 0, true, |_: &mut Rows, _| {}))
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), labels_view, (320.0, 220.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        assert_eq!((name("plain").as_str(), name("on").as_str(), name("off").as_str()), ("Plain 3", "On 3", "Off 3"));
        for shown in ["Plain 3", "On 3", "Off 3", "3 rows", "None"] {
            assert!(els.iter().any(|e| e.text.as_deref() == Some(shown)), "{shown} is shown");
        }
        let radios: Vec<_> = els.iter().filter(|e| e.role == "radio" && e.label.as_deref() == Some("3 rows")).collect();
        assert!(!radios.is_empty(), "the first segment is named by its run-time label");
    }

    /// Each chip's callback captures its row's index, as a list built from app data needs (#442):
    /// a press and Space each toggle their own row only.
    #[test]
    fn a_chip_callback_captures_its_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (i, key) in KEYS.iter().enumerate() {
                c = c.child(toggleable_chip(s, cx, &t, *key, "Row", s.on[i], true, move |s: &mut Rows| s.on[i] = !s.on[i]));
            }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (200.0, 200.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("row_1").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        assert_eq!(rt.state.on, [false, true, false]);
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
        rt.frame(0.3);
        rt.key(rune::KeyEvent { key: rune::Key::Text(" ".into()), mods: rune::Mods::default() });
        rt.key_up(rune::KeyEvent { key: rune::Key::Text(" ".into()), mods: rune::Mods::default() });
        rt.frame(0.4);
        assert_eq!(rt.state.on, [false, true, true], "Space toggles the focused chip, the next row");
    }

    /// A percentage corner is taken of the chip's laid-out size, as Compose does: with 12 pt of
    /// padding above and below its label, a chip whose minimum is 72 x 28 is 39.5 pt tall, so a 25%
    /// corner is 9.875 pt, not 7 (25% of the minimum height).
    #[test]
    fn a_percent_corner_follows_the_laid_out_size() {
        let mut theme = Theme::light();
        theme.chip.metrics.corner_size = CornerSize::Percent(25.0);
        theme.chip.metrics.padding.top = 12.0;
        theme.chip.metrics.padding.bottom = 12.0;
        let mut rt = crate::ruwel::fonts::runtime(S { ix: Ix::default(), theme }, view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("c")).unwrap();
        assert_eq!((e.rect[3], e.radius), (39.5, 39.5 * 0.25), "{:?}", e.rect);
    }
}
