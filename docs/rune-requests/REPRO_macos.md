# Independent reproduction of the macOS platform check

This page checks the numbers in `PLATFORM_CHECK_macos.md` (branch `claude/platform-macos`), its
Update section included. Every number below comes from builds made for this page, in a separate
checkout, not from the measurers' worktrees or build folders.

## Summary

Most numbers reproduce exactly. Three differ: the ICC library test count (a counting slip in the
original), the absolute size of the `one_snap` release binary, and the "without skia_pens" glyph
offsets (by up to 0.04 px). None of the differences changes a verdict.

| Issue | Result | Notes |
|---|---|---|
| Base suites | Reproduced | Rune 2367 / 1 / 13, Ruwel 817 / 0 / 5 |
| 12 | Reproduced | 3 Rune and 2 Ruwel tests pass |
| 13 | Reproduced | Rune test passes; 49 tests match the filter `layout_lint` |
| 14 | Reproduced | 4 Rune and 3 Ruwel tests pass |
| 15 | Reproduced | 3 Rune tests and the Ruwel timeout test pass |
| 16 | Reproduced | 7 Rune tests and the Ruwel inline test pass |
| 17 (Update) | Reproduced | 856 / 0 / 5, clippy clean, 0 of 139 snapshots and trees change, BT.709 fix measured |
| 17 (first draft at `87384a3`) | Not reproduced | Superseded by the Update; it needs a full on-screen parity run |
| 18 | Reproduced, 2 numbers differ | 4 tests pass; ColorSync within 2 levels; about 1.7 ms per megapixel. Library count and binary size differ |
| 19 | Reproduced | 7 Rune tests and the Ruwel read-only test pass |
| 20 | Not run | As in the original: no Rune window was opened on the owner's desktop |
| 21 | Reproduced | Without the source change, 2 of 3 caret tests fail, at lines 51 and 92 |
| 22 | Reproduced, 1 column differs | Rune suite with `skia_pens` on: 2367 / 1 / 13. With pens, every line within 0.04 px of Jewel |
| 11 | Not run | One display, as in the original |

The on-screen parity runs ("0 failed checks" against capture a) were not repeated. The test Mac
gate for the issue 17 branch passed with 0 failed checks (run 45105559306).

## Where and how

- MacBook Pro, Apple M1 Max, built-in display only. macOS 27.2.1, Rust 1.99.1.
- A fresh `git worktree` of origin. Rune was cloned from the local mirror of the Rune repository and
  checked out at `745f98ec`. `./setup.sh` applied the patches.
- Ruwel commits: `87384a3` for the base and issues 12 to 16, 18, 19, 21 and 22 (the commit the
  original names); `2388af8` (main without the patch) and `5035e79` (`claude/platform-17-srgb`) for
  the issue 17 Update; `2388af8` also for the glyph offsets.
- Builds used `CARGO_TARGET_DIR=~/.cache/ruwel-target`. Tests ran outside the sandbox, so the GPU
  tests could reach Metal.
- No test window took focus and no synthetic input was sent. The on-screen golden for
  `glyph_offsets` came from the golden cache (see issue 22), because capturing it again moves the
  real pointer and clicks.

## Base test suites (Ruwel `87384a3`)

| Run | Original | Here | Match | Command |
|---|---|---|---|---|
| Rune library | 2367 passed, 1 failed, 13 ignored | 2367 / 1 / 13 | Yes | `cargo test -p rune --lib` in `vendor/rune` |
| The failing test | `scroll_xy_with_direct_children_..._trailing_growth_sibling` | the same test | Yes | same |
| Ruwel | 817 passed, 0 failed, 5 ignored | 817 / 0 / 5 | Yes | `cargo test` in `rune-intui` |

The scroll test also failed in every full run here, and passed when run alone (issue 21). This
supports the original's "noise" reading. The cause was not investigated here either.

## How "without the patch" was checked

