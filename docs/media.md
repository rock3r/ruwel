# Media: video, audio and thumbnails on desktop and web

Ruwel plays video and audio, renders GPU video surfaces (`El::video`) and extracts video thumbnails
across macOS, Windows and the browser (`wasm32`, both WebGPU and WebGL2) without bundling video
codecs or adding external crates. Every platform delegates decoding to the operating system or
browser media engine.

| Light (Chrome 158 WebGPU) | Dark (Chrome 158 WebGPU) |
| --- | --- |
| ![The showcase's Media page in the light theme on Chrome 158 WebGPU](img/media-web-light.png) | ![The showcase's Media page in the dark theme on Chrome 158 WebGPU](img/media-web-dark.png) |

## Platform support

| Capability | macOS | Windows | Web (`wasm32`) |
| --- | --- | --- | --- |
| Video and audio playback (`Player`) | AVFoundation | Media Foundation | Hidden `<video>` / `<audio>` + `requestVideoFrameCallback` |
| GPU video rendering (`El::video`) | NV12 `IOSurface` | NV12 `ID3D11Texture2D` | `copyExternalImageToTexture` into cached `Rgba8Unorm` |
| Video thumbnails (`Thumbnails`) | AVFoundation | Media Foundation | Detached `<video>` + `OffscreenCanvas` |
| Bundled video codecs / extra crates | None | None | None |

## Play video or audio

Create a `rune::Player` from a URL, `Blob` URL or file path, attach the window's waker, and draw
video frames with `El::video`:

```rust
let player = rune::Player::new(source);
player.set_looping(true);
player.set_waker(waker);

// In view():
el().size(280.0, 210.0).video(&player, rune::SurfaceFit::Fit)
```

For audio-only streams (WAV, MP3, M4A, Ogg), call `rune::Player::audio(source)`. Playback controls
(`play`, `pause`, `seek`, `seek_fast`, `step`, `set_rate`, `set_muted`, `set_volume`,
`set_looping`) share one API across desktop and web. On the web, `Player::new` starts muted so
autoplay works without a user gesture, and the showcase provides an Unmute button.

## Extract video thumbnails

`rune::Thumbnails` decodes a batch of timestamps off the UI thread and wakes the window as each
frame finishes:

```rust
let strip = rune::Thumbnails::request(source)
    .times([0.15, 0.65, 1.15, 1.65])
    .max_size(160)
    .precision(rune::ThumbnailPrecision::Exact)
    .waker(waker)
    .start();
```

Use `ThumbnailPrecision::NearestKeyframe` for fast scrub previews (`fastSeek` on the web) and
`ThumbnailPrecision::Exact` for frame-accurate filmstrips. Dropping or calling `cancel()` on a
`Thumbnails` handle stops pending decodes cleanly and revokes any temporary `Blob` URLs.

## Web architecture

`rune-web-video.patch` (see [RUNE_PATCHES.md](RUNE_PATCHES.md)) adds the browser backend and
enables `SurfaceRenderer` on `wasm32`:

```mermaid
flowchart LR
    subgraph App["Ruwel / Rune App"]
        PL["Player + El::video"]
        TH["Thumbnails::request"]
    end

    subgraph Web["Web (wasm32 + WebGPU / WebGL2)"]
        VID["HTMLVideoElement / HTMLAudioElement + requestVideoFrameCallback"]
        STAGE["Reusable detached canvas (snapshotPlayerCanvas)"]
        GPU["SurfaceRenderer: copyExternalImageToTexture -> cached Rgba8Unorm"]
        HO["platform/web: Running::needs_gpu CpuFirst handover"]
        OFF["Detached video + OffscreenCanvas"]
    end

    PL --> VID --> STAGE --> GPU
    PL --> HO --> GPU
    TH --> OFF
```

- **Thread-local browser handles (`video/web.rs` + `video/web.js`):** stores `<video>` and
  `<audio>` handles in a thread-local registry so `Player` stays `Send + Sync` with no `unsafe`.
  Frames arrive through `requestVideoFrameCallback` (with a `requestAnimationFrame` fallback);
  requests with custom HTTP headers fetch into a `Blob` URL aborted via `AbortController` on drop.
- **GPU surface upload (`native_surface`):** adds `Format::Rgba` and `Source::WebVideo`, enables
  `SurfaceRenderer` on `wasm32`, and stages each frame through a reusable detached `<canvas>` into
  `wgpu::Queue::copy_external_image_to_texture` targeting a cached `Rgba8Unorm` texture. Staging
  through a detached `<canvas>` avoids Dawn `OperationError` exceptions on software decoders, needs
  no WebGL2 `UNRESTRICTED_EXTERNAL_TEXTURE_COPIES` downlevel flag, stays GPU-backed on hardware
  GPUs with zero CPU pixel readback, and needs no changes to `video.wgsl`.
- **First-frame GPU handover (`platform/web`):** Rune's `CpuFirst` web startup cannot paint
  `El::video` on the 2D CPU canvas; when frame 0 returns `NeedsGpu`, `platform/web` records
  `Running::needs_gpu` so WebGPU/WebGL2 handover completes immediately.

## Measured web performance

Measured in Google Chrome `158.0.8127.36` (SwiftShader Vulkan WebGPU, Ubuntu 24.04, 2 vCPUs):

| Metric | Result |
| --- | --- |
| New external crates in `Cargo.lock` | `0` (reuses `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys`) |
| `copyExternalImageToTexture` throughput (60 uploads + `onSubmittedWorkDone`) | `13.3 ms/frame` (`75 fps` on SwiftShader) |
| WebGPU first presentation (`GpuFirst` / default `CpuFirst` handover) | `1,213.5 ms` / `7,428.9 ms` (`0` console/page/WebGPU errors) |
| Detached `<video>` + `OffscreenCanvas` 4/4 RGBY thumbnails | Within `1/255` of pure Red, Green, Blue, Yellow |
| Exact seeks & thumbnail clicks / pause stability | Exact RGBY matches; `0.00` RGB delta while paused |

## Showcase and verification

Build and serve the web showcase with `./web.sh` (append `#media` or `#media-dark` to open directly
on the Media page). `rune-intui/tests/media_showcase.rs` checks the showcase page in both Light and
Dark themes, and `rune-media`'s `native_surface::` suite verifies `Format::Rgba` across all 256 code
values on GPU.
