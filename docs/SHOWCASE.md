# The showcase

The showcase is a small app in the style of Jewel's standalone sample. It shows every Ruwel
component in the light and dark Int UI themes. The same code runs as a native window and in the
browser.

The code is a package of its own, `ruwel-showcase`, in `rune-intui/showcase/`. Its main file is
`src/showcase/mod.rs` there. The components are in the `ruwel` library
(`rune-intui/src/ruwel/`). They take every metric and colour from the theme
(`rune-intui/src/ruwel/theme/`). The harness checks the theme's tokens against Jewel's Int UI
styling. See [THEME.md](THEME.md).

| Buttons, light | Menus, dark |
| --- | --- |
| ![The Buttons page in the light theme](img/showcase-buttons-light.png) | ![The Menus page in the dark theme, with a submenu open](img/showcase-menus-dark.png) |

These two images are headless renders (`--snap`) of the `buttons` and `menus-dark` scenes. A
headless render has no traffic lights, so the title bar content starts further left than in the
window.

The showcase has 49 pages: Buttons, Checkboxes, Radio buttons, Links, Sliders, Text fields, Icons,
Icon patching, Theme icons, Icon layout, Icon paint, Icon layers, Icon shapes, Icon stroke, Icon
keys, Icon animation, Layout, Scrolling, Lists, Speed search, Popups, Combo boxes, Menus, Split
buttons, Tooltips, Context menus, Got It, Runtime list, Typography, Dialogs, Media, Image
loading, Animated section, Images, Markdown, Log viewer, About, Actions, Bug report, Background tasks,
Registry, Notifications, Keymap, Memory and CPU, Settings, Skeleton loading, Tracing, Profiler, and Updates. The Log viewer, About, Bug report, Background tasks,
Registry, Settings, Tracing, Profiler and Updates pages are only in the desktop showcase, and the Actions, Notifications, Keymap and Memory and CPU
pages are not in hot reload. A line of text is in their place.

The installation on the Updates page is not real: the showcase stays as it is. [updates.md](updates.md) says how a real one was tested.

The Registry page can restart the showcase in [safe mode](safe-mode.md). The showcase also starts in it with `--safe-mode`, and after three
starts that failed.

## Desktop (macOS)

```sh
cd rune-intui && cargo run --bin showcase                                   # open the window
cargo run --bin showcase -- --snap out.png --scene radios-dark --scale 2    # render one scene headless
cargo run --bin showcase -- --script ../docs/scripts/tour.json --video tour.mp4 --scale 2 --pointer
```

The scenes for `--snap` are the `SCENES` list in `showcase/mod.rs`. Most pages have a light scene and
a `-dark` scene.

On macOS the window is a Jewel-style decorated window:

- a transparent title bar, with the content under it;
- the traffic lights inside a 40 dp bar;
- the project-colour gradient, a dropdown and a centred title;
- a theme button that cycles Light (dark header), Light (light header) and Dark.

Only the bar's empty space drags the window.

## Hot reload

`./hot.sh` runs the showcase with Rune's stateful hot reload. Save an edit to a function body under
`rune-intui/src/ruwel/`, and the open window shows it in about 1.5 seconds, with its state kept.
The `hot` feature that this needs is off in every other build. [HOT_RELOAD.md](HOT_RELOAD.md) says
which edits patch in place and which need a restart.

## Layout inspector

In debug builds, `Ctrl+Alt+Click` (`Control+Option+Click` on macOS) or `F12` opens the layout
inspector. It is an Int UI tool window that shows the live component tree, layout bounds, state
rules, `memo_pure` counters and layout-linter findings. A release build has the inspector only when
it is built with `--features inspector`, or when the app calls `inspector::enable_in_release()`. In
a release build without one of these, `--inspector` and `RUWEL_INSPECTOR=1` do nothing. See
[LAYOUT_INSPECTOR.md](LAYOUT_INSPECTOR.md).

## Web (Chrome, WebGPU)

```sh
./web.sh                                  # writes out/web
python3 -m http.server 8000 -d out/web    # then open http://localhost:8000 in Chrome or Edge
```

`web.sh` needs a rustup toolchain with the `wasm32-unknown-unknown` target, and
`wasm-bindgen-cli` 0.2.129. On macOS with Homebrew's Rust, `brew install rustup` adds a keg-only
rustup that does not replace your `cargo`. `web.sh` uses it when it is there.

The browser has no traffic lights, so the title bar content starts at the left edge. Icons that
Ruwel has built in (`rune-intui/icons.txt`) also work on the web. See
[icons.md](icons.md).
