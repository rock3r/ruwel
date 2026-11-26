# Dialogs

A Ruwel dialog is a modal dialog in a native popup window, centred in the window (#492, epic #8).
`ruwel::dialog::dialog` builds it in one call. While it is open, the content behind it is inert,
the focus stays inside it, and Escape closes it. When it closes, the focus goes back to the
control that had it before.

Jewel has no dialog component. A Jewel app builds one by hand: a focusable `PopupContainer` that a
click outside does not close, a position provider that centres it, and a layer that blocks the
pointer over the content behind. The `dialogs` parity fixture builds exactly that in Jewel, and
compares Ruwel's dialog with it.

The showcase's Dialogs page opens one from a button:

![The showcase's Dialogs page in the light theme: the Save changes? dialog in the middle of the window, with a body text and the Don't Save, Cancel and Save buttons.](img/dialogs.png)

![The same page in the dark theme](img/dialogs-dark.png)

## What a dialog does

| Rule | What Ruwel does | Where it comes from |
| --- | --- | --- |
| A window of its own | The dialog is a native popup window, as every Ruwel popup is ([popups.md](popups.md)). The system draws its shadow. | Jewel's `JDialogRenderer` |
| Centred | The dialog sits in the middle of the window. Its position is rounded down to whole points. | Compose's `Popup(alignment = Alignment.Center)`, and `JDialogRenderer`'s rounding |
| Modal | The content behind takes no hover, no press, no wheel and no focus. A click outside the dialog does not close it. | `PopupProperties(dismissOnClickOutside = false)` and the fixture's pointer layer |
| First focus | The dialog focuses the control marked with `El::autofocus`, or else its first control. | The fixture's `FocusRequester` on Save |
| Focus trap | Tab and Shift+Tab move the focus among the dialog's controls, and wrap at the ends. No key reaches the content behind. | Compose moves the focus inside the popup's own focus owner |
| Escape | Escape closes the dialog, unless a control in it takes Escape. | `dismissOnBackPress` |
| Focus goes back | The control that had the focus before the dialog opened takes it back. It keeps its focus look while the dialog is open. | Jewel's main window never loses its focus to a popup |

The oracle measured the focus rules: in `scenarios/dialogs/focus_and_escape.json`, Jewel focuses
Save when the dialog opens, Tab goes to Don't Save, Cancel and Save, and then wraps to Don't Save.

## The look

The container is Jewel's `PopupContainer` in its `PopupContainerStyle`: the popup background, an
8 pt corner, and the platform's border (`popup::native_border`: none on light macOS, 1 pt
elsewhere). Jewel has no dialog chrome, so the parts inside the container are Ruwel's:

| Part | Value |
| --- | --- |
| Padding around the content | 16 pt (`dialog::PADDING`) |
| Title | The `h4` text style, keyed `<key>_title` |
| Space below the title | 12 pt (`dialog::TITLE_GAP`) |
| Space above the buttons | 16 pt (`dialog::BUTTONS_GAP`) |
| Buttons | One row at the end, 8 pt apart (`dialog::BUTTON_GAP`) |

The app gives the width. There is no scrim: IntelliJ's modal dialogs do not dim the window behind
them either.

## How to use it

```rust
use ruwel::dialog::{DialogSpec, closed, dialog, opened};
use ruwel::button::button_tx;

fn close(s: &mut App, tx: &mut rune::Tx) { s.dialog_open = false; closed(s, tx) }

// The opener:
let open = button(s, t, "open", "Open", ButtonKind::Outlined, true,
    |s: &mut App| { s.dialog_open = true; opened(s, "save_dialog") });

// At the window root, after everything the dialog covers:
if s.dialog_open {
    root = root.child(dialog(cx, t, DialogSpec::new("save_dialog", "Save changes?", 300.0), close,
        || body(s, t),
        || vec![
            button_tx(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, close),
            button_tx(s, t, "save", "Save", ButtonKind::Default, true, save_and_close).autofocus(),
        ]));
}
```

- Call `dialog::opened` in the handler that opens the dialog, and `dialog::closed` in every handler
  that closes it. `closed` gives the focus back.
- The `on_dismiss` handler runs on Escape. It closes the dialog in the same way.
- Use `button_tx` for a button that closes the dialog, because `closed` needs the `Tx`.
- Build the body and the buttons inside the closures, so that their controls belong to the dialog's
  popup and take hover there.

`dialog::DIALOG` holds the popup properties. `PopupProperties::modal` is the new property that
makes a popup modal; a dialog is the only Ruwel component that sets it.

## How the shell works

`dialog` is a thin layer over `popup::popup_layer`:

- **Placement:** `dialog::CentredInAnchor` is a position provider that centres the popup in its
  anchor. The anchor is the popup's own layer, which fills the window (`<key>__layer`). The layer is
  laid out in the first pass of a commit, and the dialog takes its place in the second pass of the
  same commit.
- **Modality:** a modal popup's panel sits inside an element that carries Rune's `El::modal`, which
  accessibility tools see as a dialog. Rune then hit-tests nothing
  outside the modal, gives the focus to the modal's `autofocus` control or its first control, keeps
  the focus inside it, and gives the focus back when the modal goes. Rune leaves a press outside a
  modal popup to the window (`PopupInput::AfterClick`), where the inert content takes nothing.
- **Keys:** a focusable popup takes every key (`popup::forward_keys`). For a modal popup, a plain
  Tab or Shift+Tab that the popup's handlers leave goes on to Rune, which moves the focus to the next
  or previous control inside the popup's key layer and wraps at the ends. Escape closes the dialog.
- **Hover:** `dialog::opened` clears the hover behind the dialog, because the content behind is inert.

## What it doesn't do yet

- **Moving and resizing.** The dialog has no title bar to drag, and no resize edges.
- **A top-level window.** The dialog is a popup of its window, not a window of its own with a
  title bar. It stays open when another app takes the focus, as a Jewel popup that a click outside
  does not close.
- **Popups opened from inside a dialog.** A combo box list, a menu or a tooltip that a control in
  the dialog opens is attached at the window root, outside the dialog's modal subtree. Rune keeps
  input inside the modal, so such a popup shows but takes no pointer input, and its key layer is
  not active. Until the dialog can hold child popups in its modal scope, do not put a control that
  opens a popup in a dialog.
- **Images in the dialog.** Rune's popup surface draws no images, so an icon in a dialog is missing
  (#548). The `dialogs` fixture has no image.

## How dialogs are tested

- `rune-intui/src/ruwel/dialog_tests.rs` checks that the dialog is a native popup centred in the
  window, its layout, the first focus, the focus trap with Tab and Shift+Tab, Escape, the focus
  going back, and that the content behind takes no press, hover or wheel.
- The `dialogs` parity fixture (`jewel-oracle/.../DialogsFixture.kt` and
  `rune-intui/src/fixtures/dialogs.rs`) has two scenarios. `focus_and_escape` opens the dialog
  with Tab and Space, moves the focus with Tab and Shift+Tab, and closes it with Escape.
  `modal_and_buttons` hovers and clicks the Other button behind the dialog, presses Save with
  Space, and closes the dialog with Cancel. Each step compares the behaviour with Jewel's, and each
  snap the tree and the pixels.
- The steps on the content behind the open dialog take no snap. The on-screen oracle's state check
  expects the control under the pointer to be hovered before a capture, and behind a modal layer
  nothing is. The observations still check those steps: no hover, and no click.
