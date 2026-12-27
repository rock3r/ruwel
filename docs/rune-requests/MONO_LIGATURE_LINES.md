# Let lines with ligatures wait in a fixed-pitch font

Not needed any more: Rune a0965e85 has this itself, its d4cf6faa5, for
[anomalyco/rune#12217](https://github.com/anomalyco/rune/issues/12217). `rune-mono-ligature-lines.patch` was removed on
2026-12-27.

Filed as [anomalyco/rune#12217](https://github.com/anomalyco/rune/issues/12217), for #428. The patch is
`rune-mono-ligature-lines.patch` ([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the draft, measured
on Rune's unpatched `dev` branch on 2026-12-26. It needs the change in [MONO_FEATURES.md](MONO_FEATURES.md).

**Version:** `dev` at `fe9b5cfd`. Release build, Apple M1 Max, macOS 27.3, JetBrains Mono Regular at 13 pt and 2x.

`El::by_line` leaves the lines out of view for later, so a long block of code shows at once. But no line waits when the code font's ligatures are on: Rune shapes every line that holds one on the first frame, however far down it is. There are three ways to turn them on, and each stops the wait for its own reason:

- **`El::span_features` on `Family::Mono`:** a line under such a span never waits.
- **The font by its name:** `El::by_line` lets lines wait only in `Family::Mono` and `Family::SystemMono`.
- **`El::font_features` on `Family::Mono`:** it has no effect today, which is a separate issue: "`El::font_features` cannot turn ligatures on in `Family::Mono`". With that fixed, lines without a ligature wait, but a line with one, such as `=>` or `!=`, fails the check of its width. This issue is about that check.

## Measured

The first frame of 2,000 lines in a 600 × 400 box that clips them. Each line holds one `=>`, and one line in nine is long enough to wrap. CPU time, median of 5 runs. The machine was busy, so compare the numbers with each other.

| Ligatures | First frame | With no line long enough to wrap |
| --- | --- | --- |
| Off | 2 ms | 1 ms |
| On, today (`El::span_features` over the text) | 199 ms | 154 ms |
| On, with `El::font_features` made to work (the other issue) | 199 ms | 146 ms |
| On, and also with the change below | 29 ms | 4 ms |

Making `El::font_features` work is not enough by itself: the third row is as slow as the second. The last column shows that most of the 29 ms that remain go to the lines that wrap, which are still shaped at once.

## Why a line does not wait

A waiting line needs its width without shaping. `AsciiLine::one_line_with_pairs_inner` takes the sum of the advances only when `AsciiShapeTable::can_shape` finds nothing that the font would substitute. Otherwise it asks `fallback_one_line_width`, which has no `shape_plan` for a fixed-pitch face without kerning, and gives up.

But the ligatures of most code fonts replace each character's glyph with one of the same width, so the sum is right. A fixed pitch does not prove it by itself: a font could merge two characters into one narrower glyph.

## Request

Rune already has what is needed to check it: `AdvanceBounds` holds the narrowest and widest advance that each printable ASCII character can get from the font's substitutions. Let a line wait when these are both the character's own advance, for all 95:

```rust
/// Whether no active substitution can change an advance: each printable ASCII byte's narrowest
/// and widest reachable glyphs are both as wide as its own, and no ligature merges two of them.
fn substitutions_keep_advances(&self) -> bool {
    self.letter_spacing == 0.0
        && !self.has_kern
        && self.advance_bounds().is_some_and(|b| {
            b.ligature_mask == 0
                && !b.has_pair_value2
                && (0..95u8).all(|s| {
                    let (i, own) = (usize::from(s), self.table.base_x_advance(0x20 + s));
                    b.min[i] == own && b.max[i] == own
                })
        })
}
```

`ascii_line_with` works it out once per style, for a fixed-pitch face whose `fast_break` is `Guarded`, and `one_line_with_pairs_inner` then skips `can_shape`. A font that fails the check behaves as today. JetBrains Mono passes it.

The bounds cover what a font does to left-to-right text. A line of punctuation in right-to-left text also gets the font's `rtla` and `rtlm`, which can change its width. So a line in that direction must still go through `can_shape`, both where lines are keyed and where they are evicted.

Rune has a smaller case of this today, which this change leaves as it is: `can_shape` accepts a line whose only substitutions are single ones, also when the line is right to left. On unpatched `dev`, with a test font whose `rtla` takes the advance from `!`, the lines `===!` waited with a width of 33.6 instead of 25.2.

The bounds cover contextual substitutions (`calt`) too, as they take every glyph that a character can reach, whatever its neighbours. A substitution that moves a glyph's ink and keeps its advance passes the check. That is safe, because the check only gives a waiting line its size: when the line comes into view, Rune shapes it as usual and draws it from that layout.

We compared what Rune draws at five scroll positions from the top to the end: each glyph's rectangle, its place in the atlas and its colour. The prototype gives the same as today's `El::span_features`. With coloured text it gives the same as when no line waits.
