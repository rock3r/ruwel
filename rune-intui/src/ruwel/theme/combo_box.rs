//! The combo box's styles: Jewel's `IntUiComboBoxStyling.kt` (the default, decorated combo box) and
//! `IntUiPopupContainerStyling.kt` (its list's popup), int-ui-standalone 0.42.0-263.7307.200.
use super::palette::Palette;
use super::tokens::{CornerSize, IconKey, Offset, Padding, Size, tokens};
use crate::ruwel::interaction::ComponentState;
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

tokens! {
    /// Jewel's `ComboBoxColors`.
    pub struct ComboBoxColors {
        background: Color, non_editable_background: Color, background_disabled: Color, background_focused: Color,
        background_pressed: Color, background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        border: Color, border_disabled: Color, border_focused: Color, border_pressed: Color, border_hovered: Color,
    }
    /// Jewel's `ComboBoxMetrics`. `max_popup_height` is `None` for `Dp.Unspecified`.
    pub struct ComboBoxMetrics {
        arrow_area_size: Size, min_size: Size, corner_size: CornerSize, content_padding: Padding,
        popup_content_padding: Padding, border_width: f32, max_popup_height: Option<f32>, max_popup_row_count: i32,
    }
    /// Jewel's `ComboBoxIcons`.
    pub struct ComboBoxIcons { chevron_down: IconKey }
    /// Jewel's `ComboBoxStyle`.
    pub struct ComboBoxStyle { colors: ComboBoxColors, metrics: ComboBoxMetrics, icons: ComboBoxIcons }
    /// Jewel's `PopupContainerColors`.
    pub struct PopupContainerColors { background: Color, border: Color, shadow: Color }
    /// Jewel's `PopupContainerMetrics`: `menu_margin` is the margin kept from the window's edges.
    pub struct PopupContainerMetrics {
        corner_size: CornerSize, menu_margin: Padding, content_padding: Padding, offset: Offset, shadow_size: f32, border_width: f32,
    }
    /// Jewel's `PopupContainerStyle`.
    pub struct PopupContainerStyle { is_dark: bool, colors: PopupContainerColors, metrics: PopupContainerMetrics }
}

impl ComboBoxColors {
    /// `ComboBoxColors.backgroundFor`: a combo box that isn't editable, as the base `ComboBox`, takes
    /// `non_editable_background` while enabled and `background_disabled` otherwise. An editable one
    /// goes by its state.
    pub fn background_for(&self, s: ComponentState, editable: bool) -> Color {
        match () {
            _ if !editable && s.enabled => self.non_editable_background,
            _ if !editable => self.background_disabled,
            _ if s.focused => self.background_focused,
            _ if s.active => self.background,
            _ if s.pressed => self.background_pressed,
            _ if s.hovered => self.background_hovered,
            _ if !s.enabled => self.background_disabled,
            _ => self.background,
        }
    }
    /// `ComboBoxColors.contentFor`: Jewel's `chooseValue`.
    pub fn content_for(&self, s: ComponentState) -> Color {
        s.choose(self.content, self.content_disabled, self.content_focused, self.content_pressed, self.content_hovered, self.content)
    }
    /// `ComboBoxColors.borderFor`: Jewel's `chooseValue`.
    pub fn border_for(&self, s: ComponentState) -> Color {
        s.choose(self.border, self.border_disabled, self.border_focused, self.border_pressed, self.border_hovered, self.border)
    }
}

