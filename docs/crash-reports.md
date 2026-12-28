# Crash reports

A crash is not lost. When the app panics, `ruwel_app_core::crash` writes a report in a folder of the app. The next start of
the app finds it, and `ruwel_app::bug_report` offers to open [the bug report dialog](bug-report.md) with it. The user reads
the report, and saves it in a zip. Nothing is sent.

It works on macOS, Windows and Linux, not in a browser. It needs the `crash` feature of `ruwel-app-core`, which needs
neither Ruwel nor Rune.

![The banner at the top of the window after a crash](img/crash-banner.png)

## Use it

```rust
use ruwel_app::{about::system_info, bug_report::{BugReport, crash_banner}};
use ruwel_app_core::crash::{Config, Crashes, crash_dir};

// First thing in `main`, after the logs. `logs` is a `Logs`:
let dir = crash_dir("com.example.notes").unwrap_or_else(|| std::env::temp_dir().join("com.example.notes"));
let crashes = Crashes::install(Config::new(dir, "Notes 1.4").logs(&logs));
// When the app makes its state:
report: BugReport::new("Notes", sources).crashes(&crashes),
// On the UI thread while a window is open, such as in the first `AppSpec::poll`:
crashes.set_system(system_info("Notes", "1.4"));
// At the top of the window, on each page:
.children(crash_banner(s, &t, &icons, scale, |s| &s.report, |s| &mut s.report))
```

