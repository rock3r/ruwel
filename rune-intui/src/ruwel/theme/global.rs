//! Global colours, global metrics, disabled appearance and typography: Jewel's
//! `IntUiGlobalColors.kt`, `IntUiGlobalMetrics.kt`, `IntUiGrayFilterValues.kt` and `TextStyles.kt`.
use super::palette::Palette;
use super::tokens::{FontStyle, tokens};
use rune::{Color, Family};

tokens! {
    /// Jewel's `BorderColors`.
    pub struct BorderColors { normal: Color, focused: Color, disabled: Color }
    /// Jewel's `OutlineColors`: focus and validation outlines.
    pub struct OutlineColors { focused: Color, focused_warning: Color, focused_error: Color, warning: Color, error: Color }
    /// Jewel's `TextColors`.
    pub struct TextColors {
        normal: Color, selected: Color, disabled: Color, disabled_selected: Color, info: Color, error: Color, warning: Color,
    }
    /// Jewel's `GlobalColors`.
    pub struct GlobalColors {
        borders: BorderColors, outlines: OutlineColors, text: TextColors, panel_background: Color,
        /// Unspecified in Int UI standalone.
        toolwindow_background: Option<Color>,
    }
    /// Jewel's `GlobalMetrics`.
    pub struct GlobalMetrics {
        /// The stroke width of focus and validation outlines.
        outline_width: f32,
        row_height: f32,
    }
    /// Jewel's `DisabledAppearanceValues`: the gray filter for disabled images and icons.
    pub struct DisabledAppearanceValues { brightness: i32, contrast: i32, alpha: i32 }
    /// The parts of a Compose `TextStyle` that Jewel's theme sets.
    pub struct TextStyle {
        background: Option<Color>,
        color: Option<Color>,
        /// "Inter" or "JetBrains Mono".
        font_family: &'static str,
        font_size: f32,
        font_style: FontStyle,
        font_weight: f32,
        letter_spacing: Option<f32>,
        line_height: f32,
        line_height_style: Option<&'static str>,
        text_decoration: Option<&'static str>,
    }
    /// Jewel's `Typography`.
    pub struct Typography {
        label_text_style: TextStyle,
        label_text_size: f32,
        h0_text_style: TextStyle,
        h1_text_style: TextStyle,
        h2_text_style: TextStyle,
        h3_text_style: TextStyle,
        h4_text_style: TextStyle,
        regular: TextStyle,
        medium: TextStyle,
        small: TextStyle,
        editor_text_style: TextStyle,
        console_text_style: TextStyle,
    }
}

/// Inter's ascent per em, from its `hhea` table: 1984 / 2048.
pub const INTER_ASCENT_EM: f32 = 1984.0 / 2048.0;
/// Inter's descent per em, from its `hhea` table: 494 / 2048.
pub const INTER_DESCENT_EM: f32 = 494.0 / 2048.0;
/// Inter's ascent and descent per em, from its `hhea` table: (1984 + 494) / 2048.
pub const INTER_LINE_EM: f32 = INTER_ASCENT_EM + INTER_DESCENT_EM;
/// JetBrains Mono's ascent and descent per em, from its `hhea` table.
const MONO_EM: (f32, f32) = (1020.0 / 1000.0, 300.0 / 1000.0);

/// A line's height from its ascent and descent, as Skia rounds the `f64` difference of the `f32`s
/// (`InternalLineMetrics::height`).
fn line_height(ascent: f32, descent: f32) -> f32 { (f64::from(descent) - f64::from(ascent)).round() as f32 }

/// Skia's metrics for one style's lines, in device pixels with Skia's sign: the font's own ascent
/// and descent, and those of a line that isn't trimmed.
struct ComposeMetrics { ascent: f32, descent: f32, asc: f32, desc: f32 }

/// How Compose lays out the lines of a paragraph that wraps, in device pixels at one scale
/// ([`TextStyle::compose_lines`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComposeLines {
    /// The first line's height, whose ascent is the font's own (`Trim.Both`).
    pub first: f32,
    /// The height of each line between the first and the last: Compose's pitch.
    pub middle: f32,
    /// The last line's height, whose descent is the font's own.
    pub last: f32,
    /// A paragraph of one line, which is the first and the last: the font's ascent and descent.
    pub single: f32,
}

