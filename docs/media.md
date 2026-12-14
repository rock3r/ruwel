# Media: video, audio and thumbnails on desktop and web

Ruwel plays video and audio, renders GPU video surfaces (`El::video`) and extracts video thumbnails
across macOS, Windows, Linux and the browser (`wasm32`, both WebGPU and WebGL2) without bundling
video codecs, linking C media libraries at build time or adding external crates. Every platform
delegates decoding to the operating system or browser media engine.

| Light (Linux Vulkan) | Dark (Linux Vulkan) |
| --- | --- |
| ![The showcase's Media page in the light theme](img/showcase-media-light.png) | ![The showcase's Media page in the dark theme](img/showcase-media-dark.png) |

| Light (Chrome 158 WebGPU) | Dark (Chrome 158 WebGPU) |
| --- | --- |
| ![The showcase's Media page in the light theme on Chrome 158 WebGPU](img/media-web-light.png) | ![The showcase's Media page in the dark theme on Chrome 158 WebGPU](img/media-web-dark.png) |

## Platform support

| Capability | macOS | Windows | Linux | Web (`wasm32`) |
| --- | --- | --- | --- | --- |
| Video and audio playback (`Player`) | AVFoundation | Media Foundation | Runtime-loaded GStreamer 1.x (`dlopen`) | Hidden `<video>` / `<audio>` + `requestVideoFrameCallback` |
| GPU video rendering (`El::video`) | NV12 `IOSurface` | NV12 `ID3D11Texture2D` | NV12 `ByteFrame` (BGRA for odd sizes) | `copyExternalImageToTexture` into cached `Rgba8Unorm` |
| Video thumbnails (`Thumbnails`) | AVFoundation | Media Foundation | GStreamer `playbin` + `appsink` (`sync=false`) | None (Rune 3c430c61 has no web `Thumbnails`) |
| Bundled video codecs / build-time C media deps | None | None | None | None |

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

