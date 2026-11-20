# Request: a read-only text field

Draft of a request to Rune, written for Ruwel's text field (#444). It is not filed. The patch
`rune-read-only-input.patch` prototypes it, and [RUNE_PATCHES.md](../RUNE_PATCHES.md) describes
the patch.

## Goal

A text field whose text can't be changed, but which otherwise behaves as a field: it takes the
focus from Tab and from a press, shows its caret position, and its text can be selected with the
keyboard and the pointer, copied and selected all. This is HTML's `readonly`, AppKit's
`isEditable = false` with `isSelectable = true`, and Compose's `readOnly`. Jewel's `TextField` has
`readOnly`, so Ruwel needs it to match Jewel.

## The gap, read in source and measured at Rune `ba5e7c80` with the earlier patches

At Rune `ba5e7c80`, a field is read-only only when it has no `on_edit` binding, and the binding is
also what makes it a field you can reach:

- Focus: a text input counts as focusable only with a binding (`runtime/input/focus.rs:109`, `:312`
  and `:321`).
- Selection, the caret and the field menu all read and write the bound `TextEdit`
  (`runtime/selection/click.rs:253`, `runtime/input/field_menu.rs:30`).
- The accessibility node is read-only exactly when there is no binding (`a11y/text.rs:187`).

So a field without a binding is skipped by Tab: in the test
`an_unbound_field_takes_no_focus`, Tab from the window goes to the next field, `g`, and never to
`f`. Its text can't be selected from the keyboard.

Before the patch, Ruwel's text field worked around this: a read-only field kept its binding, undid
any change to its text in `on_input_change`, and took every paste in `on_input_paste`. The
workaround had these limits, which the request removes (Ruwel's text field now uses
`El::input_read_only`):

- The change happens before it is undone, so `on_input_change` hears it, and so does anything else
  that reads the model in between.
- An input method composition opens in the field and shows its text until the commit is undone.
- Rune's field menu still offers Cut and Paste, and assistive technology is still offered
  `set-value` and `replace-selected-text`.

## Request

What the prototype has:

- `El::input_read_only(bool)`, on a `text_input`. The field keeps its `on_edit` binding.
- `with_focused_state` (`runtime/input/keys.rs`) runs each edit, so keys still move the caret and
  the selection and Copy still copies, and puts the model back when the edit changed anything but
  the caret and the selection: the text, a rich field's marks or blocks, or the history. The
  history isn't touched, so a later undo or redo brings nothing back. `on_input_change` hears
  nothing.
- A read-only field is not a paste target (`paste_target`), and an input method composition goes
  nowhere (`run_ime` in `runtime/input/app_ime.rs`).
- Rune's field menu greys out Cut and Paste.
- The accessibility node is read-only and offers `set-text-selection` but not `set-value` or
  `replace-selected-text`; `a11y/actions.rs` refuses those two for the field.

## Evidence

`crates/rune/src/runtime/read_only_input_tests.rs`, seven tests, all passing with the patch:

| Test | What it shows |
| --- | --- |
| `an_unbound_field_takes_no_focus` | The gap: Tab skips a field with no binding. |
| `a_read_only_field_takes_the_focus_and_moves_its_selection` | Tab focuses a read-only field; End then Shift+Left twice selects `5..7`. |
| `nothing_changes_a_read_only_fields_text` | Typing, Backspace, ⌘X, ⌘Z, ⇧⌘Z, a paste and an input method composition leave `Read me` as it was, open no composition, and call `on_input_change` 0 times. |
| `the_same_keys_change_an_editable_field` | Without the flag, typing and a paste give `Read mex!` and ⌘X cuts, so the test above fails without the patch. |
| `formatting_changes_nothing_in_a_read_only_rich_field` | ⌘B on a read-only rich field's whole text adds no mark, and the selection `0..7` stays. |
| `formatting_bolds_an_editable_rich_field` | The same ⌘B bolds an editable rich field, so the test above fails without the patch. |
| `assistive_technology_reads_a_read_only_field_and_can_select_but_not_set` | The node is `read-only` and offers `set-text-selection` only. |

Run them with `cargo test -p rune --lib read_only_input` in `vendor/rune` after `./setup.sh`.

## What it does not cover

- A multi-line field: the patch applies to every field, but only single-line fields are tested.
- Drag and drop of text into the field: Rune has no text drop into fields at `ba5e7c80`.
