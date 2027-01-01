# Ruwel

Ruwel is Jewel's Int UI on [Rune](https://github.com/anomalyco/rune), a Rust GPU UI framework. It
is a component library that looks and behaves like Jewel, and a parity harness that checks every
component against real Jewel.

Jewel is the oracle. Ruwel must match Int UI as Jewel renders it: colours, metrics, states and
behaviour. A difference from Jewel is allowed only when it is recorded, with a reason and an owner
issue.

| Buttons, light | Menus, dark |
| --- | --- |
| ![The showcase's Buttons page in the light theme](docs/img/showcase-buttons-light.png) | ![The showcase's Menus page in the dark theme, with a submenu open](docs/img/showcase-menus-dark.png) |

## Status

**Ruwel is not released yet.** Every part of its API can change, and it runs on a fork of Rune with patches of its own
([RUNE_PATCHES.md](docs/RUNE_PATCHES.md)). Use it from a fixed commit.

Ruwel has buttons, selection controls, links, sliders, text fields, icons, layout containers,
scrolling, lists and trees, speed search, popups, combo boxes, menus, split buttons, tooltips,
context menus, dialogs and the Got It tooltip. The showcase has a page for each.

The roadmap is [issue #1](https://github.com/rock3r/ruwel/issues/1). Each epic is a sub-issue.

The harness runs on macOS only, because the pixel goldens are real Jewel windows on screen. Ruwel
itself also runs on Linux, on Windows and in the browser. On Linux and Windows, its tests and some checks
in real windows have run, but nothing compares its pixels with Jewel's there.

## Requirements

- macOS with a display. The terminal that runs the harness needs the Screen Recording permission.
- rustup. `rust-toolchain.toml` pins the Rust version, and rustup downloads it on the first build.
- A JDK of any version, to start Gradle. Gradle provisions JDK 25, which Jewel 0.45 needs.
- git. `setup.sh` fetches and builds Jewel 0.45 from source, because 0.45 is not published yet
  (`docs/PROVENANCE.md`, section "Which Jewel").
- ImageMagick (`magick`) and Python 3.

## Run it

```sh
./setup.sh                                       # once per checkout: fetch Rune and apply the patches
(cd rune-intui && cargo run --bin showcase)      # open the showcase
./run_parity.sh                                  # compare Ruwel with Jewel; exits 1 on any failed check
```

Before every push, run the quality gate:

```sh
(cd rune-intui && cargo clippy --all-targets -- -D warnings && cargo test)
./run_parity.sh
```

`./run_parity.sh` takes no OS focus. `./run_parity.sh --focus-tests` does, so ask before you run
it on a desktop that someone uses.

The first `./run_parity.sh` takes long, because it captures every reference picture from Jewel. That
capture took 83 minutes on a Mac with 10 cores. Later runs take the pictures from a cache
(`docs/GOLDEN_CACHE.md`).

## Use it in an app

An app needs no `setup.sh`. Add both packages to its `Cargo.toml`:

```toml
[dependencies]
ruwel = { git = "https://github.com/rock3r/ruwel.git", rev = "<a commit of main>" }
rune = { git = "https://github.com/rock3r/rune.git", rev = "<the commit that rune-intui/Cargo.toml names there>" }
```

- `rune` must name the same commit of the fork as Ruwel does. With another one, the app has two copies of Rune, and their
  types don't match.
- Copy `rust-toolchain.toml` to the app. Rune needs Rust 1.99 or later. An older Cargo only says
  "no matching package named `rune` found".

Measured on Linux with a small app outside this repository: it builds, reads the icons and lays out a frame.

## Guides

Using the components:

| Guide | Covers |
| --- | --- |
| [SHOWCASE.md](docs/SHOWCASE.md) | The showcase app, headless renders, hot reload and the web build |
| [controls.md](docs/controls.md) | Buttons and selection controls |
| [layout.md](docs/layout.md) | Layout containers, tabs and status components |
| [lists.md](docs/lists.md) | Lists, trees and tables |
| [popups.md](docs/popups.md) | Popups |
| [dialogs.md](docs/dialogs.md) | Dialogs |
| [menus.md](docs/menus.md), [context-menus.md](docs/context-menus.md) | Menus and context menus |
| [combo_boxes.md](docs/combo_boxes.md) | Combo boxes |
| [dropdown-links.md](docs/dropdown-links.md) | Dropdown links |
| [menu-bar.md](docs/menu-bar.md) | The app's menu bar |
| [split-buttons.md](docs/split-buttons.md) | Split buttons |
| [actions.md](docs/actions.md) | An app's actions: shortcuts, the user's keymap, menus, toolbar buttons, the command palette, and the page where the user changes the shortcuts |
| [logs.md](docs/logs.md) | How an app keeps its logs, in files and in memory, and shows them |
| [about.md](docs/about.md) | What a bug report needs to know about the computer, and the About dialog |
| [bug-report.md](docs/bug-report.md) | A dialog that writes a bug report with the user, shows it, and saves it in a zip or sends it |
| [crash-reports.md](docs/crash-reports.md) | A panic leaves a report, and the next start of the app offers to report it |
| [internal-errors.md](docs/internal-errors.md) | An app that goes on after an error in a button or a page, and offers to report it |
| [freeze-reports.md](docs/freeze-reports.md) | A window that hangs leaves a report too, with what it was doing |
| [background-tasks.md](docs/background-tasks.md) | Long work off the UI thread, with its progress in the status bar, a way to cancel it, and one outcome |
| [updates.md](docs/updates.md) | How an app says that a new version exists and installs it, and how its developer signs the list of versions |
| [packaging.md](docs/packaging.md) | How to make the packages of an app for macOS, Windows and Linux, and how to sign them |
| [uploads.md](docs/uploads.md) | How an app sends a file to its own server, and what the server must do |
| [usage.md](docs/usage.md) | How much memory and CPU the app uses, in its status bar |
| [profiler.md](docs/profiler.md) | A panel with the times of the frames and the slowest parts of the view |
| [tracing.md](docs/tracing.md) | Record what an app does and the parts of each frame, for Perfetto |
| [feature-flags.md](docs/feature-flags.md) | Settings that the command line, the environment, the user or a file can change, and a page to change them |
| [safe-mode.md](docs/safe-mode.md) | After failed starts, an app starts without the settings that the user changed |
| [settings.md](docs/settings.md) | The settings dialog of an app: typed settings, a tree of pages, and a search that finds single options |
| [notifications.md](docs/notifications.md) | What an app tells its user: balloons in the corner of the window, and a panel with the history |
| [report-data.md](docs/report-data.md) | How an app collects the data of a bug report, shows it, and saves it in a zip |
| [got-it-tooltip.md](docs/got-it-tooltip.md) | The Got It tooltip |
| [markdown.md](docs/markdown.md) | Markdown text, headings, lists, quotes, code blocks, rules, HTML, strikethrough and autolinks |
| [code-highlighting.md](docs/code-highlighting.md) | Colours for source code, and how to add a language |
| [testing-apps.md](docs/testing-apps.md) | How to test an app without a window: input, what the window shows, layout problems and snapshots |
| [automation.md](docs/automation.md) | How an agent looks at a running app and uses it, and the threat model for that |
| [icons.md](docs/icons.md) | Icons |
| [image-loading.md](docs/image-loading.md) | The image loader: requests, components, interceptors, event listeners, slots, `async_image`, the dispatcher, cancellation and window wakes, and how its pipeline follows Coil |
| [skeleton-loading.md](docs/skeleton-loading.md) | Skeletons: grey shapes while content loads, the fade to the content, and a specification for other toolkits |
| [animated-images.md](docs/animated-images.md) | Animated GIF, WebP, APNG and AVIF on desktop and web (`wasm32`) |
| [media.md](docs/media.md) | Video and audio playback and GPU video surfaces on desktop and web (`wasm32`), thumbnails on desktop |
| [MARKDOWN_STREAM_BENCH.md](docs/MARKDOWN_STREAM_BENCH.md) | What a frame costs while a Markdown document streams in, and how to measure it |
| [memo.md](docs/memo.md) | Memoized subtrees and Rune's performance warnings |
| [LAYOUT_INSPECTOR.md](docs/LAYOUT_INSPECTOR.md) | The live layout inspector: shortcuts, panels and the detached window |
| [AGENT_PLUGIN.md](docs/AGENT_PLUGIN.md) | The Ruwel skill for coding agents: install and update it in Claude Code, Codex, Antigravity and other agents |

How it works:

| Guide | Covers |
| --- | --- |
| [THEME.md](docs/THEME.md) | Themes and tokens, and how they are compared with Jewel |
| [STATE.md](docs/STATE.md) | Component state, the priority rules and window activation |
| [ICONS_ARCHITECTURE.md](docs/ICONS_ARCHITECTURE.md) | How icons are resolved, laid out, painted and cached |
| [RUNE_PATCHES.md](docs/RUNE_PATCHES.md) | The patches Ruwel applies to Rune, and why |
| [HOT_RELOAD.md](docs/HOT_RELOAD.md) | Hot reload for the showcase |

The parity harness:

| Guide | Covers |
| --- | --- |
| [PARITY_HARNESS.md](docs/PARITY_HARNESS.md) | The three checks, run options, how pixels are judged, and allowed differences |
| [GOLDEN_CACHE.md](docs/GOLDEN_CACHE.md) | The cache of on-screen goldens |
| [ADDING_A_COMPONENT.md](docs/ADDING_A_COMPONENT.md) | How to add a component and its fixture |
| [ON_SCREEN_CAPTURE.md](docs/ON_SCREEN_CAPTURE.md) | How the on-screen oracle captures pixels |
| [PROVENANCE.md](docs/PROVENANCE.md) | The provenance of parity runs |
| [FILE_ORIGINS.md](docs/FILE_ORIGINS.md) | Where the pictures, videos and test files come from |
| [LAYOUT_LINT.md](docs/LAYOUT_LINT.md) | The layout linter and its rules |
| [CI.md](docs/CI.md) | The nightly run |

Also: [REPOSITORY_LAYOUT.md](docs/REPOSITORY_LAYOUT.md) says where everything is.
[JEWEL_FINDINGS.md](docs/JEWEL_FINDINGS.md) lists bugs found in Jewel itself. [PLAN.md](PLAN.md) is
the original plan. [CONTRIBUTING.md](CONTRIBUTING.md) says how to propose a change, [SECURITY.md](SECURITY.md) how to report a
security problem, and [AGENTS.md](AGENTS.md) how agents work on this repository.

## License

Ruwel is licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE). [NOTICE](NOTICE) lists the work of others in it,
with their licenses. Ruwel is an independent project: JetBrains does not make or support it.
