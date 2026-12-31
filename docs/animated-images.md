# Animated images

Ruwel plays animated GIF, WebP, APNG and AVIF sequences across desktop and the browser (`wasm32`)
without adding JavaScript decoders or extra crates. On desktop Rune uses its native decoders; on
the web Rune decodes every frame through the browser's WebCodecs `ImageDecoder` API and falls back
to `createImageBitmap` (frame 0) when `ImageDecoder` is absent.

![Animated GIF and WebP frames decoded through WebCodecs ImageDecoder in Chrome 158 WebGPU](img/media-web-anim-frames.png)

## Show an animated image

Load encoded bytes with `rune::ImageCache::load` (or a URL with `ImageCache::url` on the web) and
pass `image.pixels()` to `El::pixels_fit`:

```rust
let cache = rune::ImageCache::new(waker); // in AppSpec::setup
let gif = cache.load(include_bytes!("spinner.gif"));
let webp = cache.load(include_bytes!("preview.webp"));

// In view():
el().size(64.0, 64.0).pixels_fit(gif.pixels(), rune::SurfaceFit::Fit)
```

- **Playback and visibility:** frames advance on Rune's frame clock only while the element is drawn
  in a visible window; hidden or scrolled-out animations schedule no wakes.
- **Reduced motion:** when reduced motion is active (`prefers-reduced-motion: reduce` on the web or
  `Runtime::set_system_reduced_motion(true)` on desktop), animated images stop at the frame they show and
  schedule no timer wakes. An image that loads later stays on frame 0. `ruwel::fonts::app` does this with Rune's
  `Tx::set_animated_images_paused`, so an app that calls it itself can change it.
- **Scaled loads:** `ImageCache::load_scaled` always decodes frame 0 only, matching native Rune.

## Architecture on `wasm32`

Rune wires the WebCodecs `ImageDecoder` into `rune-image`, and stops the animations that Ruwel pauses under reduced
motion:

```mermaid
flowchart LR
    APP["ImageCache::load / url"] --> SNIFF["from_url.js: bytes.slice() + sniffAnimatedMime"]
    SNIFF -->|"ImageDecoder supported & frameCount >= 2"| DEC["WebCodecs ImageDecoder (4 ms slices)"]
    SNIFF -->|"still image or unsupported browser"| BMP["createImageBitmap (frame 0)"]
    DEC -->|"total footprint <= 256 MiB"| SLICES["land_in_slices: build mips + drop raw frame"]
    DEC -->|"over 256 MiB budget"| STILL["Degrade cleanly to frame 0"]
    SLICES --> PAINT["content.rs: the frame for the image's clock"]
    STILL --> PAINT
    BMP --> PAINT
```

Key design decisions:

- **Synchronous slice copy before `await`:** `wasm-bindgen` passes `&[u8]` as a view into WebAssembly
  linear memory, which detaches if memory grows while an async browser call is pending.
  `decodeImageAnimated` calls `bytes.slice()` before the first `await`.
- **256 MiB animation budget:** before decoding each frame, `decodeWithImageDecoder` sums the exact
  RGBA8 byte size of every mip level (`(w / 2).max(1)` × `(h / 2).max(1)` down to `1×1`, which
  accounts accurately for narrow or tall frames such as `8192×1`) against Rune's 256 MiB budget and
  degrades oversized animations cleanly to frame 0.
- **Incremental main-thread work and cancellation:** frame decoding yields every 4 ms via
  `nextTask()`, and `land_in_slices` builds linear-premultiplied mip chains one slice at a time,
  dropping each raw RGBA frame buffer as soon as its mip chain completes and aborting early if the
  `Image` handle is dropped.
- **Frame delays and loop counts:** frame delays of 10 ms or less clamp to 100 ms to match native
  `animated.rs` and browser behaviour; WebCodecs `repetitionCount` (`0` = 1 play, `Infinity` = loop
  forever) maps to `Motion::plays`.

## Showcase and verification

Open the **Media** page in the showcase natively (`cargo run --bin showcase`) or in Chrome via
`./web.sh` (append `#media` or `#media-dark`). The GPU integration test in
`rune-intui/showcase/tests/animated_images.rs` checks all four frames of both GIF and WebP assets and verifies
that both freeze on frame 0 under reduced motion.
