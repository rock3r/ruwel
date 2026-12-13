# Request: decode images off the browser's thread on the web

Draft of a request to Rune, written for Ruwel's image loader on the web (#637). It is not filed,
and there is no patch: the measurements below are from Rune `4918969f` with Ruwel's patches.

## Goal

A web app loads a large image without freezing the page: its animations, scrolling and input go on
while the image decodes, as they do on native, where Rune decodes on a task thread.

## The gap, read in source at Rune `4918969f`

On the web, `rune_core::task::spawn` queues the work as a task on the browser's thread, the only
thread a page has. `ImageCache::load`, `load_scaled` and `svg` decode bytes there in one piece:
the PNG, JPEG and APNG decoders are the `image` crate's, compiled to WebAssembly, and the SVG
rasterizer is resvg's. No frame draws until the decode ends. `rune-web-animated-images.patch`
already decodes animated GIF and WebP with the browser's WebCodecs `ImageDecoder`, in 4 ms slices;
an APNG passed as bytes still decodes in WebAssembly.

## Measured

Headless Chrome 158 on an Apple M1 Max, a frame every 16.7 ms before each decode. The
longest frame while one 4096 × 4096 source decodes, straight through `ImageCache` (Ruwel's check
`#image-loader-frames`, run by `rune-intui/tests/web/image_loader.mjs`):

| Source | Call | Longest frame |
| --- | --- | --- |
| PNG, RGBA gradient | `load_scaled(bytes, 4096.0, 1.0)` | 517 ms |
| APNG, 2 frames | `load(bytes)` | 1067 ms |
| SVG, gradient and circle | `load_scaled(bytes, 4096.0, 1.0)` | 1817 ms |

## Request

Decode encoded images off the browser's thread on the web, and keep the result pending until
then, as an `Image` already is while its decode runs. Two ways, which can combine:

1. **The browser's own decoders.** `createImageBitmap(blob)` decodes PNG, JPEG, WebP and GIF off
   the page's thread in Chrome and Edge, the browsers Ruwel's web build targets, and WebCodecs `ImageDecoder` (which the animated
   image patch uses) decodes APNG frames too. The pixels come back as an `ImageBitmap`, which
   `copyExternalImageToTexture` uploads without a copy through WebAssembly memory. The colour
   handling must stay Rune's: `colorSpaceConversion: "none"` and Rune's own ICC step, or the
   browser's conversion to sRGB with the result checked against Rune's.
2. **A worker for Rune's own decoders.** A Web Worker running the same WebAssembly decodes in
   Rune's code, so the pixels match native exactly; it needs the module shared with a worker and
   the bytes and pixels moved across (`postMessage` with transfer). SVG has no browser decoder that
   gives the same pixels as resvg, so resvg in a worker is the way for SVG.

Until then, an app on the web should ask for images at the size it draws them.
