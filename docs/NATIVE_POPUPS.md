# Native popups in the oracle

The oracle runs Jewel with `JewelFlags.useCustomPopupRenderer` on (#388). Jewel then draws every
popup, menu and tooltip in a window of its own, as Ruwel does (epic #8). This page says what the
flag changes in Jewel, how both oracles handle it, and which goldens change.

The facts about Jewel come from its sources unless a line says "measured". The oracle's Jewel is
0.45.0, built from intellij-community `dfcf42c94bb9` (`jewel-oracle/jewel.properties`). This
version has the popup fixes JEWEL-1454, JEWEL-1459, JEWEL-1462 and JEWEL-1464, which the first
version of this study (on the 0.42.0 JAR) did not have. The section "What changed since 0.42" lists
the differences.

## What the flag changes in Jewel

| Area | Flag off (before) | Flag on (now) | Source |
| --- | --- | --- | --- |
| Renderer | Compose's `Popup`, drawn in the main window | `LocalPopupRenderer`. Jewel's standalone `Window` provides `JDialogRenderer`: one undecorated window with a `ComposePanel` per popup. A focusable popup (menus, popup containers, Got It balloons) gets a `JDialog`. A popup that is not focusable (tooltips) gets a `JWindow` of type `POPUP`. A popup opened from inside another popup, such as a submenu, is owned by that popup's window. Any other host gets `DefaultPopupRenderer`, which is Compose's in-window popup | `ui/.../component/Popup.kt`, `int-ui-standalone/.../popup/JDialogRenderer.kt`, `.../window/Window.kt` |
| When it really opens a window | — | Only on the JetBrains Runtime with its rounded-corners API, or with `compose.interop.blending=true`, or with a transparent `Panel.background`. Otherwise it falls back to the in-window popup, with only a log warning | `JDialogRenderer.kt` |
| Shadow | `popupShadowAndBorder` draws a drop shadow inside the window (12 dp for menus and popup containers) | Jewel draws none. macOS draws the window's shadow (`Window.shadow` client property), outside the popup window | `ui/.../PopupShadowAndBorder.kt` |
| Border | `popupShadowAndBorder` draws a 1 dp border (`#C9CCD6` in light menus) | Jewel draws none, in any popup: menus, popup containers, tooltips, Got It balloons. This is JEWEL-1481 on macOS dark, Windows and Linux ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md)) | same |
| Corners | The content's own rounded background (8 dp for menus) | The same rounded background, drawn by Compose in a transparent window. With blending, `JDialogRenderer` ignores `cornerSize` and the Got It `windowShape`: the corners are transparent pixels | `JDialogRenderer.kt`, `updateWindowShape` |
| Placement | Compose places the popup in the window and clips it to the window | The position provider gets the anchor on the screen and the screen's size. A popup can lie past the window's edge, and flips only at the screen's edge. The window's position and size are rounded down to whole points | `JPopupMeasurePolicy`, `withDensity` |
| Size limit | The window's size | The screen's size | same |
| Pointer outside a focusable popup | Compose's popup layer takes it: the content behind gets no hover and no press | The main window gets it. A click outside the popup, in its owner window or a window in its owner chain, reaches the control under the pointer first. The popup is dismissed after the release (`invokeLater`), and only when it saw the press of the same button outside it while it was open. So the release of the right button that opened a context menu does not close it. A press in a window outside the owner chain dismisses at once | `shouldDeferDismissOnMouseReleased`, `PopupOutsidePressTracker`, `shouldDismissOnClick` |
| Pointer outside a non-focusable popup | Dismissed on the press | Dismissed on the press, before the window handles it | `shouldDismissOnClick` |
| Focus | The popup layer is the focused layer and gets the keys | No popup window ever takes the OS focus: the `JDialog` stays non-focusable (`focusableWindowState` and `isFocusable` false). A popup that a click outside dismisses is always on top. The application losing the focus dismisses a focusable popup | `JDialogPopupWindow.show`, `shouldDismissOnApplicationSwitch` |
| Keys | The popup's content gets them | Keys go to the main window. An AWT listener passes each key to the topmost focusable popup: first its `onPreviewKeyEvent`, then its own content (the key is dispatched again to the popup's `ComposePanel`), then its `onKeyEvent`. A plain Escape that nothing consumed dismisses it with `InputMode.Keyboard`. A key that the popup consumed does not reach the main window | AWT key listener in `JPopupImpl`, `PopupKeyEventTarget.kt` |

## What changed since 0.42

Read in the sources of both versions; the 0.42 column is from the first version of this study. The
fixes between the two are JEWEL-1454 (arrow keys in menus), JEWEL-1459, JEWEL-1462 and JEWEL-1464
(focus, key routing and dismissal). Which fix made which row was not checked.

