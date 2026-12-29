# Combo boxes

`ruwel::combo_box` is Jewel's base `ComboBox`: a field that opens a list in a popup drawn inside the
window. The list is a Jewel `PopupContainer`, placed by Jewel's own menu position provider, on
Ruwel's popup layer ([popups.md](popups.md)).

![The showcase's Combo boxes page in the light theme: a field showing Wednesday, with its list of weekdays open below it and Wednesday selected](img/combo-boxes.png)

![The same page in the dark theme](img/combo-boxes-dark.png)

## Using it

The field and its list are two elements, because the list has to sit at the window root, after
everything it covers:

```rust
const DAYS: ComboBoxProps<App> = ComboBoxProps::new("days", "days_popup", true, |s| s.days_open, |s, open| s.days_open = open, |s| s.day = (s.day + 1).min(6), |s| s.day = s.day.saturating_sub(1));

let field = combo_box(s, t, Some(&icons), scale, DAYS, DAY_NAMES[s.day]).w(160.0);
// ... later, at the window root:
if s.days_open { root = root.child(combo_box_popup(s, cx, t, DAYS, || day_rows(s, t))) }
```

`ComboBoxProps::new` takes `fn`s, in a `const`, or closures that capture what they need, such as the
row of a table the combo box is in, which keep it `Copy` when they capture only `Copy` values.

The app keeps whether the list is open, as Jewel's `PopupManager` does. A row that picks a value
sets it and closes the list itself. Give the field a width, as Jewel advises: without one it is as
wide as its label.

## What it does

Jewel's combo box asks for a popup that isn't focusable, so the field keeps the focus and the keys
while its list is open, and the content behind the list keeps its hover and its presses.

- **A press on the field** toggles the list, on the press, and focuses the field. A press that ends
  outside the field closes the list it opened.
- **Keys on the field:** Space toggles the list. Down opens it, or calls `on_arrow_down` while it is
  open. Up calls `on_arrow_up` while it is open. Escape closes it.
- **Losing the focus** closes the list: Tab, or a press on another focusable control, which still
  reaches that control.
- **A click inside the list** that no row takes closes it, as Jewel's `onClick` on the popup does.
- **A press outside the list** closes it, with any button, and still reaches what it lands on: a
  secondary or middle press anywhere outside, and a primary press on empty space, which keeps the
  focus on the field. The popup sees each press without taking it (`El::on_any_press`,
  rune-input-requests.patch). A press on the field is the field's own, which toggles the list, as
  Jewel turns its outside dismissal off while the field is hovered. Jewel reads that hover from the
  frame before, so a press in the same frame as a move off the field leaves its list open; Ruwel
  decides by where the press lands, which is what a person's press after a move does too (#490).
- **Placement:** below the field when the list fits there, or when there is at least as much room
  below as above; otherwise above it. The list is a native popup window ([popups.md](popups.md)), so
  "room" is the screen's, not the window's: near the window's bottom edge the list still opens below,
  past the window, as Jewel's native list does. It stays 6 points from the screen's top and bottom
  edges. It opens 2 points from the field and at least as wide as it.
- **The field takes no hover state,** as Jewel's doesn't: it tracks the pointer with its own
  `onHover`, not through the interaction source its colours read.

- **A height limit:** without a limit, the popup is as high as its content. `ComboBoxProps::with_max_popup_height`
  sets one, and the theme's `combo_box.metrics.max_popup_height` sets one for every combo box that has none of its own.
  Higher content scrolls, under Int UI's scrollbar, which takes no room ([#1005](https://github.com/rock3r/ruwel/issues/1005)).
  Jewel's default combo box cuts higher content off instead, and leaves the scrolling to the content. Jewel's scrolls
  only with `useIntrinsicPopupWidth`, which Ruwel follows here, so that no content is lost. The list combo box counts
  rows instead, as below. Jewel's popup draws Compose's plain scrollbar, which is hard to see on a dark popup
  ([finding](JEWEL_FINDINGS.md)).

![The showcase's third combo box: a list of a day's hours, cut at 120 points, with a scrollbar](img/combo-box-height.png)

## What it doesn't do yet

- **The editable combo box and the menu combo box,** which Jewel builds on the same base as the
  list combo box below.

## The list combo box

`ruwel::list_combo_box` is Jewel's `ListComboBox`: the same field and popup, with a list of items
in the popup. The app keeps a `ListComboState` (whether the list is open, the selected item and
the previewed one) and gives the items as a `&'static [&'static str]`:

![The showcase's list combo box in the light theme, its list of fruit open below it and Grape selected](img/list-combo-boxes.png)

![The same in the dark theme](img/list-combo-boxes-dark.png)

```rust
const FRUIT: ListComboBoxProps<App> = ListComboBoxProps::new("fruit", "fruit_popup", true, &["Apple", "Banana", "Cherry"], |s| &s.fruit, |s| &mut s.fruit);

let field = list_combo_box(s, t, Some(&icons), scale, FRUIT).w(160.0);
// ... later, at the window root:
if s.fruit.open { root = root.child(list_combo_box_popup(s, cx, t, FRUIT)) }
```

A combo box in each row of a table, such as the type of each column, keeps its state in that
row. Build its props in the view, with closures that capture the row's index; they are `Copy`,
as the props are:

```rust
const TYPE_KEYS: [(&str, &str); 3] = [("type_0", "type_0_popup"), ("type_1", "type_1_popup"), ("type_2", "type_2_popup")];
const TYPES: &[&str] = &["Text", "Number", "Date"];

for row in 0..3 {
    let p = ListComboBoxProps::new(TYPE_KEYS[row].0, TYPE_KEYS[row].1, true, TYPES,
        move |s: &App| &s.columns[row].kind, move |s: &mut App| &mut s.columns[row].kind);
    cells = cells.child(list_combo_box(s, t, Some(&icons), scale, p).w(120.0));
    if s.columns[row].kind.open { popups.push(list_combo_box_popup(s, cx, t, p)) }
}
```

What it adds to the base combo box:

- **Keys while the list is open:** Down and Up move the selection, from the previewed item when
  there is one, and stop at the ends. Home and End go to the first and the last item. Enter keeps
  the previewed or the selected item and closes the list. With the list closed, Down opens it
  without changing the selection, as the base combo box's field does.
- **The pointer:** moving the pointer over an item previews it, drawn selected while the selection
  isn't. Jewel previews on a move over the item, not on its entry, so an item that scrolls under a
  still pointer isn't previewed. Opening or closing the list, or any change of the selection, ends
  the preview. A press on an item selects it, and the release on it closes the list.
- **Height:** the list is as tall as its items, up to `max_popup_row_count` rows (10) of the row
  height (24 points) plus 8 points above and below, and a longer list scrolls. A key that changes
  the selection scrolls as little as Jewel's `scrollToIndex` does to show the selected item whole:
  an item above comes to the top, an item below ends at the bottom.
- **Accessibility:** an item has no role, as Jewel's has none, and is named by its text.

Not done yet: a scrollbar on a longer list as Jewel draws it, scrolling the selected item into
view when the list opens, and a list combo box whose items aren't text.

A limit: Ruwel builds every item of the list, while Jewel's `LazyColumn` composes only the items
that show. An item scrolled out of view is still in the accessibility tree, with an empty rect,
and a screen reader can move to it, which scrolls it into view; Jewel's tree has no node for it.
That is fine for the short lists a combo box holds. A long list would build its rows with Rune's
`El::virtual_rows`, as the [selectable list](lists.md) does.

## How it is tested

The `combo_boxes` parity fixture puts Jewel's combo box and Ruwel's in a light and a dark block: a
list that opens below its field, one that opens above it, and a disabled field. Its scenarios open
and close the lists with clicks and keys, and press outside. Unit tests in `combo_box.rs` check each
rule above (including that the popup's 1-point border draws over scrolled list rows without shifting
their layout bounds, as `PopupContainer`'s `Modifier.border` does), `menu_position.rs` checks the
placement, and a showcase test chooses a day. The `list_combo_boxes` fixture checks the list combo
box's keys, the pointer's preview and a click on an item, with `list_combo_box.rs`'s unit tests and
a showcase test that chooses a fruit. The `combo_box_heights` fixture checks popups with a height limit.
