# Real popups: the shared API and the platform hosts

> This document has working notes from when the hosts were built, with measurements of old versions. They stay
> as a record. [popups.md](popups.md) describes the popups of today.

This document is for the people who build a platform host for Ruwel's popups. It says what the
app asks for, what Rune reports back, where a popup goes, which Rune files each patch owns, and
what each host must do and measure.

Status of this prototype on `main` (#387). The steps below were built and measured on a branch
of their own, on Rune `ba5e7c80` with Ruwel's two first patches. #387 moved the popup patches on
top of all of Ruwel's other Rune patches, at the same Rune revision. The column "Re-checked on
`main`" says what was run again after that move. Since #389, every Ruwel component's popup is a
native popup (docs/popups.md).

Since the move to Rune 8d5f8571 (2026-12-18): Rune replaced winit with its own window crates
(`rune-window`, `rune-x11`, `rune-wayland`, `rune-win32`) and split `crates/rune` into many crates, so the
file paths in this document are the new ones, but the measurements below are not repeated. They were
made on older Rune revisions (the first one at `ba5e7c80`), with winit windows. The popup patches were
ported to the new crates. What changed for the hosts is in section 5 and in [RUNE_PATCHES.md](RUNE_PATCHES.md). Every on-screen result below is a result of the
old code until it is measured again.

| Part | State | How it was checked | Re-checked on `main` (#387) |
| --- | --- | --- | --- |
| Shared API, placement, reports, input routing, dismissal plumbing | Built | Unit tests in `vendor/rune`. `cargo test -p rune --lib popup` (since Rune e216ae82, `--test popups`): 81 pass on Windows, 75 on Linux | Yes, on macOS: 76 pass, 0 fail. With the Wayland close order (`restack`, section 5), 82 pass |
| Shared: drawing a popup at its display's scale, renderer reuse | Built | Unit tests that compare pixels (section 4) | Yes, on macOS: in the 76 above |
| Shared: popup text with the default font smoothing (Windfoil) on Windows and Linux | Built | Measured on screen on Windows, X11 and sway: the popup's label draws at 1x, 1.5x and 2x (section 4) | No |
| macOS host: panels, placement, input, dismissal | Built | Measured on screen with events posted to the probe only (section 7) | Yes: `--input` (all 12 rows as in section 7) and `--placement --rounds 5` (0 frames at a wrong place) |
| macOS host: per-display scale | Built | Unit tests only. This Mac has one display, so a move between displays was not measured | Unit tests only |
| macOS host: presses in other apps | Built (a global monitor) | Not measured: the probe sends no input to other apps | No |
| X11 host | Built | Measured on Xvfb with openbox, 1x and 2x (section 8) | No: not built on Linux |
| Wayland host (the parent window's own `xdg_surface` accessor) | Built | Measured on headless sway at 1, 1.5 and 2, and across two outputs; placement and open latency on headless GNOME Shell 50 (section 8) | No: not built on Linux |
| Wayland host: touch on popups (#436) | Built | Unit tests in shared code, and measured on headless GNOME Shell 50.1 with Mutter's virtual touchscreen (section 8): a tap picks an item, a cancelled touch picks nothing | Yes: built and run on Linux |
| Windows host | Built | Measured on screen on Windows 11, on the physical console, with a 2x and a 1x display (section 10) | No: not built on Windows |

## 1. The API

The app describes a popup relative to its parent window. It never sees or sets a screen
position. The code is `rune::runtime::popup_api` (`crates/rune-runtime/src/runtime/popup_api.rs`).

### What the app gives

The app calls `place` from its view, every time the view builds the popup, and lays the popup
root out at the rect it gets back:

```rust
pub fn place<S: 'static>(cx: &Cx<S>, name: &str, request: &PopupRequest, on_event: Option<OnPopup<S>>)
    -> Option<Placement>;

pub type OnPopup<S> = fn(&mut S, &str, PopupEvent, &mut Tx);

pub struct PopupRequest {
    pub anchor: Anchor,             // Anchor::Key(String) or Anchor::Rect([x, y, w, h]) in window points
    pub position: PopupPosition,
    pub size: [f32; 2],             // points: fixed, or measured with Cx::layout_size
    pub min_size: [f32; 2],         // the smallest size a resize may leave
    pub input: PopupInput,          // PopupInput::None or PopupInput::Grab(InputToken)
}

pub struct PopupPosition {
    pub anchor_edge: Edge,          // one of 9 points of the anchor rect
    pub gravity: Edge,              // which way the popup grows from that point
    pub offset: [f32; 2],           // points; a flip keeps it (section 2, rule 5)
    pub gap: [f32; 2],              // points the anchor rect grows by on both sides of each axis
    pub adjust: Adjust,             // FLIP_X | FLIP_Y | SLIDE_X | SLIDE_Y | RESIZE_X | RESIZE_Y
    pub reactive: bool,             // place again when the parent moves or resizes (Wayland's `reactive`)
}
// Ready-made positions: PopupPosition::below(gap) for combo boxes and menus,
// PopupPosition::beside(gap) for submenus. Both put the gap in `gap`, with an offset of 0,
// so the gap holds when the popup flips (section 2).

pub fn input_token() -> Option<InputToken>;   // Some only inside a press, key-press or touch handler
```

`reactive` works like this:

- A reactive popup is placed again when the screen around its parent changes: the parent moved
  or resized, or a display came or went. The view runs again, and `place` places the popup
  against the new screen. Where the system does not move popups with their parent (Windows,
  X11), a reactive popup stays open when the parent moves or resizes.
- A popup that is not reactive stays where it was placed. On macOS and Wayland the system moves
  it with its parent. On Windows and X11 it is dismissed (`ParentMoved`, `ParentResized`).
- Both kinds follow their anchor when the app moves it. With `Anchor::Key`, `place` reads the
  anchor's rect with `Cx::layout`, so the view runs again when the anchor moves.

An app uses it like this:

```rust
let request = PopupRequest::new(Anchor::Key("combo".into()), PopupPosition::below(2.0), [w, h]);
if let Some(p) = popup_api::place(cx, "combo-list", &request, Some(on_popup)) {
    root = root.child(list().absolute(p.rect[0], p.rect[1]).size(p.rect[2], p.rect[3])
        .native_popup("combo-list"));
}
```

`place` returns `None` while an `Anchor::Key` element is not laid out yet. The popup root must be a
trailing child of the window's root element (a limit of `rune-popup-surface.patch`).

### What Rune reports back

Rune runs the app's `on_event` like a handler, with the app's state:

```rust
pub enum PopupEvent {
    Placed(Placement),           // where the popup is now
    Dismissed(DismissReason),    // once per opening; the app must drop the popup from its state
    InWindow,                    // no native host shows it: the window draws it, clipped
}

pub struct Placement {
    pub rect: [f32; 4],          // parent-window points; may lie outside the window
    pub flipped_x: bool,
    pub flipped_y: bool,
    pub constrained: bool,       // still past the work area after every allowed adjustment
    pub scale: f32,              // the scale of the display the popup is on
}

pub enum DismissReason {
    OutsideClick, Escape, ParentDeactivated, ParentMoved, ParentResized, ParentClosed,
    GrabFailed, System,
}
```

`Placed` comes after the frame that placed the popup, and again each time its rect changes.
`InWindow` comes once, when a popup first shows on a window without a native host.

### Who places the popup

| Platform | Who decides | What `place` returns |
| --- | --- | --- |
| macOS, Windows, X11 | Rune, with `place_in_window` (section 2), in the work area of the display that holds the anchor | The final rect |
| Wayland | The compositor | First a guess, against the window only. When the host reports where the compositor put the popup, the view runs again in the same frame and `place` returns that rect, as long as the request stays the same. `Placed` brings the same rect |
| No native host | Rune, with the window as the only work area | The final rect, inside the window |

### Input and grabs

`El::native_popup` no longer makes the popup inert. The popup is part of the window's hit test,
like any element. Its handlers (press, release, hover, wheel, drag) run in two cases:

- On a native host, the host turns each pointer event on the popup's surface into a
  `HostPointer` and calls `Runtime::popup_input(name, at, event)`. `at` is in the popup's own
  points, from its surface's top-left. Rune adds the popup's laid-out origin, which gives a point
  in window points, and handles the event there. That point may be outside the window.
- In the in-window fallback, the window's own pointer events reach the popup.

Keys come through the parent window. A popup with `PopupInput::Grab` is a menu: the app
moves keyboard focus into it when it opens. Where the system gives the keyboard to a grabbing
popup's surface (allowed by `xdg_popup.grab`), the host sends its keys as `HostEvent::Key` and
the window keeps its focus (section 3). The two modes differ in one way: the press outside
that dismisses a grabbing popup does not reach the window, and the press outside a
non-grabbing popup does.

A grab needs an `InputToken` from the press or key press that opens the popup:
`popup_api::input_token()` in that handler. The rule:

- The handlers of a press, a key press or a touch get the token of that event, in the frame
  after it.
- Rune runs `on_press` at the release, so the release of a button, key or finger gives the token
  of its press back, for the handlers of the release's frame. This holds only while no other
  press, key press or touch came after it: that later event has the token.
- Only the release of the same input gives the token back, and it uses the token up: Rune keeps
  which button, key or finger (`popup_api::InputSource`) made the latest press. When the user
  holds a button, presses a key, and lets go of the button first, the button's release gets
  nothing and leaves the token for the key's release. The tests in `popup_api/tests.rs` are
  `a_held_button_released_before_a_later_key_leaves_the_token_for_the_key`,
  `a_key_released_before_the_held_button_gets_its_token_and_the_button_gets_none` and
  `a_later_press_of_another_input_leaves_an_older_release_without_a_token`.
- A timer, `poll`, the view, or a hover or layout handler gets `None`, even in the same frame as
  the press or the release.

A token from an older press, or none, makes Rune report `Dismissed(GrabFailed)`. On X11 and
Wayland the window records the event's server time (X11) or serial (Wayland) in the token before
it handles the event (`native_popup::note_input`, which calls `popup_api::note_native_input`).
The host grabs with that value, so a popup opened at the release grabs with its press.
A press on a popup's own surface carries its value too: the X11 and Wayland hosts put the press's
server time or serial in `HostEvent::Pointer`'s `native`, and `native_popup::apply` records it
before `Runtime::popup_input` makes the press's token. So a grabbing popup opened from a press in
another popup (a submenu) grabs with that press, not with the parent window's last event, which
the system may refuse. The tests are
`a_press_on_a_popups_surface_gets_its_own_native_serial_not_the_parent_windows_last` in
`popup_api/tests.rs` and `popup_a_press_on_a_popup_carries_its_own_serial_and_its_release_none` in
`native_popup/batch_tests.rs`.

### Dismissal

Rune dismisses only popups that a native host shows. In the in-window fallback, closing the
popup stays the app's job, as it is today.

| Reason | Where it is detected | Platforms |
| --- | --- | --- |
| `OutsideClick` | A press of any button in the parent window (`window/events.rs`): the popups' surfaces cover the popups, so such a press is outside them | All |
| `OutsideClick` in another app or another window of the app | That app or window comes to the front, so the parent loses focus: reported as `ParentDeactivated` | All |
| `OutsideClick` in another app, on the menu bar or the Dock | The host watches presses outside the app: a global `NSEvent` monitor on macOS | macOS. Windows and X11 may add their own |
| `Escape` | Escape pressed in the parent window. It dismisses the topmost popup and does not reach the window | All |
| `ParentDeactivated` | `WindowEvent::Focused(false)` | All |
| `ParentMoved`, `ParentResized` | `WindowEvent::Moved` and `Resized`, when the host says the system does not move popups with their parent (`follows_parent()` is false). Only popups that are not `reactive` | Windows, X11 |
| `ParentClosed` | `WindowEvent::CloseRequested`; and the window hiding for any reason (`Tx::close_window`, an app that quits, a window given up after its surface is lost): `Host::wind_down` dismisses every popup and closes the host's surfaces, topmost first (`close_all`) | All |
| `ParentDeactivated`, not when the keyboard went to the window's own popup | `Focused(false)` while the host holds the keyboard (`native_popup::holds_keyboard`) is not a dismissal, and the window keeps its focus | Wayland |
| `GrabFailed` | `place`, for a grab without a fresh token; or the host, for a grab the system refused | All; the host part on X11 and Wayland |
| `System` | The host: Wayland's `xdg_popup.popup_done` | Wayland |

Rune reports each dismissal once per opening. An opening starts when `place` is called for a
name that has no live request, or that was dismissed. It ends with the first paint pass whose
frame does not hold the popup (`Runtime::popups_painted`, in every frame, drawn or not). Nothing
of an earlier opening stays: the next opening reports `Placed` (and `InWindow`) again, even at
the same rect.

Every `GrabFailed` dismissal also prints one warning line on stderr, so a popup that closes at
once does not close without a trace. Rune prints it in one place, where it records the
dismissal (`Inner::dismiss_for` in `popup_api.rs`), so it prints once per dismissal, whichever
path reported it. The line names the popup and the reason:

- From `place`: `rune: native popup menu: the popup asked for a grab without the press or key
  that opens it, so Rune refused the grab; the popup was closed`.
- From the host: `rune: native popup menu: the system (the compositor or the X server) refused
  the popup's grab; the popup was closed`.

`popup_api::grab_failed_warning` builds the line. The tests in `popup_api/tests.rs` check that
each path prints exactly one line, and that other reasons print none.

## 2. The placement rules

`place_in_window` and `place` (`crates/rune-runtime/src/runtime/popup_api/place.rs`) copy the rules of Wayland's
`xdg_positioner` (xdg-shell version 6). macOS, Windows, X11 and the in-window fallback use them.
On Wayland the compositor applies the same rules.

1. The anchor point is a point of the anchor rect: a corner, the middle of an edge, or the
   centre (`anchor_edge`).
2. `gravity` says which way the popup grows from that point. `BottomRight` puts the popup's
   top-left corner on the point. `Center` centres the popup on it.
0. Before the rules run, the anchor rect grows by `gap` on both sides of each axis
   (`PopupPosition::anchor_rect`).
3. `offset` moves the popup after that.
4. A popup is constrained on an axis when it reaches past the work area on that axis. The
   adjustments run on each axis on its own, in this order: flip, slide, resize. Each runs only
   when its flag is set and the popup is still constrained.
5. Flip mirrors the anchor edge and the gravity on that axis. It keeps the offset: the protocol
   computes the flipped position "given the original anchor rectangle and offset" (`flip_y` in
   xdg-shell.xml). So a popup with an offset of 2 pt down, flipped above, overlaps the anchor by
   2 pt. A `gap` holds on both sides instead, because it is part of the anchor rect. If the
   flipped popup is still constrained, the flip is undone.
6. Slide moves the popup along the axis. It moves first towards the gravity until the edge
   opposite the gravity is inside. Then it moves back until the edge on the gravity side is
   inside. It never moves an edge out that was inside. A popup larger than the work area ends with
   its start edge on the work area's start edge.
7. Resize cuts the popup to the part inside the work area. If that part is smaller than
   `min_size` (and at least one point), the resize is undone.

Then:

- **Which display.** The display whose work area holds the anchor point. If none holds it, the
  one the anchor rect overlaps most. If none overlaps, the first display.
- **Rounding.** The final rect's origin and size are each rounded to whole device pixels of that
  display, in global points, halves away from zero. Then the rect is moved back to window points.
- **Work area.** The display without the menu bar, dock or task bar: `NSScreen.visibleFrame` on
  macOS, `rcWork` of `GetMonitorInfo` on Windows, the RandR monitor intersected with
  `_NET_WORKAREA` on X11.

On an axis where the anchor edge and the gravity are both in the middle, flipping changes nothing,
so Rune does not report that axis as flipped.

**Why the offset is not mirrored.** Until step 4 the shared function mirrored the offset. The
protocol text says the flipped position uses the original offset, and both Wayland compositors
measured here do that: sway 1.11 and GNOME Shell 50 (mutter) put a popup with an offset of 2 pt
down that flips at y 46 pt, not 42 pt (section 8, measured when `below(2.0)` still used the
offset). So the shared function now follows the protocol, and a popup lands at the same place on
every platform.

**Why `below` and `beside` put the gap in the anchor rect.** With the offset kept on a flip, a
combo box list flipped above its anchor would cover the anchor by the gap. So `below(gap)` and
`beside(gap)` set `gap` and an offset of 0: the anchor rect grows by the gap on the axis the
popup moves away on, on both sides. Below, the popup starts `gap` points under the anchor;
flipped, it ends `gap` points over it. The Wayland host gives the compositor the grown rect as
the `xdg_positioner` anchor rect (`Positioner::asked`), so the compositor's flip keeps the gap
in the same way. Measured: a `below(2)` popup that flips lands at y 42 pt, 2 pt clear of its
anchor, on headless sway at scale 1, 1.5 and 2, on headless GNOME Shell and on X11 (section 8).
Before this change it landed at y 46 pt and covered the anchor by 2 pt. A grown anchor rect can reach 1 or 2 pt past the parent window's edge. xdg-shell
allows that: it requires only a size of at least 1 by 1.

**Displays measured in another space (`Monitor::size_scale`).** Windows has no global space in
points: its host measures every display in the parent's points (device pixels divided by the
parent's scale). A popup of `w` points on a display of another scale is then not `w` units of
that space wide. A host sets `size_scale` on such a display: that display's device pixels per
point divided by the space's device pixels per unit. `place_in_window` then runs the rules with
`size * size_scale`, snaps the origin to that display's device pixels (`scale / size_scale` a
unit), and returns the size in the popup's own points, snapped to `scale`. `Monitor::new(work,
scale)` makes a display with no `size_scale` (1), as macOS, X11 and the in-window fallback use.

The tests in `crates/rune-runtime/src/runtime/popup_api/place_tests.rs` pin each rule:

| Rule | Tests |
| --- | --- |
| 1-3 | `the_anchor_point_and_gravity_place_the_popup` |
| 5, flip on one axis | `near_the_bottom_edge_it_flips_above_with_the_offset_kept`, `near_the_top_edge_a_popup_above_flips_below`, `near_the_right_edge_a_submenu_flips_left`, `near_the_left_edge_a_popup_growing_left_flips_right` |
| 0 and 5: `below` and `beside` keep their gap | `below_keeps_its_gap_when_it_flips_above`, `below_keeps_its_gap_when_it_does_not_flip`, `beside_keeps_its_gap_on_both_sides` |
| 5, both axes; undone | `in_the_bottom_right_corner_both_axes_flip`, `a_flip_that_does_not_fit_either_is_undone`, `without_the_flag_nothing_moves` |
| 6 | `near_the_right_edge_it_slides_left_to_fit`, `near_the_left_edge_it_slides_right_to_fit`, `near_the_bottom_edge_a_submenu_slides_up` |
| 7 | `when_no_side_fits_it_gets_shorter`, `a_resize_below_the_minimum_is_undone` |
| Larger than the work area | `larger_than_the_work_area_it_fills_it` |
| A work area away from the origin | `a_work_area_away_from_the_origin_constrains_the_same_way` |
| Rounding at 1.5x | `snapping_puts_a_fractional_scale_rect_on_device_pixels` |
| Which display | `the_popup_goes_on_the_display_that_holds_its_anchor_point` |
| A display whose points are not the global space's (`size_scale`) | `on_a_display_of_another_scale_the_popup_takes_that_displays_size_in_the_global_space` |
| Window points, and the in-window fallback | `placing_in_a_window_works_in_window_points_with_the_displays_scale` |

Each rule was checked by removing it from `place.rs` and running these tests
(`cargo test -p rune-runtime --lib popup_api::place`, 18 tests in step 4, 21 now). Every removal made
tests fail. The first six rows are from step 4:

| Rule removed | Tests that failed |
| --- | --- |
| Flip (rule 5) | 7: the four one-axis flip tests, both axes, the second display, window points |
| Keeping the offset on a flip (rule 5; mirrored again) | 6: the four one-axis flip tests, the second display, window points, and 2 window-level tests in `popup_api/tests.rs` |
| Slide (rule 6) | 5: the three slide tests, larger than the work area, the second display |
| Resize (rule 7) | 2: `when_no_side_fits_it_gets_shorter`, `larger_than_the_work_area_it_fills_it` |
| Rounding in `place_in_window` | 1: `placing_in_a_window_works_in_window_points_with_the_displays_scale` |
| Rounding in `snap` | 2: the 1.5x rounding test and the window points test |
| The gap in `below` and `beside` (step 5: back to the offset, as in step 4) | 8: the three gap tests (`below_keeps_its_gap_when_it_does_not_flip` through its check that the offset is 0), the second display, window points, and 3 window-level tests in `popup_api/tests.rs` |

## 3. File layout

`setup.sh` applies the popup patches in this order, after all of Ruwel's other Rune patches. Paths
are under `crates/` in `vendor/rune`. Since Rune split `crates/rune` into many crates, the runtime
part of a popup is in `rune-runtime` and `rune-runtime-paint`, the part that talks to the system is in
`rune-host` (`window/native_popup.rs` and `window/native_popup/<platform>.rs`), and `crates/rune` keeps
the tests of host code, because `rune-host`'s own tests do not build alone (they are mounted from
`crates/rune/src/window/mod.rs`). Several popup patches change the same file, each in lines of its own:
`rune-host/src/window/native_popup.rs` (the API, then one arm for each host, then images and the
outside-click rule), `rune-runtime/src/runtime/popup_api.rs` (the API, the headless run and the outside-click
rule) and `crates/rune/src/window/mod.rs` (the macOS, X11 and Wayland tests). The popup patches also
change `rune-runtime/src/runtime.rs`. [RUNE_PATCHES.md](RUNE_PATCHES.md) records these overlaps. `tools/bump_rune.py` moves the
patches to a new Rune as one stack of commits, so patches that share a file move together.

| Patch | Owns | What it does |
| --- | --- | --- |
| `rune-popup-surface.patch` | `rune-runtime/src/runtime/popup_surface.rs` (`Split`, `PopupPaint`, `ScaledRun`, `PopupAtlas`, `Runtime::paint_popups_at`), `rune-el/src/el/native_popup.rs`, `rune-runtime-paint/src/runtime/paint/build.rs` and `build/finish/frame.rs`, `rune-runtime-paint/src/runtime/paint/keep_scan.rs`, the atlas and outline code in `rune-text-raster`, `rune-text` (`lite_api/atlas.rs`, `lite_api/outline.rs`) and `rune-paint/src/atlas.rs`, `rune-render-core/src/upload.rs`; the tests in `crates/rune/src/popup_surface/tests.rs` | Draws a subtree on a second surface (`El::native_popup`, `Split`, `PopupRenderer`), with text whose masks the GPU fills or that draws from glyph outlines (section 4) |
| `rune-popup-api.patch` | `rune-runtime/src/runtime/popup_api.rs`, `popup_api/place.rs`, `popup_api/place_tests.rs` (and `crates/rune/src/popup_api_tests.rs`), `rune-host/src/window/native_popup.rs`, `rune-host/src/popup_surface.rs` (`PopupRenderer`, `render_offscreen`), the window host in `rune-host/src/window/host/` (`app.rs`, `draw/frame.rs`, `events/window/`, `lifecycle/close.rs`, `init.rs`, `gpu_loss.rs`) and its hooks in `rune-runtime/src/runtime/` (`frame/drain.rs`, `frame/motion.rs`, `init.rs`, `commit.rs`); the tests of `restack`, `BatchPointer` and `grab_after_close` in `crates/rune/src/native_popup/` (`batch_tests.rs`, `grab_tests.rs`, `restack_tests.rs`) | The API, placement, input routing (with `popup_api::keep_input`), reports, dismissal (a mouse press or a finger down outside the popups: `presses_outside_popups`), the one dispatch point to the hosts, `restack`, the order of closes for a host that may close only its topmost popup (Wayland), `BatchPointer`, the pointer events of a host that reads them in batches (Wayland), `BatchTouch`, its touch events (Wayland: each finger down on a popup until its lift or cancel, as `HostPointer::Touch`), and `grab_after_close`, which popup owns a host's one pointer grab after a close (X11), and the calls of `close_all` before the window hides, loses its device or goes |
| `rune-popup-macos.patch` | `rune-host/src/window/native_popup/macos.rs`, `crates/rune/src/native_popup_macos_tests.rs` | The macOS host |
| `rune-popup-windows.patch` | `rune-host/src/window/native_popup/windows.rs`, `rune-host/src/window/native_popup/windows_tests.rs` | The Windows host |
| `rune-popup-x11.patch` | `rune-host/src/window/native_popup/x11.rs`; `WindowExtX11::x11_timestamp` in `rune-window/src/platform/x11.rs`, `rune-window/src/unix/x11/connection.rs`; `XcbConn::get_image` in `rune-x11/src/xproto/` | The X11 host |
| `rune-popup-wayland.patch` | `rune-host/src/window/native_popup/wayland.rs`, `crates/rune/src/native_popup/wayland_touch_tests.rs` and `wayland_wheel_tests.rs` (the Wayland host takes the parent's `xdg_surface` from `rune-window`; section 5) | The Wayland host |
| `rune-popup-probe.patch` | `rune-host/src/window/native_popup/probe.rs`, `rune-host/src/lib.rs`, `crates/rune/src/lib.rs` | What `popup_host_probe` measures of the macOS host, and the synthetic input it posts to itself; on Windows, the host's steps (`WinStep`, `take_win_steps`, `set_watch`) |
| `rune-popup-outside-click.patch` | `rune-runtime/src/runtime/popup_api.rs` and its tests (lines of its own), and the release observer: `rune-runtime/src/runtime/input/press_observer.rs`, `rune-el/src/el/focus.rs` (docs/RUNE_PATCHES.md) | `PopupInput::AfterClick`: a popup the app dismisses itself after a click outside it (#389) |
| `rune-popup-images.patch` | Lines of its own in `rune-host/src/popup_surface.rs` and its tests, `rune-render-core/src/upload/images.rs`, `rune-host/src/window/native_popup.rs`, the four hosts, `rune-host/src/window/host/draw/frame.rs` and `rune-devtools/src/tooling/headless.rs` (docs/RUNE_PATCHES.md) | Draws a popup's images from its window's textures, on the GPU device they share (#548) |
| `rune-popup-corners.patch` | `rune-host/src/render/surface_alpha.rs`, `rune-render-core/src/surface_alpha.rs`, `rune-paint/src/subtree_capture.rs` and a line of `rune-devtools/src/tooling/headless.rs` | The right colour on the corners of a popup's snap (#550) |
| `rune-popup-headless.patch` | `rune-devtools/src/tooling/{args,events,headless}.rs` and `headless/{frame/host,windows}.rs`, `rune-host/src/app/{args,flags}.rs`, `rune-runtime/src/runtime/driver.rs`; calls added to `popup_api.rs`; the test in `crates/rune/src/tooling/tests.rs` | A headless run that stands in for a native host (`--popup-screen`, #389): popups placed on a virtual screen, not drawn by the window, and written by `--snap` as frames of their own (docs/RUNE_PATCHES.md) |

`rune-popup-surface.patch` does not build alone. Apply it and `rune-popup-api.patch` together,
in that order. The reason: `runtime.rs` declares the `popup_surface` module and holds
`Runtime::popup_runs`, and it also declares `popup_api` and holds its state. One Rune file
belongs to one popup patch, so `runtime.rs` is in `rune-popup-api.patch`. To make the surface patch build alone, `runtime.rs` would have to move to
it, and the surface patch would then name `popup_api`, which only the API patch has. The hosts
import both modules from `crate::runtime`, so moving either module out of `runtime.rs` would break
every host. `setup.sh` applies the patches in order, so a checkout always has both.

### The dispatch point

The window calls the hosts in one place: `PopupHost` in `native_popup.rs`. That file picks the
platform's `PopupHost` by `cfg`. On Linux it holds an X11 or a Wayland host, chosen from the
window's raw handle at the first call. A platform patch only fills in its own file. It must
provide these methods, with these signatures:

```rust
impl PopupHost {
    fn hosts(&mut self, owner: &Window) -> bool;          // it shows popups now
    fn follows_parent(&self) -> bool;                     // the system moves popups with the parent
    fn places(&self) -> bool;                             // the system places popups (Wayland)
    fn screen(&self, owner: &Window) -> Option<ScreenGeometry>;
    fn window_instances<'a>(&'a mut self, split: &Split, all: &'a [Instance]) -> &'a [Instance];
    fn frame<S: 'static>(&mut self, owner: &Arc<Window>, gpu: &Gpu, rt: &mut Runtime<S>);
    fn owner_moved(&self, owner: &Arc<Window>);
    fn take_input(&mut self) -> Vec<HostEvent>;
    fn close_all(&mut self);                              // close every popup, topmost first
}

pub(crate) enum HostEvent {
    Pointer { popup: String, at: [f32; 2], event: HostPointer, native: u64 },  // Move, Press, Release, Wheel, Leave; native: a press's time or serial
    Dismiss { popup: Option<String>, reason: DismissReason },     // None: every popup of the window
    Placed { popup: String, placement: Placement },               // Wayland only
    Key { event: crate::PhysicalInput, fallback: Option<crate::KeyEvent>, native: u64 }, // step 4
}
```

`ScreenGeometry` is the parent's content origin and every display (`Monitor { work, scale,
size_scale }`), in global top-down points.

What the window does with them, each frame (`window/draw.rs`):

1. If `hosts()`, it publishes `screen()` to the runtime, then hands `take_input()` to the
   runtime.
2. The view runs. `place` places popups against that screen.
3. The window draws `window_instances()`, then calls `frame()`, which shows each popup at its
   laid-out rect.
4. `Runtime::popup_turn` reports `InWindow` and `Placed`, and runs the app's `on_event`.

A host that gets native events between frames asks the parent window for a redraw, so step 1
runs soon.

Step 2 added no method to `PopupHost` and changed no signature. It added these calls on
`Runtime` and the surface types, which a host may use in `frame()`:

```rust
impl<S> Runtime<S> {
    pub fn popup_display_scale(&self, name: &str) -> Option<f32>;   // the display the popup overlaps most
    pub fn paint_popups_at(&mut self, wants: &[(String, f32)]);     // paint these popups at these scales
    pub fn popup_parent_moved(&mut self, reason: DismissReason) -> bool; // used by window/events.rs
}
impl Split {
    pub fn scaled(&self, name: &str) -> Option<(&ScaledRun, &Atlas)>; // a popup painted at another scale
    pub fn surface_scale(&self, name: &str, window: f32) -> f32;
}
impl PopupRenderer {
    pub fn draw_scaled(&mut self, gpu: &Gpu, scaled: (&ScaledRun, &Atlas), view: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder);
}
```

`window/events.rs` now calls `popup_parent_moved` instead of `popup_dismissed` for
`ParentMoved` and `ParentResized`, so reactive popups stay open.

### What step 4 changed for the hosts

Step 4 changed no method of `PopupHost` and no signature.
A host for Windows or macOS needs no change, except for `Monitor` literals (below).

| Change | Kind | What a host does with it |
| --- | --- | --- |
| `HostEvent::Key { event, fallback, native }` | New variant | Optional. A host whose popup surfaces can get the keyboard sends their keys. `apply` turns a press into a token (with `native` when it is not 0), closes the topmost popup on Escape, and hands the key to the runtime as the window would (`physical_with_fallback`). A host that never makes it changes nothing |
| `native_popup::note_input(&mut PopupHost, &Window)` and `native_popup::holds_keyboard(&mut PopupHost) -> bool` | New free functions in `native_popup.rs`, called by `window/events.rs` | On Linux they call `native_stamp(owner) -> Option<u64>` and `holds_keyboard() -> bool` on the X11 and Wayland hosts. On every other platform they do nothing and answer false, so the macOS and Windows hosts need neither method |
| `Runtime::popup_asked(name) -> Option<AskedPopup>` | New call | The whole request (`anchor` resolved to window points, `position`, `size`, `min_size`, `input`), for a host that places popups itself |
| `Runtime::popup_placed` | Changed behaviour | It ignores a name without a live request, reports `Placed` once a rect in each opening, and makes the view lay the popup out at the reported rect in the same frame, without a layout animation |
| `Monitor { work, scale, size_scale: Option<f32> }`, `Monitor::new(work, scale)` | New field | A struct literal now needs `size_scale` (or use `Monitor::new`). Windows sets it on a display whose scale differs from the parent's (section 2) |
| `PopupRenderer::new` | Changed behaviour | It takes a closed popup's renderer when one with the same device, format and blending waits (section 4). `popup_surface::renderers_made()` counts the new ones |
| `popup_api::input_release(InputSource)` | New, crate-internal | `window/events.rs`, `native_popup::apply` and `Runtime::popup_input` call it at a release, with the button, key or finger that went up (section 1) |
| `Runtime::popup_request` | Unchanged | Still `(Placement, PopupInput)` |

## 4. What each host must do

Every host:

- Shows each popup the window paints (`rt.popup_runs`) on a native surface, at its laid-out rect,
  with the first frame already drawn when it comes on screen. It closes the surface in the frame
  where the popup's root starts to leave.
- Never takes keyboard focus from the parent window. Keys reach the popup through the parent.
- Turns each pointer event on a popup's surface into a `HostEvent::Pointer`, in the popup's
  points, and keeps that event from the window under the surface. A drag that starts on a popup
  stays with that popup until the button goes up, wherever the pointer goes. When the pointer
  leaves a popup for a place that is neither the parent window nor another popup, it sends
  `Leave`. `Runtime::popup_input` handles every `Leave` by clearing the hover, so a `Leave` for
  the old popup after the `Move` on the new one would clear the hover of the popup the pointer
  is on, and a submenu that opens on hover would not open. The Wayland host reads the pointer
  events of a frame in one batch; `native_popup::BatchPointer` turns the batch into
  `HostEvent::Pointer`s and drops a pending leave when an enter follows it. Its unit tests are in
  `native_popup/batch_tests.rs`. The X11 host handles each event as it arrives and sends `Leave`
  only when the pointer is on no popup, so it has no pending leave. The other hosts send no
  `Leave` when the pointer goes onto the parent window: the macOS host when the point is in the
  owner's content rect (`a_move_from_a_panel_into_its_parent_queues_no_leave` in
  `native_popup/macos.rs`), the Windows host when the window under the cursor is the owner or
  another of its popups (`leaves_to_rune`). The parent's own leave can come late too: the X11 and
  Wayland hosts read the popups' events on a queue of their own, so the window may handle its
  `CursorLeft` after a popup's `Move`. The window calls `Runtime::parent_pointer_left`, which keeps
  the hover while the pointer is on a hosted popup
  (`a_late_leave_of_the_parent_window_keeps_the_hover_of_a_hosted_popup` in `popup_api/tests.rs`).
- Turns each touch on a popup's surface into `HostPointer::Touch` events, where the window does
  not see it. This matters on Wayland only: the popup surfaces belong to the host, so the window never
  gets their touches. On Windows the system makes up mouse events from a touch, and the popup's
  own window gets them. The Wayland host's `wl_touch` reads the touches of a frame in one batch;
  `native_popup::BatchTouch` follows each finger that goes down on a popup until it lifts or the
  compositor cancels it. A lift has no position in `wl_touch`, so it ends where the finger last
  moved. A finger down on the parent window is left to the window. `Runtime::popup_input` hands a
  `Touch` to `Runtime::touch`, the same code that handles the window's own touches: a tap presses
  and releases what it lands on, and a cancel (`wl_touch.cancel`) clicks nothing. The down carries
  its serial in `native`, so `on_press`, which runs at the lift, gets a token with that serial,
  and a submenu it opens grabs with it. A finger on a popup that closes ends as a cancel
  (`BatchTouch::retain`), so the runtime never keeps a finger down that no event would lift.
  The tests are in `native_popup/batch_tests.rs` (`popup_a_tap_on_a_popup_is_...`,
  `popup_a_cancel_ends_every_finger_...`, `popup_a_finger_on_the_parent_window_is_left_to_the_window`,
  `popup_a_finger_on_a_popup_that_closed_is_cancelled`) and in `popup_api/tests.rs`
  (`a_tap_on_the_popups_surface_picks_its_item_with_the_touchs_serial`,
  `a_cancelled_touch_on_the_popups_surface_picks_nothing`,
  `a_touch_whose_popup_closed_ends_without_a_click`). The Wayland host's own path has tests too, in
  `native_popup/wayland_touch_tests.rs`: they feed the host's `State::touch_event` the events its
  `wl_touch` handler makes (a down with its serial on a popup's surface, motion, a lift or a
  cancel), take them with `State::take_touches` and hand them to a runtime whose view shows a menu
  as a native popup. A tap picks the item with the down's serial in its token, a cancel picks
  nothing, and a finger on the parent window's surface is left to the window. They run on Linux only,
  where the Wayland host builds.
- Reports with `HostEvent::Dismiss` what the window cannot see: a press outside the app, if the
  platform allows a host to see it, and the system's own dismissal.
- Draws each popup at the scale of the display it is on, and draws it again when it moves to a
  display with another scale. The shared part does the painting. Each frame, the host:
  1. asks `rt.popup_display_scale(name)` for each popup (the display its rect overlaps most);
  2. calls `rt.paint_popups_at(&wants)` with every popup and that scale;
  3. draws a popup that `rt.popup_runs.scaled(name)` returns with `PopupRenderer::draw_scaled`,
     on a surface of `surface_pixels(run.rect, run.scale)`, and any other popup with
     `PopupRenderer::draw` at the window's scale.

  `paint_popups_at` shapes the popup's text again at the display's scale, runs one paint pass
  at that scale that draws only the popups, and copies the glyph masks out. Then it runs the
  window's own paint again, so the window's hit rects and instances are its own. So a popup on a
  display of another scale costs two more paint passes in each frame that draws it. Layout does
  not run again: a size that the layout rounds to device pixels keeps the window's rounding.
  Unit tests (`popup_surface/tests.rs`) paint the same popup from a 2x window at 1x, from a 1x
  window at 2x, and from a 2x window at 1.5x. Each result equals, pixel for pixel, what a
  window at that scale draws. Without the second text shaping, 6,777 pixels of the 1x and 2x
  cases differ (the glyphs keep the window's size).

**Renderer reuse.** Most of the time a popup takes to open is the making of its renderer, which
compiles the pipelines (on llvmpipe 170 to 190 ms of a 172 to 215 ms open). A `PopupRenderer`
that drops now leaves its renderer to the next popup with the same device, surface format and
blending; at most 2 wait. Only the first popup of a run pays. Measured with `popup_host_probe
--only 8` (ten opens of the same popup): X11 210 ms, then 10 to 17 ms; Wayland (sway) 197 ms, then
44 to 48 ms, which includes the configure round trip. On macOS (Metal) a renderer is cheap once
the system's shader cache is warm: `--placement --rounds 10` gave 87 ms for the first open of a
freshly built probe, then 7.7 to 13.0 ms; a second run gave 15.0 ms, then 7.7 to 14.7 ms (step 2,
without reuse: 7.7 to 20.1 ms). Measured again at step 5 (`154046e`, `a7699f8`), later opens took
10 to 17 ms on X11, 44 to 48 ms on sway and 8 to 15 ms on macOS. On Windows (physical console,
NVIDIA card, DX12) the first open in a fresh process took 92 to 201 ms and later opens 15 to 38 ms
(section 10). `a_second_popup_takes_the_first_ones_renderer_and_draws_the_same`
(`popup_surface/tests.rs`) checks that the second popup makes no renderer and draws the same
pixels. Sharing the window's own pipelines, so that the first popup pays nothing either, needs a
change to Rune's `Renderer` and is not done.

**Text with the default font smoothing.** Windows and Linux draw text with Windfoil by default.
Windfoil fills its resting glyph masks on the GPU, so the window atlas's CPU rows hold zeros for
them. Text whose scale moves draws straight from glyph outlines. Before `8c5a6c2` a popup drew no
text on these platforms, for two reasons: the popup surface copied only the atlas's CPU rows, and
an outline glyph kept its pen in window pixels (`shifted()` did not move it).
`rune-popup-surface.patch` now fixes both:

- `OutlineStore::mirror` gives the popup's atlas a copy of the window's outline store.
- `Atlas::filled_in` and `Atlas::fill_copy` replay the window's GPU fill on the popup's own atlas
  page.
- `shifted()` moves an outline glyph's pen with the glyph.

**CPU copies while a popup exists.** Since Rune 5fc94a9c (its #4945), the renderer drops the
atlas's CPU pages and the outline store's CPU texels after each upload (`AtlasBacking::Gpu`,
`OutlineBacking::Gpu`). The two copies above read those CPU data, so they would copy nothing.
The patch adds `Atlas::set_retain_cpu`. While it is on, the renderer keeps the CPU copies, as
for the Windows CPU-to-GPU handover (`retain_cpu`). `begin_paint_frame` turns it on when the tree
has a native popup, before that frame makes its glyphs. If the copies were already dropped, the
atlas goes back to `AtlasBacking::Cpu`, and its glyphs are made again once. It is never turned
off again, so an app that has shown a popup keeps the CPU copies (the memory #4945 saves).
`OutlineStore::mirror` asserts, in debug builds, that the store it copies has them. Read in code
and compiled.

Measured on a headless GPU in Rune's tests: `a_popup_opened_after_the_window_uploaded_still_draws_its_text`
uploads the window first, opens the popup, prepares the window again, and compares the popup's
pixels with the window's (within one step a channel). With the `retains_cpu` line in
`render/upload.rs` removed, the test fails: the window's page has no CPU rows and the popup draws
no text. A window whose masks are all GPU fills (Windfoil) has no CPU rows to copy either, so the
copy takes only the fill (`a_popup_draws_text_whose_masks_the_gpu_fills`). Not run with a real
popup window on Windows or Linux.

macOS does not take this path (read in code): its default smoothing uses CoreText CPU masks, and
`look()` returns `None`, so nothing draws from outlines.

Measured on screen: the bright pixels (blue at least 0xc8) of the popup's label "Item 0", next to
those of the owner's label "Anchor". The labels differ, so the counts are not meant to be equal.

| Platform and scale | Popup, before | Popup, after | Owner |
| --- | --- | --- | --- |
| Windows, 1x | 0 | 147 to 156 | 186 |
| Windows, 2x | 0 | 527 | 625 |
| X11, 1x | 0 | 156 | 187 |
| X11, 2x | 0 | 528 | 625 |
| sway, scale 1 | 0 | 156 | 187 |
| sway, scale 1.5 | 0 | 319 | 383 |
| sway, scale 2 | 0 | 528 | 625 |

Tests that fail without the fix: `a_popup_draws_text_whose_masks_the_gpu_fills`,
`a_popup_draws_text_drawn_from_its_outlines`, and the extended
`shifting_moves_every_window_position_and_leaves_the_rest`.

| | macOS (built) | Windows | X11 | Wayland |
| --- | --- | --- | --- | --- |
| Native surface | Borderless non-activating `NSPanel`, child window of the parent | A Win32 window made with `CreateWindowExW`: `WS_POPUP` owned by the parent, `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW` and `WS_EX_NOREDIRECTIONBITMAP` (read in `rune-host/src/window/native_popup/windows.rs`) | An override-redirect window on the host's own libxcb connection (32-bit visual when there is one), of the `_NET_WM_WINDOW_TYPE_POPUP_MENU` (grab) or `_DROPDOWN_MENU` type, with `WM_TRANSIENT_FOR`; first frame as its background pixmap | `xdg_surface.get_popup` on Rune's own Wayland queue, as `platform/layer_shell.rs` does for overlays; the parent's `xdg_surface` from `rune-window` |
| `follows_parent()` | true | false | false | true |
| `places()` | false | false | false | true: report `HostEvent::Placed` from each `xdg_popup.configure`, converted to window points |
| `screen()` | `NSScreen` frames and `visibleFrame`, flipped to top-down | `EnumDisplayMonitors`, `rcWork`, per-monitor DPI | RandR monitors ∩ `_NET_WORKAREA` | `None` (the compositor knows) |
| Input | A local `NSEvent` monitor routes mouse events on the panels and swallows them; a tracking area sends moves over a panel | The popup window's own messages | The popup windows' own events on the host's connection; for `Grab` popups `GrabPointer` on the parent window with owner events, held until the release of a dismissing press; one grab for all `Grab` popups: when the popup that owns it closes and another `Grab` popup stays open, the topmost of those owns it, and the host releases it only when none is left (`native_popup::grab_after_close`, tested in `native_popup/grab_tests.rs`); `AlreadyGrabbed` gives `GrabFailed`; no keyboard grab | The popup surface's events on Rune's own seat; `xdg_popup.grab(seat, serial)` for `Grab` before the first commit |
| Dismissal the host adds | A global `NSEvent` monitor: a press in another app gives `OutsideClick` | Watch presses outside the app: the owner losing activation covers most | Grab release; presses outside with the grab | `popup_done` gives `System` |
| Input serial or timestamp | Not needed | Not needed | The press's or key's server time, recorded in its token by the window (`native_stamp`: the window's latest event time, `WindowExtX11::x11_timestamp`, added by `rune-popup-x11.patch`); the grab uses it | The press's or key's serial, recorded in its token by the window (`native_stamp`: the latest press serial the host's own seat saw); the grab uses it |

### The macOS host in this step

- Placement, presenting, attaching to a new native window and closing work as in the earlier
  prototype ([rune-requests/NATIVE_POPUP.md](rune-requests/NATIVE_POPUP.md)): the host still places each panel at the popup's
  laid-out rect. What changed is where that rect comes from: an app that uses `place` gets it from
  the shared function.
- The panel now takes the mouse (`setIgnoresMouseEvents(false)`), with a tracking area for moves.
  A local event monitor (`Router` in `native_popup/macos.rs`) finds the topmost panel under each
  mouse event, from the event's own window and location, and sends `HostEvent::Pointer` for it.
  The monitor returns nil for the event, so AppKit and the parent window never see it.
- A press anywhere else in the app goes on to its window. In the parent window, that dismisses
  the popups.
- A global monitor (`addGlobalMonitorForEventsMatchingMask`) sees presses that go to other apps,
  the menu bar and the Dock, and dismisses every popup with `OutsideClick`. AppKit gives a global
  monitor mouse events without the Accessibility permission. A press in another app also makes
  the parent lose focus; Rune reports only the first of the two reasons.
- Each panel draws at its display's scale (section 4) and sets its layer's `contentsScale` to it.

## 5. Wayland and the window code

The Wayland host needs the parent's `xdg_surface` and no more from the window. Rune's own window
crate, `rune-window`, has it: `WindowExtWayland::xdg_surface()`, next to `xdg_toplevel()` (read in
`crates/rune-window/src/platform/wayland.rs` at Rune 8d5f8571). Before that, Rune used winit 0.30.13,
which has no `xdg_popup` and did not expose that surface. Ruwel then kept a patch of winit,
`winit-popup.patch`, with two accessors and a fix for one X11 bug. Rune has since removed winit and its
`vendor/` directory, so that patch and `vendor/winit` are gone (docs/RUNE_PATCHES.md, "Removed
patches"). What is left of it:

1. **`WindowExtWayland::xdg_surface()`.** Rune has it. Nothing to carry.
2. **`WindowExtX11::x11_timestamp()`.** `rune-popup-x11.patch` adds it to `rune-window`
   (`platform/x11.rs`, and `unix/x11/connection.rs` for the stored time). It is the X server time of
   the latest event the window's connection read, which the X11 host grabs the pointer with.
3. **The `XI_Enter` fix is lost.** The patch made an `XI_Enter` update the cursor position that winit
   remembers (step 4 of the first prototype). Without it, after a drag that starts on a popup (an
   implicit grab on the host's connection) and ends over the parent, the next motion back to the
   position the window last saw is dropped as "no change", and the next press hit-tests the drag's
   end. `rune-window` has no counterpart: its `XinputEnter` handler resets the device and sends
   `CursorEntered`, and does not update a remembered position (read in
   `crates/rune-window/src/unix/x11/events/mod.rs`). The symptom was measured on Xvfb with winit
   (`popup_host_probe --only 5`, "a click on the anchor, without leaving the window":
   `window-press` without the fix, `anchor-press` with it). It was not measured again on
   `rune-window`, so whether the symptom is still there is unknown.
4. **No serial accessor is needed.** The Wayland host binds its own `wl_seat` in its own queue, and the
   compositor sends the button events of the window's surface to that seat's `wl_pointer` too:
   measured on sway with winit's window (`serial pointer-button ... on-popup=false` trace lines). The
   latest press serial on any surface of the app is what a grabbing popup grabs with. This was
   not measured again on `rune-window`.
5. **The Wayland host destroys only its topmost popup.** xdg-shell allows nothing else: destroying
   another popup is the `not_the_topmost_popup` protocol error. The host shares the window's display
   connection, so that error would disconnect every window of the app. When the view stops
   painting a popup that has popups above it, the host first closes those popups, top down.
   Then it makes again the ones the view still paints, in the order they were open, before any
   new popup. `native_popup::restack` (`rune-host/src/window/native_popup.rs`) computes this order. Its
   unit tests in `native_popup/restack_tests.rs` check it, for example with three popups when the
   middle one or the bottom one leaves. This was not run on a compositor. A popup that the host makes
   again is off screen for one round trip, as a new popup is. A grabbing popup grabs again with the
   serial of the press that first opened it, and the compositor may refuse that (`GrabFailed`).
   The other hosts have no such rule: X11 windows, Win32 owned windows and AppKit child windows
   can close in any order. So the other hosts close only the popups that left.
6. **The Wayland host destroys its popups before their parent window goes.** Dropping a Wayland
   proxy sends no destructor request, so a popup the host only forgot would stay alive in the
   compositor while the window destroys the parent. On Mutter that is the `not_the_topmost_popup`
   error (`on_parent_surface_unmapped`), which disconnects every window of the app. Rune hides a
   Wayland window by destroying it, so this happens whenever a window closes with a popup open.
   `PopupHost::close_all` releases each popup's wgpu surface, then destroys its protocol objects,
   topmost first (`restack` with nothing wanted), and flushes. `Host::wind_down` calls it before
   the window hides or is given up, `Host::reattach` calls it before the device goes, and the
   host's `Drop` calls it as a last guard: `Host` drops its `popups` before its window. Every
   host has `close_all`. On the other platforms it closes the popup windows of a window that
   hides, which no frame would close otherwise.

Why the host does not ask for `xdg_popup` support inside the window crate: the window's Wayland
backend has no notion of a child surface. The host keeps a private queue on the window's display
connection instead, as Rune's `platform/layer_shell.rs` does for overlays. One accessor
(`xdg_surface()`) is all it needs.

## 6. What each host must measure

Measure each row on macOS, Windows, X11 and Wayland (GNOME/Mutter, KDE/KWin and a wlroots
compositor), unless the row says otherwise. Use synthetic events posted to the app itself, not to
the system, on a desktop that someone else uses: they must not move the real cursor.

| What | How | Pass |
| --- | --- | --- |
| Placement, plain | Anchor in the middle of the window; compare `Placed.rect` with a capture of the popup's window | 0 px error at 1x and 2x; at most 1 device px at a fractional scale |
| Placement near each screen edge | Anchor 10 px from each edge and corner; with flip, slide and resize | The side and size match `place_in_window` on macOS, Windows and X11; on Wayland, `Placed` matches the capture |
| Placement across monitors | Parent on monitor B with a different scale; an anchor that spans two monitors | The popup goes on the display `pick_monitor` chooses |
| Scale of the popup's display | Popup on a display whose scale differs from the parent's; then move the parent so the popup changes display | The popup draws at its own display's scale, without blur, and draws again after the move |
| CSD offset (Wayland) | GNOME with the window's client-side decorations, and KDE with server-side decorations | The same visual offset from the anchor |
| First frame | Record presents; check the first frame on screen | 0 frames at a wrong place or size; 0 empty frames |
| Latency | Ask to open, until the first frame is on screen; ask to close, until it is gone | Per platform, cold and warm; on Wayland including the configure round trip |
| Pointer input | Move, press, release, wheel and a drag on a popup item | The item's handlers run once each, at the right local point; hover starts and ends; the window under the popup sees none of them |
| A drag out of the popup | Press on a popup item, drag outside the popup, release | Every move and the release go to the popup |
| Keys | A combo box with `PopupInput::None` while typing; a menu with `Grab` | Keys reach the focused element: the field, or the menu |
| Follows the parent | Move the parent by code, and by a person's title-bar drag | macOS and Wayland: no lag; Windows and X11: `Dismissed(ParentMoved)` |
| Parent resize, minimise, other workspace | Do each with a popup open | The popup closes or follows, as the platform row says; no orphan window |
| Dismissal | Press in the parent, in another window of the app, in another app, on the desktop, on the parent's title bar; press Escape; switch apps with the keyboard | `Dismissed` with the reason in section 1, once; a grabbing popup keeps the press from the window |
| Grab failure | Open a `Grab` popup from a timer; on X11, while another client holds a grab | `Dismissed(GrabFailed)`; no grab left behind |
| Nested popups | Open three levels and close the middle one | Children close first; no protocol error on Wayland |
| Serial capture (Wayland) | Does Rune's own `wl_pointer` get button events for the window's surface? | Yes on Mutter, KWin and wlroots; if not, the window crate must give the serial |
| Memory | Physical footprint or working set at show and 2 s later, for 1, 2 and 3 popups | Compare with the macOS numbers (+5.6 MB for one popup at 1x) |
| Window made again | `App::release_gpu_when_closed`: hide and show | The popup attaches to the new window or closes; no crash |

## 7. What was measured on macOS (step 2)

All rows were measured on one Apple M1 Max under macOS 27.2, with its built-in display at 2x
(`Created` events report `440x600 px at 2x` for a 220x300 pt popup). The Mac has no second
display. The machine was shared with other builds. The probe was a debug build.

### Input and dismissal

`popup_host_probe --input` opens a popup with `popup_api::place` and drives it with events that
it posts to its own event queue (`NSApp postEvent:atStart:`). The real cursor never moves, and
no other app gets an event. The probe deactivates itself for one row and closes its own window
for the last one. Each dismissal was checked again 300 ms later, to see that it came only once.

| What | Result | Seen |
| --- | --- | --- |
| A press on the anchor opens the popup | pass | The anchor's handler ran once; one `Placed` |
| Hover: a move onto the item, then off it, inside the popup | pass | Hovered, then not; 2 hover changes |
| A click on the item | pass | The item's handler ran once; the window under the popup got no press |
| The wheel over the popup | pass | The popup's `on_wheel` got -30 pt |
| A press in the parent, no grab | pass | `Dismissed(OutsideClick)` once; the press reached the window |
| A key under `Grab` (the down arrow) | pass | The popup's focused item got `Down`; the window's key handler got nothing |
| A press in the parent, `Grab` | pass | `Dismissed(OutsideClick)` once; the press did not reach the window |
| Escape | pass | `Dismissed(Escape)` once; the window's key handler did not see it |
| The parent moved by 40, 20 pt | pass | No dismissal; the panel moved by exactly 40, 20 pt |
| The parent resized by 30, 20 pt | pass | No dismissal; the panel stayed |
| The app deactivated (`NSApp deactivate`) | pass | `Dismissed(ParentDeactivated)` once |
| The parent closed (`performClose:`) | pass | `Dismissed(ParentClosed)` once, then the app quit |

Not measured on screen: a press in another app, on the menu bar or on the Dock. The global
monitor for it is built, but the probe sends no input to other apps. The deactivation row covers
the same case through the parent losing focus. In the deactivation row, AppKit reported the app
active again about 300 ms later; the dismissal had already come.

### Earlier measurements again, at 2x

`popup_host_probe --rounds 10` and `--menu 10|20|mixed`, at the head of step 2. The step-1 column
is the 2x column of [rune-requests/NATIVE_POPUP.md](rune-requests/NATIVE_POPUP.md), measured on the test Mac at `8356e4b`. These
are single runs on a shared machine, so read them as "no regression", not as a benchmark.

| | Step 2, this Mac at 2x | Step 1, the test Mac at 2x |
| --- | --- | --- |
| Placement, 10 opens | 0 frames at a wrong place (order-in, first present, later presents); 440x600 px | 0 frames at a wrong place; 440x600 px |
| Open, ask to ordered in | 7.7-20.1 ms | 14.0-34.3 ms |
| Close, ask to panel closed | 1.6-9.2 ms | 8.3-26.7 ms |
| 31 owner moves, 16.7 ms apart | lag 0.00 pt (AppKit and window server), 0 re-placements | not in that column |
| 1 panel, phys_footprint at show / 2 s later | +7.8 / -1.6 MB | +12.4 / +5.0 MB |
| 2 panels | +17.3 / +14.9 MB, all on screen in 20.4 ms | +21.2 / +18.8 MB |
| 3 panels | +28.8 / +21.1 MB, all on screen in 32.3 ms | +29.0 / +21.4 MB, 46-52 ms |
| Window made again (hide, show) | The panel moved to the new owner and showed; no crash | the same |
| Menu, ask to on screen, cold then two more | 10 items 18.7 / 13.9 / 9.9 ms; 20 items 18.6 / 10.6 / 13.3; mixed 27.9 / 10.5 / 10.7 | 10 items 42.1 / 36.9 / 29.4 ms; 20 items 35.1 / 28.8 / 34.8; mixed 34.7 / 30.5 / 33.1 |

## 8. What was measured on Linux (steps 3 to 5)

All rows were measured on the Linux test computer (Ubuntu, x86_64, 6 cores), with a release build of
`popup_host_probe`, on private servers only: Xvfb (1280x800, with openbox as the window manager
unless a row says otherwise), headless sway 1.11 (`WLR_BACKENDS=headless`, its own
`XDG_RUNTIME_DIR`) and, in step 4, headless GNOME Shell 50 (`gnome-shell --headless --wayland
--virtual-monitor 1280x800` in its own session bus and `XDG_RUNTIME_DIR`). On Xvfb and sway the GPU
adapter was llvmpipe (LLVM 21.1.8, Vulkan, CPU). On GNOME Shell the popups were drawn by the
Intel UHD 630 GPU. Input went only to those servers: XTEST on X11; on sway a
`zwlr_virtual_pointer_v1` and `zwp_virtual_keyboard_v1` from a small helper, and sway's IPC to move
the window. GNOME Shell got no input: it has no protocol for synthetic input or for moving a
window that works here, so only placement and open latency were measured on it. The probe was
run with `--no-fade`, so a popup's first frame is the whole popup.

Step 4 numbers are from the head of step 4, one run each. The tables
say "step 3" where a number was not measured again. The step 5 re-check (`154046e` and
`a7699f8`) is in its own subsection below; where it changed a row, the row says so.

Checks: `cargo test -p rune --lib` on the Linux test computer at the head of step 4: 1,697 pass and 9 fail, the same 9 that fail with the base patches only (below). `tools/test_bump_rune.py`, `rune-intui`'s
`cargo test` and `cargo clippy --all-targets -- -D warnings` were run on macOS (section 7 and the
report of this step).

### What step 4 fixed, and how each fix was checked

Each fix has a test that fails without it. "Taken out" means the fix was removed from a copy of
`vendor/rune` (`revert.py` in the step's notes) and the test run there.

| Problem | Fix | Test; with the fix taken out |
| --- | --- | --- |
| The Wayland positioner had only the window-only placement. The host asked for a 1x1 anchor and the cut size, so sway cut a tall popup at the window's bottom; a test-only file (`RUNE_POPUP_WL_REQUESTS`) gave whole requests | The view's whole request is kept per popup (`Runtime::popup_asked`), the host builds its `xdg_positioner` from it and repositions when it changes, and `place` returns the compositor's rect once the host reports it. The file hook is gone | `where_the_host_places_the_popup_the_view_lays_it_out_there_in_each_opening` (fails: laid out at the window-only guess). On sway the tall popup now ends at the output's bottom (404 pt where the window is in the middle), the same rect as `place_in_window` |
| `popup_placed` dropped a new opening's `Placed` when the rect equalled the last one, because the earlier opening's state survived | An opening ends at the first paint pass without the popup (`popups_painted`, every frame, drawn or not); `place` drops all state of a name when a new opening starts; `popup_placed` ignores a name without a request | `a_popup_closed_and_opened_again_while_no_frame_was_drawn_is_a_new_opening` and the second half of the test above (both fail) |
| The probe hung for 300 s | Two causes. The window's thread blocked in `vkQueuePresentKHR` on a popup surface in FIFO mode (gdb stack), waiting for a frame callback sway did not send: popup surfaces now present in mailbox mode. And the probe read its input helper without a timeout: it now waits at most 3 s | A full run on sway ends in about 70 s; before, it ended at the 300 s limit |
| Wayland grab and keyboard focus | `HostEvent::Key`: keys on a popup's surface go to the runtime as the window's would, Escape closes the topmost popup. `holds_keyboard`: `Focused(false)` while a popup holds the keyboard is not a dismissal | `keys_on_a_popups_surface_reach_the_focused_element_and_escape_closes_the_popup` (fails: the focused item gets no key). Not exercised on sway: sway 1.11 did not move the keyboard to the grabbing popup (no `wl_keyboard.enter` on its surface; keys came on the parent's surface and reached the popup's focused row) |
| No token for a popup opened by `on_press` (which runs at the release); `note_native_input` unused | The rule in section 1: a release gives its press's token back; the window records the server time or serial in each press's token on Linux, and the hosts grab with it | `a_press_handler_that_runs_at_the_release_gets_the_press_token_and_a_poll_does_not` (fails: no token). On X11 and sway every grab case now opens from a click (`from-token=true` in the trace) |
| X11: after a drag from a popup, the parent's next press hit a stale point | A winit bug (section 5), fixed in `winit-popup.patch`, which is gone: the fix is lost on `rune-window` | `popup_host_probe --only 5`, "a click on the anchor, without leaving the window": `window-press` without the fix (3 runs, with and without openbox), `anchor-press` with it |
| sway: the first click after a grabbing popup was dismissed by a press outside the app did nothing | sway sends a keyboard leave and enter with that click. Rune's `Focused(false)` ends the pointer's hover (`cancel_pointer`), and no motion came before the press, so the press had no pointer. The window now puts the pointer back at winit's last cursor position when focus returns and the cursor never left | `popup_host_probe --only 4` on sway: the three grab cases after "press on the desktop" did not open before, and pass now |
| Placement differed from sway in the offset | The shared function follows the protocol (section 2) | The flip tests in `place_tests.rs`; on sway and GNOME Shell `Placed` equals `place_in_window` in every row |

### X11 (Xvfb with openbox)

| What | Result, step 4 | 2x (`WINIT_X11_SCALE_FACTOR=2`; `rune-window` still reads this variable) |
| --- | --- | --- |
| Placement, plain | 0 px error, 5 of 5 | 0 px error |
| Placement near 8 edges and corners, 4 popups each | 32 of 32 equal `place_in_window` | 32 of 32 |
| First frame at the map | 56,310 of 56,320 pixels changed in the request that mapped it; 0 changed between that frame and the last | 225,280 of 225,280; 0 |
| Open latency, ask to mapped | First 182.5 ms, then 15.5 to 21.6 ms (step 3: 172 to 196 ms every time) | First 197.9 ms, then 35.1 to 41.1 ms |
| Open latency, 10 opens (`--only 8`) | 209.7 ms, then 10.1 to 16.6 ms; 1 renderer made | |
| Close latency | 5.6 to 6.1 ms | 9.4 to 9.8 ms |
| The parent moved by code | `Dismissed(ParentMoved)` after 11 ms | after 30 ms |
| Dismissal: press in the parent; on the desktop; Escape; another client takes the focus; minimised | No grab: `OutsideClick` (the press reaches the window), `ParentDeactivated`, `Escape`, `ParentDeactivated`, `ParentDeactivated`. Grab: `OutsideClick` (the press does not reach the window), `OutsideClick`, `Escape`, `ParentDeactivated` | The same, except a press on the "desktop" lands in the window, which covers the screen at 2x |
| Grab from code; grab while another client holds the pointer | `GrabFailed`; `GrabFailed` (`AlreadyGrabbed`), opened from a key with a token | The same |
| Hover, click, wheel, drag out | Row 3 in, out, row 4 in, at 32, 12 pt; the row's press handler once, the window nothing; 2 wheel clicks scroll 80 pt; every move and the release go to the popup | The same |
| Keys under a grab | Down and A reach the menu's focused first row; without a grab nothing is focused in the popup | The same |
| Memory, 2 s after the show | +0.4 MiB for 1 popup (the renderer is a spare from earlier sections; step 3: +5.2 MiB), +26.5 MiB for 2, +32.0 MiB for 3 | +2.6 MiB for 1 |

### Wayland: sway 1.11 at scale 1, 1.5 and 2, and two outputs

| What | Scale 1 | Scale 1.5 | Scale 2 |
| --- | --- | --- | --- |
| Placement, plain | `Placed` = configure = request (20, 330 pt) | Window covers the output's bottom: flips above, 20, 42 pt (step 5; 46 pt before the gap change) | The same as 1.5 |
| Placement near 8 edges and corners, 4 popups each | 32 of 32 equal `place_in_window` (step 3: 16 of 32) | 32 of 32 | 32 of 32 |
| First frame | At the compositor's place and size: the host presents only when the layout has the configured size; buffer 220x256 px | 330x384 px | 440x512 px |
| Open latency, ask to first present | First 178.4 ms, then 43.1 to 50.9 ms (step 3: 172 to 215 ms every time) | 180.0, then 47.7 to 56.8 ms | 180.6, then 60.0 to 65.3 ms |
| Open latency, 10 opens (`--only 8`, run alone) | 197.0 ms, then 43.5 to 47.7 ms; 1 renderer made | | |
| Close latency | 4.6 to 14.2 ms | 12.0 to 13.3 ms | 11.2 to 12.2 ms |
| The parent moved (sway IPC) | No dismissal; a new configure with the same relative rect | The same | The same |
| Press in the parent | No grab: `OutsideClick`, the press reaches the window. Grab: `OutsideClick`, it does not | The same | The same |
| Press on the desktop | No grab: `ParentDeactivated`. Grab: `System` (sway's `popup_done`) | The same | In the window at 2x: `OutsideClick` |
| Escape; another client's window takes the focus | `Escape`; `ParentDeactivated`, with and without a grab | The same | The same |
| The parent minimised | Nothing: sway has no minimised state | The same | The same |
| Grab from code | `GrabFailed` | The same | The same |
| Grab from a key press (Space on a focused element) | Step 5: opens with the key's serial, 6 of 6 full runs. Before the fix in `a7699f8`, every full run got `GrabFailed` | Not run again | Not run again |
| Hover, click, wheel, drag out | As on X11 | As on X11 | As on X11 |
| Keys under a grab | Down and A reach the menu's focused first row, through the parent's surface (sway did not give the popup the keyboard) | The same | The same |
| Memory, 2 s after the show | +0.9 MiB for 1 popup (spare renderer; step 3: +4.9 MiB), +28.5 MiB for 2, +32.6 MiB for 3 | +2.0 MiB for 1 | +3.5 MiB for 1 |

Two outputs (`WLR_HEADLESS_OUTPUTS=2`, the second right of the first), a popup open while sway moves
its parent from the first output (scale 1) to the second and back (`--only 7`):

| Second output's scale | On the second output | Back on the first |
| --- | --- | --- |
| 2 | `preferred_scale` 2 (fractional and integer); 10.6 ms later the popup draws again at 440x320 px for 220x160 pt | `preferred_scale` 1; 7.3 ms later 220x160 px |
| 1.5 | `preferred_scale` 1.5 (fractional), 2 (integer); 7.2 ms later 330x240 px | 1; 6.7 ms later 220x160 px |

No new `Placed` comes with a change of scale (the rect did not change), so `Placed.scale` stays
the scale of the opening.

### Wayland: GNOME Shell 50 (mutter), headless

| What | Result |
| --- | --- |
| Placement, plain (the window is centred, so the menu flips above) | Step 5: 20, 42 pt, the gap kept. Step 4, with the 2 pt in the offset: 20, 46 pt, the offset kept, as on sway and in the protocol |
| Open latency, ask to first present | 102.5 ms, then 38.0 to 67.4 ms; with `--only 8`: 100.2, then 58.3 to 70.4 ms |
| Everything else | Not measured: no input and no way to move the window here (but see the touch run below) |

### Wayland: touch on GNOME Shell 50.1 (#436)

Measured on the Linux host with Ubuntu's GNOME Shell 50.1 (mutter 50.1), headless
(`gnome-shell --headless --wayland --no-x11 --virtual-monitor 800x600`), in its own session bus
(`dbus-run-session`), its own `XDG_RUNTIME_DIR` and its own PipeWire. The touches came from
Mutter's RemoteDesktop D-Bus API on that private bus: a RemoteDesktop session, a ScreenCast
session linked to it that records the virtual monitor, then `NotifyTouchDown`, `NotifyTouchMotion`
and `NotifyTouchUp` with the stream's path. The probe was a test-only example (not committed): a
400x300 pt window with an "open" button, and a three-item menu of 160x40 pt rows below it as a
native popup, each row printing what it picked.

| What | Result |
| --- | --- |
| A tap on item 1 of a menu opened without a grab | The host traced `touch-down ... on-popup=true at=80.0,60.0` and `touch-up`; the app printed `PICK 1` |
| A tap on item 1 of a grabbing menu opened by a click | The same: `PICK 1` |
| A finger held on item 0 while the overview opens (`OverviewActive`), then lifted | The compositor sent `wl_touch.cancel` (`touch-cancel` in the trace); the app picked nothing. The same hold without a cancel picks item 0 (`PICK 0`), which shows the cancel is what stops the click |
| A grabbing menu opened by a tap | GNOME Shell crashed (SIGSEGV) after `xdg_popup.grab` with the tap's serial, 2 of 2 runs; the popup got no configure first. A click-opened grab did not crash. Not a part of this change: the grab uses the serial since #419. It needs a seat without a keyboard, and the host no longer asks for that grab (below) |

Three things the run showed that matter for later work:

- Mutter makes its virtual touchscreen at the first touch, and the seat's touch capability reaches
  the clients only after that, so the first touch of a session is lost. A first tap on the empty
  desktop primes it.
- GNOME Shell starts in the overview. Setting `org.gnome.Shell.OverviewActive` to false on the
  private bus closes it.
- The popup landed about 31 pt above the place asked for, in the first run and again on
  26 December 2026 (#497). The probe asked for the wrong place: it gave its button's place in the
  content, and `popup_api::place` counts from the window's corner. Without server-side decorations
  Rune draws a title bar of 36 pt inside the window, and the content starts below it. The first
  check aimed at the middle of a 40 pt row, so it could not tell 31 from 36. The probe now hangs the
  menu from the button's key, as Ruwel's popups hang from their anchors. With that, taps
  3 pt inside the top and the bottom of an item both pick it.

sway 1.11 has no protocol for a virtual touchscreen, so touch was not run on sway.

#### Checking touch on a Linux host

`tools/wayland/run_touch_check.sh` repeats the tap and cancel rows above. It is not part of
`cargo test` or of the parity run. It needs Linux with `gnome-shell` (50 was measured),
`pipewire`, `wireplumber`, `dbus-run-session` and `python3-gi`, and a `vendor/rune` made by
`./setup.sh`. From the repository root:

```sh
CARGO_TARGET_DIR=$HOME/.cache/ruwel-target tools/wayland/run_touch_check.sh
```

The script builds `popup_touch_probe` (`rune-intui/parity/src/bin/popup_touch_probe.rs`), then runs
`tools/wayland/touch_check.py` in its own session bus and `XDG_RUNTIME_DIR`, with its own PipeWire,
so it never reaches a desktop session on the same machine. `touch_check.py` starts the headless
GNOME Shell, the virtual touchscreen (`tools/wayland/gtouch.py`, Mutter's RemoteDesktop API) and the
probe, then prints `PASS` or `FAIL` for the menu's place, with taps 3 pt inside the top and the
bottom of an item, and for the cancel. It exits 1 when one fails.

Each run works in a directory of its own, which `mktemp -d` makes under `$TOUCH_CHECK_LOGS`
(default `$TMPDIR`, else `/tmp`). The directory holds the runtime directory with the compositor's
sockets, the logs (with the host's `popup-trace` lines in `trace.log`) and a copy of the probe, so
two runs at the same time share nothing. GNOME Shell keeps its settings in memory
(`GSETTINGS_BACKEND=memory`), so a run does not touch the user's dconf database. The script prints
the directory. On every way out it stops the run's own process group, and no other process. It
removes the directory after a run that passes, and keeps the logs of a run that fails.
`--open click` opens the menu with a click instead of a tap.
`--open down` opens it as the finger comes down, and lifts the finger once the menu is there.
`--grab` lets the menu grab; opened by touch without `--keyboard`, that crashes GNOME Shell 50.1.
`--keyboard` adds a virtual keyboard to the seat, which has only a pointer and a touchscreen without
it.

#### Checking loops and text on a Linux host

`tools/wayland/run_popup_check.sh` checks a dialog with a text field in a real window (#927). Like the
touch check, it is not part of `cargo test` or of the parity run. It needs the same programs, and GTK 4
for Python. From the repository root:

```sh
CARGO_TARGET_DIR=$HOME/.cache/ruwel-target tools/wayland/run_popup_check.sh
```

The script builds the example `rune-intui/examples/popup_check.rs`, then runs
`tools/wayland/popup_check.py` in a private session, as the touch check does. Its logs and screenshots
go under `$POPUP_CHECK_LOGS`, with the same defaults and the same clean-up. It types a text letter by
letter and takes screenshots. It prints `PASS` or `FAIL` for each of these:

- The app lives while the caret blinks, with a second popup open over the dialog, and after that popup
  closes.
- The caret blinks, and the squares in the window, the dialog and the second popup pulse.
- The title, the label and the typed text have the same pixels as after the dialog opens again. Its new
  surface draws all the letters in one frame, so a letter that was lost before shows up as a difference.
- After another app had the keyboard, a click on the dialog gives it back to the text field.
- The app quits with both popups open, and the compositor reports no error.

It runs the app twice, the second time with `RUNE_WHOLE_FRAMES=1`. Rune then draws each frame whole and
doesn't use the list of changed instances, so a crash in the first run doesn't hide lost letters.

Measured on 27 December 2026 with GNOME Shell 50.1:

| Fault | Before the fix | After it |
| --- | --- | --- |
| A loop in a dialog | The app ends when the dialog opens: `index out of bounds: the len is 23 but the index is 34` | Lives through the whole run |
| Letters typed into the dialog | 382 pixels of the field differ from the dialog opened again (734 dark pixels instead of 921) | 0 differ |
| A click on the dialog after another app had the keyboard | The next key does not reach the field, 4 of 4 clicks | It does, 4 of 4 clicks |
| The app quits with a popup open | `xdg_wm_base: error 2: destroyed popup not top most popup` on standard error, status 0 | No error, status 0 |

#### The crash of GNOME Shell on a grab from a touch (#498)

Measured on 26 December 2026 with gnome-shell 50.1-0ubuntu1.5 and libmutter 50.1-0ubuntu2.6:

| Run | Result |
| --- | --- |
| `--grab --open tap` | Crashes (SIGSEGV) |
| `--grab --open down`: the finger is still down when the menu grabs | Crashes |
| `--grab --open tap --keyboard` | No crash, and the menu grabs (`from-token=true` in the trace) |
| `--grab --open click` | No crash |

So any grab from a touch crashes it on a seat without a keyboard, and the lifted finger has nothing to
do with it. The stack ends in `meta_wayland_keyboard_can_popup`, called from
`meta_wayland_seat_can_popup`, after the log line `g_hash_table_iter_init: assertion 'hash_table !=
NULL' failed`. The seat asks its keyboard about the serial before its touchscreen, and the keyboard's
table of pressed keys exists only while there is a keyboard. With a click, the pointer knows the serial
first.

**The host no longer asks for that grab.** It remembers whether a press was a touch
(`State::grab_serial` in `rune-popup-wayland.patch`). A popup from a touch on a seat without a keyboard
opens without a grab, as it does when there is no token. Measured on 27 December 2026 with the same
GNOME Shell: `--grab --open tap` no longer crashes and all its checks pass, with
`no-serial keyboard=false` in the trace. With `--keyboard`, and with `--open click`, the menu still
grabs. On headless sway 1.11, a menu opened by a click still grabs too, and a click on the empty desktop
closes it. KWin was not run. Test: `a_touch_grabs_only_on_a_seat_with_a_keyboard`.

### Step 5 re-check (`154046e` and `a7699f8`)

| What | Result |
| --- | --- |
| The gap of `below(2)` after a flip | The popup lands at y 42 pt, 2 pt clear of its anchor, on sway at scale 1, 1.5 and 2, on GNOME Shell and on X11. Before, a flip kept the 2 pt offset and covered the anchor by 2 pt |
| A grab opened from a key on sway | Fixed (below). 6 of 6 full runs open from the key; every full run failed before |
| Later opens, with renderer reuse | 10 to 17 ms on X11, 44 to 48 ms on sway |
| Popup text with Windfoil | The label draws on X11 and sway (section 4) |

**The key grab on sway.** A frame commits before it routes a key to the focused element when a
state change or an earlier action is pending. On sway a routing commit came between the key and
its handler, because sway sends keyboard focus events with the click before. That commit ended the
popup scope and cleared the input token, so the key's handler had no token and its grab failed.
Fix (`a7699f8`, `rune-popup-api.patch`): the routing commit keeps the token
(`popup_api::keep_input()`); the commit after the handlers still ends it. Test:
`a_key_handler_gets_the_key_token_after_a_routing_commit_in_the_same_frame` (without the fix the
token is `None`).

**Text ink probe.** Section 9 of the Linux `popup_host_probe` (`--only 9`) opens a menu and
captures the private server's screen: `GetImage` of the root window on X11, wlr-screencopy on
sway. It counts the bright pixels of the popup's and the owner's labels. `POPUP_PROBE_DUMP` saves
the captures. It was not run on GNOME Shell.

KWin 6.6.6 (`--virtual`) and Hyprland are installed too. They were not run: KWin gives no IPC for
window places or synthetic input here, and Hyprland was not tried for lack of time.

### Why the 9 Rune test failures on Linux are not the popup patches'

`cargo test -p rune --lib` on the Linux test computer with only the two base patches (`rune-on_focus_change`,
`rune-pixel-centring`) at `ba5e7c80`: 1,648 pass and the same 9 fail. Among them are the three that
also fail on Windows and that touch what `rune-popup-surface.patch` changes:
`runtime::tests::picture_scale::a_changing_static_scale_keeps_the_glyph_atlas_bounded`,
`runtime::tests::picture_scale::text_inside_a_scale_draws_at_that_size` and
`render::layers::cache_tests::live_scale_zoom_sweep_buckets_during_motion_and_settles_crisp`. The
other six: `edit::tests::hidden_multiline_pristine_replace_and_delete`,
`input::keycaps::tests::repeated_chords_count_and_named_keys_use_glyphs`,
`runtime::tests::layout_rows::send_flight_follows_the_measured_bubble_while_earlier_rows_land`,
`text::macos::smoothing::tests::pipelines_never_share_masks`,
`video::tests::playing_after_the_end_restarts_from_zero`,
`video::tests::the_waker_hears_each_state_change_once`.

## 9. Not done yet

- **The move onto `main` (#387) was checked on macOS only.** The popup patches applied cleanly
  on top of Ruwel's other Rune patches, with no change to their code; `rune-popup-api.patch` and
  `rune-popup-probe.patch` were written again because the files they share with earlier patches
  changed. On one Apple M1 Max under macOS 27.2 at 2x, with a debug build:
  `cargo test -p rune --lib popup` (76 pass), `rune-intui`'s `cargo clippy --all-targets -- -D
  warnings` and `cargo test`, `popup_host_probe --input` (every row of section 7 passes again) and
  `popup_host_probe --placement --rounds 5` (0 frames at a wrong place; ordered in 12.0 to 22.3 ms
  after the ask, closed 3.6 to 9.8 ms after the ask). The X11, Wayland and Windows hosts were not
  built again on `main`: they need a Linux or Windows machine.
- **A popup moving between displays of different scales, on screen, on macOS.** This Mac has one
  display. The painting is unit-tested (section 4), and was measured with two sway outputs
  (section 8) and two Windows displays (section 10). The macOS host's use of it, including
  `contentsScale` on the panel's layer, was not run on a second display.
- **A press in another app on macOS**, on screen (section 7).
- **`Placed.scale` after a change of display.** Rune does not send `Placed` again when the
  popup's rect in window points stays the same, so `Placed.scale` keeps the old scale. Measured on
  sway (section 8) and on Windows (section 10). When the rect changes too, `Placed` comes again
  with the new scale.
- **The keyboard on a grabbing popup** (`HostEvent::Key`, `holds_keyboard`) on a real
  compositor. It is unit-tested only: sway 1.11 did not move the keyboard to the popup, and
  GNOME Shell got no input here.
- **Popup text ink on headless GNOME Shell.** Measured on X11 and sway only (section 8).
- **KWin and Hyprland**: not run (section 8).
- **A popup opened by touch without a keyboard has no grab**, so that GNOME Shell doesn't crash
  (section 8). A press in another app may not close it: not measured.
- **Touch on sway**: no virtual touchscreen there, not run.
- **The Ruwel checks for issues 8 to 10 on Windows at 100 %**: not run.
- **The first popup still compiles its pipelines** (about 180 ms on llvmpipe, 92 to 201 ms on
  Windows). Sharing the window renderer's pipelines needs a change to Rune's `Renderer`.
- **`place` outside a view run** (no commit in progress) places against no work area and records
  nothing.
- **This document** was not run through publish-spec's prose check: `judge-prose.mjs` needs a
  model service key, which this run did not have. `lint-spec.mjs` checks HTML pages only.

## 10. The Windows host (step 5)

The Windows host was built apart from the other hosts, from `14df2e0`, and then joined them.
`rune-popup-windows.patch` owns `native_popup/windows.rs` and `native_popup/windows_tests.rs`.
`rune-popup-probe.patch` keeps its Windows-only part, and `popup_host_probe` runs
`popup_host_probe/windows.rs` on Windows. These changes were needed for step 4:

| Step 4 change | What the Windows host does now |
| --- | --- |
| `Monitor::size_scale` | `screen()` builds its displays with `monitors(displays, owner_scale)`. A display whose scale is not the owner's gets `size_scale = display scale / owner scale`. So `place_in_window` sizes, slides and flips a popup on that display with the display's device pixels, and returns the size in the popup's own points. The host already placed the window's top-left at the owner's scale and sized it at the popup's scale (`frame`), which is what `place_in_window` now returns. Unit test: `a_display_of_another_scale_than_the_owners_gets_a_size_scale` |
| Renderer reuse (`SPARE_RENDERERS`) | No change was needed. The host makes each popup's renderer with `PopupRenderer::new`, which takes a spare one, and the renderer goes back to the spares when the popup window closes |
| `HostEvent::Key` | Not used. A popup window never takes the keyboard (`WS_EX_NOACTIVATE`), so keys always come through the owner window |
| `note_input`, `holds_keyboard` | Not used: they do nothing on Windows |

### What was measured on Windows (step 5)

All rows were measured on Windows 11, on the physical console, from `a7699f8` to `091b764`, with
`popup_host_probe` (`popup_host_probe/windows.rs`). The machine has two displays:

| Display | Card | Size | Scale | Place | Work area bottom |
| --- | --- | --- | --- | --- | --- |
| DISPLAY1 | NVIDIA RTX 3080 Ti | 3840x2160 px | 2.00 | Left: -3840, 0 to 0, 2160 | 2064 |
| DISPLAY2 (primary) | Intel | 2560x1440 px | 1.00 | Right, from x 0 | 1392 |

The displays meet at x 0, aligned at the top. Rune renders on the NVIDIA card (DX12) for windows
on both displays.

The probe options used: `--on <scale>` puts the owner on the display of that scale, `--only` runs
chosen sections, `--rounds` repeats the opens, `--dump` saves captures of the probe's own popup
windows, `--directwrite` uses DirectWrite text, and `--touch` runs the touch section. Sections 8
(the edge between the displays), 9 (moving between displays) and 10 (touch) are new.

| What | Result |
| --- | --- |
| Placement, owner on the 2x and on the 1x display | 7 of 7 pass on each. The rect matches the rules, `Placed.scale` is right, the popup window's DPI is right, the first frame is drawn while the window is hidden, and the rect at creation equals the rect when shown |
| Pixels | The 1 pt border is `scale` px wide; item metrics are right at both scales; no blur |
| First frames | The popup's ink ramps from 0x63 to 0x95 over about 300 ms. This is the popup root's own 0.2 s entrance fade, not the host |
| The edge between the displays | 5 of 5 pass: slide left on 2x; land on 1x; flip above on 1x; land on 2x and slide; fit below on the taller 2x display where 1x would flip. Each popup is inside the right work area at the right scale |
| The owner moved between displays, reactive popup open | The popup stays open and draws again at the new scale. `Placed` is not sent again while the rect in window points stays the same (section 9). When the anchor crosses displays and the rect changes, `Placed` comes again with the new scale |
| The owner moved, popup not reactive | `Dismissed(ParentMoved)` |
| The owner moved, popup without `place` | It follows the owner and draws again |
| Open latency | First open in a fresh process 92 to 201 ms; later opens 15 to 38 ms (medians 22.7 to 28.4 ms). The 1.1 s seen before over RDP does not happen on the console |
| Close latency | Median 15 to 16 ms |
| Real input (`SendInput`, 1x) | A press on a popup item works, and the owner stays in the foreground. Keys reach the focused popup item. Escape gives `Dismissed(Escape)` in 34 to 50 ms. A click in the owner gives `OutsideClick` in 40 ms, and the press reaches the window |
| Following the owner | 0 px lag in 31 moves |
| Touch (`InjectTouchInput`) | Works on the console; error 87 came from RDP. A tap on a popup item presses it without moving focus |
| Popup text with the default smoothing | Draws at 1x and 2x (section 4), as many pixels as with `--directwrite` |

### What step 5 fixed on Windows (`091b764`, `8c5a6c2`)

| Problem | Fix | Test that fails without it |
| --- | --- | --- |
| A popup opened again or moved somewhere else animated from its previous rect. This shows only with the system's animations on; RDP turns them off | `El::native_popup` lands its changes at once (`.instant_changes()`, `rune-popup-surface.patch`) | `a_popup_opened_again_somewhere_else_lands_there_at_once` |
| A touch in the owner outside a popup did not dismiss it. Only a mouse press did, and the mouse events that Windows makes up from a touch return before that check | A `Touch` with phase `Started` counts as a press outside (`presses_outside_popups`, `rune-popup-api.patch`) | `a_finger_down_in_the_window_presses_outside_its_popups` |
| Popups drew no text with the default font smoothing | Section 4 | Section 4 |

**Withdrawn: a reversed wheel.** An earlier run saw the wheel scroll the wrong way on one machine.
That machine has the Windows setting `ReverseMouseWheelDirection=1` (Settings, "Reverse scrolling
direction"). Windows applies it to real wheel input before any window sees it, and not to a posted
`WM_MOUSEWHEEL`. `popup_host_probe --real-input` hooks the messages of its UI thread
(`WH_GETMESSAGE`) and measured this on that machine (#580): one real notch down (`SendInput`, -120)
over the popup reached the popup window as `WM_MOUSEWHEEL` with delta +120, and over the owner it
reached the owner with +120. The popup and the window both follow the setting, so this is not a bug.

**Fixed: the wheel's size (#580).** Rune's window turns a Windows notch into the system's lines
a notch (3 by default) times 100/3 points, as Chromium does (`Runtime::windows_wheel_points`).
The host still used 40 points a notch, so a popup scrolled 40 points where the window scrolled 100.
The host now uses the same formula (`wheel_points`, `rune-popup-windows.patch`), including the
horizontal wheel's characters a notch and "one screen at a time". For a page, the host uses the
popup's own size, because it does not know the scroller under the pointer. Test:
`a_wheel_notch_scrolls_as_far_as_in_the_window`. Measured on the Windows test computer with the probe: the popup's
`on_wheel` now gets 100 points for a notch, as the window's root does.

**Fixed: the wheel's size on X11 and Wayland (#602).** On Linux, Rune's window turns one wheel
click into a line of 120 points (`runtime::LINE_POINTS`, as Chromium). The X11 and Wayland hosts
used 40 points a click, so a popup scrolled a third as far as its window. Both hosts now use
`LINE_POINTS`: X11's `wheel_points` for buttons 4 to 7, and Wayland's `axis_points` for
`value120` clicks. A trackpad's pixels on Wayland pass through unchanged. Tests: `wheel_tests` in
`x11.rs` and `wayland.rs`, which compare a click with `runtime::wheel_delta` for the window. The
tables above were measured before this fix: "2 wheel clicks scroll 80 pt" is now 240 pt.