| Area | 0.42 | 0.43 |
| --- | --- | --- |
| Window type | A `JDialog` for every popup | A `JDialog` for a focusable popup, a `JWindow` for any other popup |
| Keys reaching a menu's items | Only `onPreviewKeyEvent` and `onKeyEvent` got keys. Enter, Space and Right, which the menu items handle, did not reach them | The popup's content gets every key, so Enter, Space and Right reach the menu items. The headless oracle, which gives keys to the popup's content, now agrees with the screen |
| OS focus | The `JDialog` became focusable after it opened | No popup window ever takes the OS focus |
| Deferred dismissal | Any release of a button outside the popup, in the owner window | Only a release whose press the popup saw outside it while it was open. In `context_menus` (`held_right`) the menu now stays open when the held right button comes up |
| Submenus | Only popups owned by the main window were dismissed by a click in it | A click in the main window also dismisses a submenu, whose owner chain holds the main window |
| Border and shadow | None | None, unchanged (JEWEL-1481) |
| Corners, placement, size limit | As in the table above | Unchanged |

A dropdown link or dropdown that is clicked while its menu is open closes the menu. The deferred
dismissal then marks the next click to be skipped, because the pointer is still on the trigger
(`skipNextClick` in `Link.kt` and `Dropdown.kt`). So the next click does not open the menu again.
This is JEWEL-1482, still in 0.45 ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md)). The
`dropdown_links/pointer` scenario now closes the menu with a click on the link only as its last
click on the link, so the swallowed click does not happen in the scenario. Measured in the headless
oracle, which follows `JDialogRenderer`'s dismissal rules (below).

## How the oracles run

The build sets `-Djewel.customPopupRender=true` once for every oracle JVM and every test JVM
(`jewel-oracle/build.gradle.kts`). Both oracles fail when the flag is off (`requireNativePopups`).
Each provenance record has a `popups` field that says which mode made the outputs
([PROVENANCE.md](PROVENANCE.md)).

### The on-screen oracle

- `onScreenOracle` sets `compose.interop.blending=true`, as Jewel's own `spectreTest` task and its
  standalone sample do. The oracle fails without it. The Gradle toolchain asks only for Java 25, so
  the JDK can be any vendor's; on the Mac that made the goldens it was JBR 25.0.4.1 (the provenance
  record's `jdk` names it). With blending on, `JDialogRenderer` uses neither JBR's rounded corners
  nor `Window.setShape`, so the popups take the same path on JBR and on any other JDK.
- The oracle's window is a plain Compose window, so `NativePopupHost` provides what Jewel's
  standalone `Window` provides: `LocalComponent` and `JDialogRenderer` (read by name; it is internal
  to Jewel). See `ring/NativePopupWindows.kt`.
- Synthetic pointer events over an open popup window go to that window, the topmost one where
  popups overlap. Keys still go to the main window, as real keys do, and `JDialogRenderer` passes
  them on to the popup.
- When the pointer moves from one window to another, such as from the main window into a popup,
  the window it leaves gets `MOUSE_EXITED` and the window it enters `MOUSE_ENTERED`, as AWT sends
  them for a real pointer. Without them, the Open button in `popups/open_and_pick` stayed hovered
  while the pointer was over the popup (measured).
- The real pointer does not reach the oracle's windows (#619). AWT delivers every real pointer
  event through its event queue, and `ring/RealPointerFilter.kt` drops each one there. The oracle's
  synthetic events go straight to a component, so they never pass the queue. Before the filter, a
  person who moved the mouse across the oracle window sent real enter, move and exit events to
  Compose (seen on a desktop with the popup menu fixture). The oracle prints how many real events it
  dropped, and each dropped press, release, enter or exit.
