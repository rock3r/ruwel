//! Tab styles: Jewel's `IntUiTabStyling.kt`, for the default tab strip and the editor tab strip.
//!
//! Jewel's `TabStyle` also holds the tab strip's scrollbar style, which follows the host's
//! settings; Ruwel keeps that in `theme.scrollbar.tab_strip` (see [`super::scrollbar`]).
use super::palette::Palette;
use super::tokens::{IconKey, Padding, tokens};
use crate::ruwel::interaction::ComponentState;
use rune::Color;

tokens! {
    /// Jewel's `TabColors`. `None` is `Color.Unspecified`: the background draws nothing, and the
    /// content takes the content colour around the tab strip.
    pub struct TabColors {
        background: Option<Color>, background_disabled: Option<Color>, background_pressed: Option<Color>,
        background_hovered: Option<Color>, background_selected: Option<Color>,
        content: Option<Color>, content_disabled: Option<Color>, content_pressed: Option<Color>,
        content_hovered: Option<Color>, content_selected: Option<Color>,
        underline: Option<Color>, underline_disabled: Option<Color>, underline_pressed: Option<Color>,
        underline_hovered: Option<Color>, underline_selected: Option<Color>,
    }
    /// Jewel's `TabMetrics`.
    pub struct TabMetrics { underline_thickness: f32, tab_padding: Padding, tab_height: f32, tab_content_spacing: f32, close_content_gap: f32 }
    /// Jewel's `TabIcons`.
    pub struct TabIcons { close: IconKey }
    /// Jewel's `TabContentAlpha`: the opacity of a tab's icon and content in each state.
    pub struct TabContentAlpha {
        icon_normal: f32, icon_disabled: f32, icon_pressed: f32, icon_hovered: f32, icon_selected: f32,
        content_normal: f32, content_disabled: f32, content_pressed: f32, content_hovered: f32, content_selected: f32,
    }
    /// Jewel's `TabStyle`, without its scrollbar style.
    pub struct TabStyle { colors: TabColors, metrics: TabMetrics, icons: TabIcons, content_alpha: TabContentAlpha }
    /// `JewelTheme.defaultTabStyle` and `JewelTheme.editorTabStyle`.
    pub struct TabStyles { default: TabStyle, editor: TabStyle }
}

impl TabColors {
    /// Jewel's `backgroundFor`: disabled, pressed, hovered, then the rest. An active strip and a
    /// selected tab keep the normal background in every Int UI style.
    pub fn background_for(&self, st: ComponentState) -> Option<Color> {
        if !st.enabled { self.background_disabled }
        else if st.pressed { self.background_pressed }
        else if st.hovered { self.background_hovered }
        else if st.active { self.background }
        else if st.selected { self.background_selected }
        else { self.background }
    }
    /// Jewel's `contentFor`: selected first, then the state.
    pub fn content_for(&self, st: ComponentState) -> Option<Color> {
        if st.selected { self.content_selected } else { st.choose(self.content, self.content_disabled, self.content, self.content_pressed, self.content_hovered, self.content) }
    }
    /// Jewel's `underlineFor`: selected first, then the state.
    pub fn underline_for(&self, st: ComponentState) -> Option<Color> {
        if st.selected { self.underline_selected } else { st.choose(self.underline, self.underline_disabled, self.underline, self.underline_pressed, self.underline_hovered, self.underline) }
    }
}

impl TabContentAlpha {
    /// Jewel's `iconFor`.
    pub fn icon_for(&self, st: ComponentState) -> f32 {
        if st.selected { self.icon_selected } else { st.choose(self.icon_normal, self.icon_disabled, self.icon_normal, self.icon_pressed, self.icon_hovered, self.icon_normal) }
    }
    /// Jewel's `contentFor`.
    pub fn content_for(&self, st: ComponentState) -> f32 {
        if st.selected { self.content_selected } else { st.choose(self.content_normal, self.content_disabled, self.content_normal, self.content_pressed, self.content_hovered, self.content_normal) }
    }
    /// `TabContentAlpha.default()`: everything opaque.
    fn default_alpha() -> TabContentAlpha { TabContentAlpha::uniform(1.0, 1.0, 1.0, 1.0) }
    /// `TabContentAlpha.editor()`: a resting tab's icon at 0.7 and content at 0.9, opaque otherwise.
    fn editor() -> TabContentAlpha { TabContentAlpha::uniform(0.7, 1.0, 0.9, 1.0) }
    fn uniform(icon_rest: f32, icon_on: f32, content_rest: f32, content_on: f32) -> TabContentAlpha {
        TabContentAlpha {
            icon_normal: icon_rest, icon_disabled: icon_rest, icon_pressed: icon_on, icon_hovered: icon_on, icon_selected: icon_on,
            content_normal: content_rest, content_disabled: content_rest, content_pressed: content_on, content_hovered: content_on, content_selected: content_on,
        }
    }
}

