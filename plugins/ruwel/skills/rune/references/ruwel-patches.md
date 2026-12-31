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
| `El::on_window_key(f)` | `rune-input-requests.patch` | Every key-down of the window, in tree order, before a key layer, a modal's Escape, previews and the focused element; ignores modal scope but not `inert` (#560) |
| `El::input_focus_empty_on_release()` | `rune-input-requests.patch` | Focuses an empty `text_input` on release inside the box rather than pointer-down; touch stays as in Rune |
| `El::on_any_press(f)` (change) | `rune-input-requests.patch` | Also hears the press that ends a middle-click autoscroll (Windows, Linux). That press does nothing else |
| `El::on_any_release(f)` | `rune-popup-outside-click.patch` | Observes every release of a button that went down in the window, after its click, without taking it |

*(Common upstream `El` methods that are **not** patches: `on_press`, `on_press`, `on_hover_change`, `on_drag`,
`on_key`, `on_key_up`, `on_edit`, `single_line`, `rounded_lines`, `focusable`, `autofocus`, `modal_tx`,
`instant_changes`, `motion`, `transition`, `pin`, `border`, `border_layout`. Rune also has these on its own since
4918969f, where Ruwel had patches before: `on_key_preview`, `on_mount`, `on_any_press`, `PointerEvent::pressing`,
`read_only`, `inline` with `rune::InlineBox`, `text::measure_inline`, `reveal_caret_on_focus`, and the
`ElementInfo` fields `inset`, `text_style`, `text_size`, `wrap`, `truncate`, `text_cut`, `clips`, `scroll_axes`,
`raised`.)*

## Patched Typography, Inspection, and Popup APIs

| API | Patch | Purpose |
|---|---|---|
| `El::line_boxes(lift, top, bottom, min_h)` | `rune-line-boxes.patch` | Shifts caret, selection, and link boxes onto Compose's proportional line boxes |
| `El::compose_caret(line_height)` | `rune-compose-caret.patch` | Draws `1 dp` Compose-sized text cursor spans from font ascent/descent |
| `App::skia_pens`, `WindowSpec::skia_pens`, `Runtime::set_skia_pens` | `rune-skia-pens.patch` | Rounds glyph pen X positions to Skia quarter-pixels instead of CoreText half-pixels |
| `rune::text::set_whole_pixel_widths` | `rune-whole-pixel-widths.patch` | Rounds text widths up to whole device pixels, as Compose does, instead of a 64th of one (process-wide) |
| `El::native_popup`, `rune::runtime::{popup_surface, popup_api}`, `rune::native_popup_probe` | `rune-popup-*.patch` | Multi-surface native OS popup host and probe |

## Behaviour-Only Patches

- **`rune-pixel-centring.patch`:** Rounds centred flex children to whole device pixels (`roundToInt` half-up) to match
  Compose.
- **`rune-scroll-a11y.patch`:** Keeps off-viewport children of scroll containers in the AccessKit tree for screen
  readers.
- **`rune-line-trim.patch`:** Gives a text with Rune's `El::text_box_trim` and `El::rounded_lines` Compose's height:
  the nearest whole device pixel, and never shorter than the font. (`El::trim_lines` was a patch, and is gone.)
- **`rune-underline.patch`:** Sizes and positions text and link underlines from the font's `post` table like Skia.
- **`rune-linux-video.patch`:** Adds Linux `rune::Player` (video/audio) and `rune::Thumbnails` via runtime `dlopen`
  of system GStreamer 1.x with zero build-time C dependencies.
- **`rune-image-loader.patch`:** `ImageCache::load_transformed` runs an app's function on a decoded image's
  sRGB pixels before the mips, for Ruwel's `image::Transformation`.
- **`rune-popup-images.patch`:** Draws images (icons, check marks, pictures) on native popup surfaces, from the
  window's own textures.
- **`rune-popup-corners.patch`:** Writes the right colour on the anti-aliased corners of a popup's snap.
