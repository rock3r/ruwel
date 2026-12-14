# Request: load PNGs over 8192 px a side at a smaller size

Not needed any more: Rune 3c430c61 has this itself (opt-in `ImageLimits`, its f43095acd, #3439). `rune-large-png-rows.patch` was removed on
2026-12-14.

Draft of a request to Rune, written for Ruwel's image loader (#640). It is not filed. The patch
`rune-large-png-rows.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch.

## Goal

An app shows a panorama or a scan larger than 8192 px a side as a thumbnail or fitted to a window.
It asks for a smaller size, so the full image never needs to be in memory.

## The gap, read in source at Rune `4918969f`

`ImageCache::load_scaled` decodes the whole image (`decode_still_raster`, with `image::Limits` of
8192 px a side) and then scales it down (`downsample_rgba_to`, which also refuses a side over
8192 px). A PNG of 8193 × 64 px fails at once with "Image size exceeds limit".

## Measured, on macOS, release

An RGBA PNG loaded with `load_scaled` at 1024 px, each in its own process:

| PNG | Rune `4918969f` | With the change |
| --- | --- | --- |
| 8192 × 8192 (decoded whole) | 370 ms, 290 MB peak | 365 ms, 290 MB peak |
| 8193 × 8193 | fails | 400 ms, 21 MB peak |
| 12000 × 12000 | fails | 845 ms, 21 MB peak |
| 16384 × 16384 | fails | 1380 ms, 29 MB peak |

## Request

In `load_scaled`, decode a non-interlaced PNG over `MAX_SIDE` a row at a time and scale the rows
as they arrive, so memory holds one source row, one row of sums and the result:

- read rows with the `png` crate (`next_row`, `Transformations::normalize_to_color8`), as 8-bit
  RGBA, with the ICC profile applied to each row and the EXIF orientation to the result;
- resample with the same area filter as `downsample_rgba`, written to take one row at a time, so a
  streamed image and one decoded whole give the same bytes;
- keep a limit on the source: the prototype takes up to 32768 px a side and 16384 × 16384 pixels,
  because the decode time grows with the pixels and a small file can declare many.

An interlaced PNG keeps the limit: its first pass covers the whole image, so it cannot stream in
bounded memory. Other formats keep it too.

The same path would cut the memory of a PNG under the limit (290 MB for 8192 × 8192 decoded whole).
That is a separate choice for Rune: the prototype leaves that path as it was.
