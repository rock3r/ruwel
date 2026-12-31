# Porting Jewel (Int UI) to Rune — plan and parity strategy

> This is the first plan. It stays as a record, and is not kept up to date. For the present state, read
> [README.md](README.md) and the documents in `docs/`.

## Goal

Build an Int UI component library on Rune (anomalyco/rune, Rust, wgpu, macOS/Windows/Linux/web)
that matches Jewel visually and behaviourally. Jewel (Compose for Desktop) stays the oracle:
every Rune component must pass parity checks against the Jewel component it replaces.

## What the spike in this directory proves

- `rune-intui/`: DefaultButton and OutlinedButton (light), built from Jewel's exact values
  (IntUiButtonStyling.kt metrics, DefaultColorPalette.Light, Jewel's chooseValue and borderFor
  priority rules, focus outline geometry).
- `jewel-oracle/`: renders the same fixture with Jewel 0.45.0, built from source (not published yet; see
  docs/PROVENANCE.md), on Compose's
  virtual clock (runSkikoComposeUiTest, 2x density), dumps PNGs, a normalized semantics tree, and
  runs the behaviour scenario.
- `scenarios/buttons/click_and_keyboard.json`: shared behaviour scenario. The Rune runner interprets the JSON
  (`rune-intui/parity/src/tests.rs`). The Jewel runner currently mirrors it by hand (to be replaced by a
  JSON interpreter).
- `rune-intui/parity/src/bin/parity.rs`: comparator. Per keyed control it separates "chrome" pixels
  (fill, border, corners; tight tolerance) from "text" pixels (label rect; looser budget, plus
  ink-centroid and best-shift diagnostics). The ink colour of the text has its own tight check
  (`text_ink_delta`, see docs/PARITY_HARNESS.md). It diffs the trees (role, name, disabled, bounds ±0.5 pt)
  and the behaviour observations. `run_parity.sh` regenerates everything.

Results so far (macOS, Apple silicon, 2x):
1. Tree parity: exact for all 4 controls (bounds to 0.0 pt).
2. Behaviour: the first run caught a real divergence. Rune follows AppKit (Return goes to the
   window's default button), Jewel activates the focused button on Enter. Fixed with an `on_key`
   handler on the button; now equal.
3. Visual: the first run flagged (a) text 0.5 pt higher in Rune (baseline placement in the same
   16 pt line box), and (b) pressed state: Jewel focuses on mouse press and draws the focus ring;
   Rune's ring is keyboard-only. (a) was shimmed (`BASELINE_SHIM`, since removed: the baselines meet once
   the line box is right) pending an upstream TextStyle
   option; (b) was fixed by porting Jewel's state model. Remaining: focus-ring corner radius differs
   (corners only, 2.07% of chrome pixels vs a 2% budget).

## Framework gaps found (candidate upstream issues)

- A view cannot read "pressed" or "focused" for an element. Rune offers press/hover as overlay
  colours and a keyboard-only focus ring. Jewel's style model resolves colours from a state struct.
  The spike forces those flags through scenes. A real port needs either `on_press_change` /
  `on_focus_change` handlers or `Cx::is_pressed(key)` / `Cx::is_focused(key)`.
- Leading distribution in TextStyle (to match Compose's LineHeightStyle).
- Outline corner radius rule (grow radius by offset, as Jewel's `roundRect.grow`).

## Test architecture for the full port

Layers, cheapest first:
1. Token tests: palette, metrics and state-priority tables generated from Jewel sources
   (the same generator that writes DefaultColorPalette from expUI_*.theme.json), asserted in Rust.
2. Tree parity: every fixture, every theme, both runners, normalized schema.
3. Visual parity: per fixture × theme × state × scale (1x, 2x). Chrome strict, text budgeted.
   Goldens are the Jewel renders, regenerated per Jewel release; Rune output is never the golden.
4. Behaviour parity: shared JSON scenarios (pointer, keys, focus traversal, IME, popups)
   executed by both runners on virtual clocks; observations compared.
5. Motion: Rune's motion gate and --trace for animations Jewel has (none for buttons).
6. Live-window tier (Spectre): real OS windows, real input, OS accessibility, recording.

## Cross-OS plan

- Jewel oracle renders through Skia; run it on the reference OS only (macOS) for visual goldens,
  because Skia text differs per OS. Tree and behaviour oracles are OS-independent and run everywhere.
- Rune headless snapshots run on every OS in CI (Linux needs mesa lavapipe). Chrome checks against
  the macOS Jewel goldens on all OSes; text checks use per-OS budgets.
- Rune's `rune-ref` CPU reference renderer gives byte-exact, OS-independent goldens for the instance
  stream; use it to pin Rune's own regressions separately from Jewel parity.

## Spectre's role

Rune's headless tooling replaces Spectre for fixture tests. Spectre stays valuable for the live tier:
attaching to a running app, real OS input via OS APIs, OS-level window recording (ScreenCaptureKit,
WGC, PipeWire), cross-process input leases, MCP for agents, and IntelliJ-hosted UI. To drive Rune
apps, Spectre needs a toolkit-neutral "surface" seam (tree source, input driver, capture), and a
Rune backend that reads AccessKit through OS accessibility APIs (UIA, AX, AT-SPI) or a Rune-side
inspector socket.
