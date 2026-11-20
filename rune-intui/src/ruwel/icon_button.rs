//! IconButton, SelectableIconButton and ToggleableIconButton (Jewel's `IconButton.kt`, styled by
//! `theme.icon_button`), and the icon action buttons built on them (`IconActionButton.kt`,
//! `SelectableIconActionButton.kt`, `ToggleableIconActionButton.kt`, the overloads without a
//! tooltip): an icon with no label and no tooltip, which shows its state through its fill and border. It has no focus outline: the focused fill and border show focus. A disabled icon
//! button draws its icon with Jewel's disabled appearance, the theme's gray filter.
use super::activation::on_activation_keys;
use super::icons::{IconHints, IconKey};
use super::{HasIx, Icons, Theme, interactive};
use rune::{El, row};

/// The size Jewel's `Icon` draws an icon at when nothing sets one.
const ICON_SIZE: f32 = 16.0;

/// A Jewel icon button showing `icon`, as `IconButton(onClick) { Icon(icon, label) }` draws it.
/// `label` names it for accessibility tools, as the icon's content description does in Jewel.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                             icon: IconKey, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Plain, enabled, on_click)
}

/// Jewel's `SelectableIconButton`: an icon button that is one option of a group, as a radio button
/// is. Selected, it draws the selected fill and border; in an app that tracks window activation
/// (`Ix::tracking_activation`), while its window is active, it draws the selected-and-activated
/// ones. `on_select` runs on each activation, selected or not, as Jewel's `onClick` does.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn selectable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                        icon: IconKey, selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Selectable(selected), enabled, on_select)
}

/// Jewel's `ToggleableIconButton`: an icon button that is on or off, as a checkbox is. On, it draws
/// the colours a selected `SelectableIconButton` draws. `on_toggle` runs on each activation; the app
/// flips its value, as Jewel's `onValueChange` asks it to.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                        icon: IconKey, on: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Toggleable(on), enabled, on_toggle)
}

/// Where the tooltip of an icon action button goes: Jewel's `IconActionButton`,
/// `SelectableIconActionButton` and `ToggleableIconActionButton` with a `tooltip` default their
/// `tooltipPlacement` to `FixedCursorPoint(offset = DpOffset(0.dp, 16.dp))`, 16 pt below the pointer,
/// aligned bottom-end and kept 4 pt inside the window, not the tooltip style's placement
/// (vendor/jewel/src/org/jetbrains/jewel/ui/component/IconActionButton.kt:92, 173, 343,
/// SelectableIconActionButton.kt:78, 160, ToggleableIconActionButton.kt:83, 170). Wrap the
/// button in [`super::tooltip_area`] and draw its [`super::tooltip_popup`] with this placement.
pub fn icon_action_tooltip_placement() -> super::theme::FixedCursorPoint {
    use super::theme::{BiasAlignment, FixedCursorPoint, Offset};
    FixedCursorPoint { offset: Offset::new(0.0, 16.0), alignment: BiasAlignment { horizontal_bias: 1.0, vertical_bias: 1.0 }, window_margin: 4.0 }
}

/// Jewel's `IconActionButton` without a tooltip: `IconButton { Icon(key, contentDescription) }`,
/// so it draws exactly what [`icon_button`] draws. Jewel's tooltip overloads need popups (#8).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                    icon: IconKey, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Plain, enabled, on_click)
}

/// Jewel's `SelectableIconActionButton` without a tooltip: [`selectable_icon_button`] whose icon,
/// selected in an active app that tracks activation, is stroked in the selected-and-activated
/// foreground (white on the blue fill), as Jewel adds `Stroke(selectableForegroundFor(state))`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn selectable_icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                               icon: IconKey, selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::SelectableAction(selected), enabled, on_select)
}

/// Jewel's `ToggleableIconActionButton` without a tooltip: [`toggleable_icon_button`] whose icon,
/// on in an active app that tracks activation, is stroked in the selected-and-activated foreground.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                               icon: IconKey, on: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::ToggleableAction(on), enabled, on_toggle)
}

/// Which of Jewel's icon buttons to draw. The action kinds stroke their icon in the foreground
/// colour, which is unspecified, so no stroke, unless the button is selected and active.
#[derive(Clone, Copy)]
enum Kind { Plain, Selectable(bool), Toggleable(bool), SelectableAction(bool), ToggleableAction(bool) }

impl Kind {
    /// The selected (or on) state, for the kinds that have one.
    fn selected(self) -> Option<bool> {
        match self {
            Kind::Plain => None,
            Kind::Selectable(on) | Kind::Toggleable(on) | Kind::SelectableAction(on) | Kind::ToggleableAction(on) => Some(on),
        }
    }
    fn strokes(self) -> bool { matches!(self, Kind::SelectableAction(_) | Kind::ToggleableAction(_)) }
}

