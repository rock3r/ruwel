//! Chip, ToggleableChip and RadioButtonChip (Jewel's `Chip.kt`, styled by `theme.chip`): a pill with a
//! label that shows its state through its fill, border and label colour. All three share `ChipImpl`
//! in Jewel; they differ in what an activation means and in the role accessibility tools see.
use super::activation::on_activation_keys;
use super::theme::CornerSize;
use super::{HasIx, Theme, interactive};
use rune::{Cx, El, row, text};

/// A Jewel chip (`Chip`): a button. `selected` only changes its look. `on_click` may capture, for
/// example the index of the row the chip is in; a `fn` works too.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: &'static str, label: &'static str, selected: bool, enabled: bool,
                      on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    chip_impl(s, cx, t, key, label, Kind::Button, selected, enabled, on_click)
}

/// Jewel's `ToggleableChip`: on or off, as a checkbox is. `on_toggle` runs on each activation; the app
/// flips its value, as Jewel's `onClick(Boolean)` asks it to.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: &'static str, label: &'static str, checked: bool, enabled: bool,
                                 on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    chip_impl(s, cx, t, key, label, Kind::Toggleable, checked, enabled, on_toggle)
}

/// Jewel's `RadioButtonChip`: one option of a group, as a radio button is. `on_select` runs on each
/// activation, selected or not, as Jewel's `onClick` does.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn radio_button_chip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: &'static str, label: &'static str, selected: bool, enabled: bool,
                                   on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    chip_impl(s, cx, t, key, label, Kind::Radio, selected, enabled, on_select)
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
fn chip_impl<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, key: &'static str, label: &'static str, kind: Kind, selected: bool, enabled: bool,
                       on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let st = s.ix().state(key, enabled).with_selected(selected);
    let (m, c) = (&t.chip.metrics, &t.chip.colors);
    let b = row().key(key).label(label).focusable(enabled).disabled(!enabled);
    let b = match kind {
        Kind::Button => b.role("button"),
        Kind::Toggleable => b.role("checkbox").checked(selected),
        Kind::Radio => b.role("radio").checked(selected),
    };
    let mut b = b.min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(radius(m.corner_size, cx.layout_size(key), m.min_size.width, m.min_size.height)).center().no_focus_ring()
        .fill(c.background_for(st))
        .child(text(label).font(t.body()).rounded_lines().trim_lines().color(c.content_for(st)));
    // Jewel draws the border inside the shape, wider when selected, and only while the chip does not
    // have focus. With focus it draws its focus outline instead: the global outline width, outside
    // the shape, in the focused outline colour.
    if st.focused && enabled {
        b = b.outline(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused);
    } else {
        b = b.border(if selected { m.border_width_selected } else { m.border_width }, c.border_for(st));
    }
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    let press = on_click.clone();
    let b = b.on_press_tx(move |s: &mut S, tx| { tx.instant(); press(s) });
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

    /// Each chip's callback captures its row's index, as a list built from app data needs (#442):
    /// a press and Space each toggle their own row only.
    #[test]
    fn a_chip_callback_captures_its_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (i, key) in KEYS.iter().enumerate() {
                c = c.child(toggleable_chip(s, cx, &t, key, "Row", s.on[i], true, move |s: &mut Rows| s.on[i] = !s.on[i]));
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
