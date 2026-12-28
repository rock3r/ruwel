# The data of a bug report

`ruwel_app_core::report` collects what a bug report needs: the logs, the system info and the app's own data. The app can
show the exact bytes to the user, and then save them in a zip on this computer. Nothing is sent.

An app with Ruwel can use the dialog in [bug-report.md](bug-report.md), which does all of this.

It needs the crate's `report` feature, and neither Ruwel nor Rune. It works on macOS, Windows and Linux, not in a
browser. With the `logs` and `system` features it also has the sources for the [logs](logs.md) and the
[system info](about.md).

```rust
use ruwel_app_core::{report::{Collector, Content, Source}, system::SystemInfo};

// On the UI thread, while a window is open, because this reads the displays:
let info = SystemInfo::collect("Notes", "1.4");
let collector = Collector::new()
    .source(Source::new("description.txt", move || Ok(description)))
    .source(Source::system(&info))
    .source(Source::logs(&logs));

// On another thread, because this reads files:
let report = collector.collect();

// The preview. The first file is `report.txt`, the list of the others.
for file in report.entries() { show(file.name(), file.text(), file.bytes()); }

// When the user agrees. This writes a file, so it is better on another thread too:
report.save("notes-report.zip")?;
```

A `Report` never changes. `save` writes the bytes that `entries` shows, so collect once, and show and save that same
value. To collect again gives newer logs, which the user has not seen.

To make a report from the command line, use
`cargo run -p ruwel-app-core --features report,logs,system --example report -- report.zip`.

## Add a source

A source has a name and a function. The name becomes the name of the file in the zip. The function gives text, bytes or
a file:

```rust
Source::new("settings.toml", move || Ok(settings.to_text()))
Source::new("window.png", move || Ok(png_bytes))
Source::new("sync.log", move || Ok(Content::file(sync_log)?)).keep_end().max_bytes(1_000_000)
```

- **The function runs in `collect`**, on the thread that calls `collect`. What only the UI thread can read must be read
  before that, and moved into the function.
- **Use `Content::file` for a file.** It reads only the part that fits, so a huge file does not fill the memory.
- **A source that fails, panics or gives nothing** does not stop the report. `report.txt` says what happened. An app
  that is built with `panic = "abort"` still stops at a panic.
- **`Source::name`** gives the name back, so that the app can say what goes in before it collects.
- **There is no time limit.** `collect` waits for each function, so a function that uses the network or a lock needs its
  own limit.

## `report.txt`

This is the list from a run on Linux:

```text
The files in this report:
description.txt: 34 bytes.
system.txt: 152 bytes.
settings.toml: 34 bytes.
icon.bin: 4 bytes. Not redacted, because it is not text. It can have private data in it.
sync state: no data. It failed: No such file or directory (os error 2)
recent.log: 2371666 bytes.
app.log: 689028 bytes.
app.1.log: 1999950 bytes.
app.2.log: 1999950 bytes.
app.3.log: 1999962 bytes.
```

`recent.log` has the records in memory. The other logs are the files, the newest first. The same record can be in both.
The files of a second copy of the app are not in the report.

## What is cut

A source has at most 10 MB in the report, and all sources together 25 MB, before they are compressed.
`Source::max_bytes` and `Collector::max_bytes` change this. `report.txt` itself does not count.

- **The first sources get their place first.** Put the most important ones first. When the report is full, the functions
  of the other sources don't run.
- **The logs keep their newest end**, from the start of a line. `keep_end` does this for another source. Without it, a
  source keeps its start.
- **Text is never cut inside a character.** Other files are cut too, so a cut image may not open.
- **`report.txt` says so**, for example `1999990 bytes. Cut: this is the end of 9000000 bytes.` The first number is after
  the redaction. For a file that is too long, the second one is before it.

## What is taken out

Text loses the user's home folder and the user's name, in the same way as the [logs](logs.md#what-is-taken-out). The
names of the files and the reasons of errors lose them too. `Collector::redactor` changes what is taken out.

- **It finds only those words.** It does not find passwords, tokens, the name of the computer or the user's full name.
  An app must not put secrets in a report, and should show the preview.
- **Bytes that are not text stay as they are**, such as images. So does text that is not UTF-8. `report.txt` says this
  for each of these files.
- **`Source::not_redacted`** keeps the text of one source as it is, and `report.txt` says so. The name of its file is
  still redacted.

## The zip

- **No half file.** `save` writes a file with another name in the same folder, such as `.unfinished-4711-0.tmp`. It gets its
  final name when all bytes are on the disk. After an error the other file is removed. After a crash it can stay, and
  the user can delete it.
- **No lost file.** `save` fails with `ErrorKind::AlreadyExists` when there is a file. `save_over` replaces it, for a
  user who said yes to that in the file dialog. A disk without hard links, such as a USB stick with exFAT, has one small
  gap: `save` can replace a file that another program makes at the same moment.
- **Safe names.** All files are at the top of the zip. A character that an OS refuses becomes `_`, and so does a slash.
  A name that Windows keeps for itself, such as `con`, gets a `_` in front. The second `a.png` becomes `a-2.png`, also
  when it is `A.PNG`.
- **The same report gives the same bytes**, with the same build of the app. So the files in the zip have no real time:
  each says 1 January 1980.

## What it costs

The feature adds the `zip` crate, with only what compresses. Ruwel itself uses this crate already. For an app with only
the `logs` feature, it adds 12 crates and 0.26 MB to a stripped release build on Linux. Without the feature, the app gets
none of them.

The example above took 1.0 s to collect 9 MB of logs, and 0.8 s to compress and save them. This was on Linux, in a debug
build. The zip has 0.38 MB, because the lines of these logs are almost the same.

## What was checked

The tests are in `rune-intui/app-core/tests/report.rs`, and in `report.rs` and `redact.rs` in `rune-intui/app-core/src/`.
They passed on Linux, Windows and macOS. `unzip -t` and Python's `zipfile` also read a zip from Linux without an error.

On Linux, `save` was also stopped by hand at the moment when it writes the bytes to the disk. With a "disk full" error,
the folder was empty afterwards. When the process was killed, only the `.tmp` file was there. A disk without hard links
was not tried: a unit test runs the code for it on a normal disk.
