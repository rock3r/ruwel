# Ruwel

Ruwel is a spike that ports Jewel's Int UI buttons to [Rune](https://github.com/anomalyco/rune),
a Rust GPU UI framework. It also contains the parity harness that checks the port against real
Jewel. It is not a port of Jewel. It exists to show that the approach and the tests work.

Jewel is always the oracle. The harness compares Rune with Jewel in three ways:

| Check | Jewel side | Rune side |
| --- | --- | --- |
| Tree: role, name, disabled, bounds (±0.5 pt) | Compose semantics | Rune's AccessKit tree (`--tree`) |
| Behaviour: clicks and focus after every step of a shared scenario | Compose test input | Rune `Runtime` (pointer, Tab, keys) |
| Pixels: per control, chrome strict, text budgeted, text colour strict | A real Jewel window on screen, captured twice | Rune headless `--snap`, driven by the same scenario |

The harness and `cargo test` also run a Rune-only layout linter (`rune-intui/src/ruwel/layout_lint.rs`)
on every fixture frame and showcase page, catching text overflow, clipping, parent escape, offscreen
nodes and overlapping text without an oracle. See [docs/LAYOUT_LINT.md](docs/LAYOUT_LINT.md).

## Showcase

`rune-intui/src/ruwel/showcase.rs` is a small app in the style of Jewel's standalone sample. It shows
buttons, checkboxes, radio buttons, links and text fields in the light and dark Int UI themes. The
components live in the `ruwel` library (`rune-intui/src/ruwel/`) and take every metric and colour
from the theme (`rune-intui/src/ruwel/theme/`), whose tokens are checked against Jewel's Int UI
styling. See [docs/THEME.md](docs/THEME.md). The same code runs as a native window and in the browser.

### Desktop (macOS)

| Light | Dark |
| --- | --- |
| ![Ruwel showcase on macOS, light theme](docs/img/desktop-light.png) | ![Ruwel showcase on macOS, dark theme](docs/img/desktop-dark.png) |

![Ruwel showcase tour on the desktop](docs/img/desktop-tour.gif)

The screenshots are captures of the native window. The tour ([MP4](docs/media/desktop-tour.mp4)) is
rendered by Rune's headless renderer, which is the renderer the window uses, from the scripted
session in `docs/scripts/tour.json`. The traffic lights are drawn on top, where the app places them.
A live screen recording would show the macOS "window sharing" badge in their place.

On macOS the window is a Jewel-style decorated window: a transparent title bar with the content
under it, the traffic lights inside a 40 dp bar, the project-colour gradient, a dropdown, a centred
title and a theme button that cycles Light (dark header), Light (light header) and Dark. Only the
bar's empty space drags the window.

```sh
cd rune-intui && cargo run --bin showcase                                   # open the window
cargo run --bin showcase -- --snap out.png --scene radios-dark --scale 2    # render one section headless
cargo run --bin showcase -- --script ../docs/scripts/tour.json --video tour.mp4 --scale 2 --pointer
```

### Hot reload

`./hot.sh` runs the showcase with Rune's stateful hot reload. Save an edit to a function body under
`rune-intui/src/ruwel/` and the open window shows it in about 1.5 seconds, with its state kept. The
`hot` feature that this needs is off in every other build. See [docs/HOT_RELOAD.md](docs/HOT_RELOAD.md)
for which edits patch in place and which need a restart.

### Web (Chrome, WebGPU)

| Light | Dark |
| --- | --- |
| ![Ruwel showcase in Chrome, light theme](docs/img/web-light.png) | ![Ruwel showcase in Chrome, dark theme](docs/img/web-dark.png) |

![Ruwel showcase tour in the browser](docs/img/web-tour.gif)

These are frames of Chrome's WebGPU canvas, recorded while clicking through the page
([MP4](docs/media/web-tour.mp4)). The browser has no traffic lights, so the title bar content starts
at the left edge.

```sh
./web.sh                                  # writes out/web (about 3.2 MB of wasm, gzipped)
python3 -m http.server 8000 -d out/web    # then open http://localhost:8000 in Chrome or Edge
```