impl TextStyle {
    /// The Rune text style for this style, with the theme's line height. Compose trims the leading
    /// above a text's first line and below its last one (its default `LineHeightStyle` uses
    /// `Trim.Both`), so every Ruwel text asks Rune for the same trim (`El::text_box_trim`,
    /// rune-line-trim.patch) and for whole device pixels (`El::rounded_lines`): one line of Inter
    /// 13 then takes Inter's ascent and descent, 15.73 dp, which Rune's layout rounds to 31 px at 2x
    /// as Skia does.
    pub fn to_rune(&self) -> rune::TextStyle {
        let family = match self.font_family { "Inter" => Family::Sans, "JetBrains Mono" => Family::Mono, other => Family::Named(other) };
        rune::TextStyle {
            family, line_height: self.line_height, tracking: self.letter_spacing.unwrap_or(0.0),
            italic: self.font_style == FontStyle::Italic,
            ..rune::TextStyle::new(self.font_size, self.font_weight)
        }
    }

    /// How Compose lays out a paragraph of this style that wraps, at `scale`, or none for a family
    /// whose metrics Ruwel does not know. Compose gives Skia the line height as a multiple of the
    /// font size, with proportional alignment and both trims (`LineHeightStyle.Default`):
    ///
    /// - A run's ascent and descent are the font's, scaled to the line height (Skia's
    ///   `Run::calculateMetrics`), and each line starts from the empty line's, scaled by the line
    ///   height over the font's height rounded to whole pixels (`ParagraphImpl`, `fEmptyMetrics`).
    ///   The line takes the larger of the two, so Inter 13 on a 17 sp line at 2x has an ascent of
    ///   25.19 × 34 / 31 = 27.63 px and a descent of 6.88.
    /// - A line is its ascent and descent rounded to whole pixels (`InternalLineMetrics::height`):
    ///   35 px there, not 34. The first line has the font's own ascent, and the last line its own
    ///   descent; one line has both.
    ///
    /// Skia works in `f32` and rounds the `f64` difference of the descent and the ascent, and this
    /// does the same in the same order: where the run's metrics are the larger, a line is exactly
    /// the line height, and a line height of x.5 pixels comes out as x or x + 1 by the error of
    /// `f32` alone (Inter 13 on 17 sp at 1.5x is 25 px a line, not 26).
    pub fn compose_lines(&self, scale: f32) -> Option<ComposeLines> {
        let m = self.compose_metrics(scale)?;
        Some(ComposeLines {
            first: line_height(m.ascent, m.desc), middle: line_height(m.asc, m.desc), last: line_height(m.asc, m.descent),
            single: line_height(m.ascent, m.descent),
        })
    }

    /// A line of [`Self::compose_lines`] at `scale` that is the paragraph's first, last, both or
    /// neither, holding a box `h` device pixels tall centred on the text (Compose's
    /// `PlaceholderVerticalAlign.TextCenter`), in device pixels. Skia centres the box between the
    /// font's ascent and descent, and the line takes the larger of its own ascent and the box's
    /// top, and of its own descent and the box's bottom (`ParagraphImpl` placeholders): Inter 13 on
    /// 17 at 2x with a 1.3 em box is 34 px alone, against 31, and 35 px as a last line, against 34.
    pub fn compose_line_with_box(&self, scale: f32, first: bool, last: bool, h: f32) -> Option<f32> {
        self.compose_box_line(scale, first, last, h).map(|(height, _)| height)
    }

    /// [`Self::compose_line_with_box`], and the line's baseline below its top, in device pixels:
    /// its ascent, which a box `h` pixels tall (0 for none) may have grown.
    pub fn compose_box_line(&self, scale: f32, first: bool, last: bool, h: f32) -> Option<(f32, f32)> {
        let m = self.compose_metrics(scale)?;
        let middle = (-m.ascent - m.descent) / 2.0;
        let (top, bottom) = if h > 0.0 { (-(h / 2.0 + middle), h / 2.0 - middle) } else { (0.0, 0.0) };
        let asc = (if first { m.ascent } else { m.asc }).min(top);
        let desc = (if last { m.descent } else { m.desc }).max(bottom);
        Some((line_height(asc, desc), -asc))
    }

    /// Where Compose reports the first baseline (`FirstBaseline`) of a paragraph of this style at
    /// `scale`, in device pixels below its top: for one line, trimmed at both ends, and for the first
    /// of several, trimmed above only. Skia rounds a line's height to whole pixels and puts what
    /// the rounding adds above the baseline, so the baseline is the line's height less its descent,
    /// which Compose rounds to a whole pixel: H1 (Inter 22 on 28) at 2x is 42 px down alone and
    /// 43 px down as the first of several.
    pub fn compose_first_baselines(&self, scale: f32) -> Option<(f32, f32)> {
        let m = self.compose_metrics(scale)?;
        Some(((line_height(m.ascent, m.descent) - m.descent).round(), (line_height(m.ascent, m.desc) - m.desc).round()))
    }