impl ComboBoxStyle {
    /// `ComboBoxStyle.Default.light()`.
    pub fn light(p: &Palette) -> ComboBoxStyle {
        let (background, content, border) = (p.gray(14), p.gray(1), p.gray(9));
        ComboBoxStyle::new(ComboBoxColors {
            background, non_editable_background: hex("#FFFFFF"), background_disabled: p.gray(13),
            background_focused: background, background_pressed: background, background_hovered: background,
            content, content_disabled: p.gray(8), content_focused: content, content_pressed: content, content_hovered: content,
            border, border_disabled: p.gray(11), border_focused: p.blue(4), border_pressed: border, border_hovered: border,
        })
    }
    /// `ComboBoxStyle.Default.dark()`.
    pub fn dark(p: &Palette) -> ComboBoxStyle {
        let (background, content, border) = (p.gray(2), p.gray(12), p.gray(5));
        ComboBoxStyle::new(ComboBoxColors {
            background, non_editable_background: p.gray(3), background_disabled: background,
            background_focused: background, background_pressed: background, background_hovered: background,
            content, content_disabled: p.gray(7), content_focused: content, content_pressed: content, content_hovered: content,
            border, border_disabled: p.gray(5), border_focused: p.blue(6), border_pressed: border, border_hovered: border,
        })
    }
    /// With `ComboBoxMetrics.defaultWithRowCount(maxPopupRowCount = 10)` and `ComboBoxIcons.defaults()`.
    fn new(colors: ComboBoxColors) -> ComboBoxStyle {
        ComboBoxStyle {
            colors,
            metrics: ComboBoxMetrics {
                arrow_area_size: Size::new(28.0, 28.0), min_size: Size::new(77.0, 28.0), corner_size: CornerSize::Dp(4.0),
                content_padding: Padding::new(9.0, 1.0, 6.0, 1.0), popup_content_padding: Padding::hv(0.0, 8.0),
                border_width: 1.0, max_popup_height: None, max_popup_row_count: 10,
            },
            icons: ComboBoxIcons { chevron_down: IconKey::new("general/chevron-down.svg", "expui/general/chevronDown.svg") },
        }
    }
}

impl PopupContainerStyle {
    /// `PopupContainerStyle.light()`: background gray 14, border gray 9, and a shadow that isn't a
    /// palette colour.
    pub fn light(p: &Palette) -> PopupContainerStyle {
        PopupContainerStyle { is_dark: false, colors: PopupContainerColors { background: p.gray(14), border: p.gray(9), shadow: hex("#91919178") },
            metrics: PopupContainerMetrics::defaults() }
    }
    /// `PopupContainerStyle.dark()`: background gray 2, border gray 3.
    pub fn dark(p: &Palette) -> PopupContainerStyle {
        PopupContainerStyle { is_dark: true, colors: PopupContainerColors { background: p.gray(2), border: p.gray(3), shadow: hex("#00000066") },
            metrics: PopupContainerMetrics::defaults() }
    }
}

impl PopupContainerMetrics {
    /// `PopupContainerMetrics.defaults()`.
    pub fn defaults() -> PopupContainerMetrics {
        PopupContainerMetrics {
            corner_size: CornerSize::Dp(8.0), menu_margin: Padding::hv(0.0, 6.0), content_padding: Padding::all(0.0),
            offset: Offset::new(0.0, 2.0), shadow_size: 12.0, border_width: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ruwel::{ComponentState, Theme};

    /// The base combo box isn't editable: it draws the non-editable background, white in the light
    /// theme and gray 3 in the dark one, whatever its state, and gray 13 when disabled.
    #[test]
    fn the_base_combo_box_draws_the_non_editable_background() {
        let t = Theme::light();
        let c = &t.combo_box.colors;
        let st = ComponentState { focused: true, hovered: true, ..ComponentState::default() };
        assert_eq!(c.background_for(st, false).hex(), "#ffffffff");
        assert_eq!(c.background_for(ComponentState { enabled: false, ..ComponentState::default() }, false), t.palette.gray(13));
        // Jewel's `chooseValue` takes hover before focus: a hovered field shows the plain border.
        assert_eq!(c.border_for(st), t.palette.gray(9));
        assert_eq!(c.border_for(ComponentState { focused: true, ..ComponentState::default() }), t.palette.blue(4));
        let d = Theme::dark();
        assert_eq!(d.combo_box.colors.background_for(ComponentState::default(), false), d.palette.gray(3));
    }
}
