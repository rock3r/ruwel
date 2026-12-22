# Request: images on a popup's surface

**Withdrawn on 2026-12-22. Do not file it.** The problem was measured only with Ruwel's popup patches.
In the source of Rune's `dev` branch at `6b12813ddc`, a popup has a runtime of its own and uploads its
own images. That was read, not measured.

Draft of a request to Rune, for #548. Not filed. It builds on the popup surface of
[POPUP_SURFACE.md](POPUP_SURFACE.md), filed with the popup host as
[anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369): without that surface there is
nothing to fix.

## Goal

An image inside a subtree that is drawn on a second surface draws there as it draws in the window.

## The gap, read in source at Rune `4918969f`

A second `Renderer` on the same device can't draw a runtime's images:

- The instances are there. A `KIND_IMAGE` instance names a page of the runtime's `ImageAtlas`, and
  a `Renderer` draws it from its own `images`, the textures `Renderer::upload_images` made.
- `upload_images` takes a page's changed rows and clears them (`page.dirty.take()`,
  `render/upload.rs`). When the window's renderer has uploaded a page, a second renderer that
  calls `upload_images` on the same atlas makes an empty texture and marks the whole page dirty, so
  the two upload whole pages in turn, and each page is on the GPU twice.
- The textures can't be reached from outside `render`: `Renderer::images` is private.

## Request

A way for one `Renderer` to draw from another's image pages on the same device. Two calls are
enough:

1. One that uploads what changed and returns the pages' textures, in page order.
2. One that has a renderer bind those textures in place of its own pages.

## Evidence

`rune-popup-images.patch` is a prototype of it: 23 lines in `render/upload.rs`
(`Renderer::popup_images`, `Renderer::share_images`), and a call at each place a popup's surface is
drawn.

`crates/rune/src/popup_surface/tests.rs`, measured headless on macOS:

| Test | Without the patch | With it |
| --- | --- | --- |
| `a_popup_draws_its_images_as_the_window_would`: an image, one tinted at half opacity and one tiled, at 2x | The first pixel of the image is the popup's fill, (124, 124, 124), where the window draws (255, 255, 128) | All 32,000 pixels of the popup are the window's |
| `a_popup_on_another_display_draws_its_images_at_that_scale`: the same popup at 2x, its window at 1x | The images are missing | All pixels are those of a popup of a 2x window |
| `a_popup_shows_an_image_that_changes_and_lets_go_of_it_when_it_closes`: one image set to red, then to green | Transparent both times | Red, then green |

Run them with `cargo test -p rune --lib popup_surface` in `vendor/rune` after `./setup.sh`.
