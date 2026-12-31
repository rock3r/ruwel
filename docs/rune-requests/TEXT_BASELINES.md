# Request: text baselines a row can align by

Draft of a request to Rune, from #556, #570 and #595. It is not filed. The patch
`rune-text-baselines.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch. The sections below are the text for Rune.

## Goal

A row of texts in several sizes lines them up by their first baselines, as Compose's `Row` does
with `Modifier.alignByBaseline()`: a label column beside samples in other text styles, a label
beside a field or a button. Each text reports the baseline Compose reports for it, on a whole
device pixel, so that a row built the same way puts its texts on the same pixel rows. A text laid
out at another toolkit's line pitch can also say where its baseline is, and how tall it is when it
takes one line, since that toolkit rounds one line on its own.

## The gap, read in source and measured at Rune `4918969f` with the earlier patches

- **No baseline alignment.** Rune lays out with Taffy, which aligns flex items by baseline
  (`AlignItems::BASELINE`) and takes a box's baseline from its first child, but Rune's text leaves
  report no baseline (`LayoutOutput::baselines` stays `NONE` in `runtime/commit/text_layout.rs`),
  so Taffy aligns their bottom edges, and `El` has no way to ask for `align-items: baseline`.
- **A row's baseline from its first item.** Taffy takes a flex row's first baseline from its first
  item and counts an item with none as its bottom edge (`unwrap_or(height)` in its flexbox
  algorithm). A row that starts with an icon then reports the icon's bottom, where Compose's `Row`
  reports the highest first baseline of the children that have one, and none when no child has
  one, so a label beside such a row sits below where Compose puts it.
- **No given first baseline.** A text's first baseline is where its first line puts it, the same
  for one line and for several. Compose trims one line of a paragraph at both ends and the first of
  several lines only above, so its `FirstBaseline` differs between the two, by a device pixel for
  some line heights.
- **No given height for one line.** A text is as tall as its lines. A paragraph laid out at another
  toolkit's middle line pitch, with margins that give back what that toolkit trims off its first
  and last lines, can't also match that toolkit's single line, which Skia rounds once from the
  font's ascent and descent: a minimum or a maximum height can't tell one line from several.

## Request

1. `El::items_baseline()` and `El::self_baseline()`, which set `align-items` and `align-self` to
   `baseline`, and a text leaf that reports its first baseline to Taffy: its top padding and border,
   then its first line's baseline less the leading that `El::text_box_trim` takes off, on the nearest whole
   device pixel. One trimmed line on whole pixels (`El::rounded_lines`) has its baseline at its
   rounded height less its descent, as Skia puts it.
2. A flex row whose first baseline is the highest of its in-flow children's that have one, from
   where each was placed, and none when no child has one, in place of Taffy's first item's.
3. `El::first_baselines(one, many)`: the first baseline a text reports, in points below its top,
   when it lays out one line and when it lays out several, in place of its line's. The glyphs stay
   where they are.
4. `El::one_line_height(height)`: the height a text takes in layout when it lays out one line, in
   points, in place of what its line measures. Several lines measure as before, and the glyphs stay
   where they are.

3 and 4 choose by the number of lines laid out, so a text that wraps differently at another width
picks the other value. Both are opt-in: a text that doesn't call them lays out as before.

## Evidence

`crates/rune/src/runtime/baseline_tests.rs`, four tests, all passing with the patch:

| Test | Without the patch | With it |
| --- | --- | --- |
| `a_baseline_row_places_its_texts_where_compose_does`: four texts at Inter 11, 25, 13 and 18 on 14, 31, 17 and 23 point lines, the last in a box with 6 points of padding above, in a baseline row at 2x | Taffy aligns their bottoms: tops at 28.5, 12, 26.5 and 14 points | Tops at 25, 12, 23.5 and 12.5, where Compose puts them (first baselines of 22, 48, 25 and 35 px) |
| `a_row_takes_its_baseline_from_the_children_that_have_one`: a label beside a row that starts with a 14-point box with no text and then a text in the label's style, centred on the box, in a baseline row at 2x | The label sits 2.25 points off the row's text: the row reports the box's bottom | The label and the row's text share a baseline |
| `a_text_reports_the_first_baselines_it_is_given`: a label beside a wrapping text given `first_baselines(10, 12)`, one line and several | The label sits 2.5 points above the text for both | 2.5 points above for one line, half a point above for several |
| `a_text_on_one_line_takes_the_height_it_is_given`: a wrapping text of 17-point lines given `one_line_height(10)`, one line and several | One line is 17 points tall | One line is 10 points; several keep their 17-point lines |

Measured at 2x against Compose, a label beside a checkbox (a 14-point icon, then its text) in a
baseline row: without 2 the label's top is 7 points below Compose's (105.5 against 98.5), with it
98.25, a quarter of a point off as beside a button, since Compose centres the checkbox's text on a
whole pixel before it reads the baseline. Each of eight text styles (Inter 25 on 31 down to Inter 11 on 14) in
a wrapping text beside a label in a baseline row, one line and several: without 3, three of the
sixteen first baselines were a device pixel off (Inter 22 on 28 on one line, Inter 25 on 31 and
Inter 11 on 14 on several). Without 4, margins that made one line of Inter 22 on 28 right (53 px)
made five lines 277 px against Compose's 278; with it, one line and two and five lines of every
style match Compose's heights at 1x, 1.25x, 1.5x, 1.75x, 2x, 2.5x and 3x.

Run them with `cargo test -p rune --lib baseline_tests` in `vendor/rune` after `./setup.sh`.
