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
| Its name | The dialog has its title as its name for a screen reader. | Jewel has no dialog |
| Out of the accessibility tree | A screen reader reads only the dialog: what is behind it leaves the tree until it closes (anomalyco/rune#1550, #668). | Rune's modal. Jewel has no dialog, so the fixture clears the semantics behind its own |
| First focus | The dialog focuses the control marked with `El::autofocus`, or else its first control. | The fixture's `FocusRequester` on Save |
| Focus trap | Tab and Shift+Tab move the focus among the dialog's controls, and wrap at the ends. No key reaches the content behind. | Compose moves the focus inside the popup's own focus owner |
| No control with the focus | When the focused control is disabled or goes, the dialog takes the focus itself. Escape still closes it, and Tab goes to its first control. | Jewel has no dialog |
| Escape | Escape closes the dialog, unless a control in it takes Escape. | `dismissOnBackPress` |
| Enter | Enter presses the button marked with `El::default_button`, from any control that has no use for Enter. A focused button takes Enter itself, and a text area makes a new line. | IntelliJ's dialogs. Jewel has no dialog |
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
            button_tx(s, t, "save", "Save", ButtonKind::Default, true, save_and_close).autofocus().default_button(),
        ]));
}
```

- Call `dialog::opened` in the handler that opens the dialog, and `dialog::closed` in every handler
  that closes it. `closed` gives the focus back.
- The `on_dismiss` handler runs on Escape. It closes the dialog in the same way.
- Mark one button with `El::default_button`. Enter then presses it, for example from a text field, and a
  screen reader knows it as the default one. `ButtonKind::Default` is only the look.
- Use `button_tx` for a button that closes the dialog, because `closed` needs the `Tx`.
- Build the body and the buttons inside the closures, so that their controls belong to the dialog's
  popup and take hover there.
- For something that must hold everything in the dialog, its buttons too, such as a key handler, use
  `DialogSpec::around`. [Actions](actions.md#the-keys-of-a-window) need it for the window's keys.

### A dialog with a text field

Use `dialog::dialog_view` when the dialog has a text field. Its closures get the state, and Ruwel can call them again:

```rust
root = root.child(dialog_view(s, cx, t, DialogSpec::new("rename", "Rename", 300.0), close,
    |s: &App, _| TextField::new("name").label("Name").on_edit(|s: &mut App| &mut s.name).view(s, &s.theme, &s.name),
    |s: &App, _| vec![button_tx(s, &s.theme, "ok", "OK", ButtonKind::Default, true, rename).default_button()]));
```

`dialog` works too while the app uses Ruwel's popup patches. With
[Rune's own popup host](popups.md#runes-own-popup-host), a field in `dialog` takes no text.

### Popups inside a dialog

A control in a dialog can open a popup, such as a combo box's list or a menu. Attach these popups
with `dialog::dialog_popups`, at the window root right after the dialog, while it is open:

```rust
use ruwel::dialog::dialog_popups;
use ruwel::interaction::in_popup_scope;

// The menu's button and the field go in the dialog: build them in its popup scope, as the body is.
let menu = in_popup_scope("options", || MenuButton::new("more", "More", |s: &App| &s.more, |s: &mut App| &mut s.more)
    .entries(entries())
    .view(s, cx, t));
let field = in_popup_scope("options", || list_combo_box(s, t, None, scale, COLOURS).w(120.0));
// Build the popups in the closure that `dialog_popups` calls.
let popups = || [s.colours.open.then(|| list_combo_box_popup(s, cx, t, COLOURS)), menu.menu]
    .into_iter().flatten().collect::<Vec<_>>();
root = root
    .child(dialog(cx, t, DialogSpec::new("options", "Options", 260.0), close,
        || row().gap(8.0).child(field).child(menu.button),
        || vec![button_tx(s, t, "close", "Close", ButtonKind::Default, true, close).autofocus()]))
    .child(dialog_popups(cx, "options", popups));
