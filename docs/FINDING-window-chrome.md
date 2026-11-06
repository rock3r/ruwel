# Finding: custom window chrome on Windows and Linux in Rune (issue #39)

## Conclusion

A Jewel-style title bar on Windows and Linux needs a small change to Rune, and one more change
for Windows Snap layouts. winit 0.30.13, which Rune uses, can already do most of the work, but
Rune does not pass it through.

- **What Rune does today.** A borderless window (`WindowOptions { borderless: true }`) with a
  `.window_drag()` bar can be dragged, double-clicked to maximise or restore, and closed with
  `Tx::close_window`. Nothing else works: Rune ignores `Tx::minimize` on a borderless window, has
  no maximise request, no way to resize from the window's edges, no window menu, and no way for
  the view to know whether the window is maximised.
- **`rune-window-chrome.patch`** (about 170 lines, plus tests) passes through what winit already
  has: resize from the edges, the window menu, maximise and restore, minimise, and the maximised
  state. With it, Ruwel can build Jewel's Linux title bar (`TitleBarOnLinux`) on X11 and Wayland,
  and a usable title bar on Windows.
- **Windows Snap layouts** (the layout picker that opens when the pointer rests on the maximise
  button in Windows 11) need Rune to answer `WM_NCHITTEST` with `HTMAXBUTTON`. Neither winit nor
  Rune does this. It needs a window subclass in Rune (proposed issue 3). It is not in the patch.
- **Jewel itself uses two models.** On Windows, JetBrains Runtime draws native caption buttons and
  Jewel only reserves space for them (`TitleBar.Windows.kt`). On Linux, the window is undecorated
  and Jewel draws its own close, maximise and minimise buttons and a 1 dp border
  (`TitleBar.Linux.kt`, `DecoratedWindow.kt`). Rune cannot get native caption buttons over its GPU
  surface, so Ruwel must draw its own on Windows too. That is a difference from Jewel. It must be
  recorded, with epic #4 as its owner, when the Windows title bar is built.

Nothing here was run on a Windows or Linux desktop. This machine is Linux without a display. Each
claim is marked:

- **[measured]**: built or run here (builds, unit tests, headless renders).
- **[source]**: read in the source of Rune `781e2b6`, winit 0.30.13 or Jewel (`master`).
- **[not verified]**: what I believe from the source and from platform documentation, but did not
  check on a real desktop.

## How Rune makes windows today

- `WindowOptions::attributes` (`crates/rune/src/windows.rs`) builds winit attributes. `borderless`
  maps to `with_decorations(false)`. No other platform attribute is set off macOS. [source]
- `Chrome` (`crates/rune/src/tooling.rs`) has three fields. All three only change macOS: transparent
  title bar, traffic light position, and "only `.window_drag()` regions drag". [source]
- `.window_drag()` works on every platform. A press there sets `TitlebarAction::Drag`, and the
  host calls `winit::Window::drag_window()` inside the same mouse-down event. A second press within
  the double-click interval sets `TitlebarAction::DoubleClick`; off macOS that toggles
  `set_maximized`. (`runtime/input/titlebar.rs`, `window/events.rs`, `window.rs`) [source]
- `Tx::close_window` closes the window. `Tx::minimize` returns early when
  `self.options.borderless` is true, on every platform (`window/shell_requests.rs`). So a
  borderless window cannot be minimised from a button the app draws. This is a bug for our use.
  [source]
- An app can reach the native window only through `App::on_window` and
  `WindowHandle::with_raw_handle`, which give the raw handle (HWND, X11 window id, Wayland
  surface). The `winit::Window` itself is private. [source]

## What winit 0.30.13 offers

