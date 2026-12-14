# Ruwel's Patches on Vendored `rune`

## Contents

- [How Patched `rune` Works in Ruwel](#how-patched-rune-works-in-ruwel)
- [Patched `El` Builders and Input Primitives](#patched-el-builders-and-input-primitives)
- [Patched Typography, Inspection, and Popup APIs](#patched-typography-inspection-and-popup-apis)
- [Behaviour-Only Patches](#behaviour-only-patches)

---

## How Patched `rune` Works in Ruwel

Ruwel pins an upstream `rune` commit in `./setup.sh` (`vendor/rune`) and applies `rune-*.patch` on top
(`docs/RUNE_PATCHES.md`). These APIs compile in Ruwel (and in any project using Ruwel's patched `vendor/rune`), **not**
in an unpatched upstream `rune` checkout. Always note when code relies on a patched API.

## Patched `El` Builders and Input Primitives

| API | Patch | Purpose |
|---|---|---|
| `El::on_focus_change(f)` | `rune-on_focus_change.patch` | Calls `f(&mut S, focused: bool, &mut Tx)` when the focused node itself gains or loses focus; a second handler, and a second `on_hover_change`, `on_window_focus` or pointer move handler, runs after the first (#488, #561) |
| `El::on_window_key(f)` | `rune-ruwel-input.patch` | Every key-down of the window, in tree order, before a key layer, a modal's Escape, previews and the focused element; ignores modal scope but not `inert` (#560) |
| `El::key_layer(f)`, `El::key_layer_up(f)` | `rune-ruwel-input.patch` | Routes window keys to an open focusable popup while focus stays on a control behind it |
| `El::on_any_press_seen(f)`, `rune::el::PressSeen` | `rune-ruwel-input.patch` | Observes every pointer button press (`on_self`, `text_offset`) before target routing without consuming it (Rune's own `on_any_press` gives a `PointerEvent` only) |
| `El::input_press_drags()` | `rune-ruwel-input.patch` | Lets `text_input` also report primary `Down`/`Up` to `on_drag` |
| `El::input_focus_empty_on_release()` | `rune-ruwel-input.patch` | Focuses an empty `text_input` on release inside the box rather than pointer-down |
| `El::input_selection_unfocused()` | `rune-ruwel-input.patch` | Keeps `text_input` selection highlights visible while unfocused |
| `rune::text::word_at(text, offset)` | `rune-ruwel-input.patch` | Returns the word byte range that double-click selects at `offset` |

*(Common upstream `El` methods that are **not** patches: `on_press`, `on_press_tx`, `on_hover_change`, `on_drag`,
`on_key`, `on_key_up`, `on_edit`, `single_line`, `rounded_lines`, `focusable`, `autofocus`, `modal_tx`,
`instant_changes`, `motion`, `transition`, `pin`, `border`, `border_layout`. Rune also has these on its own since
4918969f, where Ruwel had patches before: `on_key_preview`, `on_mount`, `on_any_press`, `PointerEvent::pressing`,
`read_only`, `inline` with `rune::InlineBox`, `text::measure_inline`, `reveal_caret_on_focus`, and the
`ElementInfo` fields `inset`, `text_style`, `text_size`, `wrap`, `truncate`, `text_cut`, `clips`, `scroll_axes`,
`raised`.)*

## Patched Typography, Inspection, and Popup APIs

| API | Patch | Purpose |
|---|---|---|
| `El::trim_lines()` | `rune-line-trim.patch` | Trims half-leading above the first line and below the last line (Compose `LineHeightStyle.Trim.Both`) |
| `El::line_boxes(lift, top, bottom, min_h)` | `rune-line-boxes.patch` | Shifts caret, selection, and link boxes onto Compose's proportional line boxes |
| `El::compose_caret(line_height)` | `rune-compose-caret.patch` | Draws `1 dp` Compose-sized text cursor spans from font ascent/descent |
| `App::skia_pens`, `WindowSpec::skia_pens`, `Runtime::set_skia_pens` | `rune-skia-pens.patch` | Rounds glyph pen X positions to Skia quarter-pixels instead of CoreText half-pixels |
| `rune::text::set_whole_pixel_widths` | `rune-whole-pixel-widths.patch` | Rounds text widths up to whole device pixels, as Compose does, instead of a 64th of one (process-wide) |
| `App::focus_fallback`, `WindowSpec::focus_fallback`, `Runtime::set_focus_fallback` | `rune-focus-fallback.patch` | With `false`, focus whose element leaves the tree goes nowhere, as in Compose, instead of to a neighbour |
| `El::native_popup`, `rune::runtime::{popup_surface, popup_api}`, `rune::native_popup_probe` | `rune-popup-*.patch` | Multi-surface native OS popup host and probe |

## Behaviour-Only Patches

- **`rune-pixel-centring.patch`:** Rounds centred flex children to whole device pixels (`roundToInt` half-up) to match
  Compose.
- **`rune-scroll-a11y.patch`:** Keeps off-viewport children of scroll containers in the AccessKit tree for screen
  readers.
- **`rune-underline.patch`:** Sizes and positions text and link underlines from the font's `post` table like Skia.
- **`rune-web-video.patch`:** Enables `rune::Player`, `rune::Thumbnails`, and `El::video` GPU uploads
  (`copyExternalImageToTexture`) on `wasm32`, including first-frame CPU-to-WebGPU handover.
- **`rune-web-animated-images.patch`:** Decodes animated GIF, WebP, APNG, and AVIF on `wasm32` via WebCodecs
  `ImageDecoder` (with 256 MiB mip-chain budget degradation, `createImageBitmap` fallback, and reduced-motion freeze).
- **`rune-linux-video.patch`:** Adds Linux `rune::Player` (video/audio) and `rune::Thumbnails` via runtime `dlopen`
  of system GStreamer 1.x with zero build-time C dependencies.
- **`rune-image-loader.patch`:** `ImageCache::load_transformed` runs an app's function on a decoded image's
  sRGB pixels before the mips, for Ruwel's `image::Transformation`.
- **`rune-popup-images.patch`:** Draws images (icons, check marks, pictures) on native popup surfaces, from the
  window's own textures.
