//! Decorated window and title bar styles: Jewel's `IntUiDecoratedWindowStyling.kt` and
//! `IntUiTitleBarStyling.kt`, with the dropdown and menu styles the title bar builds on
//! (`IntUiDropdownStyling.kt`, `IntUiMenuStyling.kt`).
use super::components::{IconButtonColors, IconButtonMetrics, IconButtonStyle};
use super::palette::{self, Palette};
use super::tokens::{IconKey, Offset, Padding, Size, tokens};
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

tokens! {
    /// Jewel's `DecoratedWindowColors`.
    pub struct DecoratedWindowColors { border: Color, border_inactive: Color }
    /// Jewel's `DecoratedWindowMetrics`.
    pub struct DecoratedWindowMetrics { border_width: f32 }
    /// Jewel's `DecoratedWindowStyle`.
    pub struct DecoratedWindowStyle { colors: DecoratedWindowColors, metrics: DecoratedWindowMetrics }

    /// Jewel's `TitleBarColors`.
    pub struct TitleBarColors {
        background: Color, inactive_background: Color, content: Color, border: Color,
        fullscreen_control_buttons_background: Color,
        title_pane_button_hovered_background: Color, title_pane_button_pressed_background: Color,
        title_pane_close_button_hovered_background: Color, title_pane_close_button_pressed_background: Color,
        icon_button_hovered_background: Color, icon_button_pressed_background: Color,
        dropdown_hovered_background: Color, dropdown_pressed_background: Color,
    }
    /// Jewel's `TitleBarMetrics`.
    pub struct TitleBarMetrics {
        height: f32,
        /// The project-colour gradient runs from this x to `gradient_end_x`.
        gradient_start_x: f32,
        gradient_end_x: f32,
        title_pane_button_size: Size,
    }
    /// Jewel's `TitleBarIcons`.
    pub struct TitleBarIcons { minimize_button: IconKey, maximize_button: IconKey, restore_button: IconKey, close_button: IconKey }
    /// Jewel's `TitleBarStyle`.
    pub struct TitleBarStyle {
        colors: TitleBarColors, metrics: TitleBarMetrics, icons: TitleBarIcons, dropdown_style: DropdownStyle,
        icon_button_style: IconButtonStyle, pane_button_style: IconButtonStyle, pane_close_button_style: IconButtonStyle,
    }

    /// Jewel's `DropdownColors`.
    pub struct DropdownColors {
        background: Color, background_disabled: Color, background_focused: Color, background_pressed: Color, background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        border: Color, border_disabled: Color, border_focused: Color, border_pressed: Color, border_hovered: Color,
        icon_tint: Color, icon_tint_disabled: Color, icon_tint_focused: Color, icon_tint_pressed: Color, icon_tint_hovered: Color,
    }
    /// Jewel's `DropdownMetrics`.
    pub struct DropdownMetrics { arrow_min_size: Size, min_size: Size, corner_size: f32, content_padding: Padding, border_width: f32 }
    /// Jewel's `DropdownIcons`.
    pub struct DropdownIcons { chevron_down: IconKey }
    /// Jewel's `DropdownStyle`.
    pub struct DropdownStyle { colors: DropdownColors, metrics: DropdownMetrics, icons: DropdownIcons, menu_style: MenuStyle }

    /// Jewel's `MenuItemColors`.
    pub struct MenuItemColors {
        background: Color, background_disabled: Color, background_focused: Color, background_pressed: Color, background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        icon_tint: Color, icon_tint_disabled: Color, icon_tint_focused: Color, icon_tint_pressed: Color, icon_tint_hovered: Color,
        keybinding_tint: Color, keybinding_tint_disabled: Color, keybinding_tint_focused: Color, keybinding_tint_pressed: Color,
        keybinding_tint_hovered: Color,
        separator: Color,
    }
    /// Jewel's `MenuColors`.
    pub struct MenuColors { background: Color, border: Color, shadow: Color, item_colors: MenuItemColors }
    /// Jewel's `MenuItemMetrics`.
    pub struct MenuItemMetrics {
        selection_corner_size: f32, outer_padding: Padding, content_padding: Padding, separator_padding: Padding,
        keybindings_padding: Padding, separator_thickness: f32, separator_height: f32, icon_size: f32, min_height: f32,
    }
    /// Jewel's `SubmenuMetrics`.
    pub struct SubmenuMetrics { offset: Offset }
    /// Jewel's `MenuMetrics`.
    pub struct MenuMetrics {
        corner_size: f32, menu_margin: Padding, content_padding: Padding, offset: Offset, shadow_size: f32, border_width: f32,
        item_metrics: MenuItemMetrics, submenu_metrics: SubmenuMetrics,
    }
    /// Jewel's `MenuIcons`.
    pub struct MenuIcons { submenu_chevron: IconKey }
    /// Jewel's `MenuStyle`.
    pub struct MenuStyle { is_dark: bool, colors: MenuColors, metrics: MenuMetrics, icons: MenuIcons }
}