```

Build the popups inside the closure that `dialog_popups` calls. A popup that isn't focusable, such
as a combo box's list, then belongs to the dialog: the controls in it take the hover as the dialog's
own do.

| The combo box's list over the dialog | The menu over the dialog |
| --- | --- |
| ![The showcase's Options dialog with its colour list open below the combo box, Blue selected](img/dialogs-options-list.png) | ![The same dialog with the More button's menu open below the button, with Reset and Copy settings](img/dialogs-options-menu.png) |

Each popup then works as it does outside a dialog: it is a native popup window over the dialog, it
takes the pointer and the keys, and it closes in the same way. Escape closes the popup, and a second
Escape closes the dialog. When a menu closes, its button in the dialog takes the focus back, and the
dialog is the open popup again. When the dialog closes while its menu is open, for example by a click
on a button in the dialog, `dialog::closed` closes the menu first, through the menu's own
`on_dismiss`, as the click outside the menu closes it in Jewel.

A control of the dialog that is built before `dialog` runs its closures, such as a `MenuButton`'s
button or a combo box's field, must be built in the dialog's popup scope
(`interaction::in_popup_scope`). Otherwise it takes no hover in the dialog, and a combo box's field
that takes the focus makes the dialog forget the control to give the focus back to.

A popup attached anywhere else, for example at the window root as outside a dialog, shows but takes
no input: the dialog is modal.

`dialog::DIALOG` holds the popup properties. `PopupProperties::modal` is the new property that
makes a popup modal; a dialog is the only Ruwel component that sets it.

## How the shell works

`dialog` is a thin layer over `popup::popup_view`:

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
- **Child popups** (`popup::child_popups`, which `dialog_popups` calls): Rune gives input only to
  the modal's subtree, and only a key layer inside it is active. A native popup root must be a
  trailing child of the window root, not a child of another popup's root, so the child popups cannot
  go inside the dialog's subtree. Rune also counts as part of a modal an overlay anchored to an
  element inside it (`El::anchored`, as a portal in a modal), with everything in that overlay. So
  `child_popups` puts the popups in an overlay of no size, anchored to the dialog's panel, and a box
  inside it moves them back to the window's origin. The overlay is laid out exactly where Rune
  places it (`rune::anchor_rect`), so it moves nothing on screen. It also keeps the focus where it
  is on a press on what takes no focus, such as a list item: outside a modal the app's root does
  that (`El::preserve_focus_on_press`), but Rune looks for it only inside the modal.
- **Child popup state:** a popup that isn't focusable, such as a combo box's list, is part of the
  dialog: its items take the hover as the dialog's controls do. A focusable popup, such as a menu,
  is the open popup while it is open (`popup::opened`), and the dialog's controls are the content
  behind it. `popup::opened` keeps the dialog's record aside, and `popup::closed` gives it back when
  the menu closes. A menu reports its close once per open level; the calls after the first, in the
  same commit, leave the dialog's record alone, and `dialog::closed` closes the dialog through
  `popup::closed_modal`, which always closes it.

```mermaid
flowchart TD
    root[Window root] --> content[Content: inert while the dialog is open]
    root --> layer["dlg__layer"]
    layer --> droot["Native popup root: dlg"]
    droot --> modal["El::modal"]
    modal --> panel["Panel dlg: title, body, buttons"]
    root --> overlay["dlg__popups: overlay of no size, anchored to dlg"]
    overlay --> box[Box at the window's origin]
    box --> list["Native popup root: the combo box's list"]
    box --> menu["Native popup root: the menu"]
    overlay -. "anchored inside the modal, so Rune counts it as part of the modal" .-> panel
```

### With Rune's own popup host

In an app that starts with `ruwel::fonts::app`, a dialog and each popup that it opens are trees of their own
([popups.md](popups.md#runes-own-popup-host)). `El::modal` works inside one tree only, and it would take the focus away from a
menu of the dialog. So Ruwel does its work:

- **Modality:** `app_view` puts `El::inert` on the root of the window while a dialog is open. A dialog under another dialog is
  inert in the same way.
- **The first focus:** the control with `El::autofocus` gets it, or the first control when no control asks for it.
- **The focus after a dialog over a dialog:** Rune gives the focus before it builds the lower dialog again, which is still inert
  then. So Ruwel waits for that tree, and gives the focus after it.
- **Another app becomes active:** the dialog stays open. Menus and lists close.

## What it doesn't do yet

- **Moving and resizing.** The dialog has no title bar to drag, and no resize edges.
- **A top-level window.** The dialog is a popup of its window, not a window of its own with a
  title bar. It stays open when another app takes the focus, as a Jewel popup that a click outside
  does not close.

## How dialogs are tested

- `rune-intui/src/ruwel/dialog_tests.rs` checks that the dialog is a native popup centred in the
  window, its layout, the first focus, the focus trap with Tab and Shift+Tab, Escape, Enter, the focus
  going back, and that the content behind takes no press, hover or wheel.
- The `dialogs` parity fixture (`jewel-oracle/.../DialogsFixture.kt` and
  `rune-intui/parity/src/fixtures/dialogs.rs`) has three scenarios. `focus_and_escape` opens the dialog
  with Tab and Space, moves the focus with Tab and Shift+Tab, and closes it with Escape.
  `modal_and_buttons` hovers and clicks the Other button behind the dialog, presses Save with
  Space, and closes the dialog with Cancel. `popups_in_dialog` opens the Options dialog, picks a
  colour in its list combo box with the pointer and with the keys, runs the items of its menu with
  the pointer and with the keys, and closes the list, the menu and the dialog with Escape (#662).
  Jewel's menu items take no interaction source, so the oracle cannot see their hover: the one step
  that ends with the pointer on a menu item has an allowed difference for `hovered`.
  Each step compares the behaviour with Jewel's, and each snap the tree and the pixels.
- `rune-intui/src/ruwel/dialog_popups_tests.rs` checks a list combo box and a menu in a dialog: they
  open as native popups over it, take the pointer and the keys, and close; the focus and the
  dialog's record come back. Closing the dialog closes its open menu. Closing a menu with an open
  submenu, or using the combo box, leaves the dialog able to give the focus back to its opener. It also checks that the same
  popups attached at the window root take no input.
- `rune-intui/test/tests/dialog_lost_focus.rs` disables or removes the control with the focus, and
  checks Escape, Tab and Shift+Tab after that, also with a menu open and in an inactive window.
- `rune-intui/test/tests/dialog_menu_focus.rs` opens a dialog from an item of a menu, in the window and
  in another dialog: after the dialog closes, the menu button has the focus again.
- `rune-intui/tests/dialog_windows.rs` runs dialogs with Rune's own popup host: a dialog over a dialog, a text field, the first
  focus, and another app that becomes active. The parity test `rune_host_shows_the_popups_as_the_patches_do` plays the three
  scenarios with that host too.
- The steps on the content behind the open dialog take no snap. The on-screen oracle's state check
  expects the control under the pointer to be hovered before a capture, and behind a modal layer
  nothing is. The observations still check those steps: no hover, and no click.
