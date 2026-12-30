//! Styles of the spike components: Jewel's `IntUiButtonStyling.kt`, `IntUiCheckboxStyling.kt`,
//! `IntUiRadioButtonStyling.kt`, `IntUiLinkStyling.kt`, `IntUiTextFieldStyling.kt` and
//! `IntUiIconButtonStyling.kt`. Each constructor follows its Kotlin factory, default by default.
use super::palette::Palette;
use super::tokens::{CornerSize, IconKey, MinSize, Padding, RoundedShape, Size, StrokeAlignment, UnderlineBehavior, tokens};
use crate::ruwel::interaction::ComponentState;
use rune::Color;

tokens! {
    /// Jewel's `ButtonColors`. Backgrounds are brushes in Jewel; Ruwel supports solid colours.
    pub struct ButtonColors {
        background: Option<Color>, background_disabled: Option<Color>, background_focused: Option<Color>,
        background_pressed: Option<Color>, background_hovered: Option<Color>,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        /// The disabled border may be unspecified, as the Got It button's is: no border is drawn.
        border: Color, border_disabled: Option<Color>, border_focused: Color, border_pressed: Color, border_hovered: Color,
    }
    /// Jewel's `ButtonMetrics`.
    pub struct ButtonMetrics {
        corner_size: f32, padding: Padding, min_size: Size, border_width: f32,
        /// How far the focus outline's shape grows past the button. Unspecified means 0.
        focus_outline_expand: Option<f32>,
    }
    /// Jewel's `ButtonStyle`.
    pub struct ButtonStyle { colors: ButtonColors, metrics: ButtonMetrics, focus_outline_alignment: StrokeAlignment }
    /// `JewelTheme.defaultButtonStyle`, `JewelTheme.outlinedButtonStyle`,
    /// `JewelTheme.defaultSlimButtonStyle` and `JewelTheme.outlinedSlimButtonStyle`.
    pub struct ButtonStyles { default: ButtonStyle, outlined: ButtonStyle, slim_default: ButtonStyle, slim_outlined: ButtonStyle }

    /// Jewel's `SplitButtonColors`: the divider between the button and its chevron, and the
    /// chevron's stroke. An unspecified chevron colour leaves the icon as drawn.
    pub struct SplitButtonColors { divider_color: Color, divider_disabled_color: Color, chevron_color: Option<Color> }
    /// Jewel's `SplitButtonMetrics`: the divider's metrics, and the space above and below it.
    pub struct SplitButtonMetrics { divider_metrics: DividerMetrics, divider_padding: f32 }
    /// Jewel's `SplitButtonStyle`: the button's style, and the divider's and chevron's.
    pub struct SplitButtonStyle { button: ButtonStyle, colors: SplitButtonColors, metrics: SplitButtonMetrics }
    /// `JewelTheme.defaultSplitButtonStyle` and `JewelTheme.outlinedSplitButtonStyle`.
    pub struct SplitButtonStyles { default: SplitButtonStyle, outlined: SplitButtonStyle }

    /// Jewel's `ChipColors`. Backgrounds are brushes in Jewel; every Int UI chip background is a
    /// solid colour, so Ruwel keeps colours (a gradient in the dump would not match).
    pub struct ChipColors {
        background: Color, background_disabled: Color, background_focused: Color, background_pressed: Color,
        background_hovered: Color, background_selected: Color, background_selected_disabled: Color,
        background_selected_pressed: Color, background_selected_focused: Color, background_selected_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        content_selected: Color, content_selected_disabled: Color, content_selected_pressed: Color,
        content_selected_focused: Color, content_selected_hovered: Color,
        border: Color, border_disabled: Color, border_focused: Color, border_pressed: Color, border_hovered: Color,
        border_selected: Color, border_selected_disabled: Color, border_selected_pressed: Color,
        border_selected_focused: Color, border_selected_hovered: Color,
    }
    /// Jewel's `ChipMetrics`.
    pub struct ChipMetrics { corner_size: CornerSize, padding: Padding, border_width: f32, border_width_selected: f32, min_size: Size }
    /// Jewel's `ChipStyle`.
    pub struct ChipStyle { colors: ChipColors, metrics: ChipMetrics }

    /// Jewel's `SegmentedControlColors`: the border of the whole control. Brushes in Jewel; every Int UI
    /// one is a solid colour.
    pub struct SegmentedControlColors {
        border: Color, border_disabled: Color, border_pressed: Color, border_hovered: Color, border_focused: Color,
    }
    /// Jewel's `SegmentedControlMetrics`.
    pub struct SegmentedControlMetrics { corner_size: CornerSize, border_width: f32 }
    /// Jewel's `SegmentedControlStyle`.
    pub struct SegmentedControlStyle { colors: SegmentedControlColors, metrics: SegmentedControlMetrics }

    /// Jewel's `SegmentedControlButtonColors`: one button of the control. Brushes in Jewel; every Int
    /// UI one is a solid colour.
    pub struct SegmentedControlButtonColors {
        background: Color, background_pressed: Color, background_hovered: Color, background_selected: Color,
        background_selected_focused: Color, content: Color, content_disabled: Color,
        border: Color, border_selected: Color, border_selected_disabled: Color, border_selected_focused: Color,
    }
    /// Jewel's `SegmentedControlButtonMetrics`.
    pub struct SegmentedControlButtonMetrics {
        corner_size: CornerSize, segmented_button_padding: Padding, min_size: MinSize, border_width: f32,
    }
    /// Jewel's `SegmentedControlButtonStyle`.
    pub struct SegmentedControlButtonStyle { colors: SegmentedControlButtonColors, metrics: SegmentedControlButtonMetrics }

    /// Jewel's `SliderColors`.
    pub struct SliderColors {
        track: Color, track_filled: Color, track_disabled: Color, track_filled_disabled: Color, step_marker: Color,
        thumb_fill: Color, thumb_fill_disabled: Color, thumb_fill_focused: Color, thumb_fill_pressed: Color, thumb_fill_hovered: Color,
        thumb_border: Color, thumb_border_focused: Color, thumb_border_disabled: Color, thumb_border_pressed: Color, thumb_border_hovered: Color,
    }
    /// Jewel's `SliderMetrics`.
    pub struct SliderMetrics {
        track_height: f32, thumb_size: Size, thumb_border_width: f32, step_line_height: f32, step_line_width: f32,
        track_to_step_spacing: f32,
    }
    /// Jewel's `SliderStyle`. Int UI's thumb is a circle, `CircleShape`: four 50 % corners.
    pub struct SliderStyle { colors: SliderColors, metrics: SliderMetrics, thumb_shape: RoundedShape }

    /// Jewel's `CheckboxColors`. An unspecified content colour falls back to the theme's content colour.
    pub struct CheckboxColors { content: Option<Color>, content_disabled: Color, content_selected: Option<Color> }
    /// Jewel's `CheckboxMetrics`.
    pub struct CheckboxMetrics {
        checkbox_size: Size,
        outline_corner_size: f32, outline_focused_corner_size: f32,
        outline_selected_corner_size: f32, outline_selected_focused_corner_size: f32,
        outline_size: Size, outline_focused_size: Size, outline_selected_size: Size, outline_selected_focused_size: Size,
        icon_content_gap: f32,
    }
    /// Jewel's `CheckboxIcons`.
    pub struct CheckboxIcons { checkbox: IconKey }
    /// Jewel's `CheckboxStyle`.
    pub struct CheckboxStyle { colors: CheckboxColors, metrics: CheckboxMetrics, icons: CheckboxIcons }

    /// Jewel's `RadioButtonColors`. An unspecified content colour falls back to the theme's content colour.
    pub struct RadioButtonColors {
        content: Option<Color>, content_hovered: Option<Color>, content_disabled: Color,
        content_selected: Option<Color>, content_selected_hovered: Option<Color>, content_selected_disabled: Color,
    }
    /// Jewel's `RadioButtonMetrics`.
    pub struct RadioButtonMetrics {
        radio_button_size: Size, outline_size: Size, outline_focused_size: Size,
        outline_selected_size: Size, outline_selected_focused_size: Size, icon_content_gap: f32,
    }
    /// Jewel's `RadioButtonIcons`.
    pub struct RadioButtonIcons { radio_button: IconKey }
    /// Jewel's `RadioButtonStyle`.
    pub struct RadioButtonStyle { colors: RadioButtonColors, metrics: RadioButtonMetrics, icons: RadioButtonIcons }

    /// Jewel's `LinkColors`.
    pub struct LinkColors {
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        content_visited: Color,
    }
    /// Jewel's `LinkMetrics`.
    pub struct LinkMetrics { focus_halo_corner_size: f32, text_icon_gap: f32, icon_size: Size }
    /// Jewel's `LinkIcons`.
    pub struct LinkIcons { dropdown_chevron: IconKey, external_link: IconKey }
    /// Jewel's `LinkStyle`.
    pub struct LinkStyle { colors: LinkColors, metrics: LinkMetrics, icons: LinkIcons, underline_behavior: UnderlineBehavior }
    /// Jewel's `DividerMetrics`.
    pub struct DividerMetrics { thickness: f32, start_indent: f32 }
    /// Jewel's `DividerStyle`.
    pub struct DividerStyle { color: Color, metrics: DividerMetrics }
    /// Jewel's `BannerColors`.
    pub struct BannerColors { background: Color, border: Color }
    /// Jewel's `BannerMetrics`.
    pub struct BannerMetrics { padding: Padding, border_width: f32, corner_size: f32 }
    /// Jewel's `DefaultBannerStyle` and `InlineBannerStyle`, which have the same parts.
    pub struct BannerStyle { colors: BannerColors, metrics: BannerMetrics }
    /// Jewel's `DefaultBannerStyles` and `InlineBannerStyles`: one style per kind of message.
    pub struct BannerStyles { information: BannerStyle, success: BannerStyle, warning: BannerStyle, error: BannerStyle }
    /// Jewel's `HorizontalProgressBarColors`.
    pub struct HorizontalProgressBarColors { track: Color, progress: Color, indeterminate_base: Color, indeterminate_highlight: Color }
    /// Jewel's `HorizontalProgressBarMetrics`.
    pub struct HorizontalProgressBarMetrics { corner_size: CornerSize, min_height: f32, indeterminate_highlight_width: f32 }
    /// Jewel's `CircularProgressStyle`. The frame time is in milliseconds.
    pub struct CircularProgressStyle { frame_time: i32, color: Color }
    /// Jewel's `HorizontalProgressBarStyle`. The cycle duration is in milliseconds.
    pub struct HorizontalProgressBarStyle {
        colors: HorizontalProgressBarColors, metrics: HorizontalProgressBarMetrics, indeterminate_cycle_duration: i32,
    }
    /// Jewel's `GroupHeaderColors`.
    pub struct GroupHeaderColors { divider: Color, divider_disabled: Color }
    /// Jewel's `GroupHeaderMetrics`.
    pub struct GroupHeaderMetrics { divider_thickness: f32, indent: f32 }
    /// Jewel's `GroupHeaderStyle`.
    pub struct GroupHeaderStyle { colors: GroupHeaderColors, metrics: GroupHeaderMetrics }
    /// Jewel's `BadgeColors`. Backgrounds are brushes in Jewel; Int UI's are solid colours.
    pub struct BadgeColors {
        background: Color, background_disabled: Color, background_focused: Color, background_pressed: Color, background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
    }
    /// Jewel's `BadgeMetrics`.
    pub struct BadgeMetrics { corner_size: CornerSize, padding: Padding, min_height: f32 }
    /// Jewel's `BadgeStyle`.
    pub struct BadgeStyle { colors: BadgeColors, metrics: BadgeMetrics }
    /// Jewel's `BadgeStyles`: one style per colour. `Badge` uses `blue_secondary` unless told otherwise.
    pub struct BadgeStyles {
        blue: BadgeStyle, blue_secondary: BadgeStyle, green: BadgeStyle, green_secondary: BadgeStyle,
        purple_secondary: BadgeStyle, gray_secondary: BadgeStyle,
    }

    /// Jewel's `IconButtonColors`.
    pub struct IconButtonColors {
        foreground_selected_activated: Option<Color>,
        background: Option<Color>, background_disabled: Option<Color>, background_selected: Option<Color>,
        background_selected_activated: Option<Color>, background_focused: Option<Color>, background_pressed: Option<Color>,
        background_hovered: Option<Color>,
        border: Option<Color>, border_disabled: Option<Color>, border_selected: Option<Color>,
        border_selected_activated: Option<Color>, border_focused: Option<Color>, border_pressed: Option<Color>,
        border_hovered: Option<Color>,
    }
    /// Jewel's `IconButtonMetrics`.
    pub struct IconButtonMetrics { corner_size: f32, border_width: f32, padding: Padding, min_size: Size }
    /// Jewel's `IconButtonStyle`.
    pub struct IconButtonStyle { colors: IconButtonColors, metrics: IconButtonMetrics }

    /// Jewel's `TextFieldColors`.
    pub struct TextFieldColors {
        background: Color, background_disabled: Option<Color>, background_focused: Color, background_pressed: Color,
        background_hovered: Color,
        content: Color, content_disabled: Color, content_focused: Color, content_pressed: Color, content_hovered: Color,
        border: Color, border_disabled: Color, border_focused: Color, border_pressed: Color, border_hovered: Color,
        caret: Color, caret_disabled: Color, caret_focused: Color, caret_pressed: Color, caret_hovered: Color,
        placeholder: Color,
    }
    /// Jewel's `TextFieldMetrics`.
    pub struct TextFieldMetrics { corner_size: f32, content_padding: Padding, min_size: Size, border_width: f32 }
    /// Jewel's `TextFieldStyle`.
    pub struct TextFieldStyle { colors: TextFieldColors, metrics: TextFieldMetrics, icon_button_style: IconButtonStyle }
    /// Jewel's `TextAreaStyle`. Its `TextAreaColors` and `TextAreaMetrics` have the text field's
    /// fields, so Ruwel uses the text field's types.
    pub struct TextAreaStyle { colors: TextFieldColors, metrics: TextFieldMetrics }
}