impl DecoratedWindowColors {
    /// `DecoratedWindowColors.borderFor`: the inactive border while the window is not active.
    pub fn border_for(&self, active: bool) -> Color { if active { self.border } else { self.border_inactive } }
}

impl TitleBarColors {
    /// `TitleBarColors.backgroundFor`: the inactive background while the window is not active.
    pub fn background_for(&self, active: bool) -> Color { if active { self.background } else { self.inactive_background } }
}

impl DecoratedWindowStyle {
    fn new(border: Color) -> DecoratedWindowStyle {
        DecoratedWindowStyle { colors: DecoratedWindowColors { border, border_inactive: border },
            metrics: DecoratedWindowMetrics { border_width: 1.0 } }
    }
    /// `DecoratedWindowStyle.light()`.
    pub fn light() -> DecoratedWindowStyle { DecoratedWindowStyle::new(hex("#5A5D6B")) }
    /// `DecoratedWindowStyle.dark()`.
    pub fn dark() -> DecoratedWindowStyle { DecoratedWindowStyle::new(hex("#5A5D63")) }
}

impl MenuStyle {
    fn metrics() -> MenuMetrics {
        MenuMetrics {
            corner_size: 8.0, menu_margin: Padding::all(0.0), content_padding: Padding::hv(2.0, 7.0), offset: Offset::new(0.0, 2.0),
            shadow_size: 12.0, border_width: 1.0,
            item_metrics: MenuItemMetrics {
                selection_corner_size: 4.0, outer_padding: Padding::hv(6.0, 0.0), content_padding: Padding::hv(12.0, 4.0),
                separator_padding: Padding::hv(12.0, 4.0), keybindings_padding: Padding::new(36.0, 0.0, 0.0, 0.0),
                separator_thickness: 1.0, separator_height: 9.0, icon_size: 16.0, min_height: 20.0,
            },
            submenu_metrics: SubmenuMetrics { offset: Offset::new(0.0, -8.0) },
        }
    }
    fn icons() -> MenuIcons { MenuIcons { submenu_chevron: IconKey::new("general/chevron-right.svg", "expui/general/chevronRight.svg") } }

    #[allow(clippy::too_many_arguments)]
    fn item_colors(background: Color, selected: Color, content: Color, content_disabled: Color, icon_tint: Color,
                   keybinding: Color, separator: Color) -> MenuItemColors {
        MenuItemColors {
            background, background_disabled: background, background_focused: selected, background_pressed: background,
            background_hovered: selected,
            content, content_disabled, content_focused: content, content_pressed: content, content_hovered: content,
            icon_tint, icon_tint_disabled: icon_tint, icon_tint_focused: icon_tint, icon_tint_pressed: icon_tint, icon_tint_hovered: icon_tint,
            keybinding_tint: keybinding, keybinding_tint_disabled: keybinding, keybinding_tint_focused: content,
            keybinding_tint_pressed: content, keybinding_tint_hovered: content,
            separator,
        }
    }

