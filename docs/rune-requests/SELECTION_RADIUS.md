# Let an app set how round a selection's highlight is

Not needed any more: Rune 7300e6c9 has `SelectionStyle::radius`, for
[anomalyco/rune#13795](https://github.com/anomalyco/rune/issues/13795). The prototype,
`rune-selection-radius.patch`, was removed on 2026-12-31 (see [RUNE_PATCHES.md](../RUNE_PATCHES.md)).

The text below is the draft of the issue, for #425.

**Version:** `dev` at `080b6271`.

The highlight of selected text has corners of 2 points, in a text field and in an `El::selectable` text. The number is in the code that paints it, so an app can't change it. Text in many native toolkits and in browsers has a highlight with square corners. An app that has to look like one of them differs on every selected line.

## Where it is

`2.0 * s * k` is in four places:

- `push_selection` and `push_field_selection` in `rune-runtime/src/runtime/selection/selectable/runs.rs`
- the positioned text in `rune-runtime/src/runtime/selection/positioned.rs`
- `emit_snapshot_selection_boxes` in `rune-runtime-paint/src/runtime/paint/build/snapshot/text/field.rs`, for snapshots

## Request

A radius in `SelectionStyle`, which already holds the highlight's colours. For example, `SelectionStyle::new(highlight).radius(0.0)`. It is 2 points unless an app sets it, so nothing changes for an app that doesn't.