`web.sh` needs a rustup toolchain with the `wasm32-unknown-unknown` target, and
`wasm-bindgen-cli` 0.2.129. On macOS with Homebrew's Rust, `brew install rustup` adds a keg-only
rustup that does not replace your `cargo`; `web.sh` uses it when it is there.

### IntelliJ Platform icons

`rune-intui/src/ruwel/icons.rs` reads icons from the official IntelliJ Platform icons JAR
(`com.jetbrains.intellij.platform:icons`, the version Jewel 0.42 uses), which `setup.sh` fetches.
It follows Jewel's newer icon path: a key is a new-UI path such as `expui/general/settings.svg`,
and dark themes use the `_dark` sibling. A missing `_dark` file is an error, as in Jewel.

- `build.rs` embeds the icons listed in `rune-intui/icons.txt` at build time, so they also work on the web.
- Natively, `icons::Jar` reads any other icon from the JAR on demand.
- Not implemented yet: size variants (`@20x20`), stroke variants and colour patching.

## Requirements

- macOS with a display. The pixel goldens come from real on-screen windows. The terminal that runs
  the harness needs the Screen Recording permission.
- rustup. `rust-toolchain.toml` pins the Rust version; rustup downloads it on the first build.
- A JDK of any version to start Gradle. Gradle provisions JDK 25, which Jewel 0.42 needs.
- ImageMagick (`magick`) and Python 3.

## Run it

```sh
./setup.sh          # clone Rune at 781e2b6 into vendor/ and apply the Rune patches (docs/RUNE_PATCHES.md)
./run_parity.sh     # render both sides, compare, exit 1 on any failed check
```

`./run_parity.sh --headless` compares Rune with the headless oracle only, without the on-screen
capture. It is not the gate: `tools/bump_rune.py` uses it to compare runs before and after a Rune
update. It leaves headless frames in `out/jewel_screen`, which a later `--skip-jewel` run refuses to
reuse as goldens. `./run_parity.sh --skip-jewel` reuses the Jewel outputs from the last full run. It prints which run
made them and stops if the oracle sources or scenarios changed since then (see
[docs/PROVENANCE.md](docs/PROVENANCE.md)). While the goldens are
captured, small always-on-top windows open for a few seconds. They do not take the focus: the app
you work in stays in front, and the run fails if it changed that. Input is synthetic, so the harness
does not move your mouse. `./run_parity.sh --focus-tests` also runs the checks that change the real
OS focus; it asks before it starts (see "The OS focus" in
[docs/ADDING_A_COMPONENT.md](docs/ADDING_A_COMPONENT.md)). The capture keeps the exact pixel values that Jewel drew, with no colour
conversion (see [docs/ON_SCREEN_CAPTURE.md](docs/ON_SCREEN_CAPTURE.md)).

### The golden cache