For audio-only streams (WAV, MP3, M4A, FLAC, Ogg), call `rune::Player::audio(source)`. Playback
controls (`play`, `pause`, `seek`, `seek_fast`, `step`, `set_rate`, `set_muted`, `set_volume`,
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

## Linux architecture

`rune-linux-video.patch` (see [RUNE_PATCHES.md](RUNE_PATCHES.md)) adds the Linux backend to
`rune-media` without build-time headers, `pkg-config` calls or extra crates:

```mermaid
flowchart LR
    subgraph App["Ruwel / Rune App"]
        PL["Player + El::video"]
        TH["Thumbnails::request"]
    end

    subgraph Linux["Linux (Zero Build-Time C Deps)"]
        DL["dlopen libgstreamer-1.0 / gstapp / gstvideo / gobject / glib"]
        DEC["decoder.rs: appsink sync=true + scaletempo + autoaudiosink"]
        STILL["still.rs: sync=false + videoflip auto"]
        GPU["SurfaceRenderer: NV12 ByteFrame -> Vulkan"]
    end

    PL --> DL --> DEC --> GPU
    TH --> DL --> STILL
```

- **Runtime `dlopen` loader (`linux/gst.rs`):** loads `libgstreamer-1.0.so.0`,
  `libgstapp-1.0.so.0`, `libgstvideo-1.0.so.0`, `libgobject-2.0.so.0` and `libglib-2.0.so.0` on
  first use via `libc::dlopen`, with compile-time layout assertions for `GstMapInfo` and
  `GstVideoInfo`.
- **Auto-rotation (`videoflip`):** both live playback and still extraction attach `videoflip` with
  `video-direction = 8` (`GST_VIDEO_ORIENTATION_AUTO`) so rotated streams (such as portrait MP4
  recordings) decode upright.
- **NV12 frames:** even-dimensioned frames pass directly as two-plane NV12 (`1.5 bytes/pixel`,
  62.5% smaller than BGRA) into Rune's `video.wgsl` shader. Odd-dimensioned frames fall back to
  BGRA so chroma subsampling never clips edge pixels.
- **Audio fallback:** live playback inserts `scaletempo` for pitch-preserved playback rates and uses
  `autoaudiosink`, falling back to `fakesink` on headless systems without an audio device.

### Linux runtime packages and missing codecs

Ruwel does not link GStreamer at build time and bundles no codecs. At run time on Linux, playback
and thumbnails load the system GStreamer 1.x libraries and auto-plug whichever decoder plugins are
installed:

- **Core libraries and base plugins:** `libgstreamer-1.0`, `libgstapp-1.0`, `libgstvideo-1.0`,
  `libgobject-2.0`, `libglib-2.0`, and `gstreamer1.0-plugins-base` / `gstreamer1.0-plugins-good`
  (`playbin`, `appsink`, `videoflip`, `scaletempo`, WAV/MP4 demuxers).
- **H.264 decoding:** Ubuntu does not install `gstreamer1.0-libav` by default, and `openh264dec`
  only handles Constrained Baseline H.264. For H.264 High profile clips (including Rune's test
  fixtures), install `gstreamer1.0-libav` (`avdec_h264`) or a working VA-API decoder
  (`gstreamer1.0-vaapi` / `gstreamer1.0-plugins-bad` with a matching GPU VA-API driver):

  ```sh
  # Ubuntu / Debian
  sudo apt-get install gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
      gstreamer1.0-plugins-bad gstreamer1.0-libav

  # Fedora (with RPM Fusion enabled for H.264)
  sudo dnf install gstreamer1-plugins-base gstreamer1-plugins-good \
      gstreamer1-plugins-bad-free gstreamer1-plugin-libav
  ```

- **When GStreamer or a codec plugin is missing:** opening a clip never blocks startup or panics.
  `Player::state()` transitions cleanly to `PlayerState::Failed(msg)` (for example,
  `"Your GStreamer installation is missing a plug-in."` or
  `"libgstreamer-1.0.so.0 is not installed ..."`), `Thumbnails` settles each frame with that error
  in `Thumbnail::error()`, and the showcase's **Media** page replaces the video surface with an
  in-panel error state showing the error text and install hint. On Linux machines without an H.264
  High profile decoder, the H.264 GPU tests in `rune-intui/tests/linux_video.rs` print a skip notice
  instead of failing `cargo test`.

## Web architecture

Rune has a browser backend of its own since 3c430c61 (its #3197), and Ruwel no longer patches it.
The diagram and the list below describe the removed `rune-web-video.patch`. Rune's own backend
differs: it has no web `Thumbnails`, and it sends no custom HTTP headers. This section needs a
rewrite for Rune's backend:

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

## Measured performance

### Linux (Ubuntu 24.04, 2 vCPUs, Mesa Lavapipe Vulkan)

| Metric | Result |
| --- | --- |
| Linux `ldd` linked C media/codec libraries | `0` (only `libc`, `libm`, `libgcc_s`) |
| New external crates in `Cargo.lock` | `0` |
| H.264 `320×240 @ 30 fps` first frame / steady decode | `35.4 ms` / `0.50 ms/frame` (`2,000 fps`) |
| H.264 `640×360 @ 60 fps` first frame / steady decode | `43.9 ms` / `1.12 ms/frame` (`890 fps`) |
| H.264 `1280×720 @ 30 fps` NV12 decode + Vulkan render | `140.9 ms` first frame / `36.2 ms/frame` (`27.6 fps` on Lavapipe) |
| NV12 vs BGRA frame memory (`1280×720`) | `1.38 MB` vs `3.69 MB` (`62.5%` reduction) |
| 4 exact thumbnails (`320×240` H.264 / VP9 WebM / `720p` H.264) | `152.2 ms` / `162.9 ms` / `941.7 ms` |
| WAV audio-only open (`44.1 kHz`, `1.5 s`) | `13.2 ms` |

### Web (Google Chrome `158.0.8127.36`, SwiftShader Vulkan WebGPU)

| Metric | Result |
| --- | --- |
| New external crates in `Cargo.lock` | `0` (reuses `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys`) |
| `copyExternalImageToTexture` throughput (60 uploads + `onSubmittedWorkDone`) | `13.3 ms/frame` (`75 fps` on SwiftShader) |
| WebGPU first presentation (`GpuFirst` / default `CpuFirst` handover) | `1,213.5 ms` / `7,428.9 ms` (`0` console/page/WebGPU errors) |
| Detached `<video>` + `OffscreenCanvas` 4/4 RGBY thumbnails | Within `1/255` of pure Red, Green, Blue, Yellow |
| Exact seeks & thumbnail clicks / pause stability | Exact RGBY matches; `0.00` RGB delta while paused |

## Showcase and verification

Open the **Media** page natively (`cargo run --bin showcase`, or `--snap media` / `--snap
media-dark`) or in a browser via `./web.sh` (append `#media` or `#media-dark`).
`rune-intui/tests/media_showcase.rs` checks the showcase page in both themes across platforms,
`rune-intui/tests/linux_video.rs` verifies Linux GStreamer RGBW playback, overlay painter order,
single-frame stepping, auto-rotation, thumbnails and audio probing, and `rune-media`'s
`native_surface::` suite verifies `Format::Rgba` across all 256 code values on GPU.
