//! Text that wraps at its width, spaced as Compose spaces it (#267, #331).
//!
//! Compose trims the leading of a paragraph's first and last lines only (`LineHeightStyle`
//! `Trim.Both`), and Skia rounds every line to whole device pixels from metrics that aren't the
//! style's line height alone: Inter 13 on a 17 sp line is 32 px, then 35 px a line, then 34 px for
//! the last line at 2x, not 34 a line (`TextStyle::compose_lines` has the rule). Rune can't trim or
//! round a line box, so [`wrapping_text`] lays the text out with Compose's middle line as its line
//! height, and takes the difference off outside it: negative top and bottom margins pull its
//! neighbours in, while the glyphs draw where they are, unclipped. One line then takes Compose's
//! trimmed line, 15.5 pt for Inter 13, and five lines 85.5 pt, as Jewel measures them.
//!
//! The top margin is half of what comes off, rounded down to whole device pixels: with it, the
//! glyphs' rows are Jewel's, measured in the headless oracle's pixels at 2x (#331). Inter 13 on 17
//! takes 4 px off, 2 above, and the ink of a tooltip's two lines and of a menu item's wrapped text
//! starts and ends on Jewel's rows; Inter 12 on 15 (InfoText) takes 1 px off, 0 above, and its one
//! and three lines do too. A top margin a pixel larger or smaller moves every glyph by that pixel.
//! Rune draws text at whole device pixels, so the margin is rounded here rather than left to Rune.
//!
//! One line is the first and the last line at once, and Skia rounds it once, from the font's own
//! ascent and descent, so it isn't always the first and the last less a middle one. Where that
//! comes out a pixel short (Inter 13 on 17 at 1.5x: 24 + 25 − 25 = 24, but 28 + 29 − 30 = 27 at
//! 1.75x against 28), the text takes a minimum height that only one line is short of. Where it
//! comes out a pixel tall (Inter 12 on 15 at 2.5x), the margins follow the single line, which most
//! text is, and a paragraph of several lines is that pixel shorter than Compose's: Rune can't trim
//! a line box (anomalyco/rune#107), so no margins make both right.
use super::theme::{ComposeLines, TextStyle};
use rune::{El, text};

/// `label` in `style`, wrapping at the width its parent gives it, with Compose's line spacing at
/// `scale` (device pixels per point).
pub fn wrapping_text(style: &TextStyle, scale: f32, label: impl Into<String>) -> El {
    wrapping(style, scale, text(label.into()))
}

/// [`wrapping_text`] for a text element built already, such as `rune::rich` with its spans and
/// links: `style`'s font, wrapping, and Compose's line spacing at `scale`.
pub fn wrapping(style: &TextStyle, scale: f32, el: El) -> El {
    let Some(c) = style.compose_lines(scale) else {
        // A family whose metrics Ruwel does not know: the style's line height, trimmed evenly.
        let full = style.line_height;
        let trim = (full - style.rune_line_height()).max(0.0) / 2.0;
        let font = rune::TextStyle { line_height: full, ..style.to_rune() };
        return el.font(font).rounded_lines().wrap().mt(-trim).mb(-trim);
    };
    let (top, bottom, min) = margins(&c);
    let font = rune::TextStyle { line_height: c.middle / scale, ..style.to_rune() };
    let el = el.font(font).rounded_lines().wrap().mt(-top / scale).mb(-bottom / scale);
    match min { Some(h) => el.min_h(h / scale), None => el }
}

