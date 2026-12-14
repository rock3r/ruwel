# Request: load JPEGs over 8192 px a side at a smaller size

Not needed any more: Rune 3c430c61 has this itself (opt-in `ImageLimits`, its f43095acd, #3439). `rune-large-jpeg-scaled.patch` was removed on
2026-12-14.

Draft of a request to Rune (proposal 24 on the findings page), written for Ruwel's image loader
(#639). It is not filed. The patch `rune-large-jpeg-scaled.patch` prototypes it, and
[RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the patch.

## Goal

An app shows a large photo, such as a stitched panorama or a scan, as a thumbnail or fitted to a
window. It asks for a smaller size, so the full image never needs to be in memory.

## The gap, read in source at Rune `4918969f`

`ImageCache::load_scaled` decodes the whole image (`decode_still_raster`, with `image::Limits` of
8192 px a side) and then scales it down (`downsample_rgba_to`, which also refuses a side over
8192 px). A JPEG of 8193 × 64 px fails at once with "Image size exceeds limit". Under the limit,
an 8192 × 8192 JPEG scaled to 1024 px peaks at 491 MB, because it is decoded whole first.

## Measured, on macOS, release

A JPEG at quality 85, loaded with `load_scaled` at 1024 px, each in its own process:

| JPEG | Rune `4918969f` | Decoded at 1/8 | at 1/4 | at 1/2 |
| --- | --- | --- | --- | --- |
| 8192 × 8192 (decoded whole) | 372 ms, 491 MB peak | | | |
| 8193 × 8193 | fails | 85 ms, 28 MB | 110 ms, 57 MB | 211 ms, 197 MB |
| 12000 × 12000 | fails | 155 ms, 40 MB | 195 ms, 116 MB | 383 ms, 399 MB |
| 16384 × 16384 | fails | 233 ms, 64 MB | 240 ms, 66 MB | 310 ms, 205 MB |
| 12000 × 64 | fails | 2 ms, 10 MB | | |

Against the 8192 × 8192 JPEG decoded whole and scaled, as PSNR and the largest difference in a
channel:

| Image | 1/8 | 1/4 | 1/2 |
| --- | --- | --- | --- |
| Smooth gradients | 46.9 dB, 3 | 62.9 dB, 2 | 66.4 dB, 1 |
| Stripes and noise | 29.4 dB, 22 | 30.6 dB, 21 | 39.7 dB, 10 |

A 1/8 decode averages each 8 × 8 block in gamma space, where Rune's resampler averages in linear
light, so fine detail comes out a little darker or lighter. 1/4 gains little over 1/8 for twice the
memory.

## Request

In `load_scaled`, decode a JPEG over `MAX_SIDE` at the smallest DCT scale (1/8, 1/4, 1/2) that
covers the size asked for, then scale the rest of the way with the area filter, applying the ICC
profile and the EXIF orientation as the whole decode does. Keep a limit on what is decoded: the
scaled buffer within `MAX_ALLOC`, and a progressive JPEG refused when its coefficients would take
more than `MAX_ALLOC` (they stay at full size whatever the scale). CMYK and samples over 8 bits can
keep the limit.

There are two ways to get the reduced-scale decode:

1. **A second JPEG decoder, `jpeg-decoder` 0.3.** The prototype takes this way: `Decoder::scale`
   does it today. The crate gets little maintenance now that `image` moved to zune-jpeg, and it
   adds a second decoder for the same files. Without its `rayon` feature it adds no other crate.
2. **Reduced-scale decode in zune-jpeg**, the decoder `image` already uses. Version 0.5 has no
   such option. Adding it upstream (an inverse DCT that keeps the top-left 1, 2 or 4 coefficients
   of each row and column of a block, as libjpeg's `scale_num` / `scale_denom` do) keeps one
   decoder, but needs zune-jpeg's maintainers, and either an `image` release that exposes it or
   Rune calling zune-jpeg directly.

The same path would cut the memory of a JPEG under the limit (491 MB for 8192 × 8192 decoded
whole). That is a separate choice for Rune: the prototype leaves that path as it was.
