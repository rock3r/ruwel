# Ruwel

Ruwel is a spike that ports Jewel's Int UI buttons to [Rune](https://github.com/anomalyco/rune),
a Rust GPU UI framework. It also contains the parity harness that checks the port against real
Jewel. It is not a port of Jewel. It exists to show that the approach and the tests work.

Jewel is always the oracle. The harness compares Rune with Jewel in three ways:

| Check | Jewel side | Rune side |
| --- | --- | --- |
| Tree: role, name, disabled, bounds (±0.5 pt) | Compose semantics | Rune's AccessKit tree (`--tree`) |
| Behaviour: clicks and focus after every step of a shared scenario | Compose test input | Rune `Runtime` (pointer, Tab, keys) |
| Pixels: per control, chrome strict and text budgeted | A real Jewel window on screen, captured twice | Rune headless `--snap`, driven by the same scenario |

## Showcase

`rune-intui/src/bin/showcase.rs` is a small app in the style of Jewel's standalone sample. It shows
buttons, checkboxes, radio buttons, links and text fields, in the light and dark Int UI themes. The
components live in the `ruwel` library (`rune-intui/src/ruwel/`) and take their metrics and colours
from Jewel's Int UI styling.

```sh
cd rune-intui && cargo run --bin showcase                          # open the window
cargo run --bin showcase -- --snap out.png --scene radios-dark --scale 2   # render one section headless
```

The same showcase runs in the browser, compiled to wasm and drawn by Rune through WebGPU:

```sh
./web.sh                                  # writes out/web (about 2.9 MB of wasm, gzipped)
python3 -m http.server 8000 -d out/web    # then open http://localhost:8000 in Chrome or Edge
```

`web.sh` needs a rustup toolchain with the `wasm32-unknown-unknown` target, and
`wasm-bindgen-cli` 0.2.129. On macOS with Homebrew's Rust, `brew install rustup` adds a keg-only
rustup that does not replace your `cargo`; `web.sh` uses it when it is there.

![Checkboxes, light](docs/img/showcase-checkboxes-light.png)
![Checkboxes, dark](docs/img/showcase-checkboxes-dark.png)

## Requirements

- macOS with a display. The pixel goldens come from real on-screen windows. The terminal that runs
  the harness needs the Screen Recording permission.
- Rust (stable) and Cargo.
- A JDK of any version to start Gradle. Gradle provisions JDK 25, which Jewel 0.42 needs.
- ImageMagick (`magick`) and Python 3.

## Run it

```sh
./setup.sh          # clone Rune at 781e2b6 into vendor/ and apply rune-on_focus_change.patch
./run_parity.sh     # render both sides, compare, exit 1 on any failed check
```

`./run_parity.sh --skip-jewel` reuses the Jewel outputs from the last full run. While the goldens are
captured, small always-on-top windows open for a few seconds. Input is synthetic, so the harness
does not move your mouse.

Results go to `out/`: `report.json` holds every check, and `diff_*.png` are per-state heatmaps.

## Layout

```
rune-intui/                  the ruwel component library (src/ruwel), the parity fixture (src/main.rs),
                             the scenario runner (src/tests.rs), the comparator and the showcase (src/bin)
jewel-oracle/                Jewel 0.42 oracle: renders, semantics, behaviour, and the on-screen oracle (src/main/kotlin/ring)
scenarios/*.json             shared scenarios, read by both runners
scenarios/to_rune_script.py  turns a scenario into a Rune headless script
capture_goldens.sh           captures on-screen Jewel goldens twice; fails unless both captures match
run_parity.sh                runs everything and compares
tools/ring_ideal.py          scores focus-ring corners against the ring's exact geometry
rune-on_focus_change.patch   prototype of El::on_focus_change, the Rune API this port needs
PLAN.md                      the plan, as reviewed by Astra (GPT-6 Astra, through Pioneer)
docs/                        findings sent to Astra for co-review
```

## Status

All 58 checks pass on macOS (Apple silicon, 2× scale). Windows and Linux have not been run.