/// What [`wrapping_text`] takes off above and below a paragraph laid out with Compose's middle
/// line, in device pixels, and the text's minimum height, if it needs one: together, the margins make
/// it the first and the last line with middle ones between, or one line where that would make one
/// line too tall; above, half of them, rounded down. The minimum height raises one line, which is a
/// middle line before the margins, to Compose's, and no paragraph of more lines.
fn margins(c: &ComposeLines) -> (f32, f32, Option<f32>) {
    let one = c.first + c.last - c.middle;
    let trim = if one > c.single { c.middle - c.single } else { 2.0 * c.middle - c.first - c.last };
    let top = (trim / 2.0).floor();
    let min = (one < c.single).then_some(c.middle + c.single - one);
    (top, trim - top, min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Theme;

    /// The height of `n` lines in Rune, in device pixels: `n` middle lines, or the minimum height,
    /// less the margins.
    fn rune_height(c: &ComposeLines, n: f32) -> f32 {
        let (top, bottom, min) = margins(c);
        (n * c.middle).max(min.unwrap_or(0.0)) - top - bottom
    }

    /// Compose's height for `n` lines, from Skia's lines (`TextStyle::compose_lines`).
    fn compose_height(c: &ComposeLines, n: f32) -> f32 {
        if n == 1.0 { c.single } else { c.first + (n - 2.0) * c.middle + c.last }
    }

    /// Inter 13 on a 17 pt line at 2x: lines 35 px apart, a single line 31 px tall and five lines
    /// 171, as Compose lays them out, with 2 px off above; InfoText's Inter 12 on 15: three lines
    /// 89 px, 44.5 pt, with nothing off above (#331).
    #[test]
    fn the_margins_put_compose_s_lines_in_rune_s() {
        let t = Theme::light();
        let c = t.default_text_style.compose_lines(2.0).unwrap();
        assert_eq!([1.0, 2.0, 5.0].map(|n| rune_height(&c, n)), [31.0, 66.0, 171.0]);
        assert_eq!(margins(&c), (2.0, 2.0, None));
        let m = t.typography.medium.compose_lines(2.0).unwrap();
        assert_eq!((rune_height(&m, 3.0), margins(&m)), (89.0, (0.0, 1.0, None)));
    }

    /// Rune lays a wrapping text out at the heights the margins promise: one line and several of
    /// Inter 13 on 17 at 1.5x, 1.75x and 2x, as Compose's (one line takes the minimum height at
    /// 1.75x). The lines are counted with Rune's text measure at the box's width.
    #[test]
    fn rune_lays_one_line_and_several_out_at_compose_s_height() {
        struct St { words: &'static str }
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let t = Theme::light();
            rune::col().child(rune::col().key("box").w(80.0).child(wrapping_text(&t.default_text_style, cx.env().scale, s.words)))
        }
        let t = Theme::light();
        let lines = |words: &str| {
            let style = rune::TextStyle { line_height: 100.0, ..t.default_text_style.to_rune() };
            (rune::text::measure(words, &[], style, Some(80.0)).1 / 100.0).round()
        };
        for scale in [1.5, 1.75, 2.0] {
            let c = t.default_text_style.compose_lines(scale).unwrap();
            for words in ["Tab", "Tab moves to the next field"] {
                let mut rt = crate::ruwel::fonts::runtime(St { words }, v, (200.0, 200.0), rune::Env::new(false, scale));
                for _ in 0..10 { rt.frame(1.0 / 60.0); }
                let h = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("box")).expect("the box").rect[3];
                let n = lines(words);
                assert_eq!(h * scale, compose_height(&c, n), "{words:?}, {n} lines at {scale}x");
            }
        }
    }

    /// At every common scale, one line of the theme's wrapping styles is as tall as Compose's, and so
    /// are two and five lines, but where one line and several can't both be: Inter 12 on 15 at 2.5x,
    /// whose paragraphs are a pixel short.
    #[test]
    fn one_line_and_several_are_compose_s_at_every_scale() {
        let t = Theme::light();
        for (name, style) in [("default", &t.default_text_style), ("medium", &t.typography.medium)] {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
                let c = style.compose_lines(scale).unwrap();
                assert_eq!(rune_height(&c, 1.0), c.single, "{name} at {scale}x, one line");
                let short = if name == "medium" && scale == 2.5 { 1.0 } else { 0.0 };
                for n in [2.0, 5.0] {
                    assert_eq!(rune_height(&c, n), compose_height(&c, n) - short, "{name} at {scale}x, {n} lines");
                }
            }
        }
    }
}
