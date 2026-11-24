# Platform results of Rune requests 12 to 22

This page sums up the platform check of the Rune requests 12 to 22. It covers macOS, Windows 11,
Linux X11 (under Mutter and under xfwm4) and Linux Wayland. Every cell comes from one of the
measurement files below, and each measurement file was checked by an independent reproduction.

## Conclusion

**No request fails on any platform.** Eight requests are ready for the owner's review before they
are filed upstream: 12, 13, 14, 15, 16, 18, 19 and 21. Three are on hold:

- **17 (sRGB by default)** needs one more run. The branch for the gate now carries the test
  updates and a fix for BT.709 video, and its gate passed. But nobody has run Rune's own library
  tests on that commit yet, and the gate does not run them.
- **20 (colour-manage macOS windows)** is mostly fixed upstream. The part that is left was not
  rebased and not measured.
- **22 (Skia's quarter-pixel pens)** has no effect on Windows and Linux. The owner already doubts
  that it is a fair upstream request.

Request 21 is ready, with one note. On GNOME Wayland its gap does not show, because a separate
Rune bug (Ruwel #578) hides it. The request text must say so.

## Sources

| Platform | Measurement | Reproduction |
| --- | --- | --- |
| macOS | [PLATFORM_CHECK_macos.md](PLATFORM_CHECK_macos.md) | [REPRO_macos.md](REPRO_macos.md) |
| Windows 11 | [PLATFORM_CHECK_windows.md](PLATFORM_CHECK_windows.md) | [REPRO_windows.md](REPRO_windows.md) |
| Linux X11 (Mutter and xfwm4) and Wayland | [PLATFORM_CHECK_linux.md](PLATFORM_CHECK_linux.md) | [REPRO_linux.md](REPRO_linux.md) |

Each claim on this page is marked as one of these:

- **measured**: a number from a run in one of the files above;
- **read in source**: read in Rune's or Ruwel's code, not run;
- **believed**: a reading of the results that no run checked.

## Results

A cell gives the result with the request's patch. "Pass" means that the request's tests pass with
the patch, that the tests of the change fail without it, and that the behaviour on screen is what
the request describes. "No effect" means that the patch changes no pixel and no test on that
platform. All cells are **measured**, except where a note says otherwise.

| Issue | macOS | Windows 11 | X11, Mutter | X11, xfwm4 | Wayland |
| --- | --- | --- | --- | --- | --- |
| 12 Text field press, `pressing` | pass | pass | pass | pass | pass |
| 13 `ElementInfo` text size | pass (headless) | pass (headless) | pass (headless) | pass (headless) | pass (headless) |
| 14 Key preview | pass | pass | pass | pass | pass |
| 15 `on_mount` | pass (headless) | pass (headless) | pass (headless) | pass (headless) | pass (headless) |
| 16 Inline elements | pass | pass | pass | pass | pass |
| 17 sRGB by default | pass (1) | pass (2) | pass (2, headless) | pass (2, headless) | pass (2, headless) |
| 18 ICC decode | pass | pass | pass (headless) | pass (headless) | pass (headless) |
| 19 Read-only input | pass | pass | pass | pass | pass |
| 20 macOS colour space | not run (3) | no effect | not run | no effect | no effect |
| 21 Caret follow | pass | pass | pass | pass | masked (4) |
| 22 Skia pens | pass | no effect | no effect (5) | no effect | no effect |

Notes:

1. On the gate branch at `7f2460e`. Gate run 45191374046 passed with 0 failed checks. Rune's
   library tests were not run on this commit.
2. On the original draft, on the older Rune `ba5e7c80`, not on the gate branch.
3. Rune already carries the main part upstream. The rest was not run, because it opens a window
   on a desktop in use.
4. The patch passes its tests. But on GNOME Wayland the build without the patch also keeps the
   caret in view, so the screen cannot show the gap. Ruwel #578 is the cause.
5. Only the reproduction measured this cell (0 pixels differ with and without). The first check
   did not run it.

"Headless" means that the request has no display part. One run without a display then counts for
every column of that operating system.

### Were the results reproduced?

| Issue | macOS | Windows 11 | X11, Mutter | X11, xfwm4 | Wayland |
| --- | --- | --- | --- | --- | --- |
| 12 | yes (tests only) | yes | yes | yes | yes |
| 13 | yes | yes | yes, one test wrongly assigned | yes, one test wrongly assigned | yes, one test wrongly assigned |
| 14 | yes | yes, one test belongs to 15 | yes | yes | yes |
| 15 | yes | yes | yes | yes | yes |
| 16 | yes | yes | yes | yes | yes |
| 17 | yes (branch at `5035e79`) | no: 49 Rune tests failed on `5035e79` | yes, two side claims wrong | yes, two side claims wrong | yes, two side claims wrong |
| 18 | yes, two numbers differ | yes | yes | yes | yes |
| 19 | yes | yes | yes | yes | yes |
| 20 | not run | yes | not run | yes | yes |
| 21 | yes | yes | yes | yes | yes, with the wheel bug |
| 22 | yes, one column differs by up to 0.04 px | yes | yes | yes | yes |

The sections below say what each difference is and which side is right.

## Problems found on the way

These are Ruwel issues, not problems of the requests. They fail with and without the patches
(**measured**).

| Ruwel issue | What | Where |
| --- | --- | --- |
| #577 | The popup menu is 176 pt wide, where Jewel's is 167.5 pt. `the_menu_and_its_items_sit_where_jewels_do` fails. | Linux and Windows |
| #578 | The wheel cannot scroll a focused text area away from its caret. It also hides the gap of request 21. | GNOME Wayland |
| #580 | Paths written with `\` break two tests and one tool, two tools need `PYTHONUTF8=1`, and a real wheel notch over a native popup scrolls with the opposite sign. | Windows |

Rune's own library tests have some failures on every platform before any request: 1 on macOS
(a scroll test that passes alone), 12 on Windows and 11 on Linux (**measured**). None is in a
module of requests 12 to 22. `a_fast_click_only_counts` failed in some full runs on Windows and
Linux, and passed every time it ran alone (**measured**). It depends on timing (**believed**).

## 12. Mouse presses on a text field, and whether a button is held

**Pass on every platform, and reproduced. Ready for review.**

The tooltip after each of the eight steps (rest, press, hold, release, wait, move, wait), with the
left mouse button (**measured**):

| Run | Tooltip after steps 1 to 8 |
| --- | --- |
| Jewel | no, yes, no, no, no, no, no, yes |
| With the patch: macOS (headless and parity), Windows, X11 Mutter, X11 xfwm4, Wayland | no, yes, no, no, no, no, no, yes |
| Without: Windows, X11 Mutter, X11 xfwm4, Wayland | no, yes, yes, yes, yes, yes, yes, yes |

The second request in the patch, focus on mouse button-up for an empty field, gave Jewel's result
in four sequences on Windows and Linux (**measured**). With the patch, a click and a drag inside
the field focus it on button-up, and a drag out or a drag in never focus it. Without it, the
first three focus it on button-down.

Tests: 3 Rune tests and 2 Ruwel tests (Windows also names `the_tooltip_shows_and_hides_as_jewels_does`).
Each fails without its feature on Windows and Linux (**measured**). On macOS the "without" tests do
not build, because the API is missing; that shows no behaviour. Earlier gate run: 43834816910.

Not run: touch and pen.

## 13. Laid-out text size, truncation and clip axes on ElementInfo

**Pass on every platform, and reproduced. Ready for review, with one change to the text.**

The linter's reported excess for a long label in four boxes (**measured**):

| Box | macOS (request) | Windows | Linux |
| --- | --- | --- | --- |
| 189 pt | 33 | 35.5 | within 0.5 pt of the label width minus the box |
| 160 pt | 62 | 64.5 | as above |
| 150 pt | 72 | 74.5 | as above |
| 60 pt | 162 | 164.5 | as above |

The label is 224.5 pt wide on Windows, where it is 222 pt on macOS (**measured**). The likely cause
is other glyph advances under DirectWrite (**believed**). The patch only reports the size. The
request text should say that text sizes are per platform.

Tests: Rune `reports_laid_out_text_truncation_clips_and_scroll_axes` and three Ruwel lint tests
fail without `text_size` (**measured**).

Differences:

- `every_showcase_page_passes_layout_lint` and `fixtures_pass_layout_lint` do not belong to 13. The
  Linux reproduction took out one request at a time: they pass without `text_size` and fail
  without `El::inline` (16). The Linux check and the Windows check both assigned them to 13 from a
  run with all requests out. **The reproduction is right** (measured on Linux; believed the same on
  Windows).
- "49 tests in `ruwel::layout_lint`" on macOS is the count of the name filter `layout_lint`. The
  module itself holds 46 (**measured**). The verdict does not change.

Earlier gate run: 43843705437.

## 14. Key preview on ancestors

**Pass on every platform, and reproduced. Ready for review.**

`got_it_behaviour`, scenario `combo`, with real Escape key-down events (**measured**):

| Run | First Escape | Second Escape |
| --- | --- | --- |
| Jewel | closes the tooltip; the list stays open | closes the list |
| With the patch, every platform | closes the tooltip; the list stays open | closes the list |
| Without, Windows and Linux | closes the list | nothing: the tooltip stays |

Without the patch, the second Escape does not close the tooltip. The request's "Rune today" row
says it does. This is because Ruwel's tooltip now hears Escape only through the preview. It is a
difference in the "without" build, not on the platform (**read in source**).

Tests: 3 of the 4 Rune `key_preview_tests` fail without; the fourth checks that no preview runs, so
it passes both ways (**measured**). Ruwel: `escape_reaches_the_anchor_before_its_combo_box` and
`escape_and_on_show_are_jewels` fail without (**measured**).

Difference: the Windows check listed `the_anchor_keeps_its_own_keys` under 14. With one feature
off at a time, it passes without 14 and fails without 15. **The reproduction is right**
(measured). Both Ruwel tests of 14 also need 15.

Earlier gate run: 44078277080.

## 15. A mount handler that runs in the commit that mounts the element

**Pass on every platform, and reproduced. Ready for review.**

`got_it_timeout`, the log at each step, headless (**measured**):

| Run | Log at steps 1 to 4 |
| --- | --- |
| Jewel and with the patch | `["shown"]`, `["shown"]`, `["shown"]`, `["shown", "dismissed"]` |
| Without | the click step is empty |

On screen the one-frame difference is too small to see. On Linux, the screenshot at about 2.05 s
gave "shown" in one run and "dismissed" in another, with and without the patch. That screenshot
falls within tens of milliseconds of the dismissal, so it tells the builds apart in neither
direction (**measured**).

Tests: Rune `mount_tests` (3). With no handler (Windows), all 3 fail. With the handler one frame
late (Linux), 2 fail and `a_mount_that_mounts_another_is_heard_in_the_same_frame` passes
(**measured**). Ruwel: `the_timeout_dismisses_as_jewels_does`,
`a_control_that_mounts_again_forgets_its_focus_hover_and_press` and
`the_anchor_keeps_its_own_keys` fail without (**measured**).

Not measured: the cost of the check per frame. Earlier gate run: 44083636459.

## 16. Elements set in a text's lines

**Pass on every platform, and reproduced. Ready for review.**

| Body | With the patch | Without |
| --- | --- | --- |
| Two lines, inline code on the second | 33.5 pt (macOS parity tree, Linux tree) | 16.0 pt, one line (Linux) |
| The same two lines, plain | 33.0 pt | 33.0 pt |
| One line with code, an icon and a link | 272.5 pt wide | 144.0 pt wide (Linux) |

All values are **measured**. On Windows the code box draws and wraps whole on screen. The balloon
is 1 px taller than the plain one at 100 %, and 18 px shorter without the patch (**measured**).

Tests: the 7 Rune `inline_slot_tests` fail without; Ruwel
`texts_set_in_a_texts_lines_neither_overlap_it_nor_make_its_space_trailing` and the two lint suites
fail without (**measured**).

Differences:

- The macOS check cites `inline_content_draws_in_boxes_and_names_the_body_with_its_text` for 16. It
  passes without the patch, because it checks the accessible name (Linux, **measured**). It does not
  prove the patch.
- The Windows check cites `a_box_centred_on_the_text_grows_compose_s_trimmed_lines` for the
  33.5 pt line. It also passes without the patch (Windows reproduction, **measured**).

Not tested: right-to-left text and a box in a text field. Earlier gate run: 44148759011.

## 17. Blend in sRGB on every path by default

**Pass where it was run, but on hold for one run.** Rune's own library tests must run on the gate
branch at `7f2460e` before the request goes to review.

### The patch, step by step

| Commit | What it is | Result |
| --- | --- | --- |
| original draft, on Rune `ba5e7c80` | The Windows and Linux checks ran this. | pass (measured) |
| `9c2f783` | first rebase onto Rune `745f98ec` | gate run 45094733268 failed in setup: the patch did not apply |
| `5035e79` | source part only, without the draft's test updates | gate run 45105559306 passed. Rune's library: 28 failures on macOS; 49 more failures on Windows (measured) |
| `7f2460e` | the draft's test updates ported, and the BT.709 video fix with its test | gate run 45191374046 passed, 0 failed checks (measured). Rune's library: not run |

The gate runs Ruwel's tests, clippy, the completeness check and the parity run. It does not run
Rune's library tests (**read in source**, `.github/workflows/gate.yml`). So the gate cannot show
whether `7f2460e` fixed the 28 and 49 failures. The test updates are believed to fix them
(**believed**).

### Numbers

`tests/srgb_default.rs`, pixels read back from a GPU `Offscreen` (**measured**):

| Path | Black 0.19 on #F7F8FA | White 0.1 on #2B2D30 |
| --- | --- | --- |
| sRGB by hand | 200, 201, 203 | 64, 66, 69 |
| Default today (macOS, Windows, Linux) | 225, 226, 228 | 98, 99, 100 |
| Default with the patch, macOS | 200, 201, 202 | 64, 66, 69 |
| Default with the patch, Windows | 201, 201, 203 | 64, 66, 68 |
| Default with the patch, Linux | equal to the sRGB opt-in path | equal to the sRGB opt-in path |
| Linear opt-in with the patch | 225, 226, 228 | 98, 99, 100 |
| Old idiom with the new `OFFSCREEN_FORMAT` (breaking case) | 192, 194, 198 | 31, 32, 33 |

The test fails without the patch and passes with it on every platform. Ruwel's snapshots do not
change: 0 of 633 on macOS, and 0 of 139 snapshots and trees in the reproduction (**measured**).
The reason is that an `App` already blends in sRGB (**read in source**). Ruwel: 856 passed,
0 failed on `5035e79`, macOS (**measured**).

### The video path

The sRGB video path has a real colour error, not rounding. With sRGB blending, a frame tagged
BT.709 skips the BT.709 decode. Computed from the two curves, the error is up to 16 levels, for
every input code from 18 to 54 (**measured**, and reproduced). For example, code 54 should give
70. The fix on `7f2460e` adds `bt709_video_draws_its_srgb_value_when_blending_in_srgb`, which gives
54 without the fix and 70 with it (**measured**).

Differences:

- The Linux check called the video difference "rounding, at most 2 levels". The test stops at its
  first wrong pixel, which is a saturated one. **The macOS check is right**: the curves give
  16 levels.
- The Linux check said that, with the linear pins taken out, only two tests fail. Its test filter
  missed one file. With all four files, 8 more tests fail, by up to 73 levels, because they expect
  linear values. **The reproduction is right** (measured). Those tests need their pins.
- The Windows check said that the video error cannot happen on Windows, because Rune `ba5e7c80`
  has no video playback there. The macOS check read Rune `745f98ec`, which decodes Windows Media
  Foundation frames as BT.709. **On the current Rune, Windows video is affected** (read in
  source, not measured on Windows).
- The Windows reproduction found 49 new Rune failures on `5035e79`, where the Windows check found
  none. Both are right: the check ran the original draft, which had the test updates, and the
  reproduction ran `5035e79`, which did not.
- The request text says that every parity fixture but one measured colours in linear light. On
  macOS the parity snapshots come from `App`, so the sRGB default changes none of them
  (**measured**). That sentence must go.
- The Linux check wrote "within the test's tolerance". The test uses `assert_eq!` (**read in
  source**). Wording only.
- The Ruwel counts on Linux (787 / 785) depend on two `icons_render` tests that fail at random
  with any build (**measured**). They say nothing about the patch.

## 18. Read an image's ICC profile and convert it to sRGB

**Pass on every platform, and reproduced. Ready for review.**

Decoded values against ColorSync (**measured**):

| File | Windows and Linux with the patch | Largest difference from ColorSync |
| --- | --- | --- |
| Display P3 PNG | 213, 115, 42 for 200, 120, 60; 0, 204, 0 for 0, 200, 0 | 0 |
| Adobe RGB PNG | 224, 121, 53 for 200, 120, 60 | 0 |
| P3 and Adobe RGB JPEG | as the PNG, within 1 level | 1 (the JPEG decoders differ by 1 before any conversion) |

On macOS, with a 1000 × 1000 sweep of every colour, the PNG conversion is within 2 levels of
ColorSync (**measured**, and reproduced). Without the patch, Rune shows the P3 values as if they
were sRGB: the P3 orange is 13 levels off in red and 18 in blue (**measured**).

Cost of the conversion for 1000 × 1000 pixels (**measured**):

| Build | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Release | 1.79 to 1.86 ms (reproduction: 1.70 to 1.72 ms) | not measured | not measured |
| Debug, Rune's dev profile | 53.8 ms (request) | about 132 ms | about 209 ms (reproduction: 198 ms) |

An sRGB-tagged file costs nothing measurable on every platform.

Tests: the 4 unit tests pass everywhere. Without the conversion, 2 fail; the other two check
files that must keep their bytes (**measured**, Linux).

Differences, neither of which changes the verdict:

- The macOS library count with the patch, 2368, is a slip. The base has 2367 and the patch adds 4,
  so 2371 is right (**measured** in the reproduction).
- The `one_snap` release binary is 6,400 bytes larger with the patch in the check, and 10,896 bytes
  smaller in the reproduction. Both are under 0.05 %. The absolute sizes differ by about 4 MB, with
  no known cause. `one_snap` may never call `decode()` (**believed**).

The draft did not apply to Rune `745f98ec`. It was rebased on macOS without a code change; Windows
and Linux ran it on `ba5e7c80`.

## 19. A read-only text input that keeps focus and selection

**Pass on every platform, and reproduced. Ready for review, with one change to the text.**

On screen on Linux: after End, Backspace and a typed `x`, the field still reads `Read-only`; without
the patch it reads `Read-onlx` (**measured**). Ctrl+A selects all of it in both builds.

Tests: 3 of the 7 Rune `read_only_input_tests` fail without the flag. The other 4 check what a
read-only field shares with an editable one (**measured**, Windows and Linux). Ruwel
`a_read_only_field_takes_the_focus_but_not_text` fails without (**measured**).

Differences:

- The request says that 5 Rune tests fail without the patch. With only the flag off, 3 fail. The
  text must say 3, or explain which parts of the patch the other 2 need.
- The "without" build turns the field back into an editable one, which also takes the focus. So it
  cannot test the focus and selection half of the request; only the "text does not change" half is
  tested (Windows reproduction, **read in source**).

Not run: input methods and paste with real input. No gate run ID for this request is in the
inputs; the patch is on main, and the main runs above include it.

## 20. Colour-manage macOS windows as sRGB

**On hold. The main part is fixed upstream; the rest is not measured.**

Rune `745f98ec` contains upstream commit `53baebed` (#902), which keeps the Metal layer's sRGB tag
(**read in source**). So the draft no longer applies. These parts of it are not upstream
(**read in source**): `NSWindow.colorSpace` set to sRGB for the wgpu-hal backend, the overlay
windows, and the `MacColorSpace::Unmanaged` opt-out. They were not rebased, and not measured on
screen, because the measuring window may take the focus on a desktop in use.

On Windows and Linux the draft changes nothing, as expected (**measured**): 12 snapshots on Windows
and 62 on Linux are byte-identical, 4 fixtures on screen differ in 0 pixels on X11 and Wayland, and
Rune's tests give the same failures with and without it.

Next step: rebase the remaining parts onto Rune `745f98ec`, then measure the wgpu-hal backend on
macOS with the screen free.

## 21. Keep the caret in view after a handled key and on focus

**Pass on every platform, and reproduced. Ready for review. On GNOME Wayland the gap is masked.**

`text_areas`, scenario `scroll`, the long area's scroll offset after the last step (**measured**):

| Run | Offset |
| --- | --- |
| Jewel | 101.5 pt |
| With the patch (Windows) | 101.5 pt |
| Without (Windows) | 84 pt: the caret is below the viewport |

On screen after a Return key-down: with the patch the new line is in view on every platform.
Without it, the caret is below the viewport on Windows and X11 (501 and 681 pixels differ on xfwm4,
1 610 and 2 198 on Mutter), but in view on Wayland (0 pixels differ) (**measured**).

Why Wayland hides the gap: on GNOME Wayland, Mutter answers each of Rune's cursor updates with an
input method `done` event (158 in one run). Rune runs each through `with_focused_state`, which
always sets `caret_follow` (**measured** and **read in source**). The same cause is Ruwel #578: a
focused text area cannot be scrolled with the wheel away from its caret on GNOME Wayland (0 pixels
change, against 1 268 on X11), with and without the patch (**measured**). That is a separate Rune
request.

Tests: 2 of the 3 Rune `caret_follow_tests` fail without the source change; the control case
passes both ways (**measured**). Ruwel `a_long_text_area_scrolls_and_follows_the_caret` fails
without (**measured**).

## 22. Glyph pens on Skia's quarter pixels

**On hold. Pass on macOS; no effect on Windows and Linux.**

On macOS, with the option, every line of `glyph_offsets` is within 0.04 px of Jewel. Without it,
the shift grows to −0.25 px for "rrrrrrrr" (**measured**, and reproduced). On Windows and Linux the
images are byte-identical with and without the option, headless and on screen (**measured**). The
reason is that Rune's default text mode off macOS (`WindfoilChromium`) already puts pens on
quarter pixels (**read in source**). So `glyph_pens_sit_on_skias_quarter_pixels` cannot fail on
Windows and Linux.

With the option on by default, Rune's library gives the same failures as without it on macOS and
Linux. On Windows one timing test failed once more and passes alone (**measured**).

Differences:

- The "without" column on macOS differs by up to 0.04 px between the check and the reproduction.
  The two used different ways to weigh ink (**believed**).
- The request gives "Er" as +0.06 px without the option. Both macOS runs give a negative value
  (−0.07 and −0.05). **The two macOS runs are right**; +0.06 is not reproduced.

Gate runs: 44887316694 (without) and 44891912236 (with).
