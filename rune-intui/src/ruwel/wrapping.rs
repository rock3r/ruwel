//! Text that wraps at its width, spaced as Compose spaces it (#267, #331).
//!
//! Compose trims the leading of a paragraph's first and last lines only (`LineHeightStyle`
//! `Trim.Both`), and Skia rounds every line to whole device pixels from metrics that aren't the
//! style's line height alone: Inter 13 on a 17 sp line is 32 px, then 35 px a line, then 34 px for
//! the last line at 2x, not 34 a line (`TextStyle::compose_lines` has the rule). Rune can trim a
//! text's first and last lines (`El::text_box_trim`), but it spaces every line by one line height and
//! can't round each line on its own, so [`wrapping_text`] doesn't trim: it lays the text out with
//! Compose's middle line as its line height, and takes the difference off outside it: negative top and bottom margins pull its
//! neighbours in, while the glyphs draw where they are, unclipped. One line then takes Compose's
//! trimmed line, 15.5 pt for Inter 13, and five lines 85.5 pt, as Jewel measures them.
//!
//! The top margin is what Rune's line puts over the font's ascent, so that the glyphs' rows are
//! Jewel's, measured in the headless oracle's pixels at 2x (#331, #595). Rune's line layout
//! (Parley) rounds the font's ascent and descent to whole pixels and floors the half of the
//! leading that goes above, and Skia draws a first line's glyphs the rounded ascent below its top.
//! Inter 13 on 17 takes 4 px off, 2 above; Inter 12 on 15 (InfoText) takes 1 px off, 0 above; and
//! Inter 11 on 14 (Small) takes 1 px off, all of it above: 28 px hold 21 and 5 px of glyphs, and
//! 1 px of leading goes on top. A top margin a pixel larger or smaller moves every glyph by that
//! pixel.
//!
//! One line is the first and the last line at once, and Skia rounds it once, from the font's own
//! ascent and descent, so it isn't always the first and the last less a middle one: a pixel short
//! for Inter 13 on 17 at 1.75x (28 + 29 − 30 = 27 against 28), a pixel tall for H1 at 2x
//! (54 + 56 − 56 = 54 against 53) and for Inter 12 on 15 at 2.5x. The margins make several lines
//! right, and one line takes Compose's height in layout (`El::one_line_height`), its glyphs where
//! they are, so both are Compose's (#595).
//!
//! A word that is too long for its line breaks where the line ends, as Compose breaks it (#851).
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
    let (Some(c), Some(extents)) = (style.compose_lines(scale), style.font_extents(scale)) else {
        // A family whose metrics Ruwel does not know: the style's line height, trimmed by Rune.
        return el.font(style.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).wrap_anywhere();
    };
    let (top, bottom, single) = margins(&c, extents);
    // The caret and the selection keep to a single line raised above a middle one.
    let min = single.filter(|&h| h > c.middle).unwrap_or(0.0);
    let font = rune::TextStyle { line_height: c.middle / scale, ..style.to_rune() };
    let el = el.font(font).rounded_lines().wrap_anywhere().mt(-top / scale).mb(-bottom / scale)
        .line_boxes(lift(&c, top) / scale, top / scale, bottom / scale, min / scale);
    // Compose's first baseline, which differs for one line and several: the margin above pulls
    // the text's top up by `top`, so it sits that much further below Rune's top.
    let el = match style.compose_first_baselines(scale) {
        Some((one, many)) => el.first_baselines((one + top) / scale, (many + top) / scale),
        None => el,
    };
    match single { Some(h) => el.one_line_height(h / scale), None => el }
}

