# Buttons and selection controls

This guide covers Ruwel's buttons and selection controls (epic #5): what each one draws, which
Jewel component it matches, and how the pointer and the keyboard activate it. Each control matches
Jewel's Int UI as Jewel 0.42.0-263.7307.200 draws it. The `checkboxes` parity fixture checks the
controls on this page against Jewel.

## Checkboxes

Ruwel has four checkbox functions, one for each of Jewel's:

| Ruwel | Jewel | What it draws |
| --- | --- | --- |
| `checkbox` | `CheckboxRow` | The box, then its label. On or off. |
| `bare_checkbox` | `Checkbox` | The box alone. On or off. |
| `tri_state_checkbox` | `TriStateCheckboxRow` | The box, then its label. On, off or indeterminate. |
| `bare_tri_state_checkbox` | `TriStateCheckbox` | The box alone. On, off or indeterminate. |

```rust
tri_state_checkbox(s, t, icons, scale, "all", "Select all", state, true, |s| s.select_all())
```

A checkbox without a label still takes a `label`. Ruwel uses it only as the accessibility name, so
pass a short description of what the box controls.

A three-state checkbox takes a `ToggleableState`: `On`, `Off` or `Indeterminate`. Indeterminate
means that only some of what the checkbox controls is on, as a "Select all" box shows when only
some of its options are on. When the checkbox is activated, it calls your function and does not
change its state itself. Your app decides the next state, as in Jewel.

### What a checkbox draws

The box is one of the IntelliJ Platform's `checkBox*.svg` icons. Ruwel picks the file as Jewel
does, by adding up to three suffixes to the name. The first is `Indeterminate`, which Ruwel adds
when the state is indeterminate. The second is `Selected`, which it adds when the state is on or
indeterminate. The third comes from the checkbox's own state: `Disabled`, `Focused`, `Pressed` or
`Hovered`. When no file has all of them, Ruwel drops suffixes from the end, as Jewel does. An indeterminate
checkbox with focus reads `checkBoxIndeterminateSelectedFocused.svg`, for example. Hovered and
pressed have no files of their own, so they look like the checkbox at rest. The theme's path
overrides then send the file to the new UI's version. Accessibility tools see an indeterminate
checkbox as "mixed".

### How a checkbox is activated

A checkbox follows Compose's `triStateToggleable`, which Jewel uses:

A press of the pointer inside the checkbox shows it pressed, and the release activates it if the
pointer is still inside. A release outside the checkbox does nothing.

When Space or Enter goes down, the focused checkbox shows the press. While the key stays down, its
repeats change nothing. When the key comes up, the checkbox activates, once.

If focus moves to another control while the key is down, for example with Tab, the press ends at
once. Nothing shows pressed, and neither checkbox activates when the key comes up.

A disabled checkbox takes no input from the pointer or the keyboard.

Rune sends a key's release to the element that took its press, not to the element that has focus
when the key comes up. So the checkbox checks, on release, that it still has focus. The press ends
when focus moves on because `interactive` clears an element's press when the element loses focus.

### How checkboxes are tested

The `checkboxes` parity fixture shows every kind of checkbox twice, once in a light block and once
in a dark one. Some of them toggle when they are clicked, and others are disabled. One of them
moves through all three states, and two of them have no label.

The parity run compares their trees and their pixels with Jewel's, at rest and forced into their
hovered and pressed states.

Three scenarios drive the checkboxes. In `click_and_keyboard`, a person clicks them and taps Space.
In `tri_state`, clicks and Space step the three-state checkboxes through every state. In
`held_keys`, Space and Enter are held with repeats, and Space is held while Tab moves focus on.
After every step, the parity run compares each checkbox's state and the focus with Jewel's.

The unit tests in `rune-intui/src/ruwel/checkbox.rs` check that each state reads Jewel's file. They
also run the keyboard rules on Rune's virtual clock.

The showcase's Checkboxes page has a "Select all" over two options, the disabled states and a
checkbox without a label:

| Light | Dark |
| --- | --- |
| ![The showcase's Checkboxes page, light theme](img/checkboxes-light.png) | ![The showcase's Checkboxes page, dark theme](img/checkboxes-dark.png) |
