# The bug report dialog

`ruwel_app::bug_report` writes a bug report with the user, and saves it in a zip on this computer. The user sees each
file of the report before that. The zip has exactly those bytes. If the app has a server, the user can also
[send the report](#send-the-report) there. If it has none, the dialog sends nothing.

It works on macOS, Windows and Linux, not in a browser. [report-data.md](report-data.md) explains how the data is
collected, and what is taken out of it.

![The first step: a description, attached files, and the choice to add the data of the app](img/bug-report-write.png)

![The second step: the list of the files, with the content of a log](img/bug-report-check.png)

## Use it

```rust
use ruwel_app::{about::system_info, bug_report::{self, BugReport, bug_report_dialog}};
use ruwel_app_core::report::{Content, Source};

// In the app's state:
report: BugReport,
scrolls: Scrolls, // with `HasScrolls` for the state
// When the app makes its state. `logs` is a `Logs`:
report: BugReport::new("Notes", move || vec![
    Source::system(&system_info("Notes", "1.4")),
    Source::new("settings.toml", || Ok(Content::file(settings_path())?)),
    Source::logs(&logs),
]),
// In `AppSpec::setup`, and in `AppSpec::poll`:
s.report.set_waker(move || waker());
s.report.poll(tx)
// In the handler of a menu item or a button:
bug_report::open(s, |s| &mut s.report);
// In the view, at the root of the window:
bug_report_dialog(s, cx, &t, &icons, |s| &s.report, |s| &mut s.report)
```

**Without `poll`, the second step never opens.** `poll` returns true when the view must be built again. Without
`set_waker`, the dialog waits until something else wakes the app.

## Add the data of the app

The function that you give to `BugReport::new` returns the app's [sources](report-data.md#add-a-source).

- **It runs on the UI thread**, so it can call `system_info`, which reads the displays. It must be fast.
- **It runs more than once:** when the dialog opens, for the names of the files, and again each time that the user goes
  to the second step. So the second step always has new data.
- **The function in each source runs on another thread.** Read files there.
- **Put the most important source first.** The first ones get their place first when the report is full.

The dialog says the names of these files, and the user can leave all of them out. An app without sources returns an empty
list, and then the dialog does not ask.

`BugReport::redactor` changes what is taken out of the text. The description and the files of the user are redacted too.

## Send the report

An app with a server of its own gives the dialog an [outbox](uploads.md#send-it-later). Then the second step has the button **Send**:

```rust
// In `AppSpec::setup`. The folder is for the reports alone:
let uploader = Uploader::new("https://example.com/reports").expect("this is an https address");
if let Ok(outbox) = Outbox::open(Config::new(data_folder.join("reports"), uploader), { let waker = waker.clone(); move || waker() }) {
    s.report.set_outbox(Arc::new(outbox));
}
// At the top of the window, next to `crash_banner`:
bug_report::unsent_banner(s, &t, &icons, scale, |s| &s.report, |s| &mut s.report)
```

![The second step with the buttons Save and Send, and the name of the server](img/bug-report-send.png)

**Nothing goes out before the user presses Send.** The second step says the name of the server.

![Three dialogs: the server has not answered yet, the report is sent, and the server is busy](img/bug-report-outcomes.png)

| What happens | What the user sees |
| --- | --- |
| The report goes out | The progress. **Don't Send** stops it and goes back to the second step |
| The server confirms it | "The report is sent", with the reference of the server and a link to copy it |
| The server is busy, or there is no network | The reason, and that the app will try again. **Try Now** does it at once |
| The server refuses it, or the outbox is full | The second step again, with the reason. The user can save the report |

The user can close the dialog, and the app, as soon as the report is in the outbox. The app sends it later, also after a restart.

**A report that waited can still fail when the dialog is closed.** `unsent_banner` tells the user, who can save or delete that report.
Without this banner, nobody hears about it.

![The banner for a report that the server refused later](img/bug-report-unsent.png)

A stopped report can still be on the server, because the last bytes can be out already. The dialog says so. If the user sends it again,
the server gets a second report.

## After a crash or a freeze

`BugReport::crashes` and `crash_banner` offer this dialog at the next start after a crash, with the report of the crash attached.
[crash-reports.md](crash-reports.md) explains that. [freeze-reports.md](freeze-reports.md) does the same for a window
that hangs.

## The first step: write

The user needs a description or an attachment to go on. The description becomes `description.txt`.

There are two ways to attach files:

- the button **Attach Files…**, which opens the file dialog of the OS;
- a paste of files or of an image, also when a button has the focus. A paste with text in it goes into the description.

The dialog also has the code for a drop of files, but it does not say so, because a drop does not work yet. The dialog is a
popup window of its own, and that window does not take drops. On Linux this was tried with a real window: Wayland and X11 both
refuse the drop. On macOS and Windows it was only read in Rune's code, where only the main window asks for drops.
[#926](https://github.com/rock3r/ruwel/issues/926) is about this.

**A file that does not fit is refused, with the reason.** A file can have at most 10 MB, and all files together 20 MB. The
collector cuts what is longer, and a cut image or zip does not open. So the user hears about it before the report is made. The
other 5 MB are for the data of the app. A folder is refused too, because a report has only files.

## The second step: check

The report is collected on another thread. The user can cancel that, and gets the first step back with all input. The work
that has started still runs to its end, but nobody sees its result.

Then the dialog shows the list of the files, with `report.txt` first. Text is shown as text, and an image as an image.
Another file only has a note with its size.

- **Back** keeps the description and the attachments.
- **Save Report…**, or **Save…** next to **Send**, opens the save dialog of the OS, and writes the zip on another thread. An error stays on the screen,
  and the user can try again.
- **After the save**, the dialog says where the file is, and shows it in the file manager of the OS.

The save dialog of the OS asks before it replaces a file. These dialogs do this by default, and Rune's code does not turn
it off, but this was only tried on GNOME. On Linux it can give back a name without `.zip`. Then the bug report dialog adds
it. If a file has that new name already, the save fails and the file stays, because the user was not asked about it.

## Close

Escape and Cancel ask first when there is input that is not saved. The answer Keep Editing has the focus. After a save there is
nothing to lose, so the dialog closes at once. The same is true for a report in the outbox.

The close button of the window does not ask by itself, because the window belongs to the app. Add this to the `App`:

```rust
.on_close_request(|s, tx| bug_report::may_close(s, tx, |s| &mut s.report))
```

After Discard the window is still open, and the user closes it again.

## Keyboard and screen reader

| Key | Where | What it does |
| --- | --- | --- |
| Tab, Shift+Tab | Everywhere | The next or previous control. The description never gets a tab |
| Ctrl+V or ⌘V | The first step | Attaches a file or an image, or pastes text into the description |
| Up, Down, Home, End | The list of files | Shows another file |
| Up, Down, Page Up, Page Down, Home, End | The content of a file | Scrolls |
| Enter | The list and the content of a file | Presses **Send**, or **Save Report…** without a server. After a save, it presses **Close** |
| Escape | Everywhere | Cancels the collection, or closes the dialog, and asks first when needed |

The focus starts in the description. The second step starts in the list, and after a save the button Close has the focus.

A screen reader gets the names of all controls and files. It also hears what is attached, removed, refused, ready and
saved, sent, and not sent yet.

## A long log

Only the rows that are on the screen are made, so a long log does not slow the dialog down.

| What happens, with a log of 10 MB and 120,000 lines | Median time |
| --- | --- |
| Collect the report, on another thread | 93 ms, once |
| Show the log | 13 ms |
| Page Down in the log | 1.8 ms |
| A frame in which nothing changes | 0.004 ms |
| Change the width of the window, which wraps all lines again | 67 ms |

This was measured on Linux in a release build, with a log of 10 MB, which is the most that a file has in a report. A frame
ends with the list of what to draw, without the work of the GPU. To measure it, use
`cargo run --release -p ruwel-app --example bug_report_bench`.

A long line has more than one row. The rows are counted in characters of JetBrains Mono, so a line with emoji or with
characters that this font does not have can be cut at the right side.

## What was checked

The tests are in `rune-intui/app/tests/bug_report.rs`. They run without a window: the clipboard, the file dialogs and the
drag come from the test.

The dialog was also used in a real window of the showcase, in a debug build on Linux, with input from a test program:

| What | GNOME 50 on Wayland | X11 with openbox |
| --- | --- | --- |
| Type a description, go to the second step with the keyboard, read the files | Works | Works |
| Paste an image, and a file, from another app | Works | Not tried |
| Use another app, click in the dialog, and type again | Works | Not tried |
| Attach a file with **Attach Files…** | Works | Not tried |
| Save the report, also with a name without `.zip`, and open the zip | Works | Not tried |
| Save with the name of a file that exists | The save dialog asks first | Not tried |
| Show the saved file in the file manager | Works | Not tried |
| Drop a file from another app | Refused | Refused |

**macOS and Windows were not tried with a real window.**

Jewel has no such dialog, so there is no parity fixture for it.
