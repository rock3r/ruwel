# Request: accessibility bounds clipped by a clipping box

Draft of a request to Rune, from #667. It is not filed, and no patch prototypes it yet. The parity
harness compares trees in the `normal` scene only, where the section is closed, so no check sees the
difference and no allowance holds it; a reader still gets the content's whole box while it moves.
The sections below are the text for Rune.

## Goal

An element that clips its children to its box (`El::clip_rounded`, `El::clip_soft`) and is not a
scroll viewport tells an accessibility client which part of each child shows: a child's bounds are
its box intersected with the clipping box, and an empty box when none of it shows, as Compose's
semantics tree reports the bounds of a node inside a clipping parent. A section that grows from
nothing to its content's height, clipped, then reports the part of its content that shows, frame by
frame, and a reader does not point at text that isn't drawn.

## The gap, read in source at Rune `4918969f`

- `a11y/node.rs` sets every node's bounds from its drawn box (`paint.drawn`), shifted only by the
  scroll viewports above it. An element with a clip of its own changes nothing in its children's
  bounds, and the node does not say that it clips: `clips_children` is left unset, and
  `a11y/dump.rs` writes the `clips` state only for scroll viewports.
- Setting `clips_children` on such a node would not do: AccessKit's adapters then drop the children
  outside the clip, and a child that is partly shown, or about to show, should stay reachable.

Measured at 2x: a 24-point section whose height grows on a 300 ms tween, its content drawn against
its bottom edge. 96 ms into the tween the section is 6.5 points tall and shows the content's bottom
6.5 points. The content's bounds are `[36, 26.5, 144.5, 24]`, its whole box, of which 17.5 points
are above the section. Compose reports `[36, 44, 144.5, 6.5]`. In the first frame, with the section
0 tall, Rune reports `[36, 20, 144.5, 24]` and Compose an empty box.

## Request

Bounds of a node inside one or more ancestors that clip (a clip of their own, not only a scroll
viewport) intersected with those ancestors' clip rectangles, and an empty box at the origin when
nothing of the node shows, without `clips_children`, so that every child stays in the tree. The
same applies to the bounds the a11y dump writes, so that a test can read them.

## Evidence

No Rune test yet. The measurements above come from a section on that tween compared with Compose's
`AnimatedVisibility` at the same frames, 16, 112 and 992 ms after the press that opens it and the
one that closes it.