/// [`wrapping`] for a text with boxes set in its lines (`El::inline`) centred on its letters:
/// `lines` is how many lines it takes, and `boxes` holds each box's line and height in points.
/// Skia grows a line whose ascent or descent a box passes (`TextStyle::compose_line_with_box`),
/// which only Compose's trimmed first and last lines do for a box no taller than a middle line.
/// Rune lays every line out as a middle one, which holds such a box already, so the margins give
/// back what Compose's lines grow by: the text is as tall as Compose's, and a box on the first line
/// moves the glyphs down by half of that line's growth, rounded down to whole device pixels, the
/// part its ascent takes (one of 3 px alone, of 2 px on a first line, for Got It's code at 2x).
/// A box taller than a middle line would grow Rune's line too; none is.
pub fn wrapping_boxed(style: &TextStyle, scale: f32, el: El, lines: usize, boxes: &[(usize, f32)]) -> El {
    let Some(b) = boxed_lines(style, scale, lines, boxes) else { return wrapping(style, scale, el) };
    let font = rune::TextStyle { line_height: b.middle / scale, ..style.to_rune() };
    el.font(font).rounded_lines().wrap_anywhere().mt(-b.top / scale).mb(-b.bottom / scale)
}

/// How far each of `boxes` (as [`wrapping_boxed`] takes them) must move down from where Rune's
/// line puts it, in points, to sit where Compose's does. Skia centres a box on its own line's
/// baseline, and Compose's lines have their baselines where Rune's even ones, a middle line each
/// less the margins, don't quite: the second of two lines of Inter 13 on 17 at 2x has its baseline
/// 0.33 px higher in Compose, which takes Got It's code box a device pixel higher (#349). Zero for
/// a family whose metrics Ruwel does not know.
pub fn boxed_shifts(style: &TextStyle, scale: f32, lines: usize, boxes: &[(usize, f32)]) -> Vec<f32> {
    let (Some(b), Some((ascent, descent))) = (boxed_lines(style, scale, lines, boxes), style.font_extents(scale)) else {
        return vec![0.0; boxes.len()];
    };
    // Rune puts a line's baseline half its leading below its top, plus the font's ascent.
    let rune_baseline = |i: usize| -b.top + i as f32 * b.middle + (b.middle - ascent - descent) / 2.0 + ascent;
    boxes.iter().map(|&(i, _)| (b.baselines.get(i).copied().unwrap_or(0.0) - rune_baseline(i)) / scale).collect()
}

/// The ascent and descent of a run in another font than its text's, and its line height, in device pixels.
#[derive(Clone, Copy)]
pub struct RunFont { ascent: f32, descent: f32, line: f32 }

impl RunFont {
    /// `style`'s font, or none for a family whose metrics Ruwel does not know.
    pub fn of(style: &TextStyle, scale: f32) -> Option<RunFont> {
        style.font_extents(scale).map(|(ascent, descent)| RunFont { ascent, descent, line: style.line_height * scale })
    }

    /// The font of an emoji in a text in `style`: Apple Color Emoji's `hhea` table. None on other systems,
    /// whose emoji fonts Ruwel does not know.
    pub fn emoji(style: &TextStyle, scale: f32) -> Option<RunFont> {
        let em = style.font_size * scale;
        cfg!(target_vendor = "apple").then_some(RunFont { ascent: em, descent: 0.3125 * em, line: style.line_height * scale })
    }

    /// The larger of `extents` and the run's own on a line, which Skia scales to the line height but where
    /// the first line's ascent and the last line's descent are cut.
    fn grow(&self, (over, under): (f32, f32), first: bool, last: bool) -> (f32, f32) {
        let stretch = self.line / (self.ascent + self.descent);
        (over.max(self.ascent * if first { 1.0 } else { stretch }), under.max(self.descent * if last { 1.0 } else { stretch }))
    }
}