impl ButtonMetrics {
    /// `ButtonMetrics.default()`.
    pub fn default_button() -> ButtonMetrics {
        ButtonMetrics { corner_size: 4.0, padding: Padding::hv(12.0, 6.0), min_size: Size::new(72.0, 28.0), border_width: 1.0,
            focus_outline_expand: Some(1.5) }
    }
    /// `ButtonMetrics.outlined()`.
    pub fn outlined() -> ButtonMetrics { ButtonMetrics { focus_outline_expand: None, ..ButtonMetrics::default_button() } }
    /// `IntUiSlimButtonMetricsFactory.default()`: the default button's metrics with a 60 x 24
    /// minimum size and 2 dp of vertical padding.
    pub fn slim_default() -> ButtonMetrics {
        ButtonMetrics { padding: Padding::hv(12.0, 2.0), min_size: Size::new(60.0, 24.0), ..ButtonMetrics::default_button() }
    }
    /// `IntUiSlimButtonMetricsFactory.outlined()`: as `slim_default`, with no focus outline expansion.
    pub fn slim_outlined() -> ButtonMetrics { ButtonMetrics { focus_outline_expand: None, ..ButtonMetrics::slim_default() } }
}

impl ButtonColors {
    /// `ButtonColors.Default.light()`.
    pub fn default_light(p: &Palette) -> ButtonColors {
        let (border, border_focused) = (p.blue(4), p.gray(14));
        ButtonColors {
            background: Some(p.blue(4)), background_disabled: None, background_focused: Some(p.blue(4)),
            background_pressed: Some(p.blue(2)), background_hovered: Some(p.blue(3)),
            content: p.gray(14), content_disabled: p.gray(8), content_focused: p.gray(14), content_pressed: p.gray(14),
            content_hovered: p.gray(14),
            border, border_disabled: Some(p.gray(11)), border_focused, border_pressed: border_focused, border_hovered: border,
        }
    }
    /// `ButtonColors.Default.dark()`.
    pub fn default_dark(p: &Palette) -> ButtonColors {
        let (border, border_focused) = (p.blue(6), p.gray(1));
        ButtonColors {
            background: Some(p.blue(6)), background_disabled: None, background_focused: Some(p.blue(6)),
            background_pressed: Some(p.blue(4)), background_hovered: Some(p.blue(5)),
            content: p.gray(14), content_disabled: p.gray(6), content_focused: p.gray(14), content_pressed: p.gray(14),
            content_hovered: p.gray(14),
            border, border_disabled: Some(p.gray(4)), border_focused, border_pressed: border_focused, border_hovered: border,
        }
    }
    /// `ButtonColors.Outlined.light()`.
    pub fn outlined_light(p: &Palette) -> ButtonColors {
        let (background, content) = (Some(p.gray(14)), p.gray(1));
        ButtonColors {
            background, background_disabled: None, background_focused: background, background_pressed: Some(p.gray(13)),
            background_hovered: background,
            content, content_disabled: p.gray(8), content_focused: content, content_pressed: content, content_hovered: content,
            border: p.gray(9), border_disabled: Some(p.gray(11)), border_focused: p.blue(4), border_pressed: p.gray(7), border_hovered: p.gray(8),
        }
    }
    /// `ButtonColors.Outlined.dark()`. Jewel leaves the hovered background unspecified here, which
    /// Compose draws as transparent, so a hovered dark outlined button draws no fill.
    pub fn outlined_dark(p: &Palette) -> ButtonColors {
        let (background, content) = (Some(Color::TRANSPARENT), p.gray(12));
        ButtonColors {
            background, background_disabled: None, background_focused: background, background_pressed: Some(p.gray(2)),
            background_hovered: None,
            content, content_disabled: p.gray(6), content_focused: content, content_pressed: content, content_hovered: content,
            border: p.gray(5), border_disabled: Some(p.gray(4)), border_focused: p.gray(2), border_pressed: p.gray(7), border_hovered: p.gray(7),
        }
    }
}

