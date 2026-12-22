# Platform check on Linux: Rune requests 12 to 22

> **Status since Rune 8d5f8571 (2026-12-18).** This page was measured on a Rune that used winit.
> Rune 8d5f8571 has no winit; its windows come from `rune-window` and `rune-wayland`. The sentence
> "winit turns them into input method events" and the other mentions of winit below describe the
> old code. Whether `rune-window` turns the input method events the same way was not measured.

This page records how the Rune requests 12 to 22 behave on Linux, on X11 and on Wayland, before
any of them goes to Rune. It uses the method of issues 8 to 10: real input on a real compositor,
each issue's own tests and fixtures, and the quality gate.

## Conclusion

**Every request from 12 to 22 behaves on Linux, on X11 and on Wayland, as it does on macOS. No
request fails on Linux.** Three findings change what the requests should say:

- **Issue 21:** on GNOME Wayland the gap the request fixes does not show, because Rune follows the
  caret after every input method update. That same behaviour is a Rune bug: a focused text area
  cannot be scrolled away from its caret with the wheel on GNOME Wayland. It needs its own request.
- **Issue 22:** on Linux the option changes nothing, because Linux text already uses quarter-pixel
  pens. Ruwel's test of it cannot fail on Linux.
- **Issue 17:** the draft patch no longer applies with `git apply` to the Rune and patches it
  names (`patch -p1` takes it with fuzz), so it needs a rebase before it is filed.

X11 was measured twice. **Under Mutter** as the X11 window manager: the test window as an X11 client of
the Xwayland of the owner's live GNOME session on the Linux test computer's own display (portable display, 2560 × 1440 at
133 %), with the owner's approval, input to the test window only (see "X11 under Mutter in the live
session"). **Under xfwm4**: a rootful Xwayland inside a private headless Mutter, because a headless
GNOME Shell 50.1 with its own Xwayland stops answering. Both X11 runs give the same results for
every issue. The Linux quality gate passes, apart from one menu-width test that fails on Linux with
and without these requests. The parity run needs macOS and was not made.

| Issue | X11, Mutter (live session) | X11, xfwm4 | Wayland (Mutter) | Note |
| --- | --- | --- | --- | --- |
| 12 Text field press, `pressing` | pass | pass | pass | 8-step tooltip and 4 focus sequences match Jewel; fail without |
| 13 `ElementInfo` text size | pass (headless) | pass (headless) | pass (headless) | No display part |
| 14 Key preview | pass | pass | pass | Escape order matches Jewel; without it, Ruwel main's balloon never closes on Escape |
| 15 `on_mount` in the mounting commit | pass | pass | pass | Frame-exact check is headless; on screen too fine to see |
| 16 Inline elements | pass | pass | pass | 33.5 pt vs 33.0 pt line height as on macOS; boxes drawn on screen |
| 17 sRGB default | pass (headless) | pass (headless) | pass (headless) | Numbers as on macOS; patch needs a rebase; parity run not made (macOS only) |
| 18 ICC decode | pass (headless) | pass (headless) | pass (headless) | PNG exactly as ColorSync, JPEG within 1 level; cost measured in a debug build only; a release-build cost could not be measured on this machine |
| 19 Read-only input | pass | pass | pass | On screen the text does not change; without, it does |
| 20 macOS colour space | not run | pass | pass | Byte-identical snaps (62 fixtures) and pixel-identical windows under xfwm4 and Wayland |
| 21 Caret follow | pass | pass | pass | Gap shows on X11 only; Rune wheel bug found on Wayland, absent under X11 Mutter |
| 22 Skia pens | not run | pass | pass | No effect on Linux; its Ruwel test cannot fail there |
| 11 (optional) | not run | not run | not run | Time; see the section |

"Pass" means: the issue's Rune tests and Ruwel tests pass with the patch and the ones that test the
change fail without it, and the on-screen run shows the behaviour the request describes. A test run
with no display (all Rune and Ruwel unit tests) does not depend on the display server, so one run
counts for both columns; the on-screen runs were made on each display server separately.

## Where the measurements were made

| | Set-up |
| --- | --- |
| Machine | the Linux test computer: Ubuntu 26.04.1, kernel 7.0.0-43, Intel Core i5 (6 cores), 30 GiB, Intel UHD 630 with Mesa 26.0.8 (Vulkan). Rust 1.99.1 (the version `rust-toolchain.toml` pins). |
| Ruwel and Rune | Ruwel `87384a3` (main) with every patch `setup.sh` applies, on Rune `745f98ec`. Issues 17, 18 and 20: the draft patches apply only to Rune `ba5e7c80`, so those ran on Ruwel `5fd0e85`, the last commit on that Rune, with its own `setup.sh` patches. |
| Wayland | A private headless GNOME Shell 50.1 / Mutter 50.1: `gnome-shell --headless --wayland --no-x11 --virtual-monitor 1600x1000`, vanilla GNOME mode, scale 1, with its own `XDG_RUNTIME_DIR`, session bus, PipeWire and settings. The app is a Wayland client of it. |
| X11 | A rootful Xwayland 24.1 (`Xwayland :91 -geometry 1560x960`) that is itself a Wayland client of the same private Mutter, with xfwm4 4.20 (compositor off) as the X11 window manager inside it. The app is an X11 client of that Xwayland. This differs from the set-up of issues 8 to 10, where Mutter was the X11 window manager; see "X11 under headless Mutter does not work any more" below. The same scenarios were repeated with Mutter as the X11 window manager in the live session; see "X11 under Mutter in the live session". In the issue sections below, "X11" means this xfwm4 set-up unless the text says Mutter. |
| Input | Mutter's virtual pointer and keyboard (the RemoteDesktop D-Bus API, as `tools/wayland/gtouch.py` uses). On X11 the events go from Mutter through Xwayland to the app. |
| State and pictures | Mutter's window list, focus and pointer through `org.gnome.Shell.Eval`, made available by a test-only extension in the run's own data directory that sets unsafe mode. Screenshots through `org.gnome.Shell.Screenshot.ScreenshotArea`, cropped to the test window or to a part of its content. On X11, also Xlib (`XQueryPointer`, `XQueryTree`) on the private Xwayland. |
| Safety | Before every button and key event the harness checked that the overview and any modal dialog were closed, that the focused window and the topmost window under the pointer belonged to the test (the app, or on X11 the private Xwayland that holds only the app and xfwm4), and on X11 that the X window under the pointer was not the root. It skipped the event otherwise. No event was skipped in the runs below. The owner's own GNOME session on the same machine was never touched. |