/// How much taller Compose makes a paragraph with these `lines` in `style` because some of them hold runs
/// in other fonts, such as Markdown's inline code: in points, to add above and below the text.
///
/// Skia scales each run's ascent and descent to the line height, but not those the trims cut (the
/// first line's ascent and the last line's descent), and a line takes the largest of each. JetBrains
/// Mono 11.05 has less above the baseline than Inter 13 and more below it, so at 2x on a 17 sp line it
/// adds a pixel to a paragraph's first line, or to its only line, and nothing to the others. A run with
/// more above the baseline, such as an emoji, moves the first line's letters down. Zero for a family whose
/// metrics Ruwel does not know.
pub fn mixed_growth(style: &TextStyle, scale: f32, lines: &[LineText]) -> (f32, f32) {
    let (Some(c), Some((ascent, descent))) = (style.compose_lines(scale), style.font_extents(scale)) else { return (0.0, 0.0) };
    // A middle line's ascent over the font's own: how much the line height stretches the text.
    let Some((_, middle_ascent)) = style.compose_box_line(scale, false, false, 0.0) else { return (0.0, 0.0) };
    let stretch = middle_ascent / ascent;
    let mut top = 0.0;
    let growth = lines.iter().enumerate().filter(|(_, line)| line.runs().next().is_some()).map(|(i, line)| {
        let (first, last) = (i == 0, i + 1 == lines.len());
        let plain = match (first, last) { (true, true) => c.single, (true, false) => c.first, (false, true) => c.last, (false, false) => c.middle };
        let own = (if first { ascent } else { ascent * stretch }, if last { descent } else { descent * stretch });
        let (above, below) = line.runs().fold(own, |extents, run| run.grow(extents, first, last));
        if first { top = above.round() - ascent.round() }
        ((above + below).round() - plain).max(0.0)
    }).sum::<f32>();
    (top / scale, (growth - top) / scale)
}

/// What a line of a text with boxes has besides them.
#[derive(Clone, Copy, Default)]
pub struct LineText {
    /// Any text, a line break too.
    pub any: bool,
    /// Text other than a line break, a space too.
    pub text: bool,
    /// Text that shows.
    pub shown: bool,
    /// The font of the inline code on the line, if any.
    pub code: Option<RunFont>,
    /// The font of the emoji on the line, if any.
    pub emoji: Option<RunFont>,
}

impl LineText {
    fn runs(&self) -> impl Iterator<Item = RunFont> { self.code.into_iter().chain(self.emoji) }
}

/// What a text with boxes on the bottom of its lines (`El::inline`, each with the font's descent below
/// the baseline) needs to be laid out as Compose does with `PlaceholderVerticalAlign.Bottom`, in points:
/// the margins above and below the text, how far each box's baseline is below its top, and how far what
/// is in it moves down.
pub struct BottomBoxes { top: f32, bottom: f32, pub baselines: Vec<f32>, pub shifts: Vec<f32> }

