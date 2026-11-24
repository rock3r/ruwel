# Reproduction of the Linux platform check: Rune requests 12 to 22

This page records an independent reproduction of
[PLATFORM_CHECK_linux.md](PLATFORM_CHECK_linux.md)
(branch `platform-check/linux-12-22`). Every number was measured again from a fresh checkout, with
new builds, on the same machine. The person who reproduced it did not take part in the first
measurements.

## Result

**Every on-screen number of the Linux check reproduces exactly, in all three columns: X11 under
Mutter in the live session, X11 under xfwm4, and Wayland.** Every request's own tests pass with the
request and fail without it, as the first check says. No verdict changes. Four things differ:

- **Issue 13:** the results file says that two lint suites (`every_showcase_page_passes_layout_lint`
  and `fixtures_pass_layout_lint`) fail without `text_size`. They do not. They fail without issue
  16's `El::inline`. The first check took all requests out together and matched failures to issues
  by test name, and these two were matched to the wrong issue.
- **Issue 17, video path:** the first check says that with the linear pins taken out only two tests
  fail. Its test filter missed one of the four files. With all four files run, 8 more tests fail,
  by up to 73 levels, because they expect linear-blend values. The pins are needed for them.
- **Issue 17, Ruwel counts:** they do not reproduce (786 / 787 passed, against 787 / 785), because
  two `icons_render` tests fail at random with any build. They say nothing about the draft.
- **Gate, Rune library:** 2 176 passed and 12 failed, against 2 177 and 11. The extra failure,
  `tooling::interaction::tests::a_fast_click_only_counts`, depends on timing. It passed 5 times out
  of 5 alone, with the same test binary, and passed in the later full run with `skia_pens` on.

| Issue | X11, Mutter (live) | X11, xfwm4 | Wayland | Verdict |
| --- | --- | --- | --- | --- |
| 12 | same | same | same | reproduced |
| 13 | headless | headless | headless | reproduced, with one wrong attribution (see above) |
| 14 | same | same | same | reproduced |
| 15 | same | see note | see note | reproduced; one screenshot at 2.05 s differs, as the first check said it can |
| 16 | same | same | same | reproduced |
| 17 | headless | headless | headless | reproduced; two supporting claims differ (video-path pins, Ruwel counts) |
| 18 | headless | headless | headless | reproduced (cost within 6 %) |
| 19 | same | same | same | reproduced |
| 20 | not run | same | same | reproduced |
| 21 | same | same | same | reproduced, including the Wayland wheel bug |
| 22 | same (new) | same | same | reproduced |
| Gate | – | – | – | reproduced; one Rune test depends on timing |

"Same" means every number of that column was measured again and is equal. "Headless" means the
issue has no display part, so one run without a display counts for all columns.

## How it was reproduced

| | Set-up |
| --- | --- |
| Machine | the Linux test computer, as in the first check: Ubuntu 26.04.1, Intel Core i5, 30 GiB, Intel UHD 630. Rust 1.99.1 (from `rust-toolchain.toml`). GNOME Shell 50.1, Xwayland 24.1.10. |
| Source | A new clone of origin into `~/src/repro/ruwel`, at Ruwel `87384a3`, the commit the results file names. `setup.sh` fetched Rune `745f98ec` and applied its patches. The patched Rune is byte-identical to the one the first check used (`diff -r`, no output). Issues 17, 18 and 20: a second new clone at Ruwel `5fd0e85`, with its own `setup.sh`, on Rune `ba5e7c80`. |
| Why not main | origin/main has moved past `87384a3` since the check. Among other changes it adds Rune patches (for example native popups that close on an outside click). Test counts and screenshots on main would differ for reasons that have nothing to do with these requests. |
| Builds | New builds in the shared Cargo target folder, one at a time. The app binaries were built with the default debug profile. The test runs used `CARGO_PROFILE_DEV_DEBUG=0` to save disk; this removes debug information only and does not change what the tests run. |
| "Without" builds | The first check's `neutralise.py` and `edit_old.py`, copied unchanged. Each edit printed its match count, and every count was as the script expects. Unlike the first check, each Ruwel test was run with one request taken out at a time, not all of them together. |
| Harness | The first check's scripts, copied into `~/src/repro` with only their paths changed. `livex11.py` is a byte-for-byte copy. |
| Live session | The live X11 runs were made by the coordinator in the owner's GNOME session, with the owner's approval, with a script written for this reproduction (`~/src/repro/run-live-x11.sh`). The reproducer did not send any input to that session. 25 runs: the first check's 22, and 3 that it did not make (issue 22 with and without, and issue 21's wheel without the patch). All 25 ended normally, with 0 events skipped. |
| ICC files | Made again on macOS with `sips`, from a new 8 × 8 PNG, and decoded by ColorSync again. They were not copied from the first check. |