For issues 12 to 16 and 19, the original says the tests cannot build without the patch, because
the API does not exist at `745f98ec`. `git grep` at `745f98ec` confirms that `input_press_drags`,
`on_key_preview`, `on_mount` and `input_read_only` are absent. The original's "0 files each" is
loose for three names: `pressing` (a field in `playground/live.rs`), `text_size` (a string in
`prefs.rs`) and `inline` (`inline_icon` in `el/pills.rs`) match unrelated code. The new API is
still absent.

A test that does not compile without a patch fails, but that failure does not show the behaviour
is needed. Only issue 21 has a true behavioural "without" run. This is a weakness of the method,
not a wrong number.

## Issues 12 to 16 and 19

All tests named in the original pass in the base runs above (logs searched by test name).

| Issue | Tests checked | Result |
|---|---|---|
| 12 | Rune `input_press_drags_sends_...`, `a_pointer_move_says_whether_a_press_is_held_...`, `input_focus_empty_on_release_...`; Ruwel `a_press_in_the_text_field_hides_its_tooltip_as_jewels_does`, `the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does` | All pass |
| 13 | Rune `reports_laid_out_text_truncation_clips_and_scroll_axes`; Ruwel `cargo test layout_lint` | Pass; 49 passed, 0 failed |
| 14 | 4 Rune `key_preview_tests`; 3 Ruwel `got_it_behaviour` tests | All pass |
| 15 | 3 Rune `mount_tests`; Ruwel `the_timeout_dismisses_as_jewels_does` | All pass |
| 16 | 7 Rune `inline_slot_tests`; Ruwel `inline_content_draws_in_boxes_and_names_the_body_with_its_text` | All pass |
| 19 | 7 Rune `read_only_input_tests`; Ruwel `a_read_only_field_takes_the_focus_but_not_text` | All pass |

Issue 13: "49 tests in `ruwel::layout_lint`" is the count of `cargo test layout_lint`, a name
filter. The module `ruwel::layout_lint` itself holds 46 (35 in `layout_lint::tests`, 11 in
`layout_lint_review`); the other 3 have `layout_lint` elsewhere in their names.

## Issue 17: Update section (branch at `5035e79`)

| Claim | Original | Here | Match | Command |
|---|---|---|---|---|
| `./setup.sh` applies every patch, `rune-srgb-default` last | Yes | Yes | Yes | `./setup.sh` |
| `tools/test_apply_rune_patches.py` | Passes | `OK` | Yes | `python3 tools/test_apply_rune_patches.py` |
| The patch has no configure fix | Dropped | No `set_srgb_blend(!` in the patch | Yes | `grep` |
| Clippy | Passes | Passes | Yes | `cargo clippy --all-targets -- -D warnings` |
| Ruwel tests | 856 / 0 / 5 | 856 / 0 / 5 | Yes | `cargo test` in `rune-intui` |
| Popup snapshots, main vs branch | 0 of 57 differ | 0 of 139 differ | Yes | see below |
| Popups under `rune.native_popup/` on main | Yes | 33 trees (8 + 10 + 15) | Yes | `grep -l` on the trees |
| `native_surface` tests with the BT.709 fix | 22 passed, 0 failed | 22 / 0 | Yes | `cargo test -p rune --lib -- native_surface` |
| Rune library on the branch | "29 failures minus the 2 video tests" | 2343 / 28 / 13 | Yes | `cargo test -p rune --lib` |