impl ButtonColors {
    /// `ButtonColors.backgroundFor`. `None` draws no fill.
    pub fn background_for(&self, s: ComponentState) -> Option<Color> {
        s.choose(self.background, self.background_disabled, self.background_focused, self.background_pressed,
            self.background_hovered, self.background)
    }
    /// `ButtonColors.contentFor`.
    pub fn content_for(&self, s: ComponentState) -> Color {
        s.choose(self.content, self.content_disabled, self.content_focused, self.content_pressed, self.content_hovered, self.content)
    }
    /// `ButtonColors.borderFor`: the border rule, where focus comes before press and hover.
    pub fn border_for(&self, s: ComponentState) -> Color {
        s.choose_border(self.border, self.border_disabled.unwrap_or(Color::TRANSPARENT), self.border_focused, self.border_pressed, self.border_hovered)
    }
}

impl ButtonStyles {
    pub fn light(p: &Palette) -> ButtonStyles {
        ButtonStyles {
            default: ButtonStyle { colors: ButtonColors::default_light(p), metrics: ButtonMetrics::default_button(),
                focus_outline_alignment: StrokeAlignment::Center },
            outlined: ButtonStyle { colors: ButtonColors::outlined_light(p), metrics: ButtonMetrics::outlined(),
                focus_outline_alignment: StrokeAlignment::Center },
            // `IntUiSlimDefaultButtonStyleFactory` and `IntUiSlimOutlinedButtonStyleFactory`: the
            // same colours as the regular buttons, with the slim metrics.
            slim_default: ButtonStyle { colors: ButtonColors::default_light(p), metrics: ButtonMetrics::slim_default(),
                focus_outline_alignment: StrokeAlignment::Center },
            slim_outlined: ButtonStyle { colors: ButtonColors::outlined_light(p), metrics: ButtonMetrics::slim_outlined(),
                focus_outline_alignment: StrokeAlignment::Center },
        }
    }
    pub fn dark(p: &Palette) -> ButtonStyles {
        ButtonStyles {
            default: ButtonStyle { colors: ButtonColors::default_dark(p), metrics: ButtonMetrics::default_button(),
                focus_outline_alignment: StrokeAlignment::Center },
            outlined: ButtonStyle { colors: ButtonColors::outlined_dark(p), metrics: ButtonMetrics::outlined(),
                focus_outline_alignment: StrokeAlignment::Center },
            // `IntUiSlimDefaultButtonStyleFactory` and `IntUiSlimOutlinedButtonStyleFactory`: the
            // same colours as the regular buttons, with the slim metrics.
            slim_default: ButtonStyle { colors: ButtonColors::default_dark(p), metrics: ButtonMetrics::slim_default(),
                focus_outline_alignment: StrokeAlignment::Center },
            slim_outlined: ButtonStyle { colors: ButtonColors::outlined_dark(p), metrics: ButtonMetrics::slim_outlined(),
                focus_outline_alignment: StrokeAlignment::Center },
        }
    }
}

