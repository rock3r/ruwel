# Request: straight alpha of an sRGB-blended frame

Draft of a request to Rune, for #550. Not filed.

## Goal

A PNG with transparent pixels keeps their colour when the frame is blended in sRGB.

## The gap, measured at Rune `4918969f`

`render::surface_alpha::straight_alpha` un-premultiplies in linear light: it decodes each channel,
divides it by the alpha and encodes it again. That is right for a target whose premultiplied values
are linear. With `App::srgb_blend` on, the default, the target holds encoded values times alpha, so
they come out too dark.

Measured with our popup frames (`rune-popup-headless.patch`), a white box with rounded corners at
2x:

| Alpha | Read | Right |
| --- | --- | --- |
| 14 | 80 | 255 |
| 92 | 148 | 255 |
| 155 | 194 | 255 |
| 237 | 245 | 255 |

`drag_out/mod.rs` calls the same function. We read that call but did not measure it.

## Request

A `straight_alpha` that takes whether the frame is blended in sRGB, and then divides the encoded
values. `rune-popup-corners.patch` adds it as a second function, with a test.
