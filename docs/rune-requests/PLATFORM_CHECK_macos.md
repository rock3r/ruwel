# Platform check of Rune requests 12 to 22: macOS

This page records the macOS part of the platform check for Rune requests 12 to 22. The same check
runs on Windows 11, Linux X11 and Linux Wayland. Each section gives the verdict, the numbers, the
test counts with and without the patch, the commands, and any difference with its cause and a
proposed fix.

## Summary

| Issue | Request | macOS result |
|---|---|---|
| 12 | A text field's press for the app, and whether a press is held | Pass (headless) |
| 13 | Laid-out text size, truncation and clip axes on `ElementInfo` | Pass (headless) |
| 14 | Key preview on ancestors | Pass (headless) |
| 15 | `on_mount` in the mounting commit | Pass (headless) |
| 16 | Elements set in a text's lines | Pass (headless) |
| 17 | Blend in sRGB by default | Pass, after two fixes to the draft (see the section) |
| 18 | Read an image's ICC profile | Pass |
| 19 | Read-only text input | Pass (headless) |
| 20 | Colour-manage macOS windows as sRGB | Mostly fixed upstream; the rest is not run |
| 21 | Keep the caret in view | Pass (headless) |
| 22 | Glyph pens on Skia's quarter pixels | Pass |
| 11 | Popups at the screen edges and on a second display | Not run: only one display is attached |

The gate rows (gate.yml on the test Mac) are left empty for the coordinator to fill.

## Where the measurements were made

- The machine is a MacBook Pro (Apple M1 Max) with its built-in Liquid Retina XDR display only. The
  display runs at 3456 × 2234 at 2x. `system_profiler SPDisplaysDataType` was run outside the
  sandbox and lists one display.
- The OS is macOS 27.2.1 (26B131) and the compiler is Rust 1.99.1.
- Ruwel is at `87384a3` (origin/main when the check started). Rune is at `745f98ec` with every
  patch that `./setup.sh` applies.
- Builds used the shared target directory `~/.cache/ruwel-target`.
- The owner was using the desktop during the runs. The on-screen oracle takes no focus. No test
  sent synthetic input, and no Ruwel or Rune window was opened on screen.

### The on-screen goldens

`./run_parity.sh` (without `--focus-tests`) found no cache entry for this machine, so it captured
all 66 fixtures on screen twice. Capture a completed. Capture b stopped at
`checkboxes/real_cb_tri_indeterminate` with this error: "Jewel is not in the state the step intends:
cb_tri should be hovered, Jewel has hovered=false". The `real_*` steps move the real pointer, and
the owner was using the mouse at the same time. This is the likely cause, but it was not proven. The
whole run took 28 min 36 s and failed at that point. No goldens went to the cache.

The Rune side was therefore compared with the goldens of capture a only. The comparison ran the
same steps as `run_parity.sh` from `B=...` to the end: Rune snapshots, `cargo test`, the comparator,
the ring check and the warning check. One capture is weaker than the gate, which needs two captures
that agree. The two runs being compared use the same goldens, so the difference between them comes
only from the patch.

| Run | Command | Result |
|---|---|---|
| Base, full gate | `./run_parity.sh` | Golden capture b failed (see above) |
| Base, Rune side vs capture a | the steps from `B=...` in `run_parity.sh`, with `out/jewel_screen` = `out/jewel_screen_a` | `FAILED CHECKS: 0`, 10 min 45 s |
| Gate on the test Mac, base | for the coordinator | |

## Rune's own library tests, base

`cargo test -p rune --lib` in `vendor/rune`, with every carried patch: 2367 passed, 1 failed, 13
ignored, in 13 min 55 s.

The failing test is
`runtime::tests::scroll_children::scroll_xy_with_direct_children_scrolls_both_axes_and_warns_on_trailing_growth_sibling`
(`assertion failed: !layout_diagnostics::warned_at("growth-sibling:")`). It passes when it runs
alone (see issue 21). It also fails in every full run below. It appears to depend on a diagnostic
that another test running at the same time writes, so this report treats it as noise. That cause
was not investigated.

