# Waiting lines of a fixed-pitch font count characters that the font merges

Not needed any more: Rune a0965e85 has this itself, its 88e5f78c2, for
[anomalyco/rune#12278](https://github.com/anomalyco/rune/issues/12278). `rune-mono-ligature-lines.patch`, which had the
fix, was removed on 2026-12-27. Of the three cases in the first table below, Rune a0965e85 gets the first
right. The font with a `trak` table (33.6 wide while the lines wait, 16.8 once shaped) and the one with `rtla`
(33.6 and 0) are still wrong, measured on Linux on 2026-12-27.

Filed as [anomalyco/rune#12278](https://github.com/anomalyco/rune/issues/12278) on 2026-12-26, for #428. The text
below is the draft, measured on Rune's unpatched `dev` branch that day. `rune-mono-ligature-lines.patch` has the
fix.

The fix leaves three cases, which the filed issue has too. All need an unusual font. Measured on Linux with the
fix:

| Font | Line | Widest allowed | While the lines wait | Once shaped |
| --- | --- | --- | --- | --- |
| `liga` turns two spaces into one cell | `A`, two tabs, `B` | 480 | 33.6 wide | 25.2 wide |
| The font of the first table below, with an empty `trak` table added | `====` | 480 | 33.6 wide | 16.8 wide |
| `rtla` turns `!` into a glyph without an advance | `!!!!`, right to left | 480, or none | 33.6 wide | 0 wide |

**Version:** `dev` at `fe9b5cfd`, macOS 27.3.

A line out of view waits with a size worked out from its characters. In a fixed-pitch font that wraps, Rune takes one cell for each character and doesn't ask whether the font's substitutions change that. When a ligature turns two characters into one glyph of one cell, the line is shorter than its characters. So a long text has the wrong width or height until its lines are shaped.

## Measured

1,500 equal lines in IBM Plex Mono at 14 pt, with a `liga` that turns `==` into one glyph one cell wide. The font is named with `Family::Named`, which keeps its ligatures on.

| Line | Widest allowed | While the lines wait | Once shaped |
| --- | --- | --- | --- |
| `====` | 480 | 33.6 wide | 16.8 wide |
| `==== ==== ==== ==== ====` | 100 | 78,260 high | 52,500 high |

Without a width to wrap at, no line waits, and the size is right.

A font whose ligatures keep every character's cell, as those of JetBrains Mono do, isn't affected. We made the font for the test, and haven't looked for a released one that does this.

## Cause, read in the source

`FixedWrapCfg::validate_line_bytes` and `can_defer_printable` (`paragraphs/lazy/fixed_wrap.rs`) ask `AsciiShapeTable::can_shape` only for a proportional font. For a fixed pitch they check just that the line is printable ASCII.

## Request

Ask it for a fixed pitch too, when the font has substitutions to guard against:

```rust
/// Whether each character of `bytes`, printable ASCII or `\t` on a fixed-pitch face, takes a cell
/// of its own. A face can merge two into one, or swap in a glyph of another width.
pub(super) fn cells_hold(&self, bytes: &[u8]) -> bool {
    let AsciiFastBreak::Guarded(table) = &self.fast_break else { return true };
    scan_printable_or_tab_mask(bytes).is_some_and(|(_, mask)| table.can_shape(bytes, mask, true, true))
}
```

This is in `impl AsciiLine`. `can_defer_printable` returns it where it returned `true`, and `validate_line_bytes` returns `None` when it is false. A line it turns down is shaped at once.

The test in [merged_cells_test.patch](merged_cells_test.patch), `lines_whose_characters_merge_into_one_cell_do_not_wait_on_their_count`, fails on `dev` and passes with this:

```sh
git apply merged_cells_test.patch
cargo test -p rune-text --lib -- lines_whose_characters_merge
```

The cost: a line with any substitution that `can_shape` turns down no longer waits, also in a font whose ligatures keep the cells. #12217 has a check for the whole font that lets those lines wait.
