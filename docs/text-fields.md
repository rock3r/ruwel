# Text fields

This page covers Ruwel's single-line text field, Jewel's `TextField`. It is drawn by
`rune-intui/src/ruwel/text_field.rs` and styled by `theme.text_field`. The text field menu is on
[context-menus.md](context-menus.md#text-fields).

## Text fields

A text field is a bordered box with one line of text. It has the focus outline over its border
while it has the focus.

![The showcase's Text fields page in the light theme: an empty field with the placeholder Your name, a disabled field, a read-only field, an email field with the red error outline and a field with the yellow warning outline, each with a caption below it](img/text-fields.png)

Build a field with `TextField`, then draw it with `view`:

```rust
use ruwel::{Outline, TextField};

TextField::new(format!("email_{row}"))
    .placeholder("Email")
    .outline(if s.rows[row].email.text.contains('@') { Outline::None } else { Outline::Error })
    .on_edit(move |s: &mut App| &mut s.rows[row].email)
    .view(t, &s.rows[row].email)
```

- `TextField::new` takes the key as a `String`, so rows built from app data need no
  `&'static str`.
- `on_edit` binds the field to its `TextEdit` in the state. The closure can capture, for example
  a row index.
- `placeholder` is the text shown, in Jewel's placeholder colour, while the field is empty.
- `enabled(false)` greys the field out. It takes no focus and no input, and, as in Jewel, it has
  no background of its own: the panel shows through.
- `read_only(true)` is Jewel's `readOnly`. The field takes the focus, and its text can be
  selected and copied, but not changed. It keeps the normal colours and shows no caret.
- `outline` is Jewel's `Outline`: `None`, `Warning` or `Error`.

`text_field` and `text_field_with_menu` are the older forms. Their keys and placeholders are
`&'static str` and their binding is a `fn` pointer. They stay as thin wrappers, so existing code
keeps working.

### What the outlines draw

`Outline::Error` and `Outline::Warning` are validation outlines. As in Jewel's `InputField`, a
validation outline takes the place of both the border and the focus outline. It is
`globalMetrics.outlineWidth` wide (2 points), centred on the field's edge.

| Outline | Unfocused | Focused |
|---|---|---|
| `None` | the border | the border, with the focus outline over it |
| `Error` | `outlines.error` | `outlines.focusedError` |
| `Warning` | `outlines.warning` | `outlines.focusedWarning` |

The colours come from Jewel's `GlobalColors.outlines`, in `theme/global.rs`.

### How a read-only field works

Rune has no read-only text input: an input without an edit binding takes no focus and keeps no
selection. So a read-only Ruwel field keeps its binding, for the focus, the caret position and the
selection. Ruwel undoes any change to its text as it happens (`on_input_change`), and a paste never
reaches it (`on_input_paste`). The field is also marked read-only in the accessibility tree.

### How text fields are tested

The `text_fields` fixture (`rune-intui/src/fixtures/text_fields.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/TextFieldsFixture.kt` on Jewel's side) has a light block
and a dark block. Each block has six fields:

- a field with text;
- an empty field with a placeholder;
- a disabled field;
- a read-only field;
- a field with the error outline;
- a field with the warning outline.

The scenarios in `scenarios/text_fields/` check these, with on-screen images of each step that
has a `snap`:

- `focus` tabs through every field. The disabled field takes no focus, and the read-only field
  takes it. Each focused field, outlined or not, is captured.
- `read_only` presses Backspace in the read-only field, and its text stays the same. Select All
  still selects the text.
- `edit` deletes with Backspace in a field with text and in the error field, and checks that a
  click on the disabled field neither focuses it nor lets it take keys. The scenarios use no letter
  keys: the oracle's key step sends a key, not typed text.

The unit tests in `text_field.rs` check that a captured binding edits its own row and that a
read-only field takes the focus and moves its selection but keeps its text.
