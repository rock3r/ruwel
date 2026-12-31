# Safe mode

When an app fails to start several times in a row, its next start uses none of the settings that the user changed. So a bad setting can't lock the user out.
The app says why, and offers to restart normally or to reset the settings.

![The showcase in safe mode: a yellow banner below the title bar says so, with the links Restart Normally and Reset Settings](img/safe-mode.png)

`ruwel_app_core::safe_mode` counts the starts, behind the feature `safe-mode`. `ruwel_app::safe_mode` has the banner, behind a feature with the
same name. Both work on macOS, Windows and Linux, not in a browser.

## Add it to an app

The order matters. An app that should run only once calls `rune::single_instance` first, because a second process that ends there did not fail.

```rust
use ruwel_app_core::{flags::{Flags, Sources}, safe_mode::{Config, Start}};

// 1. In `main`, before the app reads its settings:
let mut arguments = std::env::args_os().skip(1).collect();
let start = Start::begin(Config::new(data_folder.join("starts")), &mut arguments);

// 2. Without the changes of the user:
let (mut flags, _) = Flags::load(FLAGS, Sources { arguments, saved: Some(data_folder.join("flags")), ..Sources::default() });
if start.is_safe() { flags.use_defaults() }

// 3. In the state of the app:
let safe = SafeMode::new(start.clone());
```

Then three lines tell it how the start went, and show the banner:

| Where | Line |
| --- | --- |
| In `AppSpec::poll` | `s.safe.start().shown()` |
| In `App::on_quit` | `s.safe.start().good()` |
| At the top of the window | `safe_mode_banner(s, t, icons, scale, \|s\| &s.safe, \|s\| &mut s.safe, \|s\| s.settings.flags.reset_all())` |

**Without the first two lines, each start counts as failed.** The fourth start is then in safe mode, although nothing is wrong.

An app decides what else it leaves out in safe mode, with `start.is_safe()`. Good candidates are the documents of the last session, plugins, and
the user's shortcuts. The logs, the crash reports and the bug report dialog should work as always, because the user needs them now.

## When a start fails

A start failed if the app ends before one of these:

- The app ran for 10 seconds after the first `shown`. `Config::steady` changes the time.
- The user quit the app, so that `good` ran. It can be right after the start.

It does not matter how the app ended: a panic, a crash in a driver, or a process that the system stopped. Nothing has to run at the end of a
failed start.

After three failed starts in a row, the next one is in safe mode. `Config::failures` changes the number. One good start sets the count to zero.

**After safe mode, one more failed start is enough,** also after Restart Normally. The next start uses the settings again, but nothing shows that they are good
now. If that start fails too, the user gets safe mode at once, and not after three more failures.

While you develop, a start that you end with Ctrl+C in the first seconds counts as failed too.

## How the user gets it

- **After failed starts**, on its own. `start.reason()` is `Some(Reason::Failed(3))`.
- **With the argument `--safe-mode`.** `begin` takes it out of the arguments, so the app doesn't see it. After a `--` it belongs to the app.
- **From the app**, such as with an item "Restart in Safe Mode" in the Help menu. Its action calls `s.safe.restart(true, tx)`.

`restart` asks the app to quit, so `App::on_quit_request` can still ask the user to save. The choice counts for ten minutes. It is stronger than
the arguments, because an app that restarts gets the same arguments again.

**If your app asks there, call `s.safe.cancel_restart(tx)` when the user chooses Cancel,** in place of `tx.cancel_quit()`. It also takes the
choice back. Without it, a start in the next ten minutes would still be in safe mode.

If the app can't write its file, it doesn't restart: the next start would be like this one. The banner then says why.

## The banner

- **Restart Normally** starts the app again with the settings.
- **Reset Settings…** asks first. Then it calls the function that the app gives, and restarts the app. After an error it doesn't restart, and it
  says what went wrong.
- **The close icon** hides the banner until the app ends. The app stays in safe mode.

The texts are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). An error from the system stays as it is.

![The banner of safe mode in Italian](img/safe-mode-texts.png)

![The banner of safe mode in Italian in the dark theme](img/safe-mode-texts-dark.png)

The message has one line, as in each default banner, and ends with "…" in a narrow window.

## The settings in safe mode

`Flags::use_defaults` gives each flag its default until the app ends. The values from the file, the command line and the environment stay where they
are. The registry and the settings dialog show them, and say that they act after a restart. So the user can also repair one setting, and keep
the others.

## The file

It has one line, such as `failed 2`. `begin` writes it at each start, before anything else can fail. A file that is lost or can't be read counts
as no failed start. In a folder where the app can't write, only the argument gives safe mode.

Two processes of an app share the file. So a process that starts while another one is in its first seconds counts one failed start more. The first
good start of either sets it back.

## How it is tested

`rune-intui/app-core/tests/safe_mode.rs` starts a real process that panics because of a flag, until safe mode saves it. The other tests there check the
count, the arguments and the choice for the next start. `rune-intui/app/tests/safe_mode.rs` drives the banner. The Registry page of the showcase
has a button that restarts the showcase in safe mode.