impl TabColors {
    /// Jewel's tab colours: `background` at rest, `hovered` under the pointer and pressed, and
    /// `content` for the content; the underline only when selected.
    fn new(background: Option<Color>, hovered: Option<Color>, content: Option<Color>, underline_selected: Color) -> TabColors {
        TabColors {
            background, background_disabled: background, background_pressed: hovered, background_hovered: hovered, background_selected: background,
            content, content_disabled: content, content_pressed: content, content_hovered: content, content_selected: content,
            underline: None, underline_disabled: None, underline_pressed: None, underline_hovered: None, underline_selected: Some(underline_selected),
        }
    }
}

impl TabStyles {
    pub fn light(p: &Palette) -> TabStyles {
        TabStyles {
            // `TabColors.Default.light()`.
            default: TabStyle::new(TabColors::new(Some(p.gray(14)), Some(p.gray(12)), Some(p.gray(1)), p.blue(4)), TabContentAlpha::default_alpha()),
            // `TabColors.Editor.light()`: a transparent background in every state.
            editor: TabStyle::new(TabColors::new(Some(transparent()), Some(transparent()), None, p.blue(4)), TabContentAlpha::editor()),
        }
    }
    pub fn dark(p: &Palette) -> TabStyles {
        TabStyles {
            // `TabColors.Default.dark()`.
            default: TabStyle::new(TabColors::new(None, Some(p.gray(4)), None, p.blue(6)), TabContentAlpha::default_alpha()),
            // `TabColors.Editor.dark()`.
            editor: TabStyle::new(TabColors::new(None, None, None, p.blue(6)), TabContentAlpha::editor()),
        }
    }
}

impl TabStyle {
    fn new(colors: TabColors, content_alpha: TabContentAlpha) -> TabStyle {
        TabStyle {
            colors,
            // `TabMetrics.defaults()`.
            metrics: TabMetrics {
                underline_thickness: 3.0, tab_padding: Padding { start: 8.0, top: 0.0, end: 8.0, bottom: 0.0 },
                tab_height: 40.0, tab_content_spacing: 4.0, close_content_gap: 8.0,
            },
            // `TabIcons.defaults()`: `AllIconsKeys.General.CloseSmall`.
            icons: TabIcons { close: IconKey::same("expui/general/closeSmall.svg") },
            content_alpha,
        }
    }
}

/// Compose's `Color.Transparent`: black with no alpha.
fn transparent() -> Color { rune::color::hex("#00000000").expect("valid hex") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Theme;

    fn state(selected: bool, hovered: bool, pressed: bool) -> ComponentState {
        ComponentState { enabled: true, hovered, pressed, focused: false, active: false, selected, indeterminate: false }
    }

    #[test]
    fn a_hovered_default_tab_darkens_and_only_the_selected_one_is_underlined() {
        let t = Theme::light();
        let c = &t.tab.default.colors;
        assert_eq!(c.background_for(state(false, false, false)), Some(t.palette.gray(14)));
        assert_eq!(c.background_for(state(true, true, false)), Some(t.palette.gray(12)));
        assert_eq!(c.underline_for(state(true, false, false)), Some(t.palette.blue(4)));
        assert_eq!(c.underline_for(state(false, true, true)), None);
    }

    #[test]
    fn editor_alpha_dims_a_resting_tab() {
        let a = &Theme::light().tab.editor.content_alpha;
        assert_eq!((a.content_for(state(false, false, false)), a.content_for(state(false, true, false)), a.content_for(state(true, false, false))), (0.9, 1.0, 1.0));
        assert_eq!(a.icon_for(state(false, false, false)), 0.7);
    }
}