impl SplitButtonStyles {
    /// `IntUiDefaultSplitButtonStyleFactory` and `IntUiOutlinedSplitButtonStyleFactory`, light: the
    /// button styles are the regular buttons'.
    pub fn light(p: &Palette, buttons: &ButtonStyles) -> SplitButtonStyles {
        SplitButtonStyles {
            default: SplitButtonStyle { button: buttons.default.clone(), metrics: SplitButtonMetrics::defaults(),
                colors: SplitButtonColors { divider_color: p.blue(8), divider_disabled_color: p.gray(11), chevron_color: Some(p.gray(14)) } },
            outlined: SplitButtonStyle { button: buttons.outlined.clone(), metrics: SplitButtonMetrics::defaults(),
                colors: SplitButtonColors { divider_color: p.gray(9), divider_disabled_color: p.gray(11), chevron_color: None } },
        }
    }
    /// The same factories, dark.
    pub fn dark(p: &Palette, buttons: &ButtonStyles) -> SplitButtonStyles {
        SplitButtonStyles {
            default: SplitButtonStyle { button: buttons.default.clone(), metrics: SplitButtonMetrics::defaults(),
                colors: SplitButtonColors { divider_color: p.blue(9), divider_disabled_color: p.gray(4), chevron_color: Some(p.gray(14)) } },
            outlined: SplitButtonStyle { button: buttons.outlined.clone(), metrics: SplitButtonMetrics::defaults(),
                colors: SplitButtonColors { divider_color: p.gray(5), divider_disabled_color: p.gray(4), chevron_color: Some(p.gray(10)) } },
        }
    }
}

impl SplitButtonMetrics {
    /// `SplitButtonMetrics.defaults()`: a divider 1 pt thick, 4 pt from the button's top and bottom.
    pub fn defaults() -> SplitButtonMetrics {
        SplitButtonMetrics { divider_metrics: DividerMetrics { thickness: 1.0, start_indent: 0.0 }, divider_padding: 4.0 }
    }
}

impl CheckboxMetrics {
    /// `CheckboxMetrics.defaults()`.
    pub fn defaults() -> CheckboxMetrics {
        let (corner, selected_corner) = (3.0, 4.5);
        let (outline, selected) = (Size::new(16.0, 16.0), Size::new(20.0, 20.0));
        CheckboxMetrics {
            checkbox_size: Size::new(24.0, 24.0),
            outline_corner_size: corner, outline_focused_corner_size: corner,
            outline_selected_corner_size: selected_corner, outline_selected_focused_corner_size: selected_corner,
            outline_size: outline.clone(), outline_focused_size: outline,
            outline_selected_size: selected.clone(), outline_selected_focused_size: selected,
            icon_content_gap: 5.0,
        }
    }
}

impl CheckboxColors {
    /// `CheckboxColors.contentFor`: disabled, then selected (only `On`, not indeterminate), then
    /// normal. `None` means the theme's content colour.
    pub fn content_for(&self, s: ComponentState) -> Option<Color> {
        if !s.enabled { Some(self.content_disabled) } else if s.selected && !s.indeterminate { self.content_selected } else { self.content }
    }
}

impl CheckboxStyle {
    /// `CheckboxStyle.light()`.
    pub fn light(p: &Palette) -> CheckboxStyle {
        CheckboxStyle {
            colors: CheckboxColors { content: None, content_disabled: p.gray(8), content_selected: None },
            metrics: CheckboxMetrics::defaults(),
            icons: CheckboxIcons { checkbox: IconKey::same("com/intellij/ide/ui/laf/icons/intellij/checkBox.svg") },
        }
    }
    /// `CheckboxStyle.dark()`.
    pub fn dark(p: &Palette) -> CheckboxStyle {
        CheckboxStyle {
            colors: CheckboxColors { content: None, content_disabled: p.gray(7), content_selected: None },
            metrics: CheckboxMetrics::defaults(),
            icons: CheckboxIcons { checkbox: IconKey::same("com/intellij/ide/ui/laf/icons/darcula/checkBox.svg") },
        }
    }
}

impl RadioButtonMetrics {
    /// `RadioButtonMetrics.defaults()`.
    pub fn defaults() -> RadioButtonMetrics {
        let (outline, selected) = (Size::new(17.0, 17.0), Size::new(22.0, 22.0));
        RadioButtonMetrics {
            radio_button_size: Size::new(24.0, 24.0), outline_size: outline.clone(), outline_focused_size: outline,
            outline_selected_size: selected.clone(), outline_selected_focused_size: selected, icon_content_gap: 4.0,
        }
    }
}

impl RadioButtonColors {
    fn new(content_disabled: Color) -> RadioButtonColors {
        RadioButtonColors { content: None, content_hovered: None, content_disabled, content_selected: None,
            content_selected_hovered: None, content_selected_disabled: content_disabled }
    }
}

impl RadioButtonColors {
    /// `RadioButtonColors.contentFor`. `None` means the theme's content colour.
    pub fn content_for(&self, s: ComponentState) -> Option<Color> {
        if !s.enabled && s.selected { Some(self.content_selected_disabled) }
        else if !s.enabled { Some(self.content_disabled) }
        else if s.selected && s.hovered { self.content_selected_hovered }
        else if s.selected { self.content_selected }
        else if s.hovered { self.content_hovered }
        else { self.content }
    }
}

impl RadioButtonStyle {
    /// `RadioButtonStyle.light()`.
    pub fn light(p: &Palette) -> RadioButtonStyle {
        RadioButtonStyle { colors: RadioButtonColors::new(p.gray(8)), metrics: RadioButtonMetrics::defaults(),
            icons: RadioButtonIcons { radio_button: IconKey::same("com/intellij/ide/ui/laf/icons/intellij/radio.svg") } }
    }
    /// `RadioButtonStyle.dark()`. The disabled label is gray 8 here, where the checkbox uses gray 7.
    pub fn dark(p: &Palette) -> RadioButtonStyle {
        RadioButtonStyle { colors: RadioButtonColors::new(p.gray(8)), metrics: RadioButtonMetrics::defaults(),
            icons: RadioButtonIcons { radio_button: IconKey::same("com/intellij/ide/ui/laf/icons/darcula/radio.svg") } }
    }
}

impl LinkColors {
    fn new(content: Color, content_disabled: Color) -> LinkColors {
        LinkColors { content, content_disabled, content_focused: content, content_pressed: content, content_hovered: content,
            content_visited: content }
    }
}

impl LinkColors {
    /// `LinkColors.contentFor`: disabled, pressed, hovered, focused, visited, normal.
    pub fn content_for(&self, s: ComponentState, visited: bool) -> Color {
        let normal = if visited { self.content_visited } else { self.content };
        s.choose(normal, self.content_disabled, self.content_focused, self.content_pressed, self.content_hovered, normal)
    }
}

impl LinkStyle {
    fn new(colors: LinkColors) -> LinkStyle {
        LinkStyle {
            colors,
            metrics: LinkMetrics { focus_halo_corner_size: 2.0, text_icon_gap: 0.0, icon_size: Size::new(16.0, 16.0) },
            icons: LinkIcons {
                dropdown_chevron: IconKey::new("general/chevron-down.svg", "expui/general/chevronDown.svg"),
                external_link: IconKey::new("ide/external_link_arrow.svg", "expui/ide/externalLink.svg"),
            },
            underline_behavior: UnderlineBehavior::ShowOnHover,
        }
    }
    /// `LinkStyle.light()`.
    pub fn light(p: &Palette) -> LinkStyle { LinkStyle::new(LinkColors::new(p.blue(2), p.gray(8))) }
    /// `LinkStyle.dark()`.
    pub fn dark(p: &Palette) -> LinkStyle { LinkStyle::new(LinkColors::new(p.blue(9), p.gray(7))) }
}

