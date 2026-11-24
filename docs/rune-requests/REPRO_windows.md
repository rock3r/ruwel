# Reproduction of the Windows platform check (Rune requests 11 to 22)

This file checks every number in `PLATFORM_CHECK_windows.md` (branch
`pcheck/windows-rune-requests`) with new builds, made from a clean checkout. The person who ran
this check did not take part in the first run. Each section gives the verdict first, then the
numbers: the first run's value, the value here, and whether they match.

## Summary

| Issue | Verdict | Short reason |
| --- | --- | --- |
| 12 | reproduced | Same tooltip steps, focus steps and failing tests, headless and on screen |
| 13 | reproduced | Label 224.50 pt; all five excess values the same |
| 14 | reproduced | Same Escape behaviour with and without; same failing tests. One Ruwel test listed here belongs to 15 |
| 15 | reproduced | Same log with and without. Checked with 14 and 15 off one at a time (see the section) |
| 16 | reproduced | Code box drawn and wrapped; one line without. Heights are now popup windows, see the section |
| 17 | differs | Pixel values reproduced exactly. But the rebased patch on `claude/platform-17-srgb` makes 49 Rune tests fail that pass without it |
| 18 | reproduced | All decoded values and the debug cost match |
| 19 | reproduced | Same failing tests; the "without" switch cannot test the focus half (see the section) |
| 20 | reproduced | Snaps byte-identical, same 18 Rune failures |
| 21 | reproduced | Same scroll offsets; same on-screen result |
| 22 | reproduced | Option changes nothing on Windows; on-screen and headless images identical |
| 11 | reproduced | Same wheel signs and sizes, same deactivation result; the one-off placement fault did not happen |
| Gate | reproduced, with expected changes | Same 12 Rune and 3 Ruwel failures; the build and clippy problems are fixed on main now |

The differences, one line each:

1. **17**: the rebased `rune-srgb-default.patch` (299 lines) leaves out the test updates and the
   `tests/srgb_default.rs` test of the original draft (2337 lines). With it, 49 more Rune tests fail
   on Windows. The first run's "no new failure" was for the original draft on Rune `ba5e7c80`.
2. **17, 18, 20**: the base library test binary did not crash here (`STATUS_ACCESS_VIOLATION` in
   the first run). It ran to the end: 2255 passed, 18 failed, the same 18 as with the drafts.
3. **Gate**: test counts are higher, because main has moved on. The set of failing tests is the same.
4. **12, 14, 15, 16 on screen**: popups are native windows on main now, not drawn in the test
   window. The tooltip is seen as its own window of the test process, not by dark pixels.
5. **14 and 15**: with one feature off at a time, `the_anchor_keeps_its_own_keys` fails without
   15 and passes without 14. The first run listed it under 14. Two other Got It tests fail
   without either feature.

## Where and how

- **Machine**: the Windows test computer, Windows 11 Pro build 26300, the same machine as the first run. Only the
  2560 × 1440 display at 100 % was connected, as in the first run.
- **Code**: Ruwel `c8661f9` (origin/main at the start; main moved on to `d620777` during the run,
  with a new Typography page and fixture only; no Rune patch and no `setup.sh` change), Rune `745f98ec` with every patch in `setup.sh`. Main
  now carries the windows-sys fix (#579, #581), so no build fix was needed.
  - Issue 17: branch `claude/platform-17-srgb` (`5035e79`), as asked. Without the patch: the same
    branch with `rune-srgb-default` taken out of `PATCHES` and the four Ruwel files of `5035e79`
    put back to their parent, because the base has no `OFFSCREEN_FORMAT_LINEAR`.
  - Issues 18 and 20: Ruwel `5fd0e85`, Rune `ba5e7c80`, as in the first run, because the drafts
    do not apply to `745f98ec`. Both drafts in one build, against the same base without them.
  - The draft patch files are the same bytes as the first run's (same MD5).
- **Checkouts**: new folders on the Windows test computer, made from git bundles of origin and of Rune, not from the
  first run's folders. Only `vendor/jewel` and `vendor/icons` (the Jewel 0.43.0 JARs at
  `38b420a`, stamped) were copied, to avoid a Jewel build.
- **Builds**: one at a time, in a target folder of my own. The first gate used the default dev
  profile. It took the free space from 105 GB to 47 GB, so every later build ran with
  `CARGO_INCREMENTAL=0` and no debug information. That changes no behaviour, and the "with" counts
  were the same both ways (a second full "with" gate ran by mistake, see below). Free space was
  checked before each build and never went under 50 GiB at a check.
