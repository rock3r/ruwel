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
const DAYS: ComboBoxProps<App> = ComboBoxProps {
    key: "days", popup_key: "days_popup", enabled: true,
    open: |s| s.days_open, set_open: |s, open| s.days_open = open,
    on_arrow_down: |s| s.day = (s.day + 1).min(6),
    on_arrow_up: |s| s.day = s.day.saturating_sub(1),
};

let field = combo_box(s, t, Some(&icons), scale, DAYS, DAY_NAMES[s.day]).w(160.0);
// ... later, at the window root:
if s.days_open { root = root.child(combo_box_popup(cx, t, DAYS, || day_rows(s, t))) }
```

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
- **Placement:** below the field when the list fits there, or when there is at least as much room
  below as above; otherwise above it. Then it is kept inside the window, 6 points from its top and
  bottom edges. It opens 2 points from the field and at least as wide as it.
- **The field takes no hover state,** as Jewel's doesn't: it tracks the pointer with its own
  `onHover`, not through the interaction source its colours read.

## What it doesn't do yet

- **A press outside that doesn't move the focus.** Jewel closes the list on a press outside it with
  any button, unless the field is hovered, and the press still reaches what it lands on. Rune can't
  see a press without taking it, so Ruwel closes the list only when the press moves the focus off
  the field. A press of the secondary or middle button, and a primary press on empty space in a
  window that keeps the focus there, as Compose does, leave it open. Our request to Rune for a press
  observer has a measured prototype on the branch `agent/proto-234`.
- **The list combo box, the editable one and the menu combo box,** which Jewel builds on the same
  base, and a maximum list height with a scrolling list.

## How it is tested

The `combo_boxes` parity fixture puts Jewel's combo box and Ruwel's in a light and a dark block: a
list that opens below its field, one that opens above it, and a disabled field. Its scenarios open
and close the lists with clicks and keys, and press outside. Unit tests in `combo_box.rs` check each
rule above, `menu_position.rs` checks the placement, and a showcase test chooses a day.
