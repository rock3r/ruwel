# Finding: custom window chrome in Rune on Windows, Linux and macOS (issues #39 and #71)

> **Status since Rune 8d5f8571 (2026-12-18).** This finding was measured on Rune `781e2b6`, which
> used winit 0.30.13. Rune 8d5f8571 has no winit: its windows come from Rune's own crates
> (`rune-window`, with `rune-x11`, `rune-wayland` and `rune-win32`). Every result below that names
> winit (a call, a bug, a source line such as `winit-0.30.13/...`, or "winit's X11
> `show_window_menu` is empty") describes winit at that revision. Whether `rune-window` behaves the
> same was not measured. A search of `rune-window`'s source finds methods named like some of
> winit's (`drag_window` and `drag_resize_window` in `win32/window.rs`, `with_undecorated_shadow`,
> `with_titlebar_buttons_hidden`, `set_document_edited`) and no `show_window_menu`. Read the winit
> rows as history, and measure again before you rely on one.

## Conclusion

A title bar that matches Int UI needs changes in Rune on every platform. winit 0.30.13, which Rune
uses, already does much of the work, but Rune does not pass it through. Issue #71 ran every claim of
this finding on a real desktop: Windows 11, GNOME (Mutter) on Wayland and on Xwayland, and macOS.
Later runs checked Linux again on a physical display at 100 %, 125 %, 133 %, 167 %, 200 % and 250 %,
and on KWin, Sway, Hyprland, xfwm4, Openbox and KWin on X11. Other runs checked Windows at 125 %,
150 % and 200 %, and windows that move between two monitors with different scales. The last runs
also found and fixed two drawing stalls that the patch itself caused on X11, and found the cause of
the Wayland stall in Mutter. A person then checked the input by hand, over RDP in a GNOME 50
remote-login session (Mutter, virtual monitor), with the fixed patch, on Wayland and on X11: resize
from every edge and corner, the resize cursors, double-click, Super+Up and Super+Down with the
pointer off the window, and Super+Left and Super+Right tiling. All of them worked. Right-click on
the title bar opened Mutter's window menu on Wayland and nothing on X11, as expected from winit's
empty X11 `show_window_menu`. On X11 the close button was never left cut off after Super+Up or
Super+Down.

- **Rune today.** A borderless window (`WindowOptions { borderless: true }`) with a `.window_drag()`
  bar can be dragged, double-clicked to maximise and restore, and closed. Nothing else works: Rune
  ignores `Tx::minimize` on a borderless window, and it has no maximise request, no resize from the
  edges, no window menu, and no read-out of the maximised state. Measured on all three Windows and
  Linux back ends.
- **`rune-window-chrome.patch`** passes through what winit already has: resize from the edges, the
  window menu, maximise and restore, minimise, and the maximised state. It works on Windows 11, on
  Wayland (Mutter, KWin, Sway) and on X11 (Mutter, xfwm4, Openbox, KWin). Details are in the
  platform sections. Sway has no maximise, minimise or window menu, so those buttons do nothing
  there. Hyprland reports every window as maximised and tiled, and ignores move, resize and
  minimise requests, so almost none of the app's own controls work there. The first
  version of the patch made Rune stop drawing on X11 in two cases. The patch now fixes both (see
  "Two X11 drawing stalls in the patch, now fixed" under X11).
- **Windows can keep its native caption buttons.** A window whose content reaches the top edge can
  keep Windows' own minimise, maximise and close buttons and the Snap layouts flyout over a wgpu
  surface. The surface must be transparent under the buttons. This was measured with a test program,
  at 100 %, 125 %, 150 % and 200 %. It was not run inside Rune. So Rune should give apps the native buttons on Windows
  ([anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311)), instead of making them draw their own.
- **GNOME has no native buttons for this kind of window.** Mutter offers no server-side
  decorations, so the app must draw its own buttons, as GTK4 apps do. Ruwel draws them on Linux.
  KWin drops its own frame when winit asks for client-side mode. Sway does not while a window is
  tiled: it draws its own title bar above the app's bar ([anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313)). Hyprland also
  answers with server-side mode, but draws only a 2 px border.
