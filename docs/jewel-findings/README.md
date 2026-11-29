# Jewel findings: reproduction output

Each file here is what one reproduction of an entry in `docs/JEWEL_FINDINGS.md` measured. They are
written by `./gradlew findingsTest` in `jewel-oracle/` (the tests are in `jewel-oracle/src/findings/`
and `jewel-oracle/src/unaligned/`), except `03-path-filters-callers.txt`, a one-off scan of the IDE
distribution, the Swing side of 38 (`38-first-key-swing.txt`, written by `38-first-key-swing.java`),
and the three on-screen files (02, 16 and 17). Those come from the on-screen probes
`./gradlew fullscreenEvidence` and `./gradlew rasterEvidence` in `jewel-oracle/`, which open real
windows; their crops are in `img/`. Run the task again to refresh them, and commit them with the change that moved them.

| File | Finding |
| --- | --- |
| `02-fullscreen-controls.txt` | macOS full screen: the in-bar window buttons keep the old colour (on screen) |
| `03-path-filters.txt`, `03-path-filters-callers.txt` | SVG patcher: path filters are never applied |
| `04-set-is-add.txt` | SVG patcher: `set` is recorded as `add` |
| `08-coroutines.txt`, `08-coroutines-aligned.txt` | New-API icons crash on dispose: two coroutines libraries |
| `13-standalone-defaults.txt` | Int UI standalone defaults that differ from the IDE theme |
| `15-dark-outlined-background.txt` | Dark outlined button background differs from the IDE theme |
| `16-focus-ring-software.txt` | Focus ring corners gain extra pixels under the software rasteriser (on screen) |
| `17-radio-glyph-asymmetry.txt` | Radio glyphs are not symmetric top to bottom: the software rasteriser (on screen) |
| `18-fill-area.txt` | Icon layout: fill area shrinks the icon |
| `19-tint.txt` | Icon tint: Jewel and the Swing renderer paint different colours |
| `20-scaled-layout.txt` | Icon layers: a scaled row or column moves its children by their unscaled size |
| `21-shape-scale.txt` | Icon shapes: a shape's scale changes its space but not its size |
| `22-image-cutout.txt` | Icon shapes: an image ignores its cutout margin |
| `23-fade.txt` | Icon animation: a fading frame loses its slot and its nested layers lose the fade |
| `24-root-patching.txt` | SVG patcher: the Swing side does not patch the root `<svg>`, and Jewel does |
| `26-highlight-pixels.txt` | The indeterminate progress bar's highlight is 140 pixels wide on every display |
| `27-split-hold-loop.txt` | A split layout never gets idle while its divider is held at a pane minimum (Jewel 0.43 on Compose 1.13) |
| `28-submenu-path.txt` | A submenu closes when the pointer crosses another item on the way to it |
| `29-slider-hover.txt` | The light slider's thumb border gets fainter on hover |
| `30-list-anchor.txt` | A selectable list's key actions can index past the end after its rows change |
| `31-short-hex.txt` | Icon palette by colour: short hex colours read each digit as a whole channel |
| `32-tree-icon-color.txt` | Icon palette: the `Tree.iconColor` key itself is never applied |
| `33-hex-keys.txt` | Icon palette: keys written as colours are accepted but never applied |
| `34-icon-variants.txt` | New-API icons: no @2x or size variants, and a missing dark file fails |
| `35-title-bar-swap.txt` | Title bar icon buttons swap the hovered and pressed backgrounds |
| `36-dark-title-bar.txt` | Dark title bar icon buttons use the light palette |
| `37-editor-line-height.txt` | The editor line height is computed from Inter, not JetBrains Mono |
| `38-first-key.txt`, `38-first-key-swing.txt` | Focusing a selectable list with Tab: the first key differs from a Swing `JList` |
| `border-break-expand-crash.txt` | `BorderWithAlignmentNode`: a generic outline with `expand` throws `NotImplementedError` |
| `border-break-alpha.txt` | `BorderWithAlignmentNode`: a semi-transparent `Outside` border on a generic outline is drawn at alpha squared |
| `border-break-stale-cache.txt` | `BorderWithAlignmentNode`: a wider `Outside` border on a generic outline is cut off by a stale bitmap cache |
| `border-break-width-clamp.txt` | `BorderWithAlignmentNode`: `Center` and `Outside` widths are clamped to half the element |
| `border-break-zero-radius.txt` | `BorderWithAlignmentNode`: `Outside` rounds a zero-radius corner, and `Inside` and `Center` with `expand` differ from `RectangleShape` |
| `border-break-fractional-width.txt` | `BorderWithAlignmentNode`: the same `width` gives a different thickness for each alignment |
| `border-break-gradient.txt` | `BorderWithAlignmentNode`: a gradient on a generic outline is sized to the offscreen bitmap |
| `border-break-resample.txt` | `BorderWithAlignmentNode`: `Outside` on a generic path is smeared at fractional densities |
| `border-break-open-path.txt` | `BorderWithAlignmentNode`: how each alignment draws an open path (a measurement, not a bug) |
| `border-break-spike.txt` | `BorderWithAlignmentNode`: `Outside` cuts a spike's miter tip, because the bitmap is sized to the path bounds plus the border |
| `border-break-mixed-radii.txt` | Prototype: mixed radii against an exact ring (Jewel's `Inside` is exact; the prototype matches the ring) |
| `border-proto-bugs.txt` | Prototype without the offscreen bitmap: Jewel's border cases, one line per bug |
| `border-proto-parity.txt` | Prototype against Jewel where Jewel is right (rectangles, rounded rectangles, circles, mixed radii, balloon) |
| `border-proto-gotit.txt` | Prototype: the Got It balloon's `Inside` border does not bleed |
| `border-proto-cost.txt` | Prototype: rough repaint and width-change cost, against Jewel and a baseline with no border |

The numbers are the finding numbers in #147's reviews, counted from the top of
`docs/JEWEL_FINDINGS.md` as it was before the review (the old finding 14 has since been removed).
Files 28 to 37 came later (2026-11-29): they number the findings that were only read in source until then, in the order
of `docs/JEWEL_FINDINGS.md`. File 38 came with the review decisions of the same day. The `border-break-*` files (also 2026-11-29) measure the border modifier; their images are `img/border_*.png`.

`38-first-key-swing.java` is a plain Java program, not part of the Gradle build. Run it from the
repository root with any JDK 11 or newer:
`java -Djava.awt.headless=true docs/jewel-findings/38-first-key-swing.java > docs/jewel-findings/38-first-key-swing.txt`.