## Live X11 under Mutter

**Every number reproduces.** The window was again drawn at scale 2 (X root 3840 × 2160 on the
portable display at 133 %), so pixel counts are 4 times those of the private runs.

| Issue | Original | Reproduced |
| --- | --- | --- |
| 12, 8 steps, with | no, yes, no, no, no, no, no, yes | same (12 530 dark pixels below the field when shown) |
| 12, 8 steps, without | no, yes, yes, yes, yes, yes, yes, yes | same |
| 12, focus, with | focus on release in click and drag inside; never in drag out and drag in; 2 292 px or 0 | same: 0 held, 2 292 after release; 0 and 0 |
| 12, focus, without | focus on press in the first three; drag in never | same |
| 14, with | first Escape: balloon closed, list open; second: list closed | same (list 1 898 white px, then 0) |
| 14, without | first: list closed, balloon open; second: balloon still open | same |
| 15 | shown at about 1.5 s, gone at about 2.05 s, in both builds | same |
| 16 | wrap balloon ends at y 466, without at y 431; 30 984 to 57 930 px differ | same: 466 and 431; 30 984, 57 930 and 57 930 |
| 19 | 176 px differ | 176 |
| 21, Return | 1 610 and 2 198 px differ | 1 610 and 2 198 |
| 21, wheel on the focused area, with | scrolls, 4 114 px change | 4 114 |
| 21, wheel, without | not run | scrolls, 4 114 px change (new) |
| 22 | not run | 0 px differ with and without (new) |

## Private headless compositor: X11 under xfwm4 and Wayland

**Every number reproduces, and X11 and Wayland are again identical pixel for pixel** (checked for
issues 12, 14, 15, 16, 19, 21 and 22). No event was skipped in any of the 50 runs.

| Issue | Original | Reproduced (X11 and Wayland unless said) |
| --- | --- | --- |
| 12, 8 steps | tooltip 3 080 dark px; with: no, yes, no, no, no, no, no, yes; without: no, yes, yes, yes, yes, yes, yes, yes | same |
| 12, focus | focus border 564 px; with: no/yes, no/yes, no/no, no/no; without: yes/yes, yes/yes, yes/yes, no/no | same |
| 14 | balloon 9 150 dark px, list 469 white px; orders as in the live table | same |
| 15, with | ~1.54 s shown, ~2.05 s shown, ~2.66 s dismissed | same |
| 15, without | ~2.05 s dismissed | **shown** at ~2.05 s, dismissed at ~2.66 s, on both servers |
| 16 | 8 771 and 15 927 px differ; wrap balloon bottom y 233 → 215 | same |
| 19 | 56 px differ | 56 |
| 21, Return | X11: 501 and 681 px differ; Wayland: 0 | same |
| 21, wheel | focused: Wayland 0, X11 1 268; not focused: 1 261 on both | same; without the patch, focused: also Wayland 0, X11 1 268 |
| 22 | 0 px differ; r centres 10.01, 15.01, 20.25, 25.25, 30.46, 35.44, 40.44, 45.71 | same, to two decimals |

Issue 15: the screenshot at about 2.05 s falls within a few tens of milliseconds of the dismissal.
The first check said that this one screenshot is not a reliable measure of one frame. Here the
build without the patch still showed the balloon at that moment. This confirms that warning: the
on-screen run cannot tell the two builds apart. The frame-exact proof is the headless test below.

Headless, issue 16 (`gii_tree.sh`, tree at 2x): with the patch the wrap body is 33.5 pt tall, the
plain body 33.0 pt, the mixed body 272.5 pt wide; without, 16.0 pt, 33.0 pt and 144.0 pt. Same as
the original. Issue 22 (`--snap` at 1x and 2x, with and without): 0 pixels differ. Same.

## Tests without a display

Each row ran with only that request taken out (`neutralise.py`), on Ruwel `87384a3`.

