//! InfoText (Jewel's `InfoText.kt`): secondary text, in the theme's info text colour and the
//! `medium` typography (Inter 12 on a 15-point line in Int UI). It is plain text: no input, no
//! focus, and accessibility tools read it as text.
use super::Theme;
use rune::El;

/// A Jewel `InfoText` showing `label`. It wraps at the width its parent gives it.
pub fn info_text(t: &Theme, scale: f32, label: &str) -> El {
    // Jewel's Text wraps at its width by default (`softWrap = true`), with Compose's line spacing.
    super::wrapping::wrapping_text(&t.typography.medium, scale, label).color(t.global_colors.text.info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_text_takes_the_info_colour_and_the_medium_typography() {
        let t = Theme::light();
        assert_eq!(t.global_colors.text.info, t.palette.gray(7));
        assert_eq!(t.typography.medium.font_size, 12.0);
        assert_eq!(t.typography.medium.line_height, 15.0);
    }
}
