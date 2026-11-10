//! Divider (Jewel's `Divider.kt`, styled by `theme.divider`): a thin line that separates content,
//! horizontal or vertical.
//!
//! Jewel builds it from the caller's modifier, then a start padding of the start indent, then the
//! thickness across the line, then the line colour as a background. So the indent is space inside
//! the length the caller gives the divider, on its start side, for a vertical divider too, and it
//! is not coloured. Jewel hides the divider from accessibility tools; Ruwel's has no role or name.
use super::Theme;
use rune::{El, el, row};

/// Which way a divider runs, as Compose's `Orientation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation { Horizontal, Vertical }

/// A divider's look. `None` takes the theme's value, as Jewel's `Color.Unspecified` and
/// `Dp.Unspecified` defaults do.
#[derive(Clone, Copy, Debug, Default)]
pub struct DividerLook {
    pub color: Option<rune::Color>,
    pub thickness: Option<f32>,
    pub start_indent: Option<f32>,
}

/// A Jewel `Divider` running in `orientation`. Give it a length with `.w(...)` for a horizontal
/// divider or `.h(...)` for a vertical one, as Jewel's caller does with its modifier.
pub fn divider(t: &Theme, orientation: Orientation) -> El { divider_with(t, orientation, DividerLook::default()) }

/// A Jewel `Divider` with its own colour, thickness or start indent.
pub fn divider_with(t: &Theme, orientation: Orientation, look: DividerLook) -> El {
    let style = &t.divider;
    let thickness = look.thickness.unwrap_or(style.metrics.thickness);
    let color = look.color.unwrap_or(style.color);
    let indent = look.start_indent.unwrap_or(style.metrics.start_indent);
    let line = match orientation {
        Orientation::Horizontal => el().w_full().h(thickness),
        Orientation::Vertical => el().w(thickness).h_full(),
    }.fill(color);
    let outer = row();
    let outer = match orientation {
        Orientation::Horizontal => outer.h(thickness),
        Orientation::Vertical => outer.w(indent + thickness),
    };
    outer.pl(indent).child(line).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_divider_takes_the_themes_thickness_and_colour() {
        let t = Theme::light();
        assert_eq!(t.divider.metrics.thickness, 1.0);
        assert_eq!(t.divider.metrics.start_indent, 0.0);
        assert_eq!(t.divider.color, t.palette.gray(12));
        assert_eq!(Theme::dark().divider.color, Theme::dark().palette.gray(1));
    }
}