- Before each snap, the oracle checks the filter: it posts, through AWT's queue, the exit a real
  pointer sends when it leaves the control under the synthetic pointer, and the filter must drop
  it. The state check and the capture that follow then show the hover and the open popups as the
  synthetic pointer left them. With a filter that let this exit through, the capture of
  `popups/open_and_pick` failed with the nightly's message: `popup_open should be hovered, Jewel
  has hovered=false` (measured).
- The oracle finds the popup windows through the owner chain: the windows that the main window owns,
  and the windows that those own in turn (a submenu), `JDialog` and `JWindow` alike. Before this, the
  Got It balloons and the combo box lists, which are not focusable and so are `JWindow`s in 0.43,
  were not found.
- Another app taking the focus closes every popup that a click outside would close: Jewel's
  `JDialogRenderer` calls its `onDismissRequest(Keyboard)` on `WINDOW_LOST_FOCUS` with no opposite
  window (`shouldDismissOnApplicationSwitch`, #623). The capture with real focus changes sees the
  real switch. The headless oracle and the capture without OS focus only simulate the window's
  focus (`LocalWindowInfo`), with no AWT window event, so `DismissOnSimulatedAppSwitch`
  (`NativePopups.kt`) closes the popups there in the same way: the headless renderer calls it, and
  the capture without OS focus wraps `JDialogRenderer` in `SimulatedAppSwitchRenderer`. Measured on
  2026-11-25, before this change: 5 captures of `popup_submenus` with real focus changes all
  failed. Four failed at `real_submenus_inactive_window`, with one more dismissal in `Keyboard` than
  the headless run. The fifth failed earlier, at a press outside that did not close the menu (#624).
- The window opens where the screen also holds every popup of the run, from the headless run's
  popup boxes, so no popup moves because of the screen's edge.
- Each popup window is captured as a frame of its own, with its rectangle relative to the main
  window. See [ON_SCREEN_CAPTURE.md](ON_SCREEN_CAPTURE.md#native-popups).
- A popup that is not where the headless run put it, within one point, is a bad golden. The
  headless rectangle of a popup window is the union of the popup's tree node and its direct
  children (`popupWindowBounds`). The node that Compose's `Popup` marks can be smaller than its
  content: for a Got It balloon it holds only the text (133 × 15.5 pt), while the native window
  is the whole balloon (165 × 47 pt), measured.
- Clocked and timed fixtures draw a Compose test's scene, so their popups stay inside the frame,
  without shadow or border (`"window": "in_frame"`). On screen, `JDialogRenderer` rounds a popup
  window's place and size down to whole points, and the window cuts its content. The scene draws its
  popups the same way (`HeadlessPopups`' `wholePoints`), so a tooltip 33.5 pt high at y 54.5 shows
  33 pt at y 54. The headless oracle's own trees and frames keep the half points.

### The headless oracle

The headless oracle has no screen. `HeadlessPopups` (`NativePopups.kt`) gives Jewel a renderer that
keeps Compose's in-window popup but follows `JDialogRenderer`'s rules:

- It places the popup on a virtual screen that reaches 1000 dp past each edge of the window, and does
  not clip it to the window. The tree's popup box is then the native popup's rectangle relative to
  the main window, and it can lie past the window's edge.
- A pointer event outside a popup reaches the window's content. A focusable popup is dismissed after
  a click outside, not on the press, and only when it saw that click's press while it was open, as
  0.43's `PopupOutsidePressTracker` does. Submenus listen too. A press inside another popup does not
  clear a pending press, as it does in Jewel; no scenario does that.
- Each popup has an input mode of its own (`PopupInputMode`), as each native popup is a Compose
  scene of its own. It starts in `InputMode.Keyboard` and turns to `InputMode.Touch` when a button
  goes down in the popup; a pointer that only moves over the popup does not change it. Measured on
  screen: in `popup_submenus/dismissal`, Enter on an item that the pointer only moved onto closes
  the menu in the Keyboard mode. The shared mode of Compose's in-window popup said Touch.
- A click in a popup reaches the popups it owns: a press on a menu's separator closes its open
  submenus, as on screen, where the menu's window is in the submenus' owner chain.
- A dismissal always reports `InputMode.Touch`, as the renderer overrides the overload without an
  input mode. `JDialogRenderer` reports `InputMode.Keyboard` for an Escape that nothing in the popup
  consumed. Jewel's menus handle Escape themselves, with `InputMode.Keyboard`, so only other popups
  can differ.
- The scene of a fixture with popups reaches 400 dp past the window's right and bottom edges, so a
  step can reach a popup there. Frames are cut to the window.
- Keys reach the popup's content, as in Compose's in-window popup. In 0.43 they reach it on screen
  too (see "Keys" above).

The tree's popup nodes now have `"shadow": 0` and `"window": "native"`, and so has `fixture.json`.

## Which goldens change

Every fixture's on-screen golden is captured again, because the capture code and the
`onScreenOracle` task's system properties are in the golden cache key. Fixtures without popups
should give the same pixels: the flag only changes popups. Blending makes every Skiko layer
transparent, but the oracle's windows are opaque.

The 25 fixtures with popups change. Their main frames no longer show the popups, each popup gets a
frame of its own, and every popup has no Jewel border and no shadow.

The table below was measured in the headless oracle on Jewel 0.42 (before and after the flag, same
scenarios), in the first version of this study. It was not measured again on 0.43, because there is
no in-window run on 0.43 to compare with. On 0.43 three rows changed, measured in the headless
oracle:

- `context_menus` (`held_right`): the menu stays open when the held right button comes up, as the
  scenario's own description says. 0.42 closed it.
- `popup_submenus` (`dismissal`): a click in the main window also dismisses each open submenu, so
  the dismissal counts are higher; a press on the menu's separator closes the submenus. No frame
  changes.
- `dropdown_links` (`pointer`): the scenario closes the menu with a click on the link only as its
  last click on the link (JEWEL-1482), so it runs to the end.

| Fixture | Headless frames that change (0.42) | Other headless changes (0.42) |
| --- | --- | --- |
| popups | 3 of 7 | Open stays hovered while the popup is open |
| popup_menus | 15 of 18 | `right_press_outside`: a right press outside no longer closes the menu at once |
| popup_submenus | 25 of 29 | `end_side`: Tools menu at x 432 (was 428), Export submenu at Export's end, past the window (x 522, was 339); `dismissal` and `press_separator`: fewer dismissals, submenus stay open |
| popup_submenus_narrow | 2 of 3 | The submenu opens at its item's end, past the window (x 90, was 40.5), so other items are under the pointer |
| popup_wide | 2 of 3 | The menu keeps its own width, 204.5 pt, past the 180 pt window (was 180 pt at x 0) |
| scrolled_popups | 2 of 3 | — |
| context_menus | 9 of 12 | `near_edges`: the menu no longer flips at the window's edge; `held_right`: releasing the held right button outside the menu closes it |
| context_submenus | 5 of 6 | `near_right`: submenus open to the right, past the window |
| text_context_menu | 2 of 3 | — |
| combo_boxes | 4 of 13 | The low combo box's list opens below, past the window (y 286, was 166 above) |
| list_combo_boxes | 7 of 12 | — |
| dropdown_links | 11 of 19 | `pointer` no longer runs: step 5 finds no Date item (see `skipNextClick` above) |
| split_buttons | 7 of 19 | `pointer`: a click on the chevron while its menu is open reopens it; extra chevron clicks |
| speed_search_lists | 0 of 17 | — |
| speed_search_trees | 0 of 25 | — |
| tooltips | 8 of 21 | The label's tooltip is no longer wrapped at the window's width: 580.5 pt wide, past the window (was 360 pt) |
| tooltip_text_field | 2 of 6 | — |
| icon_action_tooltips | 4 of 9 | — |
| got_it_balloon | 5 of 6 | `edge`: the balloon no longer moves in to stay in the window (x 458, was 371) |
| got_it_behaviour | 2 of 4 | — |
| got_it_body | 6 of 7 | — |
| got_it_content | 10 of 11 | — |
| got_it_image | 2 of 3 | `gim_plain` at x 408 (was 404) |
| got_it_inline | 3 of 4 | `gii_plain` at x 308 (was 304) |
| got_it_timeout | 2 of 3 | — |

The speed search fixtures' frames do not change: their popup draws no shadow and no border of its
own.

## Checked on screen

On 2026-11-21 the on-screen oracle ran the 25 popup fixtures on a MacBook Pro (built-in Retina
display at 2x, macOS 27.2.1, JBR 25.0.4.1, Metal), with no OS focus, and all of them passed: every
native popup lay within one point of the headless run's rectangle, and every observation matched
the headless run. What this showed:

- `JDialogRenderer` opens a window for each popup with blending on. The oracle tagged each popup
  window's Metal layer with the screen's colour space, and each capture came back in that colour
  space, so no pixel was converted.
- A popup frame is RGBA: the corners outside the rounded background are transparent
  (`srgba(0,0,0,0)` at the top left of a dark menu), and the pixel in the middle of the top edge is
  the menu's background, `#2B2D30`, with no border (JEWEL-1481).
- No popup window took the OS focus: the focus guard watched each one.
- Keyboard scenarios with an open popup gave the same observations as the headless run, for
  example `popups/keys_and_escape`, the menu scenarios of `popup_menus` and `popup_submenus`, and
  the speed search fixtures.
- The full `./run_parity.sh` run, with every fixture, is in the PR description.

## Known differences

- **Two buttons down at once.** Jewel waits for the button whose press was outside the popup. Ruwel closes the popup when the first
  of the two goes up, because `App::on_window_pointer` of Rune doesn't say which button it was (#1121).
- **The middle button, and the buttons for back and forward.** Jewel closes the popup when the button goes up. Ruwel closes it when the
  button goes down, because that function doesn't tell of these buttons (#1121).

## Not verified yet

- The macOS window shadow. It lies outside the popup window, where no frame holds it, so the
  captures cannot show it.
- A press inside one popup while another popup waits for its release (Jewel clears the pending
  press then). No scenario does this.
- Escape on a focusable popup that is not a menu: the headless run reports `InputMode.Touch`, the
  screen `InputMode.Keyboard`. No scenario reads the mode of such a dismissal.
