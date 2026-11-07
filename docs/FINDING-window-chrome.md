# Finding: custom window chrome in Rune on Windows, Linux and macOS (issues #39 and #71)

## Conclusion

A title bar that matches Int UI needs changes in Rune on every platform. winit 0.30.13, which Rune
uses, already does much of the work, but Rune does not pass it through. Issue #71 ran every claim of
this finding on a real desktop: Windows 11, GNOME (Mutter) on Wayland and on Xwayland, and macOS.

- **Rune today.** A borderless window (`WindowOptions { borderless: true }`) with a `.window_drag()`
  bar can be dragged, double-clicked to maximise and restore, and closed. Nothing else works: Rune
  ignores `Tx::minimize` on a borderless window, and it has no maximise request, no resize from the
  edges, no window menu, and no read-out of the maximised state. Measured on all three Windows and
  Linux back ends.
- **`rune-window-chrome.patch`** passes through what winit already has: resize from the edges, the
  window menu, maximise and restore, minimise, and the maximised state. It works on Windows 11, on
  Wayland and on X11 (details in the platform sections).
- **Windows can keep its native caption buttons.** A window whose content reaches the top edge can
  keep Windows' own minimise, maximise and close buttons and the Snap layouts flyout over a wgpu
  surface. The surface must be transparent under the buttons. This was measured with a test program.
  It was not run inside Rune. So Rune should give apps the native buttons on Windows
  (Rune #? (proposal 3)), instead of making them draw their own.
- **GNOME has no native buttons for this kind of window.** Mutter offers no server-side
  decorations, so the app must draw its own buttons, as GTK4 apps do. Ruwel draws them on Linux.
- **macOS keeps the native traffic lights** in Ruwel's transparent title bar mode. The
  window's represented file (the proxy icon next to the title) is not reachable through Rune, and it
  cannot show at all while Rune hides the title (Rune #? (proposal 6)).
- **Two Rune bugs showed up during the measurements.** On Wayland, Rune does not draw a new frame
  after a resize that the compositor starts, until the next input event. A touch drag on the title
  bar never starts, because Rune's touch path never asks for a drag. Both are below, in
  "Rune bugs found while measuring".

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

So Jewel on Windows shows JBR's painted buttons. Rune #? (proposal 3), native buttons over the GPU
surface, is therefore more native than JBR. Pixel parity with Jewel would instead mean painting
buttons like JBR's. Which of the two Ruwel wants on Windows is a design decision for epic #4. On
Linux, Jewel draws its own buttons and a 1 dp border (`TitleBar.Linux.kt`, `DecoratedWindow.kt`)
[source].

## How each claim is marked

Everything in this finding was measured on a real desktop or build machine, unless it is tagged
**[source]**:

- **No tag**: measured. Each platform section names its set-up from the table below. The text says
  what was run and what was seen.
- **[source]**: read in the source of Rune `781e2b6`, winit 0.30.13, wgpu 30.0.1 or Jewel (`master`).

What could not be measured is not stated as a fact. It is in "Not tested" at the end, with the
reason.

### Where the measurements were made

| Tag | Machine and set-up | How input and state were read |
| --- | --- | --- |
| **Windows** | Windows 11 Pro build 26300 (`ver` 10.0.26300.9818). Two displays at different scales; only one, 2560 × 1440 at 100 % (96 DPI, taskbar 48 px), was reachable during the run. NVIDIA GeForce RTX 3080 Ti, DX12. Rust stable 1.99.1. Ruwel `e164815`, Rune `781e2b6` from `./setup.sh`, winit 0.30.13, wgpu 30.0.1. | A PowerShell agent on the interactive desktop: `CopyFromScreen` for screenshots, `mouse_event` and `keybd_event` for input, and `SendMessage(WM_NCHITTEST)`, `GetWindowRect`, `GetClientRect`, `GetWindowLongPtr`, `IsZoomed`, `IsIconic` and `DwmGetWindowAttribute` for state. All coordinates are physical pixels. |
| **Wayland** | Ubuntu 26.04.1, kernel 7.0.0-43, Intel UHD 630 with Mesa 26.0.8 (Vulkan). A separate headless GNOME Shell 50.1 / Mutter 50.1 (`gnome-shell --wayland --headless --virtual-monitor 1600x1000`, vanilla GNOME mode, scale 1). Rune `781e2b6`, winit 0.30.13. | Synthetic pointer, keyboard and touchscreen events from Clutter virtual devices inside that compositor. Mutter's own window state through `org.gnome.Shell.Eval`. Every Wayland request in `WAYLAND_DEBUG=1` logs. Screenshots with `Shell.Screenshot`. |
| **X11** | Xwayland under the same headless Mutter 50.1, with Mutter as the X11 window manager. It is not a native X11 window manager. | The same input and screenshots, plus `xprop` and `XFixesGetCursorImage`. |
| **macOS** | macOS 27.2 (build 26B123). Rune `781e2b6` from `./setup.sh`, winit 0.30.13. | A scratch crate that depends on `vendor/rune` and `objc2`. Synthetic events through `CGEventPost`. Window frames through `CGWindowListCopyWindowInfo`. |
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
Rune.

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
| Resize from the edges | **no**: `WM_NCHITTEST` answered `HTCLIENT` at all 17 points tested inside the window (corners, 0–5 px from each edge, bar, body); drags from the edge pixels did not resize | `.window_resize(WindowEdge)` works from all four edges and the SE and NW corners (W 640 → 740 wide; S 400 → 450 high; and so on); a drag 6 px from the edge did nothing; `WM_NCHITTEST` still answers `HTCLIENT`, because the strips are inside the content | native hit testing (Rune #? (proposal 3)) |
| Resize border of a normal decorated window | `HTLEFT` on the 8 px left of the visible content (7 px invisible border + 1 px), `HTNOWHERE` beyond; `DWMWA_EXTENDED_FRAME_BOUNDS` puts the visible edge 7 px inside the window rect (at 100 % only) | – | – |
| System menu, Alt+Space | `WM_SYSCOMMAND SC_KEYMENU` and a posted `WM_SYSKEYDOWN` space (what Alt+Space sends) opened the system menu: Restore, Move, Size, Minimise, Maximise, Close; Minimise from it worked | – | – |
| System menu, right-click on the bar | **no**: nothing opened | opened at the pointer on empty bar space; no menu on the maximise button | – |
| Snap layouts flyout | **no** after 2.5 s hover: `WM_NCHITTEST` answers `HTCLIENT` there | **no** | Rune #? (proposal 3) |
| Drop shadow and rounded corners | none: square corners, no shadow, no system border (pixel columns across each edge over a white and a black window, with `ncprobe hook`, below) | – | Rune #? (proposal 4) |
| Native caption buttons | not possible with a borderless window | not in the patch | Rune #? (proposal 3): measured to work with a test program, below |

### Notes

- **winit's undecorated shadow.** With `with_undecorated_shadow(true)` alone, Windows 11 draws a
  soft shadow (about 12 px), rounded corners and a 1 px system border. Adding
  `with_corner_preference(Round)` changes nothing visible (`ncprobe hook` over a white and a black window). winit's comment in
  `WM_NCCALCSIZE` says this mode adds a dark 1 px line
  at the top [source]. That line is not visible on Windows 11: row 0 has the same colour as the
  1 px system border on the other sides (`#2F2F2F` over black, `#B7B7B7` / `#AEAEAE` over white,
  active and inactive alike). The 1 px offset itself is real: the client starts at window y + 1,
  row 0 answers `HTTOP`, and the client's bottom row lies outside the window
  (`ClientToScreen`, `WM_NCHITTEST`, pixel rows).
- **A message hook cannot answer `WM_NCHITTEST`.** After 40 pointer moves and a click, winit's
  `with_msg_hook` had seen `WM_MOUSEMOVE` 45 times and `WM_NCHITTEST` 0 times. A `SetWindowSubclass`
  subclass on the same window saw `WM_NCHITTEST` 47 times (`ncprobe hook`). Rune
  needs a window subclass.
- **Over an `HTMAXBUTTON` area, the app gets no client mouse events.** The subclass saw
  `WM_NCMOUSEMOVE`, `WM_NCLBUTTONDOWN` and `WM_NCLBUTTONUP` with `wParam = HTMAXBUTTON`, and no
  `WM_MOUSEMOVE`. winit sent `CursorLeft` when the pointer entered the area, then no `CursorMoved`
  or `MouseInput` while it stayed there (`ncprobe htmax`). Windows still showed
  the Snap layouts flyout after a hover, and the release maximised the window.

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
| Hover close | the "Close" tooltip and the red highlight `#C42B1C` after a second move inside the button; a single jump from the content onto the button shows no red (see Rune #? (proposal 3)) |
| Hover maximise | highlight and the Snap layouts flyout |
| Press minimise, move away, release | pressed state, then cancelled: not minimised |
| Click minimise, maximise, restore, close | minimised; maximised (the glyph changes to restore); restored to 300,200; closed |
| Hover restore while maximised | highlight and the Snap layouts flyout |

**The app must move its bar while maximised.** A maximised window's top 8 px are off screen. In a
first version, the client top stayed 8 px below the window top when maximised, so the whole bar was
on screen. DWM still drew the buttons, but `DwmDefWindowProc` stopped answering hit tests (all
`HTCAPTION`), so the buttons did nothing. A 48 px frame margin did not help. Leaving the client top
at the window top fixed it: `HTMAXBUTTON` on y = 0–25, and all buttons work. So
the app must lay out its bar 8 px lower while the window is maximised. It needs the maximised state
for that (Rune #? (proposal 2)).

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
| Redraw after a compositor-driven resize | – | drawn at once after Mutter-side `maximize()` / `unmaximize()` with no input to the app; settled by about 800 ms (pixel probes at 100–1500 ms) | – |
| Resize from the edges | **no**: no change from a drag at the right edge | works from all 8 edges and corners: each 40 px drag resized in the right direction | – |
| Resize cursors | **no** diagonal cursors in `rune::Cursor` [source] | `Cursor::WindowResize(edge)`: `n-resize`, `s-resize`, `e-resize`, `w-resize`, `nw-resize`, `ne-resize`, `sw-resize`, `se-resize` (`XFixesGetCursorImage().name`) | – |
| Window menu on right-click | **no** menu | **no** menu: winit's X11 `show_window_menu` is empty [source] | Rune #? (proposal 5): `_GTK_SHOW_WINDOW_MENU`, measured to work on Mutter |
| Tiled states | Super+Left gave `_NET_WM_STATE = MAXIMIZED_VERT, FOCUSED` and `_GTK_EDGE_CONSTRAINTS = 89` (top, bottom and left tiled, right resizable, in GTK's bit layout) (`xprop`); winit does not read it [source] | – | Rune #? (proposal 5) |
| Touch drag on the bar | **no**: the window did not move (virtual touchscreen) | – | Rune bug, below |
| 1 dp border, active and inactive | – | active: 1 px `#43454A`, title `#DFE1E5`; inactive: 1 px `#393B40`, title `#6F737A`; maximised: no border (pixel rows of window-only screenshots) | – |
| Shadow | – | Mutter draws a drop shadow around the borderless window: the desktop next to the border is `#022F6A` against `#023C88` further out | – |

**`_GTK_SHOW_WINDOW_MENU` works on Mutter.** `xprop -root _NET_SUPPORTED` lists
`_GTK_SHOW_WINDOW_MENU`, `_GTK_FRAME_EXTENTS`, `_GTK_EDGE_CONSTRAINTS` and `_GTK_WORKAREAS`. A client
message sent by hand to the root window (`window` = the spike, `message_type` =
`_GTK_SHOW_WINDOW_MENU`, `format` 32, `data` = [2, x_root, y_root], with
`SubstructureRedirect|SubstructureNotify`, after `XUngrabPointer`) opened Mutter's window menu at
that point. Escape closed it and the spike kept focus.

## Wayland

Every row below was run on the **Wayland** set-up (Mutter 50.1) with `chrome_spike`, unpatched and
patched, with `WAYLAND_DEBUG=1`.

| Feature | Today (borderless, unpatched Rune) | With `rune-window-chrome.patch` | Needs more |
| --- | --- | --- | --- |
| No frame | works: no frame and no shadow from anyone; Mutter `decorated` = false | same (both builds were started) | – |
| Server-side decorations | Mutter offers no `zxdg_decoration_manager_v1` global, so there is nothing to negotiate (read-only `wl_registry` probe on the headless compositor and on a real GNOME session on the same machine; both list the same 40 interfaces) | – | – |
| Drag from empty bar space | works: `xdg_toplevel.move(wl_seat, 3)`, frame 480,336 → 580,436 | – | – |
| Touch drag on the bar | **no**: the client got `wl_touch.down` and `motion`, sent no `move`, and the window did not move (virtual touchscreen) | – | Rune bug, below |
| Double-click to maximise and restore | works: `set_maximized()`, later `unset_maximized()`; Mutter `is_maximized` toggled each time | – | – |
| Close button | works: surface destroyed, process exited | same (both builds) | – |
| Minimise button | **no**: no `set_minimized` | works: `set_minimized()`, Mutter `minimized` = true. Mutter lists 4 entries in `xdg_toplevel.wm_capabilities`, which with `xdg_wm_base` v7 are window menu, maximise, full screen and minimise (the array contents are read from its length, not decoded) | – |
| Maximise and restore button | **no** request; only the app's own guess flips the icon | `set_maximized()` → frame 0,32 1600 × 968; `unset_maximized()` → 640 × 400 | redraw stall, below |
| Icon follows the OS state | **no** read-out | "restore" after Super+Up, "maximise" after Super+Down | – |
| Redraw after a compositor-driven resize | **no**: right after a double-click maximise, the screen still showed the small window | **no** in 7 of 8 Mutter-side maximises (see "Rune bugs") | Rune bug, below |
| Resize from the edges | **no**: arrow cursor, no request, no size change at the right edge or 3 px outside it; Mutter adds no invisible resize border around this surface | works from all 8 edges and corners: `xdg_toplevel.resize` with edges 1 (N), 2 (S), 4 (W), 5 (NW), 6 (SW), 8 (E), 9 (NE), 10 (SE) | – |
| Resize cursors | – | `wp_cursor_shape_device_v1.set_shape`: n 19, ne 20, e 18, se 23, s 22, sw 24, w 25, nw 21 (`n_resize` … `nw_resize`) | – |
| Window menu on right-click | **no**: no request, no menu | `xdg_toplevel.show_window_menu(wl_seat, serial, 120, 20)`; Mutter's menu opened at the pointer with 9 items; its "Maximize" item maximised the window | – |
| Tiled states | Super+Left tiled the window (frame 0,32 800 × 968); `configure` then carried 4 states instead of 1 (`array[16]` against `array[4]`); the app still drew its border (the states themselves were not decoded). winit has no public API for them [source] | – | Rune #? (proposal 5) |
| 1 dp border, active and inactive | – | the same colours as on X11; no border when maximised | – |
| Shadow outside the window | – | none: `#023C88` right next to the border. On Wayland a shadow is the client's job. | – |
| Window position | no request gives a position; Mutter places the window (protocol log) | – | – |

| Active window | Inactive window (another window has focus) |
| --- | --- |
| ![Spike on Wayland, active: 1 px border #43454A](img/chrome-linux-border-active.png) | ![Spike on Wayland, inactive: 1 px border #393B40, dimmed title](img/chrome-linux-border-inactive.png) |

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
- **The inactive border colour is the spike's own choice** (`border.alpha(0.6)`), not a value read
  from Jewel [source]. Epic #4 must check it against Jewel's `TitleBarOnLinux`.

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

| Titled window: proxy icon and edited dot | Full-size content: no title, no proxy icon, edited dot |
| --- | --- |
| ![Titled macOS window with the proxy icon and the edited dot](img/chrome-macos-proxy-titled.png) | ![Full-size content macOS window with only the traffic lights](img/chrome-macos-proxy-fullsize.png) |

`representedURL` does not change the title text. `setTitleWithRepresentedFilename:` would. The
title stayed "Represented file check".

## Rune bugs found while measuring

Two Rune bugs, to file as bug reports next to the proposals. They do not depend on the patch.

### On Wayland, no new frame after a compositor-driven resize until the next input

**What we're trying to do.** When the compositor maximises, restores or tiles the window, the title
bar should show the new size at once, as on X11.

**What happens.** In 7 of 8 Mutter-side maximises with the pointer outside the window, the client
acknowledged `configure(1600, 968)` at once but drew nothing for at least 4 s (the end of the
measurement). One drew after 34 ms. All 8 restores drew within 16–35 ms. Super+Up drew by the end of
the key combo, because the key events wake the app.

The protocol log shows the cause chain (`WAYLAND_DEBUG=1`):

1. Rune's last frame before the maximise asks for a frame callback
   (`wl_surface.frame(new id wl_callback#69)`), and Mesa commits with `wp_fifo_v1.set_barrier` and
   `wait_barrier`.
2. Mutter does not send `wl_callback#69.done` for that frame. In one trial it came 4.05 s later, when
   the next restore made Mutter repaint.
3. The `configure(1600, 968)` arrives. winit sends `ack_configure`, `set_window_geometry` and
   `wp_viewport.set_destination(1600, 968)`. Mesa creates three new 1600 × 968 swapchain buffers
   within 9 ms, so Rune did run its `Resized` handler.
4. No `wl_surface.attach` follows until the frame callback arrives. Then Rune draws within 5–7 ms.

In the source [source]: Rune calls `request_redraw()` at the end of the `Resized` arm
(`window/events.rs`). Every present calls `pre_present_notify()` (`draw.rs:281`), which on Wayland
requests a frame callback. winit's Wayland event loop returns no `RedrawRequested` while
`frame_callback_state() == FrameCallbackState::Requested` (`event_loop/mod.rs:486`).

With `MESA_VK_WSI_PRESENT_MODE=mailbox`, the same build drew all 4 maximises and 4 restores within
20–48 ms.

**Missing:** a redraw for a compositor-driven resize that does not wait for a frame callback that
Mutter withholds after a FIFO present. Two fixes are possible, and neither was tried: present with
mailbox (or immediate) on Wayland when the surface supports it, or do not call `pre_present_notify`
when the FIFO present already paces the frames.

### A touch drag on the title bar never starts

**What we're trying to do.** On a touchscreen, dragging the title bar with a finger should move the
window, as with the pointer.

**What happens.** On Wayland and on X11, with a virtual touchscreen inside Mutter, a touch down on
the bar, 12 moves of 10 px and a touch up moved nothing. On Wayland, the client got `wl_touch.down`
and `motion` and sent no `xdg_toplevel.move`.

**Missing:** Rune's touch path (`window.rs::touch` → `Runtime::touch`) never sets a
`TitlebarAction`, so it never calls `drag_window()` for a finger [source]. After Rune is fixed, winit
is the second blocker on Wayland: `drag_window` uses the latest pointer button serial, with a TODO
for touch serials [source].

## Notes on the spike (not Rune bugs)

### In the spike: the north-east corner strip covers the close button

On Wayland, at the north-east resize corner, the spike's close button shows its red hover, but a
press resizes (edge 9). The 8 dp corner strip lies over the button. The real title bar in epic #4
must keep resize strips off the controls. The north strip over the other controls was not
checked.

### In the spike: size changes animate for about 0.7 s

After a maximise or restore, the spike's controls slide to their new place and the border fades in.
On Wayland with mailbox: 45 frames in 742 ms after the restore `configure`. On X11: the close button
reached its place by 400 ms and the border by 800 ms. Mid-animation the close button is cut off at
the right edge. A native title bar does not animate.

## What `rune-window-chrome.patch` changes

The patch is in the repository root, next to `rune-on_focus_change.patch`. It applies on top of that
patch. `setup.sh` does not apply it. To try it:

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
- It adds two Rune unit tests in `runtime/tests/pointer_hit.rs`:
  `window_resize_edges_resize_and_a_title_bar_opens_the_window_menu` and
  `toggle_maximize_reaches_the_shell_and_the_view_reads_the_maximized_state`. A changelog fragment is
  included, as Rune's rules ask.

Known shortcuts in the patch, to fix in the real Rune PR [source]:

- `window_maximized` and `maximize_request` are plain `Runtime` fields, next to `titlebar_inset` and
  `minimize_request`. Rune's rules ask for new state in the owning subsystem's struct.
- Adding variants to the public `TitlebarAction` and `Cursor` enums can break an app that matches on
  them. `Cursor` is `#[non_exhaustive]`; `TitlebarAction` is not.

## The prototype

`rune-intui/examples/chrome_spike.rs` asks for a 640 × 360 window with Jewel's dark title bar
colours: a 40 dp bar, a centred title, minimise, maximise and close buttons on the right, and a
1 dp border that is dropped while the window is maximised. The title dims when the window is
inactive. On macOS it keeps the traffic lights. On Windows and on Mutter the window opened at
640 × 400; the cause was not checked.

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
| `cargo test -p rune --lib -- pointer_hit` (patched Rune, in `vendor/rune`) | Wayland machine | **15 passed**, 0 failed, 1500 filtered out; 7 min 28 s; peak resident memory 27,188,652 kB, about 27 GB (`/usr/bin/time -v`) |
| `cargo check -p rune --lib --tests` (patched Rune) | Linux build | passes |
| `cargo test` in `rune-intui` (unpatched Rune) | Linux build | passes; `window_chrome` is skipped without the feature |

The `pointer_hit` run explains why the Linux build machine could not run it: the compiler was killed
for lack of memory three times there. Run it on a machine with more than 27 GB of free memory.

Headless renders of the patched prototype at 2x on the Linux build machine, from
`cargo run --example chrome_spike --features window-chrome-patch -- --snap out.png --scene active --scale 2`.
They show the layout only: the headless renderer draws no OS window.

| Active window | Inactive window |
| --- | --- |
| ![Chrome spike, active](img/chrome-spike-active.png) | ![Chrome spike, inactive](img/chrome-spike-inactive.png) |

## Proposed Rune issues

The coordinator files these on anomalyco/rune after review. They are in the order Ruwel needs them. Each one
says what we are trying to do and what is missing. "Rune #? (proposal N)" refers to proposal N
below. Each one becomes a real anomalyco/rune issue number when the proposal is filed.

### 1. Resize a borderless window from edges the app draws

**What we're trying to do.** We draw our own title bar in a borderless window on Linux, and we want
the window to resize from its edges like any other window.

**Missing:** a way to start a resize from an element. Today a borderless Rune window cannot be
resized with the pointer on Windows, X11 or Wayland. winit already has
`drag_resize_window`.

**API sketch.** `El::window_resize(WindowEdge)`, handled like `.window_drag()`: the press calls
winit's `drag_resize_window` inside the mouse-down. It sets `Cursor::WindowResize(edge)` unless the
element has its own cursor. On macOS it does nothing. `rune-window-chrome.patch` implements this,
and it works on Windows 11, X11 and Wayland under Mutter.

### 2. Maximise, minimise and the maximised state

**What we're trying to do.** On Linux our title bar has its own minimise and maximise or restore
buttons, and the maximise icon must follow the real window state however it changed: the button, a
double-click, a keyboard shortcut, or the window manager. On Windows, with native buttons
(Rune #? (proposal 3)), the app must still know when the window is maximised, because it must move its bar 8 px
down then.

**Missing:** Rune ignores `Tx::minimize` on a borderless window, has no maximise request, and the
view cannot read whether the window is maximised.

**API sketch.** `Tx::toggle_maximize()` (or `Tx::set_maximized(bool)`) and
`Cx::window_maximized() -> bool`, updated on each resize. `Tx::minimize()` minimises borderless
windows off macOS. Later, `Cx::window_state()` could also report full screen and the tiled edges
(Rune #? (proposal 5)). The patch implements the first three, and they work on Windows 11, X11 and Wayland under
Mutter.

### 3. Native caption buttons on Windows

**What we're trying to do.** On Windows we want the content to reach the top edge of the window and
still keep Windows' own minimise, maximise and close buttons, with their hover, press, tooltips and
the Snap layouts flyout. The app draws the rest of the title bar.

**Missing:** Rune has no way to keep the native caption over its GPU surface. A test program on
winit 0.30.13 and wgpu 30.0.1 shows that it works (on Windows 11, see the Windows section).
It needs all of these:

1. A decorated window with a window subclass (`SetWindowSubclass`). A winit message hook cannot do
   it, because it never sees `WM_NCHITTEST`.
2. In the subclass: `DwmDefWindowProc` first; `WM_NCCALCSIZE` that moves the client top back to the
   window top; `DwmExtendFrameIntoClientArea` with the bar height as the top margin; and
   `WM_NCHITTEST` that answers `HTTOP` for a thin top strip, `HTCAPTION` over `.window_drag()`
   empty space, and the default answer elsewhere.
3. A surface that is transparent under the buttons: `DxgiFromVisual` (Rune already uses it), a
   premultiplied alpha mode, and no redirection bitmap. With an opaque surface, or with the
   redirection bitmap kept, the buttons are hidden.
4. The caption colour, for example through `DWMWA_CAPTION_COLOR` and
   `DWMWA_USE_IMMERSIVE_DARK_MODE`.
5. The maximised state (Rune #? (proposal 2)), so that the app lays out its bar 8 px lower while maximised. If the
   client top is moved down instead, the buttons stop answering hit tests.
6. A way for the app to know where the buttons are, so that it does not draw there.

**Close hover.** DWM draws the red close hover (`#C42B1C`). It was missing in the first captures,
because the test moved the pointer in one jump from the content onto the button. In a window whose
caption `WM_NCCALCSIZE` removes, Windows ends the hover on that first non-client move. A second move
inside the button shows the red hover, and a real mouse always sends one. A jump that starts on the
caption bar shows it too. None of the window settings changes this: caption colour, dark mode,
passing the non-client mouse messages on, or an opaque area under minimise and maximise. Notepad and
a WinForms window show red even on a single jump. Not tested: a bar that is opaque except for a
transparent hole under the buttons.

**API sketch.** A platform-neutral `Chrome` setting such as `native_window_buttons: bool`.

- **Windows.** When it is on, Rune creates a decorated window with the subclass above, a transparent
  surface and no redirection bitmap. It reports the button rectangle, for example
  `Cx::caption_buttons() -> Rect`.
- **macOS.** When it is off, Rune passes winit's `with_titlebar_buttons_hidden(true)`, which hides
  the traffic lights at creation [source]. Hiding them (through winit's attribute or AppKit
  `setHidden:`) worked in titled and full-size-content windows. They stayed hidden after a
  programmatic resize, a title change, zoom, unzoom, minimise and restore. Rune's own traffic light
  placement only moves them and never shows them again. `Cx::titlebar_inset()` drops from 74 to 0.
  Close, minimise and zoom still work as window actions. Today an app can do this only with its own
  AppKit code in `App::on_window`, because Rune does not pass the winit attribute through.
- **Linux.** Ignored. The app draws its buttons (Rune #? (proposal 1) and Rune #? (proposal 2)).

A fallback, if Rune keeps borderless windows on Windows: answer `WM_NCHITTEST` with `HTMAXBUTTON`
over an app-drawn maximise button. This also opens the Snap layouts flyout on a winit borderless
window. But Windows then sends only non-client mouse messages over that button, so Rune
would have to turn them into hover and press itself.

### 4. Shadow and corners for borderless windows on Windows

**What we're trying to do.** A borderless window on Windows 11 should keep the system shadow and
rounded corners, like every other window. This matters only if the app does not use the native
caption of Rune #? (proposal 3), which keeps a decorated window. (In the Rune #? (proposal 3) test,
the window's top corners were round in the screenshot; its shadow was not checked.)

**Missing:** Windows 11 gives a winit borderless window square corners and no shadow.
winit's `with_undecorated_shadow(true)` gives the shadow, the rounded corners and a 1 px system
border, but Rune does not set it and has no option for it. With it, the client area
starts 1 px down and loses its bottom row. winit's comment warns of a dark 1 px line at
the top, which was not visible on Windows 11.

**API sketch.** A `WindowsWindowOptions` like `MacWindowOptions`: `.undecorated_shadow(bool)`,
`.corner_preference(Round | RoundSmall | DoNotRound)`, applied at creation and on recreation. On
Windows 11, `with_corner_preference(Round)` added nothing visible over the shadow alone.

### 5. Window menu on X11, and tiled states on X11 and Wayland

**What we're trying to do.** Right-click on the title bar should open the window manager's window
menu, as it does on Wayland with the patch. A window tiled to half the screen should drop its border
and corners, as a maximised one does.

**Missing:**

- winit's X11 `show_window_menu` is an empty function (winit `x11/window.rs:1666`) [source], so
  right-click shows nothing on X11.
  On Mutter, a `_GTK_SHOW_WINDOW_MENU` client message sent by hand opens the menu.
- Neither back end reports tiling. On X11, Mutter sets `_GTK_EDGE_CONSTRAINTS` on a tiled window
  (89 after Super+Left), and winit does not read it [source]. On Wayland, Mutter sends extra
  states in `xdg_toplevel.configure` when it tiles the window, and winit keeps them internal
  [source].

**API sketch.** X11: send `_GTK_SHOW_WINDOW_MENU` when the window manager lists it in
`_NET_SUPPORTED`; otherwise do nothing. Both parts probably belong in winit first. Then report the
tiled edges through `Cx::window_state()`. Lower priority than Rune #? (proposal 1) to
Rune #? (proposal 4).

### 6. Represented file and edited state for macOS windows

**What we're trying to do.** A document-based app shows the file a window edits in the title bar, as
other Mac apps do: the file's icon (the proxy icon) next to the title, the folder path on Cmd-click
on the title, dragging the proxy icon to drag the file, and a dot in the close button while the
document has unsaved changes. AppKit does all of this when the app sets `NSWindow.representedURL` and
`documentEdited`.

**Missing:**

1. A way to set the represented file of a window, kept across native recreation. Today it takes
   `unsafe` objc2 code through `App::on_window` and the raw handle. That works in a titled window,
   but the app must reach the window again for every change.
2. A way to set the edited state at any time. winit has `WindowExtMacOS::set_document_edited`, but
   Rune keeps the winit window private [source].
3. A way to keep the title, and so the proxy icon, visible with a full-size content view. With
   `Chrome { full_size_content: true }`, Rune hides the title, and AppKit then does not create the
   proxy icon button at all. The edited dot still shows.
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

## Not tested

These were not measured. Nothing above depends on them being true.

- **macOS path menu and proxy icon drag.** Synthetic Cmd-clicks, a held press and a right-click
  through `CGEventPost` did not open the path menu, also not on a plain AppKit control window with
  the same `representedURL`. So this test method cannot show the menu. It needs a manual Cmd-click
  and a manual drag of the proxy icon.
- **Windows display scales other than 100 %, and moving a window between monitors.** The machine has
  two displays at different scales, but only the 100 % one was reachable during the run (the second
  was switched away on the KVM). These tests are planned for when it is reconnected.
- **Windows 10.** Only Windows 11 was available.
- **The physical Alt+Space keys on Windows.** PowerToys Command Palette owns that shortcut on the
  test machine. The messages Alt+Space sends were posted instead (measured above).
- **Native caption buttons inside Rune.** Only the `ncprobe` test program was run. Also not tested:
  a bar that is opaque except for a hole under the buttons; resize from the borders in this mode;
  resize performance with a transparent DirectComposition surface.
- **Other Linux desktops.** KDE (KWin), Sway and native X11 window managers were not installed, and
  installing them needs root. So it is not known whether KWin drops its server-side frame when winit
  asks for client-side mode, or whether `_GTK_SHOW_WINDOW_MENU` works outside Mutter.
- **A real GNOME session on a physical display, and Ubuntu mode.** All Linux input went to a separate
  headless GNOME Shell in vanilla mode, so that it could not reach the owner's session. Ubuntu mode
  adds the `tiling-assistant` extension, which can change what Super+Left does. The redraw stall may
  behave differently on a physical display.
- **Linux display scales other than 1.** The headless virtual monitor ran at scale 1 only.
- **A physical touchscreen.** Touch came from a virtual touchscreen inside Mutter.
- **Double-click, Super+Left/Right tiling and touch on the patched X11 build.** Not in the second
  run's plan.
- **The exact Wayland tiled states.** `WAYLAND_DEBUG` prints only the array length, not its contents.
- **Hidden traffic lights in full screen.** Entering full screen would have taken over the owner's
  screen. From the source, Rune only sets the buttons' frames, so they should stay hidden [source].
  AppKit's own title bar reveal in full screen was not checked.
- **The two candidate fixes for the Wayland redraw stall**, and whether Mutter or Mesa should repaint
  for a pending FIFO commit (their source was not read).
- **Why the spike animates size changes**, and why it opens at 640 × 400 for a 640 × 360 spec. Rune's
  source was not checked for either.
- **The resize border size of Jewel's own undecorated Linux window**, and how Jewel's
  `TitleBarOnLinux` handles GNOME's `button-layout`. Jewel was not run on Linux.
