# Freeze reports

When the window of an app hangs, the user ends the app, and nobody knows why. With `ruwel_app_core::freeze`, a UI thread that
does not respond for five seconds leaves a report. It says what the thread was doing. The next start of the app offers
to report it, in the same banner and with the same dialog as [a crash](crash-reports.md). Nothing is sent.

It works on macOS, Windows and Linux, not in a browser. It needs the `freeze` feature of `ruwel-app-core`, and the reports of
crashes, because it writes in the same folder and with the same rules.

## Use it

```rust
use ruwel_app_core::freeze::Freezes;

// In `main`, after `Crashes::install`, on the main thread:
let freezes = Freezes::new(&crashes);
freezes.watch(rune::App::new(spec)).run();
```

With `BugReport::crashes` and `crash_banner` in the app, there is nothing more to do. See
[crash-reports.md](crash-reports.md#use-it).

- **Keep `freezes` until the app ends.** When the last clone is dropped, nothing watches the app any more.
- **`Freezes::after` takes another time.** The default is the one after which Windows says that an app does not respond. The
  least is two seconds.
- **`watch` sets `App::stall_watchdog`.** The app must not set it too. An `on_diagnostic` of the app stays.

**Say when a wait is expected.** Some waits of the UI thread are no fault, such as a dialog that another program shows. On
Linux, `rune::MessageDialog` is one. Then no report is written until the result of `expected_wait` is dropped:

```rust
let _wait = freezes.expected_wait();
MessageDialog::info("The file has changed").show();
```

## What is in a report

It has the parts of [a crash report](crash-reports.md#what-is-in-a-report), without the place in the code. The same redactor goes
over each part. For example:

```text
App: Notes 1.4
Time: 2026-12-28T11:32:53.452Z
Thread: main

Message:
The app did not respond for 5 seconds, in the phase "handler". Then it went on, after 8.0 seconds in all.

The last lines of the log:
…

Backtrace:
   0: libsystem_kernel.dylib + 0x4308  __semwait_signal
   1: libsystem_c.dylib + 0xe054  nanosleep
   2: notes + 0x3c0b8cc  _RNvNtNtCsdnanKjkF2cC_3std6thread9functions5sleep
   3: notes + 0x11760  _RNvCs3tr44GhQBA8_5notes14read_the_notes
   …

Build: 5F0B3C0E7D3B3A5E8C1D9A60B2E4F718
```

**The phase** says which part of the app ran: `handler`, `view`, `poll`, `update`, `layout`, `paint` or `present`.

**The backtrace** has at most 128 functions, with the innermost first. Nothing else of the stack is in the report, because the values
there can be private.

| System | How a function is shown |
| --- | --- |
| macOS with Apple silicon | The file, the place in it, and the name when the app has symbols |
| Linux with glibc | The same, but most functions of the app have no name |
| Windows on x64 | The file and the place in it |
| macOS with Intel, Windows on Arm, other Linux systems | The report has no backtrace, and says so |

**The build says which symbols fit.** It is the UUID on macOS, the build ID on Linux, and the GUID and age of the PDB on Windows. Keep
the symbols of each release. Then these find a function:

- macOS: `atos -o Notes.dSYM/Contents/Resources/DWARF/notes -offset 0x11760`
- Linux: `addr2line -Cfie notes.debug 0x11760`

Each place but the first is where the function goes on after a call. So it can be one line too late.

## The files

| Name | Meaning |
| --- | --- |
| `freeze-<time>-….txt` | The app hangs, or something ended it while it did. The next start offers this one |
| `offered-<time>-….txt` | The user saw the offer |
| `unfroze-<time>-….txt` | The app went on, or it ended by itself |

- **The report is there as soon as the freeze counts**, because the user can end the app at any time. The backtrace comes right
  after it. When the app goes on, the same file gets the time in all and its new name.
- **An app that goes on offers nothing.** But the file stays, for whoever looks for it.
- **A run writes at most five reports.** They count for the ten files that crash reports may have. The ones with `unfroze` go first.
- **A folder that can't be written changes nothing.** The log says why.

## What is no freeze

| What happens | Why there is no report |
| --- | --- |
| The computer sleeps, or a debugger stops the app | The last second is counted in short steps. If one of them takes too long, the whole app stood still, and the second starts again |
| A dialog of the system is open, on macOS and Windows | The system still gets an answer from the app. macOS runs a piece of work on the main queue, and Windows sends an empty message to the window |
| The app waits for something that it wants | It holds the result of `expected_wait` |

A window at rest costs nothing: Rune's watchdog sleeps while no turn runs. In a window on a Mac, the app used 3.8 ms of CPU in 40
seconds with it, and 3.7 ms without.

**Not every freeze is found.** Rune counts the time of its own turns. So it does not see work before the window opens, nor a callback of
the system that does not come through Rune.

## How it stays safe

The app must never be worse off because something looked at it. So:

- **Windows and macOS stop the thread for a moment.** In that time nothing takes a lock or memory, because the thread can hold the lock
  that this needs. macOS follows the frame pointers. Windows only copies the stack, and reads the copy when the thread runs again.
- **Linux does not stop it.** A signal makes the thread read its own stack. A thread that takes no signal for half a second gets no
  backtrace. The signal is `SIGRTMIN + 5`, which the app must not use.
- **The backtrace is read on a thread of its own**, after the report is on the disk. If that waits for a lock of the thread that hangs, only
  the backtrace is missing.

## What was tried

The tests are in `rune-intui/app-core/tests/freeze.rs`, `rune-intui/app-core/src/freeze.rs` and
`rune-intui/app-core/src/freeze/system.rs`. The freezes in the first file are real: the test starts itself as a second process, which
hangs, and ends it. The unit tests in the second file run the same watcher with shorter times.

`examples/freeze.rs` opens a window that hangs in several ways. **On a Mac with Apple silicon**, it found one hang, two in a row, and one
that did not end. Three seconds of work, a dialog of the system, and an expected wait left no report. **On Windows 11 on x64**, in a
session without a visible desktop, and **on Linux on x64** (glibc 2.43, GNOME on Wayland, without a screen), the results were the same,
but on Linux the dialog left a report: there the app has to say that it waits. On each system, the build in the report was the one in the
program.

Before that, a small program read the stack of a thread again and again, while the thread allocated, loaded and unloaded
libraries, started threads or panicked:

| System | Result | The longest stop |
| --- | --- | --- |
| macOS, Apple silicon | About 40,000 reads, no crash and no deadlock | 42 ms, on a busy computer |
| Windows, x64 | About 300,000 reads while it loaded and unloaded libraries, no crash and no deadlock | 8 ms |
| Linux, x64, glibc 2.43 | 40 runs, no crash and no deadlock | 0.1 ms |

Not tried: a Windows desktop that someone sees, a computer that really sleeps, an app from the App Store with its sandbox, and a window that is hidden.
