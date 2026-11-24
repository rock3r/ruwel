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
| `El::on_key_preview(f)` | `rune-ruwel-input.patch` | Outer-to-inner key-down preview before the focused descendant (including `text_input`) or bubble `on_key` |
| `El::on_window_key(f)` | `rune-ruwel-input.patch` | Every key-down of the window, in tree order, before a key layer, a modal's Escape, previews and the focused element; ignores modal scope but not `inert` (#560) |
| `El::key_layer(f)`, `El::key_layer_up(f)` | `rune-ruwel-input.patch` | Routes window keys to an open focusable popup while focus stays on a control behind it |
| `El::on_any_press(f)`, `rune::el::PressSeen` | `rune-ruwel-input.patch` | Observes every pointer button press (`on_self`, `text_offset`) before target routing without consuming it |
| `El::on_mount(f)` | `rune-ruwel-input.patch` | Runs `f(&mut S, &mut Tx)` once in the same frame the element mounts (like Compose `LaunchedEffect(Unit)`) |
| `El::input_press_drags()`, `PointerEvent::pressing` | `rune-ruwel-input.patch` | Lets `text_input` also report primary `Down`/`Up` to `on_drag` and exposes held-button state on pointer events |
| `El::input_focus_empty_on_release()` | `rune-ruwel-input.patch` | Focuses an empty `text_input` on release inside the box rather than pointer-down |
| `El::input_selection_unfocused()` | `rune-ruwel-input.patch` | Keeps `text_input` selection highlights visible while unfocused |
| `El::input_read_only(bool)` | `rune-read-only-input.patch` | Read-only `text_input` that keeps focus, caret, selection, and Copy while blocking edits and IME |
| `rune::text::word_at(text, offset)` | `rune-ruwel-input.patch` | Returns the word byte range that double-click selects at `offset` |

*(Common upstream `El` methods that are **not** patches: `on_press`, `on_press_tx`, `on_hover_change`, `on_drag`,
`on_key`, `on_key_up`, `on_edit`, `single_line`, `rounded_lines`, `focusable`, `autofocus`, `modal_tx`,
`instant_changes`, `motion`, `transition`, `pin`, `border`, `border_layout`.)*

## Patched Typography, Inspection, and Popup APIs

| API | Patch | Purpose |
|---|---|---|
| `El::trim_lines()` | `rune-line-trim.patch` | Trims half-leading above the first line and below the last line (Compose `LineHeightStyle.Trim.Both`) |
| `El::line_boxes(lift, top, bottom, min_h)` | `rune-line-boxes.patch` | Shifts caret, selection, and link boxes onto Compose's proportional line boxes |
| `El::compose_caret(line_height)` | `rune-compose-caret.patch` | Draws `1 dp` Compose-sized text cursor spans from font ascent/descent |
| `El::inline(at, w, h, align, child)`, `rune::InlineAlign`, `rune::text::measure_inline` | `rune-inline-box.patch` | Places child elements inline inside text runs (`InlineTextContent`) |
| `App::skia_pens`, `WindowSpec::skia_pens`, `Runtime::set_skia_pens`, `rune::text::TextSystem::set_skia_pens` | `rune-skia-pens.patch` | Rounds glyph pen X positions to Skia quarter-pixels instead of CoreText half-pixels |
| `rune::text::set_whole_pixel_widths` | `rune-whole-pixel-widths.patch` | Rounds text widths up to whole device pixels, as Compose does, instead of a 64th of one (process-wide) |
| `App::focus_fallback`, `WindowSpec::focus_fallback`, `Runtime::set_focus_fallback` | `rune-focus-fallback.patch` | With `false`, focus whose element leaves the tree goes nowhere, as in Compose, instead of to a neighbour |
| `ElementInfo::{inset, text_style, text_size, wrap, truncate, text_cut, clips, scroll_axes, raised}` | `rune-element-info.patch` | Exposes laid-out glyph bounds and clip metadata read by `ruwel::layout_lint` |
| `El::native_popup`, `rune::runtime::{popup_surface, popup_api}`, `rune::native_popup_probe` | `rune-popup-*.patch` | Multi-surface native OS popup host and probe |

## Behaviour-Only Patches

- **`rune-pixel-centring.patch`:** Rounds centred flex children to whole device pixels (`roundToInt` half-up) to match
  Compose.
- **`rune-scroll-a11y.patch`:** Keeps off-viewport children of scroll containers in the AccessKit tree for screen
  readers.
- **`rune-underline.patch`:** Sizes and positions text and link underlines from the font's `post` table like Skia.
- **`rune-caret-follow.patch`:** Scrolls a `text_input` caret into view after `on_input_key` edits and when the field
  gains focus.