/// `#RRGGBBAA` as straight-alpha RGBA bytes.
pub(crate) fn rgba(c: rune::Color) -> [u8; 4] {
    let h = c.hex();
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    [b(1), b(3), b(5), b(7)]
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn icon_button_impl<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                              icon: IconKey, kind: Kind, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let st = s.ix().state(key, enabled);
    let (m, c) = (&t.icon_button.metrics, &t.icon_button.colors);
    let (background, border, stroke) = match kind.selected() {
        None => (c.background_for(st), c.border_for(st), None),
        Some(on) => {
            let st = st.with_selected(on);
            let stroke = if kind.strokes() { c.selectable_foreground_for(st) } else { None };
            (c.selectable_background_for(st), c.selectable_border_for(st), stroke)
        }
    };
    let hints = IconHints::int_ui(t.is_dark);
    let glyph = if enabled {
        match stroke {
            Some(color) => icons.icon_themed_stroked(icon.new_ui_path(), &hints, ICON_SIZE, scale, rgba(color)),
            None => icons.icon_themed(icon.new_ui_path(), &hints, ICON_SIZE, scale),
        }
    } else {
        let d = &t.disabled_appearance_values;
        icons.icon_disabled(icon.new_ui_path(), &hints, ICON_SIZE, scale, [d.brightness, d.contrast, d.alpha])
    };
    // An image inside the button, as Jewel's `Icon` is: the parity run judges its pixels as an image.
    let glyph = glyph.role("image");
    // Jewel's roles: `clickable` with the button role, `selectable` with the radio button role and
    // `toggleable` with the checkbox role.
    let b = row().key(key).label(label).focusable(enabled).disabled(!enabled);
    let mut b = match kind {
        Kind::Plain => b.role("button"),
        Kind::Selectable(on) | Kind::SelectableAction(on) => b.role("radio").checked(on),
        Kind::Toggleable(on) | Kind::ToggleableAction(on) => b.role("checkbox").checked(on),
    }
        .min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(m.corner_size).center().no_focus_ring()
        .child(glyph);
    if let Some(bg) = background { b = b.fill(bg); }
    if let Some(border) = border { b = b.border(m.border_width, border); }
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    let press = on_click.clone();
    let b = b.on_press_tx(move |s: &mut S, tx| { tx.instant(); press(s) });
    // The keyboard, as Compose's `clickable`, `selectable` and `toggleable`: Space and Enter activate
    // the icon button on release.
    on_activation_keys::<S>(b, key, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use crate::ruwel::icons::AllIconsKeys;
    use rune::{Cx, Env};
    use std::sync::Arc;

    /// A selected icon action button, a selected plain selectable icon button, an unselected icon
    /// action button and a toggleable icon action button that is on.
    struct S { ix: Ix, icons: Icons }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let t = Theme::light();
        let i = &s.icons;
        row().child(selectable_icon_action_button(s, &t, i, 2.0, "action", "List", AllIconsKeys::Actions::ListFiles, true, true, |_| {}))
            .child(selectable_icon_button(s, &t, i, 2.0, "plain", "Tree", AllIconsKeys::Actions::ShowAsTree, true, true, |_| {}))
            .child(selectable_icon_action_button(s, &t, i, 2.0, "off", "Settings", AllIconsKeys::General::Settings, false, true, |_| {}))
            .child(toggleable_icon_action_button(s, &t, i, 2.0, "on", "Run", AllIconsKeys::Actions::Execute, true, true, |_| {}))
    }
    fn stroked(ix: Ix) -> Vec<(String, [u8; 4])> {
        let mut rt = crate::ruwel::fonts::runtime(S { ix, icons: Icons::new(Arc::new(|| {})).blocking() }, view, (240.0, 48.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut v = rt.state.icons.stroked();
        v.sort();
        v
    }

    /// As Jewel's `Stroke(selectableForegroundFor(state))`: in an active app that tracks activation,
    /// a selected icon action button, and a toggleable one that is on, stroke their icon in the
    /// selected-and-activated foreground (white). A plain selectable icon button does not, nor does
    /// an unselected one.
    #[test]
    fn a_selected_icon_action_button_strokes_its_icon_in_white_when_active() {
        let white = [0xFF, 0xFF, 0xFF, 0xFF];
        assert_eq!(stroked(Ix::tracking_activation()),
            vec![("expui/general/listFiles.svg".to_string(), white), ("expui/run/run.svg".to_string(), white)]);
    }

    /// Without activation tracking the foreground is unspecified and Jewel's stroke hint is
    /// `PainterHint.None`: nothing is stroked, so the icon action buttons draw as the icon buttons do.
    #[test]
    fn without_activation_tracking_nothing_is_stroked() {
        assert_eq!(stroked(Ix::default()), vec![]);
    }

    struct Rows { ix: Ix, icons: Icons, clicks: [u32; 2], on: [bool; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// Icon buttons built from rows, each callback capturing its row's index (#442): a press, and
    /// Space on the focused button, act on its own row only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let i = &s.icons;
            let mut c = rune::col().padding(8.0).gap(8.0);
            for (row_ix, (plain, toggle)) in [("ib_0", "tb_0"), ("ib_1", "tb_1")].into_iter().enumerate() {
                c = c.child(row().gap(8.0)
                    .child(icon_button(s, &t, i, 2.0, plain, "Run", AllIconsKeys::Actions::Execute, true, move |s: &mut Rows| s.clicks[row_ix] += 1))
                    .child(toggleable_icon_button(s, &t, i, 2.0, toggle, "Tree", AllIconsKeys::Actions::ShowAsTree, s.on[row_ix], true,
                        move |s: &mut Rows| s.on[row_ix] = !s.on[row_ix])));
            }
            c
        }
        let s = Rows { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: [0; 2], on: [false; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (200.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("ib_1").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        assert_eq!(rt.state.clicks, [0, 1]);
        let (x, y) = rt.find("tb_0").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.3);
        rt.pointer_up(x, y);
        rt.frame(0.4);
        assert_eq!(rt.state.on, [true, false]);
    }
}