Three details of the headless compositor had to be handled to get correct results. Each is a
property of the test set-up, not of Rune:

- **Mutter's redraw stall.** On the headless virtual monitor Mutter's frame clock can schedule
  its next update about 16 hours ahead ([FINDING-window-chrome.md](../FINDING-window-chrome.md),
  "The Wayland redraw stall is a Mutter bug"). The screen then did not change after a window
  moved. The harness queues a stage redraw every 16 ms inside the private shell, and starts the
  app with `MESA_VK_WSI_DEBUG=nowlts`, as that note proposes.
- **The hot corner.** The first absolute motion of a new virtual pointer arrived with x = 0, at
  the hot corner, and opened the overview. The overview then took the input. The run's settings
  turn hot corners off, the harness moves the pointer into the window three times first, and the
  safety check refuses input while the overview is open (it did refuse, before the fix).
- **The first key.** Mutter creates the virtual keyboard at its first key, and that key never
  reaches the client. The harness presses and releases Shift once first. Without it the first
  Escape of issue 14 was lost.

Ruwel's tooltips, Got It balloons and combo box lists draw inside the window in main (in-window
popups, `ruwel::popup`), so the on-screen runs see them in screenshots, not as extra windows.

### X11 under headless Mutter does not work any more

GNOME Shell 50.1 started headless with its own Xwayland (`gnome-shell --headless --wayland
--virtual-monitor 1600x1000`, without `--no-x11`) stopped answering within 2 to 4 seconds of its
start. Measured: `org.gnome.Mutter.DisplayConfig.GetCurrentState`, `org.gnome.Shell.Eval` and the
`OverviewActive` property all timed out (3 s each, 5 to 15 tries), while `org.freedesktop.DBus.Peer.Ping`
still answered, and `xprop -root` on its X display timed out after 20 s. The shell used 2 to 18 %
CPU and its main thread waited in `ppoll` inside `g_main_loop_run` (gdb backtrace). The same happened
with an empty `XDG_CONFIG_DIRS` (no `Xwayland-session.d` scripts) and with a session bus that can
start no services. It happened on a second Linux host too (same GNOME Shell 50.1). With `--no-x11` the same
shell answered at once every time. The cause was not found. So the X11 runs used the rootful
Xwayland set-up in the table above. It runs the same Rune X11 back end through the same Xwayland
and Mutter, but the window manager is xfwm4, not Mutter.

Proposed fix: find which call blocks Mutter's dispatch (a Mutter build with debug symbols, or
`G_MESSAGES_DEBUG=all` and `MUTTER_DEBUG=x11,wayland`), then go back to Mutter as the X11 window
manager for the window-chrome checks of issues 8 to 10.

### How "without the patch" was built

Ruwel calls each request's API, so a Rune without the patch does not build Ruwel. Each "without"
run therefore took the request's effect out and kept its API, with
`neutralise.py` (one edit per request, each checked to match exactly):

| Issue | What was taken out |
| --- | --- |
| 12 | `input_press_drags` sends nothing to `on_drag`; `input_focus_empty_on_release` does nothing (two separate builds) |
| 13 | `ElementInfo::text_size` is always `None` |
| 14 | `El::on_key_preview` handlers never run |
| 15 | `El::on_mount` runs at the start of the next frame instead of in the frame of the mounting commit |
| 16 | `El::inline` keeps no room and sets no child |
| 19 | `El::input_read_only` does nothing |
| 21 | the two places `rune-caret-follow.patch` sets `caret_follow` set nothing |
| 22 | `set_skia_pens(true)` leaves the option off |
| 17, 18 | the draft patch with its effect taken out (`Runtime` defaults to linear blending; `decode()` does not convert), keeping its tests |

The Ruwel suite ran once with all of these taken out together (`vall`), and each failure was
matched to its issue by what the test calls. One app binary per issue, with only that issue's
effect taken out, served the on-screen runs.

## X11 under Mutter in the live session

**Every on-screen result under Mutter matches the xfwm4 run, issue by issue, with and without the
patches.** 22 runs: the base build in 12 scenarios, and the builds with one request taken out
(issue 12 twice, 14, 15, 16, 19, 21) in 10. All 22 ended normally: 0 events skipped, no stop.

Set-up: the owner's GNOME Shell 50.1 session (Ubuntu mode) on the Linux test computer's own display, a portable 16"
at 2560 × 1440, scale 133 %. The test window was an X11 client of the session's Xwayland (display
`:0`, X root 3840 × 2160, so 2 X pixels per logical pixel), and Mutter was its window manager. Rune
drew the window at scale 2 there. Input: Mutter's virtual pointer and keyboard through the
RemoteDesktop D-Bus API. The harness (`tools/platform_check/linux/livex11.py`) checked before every
button and key event that the test window was the active window and that Xwayland reported the
pointer over it, at the point the harness had moved it to; it moved the pointer only to points inside
the test window, stopped if the pointer did not get there, and took screenshots of the test window
only (`XGetImage`). It read no window state through `org.gnome.Shell.Eval` and changed no setting.
The owner approved the runs; another agent ran them, with this harness.

