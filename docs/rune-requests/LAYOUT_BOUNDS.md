# Request: how layout bounds an element, in `on_layout`

Draft of a request to Rune, for #743. Not filed. The prototype is `rune-layout-bounds.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)).

## Goal

An `El::on_layout` handler can tell, for each axis, whether the element's size is fixed, bounded
by its parent or left unbounded by a scroll viewport, as Compose's constraints say. An image
loader needs it to load an image at the size a Compose loader would: Coil's
`ConstraintsSizeResolver` loads an unbounded axis at the source's own size, a bounded one at the
element's size, and waits while a fixed size is 0.

## The gap, read in source and measured at Rune `3c430c61`

- `on_layout` gets the laid-out rect and a `Tx`. Neither says how the rect was bounded, and a view
  or handler can't read an element's ancestors or its scroll viewport.
- The rect can't tell the cases apart. Measured in a 400 × 300 window, with an image of height 40
  and no width of its own:

| Where the image is | Laid-out width | Compose's width constraint |
| --- | --- | --- |
| Straight inside a 200 pt row with `scroll_x` | 200 | unbounded |
| In a row of its own inside that row | 0 | unbounded |
| Fixed at 0 × 40 | 0 | fixed at 0 |
| In a 200 pt row after a 50 pt sibling | 0 | at most 150 |
| With `w_full` in a 200 pt row | 200 | 200 |

- Taffy's available space, recorded in `compute_child_layout_inner` on a layout pass, doesn't
  either: a scroll container's children get the container's own size as a definite space, never
  `MaxContent`, so the first row reads as bounded at 200.

## Request

`Tx::layout_bounds() -> [LayoutBound; 2]` in an `on_layout` handler, with `LayoutBound` one of:

1. `Fixed`: the element's own size on the axis is a length.
2. `Unbounded`: walking up, a scroll viewport on the axis comes before any length size or maximum
   size on the element or an ancestor.
3. `Bounded`: otherwise. A maximum size bounds an axis as Compose's `widthIn(max)` does, so an
   element under a `max_w` box inside a row that scrolls is bounded, and Coil loads it at most
   that wide.

`on_layout` runs again when the bounds change and the rect doesn't, as it does for a new display
scale. The prototype walks the ancestors only for elements with an `on_layout` handler, once per
layout report.

## What stays different

The fourth row: Compose gives the image the width left in the row, 150 pt, and taffy lays it out
0 wide with no width left to report. Ruwel loads it at the source's own width, which for a wide
image costs more memory than Coil's load (docs/image-loading.md).
