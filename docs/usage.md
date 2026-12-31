# Memory and CPU in the status bar

A small text in the status bar can say how much memory and CPU the app uses, such as "312 MB · 4%". A user sees at once when the
app uses too much, and can say so in a bug report. A tooltip explains the numbers.

It works on macOS, Windows and Linux. A browser doesn't say what a page uses, so there the app shows nothing.
`ruwel_app_core::usage` reads the numbers. It needs the `usage` feature of `ruwel-app-core`, and neither Ruwel nor Rune.
`ruwel_app::usage` draws them with Ruwel.

![The text at the end of a status bar, with its tooltip below](img/usage.png)

![The same in the dark theme](img/usage-dark.png)

## Use it

```rust
use ruwel_app::usage::{UsageIndicator, usage_indicator, usage_tooltip};
use ruwel_app_core::usage;

// In the state of the app:
usage: UsageIndicator,
// When the app makes its state:
usage: UsageIndicator::new(usage::read),
// In the poll of the app. It says whether to draw again:
s.usage.poll(&t.tooltip, s.ix.presses, tx)
// At the end of the status bar:
.children(usage_indicator(&t, &s.usage, |s| &mut s.usage))
// At the root of the window, after everything else:
.children(usage_tooltip(s, cx, &t, &s.usage))
```

`UsageIndicator::new` takes any function that gives a `Usage`. So an app with child processes can add theirs.

The text and the tooltip are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). The units, such as MB, are
texts too.

An app without Ruwel can call `usage::read()` itself. `Meter` turns two readings into a load:

```rust
let now = usage::read()?;
let busy: Option<f64> = meter.busy_cores(seconds, now.cpu); // such as 0.6 cores
```

## What the numbers mean

**The memory is what only this app has.** Memory that it shares with other apps, such as system libraries, doesn't count. One MB is
1024 × 1024 bytes. Each system counts in its own way, so compare the numbers of one system only:

| System | The memory is | It comes from |
| --- | --- | --- |
| macOS | The footprint. Activity Monitor shows it as "Memory" | `proc_pid_rusage` |
| Windows | The private bytes, also those that Windows moved to the disk | `GetProcessMemoryInfo` |
| Linux | `RssAnon` and `VmSwap`: the app's own pages, in memory and in the swap | `/proc/self/status` |

On Linux, tools such as `top` show a larger number as `RES`. It also has the pages of files, such as the program itself and the
system libraries. In the showcase these were 106 MB: the text said 118 MB, and `RES` was 228 MB.

**The CPU is a share of the whole computer**, on each system. So 100% means that all cores are busy. The tooltip also says how
many cores are, such as "0.6 of 16 cores". One busy core of 16 is only 6%. Activity Monitor and `top` count one core as 100%, so
they show more.

The CPU needs two readings. For the first two seconds the text has only the memory. It is the same after the window comes back,
because the time in the background says nothing about now.

## What it costs

**It reads every two seconds, and only while the user can see the text.** It stops when the window is hidden or minimised, when
other windows cover it and the system says so, and when the app takes the text away. Then it asks for no wake at all. It has no
thread of its own, and it starts no other program. The window draws again only when a number in the text or in the tooltip
changes.

Measured with the release showcase in a window, for 40 seconds with no user input, on 28 December 2026:

| Computer | Page | CPU time | Wakes |
| --- | --- | --- | --- |
| Mac, 10 cores | Without the indicator | 1.6 ms | 14 |
| Mac, 10 cores | With the indicator | 29.8 ms | 61 |
| Linux, GNOME 50.1 on Wayland, 16 cores | Without the indicator | 0.0 and 0.4 ms | 0 |
| Linux, GNOME 50.1 on Wayland, 16 cores | With the indicator | 18.4 and 19.1 ms | 20 |

The Linux rows have two runs each. The wakes are those of the whole process on the Mac, and those of the main thread on Linux.

So the indicator takes 0.5 to 0.7 ms each second, which is less than a thousandth of one core. One reading takes less than 0.01 ms
on macOS and Windows, and 0.04 to 0.07 ms on Linux. The rest is the wake and the drawing.

## Accessibility

A screen reader reads the lines of the tooltip when the user moves to the text. It doesn't announce each change, because that
would interrupt the user every two seconds. The text takes no focus, and a click on it does nothing.

## What was tried

- **macOS:** the tests, and the showcase in a window.
- **Windows:** `examples/usage.rs` on a PC with 20 cores. The indicator was not tried in a window there.
- **Linux:** the same example, and the showcase in a window on GNOME with Wayland, on a computer with 16 cores. A hidden or covered
  window, the dark theme and X11 were not tried there.
- **A screen reader:** not tried.

The Memory and CPU page of the showcase has buttons that take 100 MB, and that keep one core busy for five seconds.
