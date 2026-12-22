# Request: draw a cropped image from where the crop starts

Draft of a request to Rune, for #647. Not filed. The prototype is `rune-crop-origin.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)).

## Goal

An image cropped by `El::pixels_fit` draws the same pixels as that window of the whole image, also
when the crop starts between two texels, as Compose and CSS `object-fit: cover` draw it.

## The gap, measured at Rune `5fc94a9c` with the earlier patches

The paint code rounds the crop's start to a whole texel (`runtime/paint/content/shape.rs`, "the
shader samples from a whole-texel origin"). A cropped, scaled image then sits up to half a texel off,
which shows when it is scaled up, and in an image whose crop changes size.

Measured headless on macOS, in a debug build, with the `async_image_scale` parity fixture: a 160 by
96 px image in boxes of 72 by 40, 40 by 72 and 96 by 64 dp at 2x. The numbers are the mean colour
difference from Coil 3.2.0's `AsyncImage` in the Jewel oracle; the parity budget is 1.0.

| Cell | Before | After |
| --- | --- | --- |
| wide_crop | 1.17 | 0.29 |
| tall_crop | 1.79 | 0.87 |
| large_crop | 1.47 | 0.62 |
| crop_end | 1.31 | 0.29 |

The cells that are not cropped, and the crops that start on a whole texel, draw as before. What is
left comes from the shader mixing texels in linear light, where Compose mixes them in sRGB.

## Request

A crop that starts between two texels samples from there. The prototype draws it as
`PixelsWrap::Extend` draws an image: the whole image placed around the node, with the node as the
window. It needs no change to the shaders. A crop on whole texels keeps today's instance, so an image
drawn texel for texel still takes the fast path. On Vulkan's pinned pipelines, a crop between
texels draws with the general shader and not with `image_fast.wgsl`, which takes no wrapped images;
an origin with a fraction in the shaders would avoid that.
