# A loop on `Easing::Steps` draws every refresh, though the same steps as `Easing::Piecewise` sleep

Landed: Rune a0965e85 has this itself, its f5baa82c8, for
[anomalyco/rune#11982](https://github.com/anomalyco/rune/issues/11982). Ruwel's spinner uses `Easing::Steps` again since
2026-12-27.

Draft of an issue for Rune, for #434. Filed as [anomalyco/rune#11982](https://github.com/anomalyco/rune/issues/11982). Until then, its spinner wrote the
steps as `Easing::Piecewise` (#804). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`.

A slide on `Easing::Steps(8, End)` with a period of 1 s changes its picture 8 times a second, but it asks for a frame on every refresh. The same eight steps written as `Easing::Piecewise` with flat segments ask for a frame only when the picture changes.

## Measured

A headless `Runtime`, driven as a 60 Hz window drives it: it gets a frame only while `frame` returns true or `wake_deadline` is due. Three seconds each.

| Loop | Frames in 3 s | Refreshes that show another step than a loop drawn on every refresh |
| --- | --- | --- |
| `Steps(8, End)` | 180 | – |
| `Steps(8, End)` with `.fps(8.0)` | 22 | 70 of 180 |
| The same steps as `Piecewise` | 24 | 2 of 180 |

`.fps(8.0)` counts from the last frame and not from the loop's own steps, so it falls behind them.

```rust
LoopSpec::slide(1.0, [0.0, 0.0], [-1.0, 0.0]).easing(Easing::Steps(8, StepPosition::End))
```

## Cause, read in the source

`LoopTrack::dwell_remaining` (`rune-motion/src/looping.rs`) gives the time left in a flat segment. It returns `None` for every easing except `Piecewise`.

## Request

Let `dwell_remaining` also answer for `Easing::Steps`, with the time to the next step.
