# System info and the About dialog

`ruwel_app_core::system` collects what a bug report needs to know about an app and its computer.
`ruwel_app::about` shows it in an About dialog, and copies it as text. Both work on macOS, Windows and Linux, not in a
browser.

![The About dialog of the showcase](img/about.png)

```rust
use ruwel_app::about::{self, About, ICON, about_dialog, system_info};

// In `main`, to know the GPU:
ruwel_app_core::system::watch_gpu(App::new(spec)).run();
// In the app's state:
about: Option<About>,
scrolls: Scrolls, // with `HasScrolls` for the state
// In the handler of a menu item or a button:
let info = system_info("Notes", "1.4").build("8f3a2c1").line("Sync server", "eu-2");
about::open(s, About::new(info).link("Website", "https://example.com"), |s| &mut s.about);
// In the view, at the root of the window. The icon is `ICON` points wide and high:
about_dialog(s, cx, &t, &icons, Some(icon), |s| &s.about, |s| &mut s.about)
```

An app without Ruwel can use `SystemInfo::collect` from `ruwel-app-core`, with the crate's `system` feature. Its
`Display` form is the text below. `system_info` calls it, and adds the versions of Ruwel and Rune.

## The text

```text
Notes 1.4
Build: 8f3a2c1
Ruwel: 0.0.1
Rune: fe9b5cfd
OS: Ubuntu 26.04
Architecture: x86_64
Desktop: ubuntu:GNOME
Session: Wayland
Displays: 2880 × 1800 at 200%
GPU: AMD Radeon 780M Graphics (RADV PHOENIX) (vulkan)
Locale: en-GB
Memory: 28.7 GiB
Sync server: eu-2
```

The order of the lines does not change. The labels are always in English, so that a developer can read each report. A
line whose value can't be read says `not known`. The build and the app's own lines are there only when the app gives
them.

| Line | macOS | Windows | Linux |
| --- | --- | --- | --- |
| OS | Measured, 27.3.1 | Measured, 10.0.26300 | Measured, Ubuntu 26.04 |
| Architecture | Measured | Measured | Measured |
| Desktop, session | No line | No line | Measured, GNOME on Wayland, and X11 |
| Displays | Not measured | Measured, but only on the screen of a background session | Measured, on virtual screens |
| GPU | Not measured | Not measured | Measured |
| Locale | Measured | Measured | Measured |
| Memory | Measured | Measured | Measured |

"Measured" means that the collector ran on that OS and gave a value. To run it, use
`cargo run -p ruwel-app-core --features system --example system_info`, which opens a small window for a moment.

- **OS.** Windows 11 also calls itself 10.0. Its build number is 22000 or more.
- **Architecture** is the one that the app was built for. An x86_64 app that runs on an ARM computer says `x86_64`.
- **Displays** are known while a window is open. Rune says which display is the primary one, except on Wayland.
- **GPU** is the one that draws the window. It is known after the first frame that the GPU draws, and only with
  `watch_gpu`. `watch_gpu` takes the place of the app's own `App::on_frame_observation_when`.
  An app with the [profiler](profiler.md) calls `profiler::frames` instead, which remembers the GPU too.
- **Rune** is the revision that `setup.sh` names, because Rune does not say its version.

Reading all this took less than 0.3 ms on Linux and Windows, in a debug build, so it can run in the handler of a click.
It starts no other program.

## What is left out

The text does not have the user's name, the home folder, the name of the computer or any serial number. A display has
no name in it, because the name can be the user's, such as "Ann's iPad".

The app's own lines lose the user's name and home folder, in the same way as the [logs](logs.md#what-is-taken-out). A
line break in them becomes a space. The app must not put secrets there. The name, the version and the build of the app
stay as they are.

## The dialog

- **Copy and Close** has the focus at first, so Enter copies. Ctrl+C or ⌘C does the same from anywhere in the dialog.
- **Selected text** is copied alone with Ctrl+C or ⌘C, and the dialog stays open.
- **Escape and Close** close the dialog and copy nothing. The focus goes back to where it was.
- **A long text** scrolls, so the buttons stay on the screen.
- **Links** open in the browser, and the dialog stays open.
- A screen reader gets the title, the text, and the names of the links and buttons. It skips the icon.
- **The title and the buttons** are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app).
- A window can have one About dialog, because its parts have fixed keys.

It follows the About dialog of IntelliJ IDEA (`AboutDialog.java`), with these differences:

| | IntelliJ IDEA | Ruwel |
| --- | --- | --- |
| What it shows | Less than it copies | All that it copies, so that the user sees what they send |
| What it copies | Also the licence, the plugins, the settings of the Java VM and the registry | What is above. The app can add lines |
| Ctrl+C or ⌘C | Copies all when a button has the focus | Copies all from anywhere, unless text is selected |
| Links | Open-source software and the copyright | The app gives them |
| Order of the buttons | As the OS has it | Close, then Copy and Close, on each OS |

Jewel has no About dialog, so there is no parity fixture for this one. Its tests are in `rune-intui/app/tests/about.rs`
and `rune-intui/app-core/tests/system.rs`.
