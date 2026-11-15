//! Text that wraps at its width, spaced as Compose spaces it (#267, anomalyco/rune#107).
//!
//! Compose trims the leading of a paragraph's first and last lines only (`LineHeightStyle`
//! `Trim.Both`), and spaces the lines between by the style's full line height. Rune can't trim a
//! line box, so a single Ruwel line gets the trimmed height as its line box
//! (`TextStyle::rune_line_height`), and a wrapped paragraph laid out with that box spaces every line
//! too tightly: about 2 pt for each line after the first at Inter 13.
//!
//! [`wrapping_text`] lays the text out with the full line height instead, so its lines are spaced as
//! Compose's, and takes the trim off outside it: negative top and bottom margins, together the full
//! line height less the single line's box, pull its neighbours in, while the glyphs draw where they
//! are, unclipped. One line takes exactly the height it took before, and each line after it takes
//! the full line height, as in Compose: an InfoText of three lines is 15 + 15 + 14.5 = 44.5 pt, as
//! Jewel measures it.
use super::theme::TextStyle;
use rune::{El, text};

/// `label` in `style`, wrapping at the width its parent gives it, with Compose's line spacing.
pub fn wrapping_text(style: &TextStyle, label: impl Into<String>) -> El {
    let full = style.line_height;
    let trim = (full - style.rune_line_height()).max(0.0) / 2.0;
    let font = rune::TextStyle { line_height: full, ..style.to_rune() };
    text(label.into()).font(font).rounded_lines().wrap().mt(-trim).mb(-trim)
}

#[cfg(test)]
mod tests {
    use crate::ruwel::Theme;

    /// Inter 13 on a 17 pt line: one line keeps the 15.5 pt box of `rune_line_height`, so the
    /// margins take 0.75 pt off each side; Inter 12 on 15 pt takes 0.25.
    #[test]
    fn the_trim_is_the_full_line_less_the_single_line_box() {
        let t = Theme::light();
        let body = &t.default_text_style;
        assert_eq!((body.line_height, body.rune_line_height()), (17.0, 15.5));
        assert_eq!((t.typography.medium.line_height, t.typography.medium.rune_line_height()), (15.0, 14.5));
    }
}