| Issue | Test | Original with / without | Reproduced with / without |
| --- | --- | --- | --- |
| 12 | Rune `input_click::tests` (17) | 17 / 16, one fails per request | 17 / 16; `input_press_drags_sends_…` fails without `press_drags`, `input_focus_empty_on_release_…` fails without `focus_empty` |
| 12 | Ruwel `a_press_in_the_text_field_hides_its_tooltip_as_jewels_does` | pass / fails | pass / fails (only without `press_drags`) |
| 12 | Ruwel `the_empty_field_takes_the_focus_…` | pass / fails | pass / fails (only without `focus_empty`) |
| 12 | Ruwel `a_field_removed_while_its_press_is_held_…` | pass | pass, and still passes without either request |
| 13 | Rune `reports_laid_out_text_truncation_clips_and_scroll_axes` | pass / fails | pass / fails |
| 13 | Ruwel `text_overflow_catches_222pt_…`, `unnecessary_ellipsis_…` (32 pt over), `a_two_line_clamp_passes` (48.25 pt over) | pass / fail | pass / fail, same messages |
| 13 | Ruwel `every_showcase_page_passes_layout_lint`, `fixtures_pass_layout_lint` | pass / fail | **pass / pass** (see "Differences") |
| 14 | Rune `key_preview_tests` (4) | 4 / 1 pass, 3 fail | same three fail |
| 14 | Rune `key_layer` (17) | 17 / 17 | 17 / 17 |
| 14 | Ruwel `escape_reaches_the_anchor_before_its_combo_box`, `escape_and_on_show_are_jewels` | pass / fail | pass / fail |
| 15 | Rune `mount_tests` (3) | 3 / 1 pass, 2 fail | same two fail |
| 15 | Ruwel `the_timeout_dismisses_as_jewels_does`, `a_control_that_mounts_again_forgets_…` | pass / fail | pass / fail (comes back focused, hovered and pressed) |
| 16 | Rune `inline_slot_tests` (7) | 7 / 0 | 7 / 0 |
| 16 | Ruwel `texts_set_in_a_texts_lines_…` | pass / fails | pass / fails (trailing whitespace) |
| 16 | Ruwel `inline_content_draws_in_boxes_…` | pass / passes | pass / passes |
| 16 | Ruwel `every_showcase_page_passes_layout_lint`, `fixtures_pass_layout_lint` | not named for 16 | pass / **fail** |
| 19 | Rune `read_only_input_tests` (7) | 7 / 4 pass, 3 fail | same three fail |
| 19 | Ruwel `a_read_only_field_takes_the_focus_but_not_text` | pass / fails (`twox`) | pass / fails (`twox`) |
| 21 | Rune `caret_follow_tests` (3) | 3 / 1 pass, 2 fail | same two fail |
| 21 | Ruwel `a_long_text_area_scrolls_and_follows_the_caret` | pass / fails | pass / fails |
| 22 | Ruwel `glyph_pens_sit_on_skias_quarter_pixels` | pass / passes | pass / passes |
| 22 | Rune library with `skia_pens` on by default | 2 177 passed, 11 failed, 12 ignored: the base run's 11 | 2 177 passed, 11 failed, 12 ignored: the same 11 (here `a_fast_click_only_counts` passed) |

Issue 22's "cannot fail on Linux" was also checked in source: `quarter_pens()` in
`text/windfoil.rs` is `direct_write() || smoothing.look().is_some() || skia_pens`, and off macOS
and Windows `FontSmoothing::classic()` is `Off`, so `FontSmoothing::default()` is
`WindfoilChromium`, whose `look()` is set. The neutralised build really turns the option off: the
edit is in `TextSystem::set_skia_pens`, which both `App::skia_pens` and `Runtime::set_skia_pens`
call.

The whole Ruwel suite was also run once with every request taken out together, as the first check
did: 801 passed, 15 failed, 5 ignored. The 15 are the 12 tests of the table above that fail
without their own request, the two lint suites (which fail because of issue 16), and
`popup_menus`. The first check's run of the same kind also failed
`a_theme_switch_patches_a_cached_icon_again` and `the_showcase_stroke_is_thinner_than_a_one_unit_stroke`;
here both passed. This supports the first check's view that those two are unstable on this machine.

## Quality gate on Linux

Ruwel `87384a3`, every `setup.sh` patch, Rune `745f98ec`.

| Step | Original | Reproduced |
| --- | --- | --- |
| Clippy | exit 0, 30 warning lines in Rune's crates, none in rune-intui | same |
| Ruwel tests | 815 passed, 1 failed (`popup_menus`), 5 ignored | same |
| Rune tests | 2 177 passed, 11 failed, 12 ignored | 2 176 passed, 12 failed, 12 ignored: the same 11, plus `a_fast_click_only_counts` |
| Completeness | exit 0 | exit 0 |
| Plugin | exit 0 | exit 0 |