A full on-screen capture takes most of a run's 15 to 30 minutes. `./run_parity.sh` therefore keeps
the on-screen goldens in a cache, one entry per fixture, and captures only the fixtures whose
goldens can have changed (issue #190). A PR that changes only Ruwel (`rune-intui/`) normally
captures nothing on screen, and no window opens.

Each fixture has a cache key. The key is a hash of everything that decides the fixture's
on-screen goldens:

| Part of the key | Read from |
| --- | --- |
| The Jewel, Compose, Skiko and Kotlin versions, the JDK and the font files | The headless oracle's record, `out/jewel/provenance.json` |
| The shared capture code: the oracle source files that the on-screen oracle runs; the classpath of the `onScreenOracle` task (each library and its version); the task's JVM arguments, system properties and JDK; the Kotlin and Compose compiler settings; and `capture_goldens.sh` | `./gradlew captureInputs` (see below) and `capture_goldens.sh` |
| The fixture's own oracle source, the oracle sources of other fixtures it uses, and `scenarios/<fixture>/*.json` | The files |
| The headless semantics tree and steps of the fixture, which the on-screen oracle takes positions and focus from | `out/jewel/<fixture>/` |
| The machine: OS name, version and architecture, display scale, the sha256 of the screen's ICC profile, the render API, and two macOS scrollbar settings: the scroller style ("Show scroll bars", as the system resolves it) and "Click in the scroll bar to" | `./gradlew machineProbe`, which reads them as the on-screen record does and opens no window. It reads the scrollbar settings through Jewel's own helper, so they are the values that Jewel's theme uses |

Ruwel's code is not in the key.

The shared capture code is what the on-screen capture really runs (issue #226). Before the cache
step, `./run_parity.sh` runs `./gradlew captureInputs`, which writes `out/capture_inputs.json`.
The task starts at the main class of `onScreenOracle` and follows the references between the
compiled oracle classes. It uses `jdeps` from the task's JDK for this. It also follows the inline
functions that the Kotlin compiler copied into a class, and class names in string constants (the
oracle starts its focus helper app by name). It maps each class it reaches to its source file.
The compiler copies a `const val` into the classes that use it, with no reference that `jdeps` can
see. So a file also uses every file whose constant names appear in its text.
A file that the capture does not reach is not in the key. So a change to a dump tool (for example
the styling dump in `styling/`), to another Gradle task, or to a build-file line that does not change
the classpath or the `onScreenOracle` task captures nothing again.

The key holds the source files, not the compiled classes. The Compose compiler writes different
classes for the same source after an incremental build than after a clean build, so a hash of the
classes would capture fixtures again for no reason. The settings that change how the source is
compiled (the Kotlin compiler plugins, compiler options and Compose compiler settings) are in the
key instead.

Some reached files are not in the shared part:

- A fixture's own source file is in that fixture's part of the key, unless shared code uses it.
- `fixtures/Registry.kt` is left out while it only lists the fixture objects
  (`val FIXTURES: List<Fixture> = listOf(...)`, each name an object in a fixture's own file). So
  adding a fixture does not capture the others again. This is safe because the list decides which
  fixtures run, not how a fixture is drawn. The cache already captures a fixture alone or together
  with others, so a fixture's goldens must not depend on the other fixtures in the run anyway. If
  `Registry.kt` holds anything more, it is shared code, with every fixture file it uses.

If `captureInputs` fails, or its file is stale (an oracle file changed after it ran), the shared
part falls back to every oracle input that is not a fixture's own file or scenario. That key is
safe but wide: every fixture is captured again. The log then has a line that starts with
`goldens: the key falls back to every shared oracle input`, with the reason.

For each fixture, the run looks up the key:

- **Hit:** the run copies the cached goldens into `out/jewel_screen/<fixture>/`.
- **Miss:** the fixture goes through the on-screen capture, twice as before, with the check that
  both captures agree. Then the run stores its goldens under the key.

If every fixture is a hit, no window opens. The cache never serves goldens made on another machine
setup: the machine facts are part of the key, and the run also compares them with the record that
is stored with each entry. If the record of a new capture shows other machine facts than the probe
(for example, the window opened on another screen), the run uses the goldens but does not store them.

The log says for each fixture where its goldens came from, with the key. `out/report.json` has the
same in `goldens`, for example `"buttons": {"source": "cache", "key": "...", "captured": "..."}`, and
`out/jewel_screen/provenance.json` holds it too.

The cache is outside the repository, in `~/Library/Caches/ruwel/goldens/<fixture>/<key>/`, or in
`$RUWEL_GOLDEN_CACHE` if set. Never commit goldens. You can delete the cache at any time; the next
run captures every fixture again. `python3 tools/golden_cache.py keys --out out --machine
out/machine.json` prints each key and what it holds.

`./run_parity.sh --fresh` ignores the cache. It captures every fixture, compares each capture with
the cache entry under the same key, and stores the new capture. Any difference fails the run, with
one `GOLDEN DRIFT` line per frame that names the fixture and the frame. A difference means that
something outside the key changed what Jewel draws. `--focus-tests` implies `--fresh`. The nightly
run on `main` uses `--fresh`, so it finds such drift within a day.

Results go to `out/`, one directory per fixture under `out/jewel`, `out/jewel_screen` and `out/rune`:
`report.json` holds every check and the provenance of both sides, and `diff_*.png` are per-state
heatmaps. Each of `out/jewel`, `out/jewel_screen` and `out/rune` has a `provenance.json`.

## How pixels are judged

The comparator judges each keyed control in each scene by the metrics below. All of them are in
`out/report.json`, and the budgets are in `rune-intui/src/bin/parity.rs`.

| Metric | Pixels | Passes when |
| --- | --- | --- |
| `chrome_ratio` | The control's box outside the label and the glyph: fill, border, focus ring | At most 2% of the pixels differ by more than 3 in a colour channel. |
| `text_mean_delta` | The label box | The mean channel difference is at most 12. Text rasterizers differ, so this budget is loose. |
| `text_ink_delta` | The ink of the label: the 10% of label pixels furthest from the label's background, but no more than the text's own pixels (those at least half as far as the furthest); a label with nothing 16 from its background has none | The median ink colour on the two sides differs by at most 4 in each channel. |
| `glyph_mean_delta` | The checkbox or radio glyph cell | The mean channel difference is at most 1. |
| `image_mean_delta` | An icon's box | The mean channel difference is at most 1. |

`text_ink_delta` exists because the text mean cannot see a wrong text colour. The label box is
mostly background, so a label drawn in gray 7 instead of gray 8 moves the text mean only from about
2.6 to 6.5, under its budget of 12. The ink check takes, on each side, the label pixels that differ
most from the background behind them. It compares the median colour of those pixels, so
anti-aliased edges do not change it. The report also shows both ink colours, as `text_ink_jewel` and
`text_ink_rune`.

The background is local to each pixel: in the pixel's column, the colour between the pixel just
above the label box and the pixel just below it. On a flat fill this is the fill colour. On a
gradient, such as the title bar's, it is the gradient at that place. Before, the check used the most
common colour of the label box. On a gradient that colour was the text itself, so the check measured
the gradient and could not see a wrong text colour. Headless, the change moved no ink value of the
buttons, checkboxes and radios fixtures (276 checks), and the title bar's ink became its text colour.

The tolerance of 4 was calibrated on this Mac (Apple M1 Max, 2x on-screen goldens). On correct
renders, every text control of every current fixture measures 0: 264 controls in 40 scenes. With
the dark disabled radio label drawn in gray 7 instead of gray 8, the label measures 23.

## Allowed differences

`parity/allowed_differences.json` lists the differences from Jewel that we know about and accept for
now. Each one has a reason and an owning issue. Generic budgets (chrome tolerance, text budget,
±0.5 pt bounds) stay in `parity.rs`; a divergence of one control in one place goes in this file.

An entry applies only to the check it names, and only when that check fails without it. The
comparator lists every entry in `report.json` (`allowed_differences`) and in its output. It fails the
run if an entry is stale (it matched no check, or the check now passes without it) or insufficient
(the check fails even with it). When a difference is fixed, remove its entry.

```json
{
  "id": "ok-ring-corners",
  "check": "pixels",
  "target": { "component": "ok", "scene": "ok_pressed", "field": "chrome_ratio" },
  "allow": { "max": 0.025 },
  "reason": "Rune does not grow the focus ring's corner radius by its offset, as Jewel does.",
  "owner": "#5"
}
```

| `check` | `target` keys | `field` | `allow` |
| --- | --- | --- | --- |
| `tree` | `component`, `field` | `role`, `name`, `disabled`, `bounds`, `presence` | `{"rune": value}`; for `bounds` also `{"tolerance_pt": n}`; for `presence`, `"present"` when only Rune's tree has the node and `"absent"` when only Jewel's has it |
| `behaviour` | `scenario`, `step` (1-based), `field` | an observed field | `{"rune": value}` |
| `pixels` | `component`, `scene`, `field` | `chrome_ratio`, `text_mean_delta`, `text_ink_delta`, `image_mean_delta`, `glyph_mean_delta` | `{"max": n}` |
| `tokens` | `component` (the theme: `light`, `dark` or `light_header`), `field` | a key of Jewel's styling dump | `{"rune": value}`, written as the dump writes it (see [docs/THEME.md](docs/THEME.md)) |

`{"rune": value}` means Rune must show exactly that value. If Rune changes, the entry stops
applying and the check fails, so someone looks at it again. `owner` is `#N` or `owner/repo#N`: an
open issue that tracks removing the difference. Do not use the issue of the PR that adds the entry,
because merging the PR closes it. When an owner closes, move its entries to an open issue: its
parent epic, or a new issue that describes the difference. `tools/check_owners.py` fails on a
closed owner, and a nightly job runs it every night, also when main has not changed (#260). To
add an entry: run the harness, find the failing check in `report.json`, copy its component, scene
or step and field into `target`, and allow no more than what you measured.

`shims` records constants in Ruwel's code that bend Ruwel towards Jewel, such as `LINE_TRIM_SHIM`.
The comparator cannot apply these, so it checks that each one is still declared with the recorded
value, and that every `*_SHIM` constant under `rune-intui/src` is recorded. `cargo test` checks the
file and the shims too, so a malformed file fails without macOS.

`parity/allowed_lint.json` uses the same discipline for intentional layout-linter findings (such as
scroll-container peeks), with `max_overflow_pt`, a reason and an open `owner` checked by
`tools/check_owners.py` (see [docs/LAYOUT_LINT.md](docs/LAYOUT_LINT.md)).

## Layout

```
rune-intui/                  the ruwel component library (src/ruwel), the parity fixtures (src/fixtures, run by
                             src/main.rs), the scenario runner (src/tests.rs), the comparator and the showcase (src/bin)
jewel-oracle/                Jewel 0.42 oracle: the fixtures (src/main/kotlin/fixtures), renders, semantics, behaviour,
                             and the on-screen oracle (src/main/kotlin/ring)
parity/jewel_styling/        a copy of Jewel's styling dump, which `cargo test` compares Ruwel's theme tokens with
scenarios/<fixture>/*.json   shared scenarios, read by both runners
parity/allowed_differences.json  known differences from Jewel, with reasons and owners (see above)
parity/allowed_lint.json     intentional layout-linter clips, with max_overflow_pt, reasons and open owners
scenarios/to_rune_script.py  turns a scenario into a Rune headless script
capture_goldens.sh           captures on-screen Jewel goldens twice; fails unless both captures match
run_parity.sh                runs everything and compares
tools/ring_ideal.py          scores focus-ring corners against the ring's exact geometry
tools/provenance.py          checks the provenance of reused Jewel outputs; writes the Rune side's record
tools/golden_cache.py        the cache of on-screen goldens: keys, hits, misses and the --fresh check
tools/bump_rune.py           moves the vendored Rune to its latest commit and opens the update PR (docs/RUNE_PATCHES.md)
tools/hot_reload.py          restarts rune-dev for hot.sh after an edit that cannot patch in place
tools/hot_smoke.py           end-to-end check of hot.sh: a patch keeps state, an impl edit restarts
rune-on_focus_change.patch   prototype of El::on_focus_change, the Rune API this port needs
rune-pixel-centring.patch    centring rounded to whole device pixels, as Compose rounds it (#139)
PLAN.md                      the plan, as reviewed by Astra (GPT-6 Astra, through Pioneer)
docs/                        findings sent to Astra for co-review, and ADDING_A_COMPONENT.md
docs/JEWEL_FINDINGS.md       bugs and test gaps found in Jewel itself
docs/THEME.md                Ruwel's themes and tokens, and how they are compared with Jewel
docs/STATE.md                component state, the two priority rules and window activation
docs/controls.md             buttons and selection controls: what each draws and how it activates
docs/layout.md               layout containers, tabs and status components: dividers, group headers, info text, badges, progress bars, split layouts, scrollable containers, banners and tab strips so far
docs/lists.md                lists, trees and tables: selectable lists so far
docs/RUNE_PATCHES.md         the patches Ruwel applies to Rune, and why
docs/icons.md                the icons user guide
docs/ICONS_ARCHITECTURE.md   how icons are resolved, laid out, painted and cached
docs/LAYOUT_LINT.md          the Rune tree layout linter, its rules and allowed_lint.json
docs/CI.md                   the nightly CI run
docs/HOT_RELOAD.md           hot reload for the showcase (./hot.sh)
hot.sh                       runs the showcase with Rune's hot reload
AGENTS.md                    how agents work on this repo
```

## Status

All 58 checks pass on macOS (Apple silicon, 2× scale). Windows and Linux have not been run.
