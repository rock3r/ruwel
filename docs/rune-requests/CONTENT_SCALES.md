# Request: Compose's content scales for a fitted image

Draft of a request to Rune, written for Ruwel's `async_image` (#647). It is not filed. The patch
`rune-content-scales.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch.

## Goal

An image fitted to an element draws as Compose's `Image` and Coil's `AsyncImage` do for each of
Compose's seven content scales, from the first frame. Three of them, `FillWidth`, `FillHeight` and
`Inside`, choose between showing the whole image and cropping it from the element's size, which
only layout knows.

## The gap, measured at Rune `4918969f` with the earlier patches

- `SurfaceFit` has `Fit` and `Fill`. An app that wants `FillWidth` picks one of them from the
  element's size, which it learns in `on_layout`, after the first frame drew with the size
  unknown.
- `pixels::fit_in` rounds the image's size and offset to whole device pixels for `Fit` only.
  Compose rounds a drawn bitmap's size and its offset for every content scale, so a cropped image
  sits up to half a pixel away from Compose's.

Measured headless with the `async_image_scale` parity fixture: a 160 by 96 px image, loaded at its
own size, in boxes of 72 by 40, 40 by 72 and 96 by 64 dp at 2x, with each content scale centred,
and Crop and None at the corners. The numbers are the mean colour difference from Coil 3.2.0's
`AsyncImage` in the Jewel oracle; the parity budget is 1.0 (bold: over it). "Before" is Ruwel
choosing the fit in `on_layout`; "after" is this request.

| Cell | First frame, before | First frame, after | After layout, before | After layout, after |
| --- | --- | --- | --- | --- |
| wide_fit | 0.00 | 0.00 | 0.00 | 0.00 |
| wide_crop | **1.06** | 0.76 | **1.06** | 0.76 |
| wide_fill_bounds | 0.00 | 0.00 | 0.00 | 0.00 |
| wide_fill_width | **13.45** | 0.76 | **1.06** | 0.76 |
| wide_fill_height | 0.00 | 0.00 | 0.00 | 0.00 |
| wide_inside | 0.00 | 0.00 | 0.00 | 0.00 |
| wide_none | 0.00 | 0.00 | 0.00 | 0.00 |
| tall_fit | 0.04 | 0.04 | 0.04 | 0.04 |
| tall_crop | 0.90 | 0.90 | 0.90 | 0.90 |
| tall_fill_bounds | 0.00 | 0.00 | 0.00 | 0.00 |
| tall_fill_width | 0.04 | 0.04 | 0.04 | 0.04 |
| tall_fill_height | **79.45** | 0.90 | 0.90 | 0.90 |
| tall_inside | 0.04 | 0.04 | 0.04 | 0.04 |
| tall_none | 0.00 | 0.00 | 0.00 | 0.00 |
| large_fit | 0.00 | 0.00 | 0.00 | 0.00 |
| large_crop | 0.71 | 0.93 | 0.71 | 0.93 |
| large_fill_bounds | 0.01 | 0.01 | 0.01 | 0.01 |
| large_fill_width | 0.00 | 0.00 | 0.00 | 0.00 |
| large_fill_height | **19.28** | 0.93 | 0.71 | 0.93 |
| large_inside | **40.98** | 0.00 | 0.00 | 0.00 |
| large_none | 0.00 | 0.00 | 0.00 | 0.00 |
| crop_start | 0.61 | 0.00 | 0.61 | 0.00 |
| crop_end | 0.23 | 0.68 | 0.23 | 0.68 |
| none_start | 0.00 | 0.00 | 0.00 | 0.00 |
| none_end | 0.00 | 0.00 | 0.00 | 0.00 |

## Request

1. `SurfaceFit::FillWidth`, `SurfaceFit::FillHeight` and `SurfaceFit::Inside`, and
   `SurfaceFit::scale(node, source)`, the scale of each, used wherever Rune fits an image or a
   surface.
2. `fit_in` places each axis on its own: an image shorter than the node draws smaller, placed by
   the anchor, and a longer one covers the node and shows the window the anchor picks. `Fit` and
   `Fill` are the cases where every axis is shorter or every axis is longer.
3. At unscaled rest, the image's size and offset round to whole device pixels for every fit and for
   an unscaled image, half a pixel up, as Compose does. `Fit` draws exactly as it does today.

Not asked: a crop that starts between two texels. Rune's shader samples from a whole-texel origin,
which shifts a cropped, scaled-up image by up to half a pixel (`large_crop`, 0.93).