Two things had to be handled first. Mutter divides absolute pointer coordinates by the monitor's
scale, although the stream reports its size in logical pixels: on a private headless Mutter at
133 %, stream point (1000, 500) landed at logical (750, 375). The harness sends logical × scale. And the app draws at scale 2 on that Xwayland, so the
harness multiplies the scenarios' point coordinates by the app's scale. The first live attempt, before this fix, stopped at its first move with no button or key sent.

Results, the same quantities as under xfwm4 (pixel counts are 4 times larger, at scale 2):

| Issue | With the patch | Without |
| --- | --- | --- |
| 12, 8 steps | Tooltip: no, yes, no, no, no, no, no, yes | no, yes, yes, yes, yes, yes, yes, yes |
| 12, focus | Click and drag inside: focus on release; drag out and drag in: never (focus border 2 292 px or 0) | focus on press in the first three; drag in: never |
| 14 | First Escape: balloon closed, list open; second: list closed | First: list closed, balloon open; second: balloon still open |
| 15 | Balloon shown at about 1.5 s, gone at about 2.05 s | the same |
| 16 | Boxes, icon and arrow in the lines; the wrap balloon ends at y 466 | boxes missing; ends at y 431 (17.5 pt shorter); 30 984 to 57 930 pixels differ |
| 19 | `Read-only` unchanged after End, Backspace and `x`; Ctrl+A selects it | `Read-onlx`; 176 pixels differ |
| 21, Return | The new line and its caret in view | The area does not move; the caret is below it (1 610 and 2 198 pixels differ) |
| 21, wheel on the focused area | Scrolls (4 114 pixels change) | not run |

Issue 15: under Mutter the screenshot at about 2.05 s showed the balloon already dismissed in both
builds, where under xfwm4 and Wayland it was still shown with the patch. As said in the issue 15
section, the dismissal falls within a few tens of milliseconds of that screenshot, so this is not a
difference between the builds.

Issue 21: the wheel scrolls a focused text area under X11 Mutter, as under xfwm4, so the wheel bug
found on Wayland is Wayland-only. Without the patch, the gap shows under X11 Mutter, as under xfwm4.

Not run under Mutter: issues 20 and 22, whose on-screen checks compare pixels with and without the
patch (identical under xfwm4 and Wayland); issues 13, 17 and 18, which have no display part.
The binaries were the ones from Ruwel `87384a3`. Logs and screenshots: `~/src/pc/os-live/` on
the Linux test computer; summary `~/src/pc/logs/live_analysis.txt`.

## Quality gate on Linux

**The Linux gate passes, apart from one Ruwel test that also fails without any of these requests
taken out and that measures a menu's width against Jewel's.** It is the gate of AGENTS.md without
`./run_parity.sh`, which needs macOS (the Jewel oracle and the on-screen goldens are captured
there). The same was done for issues 8 to 10 on Linux. It ran once, on Ruwel `87384a3` with every
`setup.sh` patch (that includes issues 12, 13, 14, 15, 16, 19, 21 and 22) on Rune `745f98ec`. All
of it runs without a display, so the one run is the gate for both X11 and Wayland.

| Step | Command (on the Linux test computer, `. ~/src/env.sh` first) | Result |
| --- | --- | --- |
| Clippy | `(cd rune-intui && cargo clippy --all-targets -- -D warnings)` | exit 0. Rune's own crates print 30 warning lines, none in rune-intui. Log `~/src/pc/logs/base.clippy.log` |
| Ruwel tests | `(cd rune-intui && cargo test --no-fail-fast)` | **815 passed, 1 failed, 5 ignored**, 866 s. Log `~/src/pc/logs/base.ruwel.log` |
| Rune tests | `(cd vendor/rune && cargo test -p rune --lib --no-fail-fast)` | 2 177 passed, 11 failed, 12 ignored, 738 s. Log `~/src/pc/logs/base.rune.ALL.log` |
| Completeness | `python3 tools/check_complete.py` | exit 0, "every fixture ships all its parts" |
| Plugin | `python3 tools/check_plugin.py` | exit 0, "plugin: consistent" |
| Parity | `./run_parity.sh` | not run: macOS only |

The failed Ruwel test is `fixtures::popup_menus::tests::the_menu_and_its_items_sit_where_jewels_do`:
the menu is 176 pt wide on Linux, where Jewel's is 167.5 pt (`popup_menus.rs:142`). It failed in
every Linux run, with and without the requests. It also fails on Ruwel `5fd0e85` on Linux. It is
not caused by issues 12 to 22.

The 11 failed Rune tests are not in the modules of issues 12 to 22:
`edit::tests::hidden_multiline_pristine_replace_and_delete`,
`edit::tests::pill_edge_cases_words_lines_bidi_and_direct_text_mutation`,
`edit::tests::the_caret_steps_over_a_pill_in_one_move`,
`input::keycaps::tests::repeated_chords_count_and_named_keys_use_glyphs`,
`render::layers::cache_tests::live_scale_zoom_sweep_buckets_during_motion_and_settles_crisp`,
`render::layers::rebind_tests::a_texture_switch_binds_no_parked_target_until_one_returns`,
`runtime::tests::layout_rows::send_flight_follows_the_measured_bubble_while_earlier_rows_land`,
`runtime::tests::picture_scale::a_changing_static_scale_keeps_the_glyph_atlas_bounded`,
`runtime::tests::picture_scale::text_inside_a_scale_draws_at_that_size`,
`runtime::tests::scroll_children::scroll_xy_with_direct_children_scrolls_both_axes_and_warns_on_trailing_growth_sibling`,
`text::macos::smoothing::tests::pipelines_never_share_masks`. Seven of them are in the list of Linux
failures that [POPUP_HOSTS.md](../POPUP_HOSTS.md) records with only the two base patches, on an
older Rune. A run of Rune `745f98ec` with no patch at all was not made, so the other four (the two
pill tests, `a_texture_switch_binds_no_parked_target_until_one_returns` and
`scroll_xy_with_direct_children_scrolls_both_axes_and_warns_on_trailing_growth_sibling`) are not
attributed.

