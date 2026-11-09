# Jewel findings

This is one running list of bugs and test gaps that Ruwel work found in Jewel itself, not in Ruwel.
Jewel is Ruwel's oracle, so a bug in Jewel can hide a bug in Ruwel. Every entry says how sure we are.

Add an entry when you find one. Do not remove entries: mark them fixed and link the fix instead.

## How to write an entry

Copy this template under "Findings", newest first.

```markdown
### <short title>

- **Status:** open | reported upstream (link) | fixed in Jewel <version> (link) | not a Jewel bug
- **Found:** <date>, while working on <issue or PR link>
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

### A radio button without a label takes no input and drops its modifier

- **Status:** open. The current source still has it, at commit 0e0fac0.
- **Found:** 2026-11-09, while working on #105
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/component/RadioButton.kt`, `RadioButtonImpl`, the branch where `content` is null
- **Certainty:** read in source and in the 0.42.0 bytecode, and measured (the oracle's tree)

**What happens.** `RadioButton`, the radio button without a label, draws its glyph but ignores the
`modifier` it is given and never applies `selectable`. `RadioButtonImpl` builds one modifier from the
caller's `modifier`, `selectable(...)` and the merged semantics, but uses it only in the `Row` of the
labelled branch. The branch without content draws only `Box(radioButtonBoxModifier)`, which holds the
size. So the radio button cannot be clicked, takes no focus and no keys, has no role or state for
accessibility tools, and a `testTag` on it never reaches the semantics tree.

**What should happen.** The branch without content should use the same modifier as the labelled
branch, as `Checkbox` without a label does, so the radio button can be selected with the pointer
and the keyboard.

**How we found it.** In the `radios` fixture, a forced press on a `RadioButton` tagged `r_bare_a`
failed with "could not find any node that satisfies: (TestTag = 'r_bare_a')", although the glyph was
drawn. The oracle's tree has no node for it, and Tab skips it.

**Minimal repro.** `RadioButton(false, { println("selected") }, Modifier.testTag("r"))` in a Jewel
window: clicking it prints nothing, Tab never focuses it, and `onNodeWithTag("r")` finds no node.

**Effect on Ruwel.** Ruwel's `bare_radio` works as the labelled radio button does: the pointer and
Space or Enter select it, and it takes focus. The `radios` fixture wraps each Jewel `RadioButton`
in a tagged `Box`, so the parity run still compares its bounds and pixels. Its missing role and
name, and the Tab order that skips it in Jewel, are recorded in `parity/allowed_differences.json`,
owned by #105.

### macOS full screen: the in-bar window buttons keep the old colour after a theme switch

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-08, while working on #71
- **Jewel version:** 0.42.0-263.7307.200, on JetBrains Runtime 25 (`jbrsdk_jcef-25.0.3-b329.124`)
- **Source:** `decorated-window/src/main/kotlin/org/jetbrains/jewel/window/TitleBar.MacOS.kt:76-86` (`newFullscreenControls`)
- **Certainty:** measured

**What happens.** With `Modifier.newFullscreenControls()`, a window in macOS full screen shows the
three window buttons as grey dots in Jewel's title bar. After a switch between the light and dark
theme, the bar takes the new colour in under 0.3 s, but the dots keep the old colour (`#7A7B80` or
`#575A5C`). They still have it after 1 s. They take the new colour only after the pointer passes
over them. Jewel sets the new colour in the JetBrains Runtime property at once and calls
`updateColors`. Why the dots do not repaint was not checked.

**What should happen.** The dots repaint with the new `fullscreenControlButtonsBackground` at the
same time as the bar, because they are part of the bar.

**How we found it.** A minimal `DecoratedWindow` app switched theme from a control file while in
full screen. Crops of the top of the screen were taken at 0.3 s and 1 s after the switch, with the
pointer away from the dots, and then again after the pointer passed over them.

**Minimal repro.** A `DecoratedWindow` whose `TitleBar` has `Modifier.newFullscreenControls()`, and
a button that switches between the light and dark Int UI theme. Run it on the JetBrains Runtime,
enter full screen, switch the theme, and keep the pointer away from the dots.

**Effect on Ruwel.** None yet: Ruwel cannot draw this style until Rune supports it (proposal 7 in
`docs/FINDING-window-chrome.md`). When it does, Ruwel repaints the dots with the bar, and records
that as an allowed difference from Jewel.

### SVG patcher: path filters are never applied, by Jewel or by the platform

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-07, while working on #30
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeImageResourceProvider.kt` (`DefaultSvgPatcher.patch`); in the platform, `platform/icons-impl/intellij/src/com/intellij/platform/icons/impl/intellij/rendering/Convertors.kt` (`ProxySvgAttributePatcher`)
- **Certainty:** read in source

**What happens.** `SvgPatcherDesigner.filter(path) { ... }` stores its operations in
`DefaultSvgPatcher.filteredOperations`, and no renderer reads that list. Jewel applies only
`operations`. The platform's Swing frontend does the same, with the comment "TODO Support filtered
operations - not possible with current IJ svg loader". So this is a gap in the platform as a whole,
not only in Jewel. Nothing in the platform defines which elements a filter `path` selects, and no
code or test calls `filter`.

**What should happen.** Either both frontends apply filtered operations to the elements the path
selects, with that selection documented, or the API does not offer `filter` until they do.

**How we found it.** We read every user of `filteredOperations` while writing #30's reference.

**Minimal repro.** Patch any icon with `filter("svg/path") { replace("fill", "#FF0000") }`: Jewel
and the IDE draw it unchanged.

**Effect on Ruwel.** Ruwel's `SvgPatcher::filter` records the operations and does not apply them,
like the platform (`docs/icons.md`).

### SVG patcher: `set` never overwrites, because the designer records it as `add`

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-07, while working on #30
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/icons-impl/src/com/intellij/platform/icons/impl/patchers/SvgPatcherDesigner.kt`, `DefaultSvgPatcherDesigner.set`
- **Certainty:** read in source

**What happens.** `set(name, value)` adds an operation of kind `Add`, exactly as `add(name, value)`
does. Both Jewel and the Swing frontend apply `Add` only to elements that do not have the
attribute, so `set` cannot change a value an element already has. The `Set` operation kind, which
both frontends apply unconditionally, is never created.

**What should happen.** `set` most likely should record a `Set` operation, so that it writes the
value whether or not the attribute is there, as its name says.

**How we found it.** We read `DefaultSvgPatcherDesigner` while writing #30's reference.

**Minimal repro.** Patch `expui/general/settings.svg` with `set("fill", "#FF0000")`: nothing
changes. The path keeps its `#6C707E` fill, and the root `<svg>` keeps its `fill="none"`.

**Effect on Ruwel.** Ruwel's `SvgPatcher::set` behaves as the platform does (the same as `add`),
documented in `docs/icons.md`. If the platform fixes it, Ruwel follows.

### Icon palette by colour: short hex colours read each digit as a whole channel

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-07, while working on #28
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/hints/ColorBasedPaletteReplacement.kt`, `fromHexOrNull`
- **Certainty:** read in source

**What happens.** To match an SVG colour against the theme's palette, Jewel parses `#rgb` and
`#rgba` with one hex digit per channel and no doubling, so `#fff` becomes red, green and blue 15
rather than 255. A short colour in an icon therefore never matches the palette entry for the same
colour written in full, and the icon keeps it.

**What should happen.** `#fff` should read as `#ffffff`, as in CSS and SVG, and match the entry.

**How we found it.** While we wrote the palette patching for #28, we read how `ColorBasedPaletteReplacement` parses an SVG colour.

**Minimal repro.** `fromHexOrNull("#fff", 1f)` returns a colour with red, green and blue 15.

**Effect on Ruwel.** Ruwel reads short colours the same way when it patches by colour. None of
the IntelliJ default palette colours can be written in three digits, so no icon is affected
today; the difference would show only if one were. If Jewel fixes it, Ruwel follows.

### Icon palette: the `Tree.iconColor` key itself is never applied

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-07, while working on #28
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/PalettePainterHintsProvider.kt`, `selectMap`
- **Certainty:** read in source

**What happens.** `selectMap` sends a palette key to the tree arrows' palette only when it starts
with `Tree.iconColor.` (with the dot). The IntelliJ default palette's own keys are
`Tree.iconColor` and `Tree.iconColor.Dark`, so a theme that sets `Tree.iconColor` changes
nothing, and only the `.Dark` spelling (or any other suffix) reaches the tree arrows.

**What should happen.** `Tree.iconColor` should recolour the tree arrows' `#808080` (light) or
`#AFB1B3` (dark), as its name in the default palette suggests.

**How we found it.** While we wrote the palette patching for #28, we read how `PalettePainterHintsProvider` sorts palette keys.

**Minimal repro.** A theme whose icon palette is `"Tree.iconColor": "#FF0000"`: `treeCollapsed.svg`
keeps its colour. With `"Tree.iconColor.Dark": "#FF0000"` it turns red.

**Effect on Ruwel.** Ruwel selects palettes the same way. Int UI's own palette has no tree keys,
so Int UI is not affected. If Jewel fixes it, Ruwel follows.

### Icon palette: keys written as colours are accepted but never applied

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-07, while working on #28 (raised in the review of PR #61)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/PalettePainterHintsProvider.kt`, `selectMap` and `resolveKeyColor`
- **Certainty:** read in source

**What happens.** `selectMap` sends a palette key that starts with `#` to the palette for
ordinary icons, as if a theme could recolour a colour directly. `resolveKeyColor` then looks the
key up in IntelliJ's default palette, which has only names such as `Actions.Red`. It finds
nothing for `#6C707E`, so the entry is dropped and the colour is never replaced.

**What should happen.** A key that is a colour should be parsed as that colour, so that
`"#6C707E": "Blue4"` recolours every `#6C707E` in an icon. The IntelliJ Platform does this:
`UITheme.toColorString` (`platform/platform-impl/src/com/intellij/ide/ui/UITheme.kt`) returns the
key itself when no palette has an entry for it, and `UiThemePaletteScopeManager` puts `#` keys in
the palette for ordinary icons.

**How we found it.** Codex's review of PR #61 asked why Ruwel drops these keys, and we traced the
drop to Jewel's `resolveKeyColor`.

**Minimal repro.** Give a theme the icon palette `"#6C707E": "#3574F0"` and draw
`expui/general/settings.svg`: the icon keeps its grey.

**Effect on Ruwel.** Ruwel drops these keys in the same way, and a unit test in
`rune-intui/src/ruwel/icons/theme_data.rs` pins the behaviour. Int UI's palette has no such keys,
so Int UI is not affected. If Jewel fixes it, Ruwel follows.

### New-API icons crash on dispose in a standalone app: two coroutines libraries on the classpath

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-06, while working on #27
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** the published POM of `com.jetbrains.intellij.platform:icons-api:263.7307.200`, which
  `jewel-ui` and `jewel-int-ui-standalone` depend on
- **Certainty:** measured (the oracle crashed until the workaround below)

**What happens.** `icons-api` depends on IntelliJ's fork of coroutines,
`org.jetbrains.intellij.deps.kotlinx:kotlinx-coroutines-core-jvm:1.11.0-intellij-1`. Compose for
Desktop depends on `org.jetbrains.kotlinx:kotlinx-coroutines-core` 1.9.0. The two have different
group IDs, so Gradle keeps both on the classpath, and the 1.9 classes win. When a new-API `Icon`
leaves the composition, `IconRenderNode.onDetach` (`RendererBasedIconPainter.kt:64`) throws
`NoSuchMethodError: Job.cancel$default`.

**What should happen.** A standalone Jewel app should get one coroutines library that Jewel's
icon renderer works with, without manual version alignment.

**How we found it.** We ran the `icons` fixture through the headless oracle. Rendering worked,
and disposing the composition at the end of the run crashed.

**Minimal repro.** In `jewel-oracle/`, remove the `kotlinx-coroutines` alignment block from
`build.gradle.kts`, then run `./gradlew run` with the `icons` fixture registered.

**Effect on Ruwel.** None on Ruwel itself. The oracle's `build.gradle.kts` aligns every
`org.jetbrains.kotlinx:kotlinx-coroutines-*` dependency with 1.11.0.

### New-API icons: no @2x or size variants, and a missing dark file fails

- **Status:** open, not reported upstream yet
- **Found:** 2026-11-06, while working on #27
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/PathImageResourceLocation.kt`, `resolve`
- **Certainty:** read in source

**What happens.** For a new-API icon, Jewel reads only the base file, its `_dark` sibling or its
`_stroke` variant. It never reads `@2x` files or size variants such as `@20x20`, and it throws
"Resource not found" when the dark theme asks for an icon that has no `_dark` file.

**What should happen.** The IntelliJ Platform resolves the same paths through
`platform/util/ui/src/com/intellij/ui/icons/ImageDescriptor.kt`: `@2x` files on HiDPI displays,
size variants when a custom size is asked for, and the light file when there is no dark one.

**How we found it.** We read both resolvers while writing #27's reference list of candidate files.

**Minimal repro.** Show `expui/remoteServers/resumeScaled.png` with Jewel's new-API `Icon` on a 2x
display: it draws the 1x bitmap, not `resumeScaled@2x.png`.

**Effect on Ruwel.** Ruwel follows the IntelliJ Platform, not Jewel, for which file to read (see
`docs/icons.md`). `Icons::icon` never uses size variants, so it draws what Jewel draws wherever
Jewel succeeds; `Icons::icon_sized` is opt-in. Jewel is not the oracle for file selection.

### Title bar icon buttons swap the hovered and pressed backgrounds

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `decorated-window/src/main/kotlin/org/jetbrains/jewel/intui/window/styling/IntUiTitleBarStyling.kt`, `titleBarIconButtonStyle`, lines 211 and 212
- **Certainty:** read in source; the styling dump shows the same values

**What happens.** `titleBarIconButtonStyle(hoveredBackground, pressedBackground, …)` sets
`backgroundPressed = hoveredBackground` and `backgroundHovered = pressedBackground`. With the light
header, a hovered title bar icon button is `#DFE1E5` and a pressed one is `#EBECF0`, the opposite of
`TitleBarColors.iconButtonHoveredBackground` (`#EBECF0`) and `iconButtonPressedBackground` (`#DFE1E5`).
The pane buttons (minimize, maximize, close) have the same swap: a hovered close button is
`#F1707A` and a pressed one is `#E81123`.

**What should happen.** Hovered should use the hovered colour and pressed the pressed colour.

**How we found it.** The token comparison (#19): `titleBar.iconButtonStyle.colors.backgroundHovered`
differs from `titleBar.colors.iconButtonHoveredBackground` in `styling_light_header.json`.

**Minimal repro.** Print `TitleBarStyle.lightWithLightHeader().iconButtonStyle.colors.backgroundHovered`
inside an `IntUiTheme`.

**Effect on Ruwel.** Ruwel keeps the swap (`theme/window.rs`), because Jewel is the oracle. The
showcase's theme button follows it.

### Dark title bar icon buttons use the light palette

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiTitleBarStyling.kt`, `TitleBarColors.dark()`, lines 317 and 318
- **Certainty:** read in source; the styling dump shows the same value

**What happens.** `iconButtonHoveredBackground` and `iconButtonPressedBackground` default to
`IntUiLightTheme.colors.gray(3)` (`#383A42`) in the dark title bar colours.

**What should happen.** Most likely `IntUiDarkTheme.colors.gray(3)` (`#393B40`), as every other
dark default uses the dark palette.

**How we found it.** We wrote Ruwel's dark title bar from the Kotlin source and saw that `#383A42`
is not in the dark palette.

**Minimal repro.** Print `TitleBarColors.dark().iconButtonHoveredBackground`.

**Effect on Ruwel.** Ruwel uses the light palette's gray 3 here too.

### The editor line height is computed from Inter, not JetBrains Mono

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `int-ui/int-ui-standalone/src/main/kotlin/org/jetbrains/jewel/intui/standalone/theme/TextStyles.kt`, `computeJetBrainsMonoLineHeightPx`, line 427
- **Certainty:** read in source

**What happens.** The function that computes the editor and console line height loads
`fonts/inter/Inter-Regular.ttf`, the same file as the Inter function.

**What should happen.** It should load the JetBrains Mono font file, as its name says.

**How we found it.** We checked where the dump's `editorTextStyle.lineHeight` (18) comes from.

**Minimal repro.** Read the function; or compare `createEditorTextStyle().lineHeight` with the
metrics of JetBrains Mono 13.

**Effect on Ruwel.** None yet. Ruwel's editor text style has Jewel's value (18 sp).

### Int UI standalone defaults that differ from the IDE theme

- **Status:** open, not reported upstream yet
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiGlobalColors.kt`, `IntUiButtonStyling.kt` and `IntUiCheckboxStyling.kt` in
  `int-ui/int-ui-standalone/`; the IDE values are in `platform/platform-resources/src/themes/expUI/`
- **Certainty:** read in source; the styling dump shows the Jewel side

**What happens.** These Jewel defaults differ from `expUI_light.theme.json` and
`expUI_dark.theme.json`, from which Jewel generates its palettes:

| Value | Jewel | IDE theme |
| --- | --- | --- |
| `globalColors.text.warning`, light | text normal, `#000000` | `Label.warningForeground` Yellow1, `#A46704` |
| `globalColors.text.warning`, dark | text normal, `#DFE1E5` | `Label.warningForeground` Yellow5, `#BA9752` |
| `globalColors.outlines.focusedError`, dark | red 4, `#7A4343` | `Component.errorFocusColor` Red5, `#9C4E4E` |
| `globalColors.outlines.error`, dark | red 2, `#472B2B` | `Component.inactiveErrorFocusColor` Red3, `#5E3838` |
| `button.outlined.colors.borderFocused`, light | blue 4, `#3574F0` | `Button.focusedBorderColor` Gray14, `#FFFFFF` |
| `checkbox.metrics.iconContentGap` | 5 dp | `CheckBox.textIconGap` 4 |

The dark outlined button's focused border matches the IDE (`Gray2`), so light and dark disagree
with each other too.

**What should happen.** The same values as the IDE, or a recorded reason for each difference.

**How we found it.** A script that maps each IDE key to its dump key and compares the resolved
colours (described in rock3r/ruwel#19's PR).

**Minimal repro.** Compare the dump (`./gradlew dumpStyling` in `jewel-oracle/`) with the theme
JSON files named above.

**Effect on Ruwel.** Ruwel follows Jewel for every value in the table.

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

**How we found it.** We compared the styling dump with `expUI_dark.theme.json`.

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

### Radio button glyphs rasterize with a thinner bottom arc on screen

- **Status:** not a Jewel bug (kept here so nobody files it again)
- **Found:** 2026-11-07, in the on-screen run of #66 (part of #28)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** Skia's Metal rasterizer, which Jewel's standalone windows use. The SVGs are symmetric.
- **Certainty:** measured

**What happens.** On screen at 2x, Jewel draws the focused radio glyphs (`radioFocused.svg` and
`radioSelectedFocused.svg`) with their bottom arc 0.2 to 0.3 px thinner than their top arc. Mirrored
top to bottom, Jewel's glyph differs from itself by a mean of 1.26, where Ruwel's differs by 0.14 to
0.27. For example, the pixel at (14, 6) is 190 and its mirror at (14, 41) is 218, where Ruwel draws
182 at both. Jewel also lets 4 to 6% of the colour bleed into the pixel past an edge that falls
exactly on a pixel boundary, where Ruwel fills only the pixels inside the edge.

**What should happen.** A symmetric SVG should rasterize symmetrically.

**How we found it.** The `radios` fixture's glyph check (image rule, budget 1.0) failed only on
the focused radios: 1.02 to 1.03 unselected and 1.68 to 1.69 selected. The fill colours and the
edge positions are the same on both sides, so we compared each glyph with its mirror image.

**Minimal repro.** Draw `radioSelectedFocused.svg` at 24 pt in a Jewel window on a 2x display,
capture the window and compare the 48 px glyph with its vertical mirror.

**Effect on Ruwel.** Ruwel draws the glyphs symmetrically, as the SVGs describe. The eight focused
radio cells in the parity run are recorded in `parity/allowed_differences.json`, owned by #5.

### Icon layout: fill area shrinks the icon instead of filling the area

- **Status:** open, not reported upstream yet. This is a bug in the IntelliJ Platform's icon pipeline, not in Jewel: Jewel shows it because it uses the platform's code.
- **Found:** 2026-11-07, while working on #67 (part of #31)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/design/DefaultScale.kt` at `idea/263.7307.200`, `DefaultFillAreaScale.toFactor`, line 76 (`val widthFactor = originalWidth / realWidth`) and the height factor below it
- **Certainty:** read in source and measured in Jewel

**What happens.** `DefaultFitAreaScale` computes its factor as the area divided by the icon,
`realWidth / originalWidth`, and takes the smaller one. `DefaultFillAreaScale` divides the other
way, `originalWidth / realWidth`, and takes the larger one. So a 16 pt icon with
`fillArea(24.dp, 20.dp)` at 2x gets the factor max(32/48, 32/40) = 0.8 and is drawn 13 pt across,
smaller than the area it should fill. Jewel's `Icon` draws exactly that.

**What should happen.** A fill area should scale the icon by the larger of `realWidth / originalWidth`
and `realHeight / originalHeight`, so that it covers the area: 1.5 in this example.

**How we found it.** While we ported the layout modifiers, we saw the inverted division in
`DefaultScale.kt`. The icons fixture's `light_layout_fill` cell then showed Jewel drawing the icon
about 22 px across in a 48 x 40 px area.

**Minimal repro.** Draw `expui/general/settings.svg` with `Icon(...) { image(path, loader,
IconModifier.scale(fillArea(24.dp, 20.dp))) }`: the icon is drawn smaller than with no modifier.

**Effect on Ruwel.** Ruwel computes the fill factor the same way on purpose, so that it draws
what the IDE and Jewel draw, and a test in `rune-intui/src/ruwel/icons/layout.rs` pins it. If
JetBrains fixes the platform, Ruwel follows.

### Icon tint: Jewel and the IntelliJ Platform's Swing renderer paint different colours

- **Status:** open, not reported upstream yet. Ruwel follows Jewel.
- **Found:** 2026-11-07, while working on #68 (part of #31)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** Jewel's `ComposeLayerPaintingContext` and `IconUtils.toCompose()`; the IntelliJ Platform's `AwtColorFilter` in `platform/icons-impl/intellij/.../rendering/Convertors.kt` at `idea/263.7307.200`
- **Certainty:** read in source and measured in Jewel

**What happens.** The platform's `ColorFilter.tint(color, blendMode)` reaches two renderers, and
they disagree. Jewel maps the blend mode one to one onto Compose's `BlendMode`, which Skia applies
with the W3C compositing formulas. In every mode but `SrcIn`, that also blends the tint into the
transparent pixels, so the icon's whole box takes the tint colour. The IDE's Swing renderer uses
`AwtColorFilter` instead. It keeps each pixel's alpha and works in HSB: it takes the tint's hue,
`Hue` also takes its saturation and brightness, and `Saturation` takes its saturation. The other
four modes all paint the same colours there.

**What should happen.** Both renderers should paint the same colours for the same modifier.

**How we found it.** In the icons fixture's paint rows, Ruwel matched Jewel exactly on solid pixels
in every mode, and in both the tint filled each cell's box. We then read the Swing renderer to see
whether the IDE fills the box too, and found that it uses an HSB filter instead.

**Minimal repro.** Draw `expui/nodes/class.svg` with `IconModifier.tintColor(Color(0xFFDB3B4B),
BlendMode.Hue)` in Jewel, and with the same modifier in the IDE: Jewel shows a red box around the
icon, and the IDE shows a red icon on a clear background.

**Effect on Ruwel.** Ruwel paints the colours Jewel paints, because Jewel is the oracle. If
JetBrains changes either renderer so that both paint the same colours, Ruwel follows that change.

### Icon layers: a scaled row or column moves its children by their unscaled size

- **Status:** open, not reported upstream yet. This is a bug in the IntelliJ Platform's icon pipeline, not in Jewel: Jewel shows it because it uses the platform's code.
- **Found:** 2026-11-07, while working on #73 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/LayoutIconLayerRenderer.kt` at `idea/263.7307.200`, `render`, lines 49 (row) and 63 (column): each child is drawn in a context scaled by the layout's factor (`scale = base.scale`, lines 46 and 60), but the offset grows by `nestedRenderer.layout.consumedSpace(paintingContext.scaling)`, which is measured in the parent's context
- **Certainty:** read in source and measured in Jewel

**What happens.** A row with `scale(factor(0.5))` draws its children at half their size. Each
child then moves the next one right by the space it takes at full size. With two 16 pt icons, the
row is 16 pt wide: the first icon is drawn 8 pt wide at 0, and the second at 16 pt, outside the
row, where the icon's layer cuts it off. A column does the same downwards.

**What should happen.** The offset should be measured in the child's scaled context, so that the
second icon sits at 8 pt, right after the first.

**How we found it.** We read the renderer while porting layouts. The icons fixture's
`light_layers_scaled_row` cell then showed Jewel drawing only the first, shrunken icon.

**Minimal repro.** Draw `Icon(...) { row(IconModifier.scale(factor(0.5f))) { image(settings); image(class) } }`
with two 16 pt icons: only the first one appears.

**Effect on Ruwel.** Ruwel moves the children the same way on purpose, so that it draws what the
IDE and Jewel draw. A unit test in `rune-intui/src/ruwel/icons/layers.rs` pins this. If JetBrains
fixes the platform, Ruwel follows.

### Icon shapes: a shape's scale modifier changes its space but not its size

- **Status:** open, not reported upstream yet. This is in the IntelliJ Platform's icon pipeline, not in Jewel: Jewel shows it because it uses the platform's code.
- **Found:** 2026-11-07, while working on #74 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/ShapeIconLayerRenderer.kt` at `idea/263.7307.200`, `render`: the shape is placed with `layout.placement(paintingContext)` (line 31), which applies the scale modifier, but the circle's radius (line 35) and the rectangle's sides (lines 56 and 57) are measured from the shape itself at the context's scaling, and `placement.scale` is never used
- **Certainty:** read in source; not measured on screen

**What happens.** `shape(color, rectangle(4.dp, 4.dp), IconModifier.scale(factor(2f)))` takes
8 pt of space in its icon or row, but the rectangle is painted 4 pt square in the corner of that
space. A circle behaves the same way.

**What should happen.** Either the shape is painted at its scaled size, as an image is, or the
scale does not change the space it takes.

**How we found it.** We read the renderer while porting shape layers.

**Minimal repro.** Draw `Icon(...) { row { shape(red, rectangle(4.dp, 4.dp), IconModifier.scale(factor(2f))); image(class) } }`:
`class.svg` starts 8 pt in, after a 4 pt rectangle and a 4 pt gap.

**Effect on Ruwel.** Ruwel does the same on purpose, so that it draws what the IDE and Jewel
draw. A unit test in `rune-intui/src/ruwel/icons/layers.rs` pins this. If JetBrains changes the
platform, Ruwel follows.

### Icon shapes: an image ignores its cutout margin

- **Status:** open, not reported upstream yet. This is in the IntelliJ Platform's icon pipeline, not in Jewel.
- **Found:** 2026-11-07, while working on #74 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `platform/icons-impl/src/com/intellij/platform/icons/impl/modifiers/CutoutMarginModifier.kt`, lines 9 and 10, says that image layers support a cutout margin and clear a rectangle around the image. But `BaseImageIconLayerRenderer.render` in `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/ImageIconLayerRenderer.kt` (lines 31 to 42) only draws the image and never reads `layout.cutoutMargin`. Only `ShapeIconLayerRenderer` clears anything.
- **Certainty:** read in source; not measured on screen

**What happens.** `image(path, IconModifier.cutoutMargin(2.dp))` draws the image as if the margin
were not there. The layers under it are not cleared.

**What should happen.** As the modifier's documentation says, the image should first clear a
rectangle that is `size` larger than the image on each side. Or the documentation should say that only shapes have
a cutout.

**How we found it.** We read the renderers while porting `cutoutMargin`.

**Minimal repro.** Draw `Icon(...) { image(settings); image(class, half.align(BottomRight).cutoutMargin(2.dp)) }`:
the gear shows through around the small icon.

**Effect on Ruwel.** Ruwel ignores the cutout on images too, so that it draws what the IDE and
Jewel draw.

### Icon animation: a fading frame loses its slot, and its nested layers lose the fade

- **Status:** open, not reported upstream yet. This is in the IntelliJ Platform's icon pipeline and in Jewel's painting context.
- **Found:** 2026-11-08, while working on #33 (part of #11)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `FadingAnimatedIconFrameRenderer.render` in `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/AnimatedIconLayerRenderer.kt` (line 113) calls `createNestedLayer(alpha = alpha)`. `ComposeLayerPaintingContext.createNestedLayer` in `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeLayerPaintingContext.kt` (lines 53 to 71) passes the slot width, slot height and alpha it is given, which default to null, null and 1. `LayoutIconLayerRenderer` and `NestedIconLayerRenderer` create their nested layers without an alpha.
- **Certainty:** read in source; not measured, because Jewel's animator reads the wall clock

**What happens.** While a frame fades in or out, its layers are drawn in a nested layer that has
no slot, so a layer with `align` sits at the frame's corner during the fade and jumps to its
aligned place when the frame stops fading. The fade's alpha reaches only the frame's own layers:
a row, column, box or nested icon in the frame creates nested layers at alpha 1, so its children
do not fade.

**What should happen.** The fade's nested layer should keep the slot of the frame, and a nested
layer should multiply its alpha by its parent's, so that a frame fades as a whole.

**How we found it.** While we ported animated icons, we read `AnimatedIconLayerRenderer` and
`ComposeLayerPaintingContext` to see how a fade reaches the layers of a frame.

**Minimal repro.** Draw `Icon(...) { animation { frame(fadeIn = 2000, stay = 2000, fadeOut = 0) { image(settings, IconModifier.align(IconAlign.TopRight)); row { image(class) } } } }`
in a 32 dp box. During the first two seconds the gear sits at the left and the class icon is
fully visible. Then the gear jumps to the right.

**Effect on Ruwel.** Ruwel draws fades as the platform does, so its animations match Jewel's.
Unit tests in `rune-intui/src/ruwel/icons/layers.rs` and `rune-intui/src/ruwel/icons.rs` cover
both effects.

### SVG patcher: the IDE's Swing side does not patch the root `<svg>` element, and Jewel does

- **Status:** open, not reported upstream yet. Jewel and the IntelliJ Platform's Swing frontend disagree; which one is right is not documented.
- **Found:** 2026-11-08, while working on #56 (part of #11)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `pushRootElement` in `platform/util/ui/src/com/intellij/ui/svg/JSvgDocumentFactory.kt` reads the root's attributes with `attributeMutator = null`, so the colour patcher sees only the root's descendants. Jewel's `DefaultSvgPatcher.patch` in `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeImageResourceProvider.kt` starts at `document.documentElement`, the root.
- **Certainty:** measured. We drew the cells through the platform's own SVG loader with the oracle's `renderJsvg` task, and `rune-intui/tests/jsvg_patched.rs` checks the result.

**What happens.** A patch that changes an attribute of the root `<svg>` element works in Jewel and
does nothing in the IDE's Swing side. Most new-UI icons set `fill="none"` on the root, so
`remove("fill")` alone shows the difference: Jewel removes it from the root and from the path, and
the path is drawn in SVG's default black. The IDE removes it from the path only, the path inherits
the root's `none`, and nothing is drawn.

**What should happen.** Both frontends should patch the same elements, so that an icon patched for
a plugin looks the same in Swing and in Compose. The Swing loader's comment says it skips the root
to keep an older contract, so it may be Jewel that should change.

**How we found it.** We read the Swing loader to learn how it hands attributes to a patcher, and
saw that it skips the root. To confirm it, we drew `settings.svg` with a plain `remove("fill")`
through that loader. Both the light and the dark file came out empty.

**Minimal repro.** Run `./gradlew renderJsvg` in `jewel-oracle`. The file
`out/jsvg/light_remove_only_2x.png` is empty, while a Jewel `Icon` with the same patch draws a
black gear.

**Effect on Ruwel.** Ruwel follows Jewel, the parity oracle, and patches the root. The five patched
cells of the icons fixture do not depend on the root, so Ruwel matches the Swing side on all of
them. `jsvg_patched.rs` asserts the `remove_only` difference, so a change on either side shows up.