    /// `MenuStyle.light()`.
    pub fn light(p: &Palette) -> MenuStyle {
        MenuStyle {
            is_dark: false,
            colors: MenuColors { background: p.gray(14), border: p.gray(9), shadow: hex("#91919178"),
                item_colors: MenuStyle::item_colors(p.gray(14), p.blue(11), p.gray(1), p.gray(8), p.gray(7), p.gray(8), p.gray(12)) },
            metrics: MenuStyle::metrics(), icons: MenuStyle::icons(),
        }
    }
    /// `MenuStyle.dark()`.
    pub fn dark(p: &Palette) -> MenuStyle {
        MenuStyle {
            is_dark: true,
            colors: MenuColors { background: p.gray(2), border: p.gray(3), shadow: hex("#00000066"),
                item_colors: MenuStyle::item_colors(p.gray(2), p.blue(2), p.gray(12), p.gray(7), p.gray(10), p.gray(7), p.gray(3)) },
            metrics: MenuStyle::metrics(), icons: MenuStyle::icons(),
        }
    }
}

impl DropdownStyle {
    /// `DropdownStyle.Undecorated` as the title bar sets it up: transparent, in the title bar's
    /// content colour, with the title bar's hover and press backgrounds. `tint` and
    /// `tint_disabled` are the icon tints of `DropdownColors.Undecorated.light()` or `.dark()`.
    fn title_bar(c: &TitleBarColors, tint: Color, tint_disabled: Color, menu_style: MenuStyle) -> DropdownStyle {
        let clear = Color::TRANSPARENT;
        DropdownStyle {
            colors: DropdownColors {
                background: clear, background_disabled: clear, background_focused: clear,
                background_pressed: c.dropdown_pressed_background, background_hovered: c.dropdown_hovered_background,
                content: c.content, content_disabled: c.content, content_focused: c.content, content_pressed: c.content,
                content_hovered: c.content,
                border: clear, border_disabled: clear, border_focused: clear, border_pressed: clear, border_hovered: clear,
                icon_tint: tint, icon_tint_disabled: tint_disabled, icon_tint_focused: tint, icon_tint_pressed: tint, icon_tint_hovered: tint,
            },
            metrics: DropdownMetrics { arrow_min_size: Size::new(20.0, 24.0), min_size: Size::new(60.0, 30.0), corner_size: 6.0,
                content_padding: Padding::new(10.0, 3.0, 0.0, 3.0), border_width: 0.0 },
            icons: DropdownIcons { chevron_down: IconKey::new("general/chevron-down.svg", "expui/general/chevronDown.svg") },
            menu_style,
        }
    }
}

/// Jewel's private `titleBarIconButtonStyle`. It swaps the hovered and pressed backgrounds (see
/// docs/JEWEL_FINDINGS.md). Ruwel keeps the swap, because Jewel is the oracle.
fn title_bar_icon_button(hovered: Color, pressed: Color, metrics: IconButtonMetrics) -> IconButtonStyle {
    let mut colors = IconButtonColors::transparent(None);
    colors.background_pressed = Some(hovered);
    colors.background_hovered = Some(pressed);
    colors.border_focused = Some(hovered);
    colors.border_pressed = Some(pressed);
    IconButtonStyle { colors, metrics }
}

impl TitleBarStyle {
    fn new(colors: TitleBarColors, dropdown_style: DropdownStyle) -> TitleBarStyle {
        let icon = IconButtonMetrics { border_width: 0.0, ..IconButtonMetrics::defaults() };
        let pane = IconButtonMetrics { corner_size: 0.0, border_width: 0.0, ..IconButtonMetrics::defaults() };
        TitleBarStyle {
            icon_button_style: title_bar_icon_button(colors.icon_button_hovered_background, colors.icon_button_pressed_background, icon),
            pane_button_style: title_bar_icon_button(colors.title_pane_button_hovered_background,
                colors.title_pane_button_pressed_background, pane.clone()),
            pane_close_button_style: title_bar_icon_button(colors.title_pane_close_button_hovered_background,
                colors.title_pane_close_button_pressed_background, pane),
            metrics: TitleBarMetrics { height: 40.0, gradient_start_x: -100.0, gradient_end_x: 400.0,
                title_pane_button_size: Size::new(40.0, 40.0) },
            icons: TitleBarIcons {
                minimize_button: IconKey::same("window/minimize.svg"), maximize_button: IconKey::same("window/maximize.svg"),
                restore_button: IconKey::same("window/restore.svg"), close_button: IconKey::same("window/close.svg"),
            },
            colors,
            dropdown_style,
        }
    }