## Issue 12. A text field's press for the app, and whether a press is held

**X11: pass. Wayland: pass.** Both requests behave on screen as on macOS, and the tests fail without
them.

The eight steps of `tooltip_text_field` (`field_press`), on screen. "Tooltip" means the dark
balloon is in the screenshot of the window's content (3080 dark pixels below the field when it is
shown, 0 when it is not). Steps 2, 4, 6 and 8 wait 620 ms.

| Run | Tooltip after steps 1 to 8 |
| --- | --- |
| Jewel (from the issue) | no, yes, no, no, no, no, no, yes |
| With the patch, X11 | no, yes, no, no, no, no, no, yes |
| With the patch, Wayland | no, yes, no, no, no, no, no, yes |
| Without `input_press_drags`, X11 | no, yes, yes, yes, yes, yes, yes, yes |
| Without `input_press_drags`, Wayland | no, yes, yes, yes, yes, yes, yes, yes |

The four focus sequences, on screen. "Focused" means the field's 2 px focus border (#3574F0) is
in the screenshot of the field (564 pixels when focused, 0 when not), read while the button is
held and after the release:

| Sequence | Jewel | With, X11 and Wayland (held / released) | Without `input_focus_empty_on_release`, X11 and Wayland |
| --- | --- | --- | --- |
| Click in the empty field | focus on release | no / yes | yes / yes (focus on press) |
| Drag inside the field | focus on release | no / yes | yes / yes |
| Drag from the field to outside | never | no / no | yes / yes (keeps the focus) |
| Drag from outside into the field | never | no / no | no / no |

X11 and Wayland gave the same pixel counts in every step.

Tests without a display (one run for both columns):

| Test | With | Without |
| --- | --- | --- |
| Rune `runtime::input_click::tests` (17 tests, 2 of them this issue's) | 17 pass | without `input_press_drags`: 16 pass, `input_press_drags_sends_a_press_down_and_up_to_on_drag_and_editing_goes_on` fails; without `input_focus_empty_on_release`: 16 pass, `input_focus_empty_on_release_focuses_an_empty_field_when_a_press_comes_up_inside_it` fails |
| Ruwel `a_press_in_the_text_field_hides_its_tooltip_as_jewels_does` | pass | fails |
| Ruwel `the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does` | pass | fails |

`PointerEvent::pressing` was not taken out on its own. Its Ruwel test (a field removed while its
press is held does not stop the next tooltip) passes with the patch.

## Issue 13. Laid-out text size, truncation and clip axes on ElementInfo

**X11: pass. Wayland: pass.** `ElementInfo` is filled from the layout, with no window and no
display, so this request has no X11 or Wayland part. The overflow cases were run headless on
Linux, and that one run counts for both columns. No on-screen run was made, because nothing on
screen depends on these fields.

- Ruwel `text_overflow_catches_222pt_body_label_across_narrow_boxes_rows_and_short_heights` passes
  with the patch. It measures the label through `Runtime::elements()` at 2x and checks that its
  width is 219 to 225 pt and its height 15 to 16 pt, and that the linter reports, in boxes of 189,
  160, 150 and 60 pt, an excess within 0.5 pt of the label's width minus the box. The test does
  not print the numbers, so the exact Linux values (macOS: 33, 62, 72 and 162 pt) were not
  recorded; they agree with them to within 0.5 pt.
- Without `text_size`, that test fails at once ("Runtime::elements() populates text_size"), and
  so do `unnecessary_ellipsis_catches_truncated_label_with_unused_space_and_exempts_full_rows_and_clamps`
  (a properly shrinking row reported as 32 pt over), `layout_lint_review::a_two_line_clamp_passes`
  (a two-line clamp reported as 48.25 pt over), `every_showcase_page_passes_layout_lint` and
  `fixtures_pass_layout_lint`.
- Rune `el::element_info::tests::reports_laid_out_text_truncation_clips_and_scroll_axes`: passes
  with the patch, fails without.

## Issue 14. Key preview on ancestors

**X11: pass. Wayland: pass.**

`got_it_behaviour`, scenario `combo`, on screen: a click on Combo tip shows the Got It balloon, a
click on the combo box opens its list, then Escape twice. "Balloon" is the dark balloon in the
screenshot (9 150 dark pixels), "list" is the list's white background (469 white pixels in a
fixed part of it).

| Run | After the first Escape | After the second Escape |
| --- | --- | --- |
| Jewel (from the issue) | balloon closed, list open | list closed |
| With the patch, X11 and Wayland | balloon closed, list open | list closed |
| Without previews, X11 and Wayland | list closed, balloon open | balloon still open |

Without previews, the second Escape does not close the balloon either. The issue's "Rune today"
row says it does. Ruwel main's Got It tooltip listens for Escape only in `on_key_preview`, so with
previews taken out nothing closes it. This is a difference in what "without" means (Ruwel no longer
has the old fallback), not a platform difference.

Tests without a display:

| Test | With | Without |
| --- | --- | --- |
| Rune `key_preview_tests` (4) | 4 pass | 3 fail; `a_key_layer_comes_before_the_previews_behind_it` passes, as it checks that no preview runs |
| Rune `key_layer` tests (17) | 17 pass | 17 pass |
| Ruwel `escape_reaches_the_anchor_before_its_combo_box` | pass | fails |
| Ruwel `escape_and_on_show_are_jewels` | pass | fails (Escape never reaches the balloon) |