impl DividerStyle {
    fn new(color: Color) -> DividerStyle { DividerStyle { color, metrics: DividerMetrics { thickness: 1.0, start_indent: 0.0 } } }
    /// `DividerStyle.light()`.
    pub fn light(p: &Palette) -> DividerStyle { DividerStyle::new(p.gray(12)) }
    /// `DividerStyle.dark()`.
    pub fn dark(p: &Palette) -> DividerStyle { DividerStyle::new(p.gray(1)) }
}

impl GroupHeaderStyle {
    fn new(divider: Color) -> GroupHeaderStyle {
        GroupHeaderStyle {
            colors: GroupHeaderColors { divider, divider_disabled: divider },
            metrics: GroupHeaderMetrics { divider_thickness: 1.0, indent: 8.0 },
        }
    }
    /// `GroupHeaderStyle.light()`.
    pub fn light(p: &Palette) -> GroupHeaderStyle { GroupHeaderStyle::new(p.gray(12)) }
    /// `GroupHeaderStyle.dark()`.
    pub fn dark(p: &Palette) -> GroupHeaderStyle { GroupHeaderStyle::new(p.gray(3)) }
}

/// `c` with the alpha byte `a`, as Jewel's badge colours write it (`0x29` is 16 %).
fn with_alpha(c: Color, a: u8) -> Color { c.alpha(a as f32 / 255.0) }

impl BadgeColors {
    /// Jewel's badge colour factories: one background and one content colour for every state but
    /// disabled, which takes the shared disabled colours (`IntUiDisabledBadgeColorsFactory`).
    fn new(background: Color, content: Color, disabled: (Color, Color)) -> BadgeColors {
        BadgeColors {
            background, background_disabled: disabled.0, background_focused: background, background_pressed: background, background_hovered: background,
            content, content_disabled: disabled.1, content_focused: content, content_pressed: content, content_hovered: content,
        }
    }
    /// `BadgeColors.backgroundFor`.
    pub fn background_for(&self, s: ComponentState) -> Color {
        s.choose(self.background, self.background_disabled, self.background_focused, self.background_pressed, self.background_hovered, self.background)
    }
    /// `BadgeColors.contentFor`.
    pub fn content_for(&self, s: ComponentState) -> Color {
        s.choose(self.content, self.content_disabled, self.content_focused, self.content_pressed, self.content_hovered, self.content)
    }
}

impl BadgeStyle {
    fn new(background: Color, content: Color, disabled: (Color, Color)) -> BadgeStyle {
        BadgeStyle {
            colors: BadgeColors::new(background, content, disabled),
            metrics: BadgeMetrics {
                corner_size: CornerSize::Percent(100.0),
                padding: Padding { start: 6.0, top: 0.0, end: 6.0, bottom: 0.0 },
                min_height: 16.0,
            },
        }
    }
}

impl BannerStyle {
    fn new(background: Color, border: Color) -> BannerStyle {
        BannerStyle {
            colors: BannerColors { background, border },
            metrics: BannerMetrics { padding: Padding { start: 12.0, top: 12.0, end: 12.0, bottom: 12.0 }, border_width: 1.0, corner_size: 8.0 },
        }
    }
}

impl BadgeStyles {
    /// `BadgeStyles.light()`, from Int UI's badge colour factories.
    pub fn light(p: &Palette) -> BadgeStyles {
        let disabled = (with_alpha(p.gray(6), 0x1F), p.gray(8));
        let secondary = |c: Color| with_alpha(c, 0x29);
        BadgeStyles {
            blue: BadgeStyle::new(p.blue(4), p.gray(14), disabled),
            blue_secondary: BadgeStyle::new(secondary(p.blue(4)), p.blue(1), disabled),
            green: BadgeStyle::new(p.green(4), p.gray(14), disabled),
            green_secondary: BadgeStyle::new(secondary(p.green(4)), p.green(1), disabled),
            purple_secondary: BadgeStyle::new(secondary(p.purple(4)), p.purple(1), disabled),
            gray_secondary: BadgeStyle::new(with_alpha(p.gray(6), 0x1F), p.gray(6), disabled),
        }
    }
    /// `BadgeStyles.dark()`, from Int UI's badge colour factories.
    pub fn dark(p: &Palette) -> BadgeStyles {
        let disabled = (with_alpha(p.gray(10), 0x33), p.gray(8));
        let secondary = |c: Color| with_alpha(c, 0xCC);
        BadgeStyles {
            blue: BadgeStyle::new(p.blue(8), p.gray(1), disabled),
            blue_secondary: BadgeStyle::new(secondary(p.blue(3)), p.blue(12), disabled),
            green: BadgeStyle::new(p.green(6), p.gray(1), disabled),
            green_secondary: BadgeStyle::new(secondary(p.green(4)), p.green(12), disabled),
            purple_secondary: BadgeStyle::new(secondary(p.purple(5)), p.purple(12), disabled),
            gray_secondary: BadgeStyle::new(with_alpha(p.gray(10), 0x33), p.gray(10), disabled),
        }
    }
}

impl BannerStyles {
    /// `DefaultBannerStyles.light()` and `InlineBannerStyles.light()`, which are the same in Int UI.
    pub fn light(p: &Palette) -> BannerStyles {
        BannerStyles {
            information: BannerStyle::new(p.blue(13), p.blue(10)),
            success: BannerStyle::new(p.green(11), p.green(9)),
            warning: BannerStyle::new(p.yellow(10), p.yellow(6)),
            error: BannerStyle::new(p.red(12), p.red(9)),
        }
    }
    /// `DefaultBannerStyles.dark()` and `InlineBannerStyles.dark()`.
    pub fn dark(p: &Palette) -> BannerStyles {
        BannerStyles {
            information: BannerStyle::new(p.blue(1), p.blue(3)),
            success: BannerStyle::new(p.green(1), p.green(3)),
            warning: BannerStyle::new(p.yellow(1), p.yellow(2)),
            error: BannerStyle::new(p.red(1), p.red(3)),
        }
    }
}

impl CircularProgressStyle {
    /// `CircularProgressStyle.light()`: 125 ms a frame, and Jewel's `0xFFA8ADBD`, the palette's gray 8.
    pub fn light(p: &Palette) -> CircularProgressStyle { CircularProgressStyle { frame_time: 125, color: p.gray(8) } }
    /// `CircularProgressStyle.dark()`: 125 ms a frame, and Jewel's `0xFF6F737A`, the palette's gray 7.
    pub fn dark(p: &Palette) -> CircularProgressStyle { CircularProgressStyle { frame_time: 125, color: p.gray(7) } }
}

