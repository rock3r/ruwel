# Popups

Ruwel's popups are always native windows. Every component's popup opens in a window of its own
(#389, epic #8): popup menus and submenus, context menus, combo box and dropdown lists, tooltips,
Got It balloons and the speed search's input. No Ruwel component draws a popup inside its window.
No setting makes one do so, and Ruwel never falls back to that on its own. A native popup that
cannot open is a bug to fix. When Rune draws a Ruwel popup inside its window because no native host
shows the window's popups, Ruwel prints one warning line for that popup on stderr.

`ruwel::popup` opens them through Rune's native popup API (docs/POPUP_HOSTS.md). Jewel does the
same with its `useCustomPopupRenderer` flag, which the oracle sets (#388, [NATIVE_POPUPS.md](NATIVE_POPUPS.md)).
A popup can therefore reach past the window's edge: it flips only at the screen's edge, and it can
be as large as the screen.

An app that must draw a popup inside its window, for a case of its own, can use the separate
in-window primitive, `ruwel::in_window_popup`. It is not recommended, and no Ruwel component uses
it. See "The in-window primitive" below.

The showcase's Popups page opens one from a button. Its items are Ruwel buttons, and a press on one
picks it and leaves the popup open, as Jewel's `PopupContainer` does with its content:

![The showcase's Popups page in the light theme: the Open popup button with a popup below it, holding the Cut, Copy and Paste buttons, and next to it a button that opens a second window](img/popups.png)

![The same page in the dark theme](img/popups-dark.png)

## What a popup does

A Jewel `PopupContainer` is a focusable Compose `Popup`. With native popups on, Jewel 0.43 shows it
in a window of its own (`JDialogRenderer`). [NATIVE_POPUPS.md](NATIVE_POPUPS.md) reads its rules in
Jewel's sources and measures them on screen, and Ruwel copies each of them:

- **The opener keeps its focus.** The control that opened the popup stays focused and keeps its
  focus outline. The popup has a focus of its own, so a press on a button in the popup focuses that
  button too, and both show focus.
- **While the popup is open, it receives every key.** No popup window takes the system's focus.
  The keys go to the main window, which passes each one to the topmost focusable popup. The content
  behind receives no key. When nothing in the popup handles Escape, Escape closes the popup.
- **Tab goes round the popup's controls.** The first Tab goes to the first one, Shift+Tab to the last,
  and neither leaves the popup. A popup that isn't focusable gets no key while the focus is outside it,
  so a user can get to its controls with the keyboard only through the window's Tab order: they come
  after the window's own. In Jewel they can't be reached at all. Set `focusable` for a popup with
  controls. A [Got It tooltip](got-it-tooltip.md) isn't focusable, as Jewel's.
- **A click outside the popup reaches what it lands on, and then closes the popup.** The popup
  closes when the button comes up, of any mouse button, and only when it saw that button go down
  outside it while it was open. So the release of the right button that opened a context menu
  leaves the menu open. A click on the opener reaches the opener first: a dropdown that toggles its
  menu closes it on every second click. A click in a menu, outside its submenus, closes the
  submenus.
- **A popup that is not focusable closes when a mouse button goes down outside it.** The press
  still reaches what it lands on.
- **A popup closes when another app takes the focus,** if a click outside would close it. Jewel's
  `JDialogRenderer` calls `onDismissRequest` in the `Keyboard` mode then
  (`shouldDismissOnApplicationSwitch`), so a menu reports `Keyboard`, once for each level open
  (#623). Rune reports the switch as `DismissReason::ParentDeactivated`, and `popup.rs` tells the
  menu with `dismissing_for_app_switch`. Measured with real focus changes: Jewel calls it once for
  a menu with no submenu open. Once per level with submenus open is read from the menu's code, not
  measured.
- **The content behind keeps its hover** while the pointer is outside the popup, and has none while
  the pointer is on the popup, as the main window and the popup window each track the pointer.
- **Each popup has its own input mode.** A menu starts in the `Keyboard` mode however it opens, and
  turns to `Touch` on a press inside it. The mode is what the menu reports when it closes.
- **The content behind stays in the accessibility tree,** with the popup's content.
- **A popup stays open when its window moves or changes its size,** and goes with the window, as
  Jewel's popups do. macOS and Wayland move a popup with its window. On Windows and
  X11, Rune places it again.

A focusable popup can also leave its dismissal to the popup under it, as Jewel's submenus do
(`PopupProperties::consume_pointer_input_outside` false): a click in the main window closes the
menu, and the menu closes its submenus.

`rune-intui/src/ruwel/popup.rs` names the Jewel and Compose source of each rule.

**On Windows and Linux without a hardware GPU, as in many virtual machines, popups open only with
Rune's own popup host** (below), which `ruwel::fonts::app` turns on. Rune draws the window on the CPU there.
Its own host draws popups on the CPU too, and Ruwel's patches need a GPU. An app that uses the
patches can start with the environment variable `RUNE_CPU_FIRST=off`: Rune then uses the software GPU
of the system. Measured on Linux with llvmpipe, with both hosts.

## How the popup host works

A popup's content stays part of the window's element tree, with the same keys as before. Ruwel
attaches one element at the window root, after everything the popup covers. That element holds two
things:

- **The outside-click observer**, for a focusable popup only: an element that takes nothing. It
  observes each press in the window (`El::on_any_press`), and notes one outside the popup and outside the
  popups over it, such as a menu's submenus. Rune tells of the release in `App::on_window_pointer`, on every
  platform and also outside the window (`ruwel::release`). Then Ruwel calls the popup's
  `on_dismiss`, after the click has reached what it landed on. With two buttons down, the popup waits for
  the one that went down outside it. Accessibility doesn't see it.
- **The native root** (`El::native_popup`), which holds the popup's panel. Rune lays it out where
  Ruwel places it, draws it on a surface of its own, and sends the pointer events on that surface
  to the panel's own handlers. The window does not draw it.

![The window root's children, back to front: the content behind with the opener, the outside-click observer, and the popup's native root, drawn on a surface of its own](img/popup-layers.svg)

The other rules stay in the window, because Rune has one focus and the keys always come through
the parent window:

- **Focus:** a press on a control in the popup takes Rune's focus, and Ruwel keeps the opener's
  focus look in `Ix` while the popup is open. When the popup closes, the opener takes Rune's focus
  back, as in Compose it never lost it. That includes a focus a control in the popup asked for in
  the same frame and Rune hasn't moved yet (`Ix::focus_requested`).
- **Keys:** while the opener has focus, its key handler hands every key to the popup
  (`forward_keys`, or `button_opener` for a Ruwel button). While a control in the popup has focus,
  the popup's own key handler does the same. A focusable popup is also a Rune key layer, so it gets
  the keys while the focus is anywhere else. A Ruwel control built inside the popup calls the
  popup's preview handler first, as Compose does.
- **Hover:** every hover handler that writes `Ix` goes through `track_hover`. Rune gives the hover
  to every element under the pointer, also to one under the popup, so Ruwel keeps two hovers while
  a focusable popup is open: the one behind (`Ix::hover_behind`) and the one in the popups
  (`Ix::hover_in_popup`). `Ix::hovered` is the second while the pointer is on a popup's panel
  (`Ix::on_popup`), and the first otherwise. An app's own hover handler must go through
  `track_hover` too.
- **Dismissal by the system:** a focusable popup asks Rune to leave a press in the window to the
  window (`PopupInput::AfterClick`, rune-popup-outside-click.patch): Rune neither closes it on that
  press nor stops the press, and the outside-click observer closes it after the click. A combo
  box's list asks for the same (`PopupProperties::dismissed_by_content`): its content closes it on
  a press outside, but a press on its field is the field's, which toggles the list. A press in
  another app and the window losing its focus still close a popup. Rune reports each dismissal,
  and Ruwel passes it to the popup's `on_dismiss`; the speed search's input hides the search on one.
  Rune closes any other popup that is not focusable on a press outside, which still reaches the
  window.
- **Escape:** Rune's host takes Escape before the window only for a grabbing popup
  (`Runtime::popup_escape`), and Ruwel's popups grab nothing. So Escape goes to the focused
  control and the popup's own key handlers first, and a focusable popup closes only when they leave
  it (`forward_keys`). A tooltip never takes Escape.
- **Placement:** a `PopupPositionProvider` gets the anchor's rectangle on the screen and the
  screen's size, as Jewel's native renderer gives them (`JDialogRenderer`), and its answer is not
  clipped to the window. `PopupPlacement::Anchored` becomes Rune's `PopupPosition`: below or beside
  the anchor, flipped at the screen's edge. The popup's position and size are rounded down to whole
  points, as `JDialogRenderer` rounds its window's: the window cuts up to a point off the panel's
  right and bottom edges, and the panel keeps its own size, so its text doesn't wrap.
- **Border and shadow:** the popup draws no shadow in its content. The border follows the IntelliJ
  Platform's own popups (`popup::native_border`, `Theme::native_popup_border`): none on macOS in the
  light theme, 1 pt in `Popup.borderColor` on macOS in the dark theme and on Windows and Linux. Jewel
  draws no border in a native popup on any platform (JEWEL-1481, docs/JEWEL_FINDINGS.md, owner
  #388). Jewel's dropdown link also skips the click after one that closed its menu (JEWEL-1482);
  Ruwel's reopens it.

A headless run has no screen. `popup::headless_host` (in every test runtime) and the tooling's
`--popup-screen 1000` (in every parity run) make Rune stand in for a native host, as the headless
oracle does: the popups go on a virtual screen that reaches 1000 points past each edge of the
window, the window does not draw them, and `--snap` writes each popup as a frame of its own.

## In a browser

A browser has no windows for popups, so there a popup is an element of the page. Ruwel uses none of its popup patches to Rune to
draw, place or close it. An app does nothing for this: it opens a popup as on the desktop.

- **Place.** The page is the screen. A popup flips at the page's edge, is at most as large as the page, and is cut off at its
  edges.
- **Click outside.** A focusable popup closes after the click, as on the desktop, also when the button goes up outside the page. A
  popup that isn't focusable closes as the button goes down. On the desktop, Rune closes that one. In a browser nothing in Rune
  does, so the outside-click observer does it.
- **Focus, keys and hover** follow the same rules as on the desktop.

## How a control opens a popup

```rust
let open = button(s, t, "open", "Open", ButtonKind::Outlined, true, |s| { s.open = true; popup::opened(s, "menu") });
root = root.child(popup::button_opener(open, "open", |s| s.open, PopupProperties::FOCUSABLE, handlers()));
if s.open {
    root = root.child(popup::popup_view(s, cx, "menu", PopupProperties::FOCUSABLE, handlers(),
        PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 },
        |s, _| col().child(menu_items(s, &Theme::light()))));
}
```

`button_opener`'s `open` may be a closure that captures what it needs, such as the row the button
is in.

`handlers()` gives the popup's `on_dismiss`, which sets `open` to false and calls `popup::closed`,
and its key handlers. The popup is attached at the window root, after everything it covers. Its
content is built inside the closure, so that its controls take hover. Ruwel can call the closure again
later, so it reads the state that it gets, and it keeps no reference to what is around it. Content built
outside it, such as virtual rows, must be built inside `ruwel::interaction::in_popup_scope` too.

The anchor's rectangle is where it is drawn, after the scrolling of every container around it
(`Cx::window_layout`), as Compose places a popup from its anchor's position in the window: a menu
opened from a button in a scrolled list goes below the button, not where the button was before the
scroll (#306). A popup is at most as large as the screen, as Jewel's native popup is.

## The in-window primitive

`ruwel::in_window_popup::in_window_popup_layer` draws a popup inside its window, over the window's
content, as Compose's in-window `Popup` does. It takes the same properties and handlers as
`popup_view`. It is not recommended, and no Ruwel component uses it: such a popup is clipped to the
window, cannot reach past its edges, and looks and behaves unlike Jewel's popups. It is there only
for an app's own special case, such as a popup that must stay inside its window.

It keeps Compose's rules for an in-window focusable popup, not those of Jewel's native popups: open
it with `in_window_popup::opened`. A shield under it takes every press outside it, the hover and the
wheel, and a press on the shield closes it and goes no further; the content behind takes no hover
while it is open. It also differs in three more ways: Rune's `El::anchored` or a position provider
given the window's size places it, with Compose's `clipPosition` when `clipping_enabled`; it is at
most as large as the window, so a wider popup's text wraps; and only its shield and Escape close
it, as Rune reports nothing about it. Its own unit tests in `in_window_popup.rs` check each rule.

## Rune's own popup host

Rune now has a popup host of its own, `PopupHost`, whose popups can use the app's state
(`PopupHost::open_shared`). Each app that starts with `ruwel::fonts::app` shows its popups with it, without Ruwel's patches to Rune
(#915). For an `App` that you build in another way, call `ruwel::shared_popup::connect(app)`.

In a browser Rune has no popup host. There Ruwel shows the popups in the page (see "In a browser" above).

Rune's host shows the tooltips, the combo box lists, the menus, their submenus, the context
menus and the menu bar of the app's window. It also shows the dialogs, the popups that open from a dialog, the
command palette, the list of the background tasks, the Got It tooltips, the input of the speed search, and the popups that
the app opens with `popup::popup_view`.

Ruwel needs the app's `on_window_event`, `on_window` and `on_window_pointer` for this, and Rune keeps only one handler of each. So
an app that wants its own sets them through Ruwel, and both run:

```rust
let app = ruwel::fonts::app(spec);
let app = ruwel::shared_popup::on_window_event(app, |s: &mut App, event, tx| s.note(event, tx));
let app = ruwel::release::on_window_pointer(app, |event| count(event));
ruwel::shared_popup::on_window(app, |window| remember(window.clone())).run()
```

**Don't call Rune's `App::on_window_event`, `App::on_window` or `App::on_window_pointer` after `ruwel::fonts::app`.** They take
Ruwel's handlers away. Then popups don't follow the window or don't open, and a click outside a popup doesn't close it.

**Make each window with `ruwel::fonts::app`.** A second window with a state of its own (Rune's `App::window`) is an app too. Both can have the same type of state: each has popups of its own.

```rust
let mut app = ruwel::fonts::app(main);
app.window(WindowSpec::from_app("second", ruwel::fonts::app(second)));
```

A second window of the *same* state (Rune's `App::shared_window`) opens through `shared_popup::shared_window`.
Without it, a click outside a popup of that window doesn't close it. Use it with `Tx::open_shared_window`
and `AppHandle::open_shared_window` too:

```rust
use ruwel::shared_popup::shared_window;
shared_window(SharedWindowSpec::new("second", "Second", size, view), |spec| app.shared_window(spec));
```

The button "Open second window" on the showcase's Popups page opens such a window. What you pick in its menu shows in both windows.

Such a window has popups of its own, and they close with it. But the focus and the open popup in `Ix` belong to the state. So two
windows of one state can't each have a different menu open. If both show the same menu button, its menu opens in both. Both limits
are the same with Ruwel's patches to Rune.

In a test of such an app, `shared_popup::id`, `shared_popup::open` and `Popups::host` see only the popups of the window that had the
last turn. Run a frame of a window before you read its popups.

Such a popup is a tree of its own. It has its own layout, focus, text input and accessibility. The
window has no copy of it:

- **Size.** Rune wants a size before it opens a popup. So the window lays the content out once, before
  the popup opens. This content has no handlers, draws nothing and takes no focus, and a screen reader
  doesn't find it. After that, the size comes from the popup itself. When the content grows, the popup
  grows.
- **A press outside.** Ruwel closes the popup itself, and Rune closes none. The observer described above is there for a popup that isn't
  focusable too. It also hears a press in another popup. A popup that isn't focusable closes as the button goes down, before the click gets
  to what it lands on.
- **Focus.** There is one focus for the window and its popups. `Tx::focus` in the window can give it to
  an element of a popup, and the other way round. The keys, the text and the input method follow it.
- **The first key.** When a menu opens, the button that opened it keeps the focus, as in Jewel. An
  element with no size in the window takes the keys for the menu then.
- **Tab to a popup that isn't focusable.** The user gets to the controls of a [Got It tooltip](got-it-tooltip.md) with Tab,
  after the controls of the window, and back with Shift+Tab. Rune moves Tab inside one tree only. So Ruwel puts an
  element that draws nothing in the window for such a popup, and one before and one after the popup's content. When one of them
  gets the focus, Ruwel moves it on at once. A screen reader doesn't find them. If your test lists the elements,
  `shared_popup::passes_tab` tells which keys are theirs.
  A dialog keeps Tab in itself, so Tab doesn't get from it to its popups. If such a popup has the focus, for example after a
  click, Tab goes to the dialog's first control and Shift+Tab to its last. The patched popups do the same.
- **Tab in the speed search.** The input hides when Tab leaves it, and the focus goes on from the list, in the window or in a
  dialog. After the last control it goes to the first one, and with Shift+Tab the other way round. There is one difference
  from the patches: if the list is the only control, the input hides and the list keeps the focus. With the patches, Tab does
  nothing then. Here the input has to hide before the focus can go on, and only then is it clear that there is no other control.
- **When a popup closes with the focus in it,** the focus goes back only if the component asks for it. A Got It tooltip gives it
  to its anchor.

`Tx::scroll_to_y`, `Tx::focus_next_in` and `Tx::focus_previous_in` work in the same way: they find an element
in the window and in its popups.

Use `popup::popup_view` for a popup with a text field:

```rust
popup::popup_view(s, cx, "find_popup", PopupProperties::FOCUSABLE, handlers, placement, |s: &App, cx| {
    TextField::new("query").on_edit(|s: &mut App| &mut s.query).view(s, &s.theme, &s.query)
})
```

It takes a closure that Ruwel can call again. The popup and the window don't draw at the same time, and
Rune keeps a field's text and focus in the app's state. With content from the window's last view, the
field would lose the focus at once.

A dialog with a text field needs `dialog::dialog_view` for the same reason ([dialogs.md](dialogs.md#a-dialog-with-a-text-field)).

If Rune refuses a popup, Ruwel prints one line on stderr and doesn't draw it in the window.
If that popup is a dialog, the window and the dialogs under it stay usable, and Escape closes the dialog that isn't shown.

`tests/shared_popups.rs` runs these popups with Rune's simulated host. `trials/shared-popups/shown.py`
drives the same app with a real pointer and keyboard: on X11 and on GNOME, each on a desktop of its own,
and on the desktop of macOS and Windows.
`tests/dialog_windows.rs` and the example `dialog_windows` do the same for dialogs. `shown.py` chooses the steps for dialogs when the app's name contains "dialog".
`trials/shared-popups/screen_reader.py` prints what a screen reader finds on X11, of either app.

**These popups behave as the patched ones, which the parity run compares with Jewel.** The test
`rune_host_shows_the_popups_as_the_patches_do` plays each parity scenario that opens a popup in both ways, with Rune's
simulated host. After each step, the state, the focus, the place and text of each element, and every pixel of each popup
must be the same. Rune's CPU painter draws both pictures, because Rune has no other way to read a popup of its own host.
The tests of `ruwel-app` compare the pixels of its dialogs, its command palette and its list of the background tasks in the same way.

**On macOS the letters in these popups can be a fraction of a pixel away from Jewel's.** Ruwel places the letters of a window
as Jewel does, with a patch to Rune (`App::skia_pens`). A popup of Rune's host doesn't get that setting. This small difference
is accepted, because Ruwel will drop that patch (#915). The test turns the setting off on both sides.

A popup of Rune's host doesn't take over how the window applies a change, so Rune would fade a changed highlight there. The
root of each popup turns that off (`El::instant_changes` and no spring). Content that animates on its own account sets its own
spring.

A screen reader finds each item of such a popup once, and hears which one has the focus.

### Actions and shortcuts in a popup

Each popup is a tree of its own, and Rune looks for an action only in the tree of the handler that asks for it. So
`Tx::dispatch_action` in a popup doesn't find what the window binds. Ruwel has four functions for a handler in a popup:

- **`popup::dispatch_action(s, id, tx)`** waits until the popups that close are gone and the focus is back. Then it runs the action from
  there: in the window, or in the dialog that the popup belongs to. If the popup stays open, only the popup's own bindings count. The items of
  menus do this by themselves, also with `Tx::dispatch_action`.
- **`popup::when_back(s, job, tx)`** runs any other work at that moment, such as what needs the element with the focus.
- **`popup::set_keymap(s, keymap, tx)`** changes the keymap of the window. `Tx::set_keymap` in a popup changes only the popup's own.
- **`popup::in_window(s, job, tx)`** runs `job` in a handler of the window while the popup stays open. Use it for requests about the
  window, such as a picture of it, its title or its full screen: Rune drops them when a popup makes them
  ([anomalyco/rune#14091](https://github.com/anomalyco/rune/issues/14091)).

Each popup gets the keymap of its window, so a shortcut works in a dialog that binds its action.

## What it doesn't do yet

- **Focus moving to another window of the same app.** Jewel keeps its popups open then
  (`oppositeWindow` is not null). Rune reports any focus loss of the parent window as
  `ParentDeactivated`, so a Ruwel popup closes too. Ruwel opens no second window that takes the
  focus, so this shows only in an app that opens one (#623, epic #8).
- **A popup that opens while another element has focus, or none has.** Its keys need a way to
  reach it without the opener's handler. That needs Rune: the request is our issue #225.
- **The window's shadow.** Rune's macOS host opens its panels without a shadow (`setHasShadow(false)`
  in rune-popup-macos.patch), where macOS draws one around Jewel's popup window. No frame of either
  side holds the shadow, so the parity run does not see it.
- **Not run on screen.** The native hosts were measured with Rune's probe (docs/POPUP_HOSTS.md), not
  with Ruwel's components. Touch on a popup's surface was run on a real Wayland compositor with
  Rune's touch probe (docs/POPUP_HOSTS.md, section 8).

## How popups are tested

The `popups` parity fixture opens Jewel's `PopupContainer` and Ruwel's popup from a button. Its
scenario `open_and_pick` opens the popup, presses its item, and closes it with a click on the opener
and with the middle button outside it. Its scenario `keys_and_escape` opens the popup, presses Space,
which the popup takes and the button behind it doesn't, and closes the popup with Escape. Its scenario
`tab_between_controls` goes round the popup's three buttons with Tab and Shift+Tab. All of them
compare the tree, the behaviour and the pixels with Jewel's at each step.

Each side writes a snap's popups as frames of their own, listed in `<snap>.popups.json` with their
rectangles. The comparator draws each side's popup frames over its main frame, on a canvas that
holds the window and every popup, and judges each control there; it also checks each popup's
rectangle against the oracle's, within one point (`parity/popup_frames.rs`).

Unit tests in `popup_tests.rs` check that a popup is a native popup (Rune paints it on a surface
of its own, and the tree holds it under `rune.native_popup/<key>`), where it goes on the screen, how
the system's dismissals and a click outside close it, that the click reaches what it lands on first,
that the content behind keeps its hover, and the warning for a popup drawn in the window.
Each component has a test that its popup is native. The in-window primitive keeps its own tests in
`in_window_popup.rs`.

One page checks the popups in a browser: a popup that takes no focus, a combo box's list, a menu, a dialog with a list in it, and
the input of a speed search. The script opens and closes each of them in headless Chromium, with the browser's mouse and keys:

```sh
./web.sh --popups
node rune-intui/tests/web/popups.mjs
```

It needs Playwright, but no GPU: it checks the behaviour, not the pixels. The nightly run plays it ([CI.md](CI.md)).
