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
    .view(s, t, &s.rows[row].email)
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
- `on_change(|s, text, tx| …)` is called once after each edit by the user that changes the text,
  with the new text. The app's own changes to the `TextEdit` don't call it. A Compose app observes
  `state.text` instead. To run a search when the typing pauses, give the text to a `rune::Latest`
  with a `debounce`.
- `outline` is Jewel's `Outline`: `None`, `Warning` or `Error`.
- `on_submit` is Jewel's `onKeyboardAction`: it is called when Return is pressed in the focused
  field. Without it, Return presses the window's default button, as in every Rune field. In Jewel,
  Compose calls `onKeyboardAction` on Return only when the field's `keyboardOptions` ask for an IME
  action other than `Default`, such as `ImeAction.Done`; Ruwel needs no such option.
- `on_key_preview` sees each key of the focused field before the field's editor does, and before
  the window's `on_key` and a modal dialog's key handler. It returns true to take the key. Use it
  for keys a form needs inside a dialog, such as Escape to clear the field. Clear it with
  `TextEdit::clear`: a new `TextEdit` in its place loses the focus.
- `on_paste(|s, content, tx| …)` sees what the user pastes before the field does, also images and
  files, which the field itself cannot take. It returns true to take the paste. Return false for
  text, so that the field pastes it as always.
- `label` names the text for a screen reader. Without it, the name is the placeholder, after the
  texts of the slots. It stays when there is text in the field. In Jewel the placeholder leaves the
  name with the first character, and then a field may have no name at all. Give a field with no
  placeholder a `label`. Call it before `view`: a `label` on what `view` returns is lost, because a
  screen reader does not get the box around the text.
- A screen reader gets the field as one element: the text, with its name, its value and its state.
  The buttons in a slot are elements of their own. The place that it gets is the text's, without the
  border and the padding. A text area is one element too, in the scroll area that scrolls it.
- On macOS a field has no `AXIdentifier`, because its key is on the box. A program that looks for a
  field from outside the app can find it by its name. The buttons in a field have theirs.

A disabled field calls none of these hooks.

`text_field` and `text_field_with_menu` are the older forms. Their keys and placeholders are
`&'static str`. Their binding may be a closure that captures what it needs, such as the row the
field is in, as the builder's `on_edit` may. They stay as thin wrappers, so existing code keeps
working.

### Text field slots: leading and trailing content

`leading` and `trailing` are Jewel's `leadingIcon` and `trailingIcon`. Each takes an `El`, such as
a search icon, a clear button, a reveal toggle or a unit label.

![Two text fields in the light and the dark theme: an empty search field with a magnifier icon before the placeholder Search, and a field holding 12 with the unit px at its end](img/text-field-slots.png)

```rust
TextField::new("width")
    .trailing_text("px", 8.0)
    .on_edit(|s: &mut App| &mut s.width)
    .view(s, t, &s.width)
```

`leading_text` and `trailing_text` draw a text in the field's style, `gap` points from the field's
text. In Jewel a `Text` in a slot joins the field's semantics, so these texts are part of the
field's accessible name, before the placeholder; content given to `leading` or `trailing` is not.

As in Jewel, Tab reaches a control in a slot after the text, also one in the leading slot.

As in Jewel's decoration box, the leading content sits at the field's start and the trailing
content at its end, both centred on the field's height. The text takes the width between them.
Jewel adds no space between the content and the text, so content given to `leading` or
`trailing` brings its own padding.

A press on a slot focuses the field, as in Jewel, where the slots are inside the text field. A slot
whose content takes the press itself, such as a clear button, keeps it.

A disabled field doesn't disable its slots' content. Only the field reads as disabled in the
accessibility tree, as Compose's semantics mark only the field, so a button in a slot stays enabled
and usable. Give the button `enabled(false)` yourself when it should follow the field.

### Search text fields

`SearchTextField` (`ruwel::search_text_field`) is Jewel's `SearchTextField`: a text field for a
search, with the search icon before the text and a clear button after it while it holds text.

![Search text fields in the light and the dark theme: an empty field with the placeholder Search, a field holding Query with its clear button, a field with the history icon, a field in the error style, a disabled field and a decorated field with a border](img/search-text-fields.png)

```rust
const SEARCH: SearchKeys = SearchKeys { field: "search", clear: "search.clear", history: "search.search_history" };

SearchTextField::new(SEARCH)
    .history(!s.recent.is_empty())
    .history_open(s.show_recent)
    .on_edit(|s: &mut App| &mut s.query)
    .on_show_history(|s: &mut App, _| s.show_recent = true)
    .on_hide_history(|s: &mut App, _| s.show_recent = false)
    .view(s, t, icons, scale, &s.query)
```