impl HorizontalProgressBarStyle {
    fn new(colors: HorizontalProgressBarColors) -> HorizontalProgressBarStyle {
        HorizontalProgressBarStyle {
            colors,
            metrics: HorizontalProgressBarMetrics { corner_size: CornerSize::Percent(100.0), min_height: 4.0, indeterminate_highlight_width: 140.0 },
            indeterminate_cycle_duration: 800,
        }
    }
    /// `HorizontalProgressBarStyle.light()`.
    pub fn light(p: &Palette) -> HorizontalProgressBarStyle {
        HorizontalProgressBarStyle::new(HorizontalProgressBarColors {
            track: p.gray(11), progress: p.blue(4), indeterminate_base: p.blue(9), indeterminate_highlight: p.blue(4),
        })
    }
    /// `HorizontalProgressBarStyle.dark()`.
    pub fn dark(p: &Palette) -> HorizontalProgressBarStyle {
        HorizontalProgressBarStyle::new(HorizontalProgressBarColors {
            track: p.gray(4), progress: p.blue(7), indeterminate_base: p.blue(9), indeterminate_highlight: p.blue(5),
        })
    }
}

impl IconButtonMetrics {
    /// `IconButtonMetrics.defaults()`.
    pub fn defaults() -> IconButtonMetrics {
        IconButtonMetrics { corner_size: 4.0, border_width: 1.0, padding: Padding::all(0.0), min_size: Size::new(24.0, 24.0) }
    }
}

/// A colour written as `#RRGGBBAA`, for the Int UI values that are not palette colours.
fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

impl SegmentedControlStyle {
    /// `SegmentedControlStyle.light()` in `IntUiSegmentedControlStyling.kt`.
    pub fn light(p: &Palette) -> SegmentedControlStyle {
        SegmentedControlStyle::new(p.gray(9), p.gray(11), Color::TRANSPARENT)
    }
    /// `SegmentedControlStyle.dark()` in `IntUiSegmentedControlStyling.kt`.
    pub fn dark(p: &Palette) -> SegmentedControlStyle {
        SegmentedControlStyle::new(p.gray(5), p.gray(4), p.gray(2))
    }
    fn new(border: Color, border_disabled: Color, border_focused: Color) -> SegmentedControlStyle {
        SegmentedControlStyle {
            colors: SegmentedControlColors { border, border_disabled, border_pressed: border, border_hovered: border, border_focused },
            metrics: SegmentedControlMetrics { corner_size: CornerSize::Dp(3.0), border_width: 1.0 },
        }
    }
}

impl SliderStyle {
    /// `SliderStyle.light()` in `IntUiSliderStyling.kt`.
    pub fn light(p: &Palette) -> SliderStyle {
        SliderStyle::new(SliderColors {
            track: p.gray(10), track_filled: p.blue(6), track_disabled: p.gray(12), track_filled_disabled: p.gray(11),
            step_marker: p.gray(10),
            thumb_fill: p.gray(14), thumb_fill_disabled: p.gray(14), thumb_fill_focused: p.gray(14), thumb_fill_pressed: p.gray(14),
            thumb_fill_hovered: p.gray(14),
            thumb_border: p.gray(8), thumb_border_focused: p.blue(4), thumb_border_disabled: p.gray(11), thumb_border_pressed: p.gray(7),
            thumb_border_hovered: p.gray(9),
        })
    }
    /// `SliderStyle.dark()` in `IntUiSliderStyling.kt`.
    pub fn dark(p: &Palette) -> SliderStyle {
        SliderStyle::new(SliderColors {
            track: p.gray(4), track_filled: p.blue(7), track_disabled: p.gray(3), track_filled_disabled: p.gray(4),
            step_marker: p.gray(4),
            thumb_fill: p.gray(2), thumb_fill_disabled: p.gray(3), thumb_fill_focused: p.gray(2), thumb_fill_pressed: p.gray(2),
            thumb_fill_hovered: p.gray(2),
            thumb_border: p.gray(7), thumb_border_focused: p.blue(6), thumb_border_disabled: p.gray(5), thumb_border_pressed: p.gray(8),
            thumb_border_hovered: p.gray(9),
        })
    }
    fn new(colors: SliderColors) -> SliderStyle {
        SliderStyle {
            colors,
            metrics: SliderMetrics {
                track_height: 4.0, thumb_size: Size { width: 14.0, height: 14.0 }, thumb_border_width: 1.0,
                step_line_height: 8.0, step_line_width: 1.0, track_to_step_spacing: 11.0,
            },
            thumb_shape: RoundedShape::all(CornerSize::Percent(50.0)),
        }
    }
}

impl SliderColors {
    /// `SliderColors.thumbFillFor`: Jewel's `chooseValue` (disabled, pressed, hovered, focused, at rest).
    pub fn thumb_fill_for(&self, s: ComponentState) -> Color {
        s.choose(self.thumb_fill, self.thumb_fill_disabled, self.thumb_fill_focused, self.thumb_fill_pressed, self.thumb_fill_hovered, self.thumb_fill)
    }
    /// `SliderColors.thumbBorderFor`, with the same rule.
    pub fn thumb_border_for(&self, s: ComponentState) -> Color {
        s.choose(self.thumb_border, self.thumb_border_disabled, self.thumb_border_focused, self.thumb_border_pressed, self.thumb_border_hovered,
                 self.thumb_border)
    }
}

impl SegmentedControlColors {
    /// `SegmentedControlColors.borderFor`: the focused border while the control has focus and is
    /// enabled, otherwise Jewel's `chooseValue` of the rest (disabled, pressed, hovered, at rest).
    pub fn border_for(&self, s: ComponentState) -> Color {
        if s.focused && s.enabled { self.border_focused }
        else { s.choose(self.border, self.border_disabled, self.border, self.border_pressed, self.border_hovered, self.border) }
    }
}

impl SegmentedControlButtonStyle {
    /// `SegmentedControlButtonStyle.light()` in `IntUiSegmentedControlButtonStyling.kt`.
    pub fn light(p: &Palette) -> SegmentedControlButtonStyle {
        SegmentedControlButtonStyle::new(SegmentedControlButtonColors {
            background: Color::TRANSPARENT, background_pressed: p.gray(14), background_hovered: hex("#00000012"),
            background_selected: p.gray(14), background_selected_focused: p.blue(11), content: p.gray(1), content_disabled: p.gray(8),
            border: Color::TRANSPARENT, border_selected: p.gray(8), border_selected_disabled: p.gray(9), border_selected_focused: p.gray(14),
        })
    }
    /// `SegmentedControlButtonStyle.dark()` in `IntUiSegmentedControlButtonStyling.kt`.
    pub fn dark(p: &Palette) -> SegmentedControlButtonStyle {
        SegmentedControlButtonStyle::new(SegmentedControlButtonColors {
            background: Color::TRANSPARENT, background_pressed: p.gray(3), background_hovered: hex("#FFFFFF17"),
            background_selected: p.gray(3), background_selected_focused: p.blue(3), content: p.gray(12), content_disabled: p.gray(8),
            border: Color::TRANSPARENT, border_selected: p.gray(7), border_selected_disabled: p.gray(4), border_selected_focused: p.gray(2),
        })
    }
    fn new(colors: SegmentedControlButtonColors) -> SegmentedControlButtonStyle {
        SegmentedControlButtonStyle {
            colors,
            metrics: SegmentedControlButtonMetrics {
                corner_size: CornerSize::Dp(3.0), segmented_button_padding: Padding::hv(12.0, 6.0),
                min_size: MinSize { width: None, height: Some(22.0) }, border_width: 1.0,
            },
        }
    }
}