    /// `TitleBarStyle.light()`: the light theme with a dark header. Its dropdown uses the dark
    /// undecorated colours and the light menu.
    pub fn light(p: &Palette) -> TitleBarStyle {
        let d = &palette::DARK;
        let colors = TitleBarColors {
            background: p.gray(2), inactive_background: p.gray(3), content: p.gray(12), border: p.gray(4),
            fullscreen_control_buttons_background: hex("#7A7B80"),
            title_pane_button_hovered_background: hex("#FFFFFF1A"), title_pane_button_pressed_background: hex("#FFFFFF1A"),
            title_pane_close_button_hovered_background: hex("#E81123"), title_pane_close_button_pressed_background: hex("#F1707A"),
            icon_button_hovered_background: p.gray(3), icon_button_pressed_background: p.gray(3),
            dropdown_hovered_background: hex("#FFFFFF1A"), dropdown_pressed_background: hex("#FFFFFF1A"),
        };
        let dropdown = DropdownStyle::title_bar(&colors, d.gray(10), d.gray(6), MenuStyle::light(p));
        TitleBarStyle::new(colors, dropdown)
    }

    /// `TitleBarStyle.lightWithLightHeader()`.
    pub fn light_with_light_header(p: &Palette) -> TitleBarStyle {
        let colors = TitleBarColors {
            background: p.gray(13), inactive_background: p.gray(12), content: p.gray(1), border: p.gray(11),
            fullscreen_control_buttons_background: hex("#7A7B80"),
            title_pane_button_hovered_background: hex("#0000001A"), title_pane_button_pressed_background: hex("#0000001A"),
            title_pane_close_button_hovered_background: hex("#E81123"), title_pane_close_button_pressed_background: hex("#F1707A"),
            icon_button_hovered_background: p.gray(12), icon_button_pressed_background: p.gray(11),
            dropdown_hovered_background: hex("#0000000D"), dropdown_pressed_background: hex("#0000000D"),
        };
        let dropdown = DropdownStyle::title_bar(&colors, p.gray(7), p.gray(9), MenuStyle::light(p));
        TitleBarStyle::new(colors, dropdown)
    }

    /// `TitleBarStyle.dark()`. Jewel takes the icon button backgrounds from the light palette here
    /// (see docs/JEWEL_FINDINGS.md); Ruwel does the same.
    pub fn dark(p: &Palette) -> TitleBarStyle {
        let l = &palette::LIGHT;
        let colors = TitleBarColors {
            background: p.gray(2), inactive_background: p.gray(3), content: p.gray(12), border: p.gray(4),
            fullscreen_control_buttons_background: hex("#575A5C"),
            title_pane_button_hovered_background: hex("#FFFFFF1A"), title_pane_button_pressed_background: hex("#FFFFFF1A"),
            title_pane_close_button_hovered_background: hex("#E81123"), title_pane_close_button_pressed_background: hex("#F1707A"),
            icon_button_hovered_background: l.gray(3), icon_button_pressed_background: l.gray(3),
            dropdown_hovered_background: hex("#FFFFFF1A"), dropdown_pressed_background: hex("#FFFFFF1A"),
        };
        let dropdown = DropdownStyle::title_bar(&colors, p.gray(10), p.gray(6), MenuStyle::dark(p));
        TitleBarStyle::new(colors, dropdown)
    }
}
