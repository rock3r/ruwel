//! IconButton, SelectableIconButton and ToggleableIconButton (Jewel's `IconButton.kt`, styled by
//! `theme.icon_button`): an icon with no label and no tooltip, which shows its state through its
//! fill and border. It has no focus outline: the focused fill and border show focus. A disabled icon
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
                             icon: IconKey, enabled: bool, on_click: fn(&mut S)) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Plain, enabled, on_click)
}

/// Jewel's `SelectableIconButton`: an icon button that is one option of a group, as a radio button
/// is. Selected, it draws the selected fill and border; in an app that tracks window activation
/// (`Ix::tracking_activation`), while its window is active, it draws the selected-and-activated
/// ones. `on_select` runs on each activation, selected or not, as Jewel's `onClick` does.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn selectable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                        icon: IconKey, selected: bool, enabled: bool, on_select: fn(&mut S)) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Selectable(selected), enabled, on_select)
}

/// Jewel's `ToggleableIconButton`: an icon button that is on or off, as a checkbox is. On, it draws
/// the colours a selected `SelectableIconButton` draws. `on_toggle` runs on each activation; the app
/// flips its value, as Jewel's `onValueChange` asks it to.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                                        icon: IconKey, on: bool, enabled: bool, on_toggle: fn(&mut S)) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Toggleable(on), enabled, on_toggle)
}

/// Which of Jewel's icon buttons to draw.
#[derive(Clone, Copy)]
enum Kind { Plain, Selectable(bool), Toggleable(bool) }

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn icon_button_impl<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str,
                              icon: IconKey, kind: Kind, enabled: bool, on_click: fn(&mut S)) -> El {
    let st = s.ix().state(key, enabled);
    let (m, c) = (&t.icon_button.metrics, &t.icon_button.colors);
    let (background, border) = match kind {
        Kind::Plain => (c.background_for(st), c.border_for(st)),
        Kind::Selectable(on) | Kind::Toggleable(on) => {
            let st = st.with_selected(on);
            (c.selectable_background_for(st), c.selectable_border_for(st))
        }
    };
    let hints = IconHints::int_ui(t.is_dark);
    let glyph = if enabled {
        icons.icon_themed(icon.new_ui_path(), &hints, ICON_SIZE, scale)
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
        Kind::Selectable(on) => b.role("radio").checked(on),
        Kind::Toggleable(on) => b.role("checkbox").checked(on),
    }
        .min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(m.corner_size).center().no_focus_ring()
        .child(glyph);
    if let Some(bg) = background { b = b.fill(bg); }
    if let Some(border) = border { b = b.border(m.border_width, border); }
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    let b = b.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) });
    // The keyboard, as Compose's `clickable`, `selectable` and `toggleable`: Space and Enter activate
    // the icon button on release.
    on_activation_keys::<S>(b, key, on_click)
}
