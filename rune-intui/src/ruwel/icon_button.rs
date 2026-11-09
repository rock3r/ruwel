//! IconButton (Jewel's `IconButton.kt`, styled by `theme.icon_button`): an icon with no label and no
//! tooltip, which shows its state through its fill and border. It has no focus outline: the focused
//! fill and border show focus. A disabled icon button draws its icon with Jewel's disabled
//! appearance, the theme's gray filter.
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
    let st = s.ix().state(key, enabled);
    let (m, c) = (&t.icon_button.metrics, &t.icon_button.colors);
    let hints = IconHints::int_ui(t.is_dark);
    let glyph = if enabled {
        icons.icon_themed(icon.new_ui_path(), &hints, ICON_SIZE, scale)
    } else {
        let d = &t.disabled_appearance_values;
        icons.icon_disabled(icon.new_ui_path(), &hints, ICON_SIZE, scale, [d.brightness, d.contrast, d.alpha])
    };
    // An image inside the button, as Jewel's `Icon` is: the parity run judges its pixels as an image.
    let glyph = glyph.role("image");
    let mut b = row().key(key).role("button").label(label).focusable(enabled).disabled(!enabled)
        .min_w(m.min_size.width).min_h(m.min_size.height)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
        .radius(m.corner_size).center().no_focus_ring()
        .child(glyph);
    if let Some(bg) = c.background_for(st) { b = b.fill(bg); }
    if let Some(border) = c.border_for(st) { b = b.border(m.border_width, border); }
    let b = interactive::<S>(b, key, enabled);
    if !enabled { return b; }
    let b = b.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) });
    // The keyboard, as Compose's `clickable`: Space and Enter activate the icon button on release.
    on_activation_keys::<S>(b, key, on_click)
}
