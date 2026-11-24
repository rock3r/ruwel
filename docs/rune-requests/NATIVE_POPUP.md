# Request: the native popup host

Draft of a request to Rune, written for the native popups prototype (#387). It was not filed as written. Its need
was filed on 2026-11-22, with the other popup draft, as
[anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369). This draft is kept here as a record of the evidence, and the patch files and `docs/POPUP_HOSTS.md` are the
current state.

Note: this text describes the first macOS prototype. Since then its patch is split into
`rune-popup-api.patch` (the shared API and the window's hooks) and `rune-popup-macos.patch` (the
panel host), and the measuring is `rune-popup-probe.patch`. The panel now takes the mouse.
`docs/POPUP_HOSTS.md` describes the current design. The measurements below were taken before the
split.

## Goal

A popup that is part of its window's element tree (drawing a subtree on a second surface,
[POPUP_SURFACE.md](POPUP_SURFACE.md)) shown on macOS in a window of its own, so it can reach past the
window's edges as a native menu does: a borderless, non-activating panel that is a child window
of the popup's window, at the popup's laid-out rectangle, on screen with its first frame at that
place, moving with the window, and gone as soon as the popup closes. Ruwel's popups today are
in-window and kept inside it (`clip_position`, `rune-intui/src/ruwel/popup.rs:63-65`).

Closing at once follows Jewel, as read in its source, not measured: in jewel-ui
0.43.0, `PopupContainer.kt` and `Popup.kt` have no enter or exit transition, and the
combo box composes its popup only while it is visible (`ComboBox.kt:473`, `if (popupVisible) {
PopupContainer(…) }`), so the popup leaves the screen in the frame it's dismissed.

## The gap, read in source at Rune `ba5e7c80`

At Rune `ba5e7c80`, a window has one native window and one surface, and nothing makes a window
of the app a child of another:

- The window's surface is one per native window (`window/win.rs:66`), and it draws the whole
  instance stream there (`window/draw.rs:305`).
- No code adds a child window: `git grep addChildWindow ba5e7c80 -- crates/rune/src`, run, finds
  nothing.
- An overlay's panel (`platform/macos.rs:576`, `adopt_kind`) is placed in screen coordinates
  (`OverlayOptions::placement`, `overlay/options.rs:107`) and runs its own state and `Runtime`
  (`app.rs:315`, `overlay.rs:317`, `:336`): it neither follows a window nor shares its tree.
- A window comes on screen with its first frame by drawing it in the turn AppKit orders it in
  (`window/create.rs:259`); a hidden window gets a drawable only when presumed shown
  (`PresumeShown`, `platform/macos.rs:469`).
- A hidden window that releases its GPU (`App::release_gpu_when_closed`, `app.rs:370`) drops its
  native window (`window/lifecycle.rs:373`, `:432`); the next show makes a new one.

## Request

What the prototype has, on top of drawing a subtree on a second surface:

- Each window with popups (`El::native_popup`) draws `Split::window_instances` on its own surface
  and then, on macOS, each popup on a panel of its own, with a `PopupRenderer` on the window's GPU
  device (`window/draw.rs`).
- The panel: an `NSPanel`, borderless and non-activating, transparent, without a shadow, that
  ignores the mouse, its content view holding the wgpu surface.
