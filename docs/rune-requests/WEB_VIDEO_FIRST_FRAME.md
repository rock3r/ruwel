# Request: show a paused web clip's first frame without a panic

Draft of a request to Rune, for #781. Not filed. The prototype is `rune-web-video-first-frame.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)).

## Goal

A web app that shows a clip with `El::video` before it plays draws the clip's first frame, as on native.

## The gap, measured at Rune `5fc94a9c`

In Chromium the app panics instead, and the page stops:

```text
panicked at wgpu-30.0.1/src/backend/webgpu.rs:2835:14: called `Result::unwrap()` on an `Err` value:
OperationError: Failed to execute 'copyExternalImageToTexture' on 'GPUQueue': Failed to import texture
from video element that doesn't have back resource.
```

It happens in headless Chrome 159.0.8154.113 and in a window of Chromium 156.0.8078.129, on an Apple
M1 Max with WebGPU. WebGL2, other browsers and other systems were not measured. Rune `8d5f8571` still
loads clips the same way (read in source, not run).

The same happens without Rune. A detached, paused `<video>` in Chrome 159, headless, five loads of
each, copied with `copyExternalImageToTexture`; all five gave the same result, with a 22 kB clip and a
68 MB one:

| Setup | Copy at `loadeddata` | Copy 1.5 s later | Sent of the 68 MB clip (mean) |
| --- | --- | --- | --- |
| `preload="metadata"`, as Rune does | fails | fails | 6.0 MB |
| `metadata`, `requestVideoFrameCallback` before `src` | works | works | 13.4 MB |
| `metadata`, the callback at `loadeddata` | fails | works | 14.7 MB |
| `metadata`, then a seek to the same time | fails | works | 14.3 MB |
| `auto` | works | works | 25.6 MB |

`readyState` is 4 each time the copy fails, so waiting for it doesn't help. "Sent" is what a local
server had handed over after about 2 seconds.

## Request

1. Call `requestVideoFrameCallback` on a video element before setting its `src`, and not only while the
   clip plays. The prototype does this, and the first frame shows.
2. Don't let a frame that can't be copied stop the app. wgpu's `Queue::copy_external_image_to_texture`
   unwraps the browser's error, so this needs a change there, or a check before the call. The prototype
   doesn't do this.