`tooling::interaction::tests::a_fast_click_only_counts` failed at
`assert!(SENT.take().is_empty())`: the click was reported as a slow interaction. It is not in a
file any of these requests changes. The same test binary passed it 5 times out of 5 alone, and
passed all 40 `tooling::interaction` tests together. So it depends on the load on the machine
during the full suite.

## Issues 17, 18 and 20 (Ruwel 5fd0e85, Rune ba5e7c80)

### Issue 17. sRGB by default

**The request's own test reproduces exactly. Two supporting claims do not.**

| Check | Original | Reproduced |
| --- | --- | --- |
| `git apply` of the draft | refused (`hot.rs`) | refused at `crates/rune/src/hot.rs:324` |
| `patch -p1` of the draft | `hot.rs` with fuzz 1, other files at an offset | same |
| Rune `--test srgb_default`, with / without | 1 of 1 passes / fails | same |
| Numbers printed without the patch | 200, 201, 203 / 64, 66, 69 (by hand and sRGB opt-in); 225, 226, 228 / 98, 99, 100 (linear opt-in); 192, 194, 198 / 31, 32, 33 (default) | same, every value |
| Rune library with the draft / with no draft | 1 816 passed, 9 failed, 9 ignored / the same | same; the same 9 tests fail |
| Ruwel, with the draft and `ruwel_linear.py` (5 changes) | 787 passed, 1 failed, 4 ignored | 786 passed, 2 failed (`popup_menus` and `the_showcase_stroke_is_thinner_than_a_one_unit_stroke`), 4 ignored |
| Ruwel, without (default put back to linear) | 785 passed, 3 failed, 4 ignored | 787 passed, 1 failed (`popup_menus`), 4 ignored |

The test asserts exact equality (`assert_eq!` in `tests/srgb_default.rs:67`), so with the patch the
default equals the sRGB rows exactly, not "within the test's tolerance".

**The Ruwel counts do not depend on the draft.** The two `icons_render` tests fail at random on this
machine with any build. Run alone three times each (`cargo test --test icons_render`):
`the_showcase_stroke_is_thinner_than_a_one_unit_stroke` failed 3 of 3 times with no draft, 3 of 3
with the draft, and 2 of 3 with the draft's effect taken out; `a_theme_switch_patches_a_cached_icon_again`
failed 1, 2 and 0 times. The first check's own log shows that its "785 passed, 3 failed" came from
the run with no draft at all (`obase.ruwel`), not from the run with the default put back to linear.
So the Ruwel suite neither supports nor weakens issue 17 on Linux.

**The video-path paragraph is incomplete.** The first check took the patch's linear pins out of
four test files and ran `cargo test … -- layer_filter_tests layer_tests native_surface`. The filter
`layer_filter_tests` matches no test: that file is the module `render::layers::filter_tests`. Its
log has 16 tests: 15 passed, and only `video_gpu_colour_sharpness_geometry_and_lifetime` failed.
The reproduction gave the same 15 and 1 with the same command. Run again with the filters
`render::layers:: layer_tests native_surface`, so that all four files run:

| Test, in sRGB | Result |
| --- | --- |
| `filtered_video_and_image_page_match_primitive_source` | fails: 156 of 12 288 bytes differ (52 pixels), each by 1 level, as the original says |
| `video_gpu_colour_sharpness_geometry_and_lifetime` | fails: GPU 0, 255, 1 where the reference is 1, 255, 3, as the original says |
| `isolated_layers_preserve_image_video_spring_and_list_order` | passes, as the original says |
| 8 more tests in `runtime/layer_tests.rs` and `render/layer_filter_tests.rs` | **fail by up to 73 levels**, for example 128 where the test expects 188 (`isolated_layers_match_scalar_overlap_crossfade_and_nesting`) and 64 where it expects 137 (`leaf_dimming_keeps_container_opacity_isolated`) |

The 8 are `gaussian_pixels_support_offscreen_saturation_and_pooling`,
`nested_blur_and_capsule_mask_apply_to_completed_output`,
`clipped_single_draw_fades_do_not_allocate_targets`,
`isolated_exit_descendants_stay_inside_their_fading_parent`,
`isolated_layers_match_scalar_overlap_crossfade_and_nesting`,
`leaf_dimming_keeps_container_opacity_isolated`,
`raised_children_of_cached_clipped_groups_stay_visible_and_clipped` and
`scale_and_fade_reuse_bucket_for_sixty_growing_frames`. Their expected values are linear-blend
values, so they need their pins (or new expected values). The first check's proposed fix still
holds for the two video tests, but its statement "the other 13 tests in those files pass" is wrong:
those tests were not run.