    /// The font's ascent and descent at `scale`, in device pixels and both positive, for a family
    /// whose metrics Ruwel knows.
    pub fn font_extents(&self, scale: f32) -> Option<(f32, f32)> {
        self.compose_metrics(scale).map(|m| (-m.ascent, m.descent))
    }

    /// Skia's metrics for this style's lines at `scale`, or none for a family whose metrics Ruwel
    /// does not know.
    fn compose_metrics(&self, scale: f32) -> Option<ComposeMetrics> {
        let (ascent_em, descent_em) = match self.font_family {
            "Inter" => (INTER_ASCENT_EM, INTER_DESCENT_EM),
            "JetBrains Mono" => MONO_EM,
            _ => return None,
        };
        let (size, line) = (self.font_size * scale, self.line_height * scale);
        // The font's metrics, with Skia's sign: the ascent is negative.
        let (ascent, descent) = (-ascent_em * size, descent_em * size);
        // `Run::calculateMetrics`: the height multiplier Compose gives, times the font size.
        let run_height = (line / size) * size;
        let run = run_height / (descent - ascent);
        // `ParagraphImpl`'s empty line: the font's height rounded, scaled to the line height.
        let empty = run_height / line_height(ascent, descent);
        let (asc, desc) = ((ascent * run).min(ascent * empty), (descent * run).max(descent * empty));
        Some(ComposeMetrics { ascent, descent, asc, desc })
    }

    /// Jewel's `createDefaultTextStyle` and `createEditorTextStyle`: no colour, normal style.
    pub const fn new(font_family: &'static str, font_size: f32, font_weight: f32, line_height: f32) -> TextStyle {
        TextStyle { background: None, color: None, font_family, font_size, font_style: FontStyle::Normal, font_weight,
            letter_spacing: None, line_height, line_height_style: None, text_decoration: None }
    }
}

/// Jewel computes Inter's line height from the font file with AWT font metrics (17 for 13 sp).
const fn inter(size: f32, weight: f32, line_height: f32) -> TextStyle { TextStyle::new("Inter", size, weight, line_height) }
const fn mono(size: f32, line_height: f32) -> TextStyle { TextStyle::new("JetBrains Mono", size, 400.0, line_height) }

/// `JewelTheme.createDefaultTextStyle()`: Inter 13 sp.
pub const DEFAULT_TEXT_STYLE: TextStyle = inter(13.0, 400.0, 17.0);
/// `JewelTheme.createEditorTextStyle()`: JetBrains Mono 13 sp.
pub const EDITOR_TEXT_STYLE: TextStyle = mono(13.0, 18.0);

impl Typography {
    /// `Typography.default()`: the label style is the default text style, headings and sizes are
    /// relative to it.
    pub fn defaults() -> Typography {
        Typography {
            label_text_style: DEFAULT_TEXT_STYLE,
            label_text_size: DEFAULT_TEXT_STYLE.font_size,
            h0_text_style: inter(25.0, 700.0, 31.0),
            h1_text_style: inter(22.0, 700.0, 28.0),
            h2_text_style: inter(18.0, 400.0, 23.0),
            h3_text_style: inter(16.0, 400.0, 20.0),
            h4_text_style: inter(14.0, 700.0, 18.0),
            regular: DEFAULT_TEXT_STYLE,
            medium: inter(12.0, 400.0, 15.0),
            small: inter(11.0, 400.0, 14.0),
            editor_text_style: EDITOR_TEXT_STYLE,
            console_text_style: EDITOR_TEXT_STYLE,
        }
    }
}

impl GlobalColors {
    /// `GlobalColors.light()`.
    pub fn light(p: &Palette) -> GlobalColors {
        GlobalColors {
            borders: BorderColors { normal: p.gray(12), focused: p.gray(14), disabled: p.gray(11) },
            outlines: OutlineColors { focused: p.blue(4), focused_warning: p.yellow(4), focused_error: p.red(4), warning: p.yellow(7), error: p.red(9) },
            text: TextColors { normal: p.gray(1), selected: p.gray(1), disabled: p.gray(8), disabled_selected: p.gray(8), info: p.gray(7),
                error: p.red(4), warning: p.gray(1) },
            panel_background: p.gray(13),
            toolwindow_background: None,
        }
    }
    /// `GlobalColors.dark()`.
    pub fn dark(p: &Palette) -> GlobalColors {
        GlobalColors {
            borders: BorderColors { normal: p.gray(1), focused: p.gray(2), disabled: p.gray(4) },
            outlines: OutlineColors { focused: p.blue(6), focused_warning: p.yellow(4), focused_error: p.red(4), warning: p.yellow(2), error: p.red(2) },
            text: TextColors { normal: p.gray(12), selected: p.gray(12), disabled: p.gray(6), disabled_selected: p.gray(6), info: p.gray(7),
                error: p.red(7), warning: p.gray(12) },
            panel_background: p.gray(2),
            toolwindow_background: None,
        }
    }
}