- Placement before the first frame: a new panel gets its frame (the popup's rect in window
  points, rounded to device pixels, from the window's content origin) and draws its first frame
  while hidden (`PresumeShown`). The host waits for the GPU, then adds the panel to the window as
  a child above it (`addChildWindow:ordered:`), which orders it in. A panel is placed again only
  when its popup's rect or the window's content origin changes; AppKit moves child windows with
  their parent.
- When the window's native window is made again, a panel already shown (`panel.shown`) is
  attached to the new one in the host's next frame. A panel not shown yet is attached when it
  orders in.
- A popup whose root starts leaving (`PopupPaint::exiting`) closes its panel in the next frame;
  its exit motion is drawn nowhere.
- The popup root is inert in the window (drawing a subtree on a second surface), and the panel
  ignores the mouse: no input yet.
- The host tells a watcher what it does (`native_popup::macos::WATCH`, a function pointer, `None`
  unless set); nothing it does depends on it. The measuring below is a separate patch that sets
  it.

## Evidence

Ruwel's first prototype had the host as `rune-native-popup.patch`, applied by
`./setup.sh` after `rune-popup-surface.patch`, and the measuring as
`rune-native-popup-probe.patch`, applied last. All of Ruwel's patches are disjoint
(`tools/bump_rune.py`'s `check_disjoint`). The host patch adds `native_popup.rs` and
`native_popup/macos.rs`, declares them in `window.rs` with the host's field, and hooks
`window/draw.rs` and `window/events.rs`. The probe patch adds `native_popup/probe.rs`, declared in
`lib.rs` as `rune::native_popup_probe`.

- `cd vendor/rune && cargo test -p rune --lib native_popup`: 1 passed (the panel's frame from the
  window's content rect). Without the probe patch the host builds with no warning of its own
  (`cargo check -p rune --lib --tests`). The whole suite, `cargo test -p rune --lib`: 1805 passed, 10 ignored,
  with all of Ruwel's patches applied.
- `cd rune-intui && cargo run --bin popup_host_probe` (debug build) opens a 720x360 pt window with
  an anchor near its bottom edge and a 220x300 pt popup 2 pt below it, 270 pt past the window's
  bottom edge, and measures, without moving the cursor:

  Only the 1x column is measured at this branch's head. The 2x column is from `8356e4b`, before
  the popup atlas's reset on a full page and before the measuring moved into its own patch; the
  host places, presents, attaches and closes the same way in both.

  | | 2x, the test Mac, clean setup, at `8356e4b` (the host with the measuring inside it) | 1x, an Apple M1 Max with 32 GB under macOS 27.2, shared with other builds (load average up to 450), headless display, at this branch's head |
  | --- | --- | --- |
  | Placement, 10 opens (2x) and 5 (1x) | 0 frames at a wrong place (order-in, first present, later presents); panel 440x600 px | 0 frames at a wrong place; panel 220x300 px |
  | Open, ask to ordered in | 14.0-34.3 ms, no trend | 12.1-16.6 ms, and one at 130.2 ms |
  | Close, ask to panel closed | 8.3-26.7 ms | 1.4-14.2 ms |
  | 31 programmatic owner moves, 16.7 ms apart | | lag 0.00 pt (AppKit and window server), 0 re-placements |
  | 1 panel, phys_footprint at show / 2 s later | +12.4 / +5.0 MB | +5.6 / +2.7 MB |
  | 2 panels | +21.2 / +18.8 MB | +16.5 / +14.9 MB |
  | 3 panels | +29.0 / +21.4 MB, all on screen in 46-52 ms | +22.1 / +15.8 MB, all on screen in 21-27 ms |
  | Menu, ask to on screen, cold then two more | 10 items 42.1 / 36.9 / 29.4 ms; 20 items 35.1 / 28.8 / 34.8; mixed 14 items 34.7 / 30.5 / 33.1 | 10 items 13.5 / 17.6 / 10.6 ms; 20 items 19.1 / 10.5 / 10.4; mixed 24.6 / 12.6 / 13.6 |
  | Window made again (hide and show, `release_gpu_when_closed`) | | hidden: no window of the app on screen, the panel without a parent; shown: the panel attached to the new window, at its frame; closing the popup left the owner alone |

  Every row is one debug build's run. At `8356e4b` the measuring was inside the host; this branch
  moved it to its own patch without changing what the host does. `--menu 10|20|mixed` runs the
  menu rows in a fresh process each; `--cost`, `--placement
  --rounds N` and `--drag` (a title-bar drag by a person, not run) are the other options.
  `presentedTime` was 0 for every drawable on the 1x machine, so on-glass times weren't measured
  there.
- Size, counted on each patch file without blank lines, comment lines and tests (test files, and
  `#[cfg(test)]` and the lines that declare the test module):

  ```sh
  awk '/^\+\+\+ /{f=$2; t=(f ~ /tests\.rs$/); i=0; next}
       /^\+/{l=substr($0,2); sub(/^[ \t]+/,"",l); if(t||i)next; if(l ~ /^mod tests \{/){i=1; next}
       if(l=="" || l ~ /^\/\// || l ~ /^#\[cfg\(test\)\]/ || l ~ /tests\.rs"\]$/ || l ~ /^mod tests;/)next; n++}
       END{print n}' rune-native-popup.patch
  ```

  The host, `rune-native-popup.patch`: 233 lines of code (321 added in all, `grep -c
  '^+[^+]\|^+$'`), of which about 35 are the watcher seam (`Moment`, `WATCH`, its calls and
  `owner_moved`). The measuring, `rune-native-popup-probe.patch`: 192 lines of code
  (266 added).

## What the prototype doesn't cover

- No input: the panel ignores the mouse and the popup root is inert in the window.
- Only macOS has panels. Elsewhere, and in a window with a compositor (`App::compositor`), the
  window draws the popups and their exits itself, clipped to the window.
- The panel uses the window's backing scale. A popup that crosses onto a display of another scale,
  several displays, Spaces and full screen are untested.
- A minimised, covered or occluded window draws no frames, so its panels don't either; a covered
  panel keeps what it showed. A window that is a nonactivating panel itself is untested.
- Opening several popups in one frame makes their panels one after another, each waiting for the
  GPU, so that frame stalls (3 panels: 46-52 ms at 2x).
- Re-attaching to a new native window applies to panels already shown (`panel.shown`); a hide
  that keeps the native window wasn't measured.
- What drawing a subtree on a second surface doesn't draw on a popup's surface (images, native
  surfaces, videos, `El::cache` layers, text drawn from outlines) isn't on the panel either.
- A title-bar drag by a person wasn't run; only programmatic moves were measured.
