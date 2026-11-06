# Jewel findings

This is one running list of bugs and test gaps that Ruwel work found in Jewel itself, not in Ruwel.
Jewel is Ruwel's oracle, so a bug in Jewel can hide a bug in Ruwel. Every entry says how sure we are.

Add an entry when you find one. Do not remove entries: mark them fixed and link the fix instead.

## How to write an entry

Copy this template under "Findings", newest first.

```markdown
### <short title>

- **Status:** open | reported upstream (link) | fixed in Jewel <version> (link) | not a Jewel bug
- **Found by:** <agent or person>, <date>, while working on <issue or PR link>
- **Jewel version:** <for example 0.42.0-263.7307.200>
- **Source:** <path under platform/jewel/ in JetBrains/intellij-community, with line, if known>
- **Certainty:** measured (a test or harness run shows it) | read in source | believed, not checked

**What happens.** One or two sentences.

**What should happen.** One or two sentences, with the reason.

**How we found it.** The check, scenario or review that showed it.

**Minimal repro.** The smallest Compose code or harness scenario that shows it, and the command to run.

**Effect on Ruwel.** What Ruwel does about it: an allowed difference, a workaround, or nothing.
```

## Findings

### Dark outlined button has no hover background

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #18 (styling dump), 2026-11-06, in rock3r/ruwel#36
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `int-ui/int-ui-standalone/src/main/kotlin/org/jetbrains/jewel/intui/standalone/styling/IntUiButtonStyling.kt`, the outlined colour factory: `dark()` at line 187, `light()` at line 151
- **Certainty:** read in source; the styling dump shows the same value

**What happens.** In the dark theme, `ButtonColors.backgroundHovered` of the outlined button is
`SolidColor(Color.Unspecified)`. In the light theme it is the same brush as `background`.

**What should happen.** The dark theme should most likely also use `background`, as light does.
`Color.Unspecified` as a brush value is not a real colour, so what a hovered button draws depends on
how the painter treats it.

**How we found it.** The styling dump (`./gradlew dumpStyling` in `jewel-oracle/`) writes
`button.outlined.colors.backgroundHovered` as `"unspecified"` for dark and as a colour for light.

**Minimal repro.** Print `ButtonStyle.Outlined.dark().colors.backgroundHovered` and
`ButtonStyle.Outlined.light().colors.backgroundHovered`.

**Effect on Ruwel.** Ruwel's outlined button must match what Jewel draws when hovered in dark, not
the unspecified value. The buttons epic (#5) checks this with a hover pixel scenario in dark.

### Dark outlined button background differs from the IDE theme

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #18 (styling dump), 2026-11-06, in rock3r/ruwel#36
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiButtonStyling.kt`, outlined `dark()` at line 183. The IDE value is in
  `platform/platform-resources/src/themes/expUI/expUI_dark.theme.json`, `Button.startBackground`.
- **Certainty:** read in source

**What happens.** Jewel's dark outlined button background is `Color.Transparent`. The IDE's dark
theme sets `Button.startBackground` and `endBackground` to `Gray2` (`#2B2D30`).

**What should happen.** Either the same colour as the IDE, or a recorded reason for transparent.
On the default panel background (also `#2B2D30`) both look the same; on any other background they do
not.

**How we found it.** The styling dump, compared with `expUI_dark.theme.json`.

**Minimal repro.** Place a dark outlined button on a background other than `#2B2D30`, in Jewel
standalone and in the IDE.

**Effect on Ruwel.** Ruwel follows Jewel (transparent), because Jewel is the oracle. If Jewel
changes, the token comparison (#19) shows it.

### Focus ring corners gain extra pixels under Skia's software rasteriser

- **Status:** not a Jewel bug (kept here so nobody files it again)
- **Found by:** the spike's ring gate, 2026-11, before this list existed (see `docs/FINDING-on-screen-goldens.md`)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** Jewel's border drawing is not involved; a plain Compose canvas shows the same pixels.
- **Certainty:** measured

**What happens.** A focused button rendered by Skia in software shows 24 extra pale-blue pixels
inside the focus ring corners (worst channel difference 33).

**What should happen.** The ring should match its exact geometry, as it does on the GPU (Metal) path.

**How we found it.** `tools/ring_ideal.py` scored 880 corner pixels per render. The test runner
(`runSkikoComposeUiTest`) and a window forced to Skia's software renderer show the extra pixels. The
same window on Metal shows none.

**Minimal repro.** Draw a 2 dp stroke on a rounded rectangle grown by 1.5 dp, in a plain Compose
canvas, with Skia's software renderer. The extra pixels appear without any Jewel code.

**Effect on Ruwel.** All pixel goldens are captures of real Jewel windows on the GPU path
(`capture_goldens.sh`), never test-runner renders.
