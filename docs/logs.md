# Logs

`ruwel_app_core::logs` keeps what an app logs, in files that stay small and in memory. It needs the crate's `logs`
feature, and neither Ruwel nor Rune. It works on macOS, Windows and Linux, not in a browser.

Code logs with the [`log`](https://docs.rs/log) crate, as many Rust libraries already do. The app installs the logs
once, first thing in `main`:

```rust
use ruwel_app_core::logs::{Config, Files, LevelFilter, Logs, log_dir};

let mut config = Config::default().level_for("wgpu_core", LevelFilter::Warn);
if let Some(dir) = log_dir("com.example.notes") { config = config.files(Files::new(dir)); }
let logs = Logs::install(config)?;

log::info!("opened {} notes", notes.len());
```

- **Levels.** The default is `Info` and up. `level_for` sets another one for a module path and all that is inside it.
- **Libraries that use `tracing`** arrive too, when the app turns on the `log` feature of the `tracing` crate.
- **Rune's own messages** don't arrive: Rune prints them to the standard error output.

## The files

`log_dir` gives the folder where each OS expects logs:

| OS | Folder |
| --- | --- |
| macOS | `~/Library/Logs/<app>` |
| Windows | `%LOCALAPPDATA%\<app>\logs` |
| Linux | `$XDG_STATE_HOME/<app>/logs`, or `~/.local/state/<app>/logs` |

- `app.log` is the newest file, then `app.1.log`, and so on. The default is five files of 2 MB. `Files` has both limits.
- Each record is written at once, so the last one before a crash is in the file.
- Times are in UTC. The second and later lines of a message start with a tab.
- A second copy of the app that runs at the same time writes in `app-2.log`, with the same limits.
- If a file can't be written, the app goes on. `logs.file_error()` says why.

## The records in memory

`logs.records_from(number)` gives the records from that number on. Each record has the next number, so a view that
remembers the last one asks only for the new ones. The default keeps about 4 MB of the newest records. A message
longer than 16 KB is cut. `logs.oldest()` is the number of the oldest one that is still there.

`logs.watch(wake)` tells a view about new records, so that it needs no timer:

- It calls `wake` once, and not again until the view calls `take()` on the `Watch` that it got. So a thousand records
  between two frames wake the app once.
- `wake` runs on the thread that logged. It can read the logs, and log.
- A view may log each time it is built. The second record in a row from the thread that called `take()` does not wake
  the app, so the app comes to rest after a few frames. This does not help when a second thread logs once for each
  frame, such as a render thread. Each of those records asks for one more frame.
- The `Watch` stops when it is dropped.

## The log viewer

`ruwel_app::log_viewer` shows these records as they come.

![The Log viewer page of the showcase, with an error of three lines selected](img/log-viewer.png)

```rust
use ruwel_app::log_viewer::{LogViewer, log_viewer, log_viewer_popup};

// In the app's state:
viewer: LogViewer::new(logs.clone()),
// In `AppSpec::setup`, which gets a waker:
s.viewer.set_waker(move || waker());
// In `AppSpec::poll`:
s.viewer.poll(tx)
// In the view, at the place of the viewer and at the root of the window:
log_viewer(s, cx, &t, &icons, scale, |s| &s.viewer, |s| &mut s.viewer)
log_viewer_popup(s, cx, &t, |s| &s.viewer, |s| &mut s.viewer)
```

- **It follows the newest record** until the user scrolls up. It follows again when the user scrolls back to the end, or
  presses End.
- **Two filters** work together: the lowest level to show, and a text that is in the message or in the target. The
  text filter ignores upper and lower case.
- **Selection** works as in Ruwel's lists: Shift for a range, Ctrl or ⌘ for one more record, and Ctrl+A or ⌘A for all.
- **Copy** (the button, Ctrl+C or ⌘C) gives the lines as they are in the log file. A record that a filter hides is not
  copied.
- **A long message** takes one row, which ends with the number of lines that it does not show. The part below the list
  shows the whole record that was selected last, and its text can be selected too.
- When the memory is full and old records go, the viewer keeps their rows a little longer, up to a sixteenth of all rows.
- The times are in UTC, as in the file.
- **The texts** are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). The level, the time and the message
  of a record stay as they are in the file, and so does the text that the user copies.
- A window can have one log viewer, because its parts have fixed keys.

Jewel has no log viewer, so there is no parity fixture for this one. It is made of Ruwel's components, which have
theirs. Its own tests are in `rune-intui/app/tests/log_viewer.rs`.

### What it costs

A new record costs about the same with 100 records in memory as with 25,806, which is what fits in 4 MB here. Most of
that time goes to building the rows in view again.

| With 25,806 records | Median | 99th percentile |
| --- | --- | --- |
| Log a record, without a viewer | 0.0004 ms | 0.0004 ms |
| Log a record, with a viewer | 0.0005 ms | 0.0017 ms |
| A frame with nothing new | 0.003 ms | 0.003 ms |
| A frame with 1 new record | 0.77 ms | 1.2 ms |
| A frame with 10 new records | 1.0 ms | 1.6 ms |
| A frame with 100 new records | 1.5 ms | 4.6 ms |
| Type a character in the filter | 3.4 ms | 5.1 ms |
| Click a row | 2.1 ms | 2.9 ms |

With 100 records in memory, a frame with 1 new record takes 1.0 ms, and one with 100 new records 1.4 ms. The 4.6 ms is
for the frames that also drop a sixteenth of the rows.

These are from `cargo run --release -p ruwel-app --example log_viewer_bench`, on Linux with 16 cores, in a window of
1000 × 700 at 2x. A frame here ends with its list of what to draw. The time of the GPU is not in it.

## What is taken out

Each message loses the user's home folder, which becomes `~`, and the user's name, which becomes `<user>`. This
happens before the message reaches a file or the memory. `Config::redactor` changes it, and `Redactor::hide` adds more
words.

It finds only those words. An app must not log passwords, tokens or the text of the user's documents. A path in a URL
with `%20` for a space is not found either.
