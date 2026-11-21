//! The menu's style: Jewel's `MenuStyle` as int-ui-standalone 0.42.0-263.7307.200 builds it
//! (`IntUiMenuStyling.kt`), for the popup menu (#256). The values are the styling dump's
//! (`menu.*` in `parity/jewel_styling/styling_*.json`), which the token check compares field by field.
use super::palette::Palette;
use super::tokens::{IconKey, Offset, Padding, tokens};
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

tokens! {
    /// Jewel's `MenuItemColors`: an item's background, text, icon and keybinding colours by state,
    /// and the separator's.
    pub struct MenuItemColors {
        background: Color, background_disabled: Color, background_focused: Color, background_pressed: Color, background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        icon_tint: Color, icon_tint_disabled: Color, icon_tint_focused: Color, icon_tint_pressed: Color, icon_tint_hovered: Color,
        keybinding_tint: Color, keybinding_tint_disabled: Color, keybinding_tint_focused: Color, keybinding_tint_pressed: Color,
        keybinding_tint_hovered: Color, separator: Color,
    }
    /// Jewel's `MenuColors`.
    pub struct MenuColors { background: Color, border: Color, shadow: Color, item_colors: MenuItemColors }
    /// Jewel's `MenuItemMetrics`.
    pub struct MenuItemMetrics {
        selection_corner_size: f32, outer_padding: Padding, content_padding: Padding, separator_padding: Padding,
        keybindings_padding: Padding, separator_height: f32, separator_thickness: f32, icon_size: f32, min_height: f32,
    }
    /// Jewel's `SubmenuMetrics`: where a submenu goes from its item.
    pub struct SubmenuMetrics { offset: Offset }
    /// Jewel's `MenuMetrics`: `menu_margin` is the margin kept from the window's edges.
    pub struct MenuMetrics {
        corner_size: f32, menu_margin: Padding, content_padding: Padding, offset: Offset, shadow_size: f32, border_width: f32,
        item_metrics: MenuItemMetrics, submenu_metrics: SubmenuMetrics,
    }
    /// Jewel's `MenuIcons`.
    pub struct MenuIcons { submenu_chevron: IconKey }
    /// Jewel's `MenuStyle`.
    pub struct MenuStyle { is_dark: bool, colors: MenuColors, metrics: MenuMetrics, icons: MenuIcons }
}

fn pad(start: f32, top: f32, end: f32, bottom: f32) -> Padding { Padding { start, top, end, bottom } }

impl MenuStyle {
    /// `MenuStyle.light()`: a white menu with a gray 9 border, blue 11 behind the focused, hovered or
    /// pressed item (pressed since Jewel 0.43), black text, gray 8 for disabled text and keybindings,
    /// gray 7 icons, and a gray 12 separator.
    pub fn light(p: &Palette) -> MenuStyle {
        MenuStyle {
            is_dark: false,
            colors: MenuColors {
                background: p.gray(14), border: p.gray(9), shadow: hex("#91919178"),
                item_colors: MenuItemColors {
                    background: p.gray(14), background_disabled: p.gray(14), background_focused: p.blue(11), background_pressed: p.blue(11),
                    background_hovered: p.blue(11),
                    content: p.gray(1), content_disabled: p.gray(8), content_focused: p.gray(1), content_pressed: p.gray(1), content_hovered: p.gray(1),
                    icon_tint: p.gray(7), icon_tint_disabled: p.gray(7), icon_tint_focused: p.gray(7), icon_tint_pressed: p.gray(7),
                    icon_tint_hovered: p.gray(7),
                    keybinding_tint: p.gray(8), keybinding_tint_disabled: p.gray(8), keybinding_tint_focused: p.gray(1),
                    keybinding_tint_pressed: p.gray(1), keybinding_tint_hovered: p.gray(1),
                    separator: p.gray(12),
                },
            },
            metrics: MenuMetrics::defaults(),
            icons: MenuIcons::defaults(),
        }
    }
    /// `MenuStyle.dark()`: a gray 2 menu with a gray 3 border, blue 2 behind the focused, hovered or
    /// pressed item (pressed since Jewel 0.43), gray 12 text, gray 7 for disabled text and
    /// keybindings, gray 10 icons, and a gray 3 separator.
    pub fn dark(p: &Palette) -> MenuStyle {
        MenuStyle {
            is_dark: true,
            colors: MenuColors {
                background: p.gray(2), border: p.gray(3), shadow: hex("#00000066"),
                item_colors: MenuItemColors {
                    background: p.gray(2), background_disabled: p.gray(2), background_focused: p.blue(2), background_pressed: p.blue(2),
                    background_hovered: p.blue(2),
                    content: p.gray(12), content_disabled: p.gray(7), content_focused: p.gray(12), content_pressed: p.gray(12),
                    content_hovered: p.gray(12),
                    icon_tint: p.gray(10), icon_tint_disabled: p.gray(10), icon_tint_focused: p.gray(10), icon_tint_pressed: p.gray(10),
                    icon_tint_hovered: p.gray(10),
                    keybinding_tint: p.gray(7), keybinding_tint_disabled: p.gray(7), keybinding_tint_focused: p.gray(12),
                    keybinding_tint_pressed: p.gray(12), keybinding_tint_hovered: p.gray(12),
                    separator: p.gray(3),
                },
            },
            metrics: MenuMetrics::defaults(),
            icons: MenuIcons::defaults(),
        }
    }
}

impl MenuMetrics {
    /// `MenuMetrics.defaults()`: the same in both themes.
    pub fn defaults() -> MenuMetrics {
        MenuMetrics {
            corner_size: 8.0, menu_margin: pad(0.0, 0.0, 0.0, 0.0), content_padding: pad(2.0, 7.0, 2.0, 7.0),
            offset: Offset { x: 0.0, y: 2.0 }, shadow_size: 12.0, border_width: 1.0,
            item_metrics: MenuItemMetrics {
                selection_corner_size: 4.0, outer_padding: pad(6.0, 0.0, 6.0, 0.0), content_padding: pad(12.0, 4.0, 12.0, 4.0),
                separator_padding: pad(12.0, 4.0, 12.0, 4.0), keybindings_padding: pad(36.0, 0.0, 0.0, 0.0),
                separator_height: 9.0, separator_thickness: 1.0, icon_size: 16.0, min_height: 20.0,
            },
            submenu_metrics: SubmenuMetrics { offset: Offset { x: 0.0, y: -8.0 } },
        }
    }
}

impl MenuIcons {
    /// `MenuIcons.defaults()`: the submenu's chevron.
    pub fn defaults() -> MenuIcons {
        MenuIcons { submenu_chevron: IconKey { path: "general/chevron-right.svg", new_ui_path: "expui/general/chevronRight.svg" } }
    }
}
