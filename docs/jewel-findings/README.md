# Jewel findings: reproduction output

Each file here is what one reproduction of an entry in `docs/JEWEL_FINDINGS.md` measured. They are
written by `./gradlew findingsTest` in `jewel-oracle/` (the tests are in `jewel-oracle/src/findings/`
and `jewel-oracle/src/unaligned/`), except `03-path-filters-callers.txt`, a one-off scan of the IDE
distribution. Run the task again to refresh them, and commit them with the change that moved them.

| File | Finding |
| --- | --- |
| `03-path-filters.txt`, `03-path-filters-callers.txt` | SVG patcher: path filters are never applied |
| `04-set-is-add.txt` | SVG patcher: `set` is recorded as `add` |
| `08-coroutines.txt`, `08-coroutines-aligned.txt` | New-API icons crash on dispose: two coroutines libraries |
| `13-standalone-defaults.txt` | Int UI standalone defaults that differ from the IDE theme |
| `15-dark-outlined-background.txt` | Dark outlined button background differs from the IDE theme |
| `18-fill-area.txt` | Icon layout: fill area shrinks the icon |
| `19-tint.txt` | Icon tint: Jewel and the Swing renderer paint different colours |
| `20-scaled-layout.txt` | Icon layers: a scaled row or column moves its children by their unscaled size |
| `21-shape-scale.txt` | Icon shapes: a shape's scale changes its space but not its size |
| `22-image-cutout.txt` | Icon shapes: an image ignores its cutout margin |
| `23-fade.txt` | Icon animation: a fading frame loses its slot and its nested layers lose the fade |
| `24-root-patching.txt` | SVG patcher: the Swing side does not patch the root `<svg>`, and Jewel does |

The numbers are the finding numbers in #147's reviews, counted from the top of
`docs/JEWEL_FINDINGS.md` as it was before the review (the old finding 14 has since been removed).
