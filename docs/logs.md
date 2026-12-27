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
longer than 16 KB is cut.

## What is taken out

Each message loses the user's home folder, which becomes `~`, and the user's name, which becomes `<user>`. This
happens before the message reaches a file or the memory. `Config::redactor` changes it, and `Redactor::hide` adds more
words.

It finds only those words. An app must not log passwords, tokens or the text of the user's documents. A path in a URL
with `%20` for a space is not found either.