## Issue 15. A mount handler that runs in the commit that mounts the element

**X11: pass. Wayland: pass.** The request is about which frame a handler runs in. That is
measured by the fixture's clock-driven test, which needs no display and counts for both columns.
On screen, the fixture behaves as in Jewel on both display servers, but a one-frame difference is
too small for screenshots to show.

Tests without a display:

| Test | With | Without (`on_mount` one frame later) |
| --- | --- | --- |
| Rune `mount_tests` (3) | 3 pass | 2 fail: `a_mount_is_heard_in_the_frame_that_mounts_it`, `a_mount_is_heard_once_until_the_element_mounts_again`; `a_mount_that_mounts_another_is_heard_in_the_same_frame` passes |
| Ruwel `got_it_timeout::the_timeout_dismisses_as_jewels_does` (log at the click step) | pass: `["shown"]` at the click step | fails |
| Ruwel `interaction::a_control_that_mounts_again_forgets_its_focus_hover_and_press` | pass | fails: the control comes back still focused, hovered and pressed |

The second Ruwel test is new since the issue was written (Ruwel #568 uses `on_mount` to drop a
remounted control's state).

`got_it_timeout` on screen (the pointer moved off the button after the click, so that it does not
rest on the balloon). Times are when each screenshot finished, after the button's release:

| Run | ~40 ms | ~1.54 s | ~2.05 s | ~2.66 s | ~4.17 s |
| --- | --- | --- | --- | --- | --- |
| With the patch, X11 and Wayland | not drawn yet | shown | shown | dismissed | dismissed |
| Without, X11 and Wayland | not drawn yet | shown | dismissed | dismissed | dismissed |

Both builds show the balloon and dismiss it about 2 s after the click, on both display servers. The
dismissal falls within a few tens of milliseconds of the third screenshot, so the different result
there is not a reliable measure of one frame. The first screenshot, about 40 ms after the release,
is too early in both builds: a click on screen takes a few frames to reach the screen.

Note: the first on-screen run left the pointer on the button, under the balloon. Then the balloon
was still shown at 2.6 s, with the patch, on both display servers. Whether Jewel also holds the
timeout while the pointer is over the balloon was not checked.

## Issue 16. Elements set in a text's lines

**X11: pass. Wayland: pass.**

The line height, headless at 2x on Linux, from the tree at each snap of `got_it_inline/shown`:

| Body | With the patch | Without `El::inline` |
| --- | --- | --- |
| Two lines with inline code (`gii_wrap_body`) | 33.5 pt tall | 16.0 pt (one line: the code boxes are gone) |
| The same two lines in plain text (`gii_plain_body`) | 33.0 pt | 33.0 pt |
| One line with code, an icon and a link (`gii_mixed_body`) | 272.5 pt wide | 144.0 pt wide |

So Linux gives the oracle's 33.0 pt and 33.5 pt, as macOS does.

On screen, scale 1, the three balloons look as on macOS with the patch: the code boxes, the run
icon and the link arrow sit in the lines, and the second wrap line holds `settings.gradle.kts`.
The X11 and Wayland screenshots are identical, pixel for pixel. Without `El::inline`, the boxes
and the icon are missing and the wrap balloon is one line: 8 771 pixels differ in the mixed
balloon and 15 927 in the two others, and the wrap balloon's bottom moves from y 233 to y 215
(65.5 pt to 48 pt tall).

Tests without a display:

| Test | With | Without |
| --- | --- | --- |
| Rune `inline_slot_tests` (7) | 7 pass | 7 fail |
| Ruwel `texts_set_in_a_texts_lines_neither_overlap_it_nor_make_its_space_trailing` | pass | fails (trailing space where the box was) |
| Ruwel `got_it::tests::inline_content_draws_in_boxes_and_names_the_body_with_its_text` | pass | passes |

The second Ruwel test checks the body's accessible name, which does not depend on the boxes, so
it does not catch the patch's absence. The pixels of `got_it_inline` are checked by the parity run,
which runs on macOS only.

## Issue 22. Glyph pens on Skia's quarter pixels

**X11: pass. Wayland: pass. On Linux the option changes nothing: Rune's Linux text path already
puts pens on quarter pixels.**

`glyph_offsets` on screen at scale 1, with `skia_pens(true)` (as Ruwel sets it) and with the option
taken out: the screenshots are identical, pixel for pixel, on X11 and on Wayland, and X11 and
Wayland are identical to each other. Headless `--snap` of the same scene at 1x and at 2x: 0 pixels
differ with and without. The ink centres of the eight r's of "rrrrrrrr" at 1x are 10.01, 15.01,
20.25, 25.25, 30.46, 35.44, 40.44 and 45.71 px, steps of 5.0 and 5.25 px for an advance of 5.09 px:
quarter-pixel pens.

Why, read in source: `quarter_pens()` in `text/windfoil.rs` is
`self.direct_write() || self.smoothing.look().is_some() || self.skia_pens`. Off macOS the default
font smoothing is `WindfoilChromium` (`FontSmoothing::default()` in `text/coretext_match.rs`),
whose `look()` is set, so pens are already on quarter pixels without the option. The macOS
difference the issue measured comes from CoreText's half-pixel steps, which Linux does not use.

Tests:

| Test | With | Without |
| --- | --- | --- |
| Ruwel `glyph_pens_sit_on_skias_quarter_pixels` | pass | **passes**: on Linux it cannot fail, so it does not prove the option on Linux |
| Rune's whole library with `skia_pens` on by default in every text system (the issue's open question) | 2 177 passed, 11 failed, 12 ignored: exactly the base run's 11 Linux failures | (base: the same counts) |