`SearchTextField` and `SearchKeys` are also at the crate root, as `TextField` is.

It works as Jewel 0.43's does:

- It is undecorated by default, as Jewel's is: no background, border or focus outline, and the
  icons sit at its edges. `decorated(true)` draws the text field's box around it.
- The clear button empties the field, and hides with the text. `on_change` is called then too, as
  for an edit, and after it `on_clear`. The clear button of a disabled field stays enabled, as Jewel's does: it takes
  the focus, the pointer and assistive technology's press, and the accessibility tree reads it as
  enabled while the field reads as disabled (#669).
- Escape never clears the field. The field takes Escape only while the app's history popup is open
  (`history_open(true)`): it calls `on_hide_history`, as Escape closes Jewel's popup. Otherwise
  Escape goes on:
  - inside a Ruwel popup, such as a command palette, the popup gets it and closes;
  - outside a popup, the field keeps it, with its text and its focus, as Compose's text field does.
    Rune's input would give up the focus on Escape, and nothing in Ruwel takes the key after the
    field. To act on this Escape, use `on_fallback_key`.

  Build the field inside the popup's content closure, so that Ruwel knows it is in the popup.
- `on_fallback_key` is Jewel's `fallbackKeyEventHandler`. It sees each key after the field's own
  search keys (Alt+Down, and Escape while the history is open) and before the field edits the
  text. It returns true to take the key. Use it to move through a list of results with Up, Down
  and Enter while the field keeps the focus.
- `error(true)` draws the text and the caret in the search style's error colour, as when nothing
  matches.
- With `history(true)`, the search icon is the history button. A click on it, or Alt+Down in the
  field, calls `on_show_history`. Ruwel doesn't draw the history popup yet, since it needs native
  popups (#389), so the app decides what showing the history means.
- Tab reaches the text before the history button and the clear button, as Compose focuses a text
  field before the content of its decoration box.

The keys of the buttons are the app's, in `SearchKeys`: a key is an element's identity in Rune and
must be unique in a frame, so derive them from the field's key, as above (#494). Jewel tags every
clear button `Jewel.Search.Clear`; the oracle's fixture gives each one a derived key instead.

The speed search's input and the inspector's filter use the same parts: the inspector's filter is
a decorated `SearchTextField`, and the speed search draws its input with the search field's icon
slot and colours, since its text is the speed search's own state rather than a `TextEdit`.

### Text areas

`TextArea` is Jewel's `TextArea`: a field of several lines, in `theme.text_area`'s style, which has
the text field's colours and a content padding of 5 by 4 points.

![Three text areas in the light and the dark theme: one with the two lines First line and Second, an empty one with the placeholder Notes, and one holding Too short with the red error outline; below them, one that scrolls and one whose long word breaks where the line ends](img/text-areas.png)

```rust
const NOTES: ScrollKeys = ScrollKeys { container: "notes", content: "notes_content", scrollbar: "notes_scrollbar" };

TextArea::new(NOTES)
    .placeholder("Notes")
    .on_edit(|s: &mut App| &mut s.notes)
    .view(s, cx, t, &s.notes)
    .h(72.0)
```

It takes the options a `TextField` does except the leading and trailing content and the submit
hook. Its lines are spaced as Compose spaces wrapped text (`ruwel::wrapping`), at the scale `cx`
gives: Rune spaces every line by one line height, while Skia rounds each line on its own. As in
Jewel, Return and Shift+Return break the line, and Tab types a tab, while Shift+Tab moves the focus
on. Rune's own multi-line field would submit on Return, so the area takes Return and Tab itself,
after the app's key preview.

A double-click selects the word, without the space after it, on every system. Windows apps often select
the space too, but Compose does not.

Home and End go to the ends of the caret's line, also where the text wraps, and leave a selection from
its start or its end. On macOS, with ⌘ or Shift they go to the ends of the whole text, and Shift selects
up to there, and with Ctrl or Alt they do nothing, as in Jewel. Where a line wraps at a space, Ruwel's
End goes after the space, and Jewel's before it (#869).

Give the area a height: its text starts at the top, inside the border and the padding.

Text taller than the area scrolls, as in Jewel's `TextAreaScrollableContainer`. The area is a
scrollable container (`ruwel::scrollable_container`): the app keeps its offset in its `Scrolls`
(`HasScrolls`), and the area takes `ScrollKeys`, with `&'static str` keys, as every scrollable
container does until #441 lets them be owned. The scrollbar is the system's, as Jewel's
`JewelTheme.scrollbarStyle` is, unless `.scrollbar(style)` gives one, and it keeps 1 point from the
area's edges. The text scrolls inside the border and the content padding, which stay still, as
Jewel's text field scrolls inside its decoration: the caret is kept in view of that padded box. While the text can scroll, its end keeps room for the scrollbar,
Jewel's `scrollbarContentSafePadding`: none for macOS's always visible scrollbar, which takes room
of its own, and the expanded track for one that shows while scrolling. The wheel scrolls the area,
and the caret stays in view as it moves, as the text changes and when the area takes the focus.
Rune keeps it in view after Return and Tab, which the area types itself, and the area asks Rune to
bring it into view when it takes the focus (`El::reveal_caret_on_focus`).

A disabled area scrolls too, so that a long text in it can be read: for a screen reader, as Jewel's
does, and on purpose also with the wheel, which Jewel's does not (#1043).

The `text_areas` fixture (`rune-intui/parity/src/fixtures/text_areas.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/TextAreasFixture.kt`) has an area with two lines, an empty
one with a placeholder and one with the error outline, in both themes, and a light area with eight
lines, more than fit, under macOS's always visible scrollbar. Its `edit` scenario breaks a line
with Return and with Shift+Return, types a tab, and leaves the area with Shift+Tab. Its `scroll`
scenario scrolls the long area with the wheel, moves the caret past its bottom with Down, and adds
a line with Return at the end. Its `home_end` scenario presses Home and End on a line that isn't the
last one, with and without Shift, and in the word that wraps. Its `scrollbar` scenario clicks the scrollbar, which focuses the
area.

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

### What the pointer changes

A field and an area take their background, border, text and caret colours from their state, as Jewel's `InputField` does. The
order is disabled, pressed, hovered, focused, normal. In the built-in themes, the hovered and pressed colours are the normal
ones. An app's own theme can change them, for example `theme.text_field.colors.border_hovered`.

- **Hovered:** the pointer is over any part of the field, also over a button in it or over the area's scrollbar.
- **Pressed:** the main button went down on the field, or on a slot whose content doesn't take the press. When the field has text,
  the press ends as soon as the pointer moves, because a selection begins.
- A read-only field has these colours too. A disabled field always has the disabled ones.
- A press on an area's scrollbar focuses the area, and its caret stays where it is.

`Ix::field_hovered` and `Ix::field_pressed` keep this state. `Ix::hovered` holds one control, and a button in a field is hovered
together with the field.

Three things differ from Jewel:

- Rune tells an element nothing about a drag outside it. So a field stays hovered until the button comes up, and an empty field
  stays pressed too. In Jewel both end as the pointer leaves.
- A press on the thumb of an area's scrollbar shows the area as pressed until the pointer moves. In Jewel only a press on the track
  does.
- In Jewel, a press on an area's scrollbar also moves the caret to the line beside the pointer, and a click on
  its thumb scrolls back to the caret. This is a bug in Jewel (`docs/JEWEL_FINDINGS.md`).

Both sides were measured without a window, on macOS.

### How a read-only field works

A read-only field is Rune's read-only input, `El::read_only(true)`. The
input keeps its edit binding, so it takes the focus and its caret and selection move, while no key,
paste, cut, undo, input method or assistive technology changes its text. Rune's own field menu greys
Cut and Paste out, and the accessibility tree reports the field read-only. An input with no binding
is read-only too, but takes no focus, which is why a read-only field keeps its binding.

### How text fields are tested

The `text_fields` fixture (`rune-intui/parity/src/fixtures/text_fields.rs`, and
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
- `submit` presses Return in the two fields with a submit hook and in one without. Each press in a
  field with a hook calls it once, and the text and the focus stay as they are.
- `edit` deletes with Backspace in a field with text and in the error field, and checks that a
  click on the disabled field neither focuses it nor lets it take keys. The scenarios use no letter
  keys: the oracle's key step sends a key, not typed text.

The `search_text_fields` fixture (`rune-intui/parity/src/fixtures/search_text_fields.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/SearchTextFieldsFixture.kt`) has six search fields in each
theme: empty, with text, with a history, in the error style, disabled and decorated. Its scenarios
check that Escape keeps the text, that the clear button empties a field (a disabled one too), and
that Tab reaches each field's text before its buttons.

The `text_field_slots` fixture (`rune-intui/parity/src/fixtures/text_field_slots.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/TextFieldSlotsFixture.kt`) has a search field with a leading
icon and a field with a trailing unit, in both themes. Its `slots` scenario clicks the icon and the
unit, and each click focuses its field.

The unit tests in `text_field.rs` check that a captured binding edits its own row, that a
read-only field takes the focus and moves its selection but keeps its text, and that the key
preview takes only the keys it returns true for.
