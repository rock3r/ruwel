# Web: a clip that is shown before it plays often stays blank

Not needed any more: Rune a0965e85 has this itself, its e96318ab3, for
[anomalyco/rune#11986](https://github.com/anomalyco/rune/issues/11986). `rune-web-video-first-frame.patch` was removed on
2026-12-27.

Draft of an issue for Rune, for #781. Filed as [anomalyco/rune#11986](https://github.com/anomalyco/rune/issues/11986). The prototype is `rune-web-video-first-frame.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`, Chrome 159.0.8154.113 (headless, WebGPU, macOS on Apple silicon). Other browsers were not tested.

A page that shows a paused `Player::new(MediaSource::from("clip.mp4"))` with `El::video` often draws an empty box and not the first frame. The box was still empty 2.5 s after the video had loaded.

## Measured

`rgbw.mp4` from Rune's fixtures, whose first frame is red. A new page load each time, with a screenshot 2.5 s after the video's `readyState` was 2 or more. A script added to the page logged each copy to the texture. For the second row, the script also called `requestVideoFrameCallback` on each video element when it was created.

| Setup | Red frame in the screenshot |
| --- | --- |
| Rune as it is | 1 of 8 loads (the first, with an empty cache) |
| The same page, with the callback requested before the element gets its `src` | 8 of 8 loads |

In the other loads the console shows:

```text
rune-gpu: copyExternalImageToTexture failed: OperationError: Failed to execute 'copyExternalImageToTexture' on 'GPUQueue': Failed to import texture from video element that doesn't have back resource.
```

When the screenshot was taken, the video was paused at 0 with `readyState` 4. The state at the time of the copy was not logged.

## Cause, read in the source

- `rune-media-av/src/video/web/element.rs` sets `preload="metadata"` and the `src` without a frame callback. The callback is requested only while the clip plays.
- `rune-media-surface/src/native_surface/pipeline/importer/frame.rs` calls `copy_external_image_to_texture`, which only logs an error. Rune marks the frame as uploaded before that copy. Without another `loadeddata`, `seeked` or `resize` event, a paused clip does not try again.

## Request

Call `requestVideoFrameCallback` on a video element before setting its `src`. One call was enough in the measurement.

Separately, a copy that fails could keep the last good frame and try again at the next frame event. That was not tested.