impl SegmentedControlButtonColors {
    /// `SegmentedControlButtonColors.backgroundFor(state, isFocused)`, where `control_focused` is
    /// whether the whole control has focus: disabled keeps the background at rest; otherwise selected
    /// in a focused control, selected, pressed, hovered, then at rest.
    pub fn background_for(&self, s: ComponentState, control_focused: bool) -> Color {
        if !s.enabled { self.background }
        else if s.selected && control_focused { self.background_selected_focused }
        else if s.selected { self.background_selected }
        else if s.pressed { self.background_pressed }
        else if s.hovered { self.background_hovered }
        else { self.background }
    }
    /// `SegmentedControlButtonColors.borderFor(state, isFocused)`: an unselected button has the
    /// border at rest; a selected one the disabled, focused-control or plain selected border.
    pub fn border_for(&self, s: ComponentState, control_focused: bool) -> Color {
        if !s.selected { self.border }
        else if !s.enabled { self.border_selected_disabled }
        else if control_focused { self.border_selected_focused }
        else { self.border_selected }
    }
    /// `SegmentedControlButtonColors.contentFor`.
    pub fn content_for(&self, s: ComponentState) -> Color { if s.enabled { self.content } else { self.content_disabled } }
}

impl ChipStyle {
    /// `ChipStyle.light()` in `IntUiChipStyling.kt`.
    pub fn light(p: &Palette) -> ChipStyle {
        ChipStyle { colors: ChipColors::int_ui(p.gray(14), p.gray(12), p.gray(11), p.gray(13), p.gray(9), p.gray(11), p.gray(8),
                                               p.gray(7), p.blue(4), p.gray(1), p.gray(8)),
                    metrics: ChipMetrics::defaults() }
    }
    /// `ChipStyle.dark()` in `IntUiChipStyling.kt`.
    pub fn dark(p: &Palette) -> ChipStyle {
        ChipStyle { colors: ChipColors::int_ui(p.gray(2), p.gray(4), p.gray(5), p.gray(3), p.gray(5), p.gray(6), p.gray(7),
                                               p.gray(7), p.blue(6), p.gray(12), p.gray(8)),
                    metrics: ChipMetrics::defaults() }
    }
}

impl ChipMetrics {
    /// `ChipMetrics.defaults()`: a pill (100% corners), 12 x 8 dp of padding, a 1 dp border that is
    /// 2 dp when selected, and a 72 x 28 dp minimum.
    pub fn defaults() -> ChipMetrics {
        ChipMetrics { corner_size: CornerSize::Percent(100.0), padding: Padding::hv(12.0, 8.0), border_width: 1.0,
                      border_width_selected: 2.0, min_size: Size::new(72.0, 28.0) }
    }
}

impl ChipColors {
    /// The Int UI factories' shape: focus and hover keep the background and content at rest, a press
    /// darkens the background, the border shows each state, and a selected chip has its own
    /// background and the accent border in every enabled state.
    #[allow(clippy::too_many_arguments)]
    fn int_ui(background: Color, background_disabled: Color, background_pressed: Color, background_selected: Color,
              border: Color, border_disabled: Color, border_hovered: Color, border_pressed: Color, accent: Color,
              content: Color, content_disabled: Color) -> ChipColors {
        ChipColors {
            background, background_disabled, background_focused: background, background_pressed, background_hovered: background,
            background_selected, background_selected_disabled: background_disabled, background_selected_pressed: background_pressed,
            background_selected_focused: background_selected, background_selected_hovered: background_selected,
            content, content_disabled, content_focused: content, content_pressed: content, content_hovered: content,
            content_selected: content, content_selected_disabled: content_disabled, content_selected_pressed: content,
            content_selected_focused: content, content_selected_hovered: content,
            border, border_disabled, border_focused: accent, border_pressed, border_hovered,
            border_selected: accent, border_selected_disabled: border_disabled, border_selected_pressed: accent,
            border_selected_focused: accent, border_selected_hovered: accent,
        }
    }

    /// The rule of `ChipColors.backgroundFor`, `contentFor` and `borderFor`: a selected chip picks
    /// from the selected values, any other from the plain ones, each by disabled, pressed, focused,
    /// hovered, then at rest. Focus comes before hover here.
    #[allow(clippy::too_many_arguments)]
    fn pick(s: ComponentState, normal: Color, disabled: Color, pressed: Color, focused: Color, hovered: Color,
            sel: Color, sel_disabled: Color, sel_pressed: Color, sel_focused: Color, sel_hovered: Color) -> Color {
        let (n, d, p, f, h) = if s.selected { (sel, sel_disabled, sel_pressed, sel_focused, sel_hovered) } else { (normal, disabled, pressed, focused, hovered) };
        if !s.enabled { d } else if s.pressed { p } else if s.focused { f } else if s.hovered { h } else { n }
    }
    /// `ChipColors.backgroundFor`.
    pub fn background_for(&self, s: ComponentState) -> Color {
        Self::pick(s, self.background, self.background_disabled, self.background_pressed, self.background_focused, self.background_hovered,
            self.background_selected, self.background_selected_disabled, self.background_selected_pressed,
            self.background_selected_focused, self.background_selected_hovered)
    }
    /// `ChipColors.contentFor`.
    pub fn content_for(&self, s: ComponentState) -> Color {
        Self::pick(s, self.content, self.content_disabled, self.content_pressed, self.content_focused, self.content_hovered,
            self.content_selected, self.content_selected_disabled, self.content_selected_pressed,
            self.content_selected_focused, self.content_selected_hovered)
    }
    /// `ChipColors.borderFor`.
    pub fn border_for(&self, s: ComponentState) -> Color {
        Self::pick(s, self.border, self.border_disabled, self.border_pressed, self.border_focused, self.border_hovered,
            self.border_selected, self.border_selected_disabled, self.border_selected_pressed,
            self.border_selected_focused, self.border_selected_hovered)
    }
}

impl IconButtonStyle {
    /// `IconButtonStyle.light()` in `IntUiIconButtonStyling.kt`.
    pub fn light(p: &Palette) -> IconButtonStyle {
        IconButtonStyle { colors: IconButtonColors::light(p), metrics: IconButtonMetrics::defaults() }
    }
    /// `IconButtonStyle.dark()` in `IntUiIconButtonStyling.kt`.
    pub fn dark(p: &Palette) -> IconButtonStyle {
        IconButtonStyle { colors: IconButtonColors::dark(p), metrics: IconButtonMetrics::defaults() }
    }
}

