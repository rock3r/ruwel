# Request: drawing a subtree on a second surface

Draft of a request to Rune, written for the native popups prototype (#387). It was not filed as written. Its need
was filed on 2026-11-22, with the other popup draft, as
[anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369). This draft is kept here as a record of the evidence, and the patch files and `docs/POPUP_HOSTS.md` are the
current state.

## Goal

A popup, a menu or a combo box's list, that stays part of its window's element tree (the
window's `Runtime`, state, handlers and coordinates) but is drawn on a surface of its own, so a
host can show it past the window's edges. Ruwel's popups today are in-window: they are drawn in
the window over its content and kept inside it (`clip_position`,
`rune-intui/src/ruwel/popup.rs:63-65`), so a list opened from a field near the window's bottom
edge is moved up or cut short.

This request is the drawing half, with no platform window: marking the subtree, finding its
instances in the window's paint, and drawing them on another surface with their own renderer and
glyph atlas. Putting that surface on screen is a separate request, the native popup host.

## The gap, read in source at Rune `ba5e7c80`

At Rune `ba5e7c80`, a window paints one instance stream and draws all of it on its one surface,
and nothing in the stream says which element an instance belongs to:

- The window keeps one surface (`window/win.rs:66`) and draws the whole stream on it
  (`window/draw.rs:305`, `renderer.prepare(…, &rt.instances, …)`).
- The paint culls every element to the window's viewport (`runtime/paint/build.rs:59`, with the
  tests at `:424`, `:497` and `:603`), and an element inherits its ancestors' clip
  (`runtime/paint/build.rs:141`). A subtree laid out below the window's bottom edge paints
  nothing.
- A second `Renderer` can't share the window's text atlas: `Renderer::prepare` takes the rows
  that changed and clears them (`render/upload.rs:211`, `:225`), so a second renderer uploading
  from the same atlas never sees the rows the first took. An `Atlas` can be made only inside the
  `text` module (`text/atlas.rs:239`, `pub(super)`).
- An overlay is drawn on its own surface but has its own state and `Runtime`
  (`app.rs:315`, `overlay.rs:317` and `:336`): it isn't part of the window's tree.

## Request

What the prototype has, as a module `runtime::popup_surface` (`popup_surface.rs`):

- `El::native_popup(name)`: marks the element as a popup root named `name` (unique among the
  window's popups). It takes the element's key (`rune.native_popup/<name>`) and makes the subtree
  `El::inert`, so the window's hit test passes every press, hover and scroll through it to what is
  under it (`runtime/input/focus.rs:100`, `el/text.rs:533`). The root must be a trailing child of
  the window's root element.
- The paint (`runtime/paint/build.rs`) neither culls a popup to the viewport nor clips it to its
  ancestors, and records each popup's run of the stream in `Runtime`'s `popup_runs: Split`:
  - `Split::popups()`: each `PopupPaint` with its `name`, root `node`, drawn `rect` in window
    points, `range` in `Runtime::instances` and `exiting` (the root is in its exit motion).
  - `Split::window_instances(all, scratch)`: the stream without the popups' runs, exiting ones
    included. The run ends where the stream first closes a layer the popup didn't open, so the
    window's layers stay balanced.
- `shift_into(src, (dx, dy), out)`: the run moved to another surface's origin: the rect's origin
  and the clip of every instance, a segment's ends, a triangle's corners, a turned layer's pivot.
  `surface_pixels(rect, scale)` is that surface: the origin rounded to device pixels, the size
  grown to cover the rect.
- `PopupRenderer::new(device, format, srgb_blend)` and `draw(gpu, window_atlas, instances,
  popup, scale, view, encoder)`: shifts the run, copies each glyph mask it reads from the window
  atlas's CPU pages into an atlas of its own, points the glyph at the copy, and draws.
- `render_offscreen(gpu, rt, popup)`: the same, headless, into an `Offscreen`, read back as RGBA8.

Nothing the window draws changes with this module alone: `window_instances` and `exiting` are
what a host needs to draw the popups elsewhere and keep the window from drawing them. The native
popup host does that.

## Evidence

Ruwel's first prototype had the patch as `rune-popup-surface.patch`, applied by
`./setup.sh` after Ruwel's other patches and disjoint from them (`tools/bump_rune.py`'s
`check_disjoint`). It adds `popup_surface.rs` and `popup_surface/tests.rs`, declares the module in
`runtime.rs` with the `popup_runs` field, hooks the paint in `runtime/paint/build.rs` and makes
`Atlas::new` `pub(crate)` in `text/atlas.rs`. It builds on Rune with only Ruwel's two other
patches applied; its tests run with all the patches.

- `cd vendor/rune && cargo test -p rune --lib popup_surface`: 11 passed.
  - The popup is the tail of the stream, painted past the window's bottom edge, nothing culled;
    a popup that isn't last splits out too; `visit` follows the subtree; a run ends at the first
    layer end it didn't open; the shift moves every window position; `surface_pixels` rounds.
  - The window's hit test gives the popup no input: a press on the popup's item, inside the
    window, reaches the button under it.
  - A popup of 8 text items rendered offscreen with its own renderer and atlas matches the
    window's own render of the same area pixel for pixel, at 2x. It fails without the copy into
    the popup's atlas (pixel (18, 21) is the fill colour: no text).
  - A frame whose masks don't fit in the popup's atlas starts it over: fails without that (the
    glyph keeps the window atlas's page and coordinates, `[300, 200]`).
- The whole suite, `cargo test -p rune --lib`: 1805 passed, 10 ignored, with all of Ruwel's
  patches applied.
- Size, counted on the patch file without blank lines, comment lines and tests (test files, and
  `#[cfg(test)]` and the lines that declare the test module):

  ```sh
  awk '/^\+\+\+ /{f=$2; t=(f ~ /tests\.rs$/); i=0; next}
       /^\+/{l=substr($0,2); sub(/^[ \t]+/,"",l); if(t||i)next; if(l ~ /^mod tests \{/){i=1; next}
       if(l=="" || l ~ /^\/\// || l ~ /^#\[cfg\(test\)\]/ || l ~ /tests\.rs"\]$/ || l ~ /^mod tests;/)next; n++}
       END{print n}' rune-popup-surface.patch
  ```

  241 lines of code; 628 lines added in all (`grep -c '^+[^+]\|^+$' rune-popup-surface.patch`).

## What the prototype doesn't cover

- The popup root must be a trailing child of the window root, so its instances are one run. What
  paints out of tree order belongs to the window's stream, not the popup's: a matched flight or
  an `El::raise` inside the popup, and retained exits that paint after the popup.
- An ancestor layer holding only the popup's single primitive could be folded by `end_layer`,
  which would move the run's start by one. Not handled.
- Not drawn on the popup's surface: images, native surfaces and videos, `El::cache` layers, text
  drawn from outlines (`FontSmoothing` modes that Windfoil draws), and masks of subpixel text
  (their width is computed, untested).
- The popup's atlas is one 2048x2048 page with no eviction by age. A frame whose masks don't all
  fit starts it over once; a mask that still can't be copied isn't drawn. A popup whose glyphs
  need more than one page in one frame loses some. When the window's atlas no longer has the page
  a glyph's mask was on, the copy fails, so the popup's atlas starts over in every frame that
  draws that glyph: a cost each frame, not a loop (read in source, untested).
- The copies are kept by where they came from in the window's atlas and dropped when that atlas
  evicts a page (`Atlas::resets`). A window atlas with more than one page is untested.
- No input reaches the popup.
- Without a host that draws `window_instances`, the window draws the popup and its exit itself,
  clipped to the window, as before.
