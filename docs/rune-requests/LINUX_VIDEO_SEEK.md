# Linux: after a seek, `presented_time` is the seek's target and not the frame's own time

Not needed any more: Rune a0965e85 has this itself, its dae9474bf, for
[anomalyco/rune#11987](https://github.com/anomalyco/rune/issues/11987). That part of `rune-linux-video.patch` was
removed on 2026-12-27.

Draft of an issue for Rune, for #795. Filed as [anomalyco/rune#11987](https://github.com/anomalyco/rune/issues/11987). The prototype is `rune-linux-video.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`, Linux x86-64, GStreamer 1.28.2. The same with `avdec_h264` and with `openh264dec`.

`Player::presented_time` promises the frame's own timestamp "rather than the requested seek target". On Linux it gives the target. The picture itself is right.

## Measured

`rgbw.mp4` from Rune's fixtures: four frames, at 0, 0.25, 0.5 and 0.75 s, in red, green, blue and white. The player is paused, and the picture is read from the player's surface after each seek.

With `Clock::Display`, as in a window:

| `seek` | Picture | `presented_time` | The frame's time |
| --- | --- | --- | --- |
| 0.10 | red | 0.10 | 0 |
| 0.30 | green | 0.30 | 0.25 |
| 0.60 | blue | 0.60 | 0.50 |
| 0.90 | white | 0.90 | 0.75 |

With `Clock::Virtual`, as in a headless run, a seek backward from 0.90 to 0.60 gives blue and 0.625, the middle of the frame. A short seek forward gave the right time. There Rune reads on without a GStreamer seek.

## Cause

After an accurate seek, the buffers that reach the `appsink` are clipped to the target. GStreamer alone, without Rune, gives these for the same clip, with both decoders:

| Seek | Buffer start | Buffer duration | Buffer end | The frame |
| --- | --- | --- | --- | --- |
| 0.10 | 0.10 | 0.15 | 0.25 | 0 to 0.25 |
| 0.30 | 0.30 | 0.20 | 0.50 | 0.25 to 0.50 |
| 0.60 | 0.60 | 0.15 | 0.75 | 0.50 to 0.75 |
| 0.90 | 0.90 | 0.10 | 1.00 | 0.75 to 1.00 |

Rune takes the buffer's start as the frame's time (read in the source). With `Clock::Virtual`, Rune seeks to the middle of the frame, which gives the 0.625.

## Request

Report the frame's own start. The end of the clipped buffer is still right, so for a clip with a constant frame rate the start is one frame before the end.
