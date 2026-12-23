# Request: a one-shot sequence that starts at its first draw, and says when it ends

**Withdrawn on 2026-12-22. Do not file it as it is.** Rune's own API covers most of the gap. Measured
on Rune's unpatched `dev` branch at `6b12813ddc`: `on_intersection_any` on a wrapper tells when the
element enters the view, `opacity_motion` then fades its child in 200 ms, and `on_anim_complete`
reports the end at 233 ms.

Ruwel cannot use it, so its two patches stay (#804). Measured on 2026-12-23 with Ruwel's crossfade
tests on Rune `e216ae82`: when a commit with `Tx::instant` lands in the frame that starts the fade, the
image goes to full opacity at once. Each image that Ruwel loads makes such a commit, so images that
load together would lose their fades. A sequence is not affected by it.

Draft of a request to Rune, from #635 (an image's crossfade, as Coil's `CrossfadePainter`). It is not
filed. `rune-sequence-first-draw.patch` prototypes its first part (#727) and
`rune-sequence-end.patch` its second (#729), see [RUNE_PATCHES.md](../RUNE_PATCHES.md). The sections below are the text for Rune.

## Goal

An element with a one-shot `El::sequence` can start the sequence's clock in the first frame that
draws it, not in the commit that adds it. An image that loads while it is outside the window, or
inside a scroll viewport that hides it, then fades in when the user scrolls to it, as Compose's
`CrossfadePainter` does: it marks its start time in its first `onDraw`.

## The gap, read in source at Rune `4918969f`

- `runtime/commit/apply.rs` calls `sync_loops` after each commit, and `sync_loops`
  (`runtime/motion/tracks.rs`) gives a new loop track the start `loop_start(scene, id, t)`
  (`runtime/motion/loop_clock.rs`): the commit's node time plus the loop clock's lead. Nothing in that
  path knows whether the node draws.
- So a one-shot sequence plays out on the frame clock while its element draws nothing, and the first
  frame that draws it shows wherever the sequence has got to, or its last beat.

## Measured

A 20 by 20 point element in a 100 by 100 point window, with a two-beat sequence from opacity 0 to 1
in 200 ms on `Easing::LINEAR`, added by an instant commit (`Tx::instant()`, as an app's wake makes
it), with frames every 1/60 s. `ElementInfo::opacity` and the alpha of the element's instance agree in
every frame.

| ms after the commit | 0 | 50 | 100 | 150 | 200 | 300 |
| --- | --- | --- | --- | --- | --- | --- |
| On screen | 0 (not drawn) | 0.25 | 0.5 | 0.75 | 1 | 1 |
| At y 500, moved into the window at 300 ms | 0 (not drawn) | 0.25 (not drawn) | 0.5 (not drawn) | 0.75 (not drawn) | 1 (not drawn) | 1 |

On screen, the sequence is exactly Coil's linear 200 ms crossfade. Off screen, the element first draws
at full opacity: Coil would draw it at 0 in that frame and fade it in over the next 200 ms.

Added by a commit that is not instant, the element's entrance multiplies the sequence: 0.07, 0.31,
0.62 and 0.92 at 50 to 200 ms, and 1 only at 500 ms. An app's wake makes an instant commit, so the
crossfade does not meet this.

## Request

A way to start a one-shot sequence at the element's first draw, as the prototype's
`Sequence::from_first_draw()`: the track holds its first beat until a frame draws the element (an
instance of it, or of its subtree, inside the window and every clip above it), and its phase starts
at that frame's time. Reduce Motion and a settle land it as today. A repeating sequence ignores it.

## Evidence

The prototype's tests are in `crates/rune/src/runtime/tests/first_draw_sequence.rs`:
`a_sequence_starts_in_its_commit` measures the gap (the square moved in draws at 1), and
`a_first_draw_sequence_starts_when_it_is_drawn` the request (0, then 0.25, 0.5 and 1 at 50, 100 and
200 ms). With the request, the square also starts at once when it is partly in the window, starts
when a scroll viewport scrolls it into view, and lands at 1 under Reduce Motion.

## Second part: the end of a one-shot sequence

A crossfade holds the image it fades from until the fade ends, and then lets it go. Nothing in
Rune says when a one-shot sequence has played out, and a window that is idle after the fade runs
no view, so the image stays held. `El::on_visible` is not a stand-in: it reports half of an
element on screen. With the square above at y 95, a quarter of it in the window, the fade plays
from 0 to 1 in 200 ms and `on_visible` never fires.

Request: `El::on_sequence_end(f)`, called once when the element's one-shot sequence has played
out, or when Reduce Motion or a settle lands it, queued after paint as `on_visible` is. The
prototype runs it at 233 ms for the square, whether all of it or a quarter of it shows.
