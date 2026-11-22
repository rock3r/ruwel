//! What a labelled component hands its content slot (#440): Jewel's components give their content
//! the colour and the text style of their state through `LocalContentColor` and `LocalTextStyle`,
//! and Rune has no inherited colour, so a slot is a function of a [`Content`]. The text functions
//! (`button`, ...) are a slot that shows the label with [`Content::text`].
use super::Theme;
use super::interaction::ComponentState;
use rune::{Color, El, TextStyle, text};

/// The content colour and the text style a component gives its content in its current state, the
/// state itself, and the theme, for content that picks other tokens.
#[derive(Clone, Copy, Debug)]
pub struct Content<'a> {
    /// The content colour for the state, as `LocalContentColor` gives it.
    pub color: Color,
    /// The text style, as `LocalTextStyle` gives it: the theme's body text.
    pub font: TextStyle,
    pub state: ComponentState,
    pub theme: &'a Theme,
}

impl Content<'_> {
    /// A one-line label in the content's colour and text style, as the component's text function
    /// draws its label.
    pub fn text(&self, label: impl Into<String>) -> El {
        text(label.into()).font(self.font).rounded_lines().trim_lines().color(self.color)
    }
}
