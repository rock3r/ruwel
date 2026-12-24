# Let an app set how round a selection's highlight is

Draft of an issue for Rune, for #425. Not filed. The prototype is `rune-selection-radius.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue.

**Version:** `dev` at `080b6271`.

The highlight of selected text has corners of 2 points, in a text field and in an `El::selectable` text. The number is in the code that paints it, so an app can't change it. Text in many native toolkits and in browsers has a highlight with square corners. An app that has to look like one of them differs on every selected line.

## Where it is

`2.0 * s * k` is in four places:

- `push_selection` and `push_field_selection` in `rune-runtime/src/runtime/selection/selectable/runs.rs`
- the positioned text in `rune-runtime/src/runtime/selection/positioned.rs`
- `emit_snapshot_selection_boxes` in `rune-runtime-paint/src/runtime/paint/build/snapshot/text/field.rs`, for snapshots

## Request

A radius in `SelectionStyle`, which already holds the highlight's colours. For example, `SelectionStyle::new(highlight).radius(0.0)`. It is 2 points unless an app sets it, so nothing changes for an app that doesn't.