The snapshot check ran every scene and every scenario of `tooltips`, `got_it_content`,
`popup_menus` and `glyph_offsets` (a superset of the original's 57 files), with the same commands
as `run_parity.sh`. It compared main at `2388af8` with the branch, byte for byte. The third build of
the original (with the configure fix) was not made. Without the fix nothing changes, so that build
adds nothing.

The 28 Rune failures are 27 plus the noisy scroll test. By module: `render::layers` 10,
`runtime::tests` 6 (the scroll test and 5 shimmer tests), `system_material` 2,
`text::quality_tests` 2, and 1 each in `el::text`, `image::pixels`, `render::backdrop_tests`,
`render::breaker`, `render::surface_alpha`, `runtime::focus`, `runtime::line_clamp_tests` and
`runtime::truncate_tests`. That is the original's table at `87384a3` without the 2
`native_surface` tests.

### The BT.709 video path

| Claim | Original | Here | Match |
|---|---|---|---|
| Without the fix, the 2 video colour tests fail | Yes | Yes, wgpu and Metal | Yes |
| Failure message | `native=false Nv12Video Bt601 Bt709 [145, 54, 34]: [0, 255, 1, 255] != [1, 255, 3]` | identical | Yes |
| `native_surface` without the fix | – | 20 passed, 2 failed | – |
| Largest error from the curves | 16 levels | 16 levels | Yes |
| Correct sRGB value for codes 16, 32, 51, 54, 64, 128, 192, 235 | 31, 48, 67, 70, 79, 140, 198, 237 | the same | Yes |

"Without the fix" means the pipeline passes mode 2.0 for every frame when blending in sRGB, as the
draft did (edit to `native_surface/pipeline.rs`, line 399). The curves were computed in Python from
the inverse BT.709 curve and the sRGB curve. The error is 16 levels for every input code from 18 to
54, not only at 54.

The test's own failure is 1 to 2 levels, at a saturated pixel. The 16-level figure comes from the
curves, not from a test, as the original says.

`filtered_video_and_image_page_match_primitive_source` is rounding, as the original says: at most
1 level, in 52 pixels (156 channel values), alpha identical. Measured from the test's assertion
output.

## Issue 18: ICC profile

The original draft does not apply to `745f98ec` (`Cargo.toml` and `image.rs` fail). The rebased
patch changes the same lines as the draft in `Cargo.toml`, `image.rs` and `icc_tests.rs`, checked
line by line. Only the `Cargo.lock` hunk was dropped; cargo adds the `moxcms` line to the `rune`
entry by itself.

| Claim | Original | Here | Match |
|---|---|---|---|
| 4 ICC tests pass | Yes | Yes | Yes |
| Rune library with the patch | 2368 passed, 1 failed | 2371 / 1 / 13 | **Differs** |
| Max difference from ColorSync, P3 and Adobe RGB PNG | 2 | 2 | Yes |
| JPEG through the `image` decoder | max 25 (P3), 30 (Adobe) | max 20, 31 | Same finding |
| JPEG decoded by ColorSync, then the patch | max 2 | max 2 | Yes |
| sRGB-tagged file | unchanged | 0 values change | Yes |
| Added cost, P3 and Adobe RGB, PNG and JPEG | 1.79 to 1.86 ms | 1.70 to 1.72 ms | Yes, within 0.16 ms |
| Added cost, sRGB-tagged and untagged | 0.00 to 0.01 ms | −0.02 to 0.01 ms | Yes |
| `one_snap` release size without / with | 31,710,304 / 31,716,704 | 27,725,216 / 27,714,320 | **Differs** |

**Library count.** The base has 2367 passing tests and the patch adds 4, so 2371 is expected.
2368 in the original looks like a slip.

**Binary size.** Here the binary is about 4 MB smaller than in the original, and the patch makes
it 10,896 bytes *smaller*, not 6,400 bytes larger. Both changes are under 0.05 %, so both runs
support "no real size cost". The absolute size difference was not explained. The original does not
say which Ruwel commit, patch set or profile it built. `one_snap` may also never call `decode()`,
in which case the linker drops the new code and the change is noise. Command:
`cargo build --release -p rune --example one_snap`.

**Test images and bench.** Both were made again, not copied. The image is a 1000 × 1000 sweep (red
and green across the axes, blue a slow wave), with profiles embedded by `sips --embedProfile`.
References come from `sips --matchTo "sRGB Profile.icc"`. The bench is a fresh copy of the patch's
`decode()` and `to_srgb()` with `image` 0.25.10 and `moxcms` 0.8.1 in `--release`. It reports the
median of 25 alternating runs. The counts of values that differ by 1 or 2 depend on the image, so
they are not compared. This image's PNG decode is slower (about 7 ms) because of how it was
compressed. The added cost does not depend on that.

## Issue 21: keep the caret in view

| Run | Original | Here | Match |
|---|---|---|---|
| With the patch | 3 of 3 pass | 3 of 3 pass | Yes |
| Without (`git apply -R` of `keys.rs` and `focus.rs` only) | 2 fail, 1 passes | 2 fail, 1 passes | Yes |
| Failing tests and lines | lines 51 and 92 | the same tests, lines 51 and 92 | Yes |
| Noisy scroll test alone | passes | passes | Yes |
| Ruwel `caret` / `text_area` | 8 / 3 | 8 / 3 | Yes |

Command: `cargo test -p rune --lib -- caret_follow_tests scroll_xy_with_direct_children`. The
caret and text_area counts are name filters (`cargo test caret`, `cargo test text_area`).

## Issue 22: glyph pens

**Rune suite with the option on:** with `skia_pens: true` as the default in `text.rs` and
`app/config.rs`: 2367 / 1 / 13, the same noisy test. Matches. Rune's integration tests were not
run here either.

**Glyph offsets.** Shift of each line's ink centre, Rune minus Jewel, in pixels, at 2x. The ink
weight is the darkness against the row's background, counted above 4 levels. The rows come from the
fixture's layout (8 pt padding, 20 pt rows). The script was written for this page.

| Text | With pens: original | With pens: here | Without pens: original | Without pens: here |
|---|---|---|---|---|
| r | +0.01 | +0.01 | +0.01 | +0.01 |
| E | +0.01 | +0.01 | +0.01 | +0.01 |
| Er | +0.02 | +0.02 | −0.07 | −0.05 |
| Err | +0.03 | +0.04 | −0.11 | −0.08 |
| Error | +0.04 | +0.04 | −0.15 | −0.13 |
| rrrrrrrr | 0.00 | 0.00 | −0.25 | −0.25 |
| Terror | +0.02 | +0.02 | −0.22 | −0.22 |
| Mirror | +0.03 | +0.03 | −0.23 | −0.19 |

The "with pens" column matches within 0.01 px. The "without pens" column has the same shape, but
differs by up to 0.04 px (Mirror). The likely cause is the two ink-weight methods (threshold and
background), which this page did not try to match. The commit also differs: `2388af8` here,
`87384a3` there. "Er" without pens is negative in both runs (−0.05 and −0.07). The issue's +0.06 for
that row is therefore not reproduced on macOS.

"Without pens" means `skia_pens(false)` in both places in `rune-intui/src/ruwel/fonts.rs` (lines 50
and 69), then the fixture snapped again with `--fixture glyph_offsets --scene normal --scale 2`.

**Where Jewel's image came from.** The on-screen golden is the golden cache entry for this machine
(`45cb25a8…`, captured 2026-11-22). Its key differs from this checkout's key only in the JDK that
launched Gradle (Temurin there, JBR here). As an independent check, the headless Jewel oracle was
run here (`gradlew run`). Its `glyph_offsets/normal.png` gives the same ink centres as the cached
golden within 0.005 px on every line. So the result does not depend on someone else's capture.

`glyph_offsets` had 0 failed checks in the original's full comparison. That was not repeated (no
full parity run here). The Ruwel test `glyph_pens_sit_on_skias_quarter_pixels` passes.

## Not reproduced

- All on-screen parity results against capture a, including 968 failed checks for the first
  issue 17 draft and its configure fix at `87384a3`. They need a full `./run_parity.sh` with a
  fresh capture, which moves the real pointer on the owner's desktop. The issue 17 Update replaces
  the configure-fix finding, and the test Mac gate covers the branch.
- Issue 17's Rune count with the first draft at `87384a3` (2338 / 30 / 13). The branch count
  (2343 / 28 / 13) agrees with it once the 2 video tests are removed.
- Issue 20 and issue 11, for the reasons the original gives.

## Build cost

The shared target directory grew from 17 GiB to 90 GiB: 6 builds of the Rune test binary, 2
release builds and 3 Ruwel builds. Free disk went from 183 GiB to 109 GiB.
