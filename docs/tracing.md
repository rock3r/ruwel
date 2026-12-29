# Record what an app does, for Perfetto

An app can record what it does and when: its own work on each thread, and the parts of each frame. The file opens in
[Perfetto](https://ui.perfetto.dev), the viewer that Android uses. So a developer sees which work made a frame slow.
For a quick look inside the app, there is the [profiler](profiler.md).

It works on macOS, Windows and Linux. In a browser the same calls compile and do nothing. `ruwel_app_core::trace` needs the `trace`
feature of `ruwel-app-core`, and neither Ruwel nor Rune. The parts of the frames need the `trace-frames` feature, and Rune.

![One frame with its parts, and the work of three threads below it](img/tracing.png)

This is the Tracing page of the showcase, in Perfetto. A press on a button drew one frame, and started an import on three threads.

## Mark the work

```rust
use ruwel_app_core::trace;

fn load(path: &Path) -> Project {
    trace::section!("Load project", "{}", path.display());
    // The section ends where this block ends.
}
```

| Call | What it records |
| --- | --- |
| `trace::section!("Name")` | The rest of this block, on this thread. Sections can be inside others |
| `let work = trace::section("Name")` | From here until `work` goes |
| `trace::async_section("Name")` | Work that moves between threads, such as a request. Several can run at the same time |
| `trace::counter("Queue", 3.0)` | A number over time |
| `trace::instant("Settings changed")` | One moment |

Each call can also have a text, such as the name of a file. `section!` takes it as `format!` does. The functions `section_with`,
`async_section_with` and `instant_with` take a function that makes it. The app makes the text only while something records.

**The file has these texts as they are.** So don't put passwords or the content of documents in them when users send you their
recordings.

## Record

```rust
trace::start();
// Later, for example after the user pressed a button:
if let Some(recording) = trace::stop() {
    thread::spawn(move || recording.save("My app", "my-app.pftrace"));
}
```

There is one recording at a time, for all threads. To record the start of an app, call `trace::start()` first in `main`.

`save` can take some time after a long recording, so call it off the UI thread. Then open the file at
[ui.perfetto.dev](https://ui.perfetto.dev) with "Open trace file". Perfetto reads it in the browser, without an upload.

**A recording keeps the last million events.** That is up to about 75 MB of memory, which it takes only as events come.
`trace::start_with` sets another number. When there are more events, the oldest ones go, and `Trace::lost` says how many.

## Add the frames

```rust
trace::frames(ruwel::fonts::app(spec)).run();
```

Rune says when each part of a frame starts and ends, and `frames` records it: input, view, layout, text, paint, encode and so on.
An app's own section in its view function is inside the "View" part of its frame. The detail of a "Frame" has the window and the
number of the frame. This uses Rune's public hooks and needs no patch.

- Rune keeps one such hook for each window. So `frames` takes the place of the app's own `App::on_frame_stage`.
- `frames` covers the app's main window. Another window needs
  `WindowSpec::on_frame_stage_when(trace::gate(), trace::frame_stage)`. The popups of Ruwel's components are not covered.
- The time on the graphics card is not in the recording.

![The whole recording: the import on the left, and the frames of an animation after it](img/tracing-all.png)

## What it costs

**While nothing records, a call reads one atomic number.** It allocates nothing and formats nothing. In the benchmark it can't be
told apart from an empty loop, so the calls can stay in a released app.

| Nanoseconds per call | Off | On |
| --- | --- | --- |
| An empty loop, for comparison | 0.4 | 0.4 |
| A section | 0.4 | 71 |
| A section with a text | 0.6 | 103 |
| An async section | 0.4 | 73 |
| A counter | 0.4 | 36 |
| Reading the clock, for comparison | 18 | 18 |

Measured on 29 December 2026 on Linux with 16 cores, in a release build. Each number is the median of 15 rounds with 200,000 calls.
A Mac was about the same: 74 ns for a section, and nothing measurable while off. A section reads the clock twice while it records. To repeat the measurement:

```sh
cd rune-intui && cargo run --release -p ruwel-app-core --features trace --example trace_cost
```

## How it works

```mermaid
flowchart LR
    A[Thread 1] --> B[Its own pieces]
    C[Thread 2] --> D[Its own pieces]
    E[Rune's frame hooks] --> B
    B --> F[stop]
    D --> F
    F --> G[Perfetto file]
```

- Each thread writes to a piece of memory of its own. The first one has room for 64 events, and later ones for up to 1024. The
  thread takes a lock only when it needs a new piece.
- Each recording has a number, and each section remembers the number of its recording. So a section that began before a recording
  doesn't end another one in it.
- When there are too many events, the oldest piece goes that is full, or whose thread ended. A thread that runs keeps the piece
  it writes to, so many quiet threads can take a little more than the limit.
- `stop` notes how many events each piece has. An event that a thread adds a moment later is not in the recording.
- Perfetto's format is protocol buffers. The code writes the few messages it needs by hand, so no other package is necessary.

## What was tried

- **Linux:** the tests, and the showcase in a real window on X11. Perfetto 60.0 opened that recording with no import errors.
- **macOS:** the tests, but not a recording of a real window.
- **Windows:** nothing yet.

The recording can't be sent to Perfetto while it runs. It is a file at the end.
