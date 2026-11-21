//! The on/off button's style: Jewel 0.43's `OnOffButtonStyling.kt` and the standalone
//! `IntUiOnOffButtonStyling.kt`. Light and dark share the style: the theme's `toggle-*` colours
//! recolour the images (`icons::theme_data`).
use super::tokens::{IconKey, Size, tokens};

tokens! {
    /// Jewel's `OnOffButtonMetrics`: the button's size, focus ring area included.
    pub struct OnOffButtonMetrics { size: Size }
    /// Jewel's `OnOffButtonIcons`: the base image, to which the button adds `On` or `Off` and its
    /// state.
    pub struct OnOffButtonIcons { on_off_button: IconKey }
    /// Jewel's `OnOffButtonStyle`.
    pub struct OnOffButtonStyle { metrics: OnOffButtonMetrics, icons: OnOffButtonIcons }
}

impl OnOffButtonStyle {
    /// `OnOffButtonStyle.light()` and `OnOffButtonStyle.dark()`, which are the same: the size of
    /// the IntelliJ Platform `toggle*.svg` images (`OnOffButtonMetrics.default()`) and their base
    /// path (`OnOffButtonIcons.default()`).
    pub fn int_ui() -> OnOffButtonStyle {
        OnOffButtonStyle {
            metrics: OnOffButtonMetrics { size: Size::new(32.0, 22.0) },
            icons: OnOffButtonIcons { on_off_button: IconKey::same("com/intellij/ide/ui/laf/icons/toggle.svg") },
        }
    }
}
