# Lists, trees and tables

This page covers Ruwel's ports of the components in epic #9: what each one draws, how it is used,
and how it is tested against Jewel. It grows as the epic's sub-issues land.

## Selectable lists

A selectable list shows rows that the user selects with the pointer and the keyboard. Ruwel's
`selectable_lazy_column` is Jewel's `SelectableLazyColumn`, with its rows drawn as Jewel's
`SimpleListItem`:

```rust
let access = ListAccess { get: |s: &App| &s.files, get_mut: |s: &mut App| &mut s.files };
col().w(220.0).h(240.0).child(selectable_lazy_column(s, t, "files", access))
```

The app keeps each list's state in a `SelectableList`: its rows (`ListItem`, with a key, a text, and
whether it can be selected), its `SelectionMode` (`Single` or `Multiple`), its selection, and what
the list last reported about itself. `SelectableList::selected_keys` gives the selected rows in list
order. The caller sizes the list, and its rows scroll inside it.

The rows are built with Rune's `El::virtual_rows`, so a commit builds only the rows around the
viewport, however long the list is. A unit test checks a list of 10,000 rows.

### What a list draws

Each row is `globalMetrics.rowHeight` tall, 24 points, with one line of text that ends in an
ellipsis when it doesn't fit. Its style is `theme.simple_list_item`, which follows Jewel's
`IntUiSimpleListItemStyling`. A selected row fills a rectangle with 4-point corners inside 7 points
of padding at its sides and 1 point above and below. The fill is gray 11 (`#DFE1E5`) while the list
doesn't have focus, and blue 11 (`#D4E2FF`) while it does. In the dark theme the fills are gray 2 and
blue 2. A row that isn't selected draws no background.

![Two selectable lists in the showcase: a long list with three files selected, and a short list with one branch selected](img/lists.png)

### How a list is used

The rules follow jewel-foundation at the version the oracle runs, quirks included. The selection
model lives in `rune-intui/src/ruwel/list_selection.rs`, with the Jewel file and line for each rule.

**Focus.** The list takes focus, without an outline, and its rows are not Tab stops. When Tab brings
focus to a list with nothing selected, its first row that can be selected becomes the anchor, and
no row is selected until a key or a press acts. When focus comes another way, as with a press, the
list selects that first row. Jewel behaves this way on screen because a Tab on macOS also sends a
typed tab character after the press that moved focus: Jewel's key handler lets only the Tab key
itself through, so the character sets the anchor, and the effect that would select the first row
then finds an anchor and does nothing. This is deduced from the order of the events and seen in the
on-screen oracle; a Tab from a real keyboard is not verified yet.

**Pointer.** A press acts when the pointer goes down. A plain press selects only the pressed row,
which becomes the anchor. While ⌘ is held on macOS, or Ctrl on other systems, a press adds the row
to the selection or takes it out. While Shift is held, a press adds every row from the anchor to the
pressed one, and it never takes a row out. While Shift and Ctrl are both held, a press does nothing. A press on a row that can't be selected
does nothing either, since Jewel gives such a row no pointer handler. In a single-selection list,
every press selects only the pressed row.

**Keys.** Keys act when they go down. Up and Down select the row before or after the anchor, and
Home and End select the first or the last row. In a multiple-selection list, the same keys with
Shift add rows to the selection instead of replacing it. Page Up and Page Down select the row one
page away, where a page is the number of rows that show, partly shown rows included, and with Shift
they add the rows in between. Ctrl+A, or ⌘A on macOS, selects every row. The page keys and select
all work in multiple-selection lists only.

Every rule skips rows that can't be selected, except Page Up and Page Down, which land on the row a
page away whatever it is, as Jewel's do.

**The anchor.** After the selection changes, an anchor that is no longer selected moves to the
first selected row, in the order the rows were selected. The same happens when the app changes the
rows or the selection, with the first selected row that is still in the list. Shift+Page Down, for example, leaves its
target out of the selection, so the anchor goes back to where the extension started.

**Scrolling.** After a key, the list scrolls only when the anchor moves out of the rows that show,
not counting the top 2 rows and the bottom 4 rows. A list that shows 5 rows or fewer therefore never
scrolls by key, as in Jewel. The list keeps every scrolling key it receives, so the viewport never
scrolls on a key that the list's rules ignore.

### Where Ruwel differs from Jewel

When the rows change and none of the selected rows is left, Jewel leaves the anchor where it was,
even past the end of a list that got shorter, where its key actions would then index out of bounds.
Ruwel drops that anchor instead, and the next key starts from the first row.

Ruwel follows Jewel as it behaves on screen. The headless oracle's test input sends no typed
character with a Tab, so there the list selects its first row on Tab. The parity check allows that
difference at the two Tab steps of the keyboard scenario, and the headless pixel check of the
`multi_focused` snap differs for the same reason.

Jewel's `LazyColumn` composes only the rows that show. Rune's `virtual_rows` also mounts rows up to
two viewports beyond, so Ruwel's accessibility tree has rows that Jewel's doesn't. The parity check
allows exactly those rows in its fixture. Whether lists should expose rows out of view is #14.

### How lists are tested

The `selectable_lists` parity fixture has, in a light block and a dark block, a multiple-selection
list of 40 rows, 168 points tall so that 7 rows show, whose rows 5 and 9 can't be selected, and a
single-selection list of 10 rows. The parity run compares the trees, the pixels and the behaviour
with Jewel's.

Its `keyboard` scenario focuses the first list with Tab and moves through it with the arrows, Home,
End and the page keys. It then uses the Shift forms of those keys and ⌘A, and moves to the second
list with Tab. Its `pointer` scenario presses rows with no modifier, with Shift, with ⌘, and with
Shift and Ctrl, in both lists and both themes. After every step, both scenarios compare each list's selection, anchor and first visible row, and
the focus.

The theme comparison checks `theme.simple_list_item` against Jewel's styling dump. Unit tests in
`rune-intui/src/ruwel/list_selection.rs` check every selection rule in both modes, including the
quirks. Unit tests in `rune-intui/src/ruwel/selectable_list.rs` check focus, presses with modifier
keys, the scrolling margins and the virtual rows.

The showcase's Lists page has a list of 500 rows that selects many, and a list that selects one.