/// [`BottomBoxes`] for a text with these `lines` in `style`, with `boxes`, each one's line and height in points. None for text in a family whose metrics Ruwel does not know.
///
/// Both put the font's descent below the baseline and the rest of the box above it, and grow the
/// line's ascent to that. Skia rounds each line's height to whole pixels. It reports the baseline the
/// line's descent above the line's bottom, where Compose puts the boxes, and draws the text the rounded
/// ascent below the line's top, which can be the next pixel. Rune's lines without a box are all a middle line apart, so
/// each line with one takes the ascent that puts its text on Skia's row, or the next line's if it shows
/// none. Rune trims the leading above the first line's content and below the last line's
/// (`El::text_box_trim`), so the text's box stays in its paragraph's.
pub fn bottom_boxes(style: &TextStyle, scale: f32, lines: &[LineText], boxes: &[(usize, f32)]) -> Option<BottomBoxes> {
    let c = style.compose_lines(scale)?;
    let (ascent, descent) = style.font_extents(scale)?;
    let stretch = style.compose_box_line(scale, false, false, 0.0)?.1 / ascent;
    // Without text, Skia takes the metrics of an empty line, whose font height is rounded.
    let empty_stretch = style.line_height * scale / (ascent + descent).round();
    let above = |h: f32| h * scale - descent;
    let tallest = |i: usize| boxes.iter().filter(|b| b.0 == i).map(|b| above(b.1)).reduce(f32::max);

    // Skia's lines: each one's baseline, as reported and as drawn, and the height of all.
    let mut height = 0.0;
    let (compose, drawn): (Vec<f32>, Vec<f32>) = lines.iter().enumerate().map(|(i, line)| {
        let scaled = |v: f32, by: f32, trims: bool| if trims { v } else { v * by };
        let (first, last) = (i == 0, i + 1 == lines.len());
        let stretch = if line.text { stretch } else { empty_stretch };
        let own = (scaled(ascent, stretch, first), scaled(descent, stretch, last));
        let (over, under) = line.runs().fold(own, |extents, run| run.grow(extents, first, last));
        let over = over.max(tallest(i).unwrap_or(0.0));
        let drawn = height + over.round();
        height += (over + under).round();
        (height - under, drawn)
    }).unzip();

    // Rune's: where the next line starts, and each one's ascent and baseline from the text's top.
    let rune_ascent = ascent.round() + ((c.middle - ascent.round() - descent.round()) / 2.0).floor();
    let mut start = 0.0;
    let mut top = 0.0;
    let rune: Vec<(f32, f32)> = (0..lines.len()).map(|i| {
        let over = tallest(i).map_or(rune_ascent, |box_ascent| {
            if i == 0 { return box_ascent.round().max(rune_ascent) }
            let next = (i + 1 < lines.len() && !lines[i].shown && tallest(i + 1).is_none()).then(|| drawn[i + 1] - c.middle);
            (next.unwrap_or(drawn[i]) - top - start).max(rune_ascent)
        });
        let baseline = start + over;
        if i == 0 { top = drawn[0] - baseline }
        start = baseline + c.middle - rune_ascent;
        (over, baseline)
    }).collect();

    let (baselines, shifts) = boxes.iter().map(|&(i, h)| {
        let ((over, baseline), own) = (rune[i], above(h));
        let is_tallest = tallest(i) == Some(own) && over > rune_ascent;
        let at = if is_tallest { over } else { own.round().max(0.0).min(over) }; // Rune puts a baseline above a box's top at its top.
        let shift = (compose[i] - own).round() - (top + baseline - at).round();
        (at / scale, shift / scale)
    }).unzip();

    // What Rune trims: a line without text has the font's rounded height, and one with a run in another
    // font the taller of the two.
    let edge = |v: f32, run: fn(RunFont) -> f32, line: &LineText| if line.any { line.runs().map(run).fold(v, f32::max) } else { v.round() };
    let (first, last) = (lines.first()?, lines.last()?);
    let over = rune[0].0;
    let trim = over - if over > rune_ascent { over } else { tallest(0).map(f32::round).filter(|&t| t > ascent.round()).unwrap_or(edge(ascent, |r| r.ascent, first)) };
    let trimmed = (rune[lines.len() - 1].1 + edge(descent, |r| r.descent, last).max(descent) - trim).round();
    let top = top + trim;
    Some(BottomBoxes { top: top / scale, bottom: (height - trimmed - top) / scale, baselines, shifts })
}

/// [`wrapping`] for a text with [`BottomBoxes`].
pub fn wrapping_on_bottom(style: &TextStyle, scale: f32, el: El, boxes: &BottomBoxes) -> El {
    let line_height = style.compose_lines(scale).map_or(style.line_height, |c| c.middle / scale);
    el.font(rune::TextStyle { line_height, ..style.to_rune() }).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).wrap_anywhere().mt(boxes.top).mb(boxes.bottom)
}

/// A text with boxes in its lines as Compose lays it out, in device pixels: its middle line, what
/// comes off above and below Rune's lines, and each line's baseline below the text's top.
struct BoxedLines { middle: f32, top: f32, bottom: f32, baselines: Vec<f32> }

fn boxed_lines(style: &TextStyle, scale: f32, lines: usize, boxes: &[(usize, f32)]) -> Option<BoxedLines> {
    let c = style.compose_lines(scale).filter(|_| lines > 0 && !boxes.is_empty())?;
    let (top, _, _) = margins(&c, style.font_extents(scale)?);
    let last = lines - 1;
    let plain = |i: usize| if lines == 1 { c.single } else if i == 0 { c.first } else if i == last { c.last } else { c.middle };
    let (mut height, mut above, mut baselines) = (0.0, 0.0, Vec::with_capacity(lines));
    for i in 0..lines {
        let tallest = boxes.iter().filter(|b| b.0 == i).map(|b| b.1 * scale).fold(0.0f32, f32::max);
        let (line, ascent) = style.compose_box_line(scale, i == 0, i == last, tallest)?;
        let line = if tallest > 0.0 { line } else { plain(i) };
        if i == 0 { above = ((line - plain(i)) / 2.0).floor() }
        baselines.push(height + ascent);
        height += line;
    }
    let top = top - above;
    Some(BoxedLines { middle: c.middle, top, bottom: lines as f32 * c.middle - height - top, baselines })
}

