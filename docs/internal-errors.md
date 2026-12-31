# Internal errors

One error in a button should not end the whole app. With `App::on_panic`, Rune catches a panic of a handler or a view, and
`ruwel_app::bug_report` tells the user and offers to report it. By default, Rune catches nothing, and the app ends.

It works on macOS, Windows and Linux, in a build that unwinds, which is Rust's default. With `panic = "abort"` the app ends. So it does in
a browser.

![A notification says that something went wrong, with a link to report it](img/internal-error-notification.png)

## Use it

The app needs [crash reports](crash-reports.md), [the bug report dialog](bug-report.md) and [notifications](notifications.md). Give
the errors a group of their own, such as `Group::new("errors", "Internal errors", Show::Sticky)`.

```rust
use ruwel_app::bug_report::{caught, error_page, notify_error};

ruwel::fonts::app(spec)
    .recover_panics_with(|s, panic, cx| error_page(s, panic, cx, &theme(s), |s| &s.report, |s| &mut s.report))
    .on_panic(|s, panic, tx| {
        let t = theme(s);
        if caught(s, panic, tx, &t.texts.app, |s| &mut s.report) {
            notify_error(&mut s.balloons.notifications, "errors", tx, &t.texts.app, |s| &mut s.report);
        }
    })
```

If the app draws its own title bar, put it above the `error_page`. Without it, the user can't move or close the window.

The texts are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). `caught` and `notify_error` take the texts of the
theme, because they run outside of a view. The message of the panic stays in English, for the developer.

![The page after an internal error, in Italian](img/internal-error-texts.png)

![The page after an internal error, in Italian in the dark theme](img/internal-error-texts-dark.png)

## What the user sees

| What happens | What the user sees |
| --- | --- |
| A handler panics | The app goes on, with a notification |
| A view panics once | The same. The page is built again at once |
| A second panic comes less than 5 seconds after the last one | The error page, until the user presses **Reload** |
| The app ends while the error page shows | The next start [offers the report](crash-reports.md#the-offer) |

**See Details and Report** in the notification opens the bug report dialog. The reports of all errors of this run are attached, until the user
saves or sends them. There is only one such balloon: a new one takes the place of the one before.

![The error page, with the message and the buttons Reload and Copy Details](img/internal-error-page.png)

The error page takes the place of the whole window, because nothing in it can be drawn. The app's `poll` does not run in that time.

## What happens to the state

**The state stays as the handler left it.** This was measured with a handler that changes the state, copies a text, and then panics:

| What | After the panic |
| --- | --- |
| A change of the state before the panic | It is still there |
| What the handler asked of its `Tx`, such as the copy | It does not happen |
| The text in a field | It is still there |
| The next click on another button | It works |

So a handler that panics between two changes leaves only the first one. If two parts of your state must agree, check them in `on_panic`, before
`caught`, and repair them there. If that is not possible, don't go on: end the app with `std::process::exit`, and the next start offers the report.

A lock that a handler holds is poisoned after its panic, as always in Rust.

## The window stops for a moment

The app waits until the report is written, with the names of the functions. In the showcase's debug build on Linux, the notification came at
most 0.24 seconds after the click. In a debug build of a large app that the computer has not read yet, it can take up to 10 seconds.
`Config::max_wait` changes that limit.

## Differences from IntelliJ

IntelliJ IDEA shows a red icon in the status bar and a balloon, and lists all errors in one dialog. Ruwel has the balloon, and the bug report
dialog in place of that list. Jewel has nothing for this.

## What was checked

`rune-intui/app/tests/internal_errors.rs` drives a small app with real panics, and the showcase has a test of its own. In a real window on
Linux (X11), the buttons **Cause an Error** and **Break This Page** on the showcase's Bug report page did what the table says. macOS, Windows, Wayland and a
screen reader were not tried.
