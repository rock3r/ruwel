# Test an app

The `ruwel-test` crate tests an app that uses Ruwel, with no window, no display and no GPU. A test opens a view, uses
the mouse and the keyboard, and reads what the window shows. The tests run in `cargo test`.

```rust
use ruwel_test::{TestWindow, role};

#[test]
fn a_new_task_comes_last() {
    let mut ui = TestWindow::new(420.0, 320.0).open(Todo::new(&["Buy bread"]), view);
    ui.click("new");                               // a key
    ui.type_text("Call Ada");
    ui.click(role("button", "Add"));               // a role and a name
    assert!(ui.get(role("checkbox", "Call Ada")).is("unchecked"));
    assert_eq!(ui.rt.state.tasks.len(), 2);        // the app's own state
}
```

[`rune-intui/test/examples/todo.rs`](../rune-intui/test/examples/todo.rs) is a small app with its tests in one file. Copy
it to start.

## Add it to an app

```toml
[dev-dependencies]
ruwel-test = { git = "https://github.com/rock3r/ruwel.git", rev = "<the commit that the app uses for Ruwel>" }
```

It needs no `setup.sh`. Use the same commit as for Ruwel, or the app has two copies of Ruwel, and their types don't match.

## Open a window

`TestWindow::new(width, height)` takes the size in points. The scale is 2, and the system has the light theme.

| Call | What it does |
| --- | --- |
| `.scale(1.0)` | Sets the device pixels in a point |
| `.dark()` | Gives the system the dark theme. The view reads it as `cx.env().system_dark`. An app that keeps its theme in its state gets it from there |
| `.allowed_lint("tests/allowed_lint.json")` | Names the file of the layout problems that the app allows |
| `.without_lint()` | Turns the layout check off |
| `.open(state, view)` | Opens a view with its state |
| `.open_with(state, view, \|rt\| rt.with_keymap(keys))` | The same, and changes the runtime before the first frame |
| `.open_app(ruwel::fonts::app(spec))` | Opens a whole app, with its `setup`, `poll` and keymap |

`App::on_ready` doesn't run in `open_app`, because there is no real window.

Each window starts in the same way, so a test gives the same result each time:

- The clock starts at 0. It moves only when the test does something. The date is 1 January 2026, 00:00 UTC.
- The language is `en-US`. The caret doesn't blink.
- The window has a clipboard of its own. A test never reads or changes the clipboard of the computer.

The time zone is the one of the computer. So a test must not expect a certain hour on the screen, unless it sets the time zone itself.

## Say which element

| Write | It means |
| --- | --- |
| `"save"` | The element with this key (`El::key`) |
| `key("row_*")` | The same, where `*` stands for any characters |
| `role("button", "Save")` | The element with this role and this name, as a screen reader gets them |
| `text("Save")` | The element that shows exactly this text |
| `(20.0, 300.0)` | A point of the window. Only for the pointer |

`.inside("dialog")` looks only in the element with that key: `role("button", "OK").inside("dialog")`.

A call needs exactly one element. When there is none, the test fails and lists what is there. When there are several, it
lists them:

```text
no element has role "button" and name "Save". There are:
  text-input "New task"
  button "Add"
  button "More"
```

`role` takes the names of ARIA roles, such as `button`, `checkbox` and `textbox`. It also takes the names that a failed
test and `ui.tree()` show, such as `check-box`. Two things differ from what you may expect:

- **An item of a Ruwel menu has no role of its own.** Find it by its key or its text: `text("Remove Done Tasks")`.
- **The key of a text field is on the box around it.** `ui.click("new")` works, but the box has no value. Read the text
  with `ui.get(role("textbox", "New task")).value`.

**Popups and menus work in the same way.** In Ruwel they are windows of their own. A test finds, clicks and reads what is
in them as it does in the main window, also where a popup reaches out of it.

The same test works for an app that calls [`ruwel::shared_popup::connect`](popups.md): there Rune's own host shows the popups, and
all places are still points of the main window. Turn on the feature `shared-popups`, and open the app with `open_app`:

```toml
[dev-dependencies]
ruwel-test = { path = "../ruwel/rune-intui/test", features = ["shared-popups"] }
```

`ui.check_accessibility()` also finds the same problems. Two things differ:

- **What a screen reader says without the focus**, the role `status`, is in `ui.tree()` inside the popup where the key was pressed, and not
  at the end of the window. So a snapshot with such a line is for one of the two ways.
- **A key that is in two popups** is not a layout problem, because each popup has a tree of its own. It is an error when a test
  asks for the key. Say which one with `inside`.

To read these popups, the feature turns on `test-hooks` of `rune-shell`. Cargo turns that on for each crate that it builds
together with your tests, and not for the app that you ship. With it, Rune stops an app that a test starts with `App::run` and a flag
such as `--snap`. Use `App::try_run` in such a test.

## Use the mouse and the keyboard

| Call | What it does |
| --- | --- |
| `click`, `right_click`, `double_click` | Presses the middle of the part of the element that is in view |
| `click_with("shift", …)` | Clicks while a modifier is held. `"mod"` is ⌘ on macOS and Ctrl elsewhere |
| `hover(…)` | Moves the pointer there and leaves it |
| `drag(…, dx, dy)` | Presses the element, moves by this many points in eight steps, and lets go |
| `drop_files(…, files)` | Drags files from another app over the element, and drops them there. In a real window, only a popup of Rune's own host gets such a drop ([popups.md](popups.md)) |
| `wheel(…, dx, dy)` | Scrolls by points. A positive `dy` shows what is further down |
| `type_text("Ada")` | Types into what has the focus |
| `press("mod+shift+a")` | Presses keys. The names are those of an [action's shortcuts](actions.md): `enter`, `escape`, `tab`, `space`, `pagedown`, `f7` |
| `update(\|app, tx\| …)` | Changes the state as the app itself does |

A click on an element that is scrolled out of view fails, because a user can't do it either. Scroll to it first.

Two calls of `click` are two single clicks. The driver lets enough time pass between them.

## Time

**Each action waits until the window is at rest**: nothing moves, and nothing is left to do. So a test needs no loop of
frames. The time is the window's own clock, so the test itself doesn't wait.

- **A timer** that ends later stays. `ui.advance(0.8)` moves the clock on by 0.8 seconds, for example until a tooltip shows.
- **After a direct change** through `ui.rt`, call `ui.settle()`.
- **A window that is not at rest after 10 seconds** of its clock fails the test. The message names the elements that still
  move.
- **A motion without an end**, such as a progress spinner, never rests. Call `ui.allow_endless_motion(true)` before it
  shows. Each action then runs for half a second. The driver reads this from the window, and can't know that a motion has
  no end.
- **Work on another thread** doesn't follow this clock. Wait for it in the test, or give the app its result with `update`.

## Read the window

`ui.get(…)` gives an `Element`. Its fields are plain values, so `assert_eq!` works on them:

| Field | What it holds |
| --- | --- |
| `key`, `role`, `name`, `value` | What a screen reader gets. An empty string means that there is none |
| `text` | The text that the element itself draws |
| `bounds` | `[x, y, width, height]` in points, from the top left corner of the window |
| `info` | All that Rune knows of the element, such as `text_color` |

`element.is("checked")` tells whether it is in a state: `enabled`, `disabled`, `focused`, `checked`, `unchecked`, `mixed`,
`expanded`, `collapsed`, `selected`, `unselected`, `busy`, `read-only`, `invalid` or `modal`. Another word fails the test,
so that a typing mistake doesn't pass.

| Call | What it gives |
| --- | --- |
| `ui.has(…)` | Whether there is such an element |
| `ui.all(…)` | All of them |
| `ui.focused()` | The key of what has the focus |
| `ui.clipboard()` | The text on the window's clipboard |
| `ui.rt` | Rune's `Runtime`, for all the rest: `ui.rt.state`, `ui.rt.take_url_requests()`, `ui.rt.accessibility_tree()` |

## Layout problems

**The layout linter checks the window after each action**, so a test that only opens a state is also a test of its layout.
Open the states that can break it: empty, long texts, a small window, an open menu.

| Rule | What is wrong | What to do |
|---|---|---|
| `text-overflow` | A text is larger than its box, or pushes what is beside it out of the row | Let it wrap or `truncate`, or give it more room |
| `clip` | A text, a control, an icon or an image is cut off, and no scrolling shows the rest | Give the box that cuts it more room, or let it scroll |
| `escape` | An element reaches out of the box that it is in, to the side | Make it narrower, or the box wider. What floats over the rest needs `raise` |
| `offscreen` | Something is outside the window, where no scrolling gets to it | Let the content shrink or scroll in a small window |
| `text-overlap` | Two texts are on top of each other | Give each its own place. What covers the text below needs an opaque fill |
| `control-overlap` | Two controls are on top of each other, so a click can get to the wrong one | Give each its own place |
| `duplicate-key` | Two elements have the same key, so a click, the focus or the state can go to the wrong one | Put the id of the row in the keys of the row |
| `focus-occluded` | The control with the focus can't be seen: it is covered, cut off or without a size | Move the focus when you cover or hide a control |
| `caret-clipped` | The caret of a text field is outside the field or the window | Make the field large enough for its text style |
| `unnecessary-ellipsis` | A text ends with "…", although there is room beside it | Let the text grow, for example with `grow(1.0)` |
| `text-hygiene` | A text has a `{}` that nothing filled in, a character that can't be shown, or spaces at the end | Correct the text |
| `border-overpaint` | What is in a box covers the border of the box | Keep the content inside the border |
| `a11y-unnamed-control` | A screen reader has no name for a control | Give it a `label` |
| `a11y-input-role` | A text field of one line says that it has several | Add `single_line` to it |
| `tiny-hit-target` | A control is smaller than 12 by 12 points, so it is hard to click | Make the control larger, or only what takes the click |
| `icon-raster-mismatch` | An image is drawn more than 1.25 times as large as its pixels, so it looks blurred | Use a larger image, or one for a display with a scale of 2 |
| `icon-pixel-grid` | An icon is between two pixels, so it looks blurred | Give what is before it a whole number of points |
| `invisible-text-contrast` | A text has nearly the colour of what is behind it, with a contrast under 1.9:1 | Use a colour of the theme that is made for that background |
| `stale-image` | An `async_image` in a `memo_pure` shows an old image | Add the slot's `revision()` to the props of the memo |
| `hover-shift` | Something moves when the pointer is over a control | Keep the room for what the hover shows. A `TestWindow` doesn't check this rule: it needs two states, which `ruwel::layout_lint::lint_hover_stability` compares |

[LAYOUT_LINT.md](LAYOUT_LINT.md) has the exact limits, and says
[which rules know Ruwel's components](LAYOUT_LINT.md#rules-for-any-rune-tree-and-for-ruwels-components).

Correct the layout when you can. When a problem is there on purpose, write it in a file of the app:

```json
{
  "version": 1,
  "entries": [
    {
      "id": "logo-reaches-out",
      "scope": "app",
      "rule": "escape",
      "target": { "key": "logo" },
      "allow": { "max_overflow_pt": 2.0 },
      "reason": "The logo reaches out of its box by design.",
      "owner": "the design team"
    }
  ]
}
```

- `target` has a `key` or a `path`. Both take `*`. The message of a failure gives both.
- `allow` is `{}` for a rule that has no measure: `duplicate-key`, `focus-occluded`, `text-hygiene`,
  `a11y-unnamed-control`, `a11y-input-role`, `invisible-text-contrast` and `stale-image`, and for the rules of [the accessibility check](#accessibility).
- `owner` is any text, such as an issue of the app.

An entry that no test needs any more is not reported, because each test sees only its own window.

## Accessibility

`ui.check_accessibility()` checks what the window gives to people who use a screen reader or a keyboard, and whether its text
is easy to read. Call it on each state of the app that a user can meet:

```rust
let mut ui = TestWindow::new(800.0, 600.0).open_app(app());
ui.check_accessibility();
ui.click(role("button", "Settings"));
ui.check_accessibility();
```

It is a call of its own, and not a part of each action, because it presses Tab and Shift+Tab until the focus comes round. The
focus can be elsewhere afterwards, and a text area that types a tab has one more in its text. So call it last, or on a window
that the test opens for it.

| Rule | What is wrong | What to do |
|---|---|---|
| `unnamed-control` | A screen reader has no name for a button, a field or another control | Give it a `label`. A text field takes its placeholder too |
| `unnamed-image` | A screen reader says that there is an image, but not which | Give it a `label`. If it only decorates, hide it with `.a11y_hidden()` |
| `label-in-name-mismatch` | The name of a control doesn't have the text that shows on it, so a user who speaks to the computer can't say what they see | Put the text in the name: "Wrap long lines: Enabled" |
| `pressable-group` | A press does something, but a screen reader calls the element a group | Give it the role of what it is, such as `button` |
| `low-text-contrast` | Text has a contrast under 4.5:1. For large text, from 24 points or from 18.66 points in bold, the limit is 3:1 | Use another colour of the theme |
| `focus-trap` | Neither Tab nor Shift+Tab gets the focus out of a control | Let one of them go through in `on_key` |
| `unreachable-control` | Tab doesn't get to a control that takes the focus | Look for a control before it that keeps the key |

A problem that the app has to live with goes in the same file as the [layout problems](#layout-problems), with `"allow": {}`.

What the rules leave out:

- **Disabled controls and placeholders** can have any contrast. The contrast of a text over an image or an effect isn't
  known, so it isn't checked. For translucent text, and text in a faded group, the rule measures the colours that show. Text
  with an opacity of 5% or less counts as hidden.
- **The colours of Jewel's own components.** Some of them have less contrast than the rule asks for, such as the default button
  with 4.28:1. Ruwel draws them as Jewel does. `ruwel::a11y_audit::KNOWN_CONTRASTS` has the list, with each measured contrast.
  The rule knows only the colours, so text of the app with exactly the same text and background colours isn't reported either.
- **Rows, tabs and choices.** The arrows go from one to the next, so it is enough that Tab gets to one of them. In a menu, only
  the arrows move.
- **What is behind an open popup.** The popup keeps the keyboard until it closes.
- **The order** in which Tab goes through the window. Read it yourself.

Three rules of Rune's own check are off:

- `focus-role-mismatch` reports what takes the focus and is not a control. In Ruwel that is the rows and tabs that the arrows
  reach, by design. `pressable-group` finds the real mistakes.
- `small-target` wants 24 points in each direction. Jewel decides the sizes of the components, and many are smaller. The
  layout linter reports a control under 12 points as `tiny-hit-target`.
- `duplicate-sibling-name` reports two rows of a list or a tree with the same name. That can be right: two folders can each
  have a file with the same name.

A test can't say how a screen reader sounds. Try the app with one too.

## Snapshots

`ui.assert_snapshot("todo_with_its_menu")` compares the window with `tests/snapshots/todo_with_its_menu.txt`. The file has
one line for each element, as a screen reader gets it:

```text
window
  group "What is there to do?" key="new"
    text-input "New task"
  button "Add" key="add" [disabled]
  button "More" key="more" [focused]
  check-box "Buy bread" key="task_0" [unchecked]
  check-box "Call Ada" key="task_1" [checked]
  group key="rune.native_popup/more.menu"
    group key="more.menu"
      group "Mark All as Done" key="more.all"
        label "Mark All as Done"
      group "Remove Done Tasks" key="more.clear"
        label "Remove Done Tasks"
```

- **To write the files**, run the tests with `RUWEL_UPDATE_SNAPSHOTS=1` in the environment. Read the change before you
  commit it.
- **Without it, a file that is not there is a failure.** So a snapshot that somebody forgot to commit fails in CI.
- The file has no places, sizes or colours, and no boxes that only hold others. A change of these alone doesn't fail the
  test.
- `ui.tree()` gives the same text, to print it while you write a test.

Use a snapshot for the whole of a window, and `get` for one fact. A test with one fact says better what went wrong. Don't
take a snapshot of a text that differs between computers, such as a path.

## No pictures

**The crate doesn't compare pictures.** Rune can draw a frame without a GPU, but not in a way that a test can rely on:

- **It can't draw everything.** Rune's painter for the processor refuses or leaves out blurs, masks, some shadows and
  shader effects. This was read in its source.
- **A popup is a picture of its own.** A picture of the window doesn't have it, or shows it at another place than the app
  does.
- **Text can differ between systems**, because each one can smooth fonts in its own way. Then each system needs its own
  files. This was not measured.
- It was tried only on Linux: a small app without a display and a GPU gave the same picture twice. macOS and Windows
  were not tried.

`ruwel_test::pictures`, which the feature `shared-popups` adds, is for Ruwel's own tests. It compares a popup of Rune's own host with
the same popup through the patches, in one run on one computer. So it needs no files.

For a picture to look at, start the app with `--snap out.png --size 420x320 --scale 2 --theme light`. For the colours in a
test, read `ui.get(…).info`.