/// What [`wrapping_text`] takes off above and below a paragraph laid out with Compose's middle
/// line, in device pixels, and the height one line takes before them, where a middle line isn't
/// it: together, the margins make the paragraph the first and the last line with middle ones
/// between. Above, they take what Rune puts over the font's ascent (`ascent` and `descent`, from
/// [`TextStyle::font_extents`]): Parley rounds both to whole pixels and floors the half-leading
/// above, and Skia draws a first line's glyphs the font's ascent below its top, rounded. One line is a middle line before the margins, which Skia's single line can be a pixel from either
/// way (`El::one_line_height`, #595).
fn margins(c: &ComposeLines, (ascent, descent): (f32, f32)) -> (f32, f32, Option<f32>) {
    let one = c.first + c.last - c.middle;
    let trim = 2.0 * c.middle - c.first - c.last;
    let top = ((c.middle - ascent.round() - descent.round()) / 2.0).floor();
    let single = (one != c.single).then_some(c.middle + c.single - one);
    (top, trim - top, single)
}

/// How far Compose's line boxes sit above Rune's on the same glyphs, in device pixels, for a text
/// that [`wrapping_text`] pulls up by `top`. Compose's line k (from 0, past the first) starts at
/// `first + (k - 1) * middle` below the text's top, Rune's at `k * middle - top`: the same lift for
/// every line, since both step by a middle line. Rune centres a line's leading on the font, where
/// Compose's proportional alignment puts more of it above the baseline (#464): 1 px for Inter 13
/// on 17 at 2x, whose middle lines end 0.5 pt higher than Rune's. With
/// [`El::line_boxes`](rune::El::line_boxes) the caret, the selection and a scroll that reveals the
/// caret take Compose's boxes, kept inside the text: its first line from the text's top, its last
/// to the text's bottom, Compose's trimmed first and last lines.
fn lift(c: &ComposeLines, top: f32) -> f32 { c.middle - top - c.first }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Theme;

    /// The height of `n` lines in Rune, in device pixels: `n` middle lines, or the minimum height,
    /// less the margins.
    fn rune_height(style: &TextStyle, scale: f32, n: f32) -> f32 {
        let c = style.compose_lines(scale).unwrap();
        let (top, bottom, single) = margins(&c, style.font_extents(scale).unwrap());
        (if n == 1.0 { single.unwrap_or(c.middle) } else { n * c.middle }) - top - bottom
    }

    /// Compose's height for `n` lines, from Skia's lines (`TextStyle::compose_lines`).
    fn compose_height(c: &ComposeLines, n: f32) -> f32 {
        if n == 1.0 { c.single } else { c.first + (n - 2.0) * c.middle + c.last }
    }

    /// Got It's 1.3 em code box at 2x (#349): alone on its line, Compose's line grows by 3 px, one of
    /// them above, and its baseline is 0.4 px lower than Rune's; on the second of two lines, Compose's
    /// baseline is 0.33 px higher. The box moves by as much, as the oracle's pixels want it.
    #[test]
    fn boxes_move_to_compose_s_baselines() {
        let t = Theme::light();
        let s = &t.default_text_style;
        let one = boxed_shifts(s, 2.0, 1, &[(0, 16.9)]);
        let two = boxed_shifts(s, 2.0, 2, &[(1, 16.9)]);
        assert!((one[0] * 2.0 - 0.4).abs() < 0.01, "{one:?}");
        assert!((two[0] * 2.0 + 0.33).abs() < 0.01, "{two:?}");
        assert_eq!(boxed_shifts(&TextStyle { font_family: "Another", ..s.clone() }, 2.0, 1, &[(0, 16.9)]), [0.0]);
    }

    /// Inter 13 on a 17 pt line at 2x: lines 35 px apart, a single line 31 px tall and five lines
    /// 171, as Compose lays them out, with 2 px off above; InfoText's Inter 12 on 15: three lines
    /// 89 px, 44.5 pt, with nothing off above (#331).
    #[test]
    fn the_margins_put_compose_s_lines_in_rune_s() {
        let t = Theme::light();
        let at_2x = |s: &TextStyle| margins(&s.compose_lines(2.0).unwrap(), s.font_extents(2.0).unwrap());
        let d = &t.default_text_style;
        assert_eq!([1.0, 2.0, 5.0].map(|n| rune_height(d, 2.0, n)), [31.0, 66.0, 171.0]);
        assert_eq!(at_2x(d), (2.0, 2.0, None));
        let m = &t.typography.medium;
        assert_eq!((rune_height(m, 2.0, 3.0), at_2x(m)), (89.0, (0.0, 1.0, None)));
        assert_eq!(at_2x(&t.typography.small), (1.0, 0.0, None));
    }

    /// Rune lays a wrapping text out at the heights the margins promise: one line and several of
    /// Inter 13 on 17 at 1.5x, 1.75x and 2x, and of H1 at 2x, as Compose's (one line of Inter 13
    /// takes the minimum height at 1.75x, one line of H1 the maximum at 2x). The lines are counted
    /// with Rune's text measure at the box's width.
    #[test]
    fn rune_lays_one_line_and_several_out_at_compose_s_height() {
        struct St { h1: bool, words: &'static str }
        fn style(t: &Theme, h1: bool) -> super::super::theme::TextStyle {
            if h1 { t.typography.h1_text_style.clone() } else { t.default_text_style.clone() }
        }
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let t = Theme::light();
            rune::col().child(rune::col().key("box").w(80.0).child(wrapping_text(&style(&t, s.h1), cx.env().scale, s.words)))
        }
        let t = Theme::light();
        let lines = |h1: bool, words: &str| {
            let style = rune::TextStyle { line_height: 100.0, ..style(&t, h1).to_rune() };
            (rune::text::measure_with(words, &[], style, Some(80.0), rune::text::RichLayoutOptions::new().wrap_anywhere()).1 / 100.0).round()
        };
        for (h1, scale) in [(false, 1.5), (false, 1.75), (false, 2.0), (true, 2.0)] {
            let c = style(&t, h1).compose_lines(scale).unwrap();
            for words in ["Tab", "Tab moves to the next field", "Internationalization"] {
                let mut rt = crate::ruwel::fonts::runtime(St { h1, words }, v, (200.0, 400.0), rune::Env::new(false, scale));
                for _ in 0..10 { rt.frame(1.0 / 60.0); }
                let h = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("box")).expect("the box").rect[3];
                let n = lines(h1, words);
                // One word that is wider than the box breaks inside, as in Compose (#851).
                assert!(n > 1.0 || words == "Tab", "{words:?} takes {n} line");
                let expected = compose_height(&c, n);
                // At 1.75x a point is no whole number of pixels, so `h` can be off by a rounding error.
                assert!((h * scale - expected).abs() < 0.001, "h1 {h1}, {words:?}, {n} lines at {scale}x: {} px, not {expected}", h * scale);
            }
        }
    }

    /// Each wrapping text draws its first line's glyphs where Skia does, the font's ascent below the
    /// text's top, rounded to a whole device pixel (#595): an H, which stands on the baseline.
    ///
    /// The test draws with `FontSmoothing::On`, macOS's default, whose glyph masks end on the
    /// baseline, so the quad's bottom is the baseline. The default elsewhere, `WindfoilChromium`,
    /// adds rows below each mask (`mask_box` in Rune's `windfoil.rs`): on Linux every quad ends
    /// 2 px lower, at every style and scale, with the baseline in the same place.
    #[test]
    fn a_wrapping_text_draws_its_glyphs_on_skia_s_rows() {
        fn v(s: &TextStyle, cx: &mut rune::Cx<TextStyle>) -> El {
            rune::col().padding(20.0).items_start().child(rune::col().key("text").child(wrapping_text(s, cx.env().scale, "H")))
        }
        let y = Theme::light().typography;
        for (n, style) in [y.h0_text_style, y.h1_text_style, y.h2_text_style, y.h3_text_style, y.h4_text_style, y.label_text_style, y.medium, y.small, y.editor_text_style].into_iter().enumerate() {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
                let mut rt = crate::ruwel::fonts::runtime(style.clone(), v, (200.0, 200.0), rune::Env::new(false, scale));
                rt.text.set_font_smoothing(rune::FontSmoothing::On);
                rt.frame(0.0);
                let top = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("text")).unwrap().rect[1] * scale;
                let g = rt.instances.iter().find(|i| i.params[1] == rune::render::KIND_GLYPH).expect("the H");
                let baseline = g.rect[1] + g.rect[3] - top;
                assert_eq!(baseline, style.font_extents(scale).unwrap().0.round(), "style {n} at {scale}x");
            }
        }
    }

    /// At every common scale, one line of each of the theme's wrapping styles is as tall as
    /// Compose's, and so are two and five lines: H1 on five lines at 2x is 278 px, not 277, and
    /// Inter 12 on 15 at 2.5x no longer a pixel short (#595).
    #[test]
    fn one_line_and_several_are_compose_s_at_every_scale() {
        let t = Theme::light();
        let y = &t.typography;
        let styles = [("default", &t.default_text_style), ("h0", &y.h0_text_style), ("h1", &y.h1_text_style),
            ("h2", &y.h2_text_style), ("h3", &y.h3_text_style), ("h4", &y.h4_text_style), ("label", &y.label_text_style),
            ("medium", &y.medium), ("small", &y.small), ("editor", &y.editor_text_style)];
        for (name, style) in styles {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
                let c = style.compose_lines(scale).unwrap();
                assert_eq!(rune_height(style, scale, 1.0), c.single, "{name} at {scale}x, one line");
                for n in [2.0, 5.0] {
                    assert_eq!(rune_height(style, scale, n), compose_height(&c, n), "{name} at {scale}x, {n} lines");
                }
            }
        }
        assert_eq!(rune_height(&y.h1_text_style, 2.0, 5.0), 278.0);
    }

    /// Each typography style in a wrapping text beside an Inter 13 label, aligned by first
    /// baseline, at 2x (#595): the label's top less the text's, in device pixels, for one line and
    /// for several, is where Compose's `FirstBaseline` puts it. Compose trims one line at both ends
    /// and the first of several only above, so H1 alone, H0 on several lines and Small on several
    /// lines sit a pixel from where Rune's line alone would put them.
    #[test]
    fn wrapping_texts_report_compose_s_first_baselines() {
        struct St { style: usize, long: bool }
        fn styles(t: &Theme) -> [super::super::theme::TextStyle; 8] {
            let y = &t.typography;
            [y.h0_text_style.clone(), y.h1_text_style.clone(), y.h2_text_style.clone(), y.h3_text_style.clone(),
             y.h4_text_style.clone(), y.label_text_style.clone(), y.medium.clone(), y.small.clone()]
        }
        fn v(s: &St, cx: &mut rune::Cx<St>) -> rune::El {
            let t = Theme::light();
            let style = styles(&t)[s.style].clone();
            let words = if s.long { "Lorem ipsum dolor sit amet consectetur adipiscing elit sed do" } else { "Lorem" };
            rune::row().items_baseline().gap(8.0)
                .child(rune::row().key("label").child(rune::text("H").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
                .child(rune::col().key("sample").w(160.0).child(wrapping_text(&style, cx.env().scale, words)))
        }
        // From the oracle's typography fixture: H0, H1, H2, H3, H4, Label, Medium and Small, one
        // line and several.
        let compose: [(f32, f32); 8] = [(23.0, 24.0), (17.0, 18.0), (10.0, 10.0), (6.0, 6.0), (2.0, 2.0), (0.0, 0.0), (-2.0, -2.0), (-3.0, -4.0)];
        for (style, (one, many)) in compose.into_iter().enumerate() {
            for (long, want) in [(false, one), (true, many)] {
                let mut rt = crate::ruwel::fonts::runtime(St { style, long }, v, (400.0, 400.0), rune::Env::new(false, 2.0));
                rt.frame(0.0);
                let r = |k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap().rect;
                let (label, sample) = (r("label"), r("sample"));
                let middle = styles(&Theme::light())[style].compose_lines(2.0).unwrap().middle;
                assert_eq!(sample[3] * 2.0 > 1.5 * middle, long, "style {style}: one line or several, as meant");
                assert_eq!((label[1] - sample[1]) * 2.0, want, "style {style}, several lines: {long}");
            }
        }
    }
}
