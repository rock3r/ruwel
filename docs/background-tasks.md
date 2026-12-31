# Background tasks

An app can do long work without a frozen window. `ruwel_app_core::tasks` runs the work on another thread. The user sees its
progress in the status bar, and can cancel it. The app learns how it ended. If the work panics, the app goes on.

It works on macOS, Windows and Linux, not in a browser. `ruwel_app_core::tasks` needs the `tasks` feature of `ruwel-app-core`, and
only Rune. `ruwel_app::tasks` draws the status bar part and the list, and needs Ruwel.

![Three tasks: the oldest one in the status bar, and all of them in the popup above it](img/background-tasks.png)

## Use it

```rust
use ruwel_app::tasks::{self, TaskList, task_indicator, task_popup};
use ruwel_app_core::tasks::{Outcome, connect};

// In the state of the app:
background: TaskList<Notes>,
// Before the app runs:
connect(&app, |s| &mut s.background.tasks);
// In the poll of the app. It says whether to draw again:
tasks::poll(s, tx, |s| &mut s.background)
// At the end of the status bar:
.children(task_indicator(s, cx, &t, &icons, |s| &s.background, |s| &mut s.background))
// At the root of the window, after everything else:
.children(task_popup(s, cx, &t, &icons, |s| &s.background, |s| &mut s.background))
```

Then start a task, for example in the handler of a button:

```rust
s.background.tasks.start(
    "Export notes",
    // On another thread:
    move |task| {
        for (i, note) in notes.iter().enumerate() {
            task.check()?;
            task.report(i as f32 / notes.len() as f32, format!("{i} of {}", notes.len()));
            export(note)?;
        }
        Ok(notes.len())
    },
    // On the UI thread, when the work ended:
    |s, outcome, tx| s.status = match outcome {
        Outcome::Finished(count) => format!("{count} notes are exported"),
        Outcome::Failed(error) => format!("The export failed: {error}"),
        Outcome::Cancelled => "The export was cancelled".to_owned(),
        Outcome::Panicked(message) => format!("The export broke: {message}"),
    },
);
```

The work can't use the state of the app, because it runs on another thread. Give it a copy of what it needs.

**Tell the user how a task ended.** The indicator only goes away. Say it in the status bar, and also with `tx.announce`, so that a
screen reader reads it.

An app without Ruwel can keep a `Tasks` in its state. `Tasks::running()` has what to draw, and `Tasks::cancel()` cancels.

## Progress

`task.report(fraction, text)` says how far the work is. The fraction goes from 0 to 1. Use `None` when the work can't know it. The
bar then moves without an end.

**Report as often as you like.** The window shows only the last of the reports that come within 50 ms. So one task redraws the
window at most 20 times a second.

## Cancel

**The work must stop by itself.** No thread can be stopped safely from outside. Call `task.check()?` often, such as for each file.
It reads one flag. After a cancel it returns an error, and `?` ends the work. A wait that can't check the flag, such as a slow
network request, needs a time limit of its own.

Until the work returns, the task stays in the list and says "Stopping…".

| The work returns | Without a cancel | After a cancel |
| --- | --- | --- |
| A value | `Finished` | `Finished`. The work was done before it saw the cancel, so the value is real |
| An error | `Failed` | `Cancelled`, with any error, because a cancel can cause other errors |
| Nothing, because it panicked | `Panicked` | `Panicked` |

## A panic in the work

**Only the task ends.** The app gets `Outcome::Panicked` with the message. With [crash reports](crash-reports.md) on, the panic also
leaves a `panic-….txt` file. The next start of the app does not offer it, because the app did not stop.

This does not work in a build with `panic = "abort"`. There, a panic on any thread ends the app.

A panic in the last closure of `start` is different. It runs on the UI thread, so it is a crash of the app.

## When the app closes

- **The outcome arrives once, or never.** It never arrives when the app quits first.
- **Closing the last window quits the app.** Rune does not wait for the work. The process ends, and the work stops at the point where
  it is. So write a file under another name first, and rename it when it is complete.
- **With `App::keep_running`, a task goes on without a window.** Its outcome arrives as usual.
- **To ask the user first,** look at `tasks.running()` in `App::on_close_request` and `App::on_quit_request`.
- When the state of the app is dropped, each task is cancelled. That matters only when the process goes on, as in a test.

## The indicator and the popup

The indicator shows the oldest task: its title, its text, its bar and a button to cancel it. `+2` means that two more tasks run.
A press on the text opens the popup with all tasks. The popup closes after the last task.

The popup is a native window. It stays open when the user presses something in the window, so they can work on.

| Key, with the focus in the popup | What it does |
| --- | --- |
| Tab, Shift+Tab | Goes to the next or previous button, and around at the ends |
| Space, Enter | Presses the button |
| Escape | Closes the popup, and gives the focus back |

When a task ends while its button has the focus, the next button gets the focus. A screen reader gets the title and the percentage
of each bar, and names such as "Cancel Export notes".

These texts are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). The title and the progress of a task are
the app's own.

Jewel has no such component. IntelliJ IDEA is the reference for the look and the behaviour. These parts are different:

- The indicator shows the title before the text, because "3 of 40" alone does not say what runs.
- `+2` is before the bar, so that it is part of the button that opens the popup.
- The indicator stays when the popup is open. IntelliJ IDEA shows "Hide processes" there.
- The user can't move or resize the popup.

## How it works

`start` runs the work on Rune's pool of threads (`rune::task`). The first report after a quiet time sets a timer of 50 ms. When it
ends, `AppHandle::update_if` puts the last report in the state. The end of the work is one `AppHandle::update`, which takes the task
out of the list and calls the last closure.

The tests are in `rune-intui/app-core/tests/tasks.rs` and `rune-intui/app/tests/tasks.rs`. The work in them runs on real threads. For
the crash report, the test starts itself as a second process. The showcase has a Background tasks page, with work that finishes,
fails and panics.

These were also tried in a real window on GNOME with Wayland: progress, the popup, its keys, a cancel, a panic, and closing the
window while a task runs. macOS and Windows were not tried.
