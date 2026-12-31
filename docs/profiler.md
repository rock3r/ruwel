# See which frames are slow, and why

An app can show how long its frames take, which part of each frame takes the time, and the slowest parts of its view. A developer
records a few seconds and looks at the result in the same window, without another program.

![A recording of 151 frames, 12 of them too slow, with the time of each part and the slowest views](img/profiler.png)

This is the Profiler page of the showcase. The recording comes from a real window on Linux, in a debug build. The dots of the page
have a part that waits 25 ms on purpose, in one of 12 frames. The panel names that part and its line in the code.

It works on macOS, Windows and Linux, and not in a browser. For work on other threads, or to look at a recording on another
computer, use [tracing](tracing.md).

## Add it

The panel is `ruwel_app::profiler`. The app keeps a `Profiler`, and Rune must tell it about the frames:

```rust
use ruwel_app::profiler::{Profiler, profiler};

struct App { profiler: Profiler /* … */ }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    // …
    profiler(s, &t, &s.profiler, |s: &mut App| &mut s.profiler)
}

fn main() {
    ruwel_app_core::profiler::frames(ruwel::fonts::app(spec)).run();
}
```

`frames` takes the place of the app's own `App::on_frame_observation_when`, because Rune keeps only one for each window.
`system::watch_gpu` uses the same one. So call `frames` instead of `watch_gpu`: it remembers the GPU for the About dialog too.

While nothing records, Rune does not call the profiler.

## Record

1. Press Start Recording. The recording goes on while the panel is not on screen.
2. Do what is slow in the app.
3. Press Stop Recording.

`Profiler::start` and `Profiler::stop` do the same from code, for example for a shortcut.

Press a bar of the timeline, or Slowest Frame, to see one frame. With the focus on the timeline, the Left and Right arrows go from
frame to frame, and Home and End to the first and the last one. All Frames goes back.

A recording keeps the last 36,000 frames and the last 200,000 builds of views. The app must have only one window that draws while it
records: the profiler sees the window that `frames` is on, and leaves out a frame if another window draws in the middle of it.

## What each number means

**Work** is the time that a frame takes on the UI thread, without the wait for the display. The bars of the timeline show the work.
The line is how long the display shows one frame, such as 16.7 ms at 60 Hz. A frame whose work is longer (red) comes late, and
motion is not smooth. A recording of more than 200 frames has several frames in each bar, and the bar shows the slowest of them.

The text above the timeline:

| Number | Meaning |
| --- | --- |
| 151 frames in 4.7 s | Rune draws only when something changes, so few frames are not a problem |
| Half took 11.1 ms or less | The usual frame |
| 95% 38.8 ms or less | One frame in 20 takes at least this long |
| The slowest 40.0 ms | The longest work of one frame |
| 12 took longer than the display shows a frame | The red ones |
| 95% of the user's input was in a frame after … | From the input until the frame that shows it was ready. Only when the user did something |
| … more frames had nothing new to draw | Rune built the view, and it was the same as before. Many of these mean that something wakes the app for nothing |

The parts of a frame, on the left. Each moment is in one part only, so all parts together are the whole frame:

| Part | What the app does | What makes it long |
| --- | --- | --- |
| View | The app's view function, and what Rune does to find the changes | Work in the view. The list on the right says where |
| Layout | Sizes and places | Many elements, such as a long list that is not virtual |
| Text | The shapes of the characters. Rune keeps them, so it is 0 while no text changes | Much new text |
| Paint | The list of what to draw | Many elements on screen |
| For the GPU | What the GPU needs, prepared on the CPU | Large new images, many changes |
| Other work | Input, motion, the app's poll, accessibility | A slow poll or handler |
| Waiting | The wait for the display. It is not in the work | A GPU that is still busy, or a frame that was ready early |

The time that the GPU itself needs is not in the panel.

**A debug build is much slower than a release build.** Compare numbers of the same kind of build, and decide with a release build.

The texts of the panel are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). `Session::summary` gives the
text above the timeline, and takes the same texts: `session.summary(&theme.texts.app)`.

![The panel in Italian. The numbers have a comma for the decimals](img/profiler-texts.png)

![The panel in Italian in the dark theme](img/profiler-texts-dark.png)

## The slowest views

Rune says how long the whole view function takes, but not which part of it. Ruwel measures these parts:

- each subtree of [`memo_pure`](memo.md), when it is built. A subtree that is used again takes no time, and is not in the list;
- each part that the app names:

```rust
let table = ruwel::view_times::timed("Table of files", || files_table(s, cx, &t));
```

The list has one entry for each line of code, so the rows of a list are together. It shows the name of the slowest one, the time of
all of them, and how many were built. The time of a part does not include the measured parts inside it. Time in the view that is in
no measured part is not in the list, but it is in View on the left.

If one entry has most of the time of View, look there first. If it has many builds, check whether its `memo_pure` gets something
that changes in each frame.

## How it is checked

- `rune-intui/app-core/tests/profiler.rs` draws a real app into a picture, and checks that the parts of a frame are the whole frame.
- `rune-intui/app/tests/profiler.rs` drives the panel, with recordings that the test makes up.
- `python3 tools/drive_smoke.py` records the showcase in a real window. The nightly run does this on macOS.
