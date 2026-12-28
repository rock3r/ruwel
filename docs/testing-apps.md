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

## Use the mouse and the keyboard

| Call | What it does |
| --- | --- |
| `click`, `right_click`, `double_click` | Presses the middle of the part of the element that is in view |
| `click_with("shift", …)` | Clicks while a modifier is held. `"mod"` is ⌘ on macOS and Ctrl elsewhere |
| `hover(…)` | Moves the pointer there and leaves it |
| `drag(…, dx, dy)` | Presses the element, moves by this many points in eight steps, and lets go |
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
Open the states that can break it: empty, long texts, a small window, an open menu. [LAYOUT_LINT.md](LAYOUT_LINT.md)
explains the rules, and
[which of them know Ruwel's components](LAYOUT_LINT.md#rules-for-any-rune-tree-and-for-ruwels-components).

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
  `a11y-unnamed-control`, `a11y-input-role`, `invisible-text-contrast` and `stale-image`.
- `owner` is any text, such as an issue of the app.

An entry that no test needs any more is not reported, because each test sees only its own window. The check of
`hover-shift` is not part of this. It needs two states to compare: `ruwel::layout_lint::lint_hover_stability` does it.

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

For a picture to look at, start the app with `--snap out.png --size 420x320 --scale 2 --theme light`. For the colours in a
test, read `ui.get(…).info`.