The dialog itself must be in the app too, with its `poll` and `set_waker`: see [bug-report.md](bug-report.md#use-it).

- **Install it on the main thread.** A panic on the thread that called `install` counts as a crash.
- **A crash before `install` leaves no report.** So call it as early as you can.
- **The system info comes from the app**, because reading it calls the OS, which is not safe in a panic. Without it, the report
  has only the name of the OS and the processor type. The name of the GPU is known only after the first frames, so call `set_system` once
  more then.

An app without Ruwel can use `Crashes::found()` and `CrashReport::offered()`, and draw its own offer.

## What is in a report

| Part | At most |
| --- | --- |
| The app, the time in UTC, the name of the thread, and the place in the code | 500 bytes each |
| The message of the panic | 16 KB |
| The last lines of the [logs](logs.md) in memory | 64 KB |
| The system info | 16 KB |
| The backtrace, also when `RUST_BACKTRACE` is not set | 128 KB |

**Private data is taken out before anything is written.** The [redactor](logs.md#what-is-taken-out) goes over each part, also
the name of the thread and the backtrace. It takes out the home folder and the name of the user. `Config::redactor` changes
that. If a part can't be redacted, the report does not have it, and says so.

The redactor finds only the words that it knows. A message must not have a password or the text of a document in it.

A backtrace also has the paths of the computer that built the app. Those can have the name of the developer in them. To
take them out, build with `--remap-path-prefix`.

A window that hangs is no panic. [freeze-reports.md](freeze-reports.md) has the reports for that, in the same folder.

There is no minidump. So a crash that is not a panic leaves no report, such as a stack overflow or a crash in a
library written in C.

## Where the reports are

`crash_dir` gives the folder:

| OS | Folder |
| --- | --- |
| macOS | `~/Library/Logs/<app>/crashes` |
| Windows | `%LOCALAPPDATA%\<app>\crashes` |
| Linux | `$XDG_STATE_HOME/<app>/crashes`, or `~/.local/state/<app>/crashes` |

The start of a file name says what happened:

| Name | Meaning |
| --- | --- |
| `crash-<time>-….txt` | The app stopped, and the user doesn't know about it yet |
| `offered-<time>-….txt` | The app stopped, and the user saw the offer |
| `panic-<time>-….txt` | The app went on after this panic |

- **There are at most 10 files.** `Config::max_reports` changes that. The files of panics that the app survived go first, then those
  that the user saw, and the oldest first. So an app that crashes at each start does not fill the disk.
- **On macOS and Linux, only the user can read the files and the folder.** On Windows they get the rights of the folder that
  they are in, which belongs to the user.
- **A file is never half written.** It gets its name when all of it is on the disk. Files that end with `.tmp` were not
  finished. The next panic removes those that are older than a minute.

## A panic that does not stop the app

In Rust, a panic in another thread ends only that thread. The report is still written, because it can explain a later
bug. But the next start does not say that the app closed, because it didn't. A panic in a
[background task](background-tasks.md) is such a panic.

| The panic | Counts as a crash |
| --- | --- |
| On the main thread | Yes |
| On another thread | No |
| In a build with `panic = "abort"` | Yes, on each thread |
| In a function that can't unwind, such as a callback from C, or in a `Drop` during another panic | Yes, on each thread. The panic that caused it counts too |
| On the main thread, but something caught it | Yes, until the app calls `Crashes::went_on()` |

**An app that catches panics must call `went_on`.** The hook can't know that something will catch the panic. By default, Rune
catches no panic of a handler, a view or `poll`, so the app stops. Rune does catch them after `App::recover_panics` or
`App::on_panic`. Then call it there. It gives the reports of those panics.

```rust
.on_panic(move |s, panic, tx| { crashes.went_on(); })
```

An app with Ruwel gets this from [internal-errors.md](internal-errors.md), with a notification for the user.

A run writes at most five reports of panics on other threads. So a thread that panics each second does no harm, and there is
still room for a crash.

## The offer

`crash_banner` shows "Notes closed unexpectedly the last time." with two actions. After [a freeze](freeze-reports.md) it says "Notes stopped responding the last time."

- **See Details and Report** opens the bug report dialog, with the crash reports attached. The user can remove them, add a
  description, and read them in the second step.
- **Dismiss** takes the banner away.

The banner stays until the user dismisses it, or saves a report that has the crash in it. So a user who cancels the dialog does not
lose the offer.

**A crash is offered in one start only.** It counts as offered after the banner was in a view. So an app that crashes
before its first view does not lose the offer: the first start that works shows it, with the reports of all those crashes.

Jewel has no such banner. It is Jewel's default error banner, which has its own parity fixture. IntelliJ IDEA lists a crash
of its runtime with the other internal errors at the next start, and its link says "See details and submit report".

## How the hook stays safe

A panic can come at any point, also while a lock is held. These rules keep the hook from making it worse:

- **The panic hook that was there before runs first.** So the usual message is on the screen before a report is tried.
- **Another thread writes the report.** A second panic inside a panic hook would end the process at once. On its own thread it
  ends only that thread. The thread that panicked waits at most 10 seconds.
  `Config::max_wait` changes that.
- **A thread that panics while the app goes on doesn't wait for the backtrace.** It can hold a lock that the window needs.
- **The backtrace comes last.** First the report is written without it. Then it is written again, with the names of the functions.
  To read those can take long in a debug build of a large app, and the user can end the app in that time.
- **It does not wait long for a lock.** When the logs or the system info stay locked for 0.2 seconds, that part is left out, and the
  report says so.
- **A disk that is full or can't be written changes nothing else.** One line on the error output says why there is no report.
- **Threads that panic at the same time** each write their own file.

## What was checked

The tests are in `rune-intui/app-core/tests/crash.rs`, `rune-intui/app-core/src/crash.rs` and
`rune-intui/app/tests/bug_report.rs`. The crashes there are real: the test starts itself as a second process, which panics.

They pass on Linux. The tests of the hook also pass on macOS and Windows, in a small package that has only the hook, the logs
and the redactor. With `panic = "abort"`, a crash on the main thread and one on another thread each left a whole report on both.
**On Windows, the banner and the dialog were not tried.**

The showcase installs the hook too, and its Bug report page has a button that crashes it. This was tried in a real window on GNOME
50, on Wayland, in a debug build:

| What | Result |
| --- | --- |
| Press the button | The showcase ends, and one report is there. Its log lines and system info are in it, and the user's name is not |
| Start it again | The banner is on the first page |
| Follow the link, read the report in the second step, save | The zip has the same bytes as the file on the disk, and the banner goes |
| Start it again | No banner |
| Crash it again, start it, dismiss the banner | The banner goes, and the page keeps its place |

**How long a crash takes** depends on the size of the debug info. This showcase has 1.8 GB of it. When the computer
had read the file before, the showcase ended 0.2 seconds after the click, with the backtrace in the report. When it had not, the 10 seconds
were not enough. Then the report was there without its backtrace.
