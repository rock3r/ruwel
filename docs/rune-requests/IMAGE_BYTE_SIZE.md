# Request: report the bytes a decoded image holds

Not needed any more: Rune 3c430c61 has this itself (`Image::decoded_bytes`, its 1a1a6ab76, #2779). `rune-image-byte-size.patch` was removed on
2026-12-14.

Draft of a request to Rune, written for Ruwel's image loader (#641). It is not filed. The patch
`rune-image-byte-size.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch.

## Goal

A cache of decoded images that is limited by bytes needs to know how many bytes each image holds,
an animated one included. Coil counts a bitmap by `Bitmap.getAllocationByteCount`; a Rune app has no
such number.

## The gap, read in source at Rune `4918969f`

- `Image::size()` reports the first mip's size. An app can guess the rest of the mip chain from it,
  but the guess depends on how Rune builds the chain: each level halves the last, rounding down but
  at least 1, until 1 × 1. A thin image's chain is shorter than a square one's.
- An animation's other frames are in `Decoded::motion`, which is private. Nothing tells an app how
  many frames an image has, so it cannot count them at all.

Ruwel counted a still image as width × height × 4 × 2, an upper bound, and kept every animation out
of its byte-limited cache.

## Measured, on macOS, release

| Image | Ruwel's count | Bytes Rune holds | Decode |
| --- | --- | --- | --- |
| PNG, 256 × 256 | 524,288 | 349,524 | 1.2 ms |
| PNG, 1000 × 8 | 64,000 | 42,976 | 0.1 ms |
| GIF, 256 × 256, 10 frames | none | 3,495,240 | 8.0 ms |
| GIF, 256 × 256, 100 frames | none | 34,952,400 | 81.1 ms |

The guess is 50% too high for a still image, and an animation of 100 frames holds 100 times a still
image's bytes.

## Request

Add `Image::byte_size(&self) -> Option<u64>` to `rune-image`: the bytes of decoded pixels the image
holds, every mip level of every frame. `None` while the image decodes, and after a decode failed.
It does not count GPU textures or atlas pages, which the renderer owns and frees on its own.

```rust
pub fn byte_size(&self) -> Option<u64> {
    let decoded = self.decoded()?.ok()?;
    let chain = |mips: &[Mip]| mips.iter().map(|m| m.pixels.len() as u64).sum::<u64>();
    let frames = decoded.motion.as_ref().map_or(0, |m| m.frames.iter().map(|f| chain(f)).sum());
    Some(chain(&decoded.mips) + frames)
}
```

It reads what is already decoded, so it costs one pass over the mip levels and allocates nothing.

## What Ruwel does with it

Ruwel counts every cached value by `byte_size`, but keeps an animation that plays out of its strong
level all the same. Rune's atlas keeps an animation's start, keyed by its pixels, while anything
holds those pixels, so a cache that held them would make a hit resume the animation where a window
last drew it: measured, a 3-frame GIF of 100 ms frames, drawn again 0.2 s after it stopped, showed
its first frame for 33 ms. Coil keeps no animation in memory either. A request to restart an
animation that no frame drew would let a cache keep it; Ruwel files one only if a real case needs it.

## Tests

`crates/rune-image/src/byte_size_tests.rs` in the patch checks a still image, a thin one, 10 and
100 frame GIFs, `load_scaled`'s first frame of a GIF, and a pending and a failed image, against
mip chains computed from the level sizes alone.
