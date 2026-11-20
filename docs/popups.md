# Popups

Jewel draws its popups, such as a combo box's list, inside the window, as Compose does by default.
Ruwel's `ruwel::popup` draws them the same way. This page covers what a popup does, how a control
opens one, and what it doesn't do yet. The combo box (#205, [combo_boxes.md](combo_boxes.md)) and
the menu (#256, [menus.md](menus.md)) use it.

The showcase's Popups page opens one from a button. Its items are Ruwel buttons, and a press on one
picks it and leaves the popup open, as Jewel's `PopupContainer` does with its content:

![The showcase's Popups page in the light theme: the Open popup button with a popup below it, holding the Cut, Copy and Paste buttons](img/popups.png)

![The same page in the dark theme](img/popups-dark.png)

## What a popup does

A Jewel `PopupContainer` is a focusable Compose `Popup`. While it is open, Compose's scene treats it
as the focused layer, and Ruwel copies each of its rules:

- **The opener keeps its focus.** The control that opened the popup stays focused and keeps its
  focus outline. The popup has a focus of its own, so a press on a button in the popup focuses that
  button too, and both show focus.
- **While the popup is open, it receives every key.** The content behind it receives no key, and
  that includes Tab. When nothing in the popup handles Escape, Escape closes the popup.
- **The popup closes when any mouse button goes down outside it.** The content behind the popup
  doesn't receive that press. A press inside the popup's bounds leaves the popup open, and its
  padding is inside its bounds. The opener is outside the popup, so a press on the opener closes
  the popup, and the opener doesn't receive the press either.
- **The content behind isn't interactive.** It loses its hover when the popup opens and gets none
  while the popup is open, and the mouse wheel over it scrolls nothing. When the popup closes, the
  control under the pointer is hovered again.
- **The content behind stays in the accessibility tree,** with the popup's content.

A focusable popup can also leave the pointer outside it to what is under it, as Jewel's submenus
do (`PopupProperties::consume_pointer_input_outside` false). Such a popup has no layer under it: a
press outside reaches the content under it, and the popup's owner decides whether it closes.

The rules come from Compose ui-desktop 1.12.1, the version the oracle runs: `window/Popup.skiko.kt`
and `scene/CanvasLayersComposeScene.skiko.kt`. `rune-intui/src/ruwel/popup.rs` names the file and
line of each one.

## Why it isn't a Rune modal

Rune's `El::modal` moves the focus into the popup and hides the content behind it from
accessibility, as a dialog does. Compose's popup does neither, and the parity harness would see
both. So the popup is built from parts that leave the focus and the tree alone. `popup_layer`
returns them as one element, which the window root takes as its last child:

![The window root's children, back to front: the content behind with the opener, the layer that fills the window, and the popup's panel](img/popup-layers.svg)

- **The layer under the popup:** an element that fills the window sits under the popup and takes
  the presses, the hover and the wheel outside it. Accessibility doesn't see this element, and a
  press on it doesn't move the focus.
- **Focus:** Rune has one focus. A press on a control in the popup takes it, and Ruwel keeps the
  opener's focus look in `Ix` while the popup is open. When the popup closes, the opener takes
  Rune's focus back, as in Compose it never lost it. That includes a focus a control in the popup
  asked for in the same frame and Rune hasn't moved yet (`Ix::focus_requested`): a menu item
  focuses itself as the pointer enters it, and a click that enters it closes the menu in that frame.
- **Keys:** Rune sends a key to the focused element and its ancestors. While the opener has focus,
  its key handler hands every key to the popup (`forward_keys`, or `button_opener` for a Ruwel
  button), as rune-kit's `popup_list` does. While a control in the popup has focus, the popup's own
  key handler does the same. An element's key handler runs before Tab, the default button and the
  window's key handler, so nothing behind the popup sees the key. Compose calls the popup's
  preview handler (`onPreviewKeyEvent`) before its content, but Rune calls the focused control's
  handler before its ancestors'. So a Ruwel control built inside the popup calls the popup's
  preview handler first, and the popup's own handler then skips it for that key.
- **Hover:** Rune gives hover to every element under the pointer, whatever is drawn over it, so the
  layer can't block it. Ruwel keeps the open popup in `Ix` instead. Every hover handler that writes
  `Ix` goes through `track_hover`: Ruwel's controls, and rows with a handler written by hand, such
  as the showcase's sidebar. An element built inside the popup's content takes hover, and one behind
  it has its hover set aside until the popup closes. An app's own hover handler must go through
  `track_hover` too, or it stays lit behind the popup.

## How a control opens a popup

```rust
let open = button(s, t, "open", "Open", ButtonKind::Outlined, true, |s| { s.open = true; popup::opened(s, "menu") });
root = root.child(popup::button_opener(open, "open", |s| s.open, PopupProperties::FOCUSABLE, handlers()));
if s.open {
    root = root.child(popup::popup_layer(cx, "menu", PopupProperties::FOCUSABLE, handlers(),
        PopupPlacement::Anchored { anchor: "open", side: Side::Bottom, align: Align::Start, gap: 2.0 },
        || col().child(menu_items(s, t))));
}
```

`button_opener`'s `open` may be a closure that captures what it needs, such as the row the button
is in.

`handlers()` gives the popup's `on_dismiss`, which sets `open` to false and calls `popup::closed`,
and its key handlers. The popup is attached at the window root, after everything it covers. Its
content is built inside the closure, so that its controls take hover. Content built later, such as
virtual rows, must be built inside `ruwel::interaction::in_popup_scope` too.

A popup is placed by Rune's `El::anchored`, or by a `PopupPositionProvider`: Compose's interface,
given the anchor's rectangle, the window's size and the popup's size. The anchor's rectangle is where
it is drawn, after the scrolling of every container around it (`Cx::window_layout`), as Compose
places a popup from its anchor's position in the window: a menu opened from a button in a scrolled
list goes below the button, not where the button was before the scroll (#306). With `clipping_enabled`, the
position is then kept inside the window, as Compose's `clipPosition` does. A popup is never larger
than the window: Compose gives its content the window's size as its maximum, and so does Ruwel, so
a wider popup is as wide as the window and its text wraps (#267).

## What it doesn't do yet

- **Closing a popup that isn't focusable on any press outside it.** Such a popup, Compose's default
  and what Jewel's combo boxes use, leaves the focus, the keys, the hover and the presses to the
  window (`PopupProperties::NOT_FOCUSABLE`). Compose still closes it on a press outside it. Rune
  can't see a press without taking it, so its opener closes it when the press moves the focus; see
  [combo_boxes.md](combo_boxes.md).
- **A popup that opens while another element has focus, or none has.** Its keys need a way to
  reach it without the opener's handler. That needs Rune: the request is our issue #225.
- **Tab inside the popup.** In Compose, Tab moves the popup's focus from one of its controls to the
  next. Ruwel's popup takes the Tab key and moves the focus nowhere, unless the popup's own key
  handler moves it, as the menu's does. Speed search needs a text field inside a popup, and that
  case will be planned together with speed search.

## How popups are tested

The `popups` parity fixture opens Jewel's `PopupContainer` and Ruwel's popup from a button. Its
scenario `open_and_pick` opens the popup, presses its item, and closes it with a press on the opener
and with the middle button outside it. Its scenario `keys_and_escape` opens the popup, presses Space,
which the popup takes and the button behind it doesn't, and closes the popup with Escape. Both
compare the tree, the behaviour and the pixels with Jewel's at each step.

The `scrolled_popups` fixture holds an Edit button with its menu and a context menu area inside a
container that scrolls. Its scenarios `menu` and `context` scroll the container, then open each menu,
and `menus_follow_their_anchor_as_the_list_scrolls` checks that both go where the headless oracle puts
Jewel's.

The headless oracle gets these right because it sends input to the Compose scene as a desktop
window does (#233). In Compose, Escape closes a popup through the window's back navigation: the
window turns an Escape that nothing in the scene takes into a "back" event. The oracle does the
same. `SceneKeysTest` checks, headless, that keys go to the open popup and not to the content
behind it, that a press outside is consumed and closes the popup, and that Escape closes it. Unit tests in `popup.rs` check each rule above, and a showcase test opens the Popups
page's popup, picks an item and closes it with Escape.