| winit call | Windows | X11 | Wayland | Rune passes it through |
| --- | --- | --- | --- | --- |
| `with_decorations(false)` | keeps `WS_CAPTION`, `WS_SIZEBOX`, `WS_SYSMENU`; `WM_NCCALCSIZE` makes the client area cover the whole window; when maximised, clamps it to the monitor's work area | `_MOTIF_WM_HINTS` | asks for client-side mode through xdg-decoration when the compositor prefers server-side; draws no frame | yes (`borderless`) |
| `drag_window()` | `WM_NCLBUTTONDOWN` with `HTCAPTION` | `_NET_WM_MOVERESIZE` move | `xdg_toplevel.move` with the latest button serial | yes (`.window_drag()`) |
| `drag_resize_window(dir)` | `WM_NCLBUTTONDOWN` with `HTLEFT` … `HTBOTTOMRIGHT` | `_NET_WM_MOVERESIZE` size | `xdg_toplevel.resize` with the latest button serial | **no** |
| `show_window_menu(pos)` | `TrackPopupMenu` on the system menu | no-op | `xdg_toplevel.show_window_menu` (winit's doc says "unsupported"; the 0.30.13 code implements it) | **no** |
| `set_maximized`, `is_maximized` | yes | `_NET_WM_STATE` | yes | only for the double click; no read-out |
| `set_minimized` | yes | yes | yes | blocked for borderless |
| `WindowAttributesExtWindows::with_undecorated_shadow`, `with_corner_preference` | yes | – | – | **no** |
| `WM_NCHITTEST` (caption, maximise button, edges) | not handled; `DefWindowProc` answers | – | – | **no** |

All rows are [source], from `winit-0.30.13/src/window.rs` and `src/platform_impl/{windows,linux}`.

## Windows

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No native frame, content up to the edge | works: winit's `WM_NCCALCSIZE` [source] | same | – |
| Drag from empty bar space | works: `.window_drag()` [source] | same | – |
| Aero Snap by dragging to a screen edge, Win+Arrow keys | expected to work: the drag is a real `HTCAPTION` move and the window keeps `WS_CAPTION`, `WS_MAXIMIZEBOX` [not verified] | same | – |
| Double-click the bar to maximise or restore | works (Rune toggles `set_maximized`) [source] | same | – |
| Close button | works: `Tx::close_window` [source] | same | – |
| Minimise button | **no**: Rune ignores `Tx::minimize` on a borderless window [source] | works [source; not verified on Windows] | – |
| Maximise and restore button | **no** request exists | `Tx::toggle_maximize` [source; not verified on Windows] | – |
| Maximise or restore icon follows the OS (Win+Up, snap, double click) | **no** read-out | `Cx::window_maximized()`, updated on every resize [source; not verified on Windows] | – |
| Resize from the edges | **no**: winit does not handle `WM_NCHITTEST`, so `DefWindowProc` answers `HTCLIENT` over the whole window [not verified] | `.window_resize(WindowEdge)` strips start `HTLEFT` … `HTBOTTOMRIGHT` drags [source; not verified on Windows] | native hit testing (issue 3) would put the edges outside the content, as Windows 11 does |
| System menu on right-click and Alt+Space | Alt+Space: expected to work (`WS_SYSMENU`) [not verified]; right-click: **no** | right-click on empty bar space calls `show_window_menu` [source; not verified on Windows] | – |
| Snap layouts flyout on the maximise button (Windows 11) | **no** | **no** | `WM_NCHITTEST` → `HTMAXBUTTON` (issue 3) |
| Drop shadow and rounded corners | **unknown**: Rune does not set `with_undecorated_shadow`; Windows 11 may still round and shadow a window that keeps `WS_CAPTION` [not verified] | same | issue 4 |
| DPI | Rune lays out in points and redraws on `ScaleFactorChanged`; the bar is 40 dp at every scale [source] | same | the size of the resize border at each DPI is not measured |
| Caption buttons that look native | **no**: Jewel uses JetBrains Runtime's native buttons; Rune cannot draw native buttons over its wgpu surface [not verified] | Ruwel draws its own buttons | a recorded difference from Jewel |

Notes:

- winit's own comment says its undecorated shadow adds a dark 1 px line at the top of the window
  (`event_loop.rs`, `WM_NCCALCSIZE`). Check it before turning the shadow on. [source]
- With `HTMAXBUTTON`, Windows sends non-client mouse messages (`WM_NCMOUSEMOVE`,
  `WM_NCLBUTTONDOWN`) instead of client ones over that button. winit does not turn them into
  `CursorMoved` and `MouseInput`, so Rune must feed hover and press for that one button itself.
  Electron, Tauri and Windows App SDK apps have the same problem. [not verified]
- winit's `with_msg_hook` sees only messages that pass through the event loop's queue.
  `WM_NCHITTEST` is sent, not posted, so a hook cannot answer it. Rune needs a window subclass
  (`SetWindowSubclass`). [not verified]

## X11

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No frame | works: `_MOTIF_WM_HINTS` [source] | same | – |
| Drag from empty bar space | works: `_NET_WM_MOVERESIZE` [source] | same | window managers without EWMH are not covered |
| Double-click to maximise | works [source] | same | – |
| Close button | works [source] | same | – |
| Minimise button | **no** (Rune ignores it) [source] | works [source; not verified on X11] | – |
| Maximise and restore button, state read-out | **no** | `Tx::toggle_maximize`, `Cx::window_maximized()` [source; not verified on X11] | – |
| Resize from the edges | **no** | `.window_resize(WindowEdge)` → `_NET_WM_MOVERESIZE` size [source; not verified on X11] | – |
| Resize cursors | **no** diagonal cursors in `rune::Cursor` | `Cursor::WindowResize(edge)` → winit `NResize` … `SwResize` [source] | – |
| Window menu on right-click | **no** | **no**: winit's X11 `show_window_menu` is empty [source] | `_GTK_SHOW_WINDOW_MENU` works on Mutter, not a standard; **unknown** on other WMs |
| 1 dp border, active and inactive colours | the app draws it; `El::on_window_focus` gives the active state [source] | drop it while maximised with `Cx::window_maximized()` | – |
| Shadow, rounded corners | none; Jewel's Linux window has none either [source] | same | – |

## Wayland

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No frame | works: winit asks for client-side decorations and draws none [source]. GNOME has no server-side decorations; KDE gives them up when asked [not verified] | same | – |
| Drag from empty bar space | works: `xdg_toplevel.move` [source] | same | touch: winit has a TODO for touch serials, so a touch drag does not start [source] |
| Double-click to maximise | works [source] | same | – |
| Close button | works [source] | same | – |
| Minimise button | **no** (Rune ignores it) [source] | works [source; not verified on Wayland] | some compositors ignore `set_minimized` [not verified] |
| Maximise and restore button, state read-out | **no** | `Tx::toggle_maximize`, `Cx::window_maximized()` [source; not verified on Wayland] | – |
| Resize from the edges | **no** | `.window_resize(WindowEdge)` → `xdg_toplevel.resize` [source; not verified on Wayland] | – |
| Window menu on right-click | **no** | `xdg_toplevel.show_window_menu`, called inside the press so the serial is the press's [source; not verified on Wayland] | – |
| Tiled states (half-screen in GNOME, KDE tiling) | **no**: winit does not expose `xdg_toplevel` tiled states [source] | **no** | drop the border and corners when tiled (issue 5) |
| Shadow outside the window | **no**: winit sets the window geometry to the whole surface [source] | **no** | not needed for Jewel parity (Jewel draws none on Linux) |
| Window position | not available on Wayland (by design) | – | – |

## What `rune-window-chrome.patch` changes

The patch is in the repository root, next to `rune-on_focus_change.patch`. It applies on top of
that patch. `setup.sh` does not apply it. To try it:

```sh
./setup.sh
git -C vendor/rune apply ../../rune-window-chrome.patch
cd rune-intui && cargo run --example chrome_spike --features window-chrome-patch
```

Public API added to Rune:

```rust
pub enum WindowEdge { North, South, East, West, NorthEast, NorthWest, SouthEast, SouthWest }

impl El {
    /// Pressing this element resizes the window from `edge`, as a native border does.
    /// Shows the edge's resize cursor unless the element sets its own.
    pub fn window_resize(self, edge: WindowEdge) -> Self;
}
impl Tx {
    /// Maximise the window, or restore it when it is maximised (Windows and Linux).
    pub fn toggle_maximize(&mut self);
}
impl<S> Cx<S> {
    /// Whether the window is maximised; the view re-runs when it changes.
    pub fn window_maximized(&self) -> bool;
}
pub enum Cursor { /* … */ WindowResize(WindowEdge) }
pub enum TitlebarAction { Drag, DoubleClick, Resize(WindowEdge), WindowMenu }
```

Behaviour changes:

- A press on a `.window_resize()` element calls `drag_resize_window` inside the same mouse-down,
  as `.window_drag()` does for `drag_window`. X11 and Wayland need the button to still be down, and
  Wayland needs that press's serial.
- A secondary press on the empty space of a `.window_drag()` region (no handler of its own, no
  context menu above it) calls `show_window_menu` inside the press. On macOS winit does nothing.
- `Tx::minimize` minimises a borderless window on Windows and Linux. A borderless macOS window
  still ignores it.
- The host sets the maximised state on every `Resized` event. winit has no event for maximise
  itself, but every maximise and restore resizes the window.
- It adds two Rune unit tests in `runtime/tests/pointer_hit.rs`: resize edges, cursors and the
  window menu; and `toggle_maximize` with `Cx::window_maximized`. A changelog fragment is included,
  as Rune's rules ask. `scripts/file-size.sh` passes with the patch applied.

Known shortcuts in the patch, to fix in the real Rune PR:

- `window_maximized` and `maximize_request` are plain `Runtime` fields, next to `titlebar_inset`
  and `minimize_request`. Rune's rules ask for new state in the owning subsystem's struct.
- Adding variants to the public `TitlebarAction` and `Cursor` enums can break an app that matches
  on them. `Cursor` is `#[non_exhaustive]`; `TitlebarAction` is not.

## The prototype

`rune-intui/examples/chrome_spike.rs` opens a 640 × 360 window with Jewel's dark title bar
colours: a 40 dp bar, a centred title, minimise, maximise and close buttons on the right, and a
1 dp border that is dropped while the window is maximised, as in Jewel's `DecoratedWindow` on
Linux. The title dims when the window is inactive. On macOS it keeps the traffic lights.

- Without `--features window-chrome-patch` it builds against Rune as `setup.sh` leaves it. Drag,
  double-click and close work; the other buttons do nothing useful. This shows the gaps.
- With the feature and the patch applied, the buttons, resize edges (4 dp edges, 8 dp corners) and
  the window menu are wired up.

`rune-intui/tests/window_chrome.rs` checks, through Rune's public API, what the title bar relies
on: each resize edge asks for a resize from its own edge, shows its resize cursor unless it sets
its own, a button inside the bar keeps its press, a secondary press on empty bar space asks for the
window menu (but not on a button or on an element with its own context menu), and the view re-runs
when the window's maximised state changes. It runs only with `--features window-chrome-patch`,
because it needs the patched Rune.

The control glyphs are plain shapes and the button colours are a guess (the showcase's hover
colour and `#E81123` for close). They are not checked against Jewel's `IntUiTitleBarStyling`.

The prototype has no pixel parity check or visual regression test, and the two renders above are
not compared by any test. This is on purpose: it is a throwaway spike, not a Ruwel component, and
it will not ship. A parity check needs a title bar fixture in the oracle (`Main.kt`) and the harness
(`parity.rs`, `run_parity.sh`), which the coordinator owns and which other work is changing now. The sub-issue
of epic #4 that builds the real Windows and Linux title bar must add that fixture, its scenarios
(drag regions, control buttons, active and inactive) and its goldens, as `AGENTS.md` requires for
every component.

Build results on this Linux machine [measured]:

| Build | Result |
| --- | --- |
| `cargo build --example chrome_spike` (unpatched Rune) | builds, no warnings |
| `cargo build --example chrome_spike --features window-chrome-patch` (patched Rune) | builds, no warnings |
| `cargo test --features window-chrome-patch --test window_chrome` (patched Rune) | 4 passed |
| `cargo check -p rune --lib --tests` (patched Rune) | passes; the Rune tests type-check |
| `cargo test -p rune --lib -- pointer_hit` (patched Rune) | **not run**: the compiler was killed for lack of memory three times on this machine, also with one job and no debug info. Run it on a larger machine before filing the Rune PR. |
| `cargo test` in `rune-intui` (unpatched Rune) | passes; `window_chrome` is skipped without the feature |

Headless renders of the patched prototype at 2x, from
`cargo run --example chrome_spike --features window-chrome-patch -- --snap out.png --scene active --scale 2`
(Mesa's lavapipe Vulkan driver) [measured]. They show the layout only: the headless renderer
draws no OS window, so drag, resize, maximise and the menu are not exercised.

| Active window | Inactive window |
| --- | --- |
| ![Chrome spike, active](img/chrome-spike-active.png) | ![Chrome spike, inactive](img/chrome-spike-inactive.png) |

## Proposed Rune issues

The coordinator files these on anomalyco/rune after review. They are listed in the order Ruwel needs them.

### 1. Resize a borderless window from edges the app draws

- **Why Ruwel needs it.** Jewel's Linux window is undecorated and still resizes from its edges.
  A borderless Rune window cannot be resized with the pointer at all on Windows, X11 or Wayland.
- **API sketch.** `El::window_resize(WindowEdge)`, handled like `.window_drag()`: the press calls
  winit's `drag_resize_window` inside the mouse-down. It sets `Cursor::WindowResize(edge)` unless
  the element has a cursor. On macOS it does nothing.

### 2. Maximise, minimise and the maximised state for windows that draw their own title bar

- **Why Ruwel needs it.** Jewel's title bar has minimise and maximise or restore buttons, and the
  icon follows the window's state, however it changed (`DecoratedWindowState.isMaximized`). Rune
  ignores `Tx::minimize` on a borderless window and has no maximise request or read-out.
- **API sketch.** `Tx::toggle_maximize()` (or `Tx::set_maximized(bool)`), `Cx::window_maximized()
  -> bool`, updated on each resize. `Tx::minimize()` minimises borderless windows off macOS. Later,
  `Cx::window_state()` could also report full screen, and on Wayland the tiled edges (issue 5).

### 3. Native hit testing on Windows: caption, maximise button and resize border

- **Why Ruwel needs it.** Windows 11 shows Snap layouts only when `WM_NCHITTEST` answers
  `HTMAXBUTTON` over the maximise button. Answering `HTCAPTION` over the bar also gives native
  drag, double-click and right-click behaviour, and answering `HTLEFT` … `HTBOTTOMRIGHT` gives a
  resize border with the system's own size at every DPI. Jewel on Windows gets all of this from
  JetBrains Runtime.
- **API sketch.** `El::window_control(WindowControl::{Minimize, Maximize, Close})` marks a
  button. On Windows, Rune subclasses the window (`SetWindowSubclass`) and answers `WM_NCHITTEST`
  from the last frame's hit tree: `.window_drag()` empty space → `HTCAPTION`, a `Maximize` control →
  `HTMAXBUTTON`, the outer border (a `Chrome` setting such as `resize_border: f32`, default the
  system metric) → the edge codes, everything else → `HTCLIENT`. Rune turns `WM_NCMOUSEMOVE`,
  `WM_NCMOUSELEAVE` and `WM_NCLBUTTONDOWN` / `UP` over a control into hover and press for that
  element, so it still draws its states and runs `on_press`. Other platforms keep the behaviour of
  issues 1 and 2.

### 4. Windows frame options for borderless windows: shadow and corners

- **Why Ruwel needs it.** A Jewel window on Windows 11 has the system shadow and rounded corners.
  winit has `with_undecorated_shadow` and `with_corner_preference`, but Rune sets neither, and an
  app cannot set them through the raw handle without its own Win32 code.
- **API sketch.** A `WindowsWindowOptions` like `MacWindowOptions`: `.undecorated_shadow(bool)`,
  `.corner_preference(Round | RoundSmall | DoNotRound)`, applied in `try_create` and on
  recreation. Check winit's 1 px top line first (see the Windows notes).

### 5. Window menu on X11, and tiled states on Wayland

- **Why Ruwel needs it.** A native title bar opens the window menu on right-click. winit's X11
  `show_window_menu` is empty. On Wayland, a window tiled to half the screen should drop its border
  and corners as a maximised one does; winit does not report `xdg_toplevel` tiled states.
- **API sketch.** X11: send `_GTK_SHOW_WINDOW_MENU` when the window manager lists it in
  `_NET_SUPPORTED`, otherwise do nothing. This probably belongs in winit. Wayland: report the tiled
  edges through `Cx::window_state()` once winit exposes them. Lower priority than issues 1 to 4.

## Open questions

- Does Windows 11 round and shadow a winit undecorated window by default? Needs a Windows desktop.
- Size of the resize border Jewel's undecorated Linux window uses (JetBrains Runtime decides it).
  Needs a Linux desktop with Jewel running.
- Does KDE drop its server-side frame when winit asks for client-side mode? Needs KDE.
- Which caption button sizes and colours should Ruwel use on Windows, given that Jewel shows the
  native ones? This is a design decision for epic #4.