## Ruwel's tests, base

`cargo test` in `rune-intui`: 817 passed, 0 failed, 5 ignored, in 9 min 42 s.

## How the test counts with and without a patch were made

Issues 12 to 16 and 19 add API to Rune: `input_press_drags`, `PointerEvent::pressing`, the
`ElementInfo` fields, `on_key_preview`, `on_mount`, `El::inline` and `input_read_only`. Their tests
call that API. `git grep` at `745f98ec` (Rune without Ruwel's patches) finds none of these names
(0 files each). So without the patch, these tests do not build, which counts as a failure. A clean
"without" build for each of these patches was not made, for two reasons. Later patches overlap
their files: `git apply -R` of each patch's source part fails, for example on
`runtime/selection/click.rs` and `runtime/elements.rs`. Also, each build of the Rune test binary
takes about 14 min.

Issue 21 adds no API, so its source change was reversed and its tests were run.

## 12. A text field's press for the app, and whether a press is held

Verdict: **pass** on macOS (headless).

- With the patch, the three Rune tests pass: `input_press_drags_sends_a_press_down_and_up_to_on_drag_and_editing_goes_on`,
  `a_pointer_move_says_whether_a_press_is_held_also_after_its_field_went_away` and
  `input_focus_empty_on_release_focuses_an_empty_field_when_a_press_comes_up_inside_it`.
- With the patch, both Ruwel tests in `fixtures::tooltip_text_field` pass:
  `a_press_in_the_text_field_hides_its_tooltip_as_jewels_does`, which is the 8-step sequence, and
  `the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does`, which covers
  the focus on mouse-button-up.
- Without the patch, the tests do not build (see the section above).
- The on-screen comparison against capture a passed: `tooltip_text_field` had 0 failed checks.

## 13. Laid-out text size, truncation and clip axes on ElementInfo

Verdict: **pass** on macOS (headless).

- With the patch, the Rune test `reports_laid_out_text_truncation_clips_and_scroll_axes` passes.
- With the patch, all 49 tests in `ruwel::layout_lint` pass, the overflow cases among them.
- Without the patch, the tests do not build: `text_size` is not in Rune `745f98ec`.

The overflow cases (a 222 pt label in boxes of 189, 160 and 60 pt) were not measured
separately in this run. This report does not say which of the 49 tests cover them.

## 14. Key preview on ancestors

Verdict: **pass** on macOS (headless).

- With the patch, the four Rune tests pass: `previews_run_outermost_first_before_the_focused_elements_keys`,
  `an_ancestors_preview_takes_a_key_before_the_focused_control`,
  `previews_see_a_focused_fields_keys_first` and `a_key_layer_comes_before_the_previews_behind_it`.
- With the patch, the three Ruwel tests in `fixtures::got_it_behaviour` pass, the combo scenario
  `escape_reaches_the_anchor_before_its_combo_box` among them.
- Without the patch, the tests do not build: `on_key_preview` is not in Rune `745f98ec`.
- The on-screen comparison of `got_it_behaviour` against capture a passed.

## 15. on_mount in the mounting commit

Verdict: **pass** on macOS (headless).

- With the patch, the three Rune tests pass: `a_mount_is_heard_in_the_frame_that_mounts_it`,
  `a_mount_is_heard_once_until_the_element_mounts_again` and
  `a_mount_that_mounts_another_is_heard_in_the_same_frame`.
- With the patch, the Ruwel test `fixtures::got_it_timeout::tests::the_timeout_dismisses_as_jewels_does`
  passes. This is the log at the click step.
- Without the patch, the tests do not build: `on_mount` is not in Rune `745f98ec`.

## 16. Elements set in a text's lines

Verdict: **pass** on macOS (headless).

- With the patch, the seven Rune tests in `inline_slot_tests.rs` pass.
- With the patch, the Ruwel test `ruwel::got_it::tests::inline_content_draws_in_boxes_and_names_the_body_with_its_text`
  passes.
- The on-screen comparison of `got_it_inline` against capture a passed. The 33.0 pt and 33.5 pt line
  heights are part of that fixture's tree checks.
- Without the patch, the tests do not build: `El::inline` is not in Rune `745f98ec`.

## 17. Blend in sRGB by default

Verdict: **pass, after two fixes to the draft.** The draft does not apply to Rune `745f98ec`, so
it was rebased.

- As rebased, the draft broke Ruwel's popups in headless snapshots: 968 failed checks. With a
  one-line fix, the parity run is unchanged: 0 failed checks, and 0 of 633 snapshots change.
- The "sRGB video-path pixel difference" is a real colour error, not rounding. It affects video with
  the BT.709 transfer function, by up to 16 levels. A shader fix makes the video colour tests pass.

### Rebasing the draft

The draft `rune-srgb-default.patch` was made on Rune `ba5e7c80`. It does not apply to `745f98ec`.
Of its 43 files, 20 no longer exist there under the same path; for example, `desktop.rs` moved to
`tooling/virtual_desktop.rs`.

Only the source part was rebased: 10 files, measured with `git diff --stat`. It contains these
changes:

- The default becomes sRGB blending: `srgb_blend: true` in `Runtime`, `Renderer` and
  `SurfaceRenderer`.
- `OFFSCREEN_FORMAT` becomes `Rgba8Unorm`, and a new `OFFSCREEN_FORMAT_LINEAR` is `Rgba8UnormSrgb`.
- `with_srgb_blend` builders are added.
- The format idiom in `hot.rs`, `tooling/headless.rs` and `text/pixel_compare.rs` changes.
- The virtual desktop compositor stays linear.

The draft's edits to Rune's test files, which make 58 tests ask for linear blending, were not
rebased. On the Ruwel side, the format idiom changes in `inspector.rs` (once), `showcase.rs`
(twice), `memo.rs` (once) and `fixtures/buttons.rs` (once): the linear branch names
`OFFSCREEN_FORMAT_LINEAR`.

### Parity with the rebased draft

These runs are on screen, against the goldens of capture a, with the steps of `run_parity.sh` from
`B=...`.

| Run | Failed checks | Snapshots changed (of 633) | Trees changed (of 555) |
|---|---|---|---|
| Base | 0 | – | – |
| Rebased draft | **968** | 142 | 167 |
| Rebased draft + configure fix (below) | **0** | **0** | 0 |

The changed snapshots are all in fixtures with popups, tooltips or menus. For example,
`popup_submenus` has 25, `speed_search_trees` 13 and `got_it_content` 10.

**Cause:** `tooltips/shown.tree.json` shows the tooltip under a new node,
`rune.native_popup/tt_tip`. The tooltip moved from the window to a native popup host, so the
window's snapshot no longer shows it. The parity checks then fail on its missing pixels and on the
changed tree.

The cause was isolated in two steps:

1. With only `Runtime`'s default put back to `false`, `tooltips/shown.png` is byte-identical to the
   base.
2. `Runtime::configure` calls `set_srgb_blend(srgb_blend)`. On a runtime that started linear, that
   call set `dirty = true`. With sRGB as the default, the call changes nothing, so the runtime
   starts its first frame clean. Ruwel's popups (the popup prototype patches) then go to the native
   host.

**Fix, measured:** make `configure` mark the runtime dirty whatever the old default was. The
prototype does this with `set_srgb_blend(!srgb_blend); set_srgb_blend(srgb_blend)`. With it,
`tooltips/shown.png` is byte-identical to the base, and the full comparison gives 0 failed checks
with 0 changed snapshots. A real fix in Rune would set `dirty` directly.

Two things should be followed up:

- That a popup goes to a different host depending on an incidental dirty flag is a weakness of the
  popup prototype in its own right. It belongs to the popup epic.
- The issue text says that "every parity fixture but one measured colours in linear light". That
  claim does not hold for the snapshots on macOS. The snapshots come from `App`, which already
  blends in sRGB, so the sRGB default changes none of their pixels. Only runtimes that tests build
  with `Runtime::new` change.

### Rune's tests with the rebased draft

`cargo test -p rune --lib`, with the 10 source files rebased but no test file changed: 2338 passed,
30 failed, 13 ignored.

The 30 failures are in these modules:

| Module | Failures |
|---|---|
| `render::layers` | 10 |
| `runtime::tests` | 6, one of them the noisy scroll test |
| `native_surface::gpu_tests` | 2 |
| `system_material::tests` | 2 |
| `text::quality_tests` | 2 |
| `el::text`, `image::pixels`, `render::backdrop_tests`, `render::breaker`, `render::surface_alpha`, `runtime::focus`, `runtime::line_clamp_tests`, `runtime::truncate_tests` | 1 each |

Leaving out the noisy test, 29 tests depend on the old linear default. The draft found 58 such
tests at `ba5e7c80`. The draft's approach still applies: each such test asks for linear blending
explicitly. The layer tests show the expected kind of change. For example, a 50 % grey that a test
builds in linear light reads 188 when blended linearly and 128 when blended in sRGB.

### The sRGB video-path pixel difference

This is a **real difference, not rounding.**

In `native_surface/video.wgsl`, sRGB blending (`u.color.z == 2`) returns the decoded R'G'B' values
as they are (`if u.color.z > 1.5 { return x; }`). It ignores the frame's transfer function.
Linear blending decodes a frame tagged `Transfer::Bt709` with the inverse BT.709 curve, and the
sRGB target encodes the result. So with sRGB blending, a BT.709 frame shows its BT.709-coded values
as if they were sRGB.

Computed from the two curves, the sRGB output differs from the linear path, and from Rune's own CPU
reference (`native_surface::linear`), by up to **16 levels**. Examples of input code → correct
sRGB value:

| Input code | 16 | 32 | 51 | 54 | 64 | 128 | 192 | 235 |
|---|---|---|---|---|---|---|---|---|
| Correct sRGB value | 31 | 48 | 67 | 70 | 79 | 140 | 198 | 237 |

At code 54 the difference is 16 levels. With sRGB blending, video draws darker in the shadows and
mid-tones.

Who is affected: macOS frames whose CoreVideo transfer function is ITU-R 709
(`native_surface/macos.rs`), every Windows Media Foundation frame (`video/windows/mf.rs`), and
Rune's synthetic test frame. Frames tagged sRGB (the default `ColorInfo`) are correct.

The test failure confirms it:
`native_surface::gpu_tests::video_gpu_colour_sharpness_geometry_and_lifetime` fails, and so does
its `_on_metal` version. The message is
`native=false Nv12Video Bt601 Bt709 [145, 54, 34]: [0, 255, 1, 255] != [1, 255, 3]`. The test stops
at the first wrong pixel, so the 16-level maximum comes from the curves, not from the test.

**Fix, measured:** pass a fourth mode, "sRGB blending with BT.709 transfer", from `pipeline.rs`. In
it, the shader decodes with the inverse BT.709 curve and encodes with the sRGB curve. With the fix,
`cargo test -p rune --lib -- native_surface` gives 22 passed and 0 failed. Both video colour tests
now pass, on the wgpu and the Metal backend.

The second test, `render::layers::filter_tests::filtered_video_and_image_page_match_primitive_source`,
is rounding. A white image page under a blur filter differs from the same white primitive by at
most 1 level. The difference is in 52 pixels (156 channel values), and alpha is identical. The test
asserts exact equality. With sRGB blending it should allow ±1. The video part of this test comes
after the image part, so it did not run.

### Branch for the gate

The branch is `claude/platform-17-srgb` at `9c2f78365b15a3e3ff5a468f087b9ee0ca94152e`, on
`87384a3`. It contains these changes:

- `rune-srgb-default.patch`: the rebased source part, the `configure` fix and the BT.709 video fix,
  12 Rune files.
- The patch appended to `setup.sh`.
- Ruwel's five idiom changes.
- `cargo clippy --all-targets -- -D warnings` in `rune-intui` passes.

The branch is not pushed. Rune's test files are not updated on it, so `cargo test -p rune` shows
the 29 failures above, minus the 2 video tests.

| Run | Result |
|---|---|
| Rune side vs capture a, with the patch | `FAILED CHECKS: 0`, 0 of 633 snapshots changed |
| Gate on the test Mac, with the patch | for the coordinator |
| Gate on the test Mac, without (`87384a3`) | for the coordinator |

## 18. Read an image's ICC profile

Verdict: **pass.**

The draft `rune-icc-decode.patch` does not apply to Rune `745f98ec`, because `Cargo.toml` and
`decode()` moved. It was rebased without changing its code: `to_srgb`, the `icc_profile()` read
and the four tests. `moxcms` 0.8.1 was already in `Cargo.lock`, and only the `rune` entry gained
the dependency line.

### Unit tests

With the patch, all four pass: `a_display_p3_png_decodes_to_srgb`,
`an_srgb_or_untagged_png_keeps_its_bytes`, `a_broken_profile_keeps_the_bytes` and
`alpha_survives_the_conversion`. The full library gave 2368 passed and 1 failed (the noisy test).
Without the patch, the tests do not exist: the patch adds the test file.

### Comparison with ColorSync

The test image is a 1000 × 1000 sweep, so every pixel has a different colour. Display P3 and Adobe
RGB (1998) were embedded with `sips --embedProfile`. JPEG copies were made at quality 95. The
references were made with `sips --matchTo "sRGB Profile.icc"`, saved as PNG.

| File | Max difference from ColorSync | Channel values that differ by 1 / 2 / 3 or more (of 3,000,000) |
|---|---|---|
| P3 PNG | 2 | 99,039 / 80 / 0 |
| Adobe RGB PNG | 2 | 131,276 / 108 / 0 |
| P3 JPEG | 25 | 324,894 / 42,584 / 16,410 |
| Adobe RGB JPEG | 30 | 358,174 / 36,472 / 10,530 |

The JPEG rows mostly measure the JPEG decoders, not the colour conversion. This was checked as
follows: ColorSync decoded the same JPEGs to PNG (`sips -s format png`), and the patch then
converted those pixels. That gives a maximum difference of 2 for P3 (67 values at 2) and 2 for
Adobe RGB (88 values at 2). The colour conversion is therefore within 2 levels of ColorSync on
macOS. The issue text says "0 to 1"; that run had fewer colours. The larger JPEG difference comes
from the `image` crate's decoder against Apple's, and it is there with or without the patch.

### Cost in a release build

The program is a stand-alone copy of `decode()` and `to_srgb()` from the patch, built with the same
`image` 0.25.10 and `moxcms` 0.8.1 in `--release`. Each figure is the median of 25 runs on the
1000 × 1000 image, with and without the conversion in the same loop.

| File | Without (ms) | With (ms) | Added (ms) |
|---|---|---|---|
| P3 PNG | 1.946 | 3.737 | 1.79 |
| P3 JPEG | 3.023 | 4.881 | 1.86 |
| Adobe RGB PNG | 1.949 | 3.741 | 1.79 |
| Adobe RGB JPEG | 3.020 | 4.816 | 1.80 |
| sRGB-tagged PNG | 1.935 | 1.935 | 0.00 |
| sRGB-tagged JPEG | 3.010 | 3.016 | 0.01 |
| Untagged PNG | 2.273 | 2.272 | 0.00 |

The conversion costs about 1.8 ms per megapixel in release. The probe of 125 colours makes an
sRGB-tagged file cost nothing measurable.

**Binary size:** Rune's `one_snap` example in `--release` is 31,710,304 bytes without the patch and
31,716,704 bytes with it. That is 6,400 bytes more (0.02 %), because `image` already links
`moxcms`.

## 19. Read-only text input

Verdict: **pass** on macOS (headless).

- With the patch, the seven Rune tests pass, from `an_unbound_field_takes_no_focus` to
  `formatting_bolds_an_editable_rich_field`.
- With the patch, the Ruwel test `ruwel::text_field::tests::a_read_only_field_takes_the_focus_but_not_text`
  passes.
- Without the patch, the tests do not build: `input_read_only` is not in Rune `745f98ec`.
- The on-screen comparison of every fixture passed against capture a.

## 20. Colour-manage macOS windows as sRGB

Verdict: **the main part is fixed upstream; the rest is not run.**

Rune `745f98ec` already contains upstream commit `53baebed`, "fix(gpu): a Metal surface keeps its
window's sRGB tag (#902)". It removes `layer.setColorspace(None)` from the Metal surface's
configure. That is the change that the draft's test checks, and the upstream changelog gives the
same kind of numbers: `#3b82f6` showed as P3 59, 130, 246 instead of 78, 128, 238.

So the draft `rune-macos-colorspace.patch` no longer applies: `gpu/metal/surface.rs`,
`platform/macos.rs` and `window/create.rs` fail. Only these parts of the draft are not upstream,
read in source:

- `NSWindow.colorSpace` = sRGB, for the wgpu-hal backend.
- The overlay windows.
- The `MacColorSpace::Unmanaged` opt-out.

Not run on screen: measuring it means opening a Rune window (`colorspace_probe`) on the owner's
desktop. That window may take the focus while the owner is working, and it was not tried. The
headless snapshots cannot show the difference, because the tag only changes how the window server
shows the pixels.

**Proposed next step:** rebase the remaining parts onto `745f98ec`. Then re-measure the five patches
on the wgpu-hal backend, where upstream changed nothing, with the screen free.

## 21. Keep the caret in view

Verdict: **pass** on macOS (headless).

| Run | Rune tests in `caret_follow_tests` |
|---|---|
| With the patch | 3 of 3 pass |
| Without its source change (`git apply -R` of `keys.rs` and `focus.rs`, test file kept) | 2 fail, 1 passes |

The two that fail are `a_line_break_the_key_handler_types_keeps_the_caret_in_view` (line 51) and
`a_field_that_gains_the_focus_shows_its_caret` (line 92). The one that passes is
`a_line_break_rune_types_keeps_the_caret_in_view`. It is the control case, where Rune already
follows the caret.

- Command: `cargo test -p rune --lib -- caret_follow_tests scroll_xy_with_direct_children`.
- In the same command, the noisy scroll test passed when it ran without the full suite.
- With the patch, the Ruwel `caret` and `text_area` tests pass: 8 and 3.

## 22. Glyph pens on Skia's quarter pixels

Verdict: **pass.**

### Rune's tests with the option on

The defaults were set to `skia_pens: true` in `TextSystem` (`text.rs`) and in `RuntimeConfig`
(`app/config.rs`), so every Rune test runs with the option on. `cargo test -p rune --lib` then gave
2367 passed, 1 failed and 13 ignored. The failure is the same noisy scroll test as in the base, so
the option breaks no Rune library test. Rune's integration tests (`crates/rune/tests/`) were not
run.

### glyph_offsets against on-screen Jewel

Jewel's side is the capture a golden, captured on screen at 2x. Rune's side is the fixture's
snapshot, `--fixture glyph_offsets --scene normal --scale 2`. Each row gives the shift of the
line's ink centre, Rune minus Jewel, in pixels. Ink is weighted by darkness.

| Text | Ruwel with skia_pens (main) | Ruwel with skia_pens off |
|---|---|---|
| r | +0.01 | +0.01 |
| E | +0.01 | +0.01 |
| Er | +0.02 | −0.07 |
| Err | +0.03 | −0.11 |
| Error | +0.04 | −0.15 |
| rrrrrrrr | 0.00 | −0.25 |
| Terror | +0.02 | −0.22 |
| Mirror | +0.03 | −0.23 |

To turn the option off, `fonts.rs` was changed to `skia_pens(false)` in its two places and the
fixture was snapped again. With the option, every line is within 0.04 px of Jewel. Without it, the
shift grows with the number of glyphs after the first. This matches the issue's numbers from gate
runs 44887316694 and 44891912236 to within 0.02 px with the option and 0.04 px without it, except
"Er" without the option: −0.07 here, +0.06 in the issue. That row was not investigated.

In the full comparison against capture a, `glyph_offsets` had 0 failed checks. The Ruwel test
`glyph_pens_sit_on_skias_quarter_pixels` passes.

There is no separate branch: `skia_pens` is already on main. The gate run of `87384a3` covers it.

## 11. Popups at the screen edges and on a second display (optional)

Not run. `system_profiler SPDisplaysDataType`, run outside the sandbox, lists one display: the
built-in Color LCD. No display setting was changed.

## Branches and commits to gate on the test Mac

| Branch | Commit | What it is |
|---|---|---|
| `main` at `87384a3` | `87384a365626f0fd7ac7fc1faadd4d7e1366e743` | Base for 12 to 16, 19, 21 and 22, and "without" for 17 |
| `claude/platform-17-srgb` | `9c2f78365b15a3e3ff5a468f087b9ee0ca94152e` | 17 with the sRGB patch, the configure fix and the BT.709 fix |

Neither branch is pushed. origin/main has moved to `2ebdb63` since the check started.

## Build cost

The shared target `~/.cache/ruwel-target` grew from 34 GiB to 131 GiB during this check. That is
6 builds of the Rune test binary and 2 release builds. 67 GiB of disk stays free.

## Update: issue 17 on main at 2388af8

The first branch for the gate (`9c2f783`, on `87384a3`) failed in setup on the test Mac: "rune-srgb-default.patch does not apply" (gate run 45094733268). Since then, main has added `rune-windows-sys-061` at the start of the patch list and `rune-popup-headless` and `rune-popup-outside-click` at the end.

`claude/platform-17-srgb` is now rebased onto origin/main `2388af8e5983e5a15670b69645b25a6687adaefc`, with `rune-srgb-default` last in the patch list. The rebased branch is at `5035e7980541814ae24ec21725f4b9752171e025`, pushed, with no pull request.

**Setup:** `./setup.sh` from an empty `vendor/rune` applies every patch, `rune-srgb-default.patch` included. `tools/test_apply_rune_patches.py` passes.

**The configure-dirty fix is no longer needed on main, and the branch drops it.** This was measured on three popup fixtures: `tooltips` (show), and the first scenario each of `got_it_content` and `popup_menus`. That is 57 snapshots and trees, compared in three builds:

| Build | Files that differ from main without the patch |
|---|---|
| With the patch and the configure fix | 0 of 57 |
| With the patch, without the configure fix | 0 of 57 |

In all three builds, including main without the patch, the 12 trees with a popup open show it under a `rune.native_popup/` key. On main, `rune-popup-headless` puts headless popups on the native host and draws them into the snapshot. So the snapshot no longer depends on whether the runtime starts dirty.

**Checks on the branch:**

- `cargo clippy --all-targets -- -D warnings` in `rune-intui` passes.
- `cargo test` in `rune-intui` gives 856 passed, 0 failed, 5 ignored.
- The full parity run of this branch on screen was not repeated here. That is the test Mac gate.

The patch now changes 11 Rune files: the sRGB default, `OFFSCREEN_FORMAT` and `OFFSCREEN_FORMAT_LINEAR`, and the BT.709 video fix.