- **macOS keeps the native traffic lights** in Ruwel's transparent title bar mode. The
  window's represented file (the proxy icon next to the title) is not reachable through Rune, and it
  cannot show at all while Rune hides the title ([anomalyco/rune#314](https://github.com/anomalyco/rune/issues/314)). When an app sets the file
  through AppKit, a titled Rune window shows AppKit's path menu from the proxy icon, as a plain
  AppKit window does. In full screen, the menu bar hides, and AppKit places the traffic lights
  in its own title bar, which covers the top of the app's bar on hover. Rune does this native style
  today. It cannot do IntelliJ's style, where the buttons stay inside the app's own bar. Ruwel needs
  both styles, chosen per window ([proposal 7](#7-full-screen-title-bar-on-macos-native-and-intellij-like)).
- **Popups past the window edge work only as overlays today.** A Rune overlay placed at an
  element's screen rectangle extends past the window and follows window moves on Windows 11, macOS
  and X11, but it belongs to no window and has no anchor placement or dismissal. On GNOME Wayland
  it cannot show at all ([proposal 8](#8-popups-anchored-to-an-element-dropdowns-rich-tooltips-menus)).
- **Two Rune bugs showed up during the measurements.** A touch drag on the title bar never starts,
  because Rune's touch path never asks for a drag. On Windows, a maximised window that moves to a
  monitor with another scale draws at the wrong size, because Rune applies the scale change twice.
  The second bug is also in Rune without the patch, and a 2-line change fixes it at 125 %, 150 % and
  200 %. Both are below, in "Rune bugs found while measuring".
- **The Wayland redraw stall is a Mutter bug, not a Rune bug.** It happened only under Mutter's
  headless virtual monitor, and not on a physical display, on KWin, on Sway or on xfwm4. Mutter
  holds back a commit that carries a target time, and on an output without vsync timing it
  schedules the next update about 16 hours ahead (see "Notes on the spike").

**How JetBrains Runtime does it on Windows** [source], read in JetBrains Runtime (JBR) at commit
`bca6c8a613c3`. JBR does not keep Windows' native caption buttons. It paints its own:

- It removes the caption in `WM_NCCALCSIZE` (`awt_Frame.cpp:1994-2035`).
- It answers `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE` over the buttons it paints
  (`awt_Frame.cpp:1937-1992`).
- It draws the buttons with GDI+ into a layered, click-through child window
  (`jbr_CustomTitleBarControls.cpp:407-545`). This includes the Windows 11 red close hover
  (`0xFFC42B1C`, lines 44-62).
- It never calls `DwmDefWindowProc` or `DwmExtendFrameIntoClientArea`.
- While the window is maximised, its `WM_NCCALCSIZE` moves the client top down by the frame inset.
  So the app does not move its bar.
- It finds app controls in the bar for each mouse event (`Component.java:10559-10567`, and
  `forceHitTest` in `Window.java:3988-3994`).

So Jewel on Windows shows JBR's painted buttons. [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311), native buttons over the GPU
surface, is therefore more native than JBR. Pixel parity with Jewel would instead mean painting
buttons like JBR's. Which of the two Ruwel wants on Windows is a design decision for epic #4. On
Linux, Jewel draws its own buttons and a 1 dp border (`TitleBar.Linux.kt`, `DecoratedWindow.kt`)
[source].

## How each claim is marked

Everything in this finding was measured on a real desktop or build machine, unless it is tagged
**[source]**:

- **No tag**: measured. Each platform section names its set-up from the table below. The text says
  what was run and what was seen.
- **[source]**: read in the source of Rune `781e2b6`, winit 0.30.13 (and 0.31.0-beta.4 where
  named), wgpu 30.0.1, Jewel (`master`), Mutter 50.1, Mesa 26.0.8, libxcb 1.17.0 or Xwayland
  24.1.10.

What could not be measured is not stated as a fact. A detail that was not checked is marked in
place. What cannot be measured with the machines and tools we have is in "Not tested" at the end,
with the reason.

### Where the measurements were made

| Tag | Machine and set-up | How input and state were read |
| --- | --- | --- |
| **Windows** | Windows 11 Pro build 26300 (`ver` 10.0.26300.9818). Two displays: 2560 × 1440 at 100 % (96 DPI, taskbar 48 px, primary), and to its left 3840 × 2160 at 200 % (192 DPI, taskbar 96 px). The first run reached only the 100 % display. A second run used both, without changing any scale setting. A third run set the 200 % display to 150 % and 125 % for the test, then set it back to 200 % and read it back. NVIDIA GeForce RTX 3080 Ti, DX12. Rust stable 1.99.1. Ruwel `e164815` (third run: `56c234f`), Rune `781e2b6` from `./setup.sh`, winit 0.30.13, wgpu 30.0.1. For one check, winit 0.31.0-beta.4. | A PowerShell agent on the interactive desktop: `CopyFromScreen` for screenshots, `mouse_event` and `keybd_event` for input, and `SendMessage(WM_NCHITTEST)`, `GetWindowRect`, `GetClientRect`, `GetWindowLongPtr`, `IsZoomed`, `IsIconic` and `DwmGetWindowAttribute` for state. In the second run, also `GetDpiForMonitor` and `GetSystemMetricsForDpi`, and every click and key press went only to the test window: the agent checked the window under the pointer and the foreground window first. All coordinates are physical pixels. |
| **Wayland** | Ubuntu 26.04.1, kernel 7.0.0-43, Intel UHD 630 with Mesa 26.0.8 (Vulkan). A separate headless GNOME Shell 50.1 / Mutter 50.1 (`gnome-shell --wayland --headless --virtual-monitor 1600x1000`, vanilla GNOME mode, scale 1). Rune `781e2b6`, winit 0.30.13. | Synthetic pointer, keyboard and touchscreen events from Clutter virtual devices inside that compositor. Mutter's own window state through `org.gnome.Shell.Eval`. Every Wayland request in `WAYLAND_DEBUG=1` logs. Screenshots with `Shell.Screenshot`. |
| **X11** | Xwayland under the same headless Mutter 50.1, with Mutter as the X11 window manager. It is not a native X11 window manager. | The same input and screenshots, plus `xprop` and `XFixesGetCursorImage`. |
| **Physical display** | The owner's real GNOME session on the same machine. Ubuntu 26.04.1, GNOME Shell / Mutter 50.1 in Ubuntu mode, with the Tiling Assistant extension (version 54) enabled. Mesa 26.0.8, Xwayland 24.1.10. One portable 16" display on DP-2, 2560 × 1440 at 59.998 Hz. Scale 133 % (Mutter's own choice). For the tests, 100 %, 125 %, 167 %, 200 % and 250 %, each set without `--persistent` and then restored to 133 %. The display state read back after the restore was identical to the state saved before. The same Rune and winit, both builds. | No pointer or keyboard input. A test-only timer in the spike called `Tx::toggle_maximize` every 4 s. On X11, Mutter got `_NET_WM_STATE` client messages for the test window. `WAYLAND_DEBUG=1` logs, the spike's own frame log, `xprop`, and window-only `xwd` captures on X11. No Wayland screenshots. |
| **KWin** | The same machine. KWin 6.6.6 (`kwin_wayland --virtual`, 1600 × 1000, scale 1), with its own runtime directory and D-Bus session, and without the Plasma shell. | KWin's fake input, KWin scripts for window state, maximise and quick tile, and KWin's screenshot API. `WAYLAND_DEBUG=1`, and a small probe window that prints the decoded states of each `configure`. |
| **Sway** | The same machine. Sway 1.11 with wlroots 0.19.2, headless back end, one 1600 × 1000 output, no bar. | A virtual pointer (`zwlr_virtual_pointer_v1`), `swaymsg` for commands and window state, and screen copies (`zwlr_screencopy_manager_v1`). `WAYLAND_DEBUG=1` and the same probe window. |
| **xfwm4** | The same machine. xfwm4 4.20.0 with its compositor off, on Xvfb 21.1.22 (1600 × 1000). Mesa drew through its software path. | XTest on that Xvfb display only, `xprop`, `xwininfo`, cursor names from `XFixesGetCursorImage`, and screenshots of the Xvfb root. |
| **Hyprland** | The same machine. Hyprland 0.53.3 (aquamarine 0.10.0), nested in a headless KWin (`kwin_wayland --virtual`), with its own D-Bus session. One 1600 × 1000 output at scale 1, animations off, dwindle layout, its own XWayland. The fixed patch, from Ruwel `ccbbc06`. | A virtual pointer (`zwlr_virtual_pointer_v1`), `hyprctl dispatch` for commands and `hyprctl clients -j` for window state, and screen copies (`zwlr_screencopy_manager_v1`). `WAYLAND_DEBUG=1` and the same probe window. On XWayland, `xprop`, `xwininfo` and cursor names from `XFixesGetCursorImage`. |
| **Openbox and KWin X11** | The same machine. Openbox 3.6.1 and KWin 6.6.4 (`kwin_x11`, compositing off), each on its own Xvfb (1600 × 1000) with its own D-Bus session. Xvfb has no DRI3, so Mesa drew with lavapipe. The fixed patch, from Ruwel `ccbbc06`. | XTest on that Xvfb display only, `xprop`, `xwininfo`, cursor names from `XFixesGetCursorImage`, `XGetImage` screenshots, and KWin scripts for KWin's own window actions. |
| **macOS** | macOS 27.2 (build 26B123). Rune `781e2b6` from `./setup.sh`, winit 0.30.13. | A scratch crate that depends on `vendor/rune` and `objc2`. Synthetic events through `CGEventPost`. Window frames through `CGWindowListCopyWindowInfo`. For the path menu, also a plain AppKit window as the control, `CGEventPostToPid`, the accessibility (AX) API and AWT Robot (JDK 25). Before each event, the test checked that the test app was in front and that its window was the topmost window at the point. For full screen, the test set `AXFullScreen` through the AX API and read the buttons' frames through AX. For the size animation, Rune's own headless trace with a virtual clock. Full screen was measured on the built-in display, 1728 × 1117 pt with a camera notch, with "Automatically hide and show the menu bar" set to "In full screen". The Jewel app for full screen used Jewel 0.42.0-263.7307.200 on JetBrains Runtime 25 (`jbrsdk_jcef-25.0.3-b329.124`). |
| **Linux build** | The Linux machine without a display used for issue #39, with Mesa's lavapipe Vulkan driver. | Builds, unit tests and headless renders only. |

## How Rune makes windows today

- `WindowOptions::attributes` (`crates/rune/src/windows.rs`) builds winit attributes. `borderless`
  maps to `with_decorations(false)`. No other platform attribute is set off macOS. [source]
- `Chrome` (`crates/rune/src/tooling.rs`) has three fields. All three only change macOS: transparent
  title bar, traffic light position, and "only `.window_drag()` regions drag". [source]
- `.window_drag()` works on every platform. A press there sets `TitlebarAction::Drag`, and the host
  calls `winit::Window::drag_window()` inside the same mouse-down event. A second press within the
  double-click interval sets `TitlebarAction::DoubleClick`. Off macOS that toggles `set_maximized`.
  (`runtime/input/titlebar.rs`, `window/events.rs`, `window.rs`) [source]
- `Tx::minimize` returns early when `self.options.borderless` is true, on every platform
  (`window/shell_requests.rs`). [source] Measured: clicking the spike's minimise button does nothing
  on Windows, Wayland and X11.
- Rune's touch path (`window.rs::touch` → `Runtime::touch`) never sets a `TitlebarAction`, so it
  never calls `drag_window()` for a finger. [source]
- An app can reach the native window only through `App::on_window` and
  `WindowHandle::with_raw_handle`, which give the raw handle (HWND, X11 window id, Wayland surface,
  AppKit `NSView`). The `winit::Window` itself is private. [source] Measured on macOS: an app can get
  the `NSWindow` this way and call AppKit on it.
- On Windows, Rune creates its wgpu instance with `Dx12SwapchainKind::DxgiFromVisual`
  (`render.rs`, `new_wgpu_instance`). `WindowOptions::transparent` selects a non-opaque alpha mode
  (`window.rs`). Rune's overlay windows already use `with_no_redirection_bitmap(true)`
  (`overlay.rs`). [source] These three are what native caption buttons need (see Windows).

## What winit 0.30.13 offers

| winit call | Windows | X11 | Wayland | Rune passes it through |
| --- | --- | --- | --- | --- |
| `with_decorations(false)` | keeps `WS_CAPTION`, `WS_SIZEBOX`, `WS_SYSMENU`; `WM_NCCALCSIZE` makes the client area cover the whole window; when maximised, clamps it to the monitor's work area | `_MOTIF_WM_HINTS` | asks for client-side mode through xdg-decoration when the compositor prefers server-side; draws no frame | yes (`borderless`) |
| `drag_window()` | `WM_NCLBUTTONDOWN` with `HTCAPTION` | `_NET_WM_MOVERESIZE` move | `xdg_toplevel.move` with the latest button serial | yes (`.window_drag()`) |
| `drag_resize_window(dir)` | `WM_NCLBUTTONDOWN` with `HTLEFT` … `HTBOTTOMRIGHT` | `_NET_WM_MOVERESIZE` size | `xdg_toplevel.resize` with the latest button serial | **no** |
| `show_window_menu(pos)` | `TrackPopupMenu` on the system menu | empty function (`x11/window.rs:1666`) | `xdg_toplevel.show_window_menu` (winit's doc says "unsupported"; the 0.30.13 code implements it) | **no** |
| `set_maximized`, `is_maximized` | yes | `_NET_WM_STATE` | yes | only for the double click; no read-out |
| `set_minimized` | yes | yes | yes | blocked for borderless |
| `WindowAttributesExtWindows::with_undecorated_shadow`, `with_corner_preference` | yes | – | – | **no** |
| `WindowExtMacOS::set_document_edited` | – | – | – | **no** (the winit window is private) |
| `WM_NCHITTEST` (caption, maximise button, edges) | not handled; `DefWindowProc` answers | – | – | **no** |
| `with_msg_hook` | runs on each `MSG` from `PeekMessageW` and returns only "handled", with no `LRESULT` | – | – | – |
| tiled states | – | no code for `_GTK_EDGE_CONSTRAINTS` | `configure.is_tiled()` used only inside winit, no public API | **no** |
| touch and window requests | – | – | `drag_window`, `drag_resize_window` and `show_window_menu` use `latest_button_serial()`, with `TODO(kchibisov) handle touch serials` (`wayland/window/state.rs`) | – |

All rows are [source], from `winit-0.30.13/src/window.rs`, `src/platform/macos.rs` and
`src/platform_impl/{windows,linux}`. winit has no `representedURL` or `representedFilename`
anywhere (grep). [source]

## Windows

Every row below was run on the **Windows** set-up with `rune-intui/examples/chrome_spike.rs`,
unpatched (`cargo +stable build --release --example chrome_spike`) and patched
(`git apply ../../rune-window-chrome.patch` in `vendor/rune`, then the same build with
`--features window-chrome-patch`). Both build. The unpatched build has one `dead_code` warning in
Rune. These rows are at 100 %. The results at 125 %, 150 % and 200 %, and after a move to the other
monitor, are in "Display scale and moving between monitors", below.

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No native frame, content up to the edge | works (window rect = client rect = DWM frame bounds = 640 × 400; the first pixel inside is the app's border `#43454A`, the pixel outside is the backdrop) | – | – |
| Window style | `0x16CF0000`: `WS_CAPTION`, `WS_THICKFRAME`, `WS_SYSMENU`, `WS_MINIMIZEBOX`, `WS_MAXIMIZEBOX` are kept (`GetWindowLongPtr(GWL_STYLE)`) | – | – |
| Maximised size | the client is clamped to the work area: window rect −8,−8 2576 × 1408, client 2560 × 1392 at 0,0 | client 2560 × 1392 after the maximise button | – |
| Drag from empty bar space | works: the window moved by exactly the drag (80,80 → 280,280); a drag in the body did not move it | works (300,200 → 400,300) | – |
| Aero Snap by dragging to a screen edge | works: snapped to 0,0 1280 × 1392 at the left edge, and Snap Assist opened | works at the right edge (1280,0 1280 × 1392) | – |
| Win+Arrow keys | Win+Up maximised (`IsZoomed`), Win+Down restored, Win+Left snapped left, Win+Down from restored minimised (`IsIconic`). The OS minimises a borderless window; only Rune's `Tx::minimize` is blocked. | Win+Up maximised and Win+Down restored | – |
| Double-click the bar | maximised, then restored to the same rect | same | – |
| Close button | the window and the process ended | same | – |
| Minimise button | **no**: `IsIconic` stayed false | works: `IsIconic` true | – |
| Maximise and restore button | **no**: the window did not change; only the app's own guess flipped the icon to "restore" | works: maximised (client 2560 × 1392), then back to 640 × 400 | – |
| Icon follows the OS state | **no** read-out | `Cx::window_maximized()`: "restore" glyph after the button and after Win+Up; "maximise" glyph after restore and after Win+Down; a snapped half-screen window is not maximised and keeps the "maximise" glyph | – |
| Resize from the edges | **no**: `WM_NCHITTEST` answered `HTCLIENT` at all 17 points tested inside the window (corners, 0–5 px from each edge, bar, body); drags from the edge pixels did not resize | `.window_resize(WindowEdge)` works from all four edges and the SE and NW corners (W 640 → 740 wide; S 400 → 450 high; and so on); a drag 6 px from the edge did nothing; `WM_NCHITTEST` still answers `HTCLIENT`, because the strips are inside the content | native hit testing ([anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311)) |
| Resize border of a normal decorated window | `HTLEFT` on the 8 px left of the visible content (7 px invisible border + 1 px), `HTNOWHERE` beyond; `DWMWA_EXTENDED_FRAME_BOUNDS` puts the visible edge 7 px inside the window rect (at 100 % only) | – | – |
| System menu, Alt+Space | `WM_SYSCOMMAND SC_KEYMENU` and a posted `WM_SYSKEYDOWN` space (what Alt+Space sends) opened the system menu: Restore, Move, Size, Minimise, Maximise, Close; Minimise from it worked | – | – |
| System menu, right-click on the bar | **no**: nothing opened | opened at the pointer on empty bar space; no menu on the maximise button | – |
| Snap layouts flyout | **no** after 2.5 s hover: `WM_NCHITTEST` answers `HTCLIENT` there | **no** | [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311) |
| Drop shadow and rounded corners | none: square corners, no shadow, no system border (pixel columns across each edge over a white and a black window, with `ncprobe hook`, below) | – | [anomalyco/rune#312](https://github.com/anomalyco/rune/issues/312) |
| Native caption buttons | not possible with a borderless window | not in the patch | [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311): measured to work with a test program, below |

### Notes

- **winit's undecorated shadow.** With `with_undecorated_shadow(true)` alone, Windows 11 draws a
  soft shadow (about 12 px), rounded corners and a 1 px system border. Adding
  `with_corner_preference(Round)` changes nothing visible (`ncprobe hook` over a white and a black window). winit's comment in
  `WM_NCCALCSIZE` says this mode adds a dark 1 px line
  at the top [source]. That line is not visible on Windows 11: row 0 has the same colour as the
  1 px system border on the other sides (`#2F2F2F` over black, `#B7B7B7` / `#AEAEAE` over white,
  active and inactive alike). The 1 px offset itself is real: the client starts at window y + 1,
  row 0 answers `HTTOP`, and the client's bottom row lies outside the window
  (`ClientToScreen`, `WM_NCHITTEST`, pixel rows). At 200 %, the system border is 2 px, but the
  client offset stays 1 px. So the border also covers the client's top row.
- **winit places a restored window wrongly on Win+Shift+Arrow.** This is a winit bug, not a Rune
  bug: a plain winit window does the same. Moving the spike from 200 % to 100 % left it at
  −320,201, across the boundary between the two monitors. A plain winit window went to −400,201,
  while Windows suggested 561,201. The moves back were not consistent: one left a 440 × 200 px
  window, and one left the window at 192 DPI on the 100 % monitor. The cause, read in winit 0.30.13
  (`event_loop.rs`, `WM_DPICHANGED`) [source]: winit calls `MonitorFromWindow` while the window is
  still on the old monitor, then moves the rectangle that Windows suggested back to that monitor's
  edge. A drag by the bar between the monitors works.
- **winit 0.31.0-beta.4 fixes the Win+Shift+Arrow placement.** The same plain winit program, built
  with 0.30.13 and with 0.31.0-beta.4, was moved from the 200 %, 150 % and 125 % display to the
  100 % display and back. Windows suggested 561,201 each time. 0.30.13 put the window at −400,201,
  across the boundary, at every scale. 0.31.0-beta.4 put it at 561,201, and on the way back at the
  place Windows suggested. 0.30.13 is the newest 0.30 release. Read in source
  (`winit-win32-0.31.0-beta.4/src/event_loop.rs`) [source]: on Windows 11 (build 22000 and later)
  the handler uses Windows' rectangle as it is, and keeps the old adjustment only for Windows 10.
  0.31 is a beta with a different API (`Box<dyn Window>`, `can_create_surfaces`,
  `SurfaceResized`), so Rune cannot take it as a drop-in update. This is inferred from the API; it
  was not tried in Rune.
- **A decorated window whose caption the app removes grows on every move to another scale.** The
  `ncprobe native` window's client went from 1600 × 958 at 200 % to 800 × 510 at 100 % (800 × 479
  expected), then to 1600 × 1078 back at 200 %: one caption height more on each move. The cause,
  read in winit [source]: its `WM_DPICHANGED` handler adds the caption height that `adjust_rect`
  expects, but the subclass removed the caption in `WM_NCCALCSIZE`. [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311) must
  handle this.
- **A message hook cannot answer `WM_NCHITTEST`.** After 40 pointer moves and a click, winit's
  `with_msg_hook` had seen `WM_MOUSEMOVE` 45 times and `WM_NCHITTEST` 0 times. A `SetWindowSubclass`
  subclass on the same window saw `WM_NCHITTEST` 47 times (`ncprobe hook`). Rune
  needs a window subclass.
- **Over an `HTMAXBUTTON` area, the app gets no client mouse events.** The subclass saw
  `WM_NCMOUSEMOVE`, `WM_NCLBUTTONDOWN` and `WM_NCLBUTTONUP` with `wParam = HTMAXBUTTON`, and no
  `WM_MOUSEMOVE`. winit sent `CursorLeft` when the pointer entered the area, then no `CursorMoved`
  or `MouseInput` while it stayed there (`ncprobe htmax`). Windows still showed
  the Snap layouts flyout after a hover, and the release maximised the window.
- **A fallback for borderless windows.** If Rune keeps borderless windows on Windows, it can answer
  `WM_NCHITTEST` with `HTMAXBUTTON` over an app-drawn maximise button. This opens the Snap layouts
  flyout. But Windows then sends only non-client mouse messages over that button, so Rune would
  have to turn them into hover and press itself.

### Native caption buttons over a wgpu surface

**A window whose content reaches the top can keep Windows' native buttons over a wgpu (DX12)
surface, if the surface is transparent under the buttons.**

The test program is `ncprobe`, about 300 lines on winit 0.30.13 and wgpu 30.0.1. It is not in this
repository. Its `native` mode creates a decorated winit window and adds a `SetWindowSubclass`
subclass:

- `DwmDefWindowProc` gets every message first. If it handles the message, the subclass returns its
  result.
- `WM_NCCALCSIZE`: call the default, then put the top of the client rectangle back at the window top.
  This removes the caption. The side and bottom borders stay non-client.
- `DwmExtendFrameIntoClientArea` with a 40 px top margin, set on `WM_ACTIVATE` and `WM_SIZE`.
- `WM_NCHITTEST`: the default answer if it is not `HTCLIENT`. Otherwise `HTTOP` for the top 6 px and
  `HTCAPTION` for the rest of the 40 px bar.

The program draws a 40 px bar and a green body with wgpu. What showed under the bar:

| Surface | Native buttons visible |
| --- | --- |
| wgpu, `DxgiFromHwnd`, opaque (wgpu's default) | **no**: DWM draws the buttons *behind* the client content, so the bar covers them |
| nothing painted | **no**: the unpainted redirection surface is white |
| wgpu, `DxgiFromVisual`, `PreMultiplied`, bar alpha 0, redirection bitmap kept | **no**: the redirection surface under the visual is white |
| GDI, bar filled with `BLACK_BRUSH` | yes |
| wgpu, `DxgiFromVisual`, `PreMultiplied`, bar alpha 0, `with_no_redirection_bitmap(true)` | **yes** |
| the same, plus `DWMWA_USE_IMMERSIVE_DARK_MODE` and `DWMWA_CAPTION_COLOR` = `#2B2D30` | **yes**, white glyphs on a `#2B2D30` frame |

All rows come from screenshots and `WM_NCHITTEST`. Even when the buttons were hidden by
the bar, `DwmDefWindowProc` answered `HTCLOSE`, `HTMAXBUTTON` and `HTMINBUTTON` over them, and the
Snap layouts flyout opened on hover.

| Opaque wgpu surface: the bar hides the buttons | Transparent surface, no redirection bitmap, dark caption colour |
| --- | --- |
| ![Opaque wgpu bar over the native buttons](img/chrome-windows-opaque-surface.png) | ![Native minimise, maximise and close buttons over a wgpu window](img/chrome-windows-native-buttons.png) |

The visible native buttons (last row of the table) behave as on any window:

| Action | Result |
| --- | --- |
| Hover minimise | highlight and the "Minimise" tooltip |
| Hover close | the "Close" tooltip and the red highlight `#C42B1C` after a gradual move; a single synthetic jump from the content only flashes it (see "An opaque bar with a hole under the buttons") |
| Hover maximise | highlight and the Snap layouts flyout |
| Press minimise, move away, release | pressed state, then cancelled: not minimised |
| Click minimise, maximise, restore, close | minimised; maximised (the glyph changes to restore); restored to 300,200; closed |
| Hover restore while maximised | highlight and the Snap layouts flyout |

Not run in this mode, because it needs [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311) to exist first: native buttons inside a
Rune window, resize from the borders, and resize performance with a transparent DirectComposition
surface. In the screenshots of this mode, the window's top corners were round. Its shadow was not
checked.

**The app must move its bar while maximised, by the frame inset for the window's DPI.** A
maximised window's top edge is off screen by that inset: 8 px at 100 %, 9 px at 125 %, 11 px at 150 % and 13 px at 200 %. In a
first version, the client top stayed 8 px below the window top when maximised, so the whole bar was
on screen. DWM still drew the buttons, but `DwmDefWindowProc` stopped answering hit tests (all
`HTCAPTION`), so the buttons did nothing. A 48 px frame margin did not help. Leaving the client top
at the window top fixed it: `HTMAXBUTTON` on y = 0–25, and all buttons work. The same happened at
200 %. So the app must lay out its bar lower by the inset while the window is maximised. It needs
the maximised state for that ([anomalyco/rune#310](https://github.com/anomalyco/rune/issues/310)). It must also extend the DWM frame by the same
inset (see below).

### An opaque bar with a hole under the buttons

**The bar does not need to be transparent. An opaque bar with a transparent hole under the buttons
works at 100 % and 200 %. While maximised, the hole must move down by the frame inset, because
`DWMWA_CAPTION_BUTTON_BOUNDS` ignores the inset.**

Run on the **Windows** set-up, on both displays, with no setting changed. `ncprobe` drew an opaque
40 dp bar, with alpha 0 only inside the rectangle that `DWMWA_CAPTION_BUTTON_BOUNDS` returned,
read again on every frame. A lime window behind the test window showed any see-through pixel.
Screen coordinates:

| State | Buttons, by hit test | Hole from the raw bounds | Hole moved down by the inset | See-through pixels outside the hole |
| --- | --- | --- | --- | --- |
| 100 %, restored | x 969–1108, y 201–230 | x 963–1107, y 201–229 | – (only when maximised) | 0 |
| 100 %, maximised | x 2419–2559, y 0–28 | y 0–21: rows 22–28 of the buttons are under the bar | y 0–29 | 0 |
| 200 %, restored | x −1666…−1387, y 301–357 | x −1678…−1388, y 300–356 | – (only when maximised) | 0 |
| 200 %, maximised | x −281…−1, y 0–55 | y 0–43: rows 44–55 of the buttons are under the bar | y 0–56 | 0 |

- While maximised, `DWMWA_CAPTION_BUTTON_BOUNDS` returns y 0–30 (100 %) and y 0–57 (200 %) from
  the window top, as when restored. The window top is then 8 or 13 px above the screen, but DWM
  draws and hit-tests the buttons from screen y 0. Moving the rectangle down by the frame inset
  fixes it.
- The bounds reach 6 px (100 %) or 12 px (200 %) further left than the minimise hit area. That
  strip shows the caption colour, so it is not visible when the bar has the caption colour.
- Through the hole, at both scales, the buttons behaved as under the transparent bar: hover, press
  and cancel, minimise, maximise, restore, close, and the Snap layouts flyout over maximise and
  restore.

**The red close hover needs nothing from the app.** After a single synthetic jump of the pointer
from the content onto the close button, the button flashed red and faded back within about 200 ms.
There was no steady red in 24 of 24 tries. After a gradual move (20 steps, 15 ms apart), the red
`#C42B1C` stayed in 24 of 24 tries. The opaque bar with a hole and the fully transparent bar gave
the same numbers, at 100 % and 200 %, so the pixels under the button do not matter. Earlier runs
found the same with other window settings (caption colour, dark mode, passing the non-client mouse
messages on). Notepad and a WinForms window show the red even after a single jump. Believed, from
an earlier message log: Windows ends the hover on the first non-client move that comes from the
client area, because `WM_NCCALCSIZE` gave the caption to the client. A real mouse sends many moves,
so a user sees the red hover.

### Display scale and moving between monitors

Run on the **Windows** set-up, on both displays, with the patched `chrome_spike` and with
`ncprobe`. For this run, `ncprobe` scales its bar (40 dp), its button width (46 dp) and its top
resize band (6 dp) with `GetDpiForWindow`, and reads the maximised inset from
`GetSystemMetricsForDpi`.

**Everything that works at 100 % also works at 125 %, 150 % and 200 %. The maximised frame inset
is 9 px at 125 %, 11 px at 150 % and 13 px at 200 %, not 8 px scaled, so an app must read it from
the system.** The inset is
`GetSystemMetricsForDpi(SM_CYSIZEFRAME) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER)` for the
window's DPI (4 + 4, 4 + 5, 5 + 6 and 5 + 8). A drag by the bar to the other monitor works in both
directions. Win+Shift+Arrow does not: a maximised Rune window then draws at the wrong size
([anomalyco/rune#316](https://github.com/anomalyco/rune/issues/316), with or without the patch), and a restored window lands across the two monitors
(a winit 0.30.13 bug, see Notes).

The 125 % and 150 % runs changed the scale of the 200 % display only. A separate controller process
set it through `DisplayConfigSetDeviceInfo` (the call the Settings app uses; Microsoft does not
document it), and set it back to 200 % in a `finally` block. After the runs it read back 200 %
(192 DPI) and the same work area as before, and the per-monitor registry key was identical.

Rune borderless window (patched spike):

| Feature | 100 % | 125 % | 150 % | 200 % | After a move to the other monitor |
| --- | --- | --- | --- | --- | --- |
| Layout in dp | 640 × 400 px, bar 40 px | 800 × 500 px, text sharp | 960 × 600 px, text sharp | 1280 × 800 px, bar 80 px, text sharp | after a drag by the bar: 640 × 400 px at 96 DPI, and back to the size for 120, 144 or 192 DPI; text sharp both ways; the grab point keeps its dp offset |
| `WM_NCHITTEST` | `HTCLIENT` everywhere | the same | the same | the same | not checked again |
| Resize strips (4 dp edges, 8 dp corners) | 4 px edges | 5 px edges, 10 px corners | 6 px edges, 12 px corners | 8 px edges and 16 px corners: drags from 1–7 px inside an edge resize, from 9 px they do not | 4 px at 100 %, and back to 5, 6 or 8 px |
| Maximised | window rect −8,−8 2576 × 1408, client at the work area origin | window rect −3849,−9, client 3840 × 2100 at −3840,0 | window rect −3851,−11, client 3840 × 2088 at −3840,0 | window rect −3853,−13 3866 × 2090, client 3840 × 2064 at the work area origin. The bar is fully on screen, with no offset in the app | −8,−8 on the 100 % display, client at 0,0 |
| Buttons, Win+Up, Win+Down, right-click on the bar | work | work | work | work. The system menu opens at 200 % size | maximise works on the new monitor |
| Hover on the drawn buttons | – | not checked | minimise `#2B2D30` → `#383A42`, close `#E81123` | – | – |

**The unpatched spike behaves at 200 % as at 100 %.** It lays out at 1280 × 800 px with sharp text.
`WM_NCHITTEST` answers `HTCLIENT` everywhere inside. No drag from 1–17 px inside an edge or corner
resizes it. The drawn maximise and minimise buttons do nothing. Win+Up and Win+Down work.
Right-click on the bar opens no menu. A drag by the bar to 100 % and back works. A short run at
150 % gave the same results.

Native caption buttons (`ncprobe`, transparent wgpu surface, caption colour `#2B2D30`):

| Feature | 100 % | 125 % | 150 % | 200 % | After a move to the other monitor |
| --- | --- | --- | --- | --- | --- |
| Buttons visible | yes | yes | yes | yes, white glyphs on `#2B2D30` | yes, after a drag by the caption |
| Hit areas from `DwmDefWindowProc` (close, maximise, minimise) | about 46 px per button | 60, 59, 60 px | 70, 70, 71 px | 94, 92, 94 px | 47, 46 and 47 px at 100 %; 94, 92 and 94 px back at 200 % |
| Hover, press, cancel, click, Snap layouts | work | work | work | work. Close showed its red highlight and the "Close" tooltip (screenshot after 1.5 s) | – |
| Time from the pointer's arrival to the hover highlight (one pointer jump) | 40–76 ms | 49–75 ms | 42–79 ms | 21–75 ms | – |
| Maximised inset | 8 px | 9 px (window rect −3849,−9) | 11 px (window rect −3851,−11) | 13 px (window rect −3853,−13), equal to the system metric for 192 DPI | 8 px again on the 100 % display |
| Maximised, client top kept below the window top | buttons do nothing (all `HTCAPTION`) | – | – | the same | – |
| Maximised, client top at the window top | buttons work | buttons work | buttons work | buttons work | buttons work at 100 % after a move |
| DWM frame margin while maximised | – | a 9 px see-through strip if the margin is only the bar height | an 11 px strip, the same way | if the app draws its bar 13 px lower but extends the frame only by the bar height, a 13 px strip under the bar is see-through. A margin of bar height + inset fixes it, and the buttons still work | the same fix at 100 %: no strip |
| Native resize border on the left | `HTLEFT` on 8 px | `HTLEFT` on 9 px, no `HTCLIENT` in the frame | `HTLEFT` on 9 px, then 2 px of `HTCLIENT` | `HTLEFT` on 9 px, then 4 px of `HTCLIENT` (2 px invisible border, 2 px visible border). `HTBOTTOM` on 8 px | 8 px again at 100 % |
| `HTMAXBUTTON` over an app-drawn button on a borderless window | Snap layouts opens | – | – | opens; the 46 dp area is 92 px; a click maximises | – |

The margin fix for the see-through strip was checked at 100 % and 200 %. It was not run again at
125 % and 150 %.

**The hover highlight on the native buttons has no delay.** An earlier run saw the minimise
highlight appear 0.6–2.1 s after the pointer arrived, at 200 %. A timed run did not reproduce it.
The script sampled a pixel inside each button every few ms after one `SetCursorPos`. In 60 tries
over the three buttons and four scales, the highlight came 21–79 ms after the pointer arrived. A
plain decorated winit window gave 31–76 ms. For the close button, this was the start of a short
flash (see "An opaque bar with a hole under the buttons"). The earlier run took one screenshot per hover, so the
delay may have come from the capture. That is not verified.

**The 2 px of `HTCLIENT` in the left border is Windows' own behaviour.** A plain decorated winit
window, `ncprobe native` over wgpu and `ncprobe native` with nothing painted gave the same numbers at
every scale. `DefWindowProc` keeps the resize band at 8–9 px, while the frame grows with the scale.
So at 150 % the visible border answers `HTCLIENT`, and at 200 % also 2 px of the invisible border.
Why the band does not grow is not verified.

Undecorated shadow (`ncprobe hook`, over a white window):

| Feature | 100 % | 125 % | 150 % | 200 % |
| --- | --- | --- | --- | --- |
| Default borderless | no shadow, square corners | the same | the same | the same |
| `with_undecorated_shadow(true)` | 1 px system border, about 12 px shadow, round corners | 1 px system border (`#AEAEAE`), shadow about 40 px, round corners | 2 px system border, the same shadow, round corners | 2 px system border, shadow about 24–30 px above the window, round corners. After a drag to the 100 % display, 1 px again |
| winit's client offset | 1 px; row 0 answers `HTTOP` | 1 px; row 0 answers `HTTOP` | the same | still 1 px, so the 2 px border covers the client's top row. No dark line is visible |

Moves between the monitors:

| Move | Rune spike | Plain winit window |
| --- | --- | --- |
| Drag by the bar | correct size and scale both ways; edges and buttons work at once | correct |
| Win+Shift+Arrow, restored window | **wrong place**: across both monitors, at 125 %, 150 % and 200 % (see Notes) | **the same** with winit 0.30.13; correct with winit 0.31.0-beta.4 |
| Win+Shift+Arrow, maximised window | **wrong content size** ([anomalyco/rune#316](https://github.com/anomalyco/rune/issues/316)), at 125 %, 150 % and 200 %, patched and unpatched. Win+Down then gives a correct 640 × 400 window. With the 2-line fix in the bug report, correct both ways | correct both ways: the content fills the client, bar 40 or 80 px |

**Maximised moves between monitors, in detail ([anomalyco/rune#316](https://github.com/anomalyco/rune/issues/316)).** From 200 % to 100 %, the
window and its client were right (window rect −8,−8, client 2560 × 1392). But Rune drew a
1280 × 696 px frame in the top-left corner, and the rest of the window was black. The drawn
restore button was in the black part and did nothing. From 100 % to 200 %, Rune laid out 3840 dp
across at scale 2, so the right half of the bar, with the title and the buttons, was outside the
window. Win+Down then restored a correct 640 × 400 window. Moves between 125 % and 100 %, and
between 150 % and 100 %, failed the same way. The unpatched spike, maximised with Win+Up, showed
the same black area after a move from 200 % to 100 %. A plain winit window drew correctly in both
directions, and its log gave the order of the events: `Resized`, then `ScaleFactorChanged`. With
the fix in the bug report, the patched spike moved correctly in both directions at 125 %, 150 % and
200 %, and the drawn restore button restored it. Only the maximised moves were run with the fix.
The full-screen branch of the fix was not tested.

## X11

Every row below was run on the **X11** set-up (Xwayland under Mutter 50.1) with
`chrome_spike`, unpatched and patched. Both build with no warnings.

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No frame | works: `_MOTIF_WM_HINTS = 0x2, 0x0, …`, no `_NET_FRAME_EXTENTS`, Mutter `decorated` = false (`xprop`) | – | – |
| Drag from empty bar space | works: frame 480,316 → 580,416; `_NET_SUPPORTED` lists `_NET_WM_MOVERESIZE` | – | – |
| Double-click to maximise and restore | works: maximised to 0,32 1600 × 968, then restored | – | – |
| Close button | works: window gone, process exited | – | – |
| Minimise button | **no**: Mutter `minimized` stayed false | works: `minimized` = true, `WM_STATE` Iconic, `_NET_WM_STATE_HIDDEN` | – |
| Maximise and restore button | **no**: no change | works: `_NET_WM_STATE_MAXIMIZED_HORZ, _MAXIMIZED_VERT`, frame 0,32 1600 × 968; restore goes back to `FOCUSED` only | – |
| Icon follows the OS state | **no** read-out | "restore" after Super+Up, "maximise" after Super+Down, and `_NET_WM_STATE` matches | – |
| Redraw after a compositor-driven resize | – | drawn at once after Mutter-side `maximize()` / `unmaximize()` with no input to the app. The first version of the patch animated the layout for about 0.8 s, and the X server's copy of the window sometimes stayed on a mid-animation frame. The patch now lands the new layout in one frame (see "Two X11 drawing stalls in the patch, now fixed"). | – |
| Double-click, keyboard tiling, touch | double-click works (above) | under headless Mutter: double-click maximised and restored in 8 of 8. Super+Left and Super+Right tiled the window to 800 × 968 at each side; Super+Up and Super+Down maximised and restored. A touch tap on the maximise button maximised the window. In the first version of the patch, Rune then often stopped drawing (stall A below). | – |
| Resize from the edges | **no**: no change from a drag at the right edge | works from all 8 edges and corners: each 40 px drag resized in the right direction | – |
| Resize cursors | **no** diagonal cursors in `rune::Cursor` [source] | `Cursor::WindowResize(edge)`: `n-resize`, `s-resize`, `e-resize`, `w-resize`, `nw-resize`, `ne-resize`, `sw-resize`, `se-resize` (`XFixesGetCursorImage().name`) | – |
| Window menu on right-click | **no** menu | **no** menu: winit's X11 `show_window_menu` is empty [source] | [anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313): `_GTK_SHOW_WINDOW_MENU`, measured to work on Mutter, xfwm4 and KWin X11, not on Openbox |
| Tiled states | Super+Left gave `_NET_WM_STATE = MAXIMIZED_VERT, FOCUSED` and `_GTK_EDGE_CONSTRAINTS = 89` (top, bottom and left tiled, right resizable, in GTK's bit layout) (`xprop`); winit does not read it [source]. On the physical display: 170 while restored (all four edges resizable) and 85 while maximised (all four edges tiled). | the same values with the patch under headless Mutter: 89 after Super+Left, 149 after Super+Right (top, right and bottom tiled, left resizable), 85 maximised, 170 restored. The spike still draws its border while tiled. | [anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313) |
| Touch drag on the bar | **no**: the window did not move (virtual touchscreen) | – | [anomalyco/rune#315](https://github.com/anomalyco/rune/issues/315) |
| 1 dp border, active and inactive | – | active: 1 px `#43454A`, title `#DFE1E5`; inactive: 1 px `#393B40`, title `#6F737A`; maximised: no border (pixel rows of window-only screenshots) | – |
| Shadow | – | Mutter draws a drop shadow around the borderless window: the desktop next to the border is `#022F6A` against `#023C88` further out | – |

**`_GTK_SHOW_WINDOW_MENU` works on Mutter.** `xprop -root _NET_SUPPORTED` lists
`_GTK_SHOW_WINDOW_MENU`, `_GTK_FRAME_EXTENTS`, `_GTK_EDGE_CONSTRAINTS` and `_GTK_WORKAREAS`. A client
message sent by hand to the root window (`window` = the spike, `message_type` =
`_GTK_SHOW_WINDOW_MENU`, `format` 32, `data` = [2, x_root, y_root], with
`SubstructureRedirect|SubstructureNotify`, after `XUngrabPointer`) opened Mutter's window menu at
that point. Escape closed it and the spike kept focus.

### xfwm4

Every row below was run on the **xfwm4** set-up with the patched build, unless it says otherwise.
The unpatched build matches the "Today" column above: drag and double-click work, and the other
buttons, the edges and right-click do nothing.

| Feature | Result on xfwm4 4.20.0 |
| --- | --- |
| No frame | works: `_MOTIF_WM_HINTS` asks for no decorations, `_NET_FRAME_EXTENTS` is 0, 0, 0, 0 |
| Drag, double-click | work (both builds) |
| Resize from the edges, cursors | works from all 8 edges and corners, with `n-resize` … `se-resize` |
| Maximise, restore, minimise buttons | work: `_NET_WM_STATE_MAXIMIZED_HORZ, _VERT`; `WM_STATE` Iconic and `_NET_WM_STATE_HIDDEN` |
| Window menu on right-click | **no** menu, as on Mutter |
| `_GTK_SHOW_WINDOW_MENU` by hand | listed in `_NET_SUPPORTED`. The same client message as on Mutter opened xfwm4's window menu at the point. Escape closed it. |
| Tiled states | after a drag to the left screen edge tiled the window to 800 × 1000: **no** `_GTK_EDGE_CONSTRAINTS` (xfwm4 does not list it in `_NET_SUPPORTED`), and `_NET_WM_STATE` is only `_NET_WM_STATE_FOCUSED` |
| Redraw after a window-manager maximise or restore | new layout drawn 25–29 ms after the `_NET_WM_STATE` message, in 6 of 6 trials, pointer outside the window |

### Openbox and KWin on X11

Run on the **Openbox and KWin X11** set-up with the fixed patch. The unpatched build matches the
"Today" column above: drag and double-click work, and the other buttons, the edges and right-click
do nothing.

| Feature | Openbox 3.6.1 | KWin 6.6.4 (X11) |
| --- | --- | --- |
| No frame | works: `_MOTIF_WM_HINTS` asks for no decorations, and `_NET_FRAME_EXTENTS` is 0, 0, 0, 0 | works, but KWin does not set `_NET_FRAME_EXTENTS` at all |
| Drag, double-click | work (both builds). A synthetic double-click with 0 ms presses did nothing in 6 of 6 tries; with 30 ms presses, as a real click has, 14 of 14 worked | work (both builds), also with 0 ms presses |
| Resize from the edges, cursors | works from all 8 edges and corners, with `n-resize` … `se-resize` | the same |
| Maximise, restore, minimise buttons | work: `_NET_WM_STATE_MAXIMIZED_HORZ, _VERT`; `_NET_WM_STATE_HIDDEN` | work: the same states, and `WM_STATE` Iconic |
| Maximise and restore by the window manager | from Openbox's own menu (Alt+Space), and by `_NET_WM_STATE` messages (10 of 10). The icon follows | from KWin scripts (10 of 10), `_NET_WM_STATE` messages (10 of 10) and KWin's window menu |
| Window menu on right-click | **no** menu | **no** menu |
| `_GTK_SHOW_WINDOW_MENU` by hand | **not** in `_NET_SUPPORTED`, and the message did nothing. Only Openbox's own Alt+Space opens its menu | listed. KWin opened its window menu at the point, and its Maximise item worked |
| Tiled states | Openbox 3.6 has no tiling | quick tile and an edge drag of the bar tiled the window, but `_NET_WM_STATE` was only `_NET_WM_STATE_FOCUSED`, and there was no `_GTK_EDGE_CONSTRAINTS`. The spike kept its border |
| Redraw after a maximise or restore | no stale window image after `_NET_WM_STATE` messages (10), button clicks (10) or double-clicks (8) | none after `_NET_WM_STATE` messages (10), KWin scripts (10), button clicks (10) or double-clicks (8) |

**Of the X11 window managers tested, only Mutter reports a tiled state.** xfwm4 and KWin X11 tile
the window with no property that says so, and Openbox does not tile. **winit's X11
`show_window_menu` is empty** [source], so a right-click opens nothing on any of them.
`_GTK_SHOW_WINDOW_MENU` works on Mutter, xfwm4 and KWin X11. It does not work on Openbox or on
Hyprland's XWayland (see "Hyprland" under Wayland).

### Two X11 drawing stalls in the patch, now fixed

**The first version of `rune-window-chrome.patch` made Rune stop drawing on X11 in two cases. Both
came from the patch. The patch in the repository now has the fix and a unit test.** Unpatched Rune has
no maximise button to tap, and its window image settled after every transition. Both were measured under headless Mutter (Xwayland), 4 s after each trigger.

| Stall | Cause | Fix in the patch | Stale at 4 s, before → after |
| --- | --- | --- | --- |
| **A. Rune stops drawing after a touch-started maximise** | The patch asks for the maximise right after Rune presents a frame. Mesa's Vulkan event thread is then waiting on the app's own X connection. It reads Mutter's `ConfigureNotify` into xcb's queue, so the socket never turns readable, and winit's loop sleeps with the event unread. | After `set_maximized` or `set_minimized` on X11, the loop wakes every 16 ms for 1 s, so winit's `XPending` check finds the queued event. | Touch taps whose window image was stale (Mutter's own screenshot): **20 of 32 → 0 of 32** |
| **B. The X server's copy of the window is left mid-animation** | `set_window_maximized` re-ran the view in the same commit as the resize. Rune then moved the whole layout on springs for about 0.78 s (46–50 frames). During that burst, the X server's copy of the window can stop following the presents. | `set_window_maximized` settles the commit (`settle_all`), so the new layout lands in one frame, as a native frame does. | Maximises and restores whose `xwd` image was stale: **4 of 16 → 0 of 16** |

**Stall A, measured.** With a logging build, a stalled tap went like this. Rune presented a frame
and sent `_NET_WM_STATE` 4 ms after the touch ended, then slept. Mutter answered about 20 ms later.
The `Resized` event was delivered only when a 1 s test timer woke the loop. With that timer, 5 of
24 taps waited about 1 s. Without it, the loop slept until some other X input arrived. Often
nothing came, and later taps were stuck too. So the 32 taps per build are not independent. A
build with only the part B fix still stalled in 4 of 16 taps, so part A is needed. Mouse, keyboard
and Mutter-side maximises did not stall (0 of 14). The patched build also missed the frame after a
touch-started minimise in 2 of 15 trials; with the fix, 16 of 16 drew it. The restored window was
never stale, before or after the fix.

**Stall A, why** [source]. wgpu builds the Vulkan surface from winit's Xlib display, so Mesa and
winit share one xcb connection (`wgpu-hal-30.0.1/src/vulkan/instance.rs:897–899`, Mesa
`wsi_common_x11.c:621–624`). Mesa's event thread waits in `xcb_wait_for_special_event` while a
present is in flight (`wsi_common_x11.c:1885–1925`). That wait reads the socket, and puts every
ordinary event it reads into xcb's event queue (libxcb `xcb_in.c:341–345`, `792–806`). winit
checks `XPending` only before it sleeps on the socket (`winit-0.30.13/src/platform_impl/linux/x11/mod.rs:250–261`,
`443–457`). The general bug is in winit and Mesa together, and can hit any X event that arrives
during a present. The patch is the first code path where the app starts a window manager answer
right after a present, with nothing else to wake the loop. Why only touch is believed, not
measured: a mouse click is followed by more pointer events, and a keyboard or Mutter-side maximise
has no frame in flight. This upstream bug is not reported.

**Stall B, measured.** Method as on the physical display: `_NET_WM_STATE` from a separate X
client, `xwd -id` at 0.3, 1.5 and 4 s, headless shell at 125 % with the app at scale 2. In the 4
stale cases the controls were about 31 X px left of their place. Rune itself drew 46–49 frames and
ended at the final layout in 765–787 ms. Mutter's own screenshot of the same window at the same
moment was correct in all 16. So B is a stale copy in the X server, not a stale screen, at least
on the headless output. With the fix, Rune draws one frame, 31–42 ms after the change.

**Stall B, why** [source]. The patch called `set_window_maximized` in the `Resized` handler, and
that set `dirty`. A resize alone is laid out at once: `tx.relayout` is set only when nothing is
dirty (`runtime/frame.rs:542`), and it makes `layout_instant` true (`runtime/commit/apply.rs:349`).
With the view re-run, every element moved on its spring instead. Why Xwayland's copy stops
following the later presents was not found. The fix removes the trigger.

**On Openbox and KWin X11, even the first version of the patch did not stall** (0 of 36
transitions, on Xvfb with lavapipe). So these set-ups cannot show that the fix works, and the
stalls depend on the X server or the graphics path, not only on the window manager. The cause of
the difference was not investigated. These runs do show the effect of fix B: one frame for each
window manager transition, instead of 55–160 frames over about 0.7 s.

**On the physical display, before the fix.** Mutter maximised and restored the patched spike in
answer to `_NET_WM_STATE` messages. The X server's copy was left mid-animation at every scale
tested: 8 of 14 transitions at 133 %, 1 of 10 at 200 %, and 1, 5, 2 and 1 of 8 at 100 %, 125 %,
167 % and 250 %. The unpatched build settled in all transitions (20 of 20, then 24 of 24). The
fixed patch was not run on the physical display.

## Wayland

Every row below was run on the **Wayland** set-up (Mutter 50.1) with `chrome_spike`, unpatched and
patched, with `WAYLAND_DEBUG=1`.

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No frame | works: no frame and no shadow from anyone; Mutter `decorated` = false | same (both builds were started) | – |
| Server-side decorations | Mutter offers no `zxdg_decoration_manager_v1` global, so there is nothing to negotiate (read-only `wl_registry` probe on the headless compositor and on a real GNOME session on the same machine; both list the same 40 interfaces) | – | – |
| Drag from empty bar space | works: `xdg_toplevel.move(wl_seat, 3)`, frame 480,336 → 580,436 | – | – |
| Touch drag on the bar | **no**: the client got `wl_touch.down` and `motion`, sent no `move`, and the window did not move (virtual touchscreen) | – | [anomalyco/rune#315](https://github.com/anomalyco/rune/issues/315) |
| Double-click to maximise and restore | works: `set_maximized()`, later `unset_maximized()`; Mutter `is_maximized` toggled each time | – | – |
| Close button | works: surface destroyed, process exited | same (both builds) | – |
| Minimise button | **no**: no `set_minimized` | works: `set_minimized()`, Mutter `minimized` = true. Mutter's `xdg_toplevel.wm_capabilities`, decoded by the probe window: `window_menu maximize fullscreen minimize` | – |
| Maximise and restore button | **no** request; only the app's own guess flips the icon | `set_maximized()` → frame 0,32 1600 × 968; `unset_maximized()` → 640 × 400 | – |
| Icon follows the OS state | **no** read-out | "restore" after Super+Up, "maximise" after Super+Down | – |
| Redraw after a compositor-driven resize | **no** on headless Mutter: right after a double-click maximise, the screen still showed the small window | **no** on headless Mutter in 7 of 8 Mutter-side maximises. On the physical display, after maximises and restores that the app asked for, a new frame followed every size change within 7–42 ms, at every scale tested. | not a Rune bug: a Mutter bug on outputs without vsync timing (see "Notes on the spike") |
| Resize from the edges | **no**: arrow cursor, no request, no size change at the right edge or 3 px outside it; Mutter adds no invisible resize border around this surface | works from all 8 edges and corners: `xdg_toplevel.resize` with edges 1 (N), 2 (S), 4 (W), 5 (NW), 6 (SW), 8 (E), 9 (NE), 10 (SE) | – |
| Resize cursors | – | `wp_cursor_shape_device_v1.set_shape`: n 19, ne 20, e 18, se 23, s 22, sw 24, w 25, nw 21 (`n_resize` … `nw_resize`) | – |
| Window menu on right-click | **no**: no request, no menu | `xdg_toplevel.show_window_menu(wl_seat, serial, 120, 20)`; Mutter's menu opened at the pointer with 9 items; its "Maximize" item maximised the window | – |
| Tiled states | Super+Left tiled the window (frame 0,32 800 × 968); `configure` then carried 4 states instead of 1 (`array[16]` against `array[4]`); the app still drew its border. winit has no public API for them [source]. The exact states, decoded by a probe window bound to `xdg_wm_base` version 7, are in the table below. | – | [anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313) |
| 1 dp border, active and inactive | – | the same colours as on X11; no border when maximised | – |
| Shadow outside the window | – | none: `#023C88` right next to the border. On Wayland a shadow is the client's job. | – |
| Window position | no request gives a position; Mutter places the window (protocol log) | – | – |

| Active window | Inactive window (another window has focus) |
| --- | --- |
| ![Spike on Wayland, active: 1 px border #43454A](img/chrome-linux-border-active.png) | ![Spike on Wayland, inactive: 1 px border #393B40, dimmed title](img/chrome-linux-border-inactive.png) |

**Mutter sends the same tiled information on Wayland and on X11.** A probe window (an
`xdg_toplevel` client that prints each `configure` with its states decoded) ran under headless
Mutter. The X11 values are `_GTK_EDGE_CONSTRAINTS` of the patched spike on the same compositor. On
Wayland, the tiled edges equal the "tiled" bits of `_GTK_EDGE_CONSTRAINTS`, and the edges without
`constrained_*` equal the "resizable" bits.

| Action | Wayland `configure` size and states (besides `activated`) | X11 `_GTK_EDGE_CONSTRAINTS` |
| --- | --- | --- |
| Super+Left | 800 × 968: `tiled_top tiled_bottom tiled_left constrained_top constrained_bottom constrained_left` | 89 |
| Super+Right, from left | 800 × 968: `tiled_top tiled_right tiled_bottom constrained_top constrained_right constrained_bottom` | 149 |
| Super+Up, or Mutter's `maximize()` | 1600 × 968: `maximized`, all four `tiled_*` and all four `constrained_*` | 85 |
| Super+Down, or `unmaximize()` | 800 × 968: none | 170 |

Two differences: on Wayland, Super+Right on a right-tiled window untiled it (`configure` 0 × 0);
on X11 it maximised the spike. And the spike's own log shows 6 states when maximised, not the
probe's 10. That fits winit binding `xdg_wm_base` below version 7, which has no `constrained_*`
states. winit's bound version was not checked in source.

### KWin and Sway

Every row below was run on the **KWin** and **Sway** set-ups with the patched build, unless it says
otherwise. On both, the unpatched build matches the "Today" column above.

| Feature | KWin 6.6.6 | Sway 1.11 |
| --- | --- | --- |
| Decoration mode (`zxdg_decoration_manager_v1`) | offered. The spike asks for client-side mode and KWin answers `configure(client_side)`: no KWin frame. A probe window that asked for server-side mode got a Breeze frame. | offered. **While the window is tiled**, Sway answers the spike's request for client-side mode with `configure(server_side)`, and draws a 25 px title bar and a 2 px border around the spike's own bar: two title bars. A floating window gets client-side mode and no Sway frame. Each switch between tiled and floating sends a new decoration `configure`. |
| `xdg_toplevel.wm_capabilities` | window menu, maximise, full screen, minimise | **full screen only** |
| Drag, double-click | work (both builds) | drag works on a floating window (both builds). Double-click sends `set_maximized`; nothing happens. |
| Resize from the edges, cursors | works from all 8 edges and corners, with the same edge values and cursor shapes as on Mutter | the same, on a floating window |
| Window menu on right-click | works: `show_window_menu`, and KWin opened its menu | **no** menu. winit sends `show_window_menu` although `wm_capabilities` does not list it. |
| Maximise, restore, minimise buttons | work | **no**: Sway ignores `set_maximized` and `set_minimized`. The spike's icon stays "maximise", because it reads the real state. |
| Tiled states (decoded by the probe window) | after a quick tile to the left: `activated tiled_left tiled_top tiled_bottom`; top-right quarter: `tiled_top tiled_right`. The spike keeps its border while tiled. | every tiled window: `activated tiled_left tiled_right tiled_top tiled_bottom`. The spike keeps its border inside Sway's border. |
| Full screen | – | the spike keeps its 1 dp border and title bar, because Rune reports only "maximised" |
| Redraw after a compositor-driven resize | first frame 7–17 ms after the `configure` in 12 of 12 maximises and restores from a KWin script, with no input to the app. Mesa used the same FIFO path (`wp_fifo_v1.set_barrier`) as on Mutter. | first frame 9–18 ms after the `configure` in 10 of 10 trials. Sway 1.11 does not offer `wp_fifo_v1`, so this does not test the FIFO path. |

### Hyprland

Run on the **Hyprland** set-up with the fixed patch, on Wayland and on Hyprland's XWayland.

**On Hyprland 0.53.3 the app's own controls barely work.** Hyprland reports every window as
maximised and tiled, ignores move and resize requests, and treats both maximise requests as a
toggle. It draws no title bar, so the window has only one bar, the app's own.

| Feature | Wayland | XWayland |
| --- | --- | --- |
| Decoration mode | the spike asks for client-side mode and gets `server_side`, tiled and floating. Hyprland draws only a 2 px border, no title bar | no frame: `_MOTIF_WM_HINTS` asks for no decorations, and Hyprland draws only its 2 px border |
| What the compositor supports | `wm_capabilities`: `fullscreen maximize`, so no window menu and no minimise | `_NET_SUPPORTED` has 11 atoms, with `_NET_WM_MOVERESIZE`, but no `_GTK_SHOW_WINDOW_MENU` and no `_GTK_EDGE_CONSTRAINTS` |
| Window states | every `configure` has `maximized` and all four `tiled_*` states: tiled, floating, floating from the start, and maximised by Hyprland alike. Only full screen adds a state. No `constrained_*` states | `_NET_WM_STATE` is only `_NET_WM_STATE_FOCUSED`, tiled, floating or maximised |
| The spike's own chrome | always in "maximised" mode: no border, no resize strips, and the "restore" icon | keeps its border and strips, and the "maximise" icon, also when Hyprland has maximised it |
| Drag from the bar | `xdg_toplevel.move` is sent and ignored: tiled 3 of 3, floating 2 of 2 | ignored: `_NET_WM_MOVERESIZE` is listed but does nothing |
| Resize from the edges | not possible: there are no strips, so no `resize` request | ignored on all 4 edges of a floating window. The resize cursors are right on all 8 |
| Maximise button, double-click | the spike sends `unset_maximized`, and Hyprland toggles its maximise: the first click maximises, the next one restores. The icon never changes | the same toggle. The app is never told |
| Minimise button | `set_minimized` is sent and ignored | **maximises** the window (3 of 3), and the next click restores it. The cause was not verified |
| Right-click on the bar | `show_window_menu` is sent and ignored | nothing (winit's X11 `show_window_menu` is empty). `_GTK_SHOW_WINDOW_MENU` sent by hand opened nothing |
| Redraw after a compositor resize | first frame 8–36 ms after the `configure`, 13 of 13, with Mesa on `wp_fifo_v1` | new layout 10–33 ms after the command, 13 of 13 |

The unpatched build gets the same decoration mode and states. It keeps its border, because it
ignores the states. Its double-click also toggles Hyprland's maximise.

Read in the Hyprland `v0.53.3` source [source], through a web summary and not a local checkout, so
these are likely but not certain: every decoration path returns server-side mode; Hyprland adds
`maximized` on the first commit, with the comment "this forces apps to not draw CSD"; and `move`,
`resize` and the X11 `_NET_WM_MOVERESIZE` message have no handler.

So on Hyprland an app cannot use `maximized` alone to decide whether to draw its border and resize
strips. A floating window has the same 6 states as a maximised one.

### Display scale

Measured on the **Physical display** set-up.

**At 133 %, the 1 dp border and the resize strips do not fall on whole pixels.** Mutter asks for
scale 160/120 (`wp_fractional_scale_v1.preferred_scale(160)`). A 640 dp window gets an 853 px
buffer, rounded down from 853.33, so Rune lays out 639.75 × 359.75 dp. The 1 dp border is 1.33
physical px, and a 4 dp strip is 5.33 px. At 200 % every value is a whole number of pixels: the
border is 2 px and a strip is 8 px.

**At other scales, Rune's layout follows the rounded buffer, so it can be up to 0.4 dp off Mutter's
size, in either direction.** Mutter's buffer is the logical size times the scale, rounded to the
nearest pixel, and Rune lays out in buffer ÷ scale. The layout in dp is the same at every scale:
a 40 dp bar, 4 dp strips and 8 dp corners. There was no stall at any scale (28 size changes; the
next frame came 7–39 ms after each `configure`, and no frame callback waited more than 40 ms).

| Scale | `preferred_scale` | Maximised: Mutter's size → buffer | Rune's maximised layout width | Restored layout width |
| --- | --- | --- | --- | --- |
| 100 % | 120 | 2493 × 1408 dp → 2493 × 1408 px | 2493 dp | 640 dp |
| 125 % | 150 | 1981 × 1120 dp → 2476 × 1400 px | **1980.8 dp** | 640 dp |
| 167 % | 200 | 1469 × 832 dp → 2448 × 1387 px | **1468.8 dp** | **640.2 dp** |
| 250 % | 300 | 957 × 544 dp → 2393 × 1360 px | **957.2 dp** | 640 dp |

So only 100 % and 200 % put the 1 dp border on whole pixels. Whether the border looks blurred at
the other scales was not measured: there was no way to capture only the test window in the real
session.

**Xwayland draws X11 apps at scale 2 and Mutter scales them down.** At 133 %, the X11 screen is
3840 × 2160 (the logical size × 2) and `Xft.dpi` is 192. The spike's 1 dp border is 2 X pixels, and
Mutter shows it at 2/3 of that size, about 1.33 physical px. Mutter's `experimental-features`
setting is empty, so this is Mutter 50's default behaviour. At 200 %, the X11 screen is
2560 × 1440 and the border is 2 physical px. At the other scales, Xwayland draws at a whole scale
and Mutter scales the result:

| Scale | X screen, `Xft.dpi` | App scale (X px per dp) | Mutter's extra scaling | 1 dp border in X px |
| --- | --- | --- | --- | --- |
| 100 % | 2560 × 1440, 96 | 1 | none | 1 |
| 125 % | 4096 × 2304, 192 | 2 | × 0.625 | 2 |
| 167 % | 3072 × 1728, 192 | 2 | × 0.833 | 2 |
| 250 % | 3072 × 1728, 288 | 3 | × 0.833 | 3 |

`_GTK_EDGE_CONSTRAINTS` was 170 restored and 85 maximised at every scale, and the maximised window
had no border. That the X11 window is pixel-exact only at 100 % and 200 % is inferred from the
screen sizes; it was not checked on the panel.

### Notes for Linux

- **GNOME gives client-side-decorated apps no native buttons.** Mutter has no xdg-decoration global
  (above). It still does the work behind the buttons: `move`, `resize`, `set_minimized`,
  `set_maximized` and `show_window_menu`. So drawing the buttons in the app is
  the normal Linux model on GNOME.
- **The button layout depends on a setting.** GNOME Calculator 50 (GTK4 and libadwaita) shows only a
  close button with GNOME's default `button-layout` (`appmenu:close`). With Ubuntu's value
  `':minimize,maximize,close'` (from `/usr/share/glib-2.0/schemas/10_ubuntu-settings.gschema.override`)
  it shows all three. Right-click on its header bar opens the same Mutter menu as the patched spike.
- **GTK puts its resize zone outside the window.** GNOME Text Editor (GTK4) shows `e_resize` from 1
  to 11 px outside the visible edge and nothing at 12 px. Mutter reports its buffer 25 px larger than
  the frame on each side. The spike's strips are 4 dp *inside* the window. This
  is a design choice for epic #4.
- **winit knows the decoration mode but does not report it.** winit's `is_decorated()` returns true
  on Wayland when the last `configure` chose server-side mode [source], but Rune does not pass it
  on. So an app cannot tell that Sway draws a second title bar.
- **The inactive border colour is the spike's own choice** (`border.alpha(0.6)`), not a value read
  from Jewel [source]. Epic #4 must check it against Jewel's `TitleBarOnLinux`.
- **Jewel's Linux title bar ignores `button-layout` and has no resize code** [source]. Read in
  Jewel's `decorated-window` module (commit `0e0fac051007`): `TitleBar.Linux.kt:62–76` always shows
  close, maximise or restore, and minimise, at the right end, and nothing in the module reads GTK
  settings. So with GNOME's default (`appmenu:close`) Jewel still shows three buttons, where a GTK4
  app shows only close. Jewel has no resize strips, resize cursors or `_NET_WM_MOVERESIZE` size
  requests. On Linux the window is an undecorated AWT window (`DecoratedWindow.kt:99–108`), and
  `DecoratedWindow` throws without the JetBrains Runtime (`DecoratedWindow.kt:90–97`). A press on
  the bar starts a JBR window move, and a second press toggles maximise (`TitleBar.Linux.kt:40–58`).
  There is no window menu. Jewel itself was not run (see "Not tested").
- **A plain undecorated AWT window has no resize border at all.** As a stand-in for Jewel's base
  without JBR: an undecorated `JFrame` on OpenJDK 25.0.4.1 (XToolkit) under headless Mutter's
  Xwayland showed the arrow cursor on its edges, the desktop's cursor 1–10 px outside, and no resize
  cursor anywhere. A 40 px drag from the last pixel of the right edge did not change its size. So
  any resize border in Jewel on Linux must come from JBR. Whether JBR adds one is not known.

## macOS

Run on the **macOS** set-up with a scratch crate (not in this repository) that depends on
`vendor/rune`, `objc2 0.6`, `objc2-foundation 0.3` and `objc2-app-kit 0.3`. In `App::on_window` it
gets the `NSWindow` (raw handle → `RawWindowHandle::AppKit.ns_view` → `-[NSView window]`) and calls
`setRepresentedURL:` and `setDocumentEdited:`. Mode "titled" uses `Chrome { full_size_content: false, .. }`.
Mode "full-size" uses the same `Chrome` as `chrome_spike.rs` (`full_size_content: true`,
`traffic_lights: Some((14, 13))`, `drag_regions: true`).

| Feature | Titled window | Full-size content (Ruwel's mode) |
| --- | --- | --- |
| Traffic lights | AppKit's own buttons; hover shows the − and + glyphs | AppKit's own buttons at (14, 13); hover glyphs show; a click on zoom took the window from 520 × 400 pt to 1728 × 1084 pt, and a second click restored it |
| `representedURL` read back | the file's path | the file's path |
| Title | visible (`titleVisibility` 0) | hidden (`titleVisibility` 1), because Rune sets `with_title_hidden(true)` in this mode (`window.rs:764`) [source] |
| Proxy icon (document icon button) | shows before the title | **does not exist**: `standardWindowButton(.documentIconButton)` returns nil |
| Edited dot in the close button | shows | shows |
| Path menu from the proxy icon | opens, as in a plain AppKit window (below) | not tested: there is no proxy icon |

| Titled window: proxy icon and edited dot | Full-size content: no title, no proxy icon, edited dot |
| --- | --- |
| ![Titled macOS window with the proxy icon and the edited dot](img/chrome-macos-proxy-titled.png) | ![Full-size content macOS window with only the traffic lights](img/chrome-macos-proxy-fullsize.png) |

`representedURL` does not change the title text. `setTitleWithRepresentedFilename:` would. The
title stayed "Represented file check". Today an app can set the represented file only with `unsafe`
objc2 code in `App::on_window`, and it must reach the window again for every change.

**Hiding the traffic lights.** Hiding them, through winit's `with_titlebar_buttons_hidden(true)`
at creation or AppKit's `setHidden:`, worked in titled and full-size content windows. They stayed
hidden after a programmatic resize, a title change, zoom, unzoom, minimise and restore. Rune's own
traffic light placement only moves them and never shows them again. `Cx::titlebar_inset()` dropped
from 74 to 0. Close, minimise and zoom still worked as window actions. Today an app can do this only
with its own AppKit code in `App::on_window`, because Rune does not pass the winit attribute
through.

### Path menu

**The titled Rune window shows AppKit's path menu from the proxy icon, the same as a plain AppKit
window.** The control is a plain AppKit window with the same `representedURL`. Both windows were
tested with the same events. On macOS 27.2, a Cmd-click on the title text opens no menu, not even in
the control. The menu opens from the proxy icon. The first run clicked the title text, and that is
why it saw no menu.

| Method | Proxy icon | Title text |
| --- | --- | --- |
| `CGEventPost` (HID tap): Cmd-click, right-click, Ctrl-click | menu, in both windows | no menu, in both windows |
| `CGEventPost` (session tap): Cmd-click | menu, in both windows | not run |
| `CGEventPostToPid`: Cmd-click, right-click | no menu, in both windows | not run |
| AWT Robot: Cmd-click, right-click | menu, in both windows | no menu on the control (Cmd-click); not run on Rune |
| AX API: `AXShowMenu` on the proxy icon, the title and the window | error -25206 (action not supported), in both windows | – |

A menu counted only when both checks saw it: a new menu-level window (layer 101) of the test app in
`CGWindowListCopyWindowInfo`, and an `AXMenu` in the accessibility tree with the file and its
folders as items. In both windows the menu had the same size and the same offset from the window.
The control's delegate logged `window:shouldPopUpDocumentPathMenu:` once for each menu, so AppKit's
own path menu code ran.

**Proxy icon drag: it works in a Rune window as in a plain AppKit window, but only while the
document is not edited.** A person dragged the proxy icon by hand in both windows. With
`documentEdited` false, the drag worked in both. With `documentEdited` true, it did nothing in both.
This is AppKit's default: it does not let the user drag the proxy icon of an edited document.
The window delegate method `window:shouldDragDocumentWithEvent:from:withPasteboard:` can allow the
drag, and winit 0.30.13 does not implement it [source]. So a Rune window always gets the default.
With the edited flag set, the proxy icon is drawn pale, but the button stays enabled.

Synthetic events cannot start the drag, even in the plain AppKit window, and the first runs also
had the edited flag set. A drop target app (a floating AppKit window that logs the file URLs
dropped on it) checked the method first: a drag that the control's own view started with
`beginDraggingSession` reached it and logged the drop. Then a guarded synthetic drag started on the
proxy icon and ended on the drop target, with holds of 30 ms to 1200 ms before the first move:

| Hold before the first move | AppKit control | Rune window (titled) |
| --- | --- | --- |
| 30 ms | the window moves, as a title bar drag; no drag session | the same |
| 100 ms | the window moves; no drag session | not run |
| 160, 250, 600, 1200 ms | the icon dims and the window stays, but no drag session starts (also with pressure 1.0, with 1 pt steps, and through the session tap) | the same (600 ms: only the default variant) |

"No drag session" means that no drag image window appeared and the drop target logged nothing.
AppKit saw the button as held during these drags. The file was not changed. In titled mode the
proxy icon is AppKit's own view, so Rune is not in this path.

### Full screen

**In full screen, the menu bar hides, and AppKit shows its own title bar over the app's bar when the
pointer reaches the top. Rune supports only this native style.** Jewel can also keep its own bar in
full screen, with the window buttons inside it as dots, as IntelliJ does. Rune cannot do that
today ([proposal 7](#7-full-screen-title-bar-on-macos-native-and-intellij-like)).

The test entered full screen by setting `AXFullScreen` on the test window, with no input event, and
read the buttons' frames through AX. It took screenshots of the top band only while the test window
was in full screen and in front. Three apps were compared: a plain AppKit window (the control),
Rune's `chrome_spike` (traffic lights at (14, 13)), and a minimal Jewel `DecoratedWindow`, with and
without `Modifier.newFullscreenControls()`. Every pointer event first checked that the test app was
in front and that the window under the point was its own.

**The menu bar hides in full screen, in every app tested.** The black band at the top comes from the
camera notch, not from a menu bar that stays:

- The display's safe area starts 32 pt from the top (`NSScreen.safeAreaInsets.top`). AppKit puts a
  full-screen window below it, at (0, 33, 1728, 1084), and leaves a black 33 pt band above it.
- With the pointer away, the band is black and empty in all apps. With the pointer at the top of the
  screen, or at the window's top edge, the menu bar slides into the band.
- For native full screen, winit returns AppKit's proposed presentation options unchanged. It forces
  `HideMenuBar` and `HideDock` only for exclusive full screen (`window_delegate.rs:263-286`)
  [source]. So Rune does not change the menu bar.
- A floating window cannot enter full screen: setting `AXFullScreen` failed with error -25200.

**Native style (Rune today, and Jewel without the modifier).** AppKit's title bar and buttons are
hidden until the pointer reaches the top. Then the bar slides in under the menu bar and covers the
top of the app's own bar.

| Step | AppKit control | Rune `chrome_spike` | Jewel, no modifier |
| --- | --- | --- | --- |
| Pointer away | Content from y = 33. No buttons. | The spike's dark 40 pt bar from y = 33. No buttons. | Jewel's 40 pt bar from y = 33. No buttons. Content starts at x = 0. |
| Pointer at the top | AppKit's white title bar at 33–65 pt, with the buttons and the title | AppKit's **white 32 pt** bar at 33–65 pt. The buttons are at AppKit's place, (8, 8) from the window top, not at Rune's (14, 13). 8 pt of the spike's bar shows under it. No title. | AppKit's **light grey (`#D2D2D3`) 28 pt** bar at 33–61 pt, with the buttons. No title. |
| After exit | Buttons back | Buttons back at Rune's place, (14, 13) | Content back at x = 80 |

When the app hides the traffic lights through AppKit (`setHidden`), they stay hidden in full screen:
AppKit's bar slides down with no buttons, and `titlebar_inset` stays 0 after the exit.

**IntelliJ-like style (Jewel with `Modifier.newFullscreenControls()`).** Jewel sets the JetBrains
Runtime property `apple.awt.newFullScreenControls` (`TitleBar.MacOS.kt:76-86` [source]). IntelliJ
uses this style by default in the New UI, and falls back to the native style in Distraction Free
mode (`MacFullScreenControlsManager.kt:28` [source]).

- Jewel's 40 pt bar (plus a 1 pt border) stays fully visible. AppKit's title bar never becomes
  visible, also while the menu bar is shown.
- Three solid 12 pt dots sit in Jewel's bar. Their centres are at x = 25, 45 and 65 pt, and at
  y = 18 pt, not at the bar's centre (20 pt). The colour is `#7A7B80` in light and `#575A5C` in
  dark, Jewel's `fullscreenControlButtonsBackground`.
- The hover area is x 6–80 pt. Over it, close turns red and zoom turns green, with their glyphs.
  Minimise stays a grey dot.
- Content starts at x = 80 pt, in a window and in full screen, so nothing moves on enter or exit.
- The menu bar still hides, and slides into the notch band on hover.
- After a theme switch in full screen, the dots keep the old colour until the pointer passes over
  them (`docs/JEWEL_FINDINGS.md`).
- AppKit's full-screen title bar window stays at (0, 33, 1728, 44), invisible. In one of two runs it
  was the top window at the click point, and a click there did not reach Jewel.

So Rune's traffic light position does not apply in full screen, and a dark Int UI bar is covered
by AppKit's light bar while it shows. Ruwel must support both styles, chosen per window and
switchable at runtime. Rune needs [proposal 7](#7-full-screen-title-bar-on-macos-native-and-intellij-like)
for that.

## Popups outside the window

**A Rune overlay can already show a popup past the window edge, but it is not a real popup.** An
overlay (`App::overlay`) placed with `OverlayPlacement::Rect` at an element's screen rectangle
extended past the window, did not take the active state or the keyboard, and followed window moves
on Windows 11, macOS and X11. It belongs to no window, needs dismissal code in the app, and keeps
following an anchor that scrolls out of view. On GNOME Wayland it cannot show at all. Rune needs
[proposal 8](#8-popups-anchored-to-an-element-dropdowns-rich-tooltips-menus) for real popups.

Jewel draws its popups inside the window by default. The flag `JewelFlags.useCustomPopupRenderer`
(default `false`, `JewelFlags.kt:29`) switches every Jewel popup to its own native window, which can
extend past the window [source]. Lists that belong to a text field (combo boxes, search) do not take
focus, so typing stays in the field. Menus take the arrow keys, but the owner window stays active
and forwards the keys [source].

**How it was measured.** A scratch app (not in this repository) on Rune `781e2b6` with the patches
from `./setup.sh`. The main window has a scrolling list and an "Open popup" button, the anchor, near
its bottom edge. The popup is an overlay of 220 × 300 pt with `OverlayInput::All`,
`KeyPolicy::None` and `prewarm`, placed 2 pt below the anchor. The anchor's rectangle comes from
`(on_screen_layout − on_layout) + on_drawn_layout`, and each change calls
`OverlayHandle::set_placement`. The app closes the popup on a press in the main window, on Escape,
on a press on a popup item, and on `on_focus(false)` of the main window. Set-ups: **Windows** (one
display at 100 %, release build, guarded input), **macOS** (2× display), **X11** and **Wayland**
(headless Mutter 50.1, scale 1, input through Clutter virtual devices).

| Check | Windows 11 | macOS 27.2 | X11 (Xwayland, Mutter) |
| --- | --- | --- | --- |
| Placement past the window edge | Anchor `164, 316, 160 × 28` px, popup at `164, 346`. Main window ends at y = 595, popup at y = 646. | Anchor `684, 372.5, 160 × 28` pt, popup at `684, 403` pt (AppKit reports whole points). Main window ends at y = 644, popup at y = 703. Window captures: 440 × 600 px for 220 × 300 pt. | Anchor `590, 464, 160 × 28`, popup at `590, 494`. Main window ends at y = 735, popup at y = 794. |
| Surface | Topmost tool window, `WS_EX_NOACTIVATE`, **no owner** (`GetWindow(GW_OWNER) = 0`) | Non-activating panel at window layer 25 (status) | Override-redirect window (`META_WINDOW_OVERRIDE_OTHER`) |
| Activation | The foreground window stayed the main window in every step. **But a press on a popup item gave the main window `Focused(false)`, then `Focused(true)` about 70 ms later.** With "close on focus loss", the popup closed before the press ended and the pick was lost. | The frontmost app never changed, and the main window stayed key | The popup never had focus |
| Press on a popup item | Picked and closed (with "close on focus loss" off) | Picked and closed. **No short focus loss**: the main window got no `Focused(false)`. | Picked and closed |
| Press elsewhere in the main window | Closed | Closed | Closed |
| Escape (keys stay in the main window) | Closed | Closed | Closed |
| Another app becomes active | Main window `Focused(false)`, popup hidden | Main window `Focused(false)`, popup hidden | Not measured |
| Window moved by `set_position` (31 steps, 16.7 ms apart) | Followed, one step (about 16 ms) behind in every window-system sample | Followed. Out of place for median 3.5 ms, max 8.6 ms per step (window-system samples) | Followed. Popup report trailed the anchor report by median 9.3 ms, min 3.1 ms (Rune's own reports) |
| Real title-bar drag | Followed. Out of place for median 24–27 ms, max 54 ms per step (window-system samples, two runs) | Followed **in jumps**. During AppKit's drag, Rune got the window position only about every 120 ms (6 updates for 30 steps), so the popup stayed behind by up to 24 pt for up to about 200 ms. Rune's own anchor → popup step took about 2 ms. **After the drag, the main window's root `on_press` ran and closed the popup as an outside press.** | Not measured |
| Scroll | Not measured: the synthetic wheel did not scroll the list | Followed. Wheel → anchor report about 14 ms, anchor report → popup in place median 15 ms (12–20 ms, window-system samples). **The anchor scrolled above the window's top edge, and the popup followed it there**, outside the window. | Followed. Trailed by median 3.7 ms, max 10.4 ms. **The anchor scrolled out of the viewport, and the popup kept following it**, over the title bar. |
| First show after a new placement | In place | **At the old place** (the screen's top-left corner) for about 250 ms, then moved. Later shows were in place. | In place |

On **Wayland** (GNOME), the overlay reported `availability=Unavailable` ("the platform could not
create its window or surface"). GNOME has no layer-shell, and winit 0.30.13 has no `xdg_popup`
[source]. The anchor reported its window-relative rectangle, with the origin at `(0, 0)`, as
documented.

On **macOS**, mouse events posted only to the test process did not reach Rune, so the press,
scroll and drag rows used real input. Each event was sent only after a check that the window under
the point belonged to the test app.

Other limits: the X11 numbers are Rune's own reports, and the Windows and macOS numbers are
window-system samples. No run had two displays with different scales.

Rune also has no rich tooltip. `El::help` is text only. Off macOS, Rune draws it inside the window
and clamps it there with a 4 pt margin (`help.rs:205-212`) [source]. `Tx::popup_menu` opens an
`NSMenu` on macOS only, and elsewhere returns `None` at once (`popup_menu/mod.rs:223-237`)
[source].

## Rune bugs found while measuring

Two Rune bugs, filed on 2026-11-08 as anomalyco/rune#315 and #316. Neither bug depends on `rune-window-chrome.patch`.

### 1. A touch drag on the title bar never starts ([anomalyco/rune#315](https://github.com/anomalyco/rune/issues/315))

**What we're trying to do.** On a touchscreen, dragging the title bar with a finger should move the
window, as it does with the pointer.

**Missing:** Rune's touch path (`window.rs::touch` → `Runtime::touch`) never sets a
`TitlebarAction`, so it never calls `drag_window()` for a finger [source]. On Wayland, winit is a
second blocker: `drag_window` uses the latest pointer button serial, with a TODO for touch serials
[source].

**Evidence.** With a virtual touchscreen in Mutter, a touch drag on the bar moved nothing, on
Wayland and on X11. On Wayland the client got `wl_touch.down` and `motion`, and sent no
`xdg_toplevel.move`.

### 2. A maximised window moved to a monitor with another scale draws at the wrong size ([anomalyco/rune#316](https://github.com/anomalyco/rune/issues/316))

**What we're trying to do.** On Windows, a maximised window that moves to a monitor with another
scale (Win+Shift+Left or Win+Shift+Right) should fill the new monitor and lay out at the new
scale.

**Missing:** for a maximised window, Windows sends `Resized` with the new size first, then
`WM_DPICHANGED` (`ScaleFactorChanged`). winit does not resize a maximised window after it [source].
Rune's `ScaleFactorChanged` handler on Windows (`crates/rune/src/window/events.rs`) takes the
current size as the old scale's size and rescales it again [source]. So Rune applies the scale
change twice.

**Fix.** Skip the second rescale when the window is maximised or full screen. winit uses the same
condition (`allow_resize`) [source]. Line numbers are for Rune `781e2b6` with
`rune-window-chrome.patch` applied.

```diff
--- a/crates/rune/src/window/events.rs
+++ b/crates/rune/src/window/events.rs
@@ -293,8 +293,10 @@ impl<S: 'static> Host<S> {
                 let scale = scale_factor as f32;
                 let size = l.window.inner_size();
                 // Still the old scale's size: Windows resizes the window after this event.
+                // Not for a maximised or full-screen window: winit does not resize it on a DPI
+                // change, and the Resized before this event already carried the new size.
                 #[cfg(target_os = "windows")]
-                let size = {
+                let size = if l.window.is_maximized() || l.window.fullscreen().is_some() { size } else {
                     let (width, height) = crate::window::frame::rescaled((size.width, size.height), f64::from(rt.env.scale), scale_factor);
                     winit::dpi::PhysicalSize::new(width, height)
                 };
```

**Evidence.** On Windows 11, a maximised window moved from 200 % to 100 % drew a 1280 × 696 px
frame in a 2560 × 1392 px client, and the rest was black. From 100 % to 200 %, the right half of
the bar was outside the window. With the fix, moves between 100 % and 125 %, 150 % or 200 % drew
correctly in both directions.

## Notes on the spike (not Rune bugs)

### The Wayland redraw stall is a Mutter bug on outputs without vsync timing

**Conclusion.** The stall comes from commit timing in Mutter, not from Rune and not from the FIFO
frame callback. When Mesa's commit carries a target time, Mutter holds it back until its next stage
frame. On the headless virtual monitor, that frame is scheduled about 16 hours ahead. An earlier
version of this note blamed the FIFO frame callback; that was wrong.

**What the first run saw.** On the headless **Wayland** set-up, in 7 of 8 Mutter-side maximises
with the pointer outside the window, the client acknowledged `configure(1600, 968)` at once but drew
nothing for at least 4 s. One drew after 34 ms. All 8 restores drew within 16–35 ms. Rune's last
frame before the maximise asked for a frame callback, and Mutter did not send it until something
else made it repaint (in one trial 4.05 s later). winit sends no `RedrawRequested` while a frame
callback is pending (`event_loop/mod.rs:486`) [source], so Rune ran its `Resized` handler but drew
no new frame.

**The test that found the trigger.** Patched spike on headless Mutter, 4 Mutter-side maximises and 4
restores per present mode, no input to the app, with Mutter's frame-clock log:

| Present mode | Maximises with no new frame for 4 s | Mutter's frame clock |
| --- | --- | --- |
| FIFO, Mesa's default (commits with `wp_commit_timer_v1.set_timestamp` and `wp_fifo_v1.set_barrier`) | **2 of 4** | stuck in `scheduled-later` for 3.7–8.7 s |
| FIFO with `MESA_VK_WSI_DEBUG=nowlts` (barrier, no timestamp) | 0 of 4 (11–18 ms) | never `scheduled-later` |
| `MESA_VK_WSI_PRESENT_MODE=mailbox` (neither) | 0 of 4 (12–25 ms) | never `scheduled-later` |

So the trigger is the target time on the commit. FIFO without the timestamp does not stall. Even the
FIFO trials that did not stall at once stopped after about 17 compositor frames (about 290 ms).

**Why** [source], read in Mutter 50.1 and Mesa 26.0.8, and checked line by line:

1. Mesa adds a target time to each FIFO commit when the compositor offers both `wp_fifo_v1` and
   `wp_commit_timing_v1` (`src/vulkan/wsi/wsi_common_wayland.c:3091`, `:2974`).
2. Mutter does not apply a commit with a target time at once. It queues it and asks the frame clock
   for a future update (`src/wayland/meta-wayland-transaction.c:504–524`). It applies such commits
   only during a stage frame (`src/wayland/meta-wayland.c:372–390`).
3. The headless virtual monitor reports each frame with a fake swap without the VSYNC flag
   (`src/backends/meta-stage-impl.c:308–319`, `src/backends/meta-stage-view.c:199–227`).
4. Without VSYNC, `calculate_next_update_time_us()` returns a next presentation time of 0
   (`clutter/clutter/clutter-frame-clock.c:887–902`).
5. `clutter_frame_clock_schedule_update_later()` does not handle 0 (`clutter-frame-clock.c:1381–1403`).
   It computes a wake-up time of about twice the monotonic clock, about 16 hours ahead on this
   machine. The clock waits until any other update is scheduled, for example by a pointer event.

A real output reports VSYNC, so the target is met within one refresh. This explains why the stall
did not happen anywhere else:

- **Physical display** (real GNOME session, Mutter 50.1): maximises and restores at 100 %, 125 %,
  133 %, 167 %, 200 % and 250 %. A new frame followed every size-changing `configure` within
  7–42 ms, and no frame callback waited more than 40 ms. Mesa used the same FIFO path as in the
  headless run.
- **KWin 6.6.6**: 12 of 12 maximises and restores from a KWin script drew within 7–17 ms. Mesa used
  `wp_fifo_v1` here too.
- **Sway 1.11**: 10 of 10 drew within 9–18 ms. Sway does not offer `wp_fifo_v1`.
- **Hyprland 0.53.3**: 13 of 13 drew within 8–36 ms. Mesa used `wp_fifo_v1` here too.
- **xfwm4 4.20.0** (X11): 6 of 6 drew within 25–29 ms.

**What this means for Ruwel.** Rune needs no change for real displays. For tests under headless
Mutter, `MESA_VK_WSI_DEBUG=nowlts` avoids the stall. Not done: a Mutter build with a fix, and a
search of Mutter's issue tracker for this bug. On the physical display the app asked for each
maximise; a maximise started by Mutter there needs keyboard or pointer input, so it was not run.

### In the spike: the window opens at 640 × 400 and restores to 640 × 400

The spike asks for 640 × 360 dp and sets no minimum size, so Rune's default minimum of 420 × 400
applies (`DEFAULT_MIN_SIZE` in `windows.rs`) [source]. Windows, headless Mutter and xfwm4 opened it
at 640 × 400. KWin and Sway map it at 640 × 360, below the minimum. Openbox and KWin on X11 opened it at
640 × 400. On the physical display, Wayland
at both scales opened it at 640 × 360 dp, and after a maximise and restore it came back at
640 × 400 dp. X11 does the same. Once, at 133 % on X11, the spike started at 640 × 567 dp, with
`WM_NORMAL_HINTS` that look computed at scale 2.83 (3840 px across the 360 mm that Xwayland
reports). Later starts were 640 × 400 dp; it did not happen again.

### In the spike: the north-east corner strip covers the close button

On Wayland, at the north-east resize corner, the spike's close button shows its red hover, but a
press resizes (edge 9). The 8 dp corner strip lies over the button. The real title bar in epic #4
must keep resize strips off the controls. The north strip over the other controls was not
checked.

### In the spike: size changes animated for about 0.7 s

**Rune does not animate the window frame. It animates the content when the view re-runs in the same
commit as a resize.** The first version of the patch did that on every maximise and restore. The
patch now settles that commit, so the new layout lands in one frame. The same can still happen with
any other state change that lands in the resize commit.

Measured before the fix: after a maximise or restore, the spike's controls slid to their new place
and the border faded in. On Wayland with mailbox: 45 frames in 742 ms after the restore
`configure`. On X11: the close button reached its place by 400 ms and the border by 800 ms, and
46–50 frames per transition. Mid-animation the close button is cut off at the right edge. A native
title bar does not animate. On X11 this burst of frames also left the X server's copy of the window
stale (stall B under X11).

Why [source], in Rune `781e2b6`:

1. Nothing animates the frame. Neither Rune nor winit calls `setFrame:display:animate:` on macOS,
   and `Tx::resize_window` (`el/tx.rs:230-240`), the only animated window resize, is not used by
   the spike.
2. A resize alone is a relayout. `Runtime::change_viewport` sets `relayout`
   (`runtime/frame.rs:30-45`), and the commit is a relayout only when the view did not run and
   nothing is dirty (`runtime/frame.rs:541-542`).
3. A relayout lands at once (`layout_instant`, `runtime/commit/apply.rs:349`). Anything else moves
   on the node's spring, by default `Spring::new(0.3, 0.0)` (`runtime/commit/measure.rs:427`,
   `crates/rune-motion/src/tokens.rs:18`, `41`).
4. The first version of the patch set `dirty` when the maximised state changed, in the `Resized`
   handler, so the view re-ran in the resize commit. On macOS, `set_titlebar_inset` also sets
   `dirty` when the inset changes (`runtime/system_settings.rs:33-37`), so entering or leaving full
   screen should animate too. That is read in source, not measured.

Measured with Rune's own headless trace of the unpatched spike on macOS, at 60 Hz with a virtual
clock: a resize alone reached its new layout in the next frame. A resize and a focus loss in the
same frame moved every element on its spring for 700 ms (42 frames). When the focus change came one
frame earlier, the resize landed at once. So the two must share a commit.

For epic #4 (not tested): a title bar must not take its layout from a state that changes in the
resize commit, or that commit must be settled (as the patch now does) or sent with `Tx::instant`.

## What `rune-window-chrome.patch` changes

The patch is in the repository root, next to `rune-on_focus_change.patch`. It applies to Rune
`781e2b6` on top of that patch, and also alone (checked with `git apply --check` on a fresh clone).
`setup.sh` does not apply it. To try it:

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

Behaviour changes [source]:

- A press on a `.window_resize()` element calls `drag_resize_window` inside the same mouse-down, as
  `.window_drag()` does for `drag_window`.
- A secondary press on the empty space of a `.window_drag()` region (no handler of its own, no context
  menu above it) calls `show_window_menu` inside the press. On macOS winit does nothing.
- `Tx::minimize` minimises a borderless window on Windows and Linux. A borderless macOS window still
  ignores it.
- The host sets the maximised state on every `Resized` event. winit has no event for maximise itself.
  A change of that state settles the commit (`settle_all`), so the new layout lands in the same
  frame as the resize and does not spring (stall B under X11).
- On X11 only, after `set_maximized` or `set_minimized`, the event loop wakes every 16 ms for 1 s
  (`WM_ANSWER` in `window/shell_requests.rs`). This lets winit read the window manager's answer when
  Mesa's swapchain thread has already queued it (stall A under X11). It costs about 60 empty loop
  turns per request. Wayland, Windows and macOS are unchanged.
- It adds three Rune unit tests in `runtime/tests/pointer_hit.rs`:
  `window_resize_edges_resize_and_a_title_bar_opens_the_window_menu`,
  `toggle_maximize_reaches_the_shell_and_the_view_reads_the_maximized_state`, and
  `a_maximize_lands_its_layout_with_the_resize_as_a_native_frame_does`. The third one resizes the
  viewport and sets the maximised state in the same frame, and checks that a button at the right
  edge is at its new place in that first frame. With `settle_all` changed back to `dirty = true`, it
  fails (the button is at x = 165.4 instead of 560). Stall A needs a live X server and Mesa's
  swapchain threads, so it has no unit test; the trial counts under X11 are its test. A changelog
  fragment is included, as Rune's rules ask.

Known shortcuts in the patch, to fix in the real Rune PR [source]:

- `window_maximized` and `maximize_request` are plain `Runtime` fields, next to `titlebar_inset` and
  `minimize_request`. Rune's rules ask for new state in the owning subsystem's struct.
- Adding variants to the public `TitlebarAction` and `Cursor` enums can break an app that matches on
  them. `Cursor` is `#[non_exhaustive]`; `TitlebarAction` is not.

## The prototype

`rune-intui/examples/chrome_spike.rs` asks for a 640 × 360 window with Jewel's dark title bar
colours: a 40 dp bar, a centred title, minimise, maximise and close buttons on the right, and a
1 dp border that is dropped while the window is maximised. The title dims when the window is
inactive. On macOS it keeps the traffic lights. On Windows, headless Mutter and xfwm4 the window
opened at 640 × 400, because Rune applies its default minimum size of 420 × 400 (see "Notes on the
spike").

- Without `--features window-chrome-patch` it builds against Rune as `setup.sh` leaves it. Drag,
  double-click and close work; the other buttons do nothing useful.
- With the feature and the patch applied, the buttons, resize edges (4 dp edges, 8 dp corners) and
  the window menu are wired up.

`rune-intui/tests/window_chrome.rs` checks, through Rune's public API, what the title bar relies on:
each resize edge asks for a resize from its own edge and shows its resize cursor unless it sets its
own, a button inside the bar keeps its press, a secondary press on empty bar space asks for the
window menu (but not on a button or on an element with its own context menu), and the view re-runs
when the window's maximised state changes. It runs only with `--features window-chrome-patch`.

The control glyphs are plain shapes and the button colours are a guess (the showcase's hover colour
and `#E81123` for close). They are not checked against Jewel's `IntUiTitleBarStyling`.

The prototype has no pixel parity check or visual regression test. This is on purpose: it is a
throwaway spike, not a Ruwel component. The sub-issue of epic #4 that builds the real title bar must
add a title bar fixture to the oracle (`Main.kt`) and the harness (`parity.rs`, `run_parity.sh`),
with its scenarios and goldens, as `AGENTS.md` requires for every component.

Builds and tests:

| Command | Where | Result |
| --- | --- | --- |
| `cargo build --example chrome_spike` (unpatched Rune) | Linux build; Wayland machine; Windows | builds; no warnings on Linux, one `dead_code` warning in Rune on Windows |
| `cargo build --example chrome_spike --features window-chrome-patch` (patched Rune) | Linux build; Wayland machine; Windows | builds, no warnings on Linux |
| `cargo test --features window-chrome-patch --test window_chrome` (patched Rune) | Linux build; Wayland machine | **4 passed**, 0 failed |
| `cargo test -p rune --lib -- pointer_hit` (patched Rune, in `vendor/rune`) | Wayland machine | **15 passed**, 0 failed, 1500 filtered out; 7 min 28 s; peak resident memory 27,188,652 kB, about 27 GB (`/usr/bin/time -v`). This was the patch before the X11 fix. |
| `cargo check -p rune --lib --tests` (patched Rune) | Linux build | passes |
| `cargo test` in `rune-intui` (unpatched Rune) | Linux build | passes; `window_chrome` is skipped without the feature |
| With the X11 fix: `cargo test -p rune --lib -- pointer_hit` (`CARGO_BUILD_JOBS=2`, debug info off) | macOS: a fresh clone of Rune `781e2b6`, and again in this branch's `vendor/rune` after `./setup.sh` | **16 passed**, 0 failed, both times, including the new test; builds of 6 min 49 s and 6 min 9 s. On the Wayland machine the compiler was killed for lack of memory at a 14 GB cap. |
| With the X11 fix: `cargo test --features window-chrome-patch --test window_chrome` | Wayland machine; macOS | **4 passed**, 0 failed, on both |
| With the X11 fix: `cargo build --example chrome_spike --features window-chrome-patch` | macOS | builds, no warnings |
| `cargo test` in `rune-intui` (unpatched Rune) | macOS, after `./setup.sh` | passes (143 tests) |

The `pointer_hit` run explains why the Linux build machine could not run it: the compiler was killed
for lack of memory three times there. Run it on a machine with more than 27 GB of free memory.

Headless renders of the patched prototype at 2x on the Linux build machine, from
`cargo run --example chrome_spike --features window-chrome-patch -- --snap out.png --scene active --scale 2`.
They show the layout only: the headless renderer draws no OS window.

| Active window | Inactive window |
| --- | --- |
| ![Chrome spike, active](img/chrome-spike-active.png) | ![Chrome spike, inactive](img/chrome-spike-inactive.png) |

## Proposed Rune issues

Proposals 1 to 6 were filed on anomalyco/rune on 2026-11-08 as anomalyco/rune#309 to #314, in the order Ruwel needs them. Proposal 7 was filed on 2026-11-22 as [anomalyco/rune#1368](https://github.com/anomalyco/rune/issues/1368). Proposal 8 was not filed as written here. Its need was filed on 2026-11-22, in a later form, as [anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369) (a popup of the window's tree, shown in a native window of its own). Its keyboard part is [anomalyco/rune#1365](https://github.com/anomalyco/rune/issues/1365) (key layers). The same day, [anomalyco/rune#1366](https://github.com/anomalyco/rune/issues/1366) (elements that block the hover of what is under them) and [anomalyco/rune#1367](https://github.com/anomalyco/rune/issues/1367) (observe a press without taking it) were filed. Each one says what we are trying to do, what is missing, an API sketch and the measured facts behind it. The full measurements are in the platform sections above.

### 1. Resize a borderless window from edges the app draws ([anomalyco/rune#309](https://github.com/anomalyco/rune/issues/309))

**What we're trying to do.** Our app draws its own title bar in a borderless window. The window
should still resize from its edges, like any other window.

**Missing:** a way to start a resize from an element. Today a borderless Rune window cannot be
resized with the pointer on Windows, X11 or Wayland. winit already has `drag_resize_window`.

**API sketch.** `El::window_resize(WindowEdge)`, handled like `.window_drag()`: a press calls
winit's `drag_resize_window` inside the mouse-down event. The element shows
`Cursor::WindowResize(edge)` unless it sets its own cursor. On macOS it does nothing.

**Evidence.** A prototype of this API resized the window from its edges and corners on Windows 11,
on Wayland (Mutter, KWin, Sway) and on X11 (Mutter, xfwm4, Openbox, KWin). The 8 resize cursors
were right on every Linux window manager tested.

### 2. Maximise, minimise and the maximised state ([anomalyco/rune#310](https://github.com/anomalyco/rune/issues/310))

**What we're trying to do.** Our title bar has its own minimise and maximise buttons. The maximise
icon must follow the real window state, however it changed: the button, a double-click, a keyboard
shortcut or the window manager.

**Missing:** Rune ignores `Tx::minimize` on a borderless window. It has no maximise request. The
view cannot read whether the window is maximised.

**API sketch.** `Tx::toggle_maximize()` (or `Tx::set_maximized(bool)`), and
`Cx::window_maximized() -> bool`, updated on each resize. `Tx::minimize()` also minimises
borderless windows, except on macOS. Later, `Cx::window_state()` can also report full screen and
the tiled edges ([anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313)).

**Evidence.** A prototype of these calls worked on Windows 11, on Mutter (Wayland and X11), on KWin
(Wayland and X11), on xfwm4 and on Openbox. The icon followed the buttons, double-clicks, keyboard
shortcuts and window manager actions. Sway ignores both requests ([anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313)).

### 3. Native caption buttons on Windows ([anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311))

**What we're trying to do.** On Windows, the app's content should reach the top edge of the window
and still keep Windows' own minimise, maximise and close buttons, with their hover, press,
tooltips and the Snap layouts flyout. The app draws the rest of the title bar.

**Missing:** Rune cannot keep the native caption buttons over its GPU surface. This needs:

1. A decorated window with a window subclass (`SetWindowSubclass`). winit's message hook never
   sees `WM_NCHITTEST`.
2. In the subclass: `DwmDefWindowProc` first. `WM_NCCALCSIZE` that puts the client top at the
   window top. `DwmExtendFrameIntoClientArea` with the bar height as the top margin, plus the frame
   inset while maximised. `WM_NCHITTEST` that answers `HTTOP` on a thin top strip, `HTCAPTION`
   over `.window_drag()` space, and the default answer elsewhere.
3. A surface that is transparent at least under the buttons: `DxgiFromVisual`, premultiplied alpha
   and no redirection bitmap.
4. The caption colour, through `DWMWA_CAPTION_COLOR` and `DWMWA_USE_IMMERSIVE_DARK_MODE`.
5. The maximised state ([anomalyco/rune#310](https://github.com/anomalyco/rune/issues/310)). While maximised, the app moves its bar down by the
   frame inset, `GetSystemMetricsForDpi(SM_CYSIZEFRAME) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER)`
   for the window's DPI.
6. The button rectangle. While maximised, `DWMWA_CAPTION_BUTTON_BOUNDS` ignores the frame inset,
   so Rune must move it down by the inset before it gives it to the app.
7. Its own `WM_DPICHANGED` handling. winit's handler adds back the caption height that the
   subclass removed, so the window grows on every move to a monitor with another scale.

**API sketch.** A platform-neutral `Chrome` setting, such as `native_window_buttons: bool`. On
Windows, when it is on, Rune sets up the window as above and reports the corrected button
rectangle, for example `Cx::caption_buttons() -> Rect`. On macOS, when it is off, Rune passes
winit's `with_titlebar_buttons_hidden(true)`. On Linux it is ignored, and the app draws its own
buttons ([anomalyco/rune#309](https://github.com/anomalyco/rune/issues/309), [anomalyco/rune#310](https://github.com/anomalyco/rune/issues/310)).

**Evidence.** A test program on winit 0.30.13 and wgpu 30.0.1 (DX12) showed working native buttons
on Windows 11 at 100 %, 125 %, 150 % and 200 %. They worked under a fully transparent bar, and
under an opaque bar with a transparent hole (100 % and 200 %). The maximised frame inset was 8, 9,
11 and 13 px, and the raw button bounds were 8 px (100 %) and 13 px (200 %) too high.

### 4. Shadow and corners for borderless windows on Windows ([anomalyco/rune#312](https://github.com/anomalyco/rune/issues/312))

**What we're trying to do.** A borderless window on Windows 11 should keep the system shadow and
rounded corners, like every other window. This matters only for apps that do not use the native
caption buttons of [anomalyco/rune#311](https://github.com/anomalyco/rune/issues/311).

**Missing:** Rune has no option for winit's `with_undecorated_shadow(true)`, so a borderless
window has square corners and no shadow.

**API sketch.** A `WindowsWindowOptions`, like `MacWindowOptions`: `.undecorated_shadow(bool)` and
`.corner_preference(Round | RoundSmall | DoNotRound)`, applied at creation and on recreation.

**Evidence.** On Windows 11, `with_undecorated_shadow(true)` gave a shadow, round corners and a
system border (1 px at 100 %, 2 px at 200 %). The client area then starts 1 px down and loses its
bottom row, and at 200 % the border also covers its top row. `with_corner_preference(Round)` added
nothing visible.

### 5. Window menu on X11, and tiled states on X11 and Wayland ([anomalyco/rune#313](https://github.com/anomalyco/rune/issues/313))

**What we're trying to do.** Right-click on the title bar should open the window manager's window
menu on X11 too. A tiled window should drop its border, as a maximised one does. When the
compositor draws its own frame, or does not support maximise, minimise or the window menu, the app
should hide its own title bar or those buttons.

**Missing:**

- winit's X11 `show_window_menu` is an empty function [source], so right-click opens nothing on
  X11.
- Rune does not report the tiled edges. Wayland sends them in `xdg_toplevel.configure`, and on X11
  only `_GTK_EDGE_CONSTRAINTS` carries them. winit passes neither to the app [source].
- Rune does not report the decoration mode that the compositor chose, or the compositor's
  `xdg_toplevel.wm_capabilities`. winit 0.30.13 does not read `wm_capabilities` [source].

**API sketch.** On X11, send `_GTK_SHOW_WINDOW_MENU` when the window manager lists it in
`_NET_SUPPORTED`, and otherwise do nothing. Report the tiled edges through `Cx::window_state()`.
Expose the decoration mode and the capabilities (window menu, maximise, minimise); on X11 they can
come from `_NET_SUPPORTED`. Parts of this probably belong in winit first. Lower priority than
[anomalyco/rune#309](https://github.com/anomalyco/rune/issues/309) to [anomalyco/rune#312](https://github.com/anomalyco/rune/issues/312).

**Evidence.**

- `_GTK_SHOW_WINDOW_MENU` opened the menu on Mutter, xfwm4 and KWin X11. Openbox and Hyprland do
  not support it.
- Mutter, KWin and Sway send tiled states on Wayland. On X11 only Mutter sets
  `_GTK_EDGE_CONSTRAINTS`; xfwm4 and KWin X11 tile with no readable state.
- Tiled Sway and Hyprland answer a request for client-side mode with server-side mode, and tiled
  Sway draws a second title bar. Sway lists only `fullscreen` in `wm_capabilities`, Hyprland
  `fullscreen maximize`. Hyprland reports `maximized` and all four `tiled_*` states for every
  window.

### 6. Represented file and edited state for macOS windows ([anomalyco/rune#314](https://github.com/anomalyco/rune/issues/314))

**What we're trying to do.** A document-based app shows the file that a window edits in the title
bar, as other Mac apps do: the proxy icon next to the title, with its path menu and drag, and a dot
in the close button while the document has unsaved changes. AppKit does this when the app sets
`NSWindow.representedURL` and `documentEdited`.

**Missing:**

1. A way to set the represented file of a window, kept across native recreation.
2. A way to set the edited state at any time. winit has `WindowExtMacOS::set_document_edited`, but
   Rune keeps the winit window private [source].
3. A way to keep the title, and so the proxy icon, visible with a full-size content view.
4. Optional: a way to make the title show the file name (`setTitleWithRepresentedFilename:`).

**API sketch.**

```rust
// Window creation: kept across native recreation. Ignored on other platforms.
App::new(spec).macos_window(
    MacWindowOptions::default()
        .represented_file("/path/to/file.txt")   // NSWindow.representedURL
        .title_from_file(false),                  // true: the title is the file name
);

// Full-size content with the native title (and proxy icon) still visible.
app.chrome(Chrome { full_size_content: true, show_title: true, ..Chrome::DEFAULT });

// At run time, from event handlers. No-ops on other platforms.
tx.set_represented_file(Some(path));   // None clears it
tx.set_document_edited(true);           // the dot in the close button
```

**Evidence.** On macOS 27.2, a titled Rune window with `representedURL` set through AppKit showed
the proxy icon, the path menu and the edited dot, as a plain AppKit window does. With
`Chrome { full_size_content: true }`, Rune hides the title and AppKit creates no proxy icon. The
edited dot still shows. A drag of the proxy icon by hand worked in the Rune window while
`documentEdited` was false, and did nothing while it was true, as in a plain AppKit window.

This result was added to anomalyco/rune#314 as a comment
([issuecomment-6724577112](https://github.com/anomalyco/rune/issues/314#issuecomment-6724577112)).

### 7. Full-screen title bar on macOS: native and IntelliJ-like ([anomalyco/rune#1368](https://github.com/anomalyco/rune/issues/1368))

**What we're trying to do.** Our app supports two full-screen styles on macOS. It chooses one per
window and can switch at runtime.

- **Native.** This is AppKit's behaviour, and Rune does it today. The window buttons are hidden.
  When the pointer reaches the top, the menu bar and AppKit's title bar, with the buttons, slide in
  over the top of the app's own bar.
- **In-bar, like IntelliJ.** The app's own bar stays fully visible. AppKit's title bar never
  appears and never takes input. The three window buttons sit inside the app's bar, at a place the
  app chooses. While the pointer is away, they are plain dots in a colour the app chooses. When the
  pointer is over them, close and zoom (exit full screen) work as normal buttons. Minimise stays a
  dot. The menu bar still slides in at the top as usual.

In both styles the view can tell that the window is in full screen. It re-runs when the window
enters or leaves full screen, at the start of the animation.

**Missing:**

1. A full-screen state that the view can read, which re-runs the view when it changes. Today the
   only signal is `titlebar_inset() == 0`, and that also means "buttons hidden".
2. A full-screen style per window, with Native as the default, that can change at runtime. Today
   `Chrome` is set once for the app.
3. For the in-bar style:
   - hide AppKit's full-screen title bar, so that it is not drawn and takes no clicks;
   - put the buttons in the content view, at a given strip origin;
   - draw the idle dots in a given colour, and repaint them at once when the colour changes;
   - report the strip's trailing edge as `titlebar_inset()`.

**API sketch.**

```rust
pub enum FullScreenChrome {
    Native,                                   // default: AppKit's bar and buttons, as today
    InBar { strip_origin: (f32, f32),         // the strip's top-left, in points, e.g. (6.0, 9.0)
            idle_dots: Option<Color> },       // None: always show the real buttons
}

app.chrome(Chrome { full_size_content: true, traffic_lights: Some((14.0, 13.0)),
                    drag_regions: true, full_screen: FullScreenChrome::Native });

// In the view. Both re-run the view when they change.
if cx.is_full_screen() { /* ... */ }
let inset = cx.titlebar_inset();             // in full screen: InBar 80.0, Native 0.0

// At runtime, for the window that runs the handler (a menu action, a theme switch).
tx.set_full_screen_chrome(FullScreenChrome::InBar { strip_origin: (6.0, 9.0),
                                                    idle_dots: Some(dark_dots) });
tx.set_full_screen_dots(Color::rgb(0x57, 0x5A, 0x5C)); // repaints at once
```

**Evidence.** On macOS 27.2, AppKit's light bar (32 pt for Rune, 28 pt for Jewel) covers the app's
dark bar on hover. Jewel's in-bar style draws 12 pt dots centred at y = 18 pt, with hover over
x 6–80 pt. Its invisible 44 pt AppKit bar window took a click in 1 of 2 runs.

### 8. Popups anchored to an element (dropdowns, rich tooltips, menus)

**Status:** not filed as written here. The need was filed on 2026-11-22, in a later form, as
[anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369). The keys for an open popup
are [anomalyco/rune#1365](https://github.com/anomalyco/rune/issues/1365).

**What we're trying to do.** Our app draws Int UI dropdown lists, combo boxes, menus and submenus,
context menus, and plain and rich tooltips. Each one opens next to an element and can extend past
the window edge, as IntelliJ's popups do.

- A popup belongs to one window. It stays just above that window, and hides and moves with it.
- It never takes the active state or the keyboard from that window. The window forwards keys to it.
- Rune places it next to the anchor, flips it when there is not enough room, and keeps it inside
  the work area of the anchor's display.
- It follows the anchor through scrolling and window moves, and it is in place from the first
  frame it shows.
- It closes on a press outside it (also in another app), on Escape, when its window becomes
  inactive, and when the anchor leaves the visible area.
- A popup's content is a view of its window's state, so a handler in the popup changes that state
  directly.

**Missing:**

1. A popup surface that the app opens when the user acts, in any number (submenus), owned by one
   window. Overlays are declared once when the app is built and belong to no window. On macOS they
   sit at status level on every Space.
2. A popup view that reads the owner window's state.
3. Placement against an anchor, with flip rules and a clamp to the screen work area, and a report of
   the result.
4. Dismissal on a press outside the popup, also in another app, and on deactivation, without false
   signals. On Windows, a press on an overlay gives the owner window a short `Focused(false)`.
5. A rule for an anchor that scrolls out of view. Today the overlay keeps following it.
6. Placement before the first show. On macOS, the first show after a new placement appears at the
   old place for about 250 ms.
7. A title-bar drag must not count as an outside press. On macOS, the window's root `on_press` ran
   after a title-bar drag and closed the popup.
8. A tooltip surface with any `El` content. `El::help` is text only, and off macOS it is clamped
   inside the window.
9. A popup on Wayland. Overlays need layer-shell, which GNOME does not have, and winit 0.30 has no
   `xdg_popup`.

**API sketch.**

```rust
impl Tx {
    /// Opens a popup owned by this window. Its view reads this window's state `S`.
    pub fn open_popup<S: 'static>(&mut self, anchor: impl Into<PopupAnchor>, spec: PopupSpec<S>) -> PopupId;
    pub fn close_popup(&mut self, id: PopupId);
}

pub enum PopupAnchor {                 // Rune's type for popup_menu, with two new variants
    Key(String),                       // an element: Rune tracks its drawn rect (scroll, moves)
    Point(f32, f32),                   // a point in window points (a context menu)
    Rect([f32; 4]),                    // new: a rect in window points
    Pointer { offset: (f32, f32) },    // new: the pointer position now (tooltips)
}

pub struct PopupSpec<S: 'static> {
    pub view: fn(&S, &mut Cx<S>) -> El,
    pub size: Option<(f32, f32)>,      // None: measure the view, up to max_size
    pub max_size: Option<(f32, f32)>,
    pub placement: Placement,          // e.g. Placement::below_start()
    pub flip: Flip,                    // e.g. Flip::Vertical | Flip::Horizontal
    pub gap: f32,
    pub screen_margin: f32,            // clamp into the anchor display's work area minus this
    pub dismiss: Dismiss,              // OnOutsidePress | OnEscape | OnOwnerDeactivate | OnAnchorHidden
    pub dismiss_except: Vec<String>,   // elements whose press does not dismiss (a combo box's field)
    pub keys: PopupKeys,               // OwnerForwards (default) | None
    pub input: OverlayInput,           // All (menus) | None (plain tooltips)
    pub on_dismiss: Option<fn(&mut S, DismissReason, &mut Tx)>,
    pub on_anchor_move: AnchorMove,    // Follow (default) | Close
}
```

- Rune reports the resolved placement (`PopupInfo { rect, flipped }`), so a menu can draw its
  corners on the right side.
- A submenu uses an element of the parent popup as its anchor. Closing a parent closes its children.
- A tooltip is a popup with `input: None`, a delay, and dismissal on pointer leave, press or key.
  `El::tooltip(fn(&S) -> El)` can build on it. `El::help` stays native on macOS.
- In headless runs, the popup shows in `--tree` with its rectangle, so tests can check placement.

**Per-platform notes.**

| Platform | Surface and owner | Activation and outside press | Window moves |
| --- | --- | --- | --- |
| macOS | Borderless non-activating `NSPanel`, added with `addChildWindow:ordered:` to the owner. The owner's level, without `CanJoinAllSpaces`. | Never key. A local `NSEvent` monitor for presses in the app, and `NSApplicationDidResignActiveNotification` for other apps. | A child window: AppKit moves it with its parent in the same step, also during a live title-bar drag. This is needed because Rune gets the window position only about every 120 ms during that drag, so a separate panel trails by up to 24 pt. |
| Windows | `WS_POPUP` with `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW`, **owned** by the main window (winit's `with_owner_window`), not topmost. | `WM_MOUSEACTIVATE` answers `MA_NOACTIVATE`, and the owner reports no focus loss for a press on the popup. Other apps: the owner's `WM_ACTIVATEAPP`. | Move the popup on the owner's `WM_WINDOWPOSCHANGED`, together with the owner (`DeferWindowPos`), to remove the lag. |
| X11 | Override-redirect window with type `DROPDOWN_MENU`, `POPUP_MENU` or `TOOLTIP`, and `WM_TRANSIENT_FOR` set to the owner. | `XGrabPointer` with `owner_events = true` for menus. | Move on the owner's `ConfigureNotify`. |
| Wayland | `xdg_popup` with an `xdg_positioner` (anchor rect, edge, gravity, flip and slide), parented to the owner's `xdg_surface`. Rune can create it next to winit's toplevel, as it does for layer-shell. | `xdg_popup.grab` for menus. The compositor sends `popup_done` on an outside press. | The compositor moves popups with the parent. `set_reactive` and `reposition` for anchor moves. |

**Evidence.** On Windows 11, macOS 27.2 and X11, an overlay at an element's screen rectangle extended
past the window, and the owner window kept the keyboard. During a real title-bar drag it trailed by
median 24–27 ms on Windows, and by up to 24 pt and about 200 ms on macOS. A press on it gave the
owner a short `Focused(false)` on Windows, not on macOS. On macOS a title-bar drag closed it as an
outside press, and its first show appeared at the old place for about 250 ms. On GNOME Wayland it
could not be created.

## Not tested

These cannot be measured with the machines and tools we have now. Nothing above depends on them
being true. Smaller details that were not checked are marked in place above.

- **Windows 10.** Only Windows 11 was available. winit 0.31.0-beta.4 keeps a separate Windows 10
  path for the Win+Shift+Arrow placement [source], so that fix is also unverified there.
- **A physical touchscreen.** No machine has one. Touch came from a virtual touchscreen inside
  Mutter.
- **Alt+Space with the real keys on Windows.** PowerToys Run takes Alt+Space on the test machine,
  also when the keys are sent with `SendInput`, as virtual keys or as scan codes. The messages that
  Alt+Space sends were posted instead (measured above). Testing it needs a machine without
  PowerToys Run, or a change of its settings, which we did not make.
- **Input on the physical display.** The checks by hand ran in a remote-login session, which uses a
  virtual monitor. They were not repeated on the physical display.
- **macOS full screen on a display without a notch.** The test Mac has only its built-in display,
  which has a camera notch. On a display without one, a full-screen window should start at y = 0,
  and the menu bar would then slide over the app's own bar. This changes where the in-bar buttons of
  proposal 7 are safe from the menu bar.
- **Jewel's own window on Linux.** `DecoratedWindow` needs the JetBrains Runtime (JBR), and the
  Linux machine has only OpenJDK 21 and 25. The runs install nothing. So Jewel's resize border on
  Linux and whether JBR adds one are not known.
