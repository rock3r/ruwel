# Let an `on_layout` handler know how the layout bounds each axis

Not needed any more: Rune a0965e85 has this itself (`El::on_layout_bounds`), its 22ba29acf, for
[anomalyco/rune#11984](https://github.com/anomalyco/rune/issues/11984). `rune-layout-bounds.patch` was removed on
2026-12-27.

Draft of an issue for Rune, for #743. Filed as [anomalyco/rune#11984](https://github.com/anomalyco/rune/issues/11984). The prototype is `rune-layout-bounds.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`.

A component that loads an image picks the size to decode from its layout. It must tell "this axis has no limit, use the image's own size" from "this axis is 0, wait". `on_layout` gives only the rectangle, and different cases give the same one.

## Measured

`on_layout_tx` on an element with a height of 40 and no width of its own, in a 400 × 300 window:

| Where the element is | Width reported | What the component needs to know |
| --- | --- | --- |
| The only child of a 200 pt row with `scroll_x` | 200 | no limit |
| In a row of its own inside that row | 0 | no limit |
| With `w(0.0)` | 0 | fixed at 0 |
| After a 50 pt sibling in a 200 pt row | 0 | at most 150 |
| With `w_full` in a 200 pt row | 200 | 200 |

Three different cases report 0, and two report 200.

## Request

For an element that asks for it, give its layout handler the room it has on each axis: a fixed size, at most a given size, or no limit. Run the handler again when that room changes, also when the rectangle stays the same. For example, `Tx::layout_bounds()` in an `on_layout_tx` handler.

The 150 in the fourth row is the room that the component needs to know. It is not a value measured in the solver: a flex row can measure a child's own width first and then give it a width of 0. A walk up the ancestors can't find it, because it depends on the sibling.