impl IconButtonColors {
    /// `IconButtonColors.light()`: hover and focus in gray 12, press and selection in gray 11, the
    /// activated selection in blue 4 with a white foreground. At rest and disabled, no fill or border.
    pub fn light(p: &Palette) -> IconButtonColors {
        IconButtonColors::filled(p.gray(14), p.gray(12), p.gray(11), p.blue(4))
    }
    /// `IconButtonColors.dark()`: as `light`, with gray 3, gray 5 and blue 6.
    pub fn dark(p: &Palette) -> IconButtonColors {
        IconButtonColors::filled(p.gray(14), p.gray(3), p.gray(5), p.blue(6))
    }
    /// The Int UI factories' shape: each border has the colour of its background.
    fn filled(foreground_selected_activated: Color, hovered: Color, pressed: Color, selected_activated: Color) -> IconButtonColors {
        IconButtonColors {
            foreground_selected_activated: Some(foreground_selected_activated),
            background: None, background_disabled: None, background_selected: Some(pressed),
            background_selected_activated: Some(selected_activated), background_focused: Some(hovered),
            background_pressed: Some(pressed), background_hovered: Some(hovered),
            border: None, border_disabled: None, border_selected: Some(pressed),
            border_selected_activated: Some(selected_activated), border_focused: Some(hovered),
            border_pressed: Some(pressed), border_hovered: Some(hovered),
        }
    }
    /// `IconButtonColors.backgroundFor`: disabled, pressed, hovered, focused, then at rest. `None`
    /// draws no fill.
    pub fn background_for(&self, s: ComponentState) -> Option<Color> {
        s.choose(self.background, self.background_disabled, self.background_focused, self.background_pressed,
            self.background_hovered, self.background)
    }
    /// `IconButtonColors.borderFor`: disabled, focused, pressed, hovered, then at rest. `None` draws
    /// no border.
    pub fn border_for(&self, s: ComponentState) -> Option<Color> {
        s.choose_border(self.border, self.border_disabled, self.border_focused, self.border_pressed, self.border_hovered)
    }
    /// `IconButtonColors.selectableBackgroundFor` and `toggleableBackgroundFor`, with `s.selected`
    /// standing for the toggle being on: disabled, selected and active, selected, pressed, hovered,
    /// focused, then at rest.
    pub fn selectable_background_for(&self, s: ComponentState) -> Option<Color> {
        if !s.enabled { self.background_disabled }
        else if s.selected && s.active { self.background_selected_activated }
        else if s.selected { self.background_selected }
        else { self.background_for(s) }
    }
    /// `IconButtonColors.selectableBorderFor` and `toggleableBorderFor`: disabled, selected and
    /// active, selected, focused, pressed, hovered, then at rest.
    pub fn selectable_border_for(&self, s: ComponentState) -> Option<Color> {
        if !s.enabled { self.border_disabled }
        else if s.selected && s.active { self.border_selected_activated }
        else if s.selected { self.border_selected }
        else { self.border_for(s) }
    }
    /// `IconButtonColors.selectableForegroundFor` and `toggleableForegroundFor`, with `s.selected`
    /// standing for the toggle being on: the selected-and-activated foreground when selected and
    /// active, otherwise unspecified (`None`). The icon action buttons stroke their icon with it.
    pub fn selectable_foreground_for(&self, s: ComponentState) -> Option<Color> {
        if s.selected && s.active { self.foreground_selected_activated } else { None }
    }
    /// Every colour unspecified except the selected-and-activated foreground.
    pub fn transparent(foreground_selected_activated: Option<Color>) -> IconButtonColors {
        IconButtonColors {
            foreground_selected_activated,
            background: None, background_disabled: None, background_selected: None, background_selected_activated: None,
            background_focused: None, background_pressed: None, background_hovered: None,
            border: None, border_disabled: None, border_selected: None, border_selected_activated: None, border_focused: None,
            border_pressed: None, border_hovered: None,
        }
    }
}

impl TextFieldColors {
    #[allow(clippy::too_many_arguments)]
    fn new(background: Color, content: Color, content_disabled: Color, border: Color, border_disabled: Color,
           border_focused: Color, placeholder: Color) -> TextFieldColors {
        TextFieldColors {
            background, background_disabled: None, background_focused: background, background_pressed: background,
            background_hovered: background,
            content, content_disabled, content_focused: content, content_pressed: content, content_hovered: content,
            border, border_disabled, border_focused, border_pressed: border, border_hovered: border,
            caret: content, caret_disabled: content, caret_focused: content, caret_pressed: content, caret_hovered: content,
            placeholder,
        }
    }
    /// `TextFieldColors.light()`.
    pub fn light(p: &Palette) -> TextFieldColors {
        TextFieldColors::new(p.gray(14), p.gray(1), p.gray(8), p.gray(9), p.gray(11), p.blue(4), p.gray(8))
    }
    /// `TextFieldColors.dark()`.
    pub fn dark(p: &Palette) -> TextFieldColors {
        TextFieldColors::new(p.gray(2), p.gray(12), p.gray(7), p.gray(5), p.gray(5), p.blue(6), p.gray(7))
    }
}

impl TextFieldColors {
    /// `InputFieldColors.backgroundFor`. `None` (an unspecified disabled background) is for the
    /// caller to resolve.
    pub fn background_for(&self, s: ComponentState) -> Option<Color> {
        s.choose(Some(self.background), self.background_disabled, Some(self.background_focused), Some(self.background_pressed),
            Some(self.background_hovered), Some(self.background))
    }
    /// `InputFieldColors.contentFor`.
    pub fn content_for(&self, s: ComponentState) -> Color {
        s.choose(self.content, self.content_disabled, self.content_focused, self.content_pressed, self.content_hovered, self.content)
    }
    /// `InputFieldColors.borderFor`. Unlike buttons, a text field uses the first rule here.
    pub fn border_for(&self, s: ComponentState) -> Color {
        s.choose(self.border, self.border_disabled, self.border_focused, self.border_pressed, self.border_hovered, self.border)
    }
    /// `InputFieldColors.caretFor`.
    pub fn caret_for(&self, s: ComponentState) -> Color {
        s.choose(self.caret, self.caret_disabled, self.caret_focused, self.caret_pressed, self.caret_hovered, self.caret)
    }
}

impl TextFieldStyle {
    fn new(p: &Palette, colors: TextFieldColors) -> TextFieldStyle {
        TextFieldStyle {
            colors,
            metrics: TextFieldMetrics { corner_size: 4.0, content_padding: Padding::hv(9.0, 0.0), min_size: Size::new(144.0, 28.0),
                border_width: 1.0 },
            // Jewel clears every background of the field's icon button; borders follow them.
            icon_button_style: IconButtonStyle { colors: IconButtonColors::transparent(Some(p.gray(14))),
                metrics: IconButtonMetrics::defaults() },
        }
    }
    /// `TextFieldStyle.light()`.
    pub fn light(p: &Palette) -> TextFieldStyle { TextFieldStyle::new(p, TextFieldColors::light(p)) }
    /// `TextFieldStyle.dark()`.
    pub fn dark(p: &Palette) -> TextFieldStyle { TextFieldStyle::new(p, TextFieldColors::dark(p)) }
}

impl TextAreaStyle {
    /// `IntUiTextAreaStyling.kt`: the text field's colours, and its metrics with a padding of 5 by 4.
    fn new(colors: TextFieldColors) -> TextAreaStyle {
        TextAreaStyle {
            colors,
            metrics: TextFieldMetrics { corner_size: 4.0, content_padding: Padding::hv(5.0, 4.0), min_size: Size::new(144.0, 28.0),
                border_width: 1.0 },
        }
    }
    /// `TextAreaStyle.light()`.
    pub fn light(p: &Palette) -> TextAreaStyle { TextAreaStyle::new(TextFieldColors::light(p)) }
    /// `TextAreaStyle.dark()`.
    pub fn dark(p: &Palette) -> TextAreaStyle { TextAreaStyle::new(TextFieldColors::dark(p)) }
}
