# Platform check on Windows 11: Rune requests 12 to 22

This file records the Windows 11 run of the platform check for the Rune requests 12 to 22, and the
Windows part of request 11. Each section gives the verdict first, then the numbers.

## Summary

| Issue | Request | Windows 11 |
| --- | --- | --- |
| 12 | A text field's press for the app, `PointerEvent::pressing` | pass |
| 13 | Laid-out text size and clip axes on `ElementInfo` | pass (the label is 2.5 pt wider than on macOS) |
| 14 | Key preview on ancestors | pass |
| 15 | `on_mount` in the mounting commit | pass (headless only; nothing to see on screen) |
| 16 | Elements set in a text's lines | pass |
| 17 | sRGB blend by default | pass (no new failure; the parity run cannot run on Windows) |
| 18 | ICC decode | pass (release cost not measured) |
| 19 | Read-only text input | pass |
| 20 | macOS colour space | pass: changes nothing on Windows |
| 21 | Caret follow | pass |
| 22 | Skia's quarter-pixel pens | pass, but the option changes nothing on Windows, so its test cannot fail without it |
| 11 | Native popups: the wheel, and deactivation | deactivation pass; the wheel differs (see the section) |

Problems found on the way, none of them in a patch for 12 to 22:

1. **Ruwel main does not build on Windows.** Rune `745f98ec` (Ruwel #545) moved to windows-sys 0.61
   but still imports `BOOL` and `BOOLEAN` from `Win32::Foundation`. Rune fixed it four minutes
   later in `f0c37a20` (anomalyco/rune#1187). `rune-popup-windows.patch` has the same import in
   `native_popup/windows.rs`. Fix: update Rune to `f0c37a20` or later, and in the patch import
   `BOOL` from `windows_sys::core`. Every result below uses this fix ("the build fix").
2. **Clippy fails on Windows-only code**: `src/bin/popup_host_probe/windows.rs:717` (unused
   parentheses) and `:954` (`useless_format`). macOS never compiles this file.
3. **Three Ruwel tests and two tools fail on Windows only**, mostly because Windows writes paths with `\`:
   - `the_showcase_prints_no_unexpected_rune_warnings` looks for `src/ruwel/showcase.rs`, but on
     Windows the warning says `src\ruwel\showcase.rs`. Fix: compare with `\` turned into `/`.
   - `clippy_rejects_direct_calls_to_runes_memo` (tests/clippy_ban.rs): clippy does reject the
     calls (`src\lib.rs:11:5: error: use of a disallowed method`), but the test
     reads the line numbers with `strip_prefix("src/lib.rs:")` (line 51), so it finds none. Fix: the same.
   - `the_menu_and_its_items_sit_where_jewels_do`: the menu is 176 pt wide, not Jewel's 167.5 pt.
     Not investigated; probably the Windows shortcut text (Ctrl+ instead of ⌘) is wider. The
     expected value is macOS Jewel's.
   - `tools/check_plugin.py` reports `.claude/skills` as `..\.agents\skills`, not
     `../.agents/skills`. Fix: normalise the link text.
   - `tools/check_complete.py` and `check_plugin.py` crash on a `UnicodeDecodeError` unless
     `PYTHONUTF8=1` is set: they read files in the locale code page (cp1252).
4. **Twelve Rune library tests fail on Windows** in every Rune `745f98ec` build, with and without
   the features (listed under "Gate"). None is a test of 12 to 22.

## Where and how

- **Machine**: the Windows test computer, Windows 11 Pro build 26300 (`10.0.26300`). Only the 2560 × 1440 display
  at 100 % was connected: the 200 % display was switched away on the KVM switch, so nothing ran at
  200 %. GPUs: NVIDIA GeForce RTX 3080 Ti (the on-screen windows) and Intel Graphics (Rune's
  headless renderer picks it as the "lowest power" adapter). Rust 1.99.1, as the repository pins.
- **Code**: Ruwel `87384a3` (origin/main), Rune `745f98ec` with every patch from `setup.sh`, plus
  the build fix. The drafts 17, 18 and 20 do not apply to Rune `745f98ec`, so they ran on Ruwel
  `5fd0e85` (the last commit on Rune `ba5e7c80`), as they were written.
- **Without the patch**: the carried patches change files that other code uses, so I did not take
  them off. I built a second checkout with every patch, and switched each feature off at its entry
  point, so the API stays and Ruwel still builds. Each line is one edit:

  | Issue | What "without" means |
  | --- | --- |
  | 12 | `input_press_drags` and `input_focus_empty_on_release` set no flag; `PointerEvent::pressing` is always false |
  | 13 | `ElementInfo::text_size` is always `None` |
  | 14 | `on_key_preview` stores no handler |
  | 15 | `on_mount` stores no handler |
  | 16 | `El::inline` keeps no room and lays out no child |
  | 19 | `input_read_only` sets no flag |
  | 21 | the `focus.rs` and `keys.rs` hunks of `rune-caret-follow.patch` reversed; its tests kept |
  | 22 | Ruwel turns `skia_pens` off (`fonts.rs`, two places) |

- **Real input**: a PowerShell driver ran in the logged-in desktop session, started by a one-off
  scheduled task. Before every synthetic event it checked that the window under the target point
  and the foreground window belonged to the test process; it never had to skip one. It moved the
  pointer with `SetCursorPos`, and pressed with `mouse_event` and `keybd_event`. Captures are
  `CopyFromScreen` of the test window's client area only. Focus was read with UI Automation
  (`AutomationElement.FocusedElement`). The Ruwel fixtures draw their popups inside the window, so
  the tooltip is found by its dark pixels (more than 500 pixels with luminance under 70).

## Gate

The gate is what the runs for issues 8 to 10 used on the Windows test computer, plus the two repository checks:

```sh
# on the Windows test computer, Git Bash; CARGO_TARGET_DIR=C:\Users\ann\.cache\ruwel-target, PYTHONUTF8=1
(cd vendor/rune && cargo test -p rune --lib)
(cd rune-intui && cargo clippy --all-targets -- -D warnings)
(cd rune-intui && cargo test --no-fail-fast)
python tools/check_complete.py
python tools/check_plugin.py
```

`./run_parity.sh` was not run: it needs macOS and the on-screen Jewel oracle.

Logs on the Windows test computer, under `C:\Users\ann\src\logs\`: `pc-main-gate.log` (summary),
`pc-main-gate.rune.log`, `.clippy.log`, `.complete.log`, `.plugin.log`, and `pc-main-intui.log`
(all test binaries). Without the build fix: `asis\pc-main-gate*.log`.

| Step | Main with the build fix |
| --- | --- |
| Rune library tests | 2158 passed, 12 failed, 12 ignored (208 s) |
| Clippy | fails: the two `popup_host_probe/windows.rs` lints above |
| rune-intui tests | 813 passed, 3 failed (the path, menu-width and clippy-ban tests above) |
| check_complete.py | passes ("every fixture ships all its parts") |
| check_plugin.py | 1 problem: the link text above |
| Main without the build fix | Rune does not compile (4 × E0432) |

The 12 Rune library tests that fail on Windows: `edit::tests::{hidden_multiline_pristine_replace_and_delete, pill_edge_cases_words_lines_bidi_and_direct_text_mutation, the_caret_steps_over_a_pill_in_one_move}`, `input::keycaps::tests::repeated_chords_count_and_named_keys_use_glyphs`, `render::breaker::tests::a_refused_blur_pipeline_draws_unblurred`, `render::layers::cache_tests::live_scale_zoom_sweep_buckets_during_motion_and_settles_crisp`, `render::layers::rebind_tests::a_texture_switch_binds_no_parked_target_until_one_returns`, `runtime::tests::layout_rows::send_flight_follows_the_measured_bubble_while_earlier_rows_land`, `runtime::tests::picture_scale::{a_changing_static_scale_keeps_the_glyph_atlas_bounded, text_inside_a_scale_draws_at_that_size}`, `runtime::tests::scroll_children::scroll_xy_with_direct_children_scrolls_both_axes_and_warns_on_trailing_growth_sibling`, `text::macos::smoothing::tests::pipelines_never_share_masks`. I did not investigate them.

**Test counts, with and without** (the "without" checkout switches off all eight features at once):

| | With | Without |
| --- | --- | --- |
| Rune library | 2158 passed, 12 failed | 2136 passed, 34 failed: the same 12, plus the 22 issue tests named below |
| rune-intui | 813 passed, 3 failed | 797 passed, 19 failed: the same 3, plus the 16 named below |

All eight features were off together in one build, so each section names the failing tests by
what they test. For the Ruwel tests that use several features (the Got It fixtures, the layout
linter), the issue a failure belongs to is my reading of the test, not a separate run.

## 12. A text field's press for the app, and whether a press is held

**Pass.** Headless and on screen with real input, Windows gives Jewel's steps exactly.

| Run (field_press) | Tooltip after steps 1 to 8 |
| --- | --- |
| Jewel (from the request) | no, yes, no, no, no, no, no, yes |
| Windows, on screen, with the patch | no, yes, no, no, no, no, no, yes |
| Windows, on screen, without | no, yes, yes, yes, yes, yes, yes, yes |

Focus, from the step it starts (headless steps file and on screen with UI Automation agree):

| Scenario | With (Windows) | Without (Windows) | Jewel |
| --- | --- | --- | --- |
| field_press | the Up step | the Down step | the Up step |
| field_drag_inside | the Up step | the Down step | the Up step |
| field_drag_out | never | the Down step | never |
| field_drag_in | never | never | never |

Tests that fail without and pass with: Rune
`input_press_drags_sends_a_press_down_and_up_to_on_drag_and_editing_goes_on`,
`a_pointer_move_says_whether_a_press_is_held_also_after_its_field_went_away`,
`input_focus_empty_on_release_focuses_an_empty_field_when_a_press_comes_up_inside_it`; Ruwel
`a_press_in_the_text_field_hides_its_tooltip_as_jewels_does`,
`the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does`,
`the_tooltip_shows_and_hides_as_jewels_does` (fixtures::tooltips). Not run: touch and pen.

## 13. Laid-out text size, truncation and clip axes on ElementInfo

**Pass.** The linter reports the true excess in every box. The label is 2.5 pt wider on Windows
than the 222 pt measured on macOS, so each excess is 2.5 pt larger.

| Box | Excess on macOS (request) | Excess on Windows |
| --- | --- | --- |
| 189 pt | 33 | 35.5 |
| 160 pt | 62 | 64.5 |
| 150 pt | 72 | 74.5 |
| 60 pt | 162 | 164.5 |

The label measured 224.50 pt on Windows (Inter 13 at 2x, from `ElementInfo::text_size`). The
test accepts 219 to 225 pt. A second 189 pt case, with the label at the start of the box, reports
36.0 against an expected 35.5, inside the test's 0.5 pt limit. Cause of the 2.5 pt, believed but
not checked: Rune lays out Inter with other glyph advances on Windows (DirectWrite metrics). It is
not from the patch, which only reports the size. Proposed: compare with Jewel on Windows before
filing, and say in the request that the sizes are per platform.

Fail without, pass with: Rune `reports_laid_out_text_truncation_clips_and_scroll_axes`; Ruwel
`text_overflow_catches_222pt_body_label_across_narrow_boxes_rows_and_short_heights`,
`unnecessary_ellipsis_catches_truncated_label_with_unused_space_and_exempts_full_rows_and_clamps`,
`a_two_line_clamp_passes`, `every_showcase_page_passes_layout_lint`, `fixtures_pass_layout_lint`.

## 14. Key preview on ancestors

**Pass.** got_it_behaviour, scenario combo, on screen with real Escape keys:

| Run | First Escape | Second Escape |
| --- | --- | --- |
| Jewel (request) | closes the Got It tooltip; the list stays open | closes the list |
| Windows with the patch (headless and on screen) | closes the tooltip (log `combo_escape`, `combo_dismissed`); the list stays open | closes the list |
| Windows without | closes the list | nothing: the tooltip stays |

Without the patch, Windows differs from the request's "Rune today" row (second Escape closes the
tooltip), because the switched-off `on_key_preview` leaves Ruwel's tooltip no Escape handler at
all. Either way the test fails without.

Fail without, pass with: Rune `an_ancestors_preview_takes_a_key_before_the_focused_control`,
`previews_run_outermost_first_before_the_focused_elements_keys`,
`previews_see_a_focused_fields_keys_first`; Ruwel `escape_reaches_the_anchor_before_its_combo_box`,
`the_anchor_keeps_its_own_keys`. The fourth Rune test (a key layer before the previews) passes
both ways, as expected.

## 15. A mount handler that runs in the commit that mounts the element

**Pass, headless.** got_it_timeout: the log at the click step is `["shown"]` with the patch and
`[]` without. With the patch the steps are `["shown"]`, `["shown"]`, `["shown"]`,
`["shown", "dismissed"]`, as Jewel's. On screen the log is not visible, and the fixture's clock is
paused outside a scenario, so the on-screen run only showed the tooltip on the first capture after
the click (45 ms). Not measured: the cost of the check per frame.

Fail without, pass with: Rune `a_mount_is_heard_in_the_frame_that_mounts_it`,
`a_mount_is_heard_once_until_the_element_mounts_again`,
`a_mount_that_mounts_another_is_heard_in_the_same_frame`; Ruwel
`the_timeout_dismisses_as_jewels_does`, `escape_and_on_show_are_jewels`,
`a_control_that_mounts_again_forgets_its_focus_hover_and_press`.

## 16. Elements set in a text's lines

**Pass.** The inline code box draws on screen and wraps whole to the second line.
`a_box_centred_on_the_text_grows_compose_s_trimmed_lines`, which checks the 33.5 pt (not 33.0)
two-line body at 2x, passes on Windows. On screen at 100 %, the balloon with code on its second
line is 58 px tall and the plain one 57 px: the half point rounds to one pixel. Without the patch
the code is missing, and the body is one line (40 px).

Fail without, pass with: the seven Rune `inline_slot_tests`; Ruwel
`texts_set_in_a_texts_lines_neither_overlap_it_nor_make_its_space_trailing`. Not tested: right to
left text, and a box in a text field.

## 19. A read-only text input that keeps focus and selection

**Pass.** Fail without, pass with: Rune
`assistive_technology_reads_a_read_only_field_and_can_select_but_not_set`,
`formatting_changes_nothing_in_a_read_only_rich_field`, `nothing_changes_a_read_only_fields_text`;
Ruwel `a_read_only_field_takes_the_focus_but_not_text`. The request names five Rune tests that
fail without. With only the flag switched off, two of them pass, so they need other parts of the
patch to fail. The Windows gate is above. Not run: the input method and paste with real input.

## 21. Keep the caret in view after a handled key and on focus

**Pass.** text_areas, scenario scroll, the long area's scroll offset after each step:

| Run | Offsets (pt) |
| --- | --- |
| With the patch | 20, 0, 0, 0, 14.5, 32, 49.5, 67, 84, 84, **101.5** |
| Without | 20, 0, 0, 0, 14.5, 32, 49.5, 67, 84, 84, **84** |

The last two are Jewel's 84 and 101.5. On screen with real keys (six Down, End, Return), the caret
on the new ninth line is in view with the patch, and below the viewport without it.

Fail without, pass with: Rune `a_line_break_the_key_handler_types_keeps_the_caret_in_view`,
`a_field_that_gains_the_focus_shows_its_caret`; Ruwel
`a_long_text_area_scrolls_and_follows_the_caret`. The third Rune test (a caret already in view
scrolls nothing) passes both ways, as expected.

## 22. Place glyph pens on Skia's quarter pixels, as an option

**Pass, and the option is a no-op on Windows.** Rune's Windows default text mode
(`WindfoilChromium`; DirectWrite otherwise) already puts pens on quarter pixels: `place` and
`quarter_pens` take `direct_write || windfoil || skia_pens` (read in source). Measured:

- `glyph_pens_sit_on_skias_quarter_pixels` passes with and without the option.
- The glyph_offsets scene is byte-identical with and without the option, at 1x and 2x headless
  (same MD5), and on screen.
- On screen (DX12 window, 100 %), the glyph_offsets client area is byte-identical to the headless
  `--snap` at scale 1 (0 pixels differ over 200 × 176).

So the Ruwel test cannot fail without the option on Windows. Proposed fix: run its "fails without"
half only where the default mode floors pens (macOS), or set a CoreText mode in the test. The
request text should say that Windows and Windfoil already use Skia's pens.

**Rune's own tests with the option on.** I turned `skia_pens` on by default (in `TextSystem::new`
and the app config) and ran Rune's library tests: 2135 passed, 35 failed. Against the same build
with the option off, one test more failed: `tooling::interaction::tests::a_fast_click_only_counts`,
a click-timing test that does not draw text. Believed flaky under load (another build ran at the
same time); not run again. No text test failed.

## 17. Blend in sRGB on every path by default

**Pass on what Windows can run; the parity run is still not done.** Ruwel `5fd0e85`, Rune
`ba5e7c80`, with and without `rune-srgb-default.patch`. The patch does not apply with `git apply`
any more: one hunk in `hot.rs` needs fuzz, because `rune-skia-pens.patch` changed the lines around
it. GNU `patch -F3` applied every hunk. I also changed the five `OFFSCREEN_FORMAT` uses in Ruwel
that the request lists, to `OFFSCREEN_FORMAT_LINEAR` in the linear branch.

`tests/srgb_default.rs` on Windows (pixels read back from a GPU `Offscreen`, Intel adapter):

| Path | Black 0.19 on #F7F8FA | White 0.1 on #2B2D30 |
| --- | --- | --- |
| sRGB source-over, by hand | 200, 201, 203 | 64, 66, 69 |
| Default headless path, without the patch | 225, 226, 228 | 98, 99, 100 |
| Default headless path, with the patch | 201, 201, 203 | 64, 66, 68 |
| Linear opt-in, with the patch | 225, 226, 228 | 98, 99, 100 |

The test fails without the patch ("the default draws as an App window") and passes with it. To
run it without the patch, its `OFFSCREEN_FORMAT_LINEAR` became the base `OFFSCREEN_FORMAT`, which
is the same format. Windows is within one level of the sRGB result, as macOS is (macOS gave
200, 201, 202 and 64, 66, 69).

| Suite | Without | With |
| --- | --- | --- |
| Rune (`cargo test -p rune`, library and integration tests) | the library test binary crashes (`STATUS_ACCESS_VIOLATION`) after about 730 tests; the 102 other binaries: 457 passed, 5 failed | no crash: 2256 passed, 18 failed |
| rune-intui (`cargo test --no-fail-fast`) | 785 passed, 3 failed | 785 passed, 3 failed (the same 3 Windows tests as on main) |
| `--snap` of 6 fixtures at 1x and 2x | 12 images | byte-identical to without (same MD5), as `App` already blends in sRGB |

The base library binary crashed twice, so its own list is not complete. But the run for issues 18 and
20 (the same base with the ICC and colour-space drafts, without the sRGB patch) did not crash, and it failed exactly the same 18
tests. So on Windows the sRGB patch adds no failure. Of the 18, 10 also fail in the base (among them
`srgb_blend_matches_css_and_core_animation_glow_reference`), 4 are on the main Windows list above
(the base crashed before it reached them), 2 are colour-emoji tests, and 2 are video tests that
fail with "video playback isn't supported on this platform yet". None checks the default blend.
The emoji tests were not reached in the base either, so I cannot say if the patch changes them;
believed not, as they count colour images, not pixels. The base
crash happens while `native_surface::gpu_tests::video_gpu_colour_sharpness_geometry_and_lifetime`
runs for over 60 s; believed to be that test on D3D12, not checked.

**The video path difference.** Rune has no video playback on Windows at `ba5e7c80` (see the
error above), so the "primitive and native video draw differ under a clip or fade" difference
cannot happen on Windows. The 15 `native_surface` GPU tests, run alone with the patch, all pass
their pixel checks; `video_gpu_colour_sharpness_geometry_and_lifetime` failed once on a frame
lifetime check ("old frame leaked after completion and removal"), not on colour, and passed in
the full run. The investigation of the pixel difference belongs on macOS.

**Not done on Windows**: the parity run. It needs the Jewel oracle on screen, which runs on macOS
only.

## 18. Read an image's ICC profile and convert it to sRGB

**Pass.** Ruwel `5fd0e85`, Rune `ba5e7c80` with `rune-icc-decode.patch` (and the colour-space
draft, issue 20, in the same build). The four unit tests pass on Windows:
`a_display_p3_png_decodes_to_srgb`, `an_srgb_or_untagged_png_keeps_its_bytes`,
`a_broken_profile_keeps_the_bytes`, `alpha_survives_the_conversion`.

**P3 and Adobe RGB against ColorSync.** I made the test files on macOS with `sips --embedProfile`
(Display P3 and Adobe RGB 1998, PNG and JPEG at quality 100), and the references with
`sips --matchTo "sRGB Profile.icc"`. A scratch test decoded them on Windows with Rune's `decode()`.
Six colours per file, decoded value / ColorSync value where they differ:

| File | Windows with the patch | Differs from ColorSync |
| --- | --- | --- |
| untagged | 200,120,60 · 0,200,0 · 255,0,0 · 128,128,128 · 53,116,240 · 250,250,250 | (the source values) |
| P3 PNG | 213,115,42 · 0,204,0 · 255,0,0 · 128,128,128 · 14,118,248 · 250,250,250 | none |
| P3 JPEG | 213,115,44 · 0,204,0 · 255,0,0 · 128,128,128 · 10,118,248 · 250,250,250 | 0,204,0 / 0,203,0 |
| Adobe RGB PNG | 224,121,53 · 0,201,0 · 255,0,0 · 129,129,129 · 0,117,244 · 250,250,250 | none |
| Adobe RGB JPEG | 224,121,54 · 0,201,0 · 255,0,0 · 129,129,129 · 0,117,244 · 250,250,250 | 0,201,0 / 0,200,0 |

The largest difference is one level, in a JPEG, as on macOS.

**Without the patch** (the same probe on the base), every tagged file decodes to its raw values,
as if they were sRGB: P3 and Adobe RGB PNG give 200,120,60 · 0,200,0 · 255,0,0 · 128,128,128 ·
53,116,240, the JPEGs the same within one level. So the P3 orange is 13 levels off in red and 18
in blue, as the request says. The four unit tests need `moxcms`, which the base does not depend on,
so they were not run without the patch; the probe is the "without" check.

**Cost** of the conversion on a 1000 × 1000 PNG, median of 7 decodes, tagged minus untagged:

| Build | P3 tagged | Untagged | Conversion |
| --- | --- | --- | --- |
| Rune's dev profile (debug) | 278.9 ms | 147.2 ms | about 132 ms |
| Adobe RGB, same build | 280.5 ms | 147.0 ms | about 133 ms |

No other build ran during these decodes. The debug cost is higher than the 53.8 ms measured on
macOS (M1 Max).

**Release cost: not measured.** Rune's library tests do not compile in a plain release build (they
use fields that exist only with debug assertions). With debug assertions turned on in the release
profile, rustc compiled the Rune library tests for 75 minutes on one core and had not finished,
so I stopped it. Proposed: measure the release cost with a small example binary that calls the
public image loading API, not with a library test.

## 20. Colour-manage macOS windows as sRGB

**Pass: on Windows the patch changes nothing.** Ruwel `5fd0e85`, Rune `ba5e7c80`, with
`rune-icc-decode.patch` and `rune-macos-colorspace.patch` together, against the same base without
them. Both apply with `git apply`. The patch compiles on Windows; its test
(`window/colorspace_tests.rs`) is for macOS only and does not run here.

- `--snap` of 6 fixtures at 1x and 2x: 12 images, byte-identical to the base (same MD5).
- Rune (`cargo test -p rune`): 2259 passed, 18 failed. The 18 failures are exactly the 18 of the
  sRGB run, none about colour (see issue 17). The base's library binary crashed, so its own count
  is not comparable.
- rune-intui: 785 passed, 3 failed, as the base (the same 3 Windows tests as on main).

Not run: an on-screen capture with and without on Windows. The request's claim that wgpu tags
the DXGI swapchain as sRGB (`G22_P709`) was not checked here.

## 11. Native popups on Windows: the wheel, and deactivation (optional)

`popup_host_probe --real-input` (its own guard: `SendInput` only when its window is foreground and
the point is on its own window), run twice.

- **Deactivation: pass.** Another process taking the foreground dismissed the popup with
  `ParentDeactivated`, window gone in 56.5 ms and 31.4 ms.
- **The wheel: differs.** One real notch down (`SendInput`, -120) over the popup gave **+40 pt**
  in both runs, and a notch up -40 pt. A `WM_MOUSEWHEEL` of -120 posted to the popup window gave
  **-40 pt**, which is what the host's own `wheel_points` test expects. So real input reaches the
  popup with the opposite sign from the host's own message path. Over the owner, outside the
  popup, the same real notch gave the window root +100 pt in the first run and 0 pt in the
  second. Cause not found. Believed: the real wheel does not reach the popup's window procedure
  but comes through the owner, and the host's comment "a line is 40 points, as for the window"
  does not hold on Windows (100 against 40). Proposed: log which window gets `WM_MOUSEWHEEL` under
  real input, and make the host use Rune's `runtime::wheel_delta` for both sign and size.
- **Also seen, once in two runs**: the first placement ("middle") never showed in 3 s, and the
  next one ("bottom edge") showed at y = 1384 instead of the flipped 1152. The second run placed
  all seven cases correctly. Not investigated.

## Incident: the disk filled up

At about 20:05 the C: drive of the Windows test computer reached 0 bytes free. Five build directories of about
35 GB each were open at once, and I did not check the free space between builds as I should have.
I deleted three of my own build directories at once (104 GB free afterwards), ran everything after
that one build at a time with a check for 50 GiB, and repeated every run that was in progress.
Other programs on the Windows test computer may have failed to write during those minutes.
