# Let lines with bold or italic text wait in a fixed-pitch font

Not needed any more: Rune a0965e85 has this itself, its 49e13c4d6, for
[anomalyco/rune#12340](https://github.com/anomalyco/rune/issues/12340). `rune-styled-lines.patch` was removed on
2026-12-27.

Filed as [anomalyco/rune#12340](https://github.com/anomalyco/rune/issues/12340), for #428. The patch is
`rune-styled-lines.patch` ([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the draft, measured on
2026-12-26. The issue has numbers from Linux too.

**This needs two other changes first:** anomalyco/rune#12216 and anomalyco/rune#12217. The change below uses the check that the second one adds. Only the "Today" numbers without ligatures are from the unpatched `dev` branch.

**Version:** `dev` at `fe9b5cfd`. Release build, Apple M1 Max, macOS 27.3, JetBrains Mono Regular at 13 pt and 2x.

`El::by_line` leaves the lines out of view for later, so a long block of code shows at once. But a line with a bold or an italic span never waits, however far down it is. Many colour schemes for code draw keywords bold and comments italic. So the frame in which a long block gets its colours shapes nearly every line of it. Spans that only change the colour don't do this.

## Measured

The first frame of 2,000 lines in a 600 × 400 box that clips them. Each line has a word and a comment with a span, and none is long enough to wrap. CPU time, median of 5 runs. The machine was busy, so compare the numbers with each other.

| Spans on each line | Ligatures off, today | Off, with the change | Ligatures on, with #12216 and #12217 | On, and also with the change |
| --- | --- | --- | --- | --- |
| None | 1.1 ms | 1.2 ms | 4.9 ms | 4.9 ms |
| A colour | 1.4 ms | 1.3 ms | 5.2 ms | 4.9 ms |
| A colour, with one bold and one italic | 7.4 ms | 1.6 ms | 246.5 ms | 5.5 ms |

The font has no bold or italic file here, so Rune makes both from the regular one.

## Why a line does not wait

`key_paragraphs_with_bounded` shapes every line that a layout span is on, and `try_evict_info` never lets such a line wait again after it leaves the view. That is right for a span with another size, or in another font. But in most code fonts, bold and italic characters are as wide as the regular ones and the lines are as high, so the size of the line is known.

## Request

Let a line wait when all of its spans change only the weight or the slant, and the face that each span takes has the cells of the line's own face:

- both are fixed-pitch, without kerning or letter spacing
- each printable ASCII character has the same advance in both
- a line is as high in both, with the same baseline, and the unrounded ascent and descent are the same, as the boxes of a selection come from them
- neither has a substitution that changes an advance (`substitutions_keep_advances`, from #12217)

The line's own face needs that last check too, because the edge of a span changes which characters its substitutions see.

`ascii_line_with` already measures most of this for a style, and keeps it. The prototype adds the ascent and descent, asks it for the style of each span and compares the two results. The `AsciiLine` keeps the answer for the last 16 weights and slants, until the fonts change. In a text with more than that, the lines of the first ones are shaped as today. A bold file with wider characters, a taller line or characters that merge fails the comparison, and its lines are shaped as today.

These lines are also shaped as today:

- a line with a span that has a size, a background or an underline
- every line with a bold or italic span, when two spans that change the layout overlap anywhere in the text (a span that only changes the colour may overlap them)
- a line from right to left, because the comparison covers left-to-right text only
- a line that wraps or has a tab, when any span in the text changes its layout

A ligature that the edge of a span cuts needs nothing more. When each glyph keeps its character's advance, the line is as wide whether the font still joins the two characters or not. When it doesn't, the line is shaped.

`TextFlow::extent`, `block_lines` and `stream_height_lag` read only the shaped lines, or count waiting lines as one block. So they give other values while lines wait. That is so for plain lines today, and with this change also for lines with bold or italic text, with the same values as for plain ones.

A layout at width 0, which asks for the narrowest width, breaks waiting lines only at spaces. A word with a hyphen is then too wide until it is shaped: `foo-bar` in IBM Plex Mono at 14 pt is 58.8 wide while it waits and 33.6 once shaped. This too happens with plain lines today, and with this change also when `foo` is bold.

## One test changes

`interior_disjoint_overlapping_multiline_and_input_spans_keep_waiting_runs_span_free` asks that no waiting line has a layout span on it. One of its spans is only italic, from the middle of one line to the middle of the third, and with this change those lines wait. In the prototype that span is also underlined, so the test still covers a span over several lines that must be shaped. The italic span has a test of its own: its lines wait, and the text has the same size before and after they are shaped.

## Checked

We compared what Rune draws at four scroll positions from the top to the end: each glyph's rectangle, its place in the atlas and its colour. It is the same with and without the change, with ligatures off and on.
