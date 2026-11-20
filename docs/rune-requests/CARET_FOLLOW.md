# Request: keep the caret in view after a handled key and on focus

Draft of a request to Rune, written for Ruwel's text area (#452). It is not filed. The patch
`rune-caret-follow.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes the
patch.

## Goal

A field in a scroll viewport keeps its caret in view in two more cases:

- When the app edits the field's model from the field's own key handler. Ruwel's text area does:
  Jewel's text area breaks the line on Return and types a tab on Tab, where Rune's multi-line field
  submits on Return and moves the focus on Tab, so the area takes those keys in
  `El::on_input_key` and inserts the text itself.
- When the field gains the focus. Compose's text field brings its cursor into view when it is
  focused, so Tab into a scrolled Jewel text area shows where its caret is.

## The gap, read in source and measured at Rune `ba5e7c80` with the earlier patches

Rune follows the caret only after the edits it runs itself: `with_focused_state` sets
`caret_follow`, and the frame then scrolls the caret's viewport to it (`runtime/selection/caret.rs`,
`follow_caret`).

- `runtime/input/keys.rs` asks the focused input's key handler first, and returns as soon as the
  handler takes the key, before anything sets `caret_follow`. A handler that inserts a line break at
  the bottom of a scrolled field leaves the new line, and the caret on it, below the viewport.
- `runtime/input/focus.rs` (`set_focus`) moves the focus without setting it. A field whose caret is
  out of view stays scrolled where it was when it gains the focus.

## Request

Set `caret_follow` when the input's key handler takes the key, and when the focus moves to an input,
as the prototype does. Following a caret that is already in view leaves the viewport where it is.

## Evidence

`crates/rune/src/runtime/caret_follow_tests.rs`, three tests, all passing with the patch:

| Test | What it shows |
| --- | --- |
| `a_line_break_the_key_handler_types_keeps_the_caret_in_view` | A field of forty lines in a 160 point viewport, scrolled to its end. Return, which its key handler turns into a line break, leaves the caret's bottom at 180, below the viewport's 160, without the patch; with it, the caret is in view. |
| `a_line_break_rune_types_keeps_the_caret_in_view` | The same break pasted, which Rune runs itself, keeps the caret in view without the patch too. |
| `a_field_that_gains_the_focus_shows_its_caret` | The same field, unfocused, with its caret at the end and its viewport at the top. Tab focuses it: the caret's bottom is at 800 without the patch, and in view with it. |

Run them with `cargo test -p rune --lib caret_follow` in `vendor/rune` after `./setup.sh`.
