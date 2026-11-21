# Request: let a stepped loop sleep between its steps

Draft of a request to Rune, written for Ruwel's spinner (#434). It is not filed. The patch
`rune-stepped-loops.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch.

## Goal

A periodic loop whose value changes only at known times asks for a frame only at those times. Ruwel's
spinner is a slide on `Easing::Steps(8, End)` over one second, as Jewel's spinner moves a frame
every 125 ms: its picture changes 8 times a second, and the window should draw 8 frames a second
for it, not one on every display refresh.

## The gap, read in source and measured at Rune `ba5e7c80` with the earlier patches

- `runtime/paint/build.rs` sets `loops_active` for every visible running loop that has no
  `frame_interval`, and `runtime/frame.rs` then counts the frame as animating, so the window draws
  on every refresh. Nothing asks the loop when its value next changes.
- The one loop kind with a lower rate, `LoopKind::OpacityCycle`, wakes every `1 / fps` from the
  last frame, not at the loop's own times, so a stepped loop on it would drift off its steps and
  could skip one.

Measured with a window holding only Ruwel's 16 point spinner, counting `App::on_frame_drawn` calls
over 3 s after a 1 s warm-up, on macOS at 60 Hz: 180 frames, 60.0 a second, without the patch, and
24 frames, 8.0 a second, with it. Headless, a window-like run of 250 ms
(`the_spinner_turns_by_itself_at_jewels_pace` in `rune-intui/src/ruwel/progress_motion_tests.rs`)
draws 15 frames, 2 of them new pictures, without the patch, and 2 frames with it.

## Request

`LoopTrack::next_change(now)`: for a running slide on `Easing::Steps(n, _)` at full amplitude, the
time of its next step boundary; `None` for every other loop and while a stepped slide waits for its
delay, warms up or cools down. Where a visible loop would set `loops_active`, a loop with a next
change sets the loop wake to that time instead, converted to the window clock as a pending start
is. The visibility, hidden window, Reduce Motion and time scale checks stay as they are. The
prototype wakes at the boundary itself, so a frame there samples the step a frame drawn on every
refresh would; a boundary that rounds a hair early wakes again at once and the next refresh draws
the step.

The same hook could later serve other loops whose values are piecewise constant.

## Evidence

`crates/rune/src/runtime/tests/stepped_loops.rs`, two tests, both passing with the patch:

| Test | What it shows |
| --- | --- |
| `a_stepped_slide_wakes_only_at_its_steps` | A 1 s slide on 8 steps asks for no continuous frame and first wakes at 0.125 s. A 60 Hz window-like run over 1.1 s draws 8 frames, each within one refresh of its step. Stepped refresh by refresh next to a slide drawn every frame, it shows the same offset at every refresh. |
| `an_eased_slide_still_draws_every_frame` | An ease-in-out slide still draws all 30 frames of a 0.5 s run. |

Run them with `cargo test -p rune --lib stepped_loops` in `vendor/rune` after `./setup.sh`.