- **Without the patch**: I made my own copy of main with every patch, then switched each feature
  off with the edits in the first run's table. A script made the edits, and it fails when a text
  is not found. Each edit matched once (12 matched in three files for `pressing`). The eight
  features were off together, as in the first run. In addition, issues 14 and 15 were each
  switched off alone, to check the attribution of the Got It tests.
- **Real input**: a guarded PowerShell driver, adapted from the first run's. Before every mouse
  and key event, also before each release, it checks that the window under the point and the
  foreground window belong to the test process. It never had to skip an event. It ran through a
  one-time scheduled task in the logged-in session. The task was deleted after the on-screen runs,
  and `schtasks /query` then reported it missing. Captures are the test window's client area, and
  each of the test process's popup windows on its own.
- **ICC test files**: made again on macOS with `sips`, not copied. The ColorSync references came
  out the same as the first run's.

Logs and scripts stay on the Windows test computer: `C:\Users\ann\src\repro-logs\` (gate, suites, probes)
and `C:\Users\ann\src\repro-in\` (scripts, ICC files, on-screen step logs and captures under
`drv\out\`). The checkouts and the build folder are deleted.

A slip on the way: the first "without" copy lost its edits, because copying the checkout stopped
at two symbolic links and the script ended before the edits. That gate ran on an unedited copy.
It gave the same counts as "with" (2162 and 12; 859 and 3), which confirms that the "with" run
repeats. I fixed the copy and ran "without" again.

## Gate

Commands, in Git Bash on the Windows test computer, `PYTHONUTF8=1`:

```sh
(cd vendor/rune && cargo test -p rune --lib)
(cd rune-intui && cargo clippy --all-targets -- -D warnings)
(cd rune-intui && cargo test --no-fail-fast)
python tools/check_complete.py
python tools/check_plugin.py
```

| Step | First run (`87384a3` + build fix) | Here (`c8661f9`) | Match |
| --- | --- | --- | --- |
| Rune library tests | 2158 passed, 12 failed, 12 ignored | 2162 passed, 12 failed, 12 ignored | same 12 failures |
| Clippy | fails on two `popup_host_probe/windows.rs` lints | passes | fixed on main |
| rune-intui tests | 813 passed, 3 failed | 859 passed, 3 failed | same 3 failures |
| check_complete.py | passes | passes | yes |
| check_plugin.py | 1 problem, the `..\.agents\skills` link text | the same 1 problem | yes |

The 12 Rune failures have the same names as the first run's list. The 3 rune-intui failures are
the same three tests: the `\` path in the showcase warning, the clippy-ban line numbers, and the
176 pt menu width.

Why the counts differ: I compared the test names in the first run's logs (still on the Windows test computer) with
mine. Rune has 4 new tests and 1 renamed one, from patches that changed on main (popup API,
popup headless, press observer, text baselines). rune-intui has 75 new and 29 removed or renamed
test names. I did not check each one. None of them is a test named for 12 to 22: all the issue
tests are in both runs.

**With and without** (all eight features off together):

| | First run, with | First run, without | Here, with | Here, without |
| --- | --- | --- | --- | --- |
| Rune library | 2158 passed, 12 failed | 2136 passed, 34 failed | 2162 passed, 12 failed | 2140 passed, 34 failed |
| rune-intui | 813 passed, 3 failed | 797 passed, 19 failed | 859 passed, 3 failed | 843 passed, 19 failed |

The difference is 22 Rune tests and 16 Ruwel tests in both runs, and they have the same names.
No test passed without the features that failed with them.

## 12. A text field's press, and whether a press is held

**Reproduced.**

| Run (field_press) | Tooltip after steps 1 to 8 | Match |
| --- | --- | --- |
| First run, with | no, yes, no, no, no, no, no, yes | |
| Here, with, on screen | no, yes, no, no, no, no, no, yes | yes |
| First run, without | no, yes, yes, yes, yes, yes, yes, yes | |
| Here, without, on screen | no, yes, yes, yes, yes, yes, yes, yes | yes |

Here the tooltip is a native popup window. "Yes" means the test process had a visible
`RunePopup` window at that step.

Focus, from the step it starts (headless steps files, and UI Automation on screen; they agree):

| Scenario | With (first / here) | Without (first / here) |
| --- | --- | --- |
| field_press | the Up step / the Up step | the Down step / the Down step |
| field_drag_inside | the Up step / the Up step | the Down step / the Down step |
| field_drag_out | never / never | the Down step / the Down step |
| field_drag_in | never / never | never / never |

The same three Rune tests and three Ruwel tests fail without and pass with.

## 13. Laid-out text size and clip axes on ElementInfo

**Reproduced.** Command: the test `text_overflow_catches_222pt...` with a scratch print of each
excess, then the print taken out again.

| Box | First run | Here | Match |
| --- | --- | --- | --- |
| label width | 224.50 pt | 224.50 pt (height 15.50 pt) | yes |
| 189 pt | 35.5 | 35.50 | yes |
| 160 pt | 64.5 | 64.50 | yes |
| 150 pt | 74.5 | 74.50 | yes |
| 60 pt | 164.5 | 164.50 | yes |
| 189 pt, label at the start | 36.0 (expected 35.5) | 36.00 (expected 35.50) | yes |

The same Rune test and five Ruwel tests fail without and pass with.

On the method: the "without" edit sets only `text_size` to `None`. The issue also adds truncation,
`text_cut`, `clips` and `scroll_axes`, which stay on. So the "without" build does not show that
the tests need those fields. The Rune test fails anyway, at its first assertion on `text_size`.

## 14. Key preview on ancestors

**Reproduced.** got_it_behaviour, scenario combo, real Escape keys:

| Run | First Escape | Second Escape | Match |
| --- | --- | --- | --- |
| With (here, on screen and headless) | closes the tooltip; the list stays open | closes the list | yes |
| Without (here, on screen and headless) | closes the list | nothing; the tooltip stays | yes |

Headless with: the log is `combo_shown`, `combo_escape`, `combo_dismissed`, as in the first run.
The same three Rune tests fail without. The fourth (`a_key_layer_comes_before_the_previews_behind_it`)
passes both ways.

On attribution: with all eight features off, the headless log is empty from the first step, not
just after Escape, because issue 15 (`on_mount`) is off too, and the tooltip reports
`combo_shown` from its mount handler. With issue 14 off alone, see the result under 15.

## 15. A mount handler that runs in the commit that mounts the element

**Reproduced.** got_it_timeout, headless log per step:

| Run | Steps | Match |
| --- | --- | --- |
| With | `["shown"]`, `["shown"]`, `["shown"]`, `["shown", "dismissed"]` | yes |
| Without | `[]`, `[]`, `[]`, `["dismissed"]` | yes (the first run gave `[]` at the click step) |

On screen the tooltip window was there 16 ms after the click and 1.5 s later, and gone at 2.2 s,
with and without the patch. As the first run says, the difference shows only in the log.

The same three Rune tests fail without.

**Attribution checked with one feature off at a time.** The first run switched all eight
features off together and assigned the Got It tests by reading them. I built main twice more,
once with only issue 14 off and once with only issue 15 off, and ran rune-intui's tests
(`cargo test --no-fail-fast`). New failures against "with":

| Ruwel test | First run says | Only 14 off | Only 15 off |
| --- | --- | --- | --- |
| `escape_reaches_the_anchor_before_its_combo_box` | 14 | fails | fails |
| `the_anchor_keeps_its_own_keys` | 14 | passes | fails |
| `escape_and_on_show_are_jewels` | 15 | fails | fails |
| `the_timeout_dismisses_as_jewels_does` | 15 | passes | fails |
| `a_control_that_mounts_again_forgets_its_focus_hover_and_press` | 15 | passes | fails |

So `the_anchor_keeps_its_own_keys` belongs to 15, not 14. Issue 14 has two Ruwel tests that fail
without it, and both also need 15. No Ruwel test fails without 14 alone and passes without 15
alone. The Rune tests are clear by their module (`key_preview_tests`, `mount_tests`). I did not
run this check for the other six issues.

## 16. Elements set in a text's lines

**Reproduced, with a different way to measure.** Main now shows the Got It balloon in a native
popup window, so I measured the popup windows, which include the shadow margin:

| Balloon | First run (in the window) | Here (popup window) |
| --- | --- | --- |
| code on the second line, with | 58 px | 66 px |
| plain text, two lines | 57 px | 65 px |
| code on the second line, without | 40 px | 48 px |

The differences are the same: one pixel between the two-line balloons, 18 px less without the
patch. The cropped capture shows the code box on the second line, whole. The test
`a_box_centred_on_the_text_grows_compose_s_trimmed_lines` passes, but it also passes without
the patch, so it does not test the patch. The seven Rune
`inline_slot_tests` and the Ruwel test fail without and pass with.

## 17. Blend in sRGB on every path by default

**Differs.** The pixel values reproduce exactly. The Rune test suite does not: the rebased patch
makes 49 Rune tests fail.

`tests/srgb_default.rs` is not in the rebased patch. I took it from the original draft and ran it
on the branch with and without the patch (without: `OFFSCREEN_FORMAT_LINEAR` replaced by the base
`OFFSCREEN_FORMAT`, as in the first run). Intel adapter, headless:

| Path | First run | Here | Match |
| --- | --- | --- | --- |
| sRGB by hand, light / dark | 200,201,203 / 64,66,69 | 200,201,203 / 64,66,69 | yes |
| Default, without the patch | 225,226,228 / 98,99,100 | 225,226,228 / 98,99,100 | yes |
| Default, with the patch | 201,201,203 / 64,66,68 | 201,201,203 / 64,66,68 | yes |
| Linear opt-in, with the patch | 225,226,228 / 98,99,100 | 225,226,228 / 98,99,100 | yes |

The test fails without ("the default draws as an App window") and passes with.

| Suite | First run (draft on `ba5e7c80`) | Here, without (branch) | Here, with (branch) |
| --- | --- | --- | --- |
| Rune, `cargo test -p rune --no-fail-fast` | without: library crash; with: 2256 passed, 18 failed | 2623 passed, 16 failed | 2574 passed, 65 failed |
| rune-intui | 785 passed, 3 failed both ways | 852 passed, 3 failed | 852 passed, 3 failed |
| `--snap`, 6 fixtures at 1x and 2x | byte-identical | 12 images | byte-identical to without |

The 16 failures without are the 12 Windows library failures plus four integration tests
(`canvas_input`, `disabled_trace_hooks...`, `radial_srgb::srgb_blend_matches_css...`,
`selectable_text::copy_select_all...`). With the patch, these 16 still fail and 49 more fail.
Each of the 49 is in a file that the original draft changed and the rebased patch does not: for example `backdrop_blur`, `border_gradient`, `links`, `selection_run`,
`sticky`, the `render::layers` tests and the five `shimmer` tests. I believe they check pixel
values made with linear blending, and the original draft updated them. Not checked one by one.

So the result "no new failure" holds for the original draft, but not for the branch. Before the
branch is used for a gate, it needs the test updates and `tests/srgb_default.rs` back. This is not
a Windows problem; the same tests would very likely fail on macOS too (not run here).

Not done on Windows, as in the first run: the parity run. The video path difference cannot happen,
because Rune has no video playback on Windows.

## 18. Read an image's ICC profile and convert it to sRGB

**Reproduced.** My own probe (`image::repro_icc_probe`, a scratch test, taken out after the run),
on Rune `ba5e7c80` with the draft:

| File | First run | Here | Match |
| --- | --- | --- | --- |
| untagged | 200,120,60 · 0,200,0 · 255,0,0 · 128,128,128 · 53,116,240 · 250,250,250 | the same | yes |
| P3 PNG | 213,115,42 · 0,204,0 · 255,0,0 · 128,128,128 · 14,118,248 · 250,250,250 | the same | yes |
| P3 JPEG | 213,115,44 · 0,204,0 · 255,0,0 · 128,128,128 · 10,118,248 · 250,250,250 | the same | yes |
| Adobe RGB PNG | 224,121,53 · 0,201,0 · 255,0,0 · 129,129,129 · 0,117,244 · 250,250,250 | the same | yes |
| Adobe RGB JPEG | 224,121,54 · 0,201,0 · 255,0,0 · 129,129,129 · 0,117,244 · 250,250,250 | the same | yes |

ColorSync (made here with `sips --matchTo`) differs by one level in the same two places as in the
first run: P3 JPEG green 203, Adobe RGB JPEG green 200.

Without the draft: the PNGs decode to the source values, the JPEGs to 200,120,61 · 0,200,0 ·
254,0,0 · 128,128,128 · 52,116,240 · 250,250,250 (within one level). Same as the first run.

The four `icc_tests` pass on Windows.

Cost on a 1000 × 1000 PNG, median of 7 decodes, Rune's dev profile:

| | First run | Here |
| --- | --- | --- |
| P3 tagged / untagged | 278.9 / 147.2 ms | 282.2 / 151.8 ms |
| Adobe RGB tagged / untagged | 280.5 / 147.0 ms | 283.3 / 151.5 ms |
| Conversion | about 132 ms | about 130 to 132 ms |
| Base, P3 tagged / untagged | not given | 146.9 / 146.7 ms (no conversion) |

My build had no debug information, so the times are not strictly the same setup. Another build
did not run at the same time. Release cost: not measured, as in the first run.

## 19. A read-only text input that keeps focus and selection

**Reproduced.** The same three Rune tests and the Ruwel test fail without and pass with.

On the method: the "without" edit makes `input_read_only` set no flag. That turns the field back
into an editable field. An editable field also takes the focus and moves its selection, so
`a_read_only_field_takes_the_focus_and_moves_its_selection` passes both ways. This "without"
cannot show the focus and selection half of the request. Only the "cannot change the text" half
is tested. A fair "without" for the other half would be Rune's own read-only text, which takes no
focus.

## 20. Colour-manage macOS windows as sRGB

**Reproduced.** Same build as 18, both drafts together, against the base.

| Check | First run | Here | Match |
| --- | --- | --- | --- |
| `--snap`, 6 fixtures at 1x and 2x | byte-identical to the base | byte-identical | yes |
| Rune, `cargo test -p rune` | 2259 passed, 18 failed | 2259 passed, 18 failed | yes, the same 18 names |
| rune-intui | 785 passed, 3 failed | 785 passed, 3 failed | yes |
| Base Rune | library binary crashed | 2255 passed, 18 failed, no crash | differs |

The base failed the same 18 tests as the build with the drafts. So on Windows the drafts add no
failure. In the first run this was an inference from another build, because the base crashed.

## 21. Keep the caret in view after a handled key and on focus

**Reproduced.** text_areas, scenario scroll, offset of the long area after each step:

| Run | First run | Here |
| --- | --- | --- |
| With | 20, 0, 0, 0, 14.5, 32, 49.5, 67, 84, 84, 101.5 | the same |
| Without | 20, 0, 0, 0, 14.5, 32, 49.5, 67, 84, 84, 84 | the same |

On screen (six Down, End, Enter): with the patch the caret on the new ninth line is in view; without
it, the area still shows lines 6 to 8 and the caret is below. The same two Rune tests and the Ruwel
test fail without. `a_line_break_rune_types_keeps_the_caret_in_view` passes both ways.

## 22. Place glyph pens on Skia's quarter pixels, as an option

**Reproduced.** In the patched source, `place` takes `direct_write || windfoil || skia_pens` and
`quarter_pens` takes `direct_write() || look().is_some() || skia_pens`.

- `glyph_pens_sit_on_skias_quarter_pixels` passes with and without the option.
- The 16 headless snaps (8 fixtures at 1x and 2x) are byte-identical with and without (same MD5).
- On screen, the glyph_offsets capture is byte-identical with and without, and identical to the
  headless 1x snap: 0 of 200 × 176 pixels differ.

So the Ruwel test cannot fail on Windows, as the first run says.

**Rune's tests with the option on by default.** In the "without" copy, `skia_pens: true` in
`text.rs` and `app/config.rs`, then `cargo test -p rune --lib`:

| | First run | Here |
| --- | --- | --- |
| Option on | 2135 passed, 35 failed | 2139 passed, 35 failed |
| Extra failure against option off | `tooling::interaction::tests::a_fast_click_only_counts` | the same test |

The same extra failure came back, although here no other build ran at the same time. So "flaky
under load" is not the whole reason. I then ran that test alone three times with the option on
and three times with it off: it passed all six times. So the option does not break it; it fails
only in the full parallel run. Believed: a timing test that is sensitive to how busy the test
threads are. No text test failed.

## 11. Native popups on Windows: the wheel and deactivation

**Reproduced.** `popup_host_probe --real-input`, run twice. The probe checks the foreground
window and the window under the point before each `SendInput`.

| Measure | First run (2 runs) | Here (2 runs) |
| --- | --- | --- |
| Deactivation | `ParentDeactivated`, gone in 56.5 and 31.4 ms | `ParentDeactivated`, gone in 34.7 and 33.2 ms |
| Real wheel notch down over the popup | +40 pt both runs | +40 pt both runs |
| Real wheel notch up over the popup | -40 pt | -40 pt both runs |
| Posted `WM_MOUSEWHEEL` -120 | -40 pt | -40 pt both runs |
| Real notch down over the owner | +100 pt, then 0 pt | +100 pt, then 0 pt |
| Placements | one run with a fault (middle not shown, bottom edge at y = 1384) | 7 of 7 correct in both runs |

So the opposite sign under real input, and the 100 against 40 points, repeat. The one-off
placement fault did not happen in two runs.

Also seen, not in the first run's file: in one of two runs, a placed popup was not gone 3 s after
one owner move (`ParentMoved` reported, window still there); in the other run it was gone in
30 ms. In both runs, Escape sent to the popup (real and posted) dismissed nothing. I did not check
whether the probe expects that.