Proposed fix: none for the patch. The Ruwel test's comment should say that it tests macOS's
CoreText path; on Linux it passes either way (and, read in source, on Windows too, where the
default is the same `WindfoilChromium`).

## Issue 17. Blend in sRGB on every path by default

**X11: pass. Wayland: pass.** The request changes the headless and the app-made renderers; an
`App` window already blends in sRGB (`app.rs`, read in source), so nothing on screen changes, and
the test is display-independent. One Linux run counts for both columns. The parity run with the
patch needs macOS and was not made here.

`rune-srgb-default.patch` applies to Rune `ba5e7c80` with Ruwel `5fd0e85`'s patches only with
`patch -p1`, which takes `crates/rune/src/hot.rs` with fuzz 1 and several files at an offset;
`git apply` refuses it. So the draft was made on a slightly different patch set and needs a
rebase before it is filed.

| Check | With the patch | Without (the `Runtime` default put back to linear) |
| --- | --- | --- |
| Rune `--test srgb_default` | 1 of 1 passes | fails |
| Rune library | 1 816 passed, 9 failed, 9 ignored | without any draft: 1 816 passed, the same 9 failed, 9 ignored (the patch's new test is an integration test, so the library count does not change) |
| Ruwel `cargo test`, with the five `OFFSCREEN_FORMAT_LINEAR` changes the issue names (`inspector.rs`, `memo.rs`, `showcase.rs` twice, `fixtures/buttons.rs`) | 787 passed, 1 failed (`popup_menus`, the Linux failure above), 4 ignored | 785 passed, 3 failed (`popup_menus` and two `icons_render` tests), 4 ignored |

The 9 Rune failures with the patch are exactly the nine Linux failures that POPUP_HOSTS.md lists
for Rune `ba5e7c80` with only the two base patches, and none is in a file the patch changes. The two
`icons_render` tests that fail without the patch and pass with it
(`a_theme_switch_patches_a_cached_icon_again`, `the_showcase_stroke_is_thinner_than_a_one_unit_stroke`)
also failed on Ruwel main in the run with every request taken out and passed in main's base run,
so they look unstable on this machine; they are not counted for or against the patch.

The failure message of `srgb_default` without the patch shows the numbers on Linux (light: black
at 19 % over #F7F8FA; dark: white at 10 % over #2B2D30):

| Path | Light | Dark |
| --- | --- | --- |
| sRGB by hand | 200, 201, 203 | 64, 66, 69 |
| sRGB opt-in | 200, 201, 203 | 64, 66, 69 |
| Linear opt-in | 225, 226, 228 | 98, 99, 100 |
| Linear default with the patch's `OFFSCREEN_FORMAT` | 192, 194, 198 | 31, 32, 33 |

They match macOS. The last row is the issue's "breaking change" case (192, 194, 198), seen here
because only the `Runtime` default was put back. With the patch the default passes the test, so it
equals the sRGB rows within the test's tolerance; the exact value is not printed when the test
passes.

**The video-path difference is rounding, at most 2 levels.** The patch pins some tests to linear
blending. With those pins taken out of `render/layer_filter_tests.rs`, `runtime/layer_tests.rs`,
`native_surface/tests.rs` and `native_surface/place_tests.rs` (the rest of the patch kept), the
tests in them ran in sRGB on Linux:

| Test | In sRGB on Linux |
| --- | --- |
| `render::layers::filter_tests::filtered_video_and_image_page_match_primitive_source` | fails: the video page and the primitive page differ in 156 of 12 288 bytes (52 pixels), each by exactly 1 level |
| `native_surface::gpu_tests::video_gpu_colour_sharpness_geometry_and_lifetime` | fails: NV12, BT.601 matrix, BT.709 transfer, codes 145, 54, 34: the GPU gives 0, 255, 1 where the reference gives 1, 255, 3, and the test allows 1 level |
| `render::layers::tests::isolated_layers_preserve_image_video_spring_and_list_order` | passes |
| the other 13 tests in those files | pass |

So in sRGB the native video draw and the primitive draw agree to within 1 level under the same
filter, and the video colour conversion to within 2 levels. Both are the size of an encode and
decode rounding, not a different colour path. Proposed fix: in the patch, keep these two tests in
sRGB with a tolerance of 1 level for the page comparison and 2 for the video colour, instead of
pinning them to linear, so that the sRGB video path stays tested. Not checked: whether macOS gives
the same two tests and the same sizes.

## Issue 18. Read an image's ICC profile and convert it to sRGB

**X11: pass. Wayland: pass.** Decoding is display-independent: one Linux run counts for both
columns. On Linux the patch gives the same values as on macOS, and the same as ColorSync.

`rune-icc-decode.patch` applies cleanly to Rune `ba5e7c80`.

Test files: an 8 × 8 PNG with eight colours, tagged on macOS with `sips --embedProfile` as Display
P3 and as Adobe RGB (1998), each also saved as JPEG (quality 100). Reference: ColorSync's
conversion of the same files to sRGB (`sips -m "sRGB Profile.icc"`); for the JPEGs, of the image
ImageIO decoded. The files were copied to Linux and decoded there by Rune's `decode()`. The table
shows the colours that change; red (255, 0, 0), blue (0, 0, 255) and grey keep their values.

| File, source pixel | Rune without the patch | Rune with the patch, Linux | ColorSync |
| --- | --- | --- | --- |
| P3 PNG, 200, 120, 60 | 200, 120, 60 | 213, 115, 42 | 213, 115, 42 |
| P3 PNG, 0, 200, 0 | 0, 200, 0 | 0, 204, 0 | 0, 204, 0 |
| P3 PNG, 30, 200, 220 | 30, 200, 220 | 0, 204, 223 | 0, 204, 223 |
| P3 PNG, 250, 240, 20 | 250, 240, 20 | 252, 240, 0 | 252, 240, 0 |
| P3 JPEG, 200, 120, 60 | 200, 120, 61 | 213, 115, 44 | 213, 115, 44 |
| P3 JPEG, 0, 200, 0 | 0, 200, 0 | 0, 204, 0 | 0, 203, 0 |
| Adobe RGB PNG, 200, 120, 60 | 200, 120, 60 | 224, 121, 53 | 224, 121, 53 |
| Adobe RGB PNG, 128, 128, 128 | 128, 128, 128 | 129, 129, 129 | 129, 129, 129 |
| Adobe RGB PNG, 10, 10, 10 | 10, 10, 10 | 2, 2, 2 | 2, 2, 2 |
| Adobe RGB JPEG, 0, 200, 0 | 0, 200, 0 | 0, 201, 0 | 0, 200, 0 |
| Adobe RGB JPEG, 30, 200, 220 | 29, 200, 220 | 0, 201, 222 | 0, 200, 222 |

Every PNG value matches ColorSync exactly (2 profiles × 8 colours). Every JPEG value is within 1
level, as on macOS; the JPEG decoders differ by 1 level before any conversion (ImageIO gave
199 where Rune's decoder gave 200).

Tests: the patch's 4 unit tests pass on Linux. Without the conversion (the call taken out, the
tests kept), 2 fail: `a_display_p3_png_decodes_to_srgb` and `alpha_survives_the_conversion`; the
other two check that untagged, sRGB and broken profiles keep their bytes, so they pass either way.

Cost on Linux, `decode()` of a 1000 × 1000 PNG, median of 7, on an Intel Core i5
(2.2 GHz), with other builds running at the same time:

| Build | Untagged | sRGB-tagged | Display P3 |
| --- | --- | --- | --- |
| Debug, Rune's own dev profile | 375.8 ms | 379.4 ms | 584.5 ms |
| Release | not measured (below) | | |

**The release-build cost was not measured.** Rune's library tests do not compile with
`--release` (test helpers such as `Runtime::live_only_warnings` exist only with debug assertions).
A debug build at `opt-level = 3` (`CARGO_PROFILE_DEV_OPT_LEVEL=3`) was tried instead; its compile of
Rune's test crate grew to about 30 GB of memory on this 30 GB machine after 29 minutes and was
stopped. Proposed fix: measure it with a small example binary (`cargo run --release --example`)
that calls `decode()`, which does not build the test crate.

In the debug build the conversion adds about 209 ms to the decode, against 53.8 ms measured on
macOS in the same kind of build. The sRGB probe keeps a tagged sRGB file within 4 ms of an
untagged one.

## Issue 19. A read-only text input that keeps focus and selection

**X11: pass. Wayland: pass.** The patch is in `setup.sh`, so the Linux gate below is this issue's
gate result: it passes, apart from one failure that has nothing to do with this patch (see
"Quality gate on Linux").

`text_fields`, the `read_only` scenario on screen: a click in the read-only field, End,
Backspace, a typed `x`, then Ctrl+A.

| Run | Field text after the keys | After Ctrl+A |
| --- | --- | --- |
| With the patch, X11 and Wayland | `Read-only` (unchanged) | all of it selected, the field focused |
| Without `input_read_only`, X11 and Wayland | `Read-onlx` (Backspace and the `x` went in) | all of it selected |

With and without differ in 56 pixels, all in the field's last two letters. X11 and Wayland are
identical, pixel for pixel.

Tests without a display:

| Test | With | Without |
| --- | --- | --- |
| Rune `read_only_input_tests` (7) | 7 pass | 3 fail: `nothing_changes_a_read_only_fields_text`, `assistive_technology_reads_a_read_only_field_and_can_select_but_not_set`, `formatting_changes_nothing_in_a_read_only_rich_field`. The 4 others check what a read-only field shares with an editable one, so they pass either way. |
| Ruwel `a_read_only_field_takes_the_focus_but_not_text` | pass | fails (the text becomes `twox`) |

## Issue 20. Colour-manage macOS windows as sRGB

**X11: pass. Wayland: pass.** On Linux the patch changes nothing in the output.

`rune-macos-colorspace.patch` applies cleanly to Rune `ba5e7c80` and Ruwel builds with it on
Linux. Its own test (`window/colorspace_tests.rs`) is compiled only on macOS
(`#[cfg(all(test, target_os = "macos"))]`), so Linux has no test of it to run. (The one Rune test
build tried was killed by the out-of-memory killer while two other builds ran; it was not repeated,
since it holds no test for Linux.)

- Headless: the `normal` scene of all 62 fixtures, snapped at 2x with and without the patch:
  62 of 62 PNG files are byte-identical.
- On screen: `buttons`, `text_fields`, `checkboxes` and `banners`, screenshot of the whole window,
  with and without the patch: 0 pixels differ in each, on X11 and on Wayland. (The PNG files differ
  only in their metadata.)

## Issue 21. Keep the caret in view after a handled key and on focus

**X11: pass. Wayland: pass, but on GNOME Wayland the gap does not show without the patch, and the
measurement found a Rune bug next to it.**

`text_areas`, the long area on screen: a click in it, Down six times, End, then Return twice
(Ruwel's text area types the line break in its own key handler). Screenshots of the area:

| Run | After the first Return | After the second Return |
| --- | --- | --- |
| With the patch, X11 and Wayland | the new empty line and its caret in view | the next new line in view |
| Without, X11 | the area does not move: "Line 6" to "Line 8" stay in view, the caret is below them | the same |
| Without, Wayland | the new line in view, as with the patch | the same as with the patch |

With the patch, X11 and Wayland are identical, pixel for pixel. On X11, with and without differ
in 501 and 681 pixels. On Wayland they do not differ at all.

**Why Wayland hides the gap.** On GNOME Wayland, Rune turns on the input method protocol
(`zwp_text_input_v3`) for a focused field, and Mutter answers each of Rune's per-frame cursor
updates with a `done` event (158 in this run; the keys still came as 37 `wl_keyboard.key`
events, from `WAYLAND_DEBUG=client`). winit turns them into input method events, and Rune runs
each through `with_focused_state`, which sets `caret_follow` whatever the edit did
(`runtime/input/keys.rs:248`). So the frame after the key handler's line break follows the caret
anyway. Read in source and measured; the exact winit event per `done` was not logged. On X11 there
is no input method, so the gap shows, as the issue describes on macOS. The patch is still needed:
without an input method (X11, other compositors, or an app that turns it off) the caret is left
behind.

**A Rune bug found here (present with and without the patch):** on GNOME Wayland, a focused text
area cannot be scrolled with the wheel away from its caret. Measured on screen with `text_areas`,
three wheel notches over the long area:

| Run | Pixels changed by the wheel |
| --- | --- |
| Area focused, Wayland | 0 (it stays where the caret is) |
| Area focused, X11 | 1 268 (it scrolls) |
| Area not focused, Wayland and X11 | 1 261 (it scrolls) |

The cause is the same as above: every input method `done` makes Rune follow the caret again.
Compose lets a focused field scroll away from its cursor. Proposed fix in Rune: set `caret_follow`
in `with_focused_state` only when the edit changed the text, the caret or the selection, not for
an input method update that changes nothing. This is a separate request, not part of issue 21.

The second case of the issue (Tab into a scrolled field shows its caret) was not run on screen:
Ruwel's text area types Tab itself, so focus cannot be moved into the long area with Tab from the
text areas before it. It is covered by the Rune test below.

Tests without a display:

| Test | With | Without |
| --- | --- | --- |
| Rune `caret_follow_tests` (3) | 3 pass | 2 fail: `a_line_break_the_key_handler_types_keeps_the_caret_in_view`, `a_field_that_gains_the_focus_shows_its_caret`; `a_line_break_rune_types_keeps_the_caret_in_view` passes (Rune's own path) |
| Ruwel `a_long_text_area_scrolls_and_follows_the_caret` | pass | fails |

## Optional: issue 11 on Linux

Not run. The time went to issues 12 to 22, and the shared checkout's `vendor/rune` was being
rebuilt for them, so the popup probes (`popup_host_probe`, `popup_touch_probe`) could not be built
from a stable tree at the same time. KWin and Hyprland were not touched. The harness above
(`pcshell.py`) now gives what the GNOME Shell part needs: input, window state and window-only
screenshots on a private headless Mutter, so a later run can drive `popup_host_probe` with it.

## Differences found

| # | What | Where | Cause | Proposed fix |
| --- | --- | --- | --- | --- |
| 1 | Without issue 21's patch, the caret is followed anyway after a key handler's line break | Wayland (GNOME) only | Input method `done` events run through `with_focused_state`, which always sets `caret_follow` | None for issue 21; its gap shows on X11 and without an input method |
| 2 | A focused text area cannot be wheel-scrolled away from its caret | Wayland (GNOME) only, with and without the patches | The same: each input method `done` makes Rune follow the caret again | New Rune request: follow the caret only when an edit changed the text, the caret or the selection |
| 3 | Issue 22's option and its Ruwel test change nothing | Linux (both) | Linux text already uses quarter-pixel pens (`WindfoilChromium`) | Say in the test that it covers macOS's CoreText path |
| 4 | `popup_menus` menu 176 pt wide, Jewel 167.5 pt | Linux (both), every build | Not investigated; not caused by issues 12 to 22 | A separate Ruwel issue for the Linux menu width |
| 5 | A window smaller than 420 × 400 opens at its own size on Wayland, at 420 × 400 on X11 | Fixture windows | Rune's default minimum size is 420 × 400 (`window/spec.rs`); xfwm4 applies the X11 size hints, Mutter on Wayland does not enlarge the window | Not part of these issues. The on-screen results do not depend on it: the content is laid out from the top-left corner, and the X11 and Wayland screenshots of it are identical |
| 6 | GNOME Shell 50.1 headless with its own Xwayland stops answering | the Linux test computer and a second Linux host | Not found | See "X11 under headless Mutter does not work any more"; the X11 runs under Mutter were made in the live session instead |
| 7 | Mutter divides `NotifyPointerMotionAbsolute` coordinates by the monitor scale, while the stream reports a logical size | Mutter 50.1, fractional scale | Read from behaviour, not from source | Test harnesses send logical × scale |

## Logs

The harness is in `tools/platform_check/linux/` on the branch `platform-check/linux-12-22`: `pcshell.py`
(the private GNOME Shell, input, safety checks and screenshots), `pcrun.sh` (isolation),
`onscreen.sh` (one scenario on both display servers), `steps/` (the scenarios), `neutralise.py`
and `edit_old.py` (the "without" builds), `analyse.py`, `glyphs.py` and `pxdiff.py` (reading the
screenshots), and the issue 17, 18 and 20 helpers. The scripts expect to live in `~/src/pc` on the
Linux host, with the checkout in `~/src/ruwel-pc`.

The logs, screenshots and app binaries are on the Linux test computer under `~/src/pc/`: `logs/` (main),
`logs/old/` (issues 17, 18, 20) and `os/<build>/<x11|wayland>/<scenario>/` (each on-screen run's
`run.log`, app log and screenshots).