### Issue 18. ICC decode

**Every colour value reproduces exactly**, with test files made again on macOS. The new ColorSync
references are equal to the first check's ColorSync column (P3 PNG 213, 115, 42 and 0, 204, 0 and
0, 204, 223 and 252, 240, 0; Adobe RGB PNG 224, 121, 53 and 129 and 2; P3 JPEG 213, 115, 44 and
0, 203, 0; Adobe RGB JPEG 0, 200, 0 and 0, 200, 222). Rune on Linux, with the patch, gave the
values of the original's "with the patch" column, and without the conversion the values of its
"without" column, including the JPEG decoder's 1-level differences (200, 120, 61; 29, 200, 220).
ImageIO again decoded the green as 199 where Rune gives 200.

| Check | Original | Reproduced |
| --- | --- | --- |
| `git apply` of the draft | clean | clean |
| The patch's 4 unit tests, with / without the conversion | 4 pass / 2 fail | same two fail: `a_display_p3_png_decodes_to_srgb`, `alpha_survives_the_conversion` |
| Cost, debug build, median of 7: untagged / sRGB / Display P3 | 375.8 / 379.4 / 584.5 ms | 363.0 / 362.1 / 560.6 ms |
| Added by the conversion | about 209 ms | about 198 ms |

The cost is a timing, so it is expected to move. Here it ran with no other build running and with
`CARGO_PROFILE_DEV_DEBUG=0`; the first check ran with other builds. The conclusion holds: the
conversion costs about 0.2 s for a 1000 × 1000 P3 image in a debug build, and an sRGB tag costs
nothing measurable. A release-build cost was not measured here either.

### Issue 20. macOS colour space

**Reproduced.** The draft applies with `git apply` to Rune `ba5e7c80`. Headless, the `normal` scene
of all 62 fixtures at 2x: 62 of 62 PNG files byte-identical with and without the draft. On screen,
`buttons`, `text_fields`, `checkboxes` and `banners`: 0 pixels differ with and without, on X11 and
on Wayland. The X11 and Wayland windows have different sizes (for example 430 × 434 against
240 × 147 for `buttons`), which is the first check's difference 5 (Rune's 420 × 400 minimum size,
applied by xfwm4 only).

## Differences

| # | What | Original | Reproduced | Why |
| --- | --- | --- | --- | --- |
| 1 | Issue 13: two lint suites without `text_size` | fail | pass | Measured: with only `text_size` taken out both pass; with only `El::inline` taken out both fail (trailing whitespace in `got_it_inline`, and a stale `showcase-got-it-code-line-1x` allowance). The first check's all-out run matched them to issue 13 by name. |
| 2 | Gate: Rune library | 2 177 / 11 failed | 2 176 / 12 failed | `a_fast_click_only_counts` depends on timing; it passes alone. |
| 3 | Issue 15 on screen, without, at ~2.05 s | dismissed | shown | The dismissal falls within tens of milliseconds of that screenshot, as the first check said. Not a difference between the builds. |
| 4 | Issue 17: Ruwel counts with / without the draft | 787 / 785 passed | 786 / 787 passed | The two `icons_render` tests fail at random with any build. The original "without" count came from the run with no draft. |
| 5 | Issue 17: tests in sRGB with the linear pins taken out | 2 fail, the other 14 pass | 10 fail | The original filter `layer_filter_tests` matched no test; 8 linear-math tests in those files were never run. |
| 6 | Issue 17: "within the test's tolerance" | tolerance | exact equality | The test uses `assert_eq!`. Wording only. |
| 7 | Issue 18: cost of the conversion, debug build | about 209 ms | about 198 ms | Timing on a machine with and without other builds running. Same conclusion. |

## Not reproduced

- Issue 18's cost in a release build: the first check did not measure it, and neither did this
  reproduction.
- Issue 11: not run in the first check, not run here.
- The parity run (`./run_parity.sh`): macOS only, as in the first check.
- The first check's issue 20 Rune test build (`window/colorspace_tests.rs`): it is compiled on macOS
  only, so there is no Linux test to reproduce.

## Logs

On the Linux test computer under `~/src/repro/`: `logs/` (builds and tests), `logs/old/` (issues 17, 18 and 20),
`os/<build>/<x11|wayland>/<scenario>/` (private runs) and `os-live/<build>/<scenario>/` (live
runs, with `summary.txt`). The scripts that drove the runs are in the same folder: `bins.sh`,
`tests.sh`, `tests2.sh`, `old.sh`, `os.sh` and `run-live-x11.sh`.
