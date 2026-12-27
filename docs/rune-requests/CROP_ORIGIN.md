# A cropped image is drawn up to half a texel off

Not needed any more: Rune a0965e85 has this itself, its 714c25d75, for
[anomalyco/rune#11985](https://github.com/anomalyco/rune/issues/11985). `rune-crop-origin.patch` was removed on
2026-12-27.

Draft of an issue for Rune, for #647. Filed as [anomalyco/rune#11985](https://github.com/anomalyco/rune/issues/11985). The prototype is `rune-crop-origin.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`.

`El::pixels_fit` with `SurfaceFit::Fill` rounds the start of the crop to a whole texel. When the crop starts between two texels, the image is drawn up to half a texel away from its place. It shows most when the image is scaled up.

## Measured

The same picture drawn two ways at 2x with the CPU painter (`cpu_boot`): with `Fill`, and as the whole image with `Stretch` behind a clipped box of the same size. The whole image lands on whole pixels each time. The difference is the mean over the color channels, out of 255, without the outer pixel.

| Image | Box, pt | The crop starts at texel | Drawn from | Mean difference | Largest |
| --- | --- | --- | --- | --- | --- |
| 20 × 12 | 40 × 16 | 2.00 | 2 | 0.30 | 9 |
| 20 × 12 | 40 × 15 | 2.25 | 2 | 10.52 | 81 |
| 20 × 12 | 40 × 14 | 2.50 | 3 | 16.52 | 58 |
| 80 × 48 | 80 × 32 | 8.00 | 8 | 0.04 | 1 |
| 80 × 48 | 80 × 33 | 7.50 | 8 | 4.53 | 12 |
| 180 × 120 | 60 × 24 | 24.00 | 24 | 0.00 | 0 |
| 180 × 120 | 60 × 25 | 22.50 | 23 | 1.95 | 6 |

Crops that start on a whole texel match closely, with a largest difference of 9. The others don't.

## Cause, read in the source

`rune-runtime-paint/src/runtime/paint/content/shape.rs` adds `(crop[0] * iw).round()` and `(crop[1] * ih).round()` to the image's origin in the atlas. It does not round the size of the crop. `SurfaceFit::source_point` (`rune-image/src/place.rs`) maps points with the exact crop, so it and the drawn image disagree. When a smaller mip level is drawn, the rounding is to that level's texels.

## Request

Draw a crop that starts between two texels from there. Crops on whole texels can keep today's path.

Until then, an app can place the image itself with `pixels_wrap` and `PixelsWrap::Extend`.