impl GlobalMetrics {
    /// `GlobalMetrics.defaults()`.
    pub fn defaults() -> GlobalMetrics { GlobalMetrics { outline_width: 2.0, row_height: 24.0 } }
}

impl DisabledAppearanceValues {
    /// `DisabledAppearanceValues.light()`.
    pub fn light() -> DisabledAppearanceValues { DisabledAppearanceValues { brightness: 33, contrast: -35, alpha: 100 } }
    /// `DisabledAppearanceValues.dark()`.
    pub fn dark() -> DisabledAppearanceValues { DisabledAppearanceValues { brightness: -70, contrast: -70, alpha: 100 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALES: [f32; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

    /// One line of `style` as Rune lays it out with Ruwel's trim (`El::text_box_trim`) at `scale`, in
    /// device pixels.
    fn rune_line(style: &TextStyle, scale: f32) -> f32 {
        fn view(font: &rune::TextStyle, _: &mut rune::Cx<rune::TextStyle>) -> rune::El {
            rune::col().child(rune::text("Settings").key("label").font(*font).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content))
        }
        let mut rt = crate::ruwel::fonts::runtime(style.to_rune(), view, (200.0, 100.0), rune::Env::new(false, scale));
        rt.frame(0.0);
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some("label")).expect("the label").rect[3] * scale
    }

    /// Compose's single line of Inter: its ascent and descent, trimmed of leading, rounded to the
    /// nearest device pixel (`ComposeLines::single`). Rune's trimmed line, rounded to device pixels,
    /// is the same at every common scale, for the default style (Inter 13 on a 17 sp line, 15.73 dp)
    /// and the medium one (Inter 12 on 15, 14.52 dp, InfoText, #154). The shorter line height Ruwel
    /// gave Rune before the trim matched Inter 13 everywhere but Inter 12 only at 1x, 1.5x, 2x and 3x.
    #[test]
    fn line_trim_matches_compose_at_every_common_scale() {
        for style in [DEFAULT_TEXT_STYLE, Typography::defaults().medium] {
            for scale in SCALES {
                let compose = style.compose_lines(scale).unwrap().single;
                assert_eq!(rune_line(&style, scale), compose, "Inter {} at {scale}x", style.font_size);
            }
        }
        assert_eq!(DEFAULT_TEXT_STYLE.compose_lines(2.0).unwrap().single, 31.0);
    }

    /// Inter's and JetBrains Mono's ascent and descent are those of the fonts that Ruwel bundles,
    /// read from their `hhea` tables, so a change of font doesn't leave them wrong.
    #[test]
    fn the_metrics_are_the_bundled_fonts() {
        use crate::ruwel::fonts::{JEWEL_INTER, JEWEL_MONO};
        for (face, want) in [(JEWEL_INTER[0], (INTER_ASCENT_EM, INTER_DESCENT_EM)), (JEWEL_MONO[0], MONO_EM)] {
            let be16 = |at: usize| u16::from_be_bytes([face[at], face[at + 1]]);
            let be32 = |at: usize| u32::from_be_bytes([face[at], face[at + 1], face[at + 2], face[at + 3]]);
            let table = |tag: &[u8; 4]| (0..be16(4) as usize).map(|i| 12 + 16 * i)
                .find(|&r| &face[r..r + 4] == tag).map(|r| be32(r + 8) as usize).expect("the table");
            let (head, hhea) = (table(b"head"), table(b"hhea"));
            let em = f32::from(be16(head + 18));
            let (ascent, descent) = (f32::from(be16(hhea + 4) as i16), -f32::from(be16(hhea + 6) as i16));
            assert_eq!((ascent / em, descent / em), want);
        }
    }

    /// Compose's lines for Inter, as a skiko probe of Jewel's Inter measures them with Compose's
    /// settings (#331): the first, middle and last lines of a paragraph that wraps, and a paragraph of
    /// one line, in device pixels. Inter 13 on 17 is 32, 35 and 34 px at 2x, so five lines are
    /// 85.5 pt and one 15.5; Inter 12 on 15 is 29, 30 and 30, so three are 44.5.
    /// A 1.3 em box centred on Inter 13 on 17 at 2x, as Jewel's Got It code: the oracle measures a
    /// body of one line 17 pt tall, not 15.5, and two lines with the box on the last 33.5, not 33
    /// (#349). A box of 1 em leaves every line as it is, and in a middle line a 1.3 em one does too.
    #[test]
    fn a_box_centred_on_the_text_grows_compose_s_trimmed_lines() {
        let s = inter(13.0, 400.0, 17.0);
        let c = s.compose_lines(2.0).unwrap();
        let line = |first, last, h: f32| s.compose_line_with_box(2.0, first, last, h * 2.0).unwrap();
        assert_eq!(line(true, true, 16.9), 34.0);
        assert_eq!(c.first + line(false, true, 16.9), 67.0);
        assert_eq!([line(true, false, 16.9), line(false, false, 16.9)], [34.0, c.middle]);
        assert_eq!([line(true, true, 13.0), line(true, false, 13.0), line(false, false, 13.0), line(false, true, 13.0)],
            [c.single, c.first, c.middle, c.last]);
    }

    #[test]
    fn compose_lines_are_skias() {
        let lines = |size: f32, line: f32, scale: f32| {
            let c = inter(size, 400.0, line).compose_lines(scale).unwrap();
            [c.first, c.middle, c.last, c.single]
        };
        // (size, line height) at each scale, and Skia's lines.
        type Scales = [(f32, [f32; 4]); 7];
        let skia: [((f32, f32), Scales); 4] = [
            ((13.0, 17.0), [(1.0, [16.0, 17.0, 17.0, 16.0]), (1.25, [20.0, 21.0, 21.0, 20.0]), (1.5, [24.0, 25.0, 25.0, 24.0]),
                (1.75, [28.0, 30.0, 29.0, 28.0]), (2.0, [32.0, 35.0, 34.0, 31.0]), (2.5, [40.0, 43.0, 42.0, 39.0]), (3.0, [48.0, 51.0, 50.0, 47.0])]),
            ((12.0, 15.0), [(1.0, [15.0, 15.0, 15.0, 15.0]), (1.25, [18.0, 19.0, 19.0, 18.0]), (1.5, [22.0, 23.0, 22.0, 22.0]),
                (1.75, [26.0, 27.0, 26.0, 25.0]), (2.0, [29.0, 30.0, 30.0, 29.0]), (2.5, [37.0, 38.0, 38.0, 36.0]), (3.0, [44.0, 45.0, 45.0, 44.0])]),
            ((14.0, 18.0), [(1.0, [17.0, 18.0, 18.0, 17.0]), (1.25, [21.0, 23.0, 22.0, 21.0]), (1.5, [26.0, 27.0, 27.0, 25.0]),
                (1.75, [30.0, 32.0, 31.0, 30.0]), (2.0, [34.0, 36.0, 36.0, 34.0]), (2.5, [43.0, 45.0, 45.0, 42.0]), (3.0, [51.0, 54.0, 53.0, 51.0])]),
            ((11.0, 14.0), [(1.0, [14.0, 14.0, 14.0, 13.0]), (1.25, [17.0, 17.0, 17.0, 17.0]), (1.5, [20.0, 21.0, 21.0, 20.0]),
                (1.75, [24.0, 25.0, 25.0, 23.0]), (2.0, [27.0, 28.0, 28.0, 27.0]), (2.5, [34.0, 35.0, 35.0, 33.0]), (3.0, [40.0, 42.0, 42.0, 40.0])]),
        ];
        for ((size, line), scales) in skia {
            for (scale, want) in scales { assert_eq!(lines(size, line, scale), want, "{size}/{line} at {scale}x") }
        }
        // JetBrains Mono 13 on 18 at 2x, as Jewel's typography fixture measures it (#595): one line
        // 17 pt tall and three 53.5.
        let mono = EDITOR_TEXT_STYLE.compose_lines(2.0).unwrap();
        assert_eq!((mono.single, mono.first + mono.middle + mono.last), (34.0, 107.0));
        assert_eq!(TextStyle { font_family: "Another", ..DEFAULT_TEXT_STYLE }.compose_lines(2.0), None);
    }

    /// Rune gives Ruwel's text styles the theme's line height, and trims it.
    #[test]
    fn the_rune_style_keeps_the_themes_line_height() {
        assert_eq!(DEFAULT_TEXT_STYLE.to_rune().line_height, 17.0);
        assert_eq!(EDITOR_TEXT_STYLE.to_rune().line_height, EDITOR_TEXT_STYLE.line_height);
    }
}
