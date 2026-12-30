# Buttons and selection controls

This guide covers Ruwel's buttons and selection controls (epic #5): what each one draws, which
Jewel component it matches, and how the pointer and the keyboard activate it. Each control matches
Jewel's Int UI as Jewel 0.45.0 draws it, except for one radio button that Ruwel
makes work on purpose. The `buttons`, `slim_buttons`, `icon_buttons`, `selectable_icon_buttons`,
`icon_action_buttons`, `chips`, `checkboxes`, `radios`, `segmented_controls`, `links`, `sliders`,
`tooltips` and `icon_action_tooltips` parity fixtures check the controls on this page against Jewel.

Buttons, icon buttons, checkboxes, radio buttons and links take the keyboard the same way, so they
all use the same code, in `rune-intui/src/ruwel/activation.rs`.

## Buttons

Ruwel has one button function, `button`. Its `ButtonKind` picks which of Jewel's buttons it draws:

| `ButtonKind` | Jewel | What it draws |
| --- | --- | --- |
| `Default` | `DefaultButton` | A filled button, for the main action of a dialog or form. |
| `Outlined` | `OutlinedButton` | An outlined button, for the other actions. |
| `SlimDefault` | `DefaultSlimButton` | A smaller filled button. |
| `SlimOutlined` | `OutlinedSlimButton` | A smaller outlined button. |

```rust
button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.save())
```

The function may be a closure that captures what it needs, such as the row the button is in.

A slim button is the same button with smaller metrics. It has the colours of its regular kind, but
it is at least 60 by 24 points instead of 72 by 28, and it has 2 points of padding above and below
its label instead of 6. Ruwel reads these metrics from `theme.button.slim_default` and
`theme.button.slim_outlined`, which follow Jewel's `IntUiSlimButtonMetricsFactory`. The parity run
compares every value with Jewel's styling dump.

A slim button is activated the same way as the other kinds.

`styled_button` draws a button with a `ButtonStyle` of its own instead of a kind's, as Jewel's
`DefaultButton` takes a `style`. The Got It tooltip's button has one, with its own colours and
metrics. The theme still gives the font and the focus outline's width and colour. Its `on_click`
takes the transaction and may capture what it needs, as the Got It button runs its action, dismisses
the tooltip and gives the focus back.
`a_styled_button_takes_its_style` checks that the button is drawn with the style it is given.

### Button slots

`button_with`, `button_tx_with` and `styled_button_with` take their content as a slot, as Jewel's
`DefaultButton(onClick) { content }` does: a function that gets the button's `Content` and returns
the content, such as a spinner beside a label. `Content` holds the content colour and the text
style for the button's state, as Jewel's `LocalContentColor` and `LocalTextStyle` give them, the
state itself and the theme; `Content::text` draws a label as the text functions do. The `label`
argument then names the button for accessibility only, since the slot may hold no text:

```rust
button_with(s, t, "install", "Installing", ButtonKind::Outlined, false, |_| {},
    |c| row().gap(6.0).center_y().child(circular_progress_indicator(t)).child(c.text("Installing…")))
```

`button`, `button_tx` and `styled_button` are this slot with their label in it (#440). The
`button_slots` parity fixture puts an icon beside a label in a default and an outlined button,
enabled and disabled, light and dark, and compares the slot's size, alignment and content colour
with Jewel's, at rest, hovered and pressed; its scenario, `click_and_keyboard`, clicks the buttons
and runs them from the keyboard. `a_slot_takes_the_content_colour_of_each_state` checks the slot's
colour at rest, hovered, pressed, focused and disabled. The showcase's Buttons page has a disabled
button with a spinner in its slot.

The showcase's Buttons page shows the regular buttons, their disabled state, and the slim buttons
below them, so the difference in size is easy to see:

| Light | Dark |
| --- | --- |
| ![The showcase's Buttons page, light theme: regular and slim buttons](img/buttons-light.png) | ![The showcase's Buttons page, dark theme: regular and slim buttons](img/buttons-dark.png) |

### How a button is activated

A button follows Compose's `clickable`, which Jewel uses:

A press of the pointer inside the button shows it pressed, and the release clicks it if the pointer
is still inside. A release outside the button does nothing.

When Space or Enter goes down, the focused button shows the press. While the key stays down, its
repeats change nothing. When the key comes up, the button clicks, once.

Sometimes focus moves to another control while the key is still down, for example when the person
presses Tab. The button then stops showing the press right away, and it does not click when the key
comes up. The control that took focus does not click either.

A disabled button takes no input from the pointer or the keyboard.

On macOS, AppKit sends Return to a window's default button. The focused button takes Enter before
that happens, as a focused button does in Jewel.

### How buttons are tested

The `buttons` parity fixture shows an enabled and a disabled button of each kind. The parity run
compares their trees and their pixels with Jewel's, at rest and forced into their hovered and
pressed states.

Four scenarios drive the buttons. In `click_and_keyboard`, a person clicks them and uses the
keyboard. In `press_and_hover`, the pointer presses a button and leaves it before the release. In
`inactive_window`, the window loses focus and gets it back. In `held_keys`, Space and Enter are held
on the focused button with repeats, and Space is held while Tab moves focus on. After every step,
the parity run compares the clicks and the focus with Jewel's, and it compares images of the press.

The `slim_buttons` parity fixture shows the slim buttons twice, once in a light block and once in a
dark one, with an enabled and a disabled button of each kind. It has the same forced states
and checks as the regular buttons, and three of their scenarios: `click_and_keyboard`,
`press_and_hover` and `held_keys`. Slim and regular buttons run the same code, in Jewel and in
Ruwel, so the regular buttons' `inactive_window` scenario covers window activation for both.

The unit tests in `rune-intui/src/ruwel/button.rs` run the keyboard rules on Rune's virtual clock.
The tests in `rune-intui/parity/src/fixtures/slim_buttons.rs` check the slim size and the keyboard rules on
a slim button.

## Icon buttons

`icon_button` is Jewel's `IconButton` with an `Icon` inside: a button that shows an icon and no
label. It has no tooltip.

```rust
icon_button(s, t, icons, scale, "settings", "Settings", AllIconsKeys::General::Settings, true, |s| s.open_settings())
```

The `label` is not drawn. Ruwel uses it only as the accessibility name, as Jewel uses the icon's
content description, so pass a short name for what the button does. It is a `Label`
(`Cow<'static, str>`): a literal, or a `String` built at run time, such as `format!("Delete {name}")`
(#523). The function may be a closure that captures what it needs, such as the row the button is in.

### What an icon button draws

An icon button is at least 24 by 24 points, with its 16-point icon in the centre. Its colours
come from `theme.icon_button`, which follows Jewel's `IntUiIconButtonStyling`. The title bar and the
text field keep icon button styles of their own.

At rest, an icon button has no fill and no border, so only its icon shows. Hover and focus give it
a gray fill and border, and a press gives it a stronger gray. Unlike the other buttons, it has no
focus outline: the fill shows which icon button has focus.

A disabled icon button draws its icon through Jewel's disabled filter, which turns it gray. The
filter uses the theme's `disabled_appearance_values`, and Ruwel applies it to the icon's pixels the
way Jewel's shader does.

| Pressed in the light block | Pressed in the dark block |
| --- | --- |
| ![Icon buttons in a light and a dark block: Settings pressed in the light block, then Refresh, then a disabled Run](img/icon-buttons-pressed-light.png) | ![Icon buttons in a light and a dark block: Settings pressed in the dark block, then Refresh, then a disabled Run](img/icon-buttons-pressed-dark.png) |

Both images come from the `icon_buttons` parity fixture, which draws a light block above a dark
block. In the left image, the Settings button in the light block is pressed. In the right image, the
Settings button in the dark block is pressed. The Run button is disabled in every block, so its icon
is gray.

### How an icon button is activated

An icon button is activated the same way as the other buttons: the pointer clicks it on release,
and Space or Enter clicks it once when the key comes up. Moving focus on while the key is down ends
the press without a click. A disabled icon button takes no input, and Tab skips it.

### Icon button slots

`IconButton` builds an icon button step by step, for what the functions above don't take (#516):
content in a slot instead of an icon, such as an icon beside a label, as Jewel's
`IconButton(onClick) { content }`; an icon size other than 16 points; a style other than the
theme's `icon_button`, such as a text field's; and a click that gets the transaction:

```rust
IconButton::new("new", "New file")
    .content(|c| row().gap(4.0).center_y()
        .child(IconButton::<App>::slot_icon(c, icons, AllIconsKeys::General::Add, 16.0, scale))
        .child(c.text("New file")))
    .on_click(|s: &mut App| s.new_file())
    .view(s, t, icons, scale)
```

`.icon(key)` and `.content(slot)` replace each other, and so do the kinds: `.kind(IconButtonKind::
Toggleable(on))` and the others make it a selectable, toggleable or action button, plain by
default. The functions above are this builder in one line each. Jewel's icon button gives its
content no colour of its own, so the slot's `Content` holds the theme's content colour, and Jewel
greys a disabled icon button's whole content (`disabledAppearance`). Rune has no filter for a
subtree, so a disabled button's `Content.color` is that colour through the same grey filter, and
`IconButton::slot_icon` draws an icon greyed with it.

The `icon_button_slots` parity fixture puts an icon beside a label in an icon button, enabled and
disabled, a 20-point icon in another, and a third in the text field's style, light and dark, and
compares them with Jewel's at rest, hovered and pressed; its scenario clicks them.
`the_builder_takes_a_slot_a_size_a_style_and_a_click_with_its_transaction` checks the slot's
colours, the icon size, the style and the click. The showcase's Buttons page has an icon button
with an icon and a label in its slot.

![Icon buttons with an icon beside a label, a 20-point icon and the text field's style, and a disabled one, in a light and a dark block](img/icon-button-slots.png)

### How icon buttons are tested

The `icon_buttons` parity fixture shows Settings, Refresh and a disabled Run, once in a light block
and once in a dark one. The parity run compares their trees, their pixels and their theme tokens
with Jewel's, at rest and forced into their hovered and pressed states. Its three scenarios are the
same as for the slim buttons.

Jewel's `IconButton` merges its icon into the button, so Jewel's tree has no node for the icon.
Ruwel's icon is a child with the image role. The parity run judges that child's pixels by the image
rule, as it judges an icon, because both sides draw the same SVG and differ only in antialiasing.
It judges the fill and the border by the chrome rule.

Two kinds of unit test cover the icon button. The tests in `rune-intui/parity/src/fixtures/icon_buttons.rs`
check that an icon button is 24 points square, that accessibility tools see its label, and that it
follows the keyboard rules above. A test in `rune-intui/src/ruwel/icons/paint.rs` runs the disabled
filter on a few pixels and compares the result with values worked out by hand from Jewel's shader.

## Selectable and toggleable icon buttons

Two more icon buttons keep a state. `selectable_icon_button` is Jewel's `SelectableIconButton`: one
option of a group, as a radio button is. `toggleable_icon_button` is Jewel's `ToggleableIconButton`:
on or off, as a checkbox is. Both look like `icon_button` and take the same arguments, plus the
state.

```rust
selectable_icon_button(s, t, icons, scale, "list", "Show as list", AllIconsKeys::Actions::ListFiles, s.view == 0, true, |s| s.view = 0)
toggleable_icon_button(s, t, icons, scale, "pin", "Pin", AllIconsKeys::General::Pin, s.pinned, true, |s| s.pinned = !s.pinned)
```

These functions draw the icon as Jewel's icon buttons do: plain, without a stroke. Jewel's sample
does more. It puts the icon in the button's content and gives it two hints: `Selected`, which reads
the icon's selected variant if it has one (`pinSelected.svg` for the pin), and a stroke in the
button's selectable foreground. That foreground is white while the button is selected and its window
is active, so the icon stays readable on the blue fill. To draw the icon the same way, use the
content slot with `IconButton::slot_icon_selectable`:

```rust
IconButton::new("pin", "Pin").kind(IconButtonKind::Toggleable(s.pinned))
    .content(|c| IconButton::<App>::slot_icon_selectable(c, icons, AllIconsKeys::General::Pin, 16.0, scale))
    .on_click(|s: &mut App| s.pinned = !s.pinned)
    .view(s, t, icons, scale)
```

The showcase and the parity fixture build their buttons this way. A disabled button draws the icon
grayed and without a stroke.

Neither one changes its own state. A selectable icon button calls your function when it is
activated, and your app selects it. A toggleable icon button calls your function too, and your app
flips its value. Accessibility tools see a selectable icon button as a radio button and a toggleable
one as a checkbox.

### What a selected icon button draws

A selected icon button, or a toggleable one that is on, has a gray fill and border. Jewel has a
second, blue look for it, which it calls "selected and activated". It uses the blue only in an app
that tracks window activation, and only while that app's window is active. Ruwel does the same:
an app tracks activation when its root calls `track_window_activation` and its state starts with
`Ix::tracking_activation()`. The showcase does both, so its selected icon buttons are blue.

The parity fixture does not track activation, and neither does the Jewel window it is compared
with, so there the selected icon buttons are gray:

| At rest | After Space and Enter |
| --- | --- |
| ![Selectable and toggleable icon buttons in a light and a dark block, with Settings selected in both](img/selectable-icon-buttons.png) | ![The same buttons after the keyboard selected Refresh and turned Pin on in the light block](img/selectable-icon-buttons-toggled.png) |

Each block holds four icon buttons. The first two, Settings and Refresh, are selectable and form a
group, so selecting one clears the other. The third, Pin, is the toggleable one. When it is on, it
draws the pin's selected variant, a blue pin. The fourth is a
Settings button that is disabled and stays selected.

### How a selectable or toggleable icon button is activated

These icon buttons follow Compose's `selectable` and `toggleable`, which Jewel uses. A click selects
or toggles on release. Space or Enter shows the press while the key is down, ignores its repeats,
and activates once when the key comes up. If focus moves on while the key is down, nothing changes.
A disabled one takes no input, and Tab skips it.

### How selectable and toggleable icon buttons are tested

The `selectable_icon_buttons` parity fixture shows the buttons in the images above. The parity run
compares their trees, their pixels and their behaviour with Jewel's, at rest and in their hovered
and pressed states. Three scenarios drive them: `click_and_keyboard`, `press_and_hover` and
`held_keys`. After every step, the run compares which option is selected and whether Pin is on.

The tests in `rune-intui/parity/src/fixtures/selectable_icon_buttons.rs` check the keyboard rules. They also
check that a selected icon button is gray without activation tracking and blue with it. Tests in
`rune-intui/src/ruwel/icon_button.rs` and `rune-intui/showcase/src/showcase/mod.rs` check that a selected
slot icon is stroked in white while activation is tracked, and that the pin reads `pinSelected.svg`. The parity run
cannot see the white stroke, because neither window tracks activation, so these tests cover it. A test in
`rune-intui/src/ruwel/interaction.rs` checks that components are active only in an app that tracks
activation.

## Icon action buttons

Jewel's icon action buttons are icon buttons that take their icon by key and draw it themselves.
Ruwel has all three, without their tooltip:

| Ruwel | Jewel | What it is |
| --- | --- | --- |
| `icon_action_button` | `IconActionButton` | An `icon_button`. |
| `selectable_icon_action_button` | `SelectableIconActionButton` | A `selectable_icon_button` with a stroked icon when activated. |
| `toggleable_icon_action_button` | `ToggleableIconActionButton` | A `toggleable_icon_button` with a stroked icon when activated. |

They take the same arguments as the icon buttons they are built on:

```rust
selectable_icon_action_button(s, t, icons, scale, "list", "Show as list", AllIconsKeys::Actions::ListFiles, s.view == 0, true, |s| s.view = 0)
```

### What an icon action button draws

An `icon_action_button` draws exactly what an `icon_button` draws.

The selectable and toggleable ones differ in one way. When one of them is selected, or on, in an
app that tracks activation and whose window is active, it has the blue selected fill. Its icon
then turns into a white outline, so that it shows up on the blue. Jewel does this with a stroke hint
in the theme's selected-and-activated foreground. In any other state, that foreground is not set,
so the icon keeps its colours and the button looks like the icon button it is built on.

![Icon action buttons in a light and a dark block of an app that tracks activation: Settings, then the selected Show as list with a white icon on blue, then Show as tree, then Run turned on with a white icon on blue, then a disabled selected Show as list](img/icon-action-buttons.png)

### An icon action button with a tooltip

Jewel also has an overload of each icon action button that shows a tooltip while the pointer rests
on it. In Ruwel, you wrap the button in a tooltip area and draw its tooltip with
`icon_action_tooltip_placement()`, as [Tooltips](#tooltips) shows. The `icon_action_buttons`
fixture uses the overloads without a tooltip on both sides; the `icon_action_tooltips` fixture
checks the ones with a tooltip.

### How icon action buttons are tested

The `icon_action_buttons` parity fixture shows the buttons in the image above, in a light block and
a dark block. On both sides it stands for an active window of an app that tracks activation. On the
Jewel side, the fixture provides Jewel's activation itself, as `trackWindowActivation` does for an
active window. On the Ruwel side, it starts from `Ix::tracking_activation()`. A test of the Jewel
oracle fails if Jewel draws the selected button gray, so the parity run always compares the blue
fill and the white icon.

The parity run judges each icon, with a small margin around it, by the image rule, and the rest of
the button by the chrome rule. This holds for the selectable ones too, though Jewel gives them a
radio button or checkbox role. Its three scenarios are the same as for the icon buttons.

The unit tests in `rune-intui/src/ruwel/icon_button.rs` check which icons are stroked. With
activation tracked, the selected and the on ones are stroked in white. Without it, nothing is
stroked, and the buttons draw as the icon buttons do.

## Chips

A chip is a button with fully rounded ends and a text label. Ruwel has Jewel's three kinds:

| Ruwel | Jewel | What it is |
| --- | --- | --- |
| `chip` | `Chip` | A button. Its `selected` argument only changes how it looks. |
| `toggleable_chip` | `ToggleableChip` | On or off, as a checkbox is. |
| `radio_button_chip` | `RadioButtonChip` | One option of a group, as a radio button is. |

```rust
radio_button_chip(s, cx, t, "day", "Day", s.period == Period::Day, true, |s| s.period = Period::Day)
```

None of them changes its own state: each calls your function, and your app selects the option or
flips the value. The function may be a closure that captures what it needs, such as the index of
the row a chip is in, built from app data:

```rust
toggleable_chip(s, cx, t, keys[i], "Pinned", s.rows[i].pinned, true, move |s: &mut App| s.rows[i].pinned ^= true)
```

The label is a `Label` (`Cow<'static, str>`), so it can be a literal or a `String` built at run
time, such as `format!("{} files", s.rows[i].files)` (#523).
 Each takes the view's `Cx`, because a corner given as a percentage is taken of the
chip's laid-out size, as in Compose, and only `Cx` knows that size. Accessibility tools see a `chip` as a button, a `toggleable_chip` as a checkbox and
a `radio_button_chip` as a radio button.

### What a chip draws

A chip's style is `theme.chip`, which follows Jewel's `IntUiChipStyling`. Its corners are 100% of
its height, so it is a pill. It is at least 72 by 28 points, with 12 points of padding at the sides
and 8 above and below its label. Its height comes from its label, so it is the first control on this
page whose size shows exactly how tall a line of text is.

A selected chip, or one that is on, draws the accent border, 2 points wide instead of 1, on its own
background. Pressing a chip changes its background colour, and hovering it changes its border colour. A chip with
focus draws no border; it draws the focus outline around its shape instead.

![Chips in a light and a dark block: Default, Selected and Bold, then Day selected, Week, and a disabled selected Off](img/chips.png)

### How a chip is activated

Chips are activated the same way as buttons. The pointer activates one on release, and Space or
Enter activates it once when the key comes up. Moving focus on while the key is down ends the press.
A disabled chip takes no input, and Tab skips it.

### Chip slots

`chip_with`, `toggleable_chip_with` and `radio_button_chip_with` take their content as a slot, as
Jewel's `Chip { content }` does, and `segmented_control_with` takes its buttons' content as a slot,
as `SegmentedControlButtonData`'s `content` (#514). A chip's slot is a function of the chip's
`Content`, its content colour and text style for its state (see [Button slots](#button-slots));
a segmented control's slot also gets the button's index in `buttons`. The label, or each button's
label, names the control for accessibility:

```rust
chip_with(s, cx, t, "add", "Add", false, true, |s: &mut App| s.add(),
    |c| row().gap(4.0).center_y().child(add_icon).child(c.text("Add")))
segmented_control_with(s, t, "view", &VIEWS, s.view, true, |s: &mut App, i| s.view = i,
    |i, c| row().gap(4.0).center_y().child(view_icon(i)).child(c.text(VIEWS[i].1)))
```

Jewel puts the content straight in a centred row, so a centred row in the slot lays out as Jewel's.
The text functions are the slot with their label in it. The `chip_slots` parity fixture puts an icon
beside a label in each kind of chip, enabled and disabled, and in a segmented control's buttons,
light and dark, and compares them with Jewel's; its scenario clicks the chips.
`a_slot_takes_the_content_colour_of_its_state` checks the colours of plain, selected and disabled
chips and of the selected and the other segment. The showcase's Buttons page has a chip with an
icon in its slot.

![Chips and a segmented control with an icon beside the label in their slot, in a light and a dark block](img/chip-slots.png)

### How chips are tested

The `chips` parity fixture shows the chips in the image above, in a light block and a dark block.
The parity run compares their trees, their pixels and their behaviour with Jewel's, at rest and in
their hovered and pressed states. Its three scenarios are `click_and_keyboard`, `press_and_hover`
and `held_keys`.

The tests in `rune-intui/parity/src/fixtures/chips.rs` check that a chip is a pill of the minimum size and
that it follows the keyboard rules. The state table in `rune-intui/src/ruwel/theme/state_table.rs`
checks every chip colour against Jewel's in every state.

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
pass a short description of what the box controls. A label is a `Label` (`Cow<'static, str>`): a
literal, or a `String` built at run time, such as `format!("Select all {n}")` (#523). Radio buttons
take one too.

A three-state checkbox takes a `ToggleableState`: `On`, `Off` or `Indeterminate`. Indeterminate
means that only some of what the checkbox controls is on, as a "Select all" box shows when only
some of its options are on. When the checkbox is activated, it calls your function and does not
change its state itself. Your app decides the next state, as in Jewel.

The function, here and in `radio` and `bare_radio`, may be a closure that captures what it needs,
such as the index of the row the checkbox is in:

```rust
checkbox(s, t, icons, scale, keys[i], "Done", s.tasks[i].done, true, move |s: &mut App| s.tasks[i].done ^= true)
```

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
when the key comes up. So the control checks, on release, that it still has focus. This holds for
buttons too. The press ends
when focus moves on because `interactive` clears an element's press when the element loses focus.

### Checkbox slots

`checkbox_with`, `tri_state_checkbox_with` and `radio_with` take their label as a slot, as Jewel's
`CheckboxRow(checked, onCheckedChange) { content }` and `RadioButtonRow { content }` do (#513): a
function of the control's `Content`, its content colour and text style for its state (see
[Button slots](#button-slots)), that returns what goes after the box or the circle. The `label`
names the control for accessibility only:

```rust
checkbox_with(s, t, icons, scale, "notify", "Notify me about beta builds", s.notify, true,
    |s: &mut App| s.notify ^= true,
    |c| row().gap(4.0).child(c.text("Notify me about")).child(text("beta builds").font(bold).color(c.color)))
```

The text functions are the slot with their label in it. The `checkbox_slots` parity fixture puts an
icon beside a label in the slot of checkboxes and radio buttons, enabled and disabled, light and
dark, and compares the slot's size, alignment and colour with Jewel's; its scenario clicks them and
toggles one with Space. `a_slot_takes_the_content_colour_enabled_and_disabled` checks the colours.
The showcase's Checkboxes page has a checkbox with bold text in its slot.

![Checkboxes and radio buttons with an icon beside the label in their slot, enabled and disabled, in a light and a dark block](img/checkbox-slots.png)

### Matched text in a label

A search over controls, such as a settings search, highlights what matched in each label, as
Jewel's speed search highlights a list row's match (`highlightTextSearch` and
`highlightSpeedSearchMatches`, #552). `ruwel::search::matched_text(t, text, matches)` draws a label
with each byte range in `matches` in the search match style, and `Content::matched_text` does the
same in a slot, in the slot's content colour:

```rust
checkbox_with(s, t, icons, scale, "line_numbers", "Show line numbers", s.line_numbers, true,
    |s: &mut App| s.line_numbers ^= true,
    |c| c.matched_text("Show line numbers", std::slice::from_ref(&(5..9))))
```

Ranges side by side on the line merge into one highlight, as in Jewel. The list rows of a speed
search draw their matches the same way. The `matched_text` parity fixture
(`rune-intui/parity/src/fixtures/matched_text.rs`, and `jewel-oracle/src/main/kotlin/fixtures/MatchedTextFixture.kt`)
compares a checkbox label with one match and a plain label with two against Jewel's highlight, in
both themes. The showcase's Checkboxes page has a checkbox with matched text in its label.

![A checkbox labelled Show line numbers with line highlighted, and the label Editor font size with Ed and font highlighted, in a light and a dark block](img/matched-text.png)

### A checkbox that opens an animated section

Every Ruwel control commits its state changes with `tx.instant()`, so it draws its new state in
one frame, as Jewel's does. A section that the checkbox opens animates on its own, as Compose's
`AnimatedVisibility` with `expandVertically(tween()) + fadeIn(tween())` does: `animated_section`
grows the section from nothing to its content's height, and back, on Compose's 300 ms tween with
`FastOutSlowIn`, clips the content to it with the content's bottom showing first, and fades it on
the same tween (#667). What follows the section moves with its height, frame by frame.

The motion is state of the app's, `AnimatedSectionState`: the handler opens or closes it, and the
app's poll hook steps it on the frame clock, as a tooltip's timer is stepped:

```rust
struct App { advanced: AnimatedSectionState, /* ... */ }

// The view: the content's own height, as the last layout measured it.
let height = cx.layout_size("advanced_content").map_or(0.0, |[_, h]| h);
col().gap(8.0)
    .child(checkbox(s, t, icons, scale, "advanced_toggle", "Show advanced settings", s.advanced.is_open(), true,
        |s: &mut App| { let open = !s.advanced.is_open(); s.advanced.set(open) }))
    .children(animated_section(&s.advanced, "advanced", scale, height,
        col().key("advanced_content").pl(24.0).child(advanced_settings(s, t))))
    .child(footer(t))

// The poll hook (`AppSpec::poll`): step the section, and wake for its next frame.
fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let (changed, next) = s.advanced.poll(clock);
    if changed { tx.instant() }
    if let Some(at) = next { tx.wake_at(at) }
    changed
}
```

The section already moves on its own tween, so `tx.instant()` is needed. Without it, Rune adds its own spring on top of each step, and
the section takes about 600 ms instead of 300 ms.

As in Compose, the tween starts on the frame after the first frame that shows the change: in that
first frame only the gap before the section moves what follows. A section that closes while it
opens turns back from where it is, on a whole tween. The content stays in the tree, and in the
accessibility tree, until the section has closed, as `AnimatedVisibility` keeps its content
composed while it exits; `animated_section` then returns `None`. The section's height is on whole
device pixels, as Compose animates an `IntSize`.

The showcase's Animated section page has two such sections, one over a button that it pushes down,
and the Checkboxes page has "Show advanced settings". `animated_section.rs` checks the tween's start,
its curve and a section that turns back.

The `animated_section` parity fixture compares this with Jewel, in pixels (#617, #667). Jewel's side
is a `CheckboxRow` over `AnimatedVisibility`, which expands and fades the section on a 300 ms tween.
The fixture is timed, so both sides draw each snap at the same time, and its poll steps the section.
Its scenario, `open_and_close`, opens the section and closes it again. For each click it snaps
three frames, where both sides put the Apply button below the section and the section's height:

| Snap | Time after the press | Apply's top, opening / closing | The section's height |
| --- | --- | --- | --- |
| `opening_first_frame`, `closing_first_frame` | 16 ms | 52, 76 points | 0, 24 |
| `opening`, `closing` | 112 ms | 58.5, 69.5 | 6.5, 17.5 |
| `opened`, `closed` | 992 ms | 76, 44 | 24, none |

Rune's springs, before #667, put the button at 48.66 and 67.93 opening, and 71.34 and 52.07
closing. The fixture's unit test checks every frame of the table.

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

## On/off buttons

`on_off_button` is Jewel's `OnOffButton`, the IntelliJ Platform's toggle switch, which Jewel adds
in 0.43:

```rust
on_off_button(s, t, icons, scale, "wifi", s.wifi, true, |s: &mut App, on| s.wifi = on).label("Wi-Fi")
```

Activating it calls your function with the new value, `!checked`, and your app decides, as in Jewel.
The function may capture what it needs. Accessibility tools see a switch that is on or off. Jewel
gives the button no name, so add one with `.label(..)` on the result.

### What an on/off button draws

The button is one of the IntelliJ Platform's `toggle*.svg` images in a 32 by 22 point box, the
size of the images (`OnOffButtonMetrics.default()`). Ruwel picks the file as Jewel does: `toggleOn`
or `toggleOff`, then `Disabled` for a disabled button or `Focused` for a focused one. Jewel has no
hovered or pressed images, so those states draw the image at rest. The images leave room for the
focus ring, so the button keeps its size when it gains the focus, and Ruwel draws no ring of its
own.

The images name the theme's colours in `color-fill-key` and `color-stroke-key` attributes, such as
`toggle-on-bg`, and the theme recolours them, as Jewel's `ColorKeyPaletteReplacement` does. The
colours are IntelliJ's for the light theme and Int UI dark's for the dark one: the off track is 19%
black in light and 23% white in dark, and the on track is blue `#3871E1` in both.

Ruwel rasterizes the images as Jewel does: on the CPU, with Skia's analytic anti-aliasing
(`Icons::icon_themed_analytic`). So the curved edges of the track, the knob and the focus ring
have Jewel's pixels too. Other icons still go through resvg; see
[ICONS_ARCHITECTURE.md](ICONS_ARCHITECTURE.md#skias-edges).

![A focused off button at 2x, 6 times enlarged: Jewel, Ruwel with resvg and Ruwel now; below, in red, the pixels more than 3 levels from Jewel's: 216 with resvg and 1 now](img/on-off-focused-edges.png)

![On/off buttons in a light and a dark block: on, off, disabled on and disabled off](img/on-off-buttons.png)

### How an on/off button is activated

The button follows Compose's `toggleable` with the switch role: a click, or Space or Enter while it
has the focus, activates it, as a checkbox does. A disabled button takes no input and no focus.

### How on/off buttons are tested

The `on_off_buttons` parity fixture shows an on and an off button that toggle, and a disabled on and
off one, in a light block and a dark one. The parity run compares their trees and pixels with
Jewel's. Its scenario, `click_and_keyboard`, clicks them, focuses them with Tab and toggles them
with Space and Enter, and compares their states and the focus after every step.

The unit tests in `rune-intui/src/ruwel/on_off_button.rs` check that a click or Space flips the
button, that a disabled one does nothing, that each state reads Jewel's file, that the theme
recolours the track, and that the image is rasterized with Skia's anti-aliasing. The tests in
`rune-intui/src/ruwel/icons/analytic.rs` compare the six images, at 1x and 2x, with Skia's own
rasters of them. The showcase's Checkboxes page has an on/off button and a disabled one.

## Radio buttons

Ruwel has two radio button functions, one for each of Jewel's:

| Ruwel | Jewel | What it draws |
| --- | --- | --- |
| `radio` | `RadioButtonRow` | The circle, then its label. |
| `bare_radio` | `RadioButton` | The circle alone. |

```rust
radio(s, t, icons, scale, "small", "Small", s.size == Size::Small, true, |s| s.size = Size::Small)
```

A radio button does not keep its own state. When it is activated, it calls your function, and your
app decides which option of the group is selected, as in Jewel. A radio button without a label
still takes a `label`. Ruwel uses it only as the accessibility name, so pass a short description of
the option.

![Radio buttons in a light and a dark block: Option A and Option B, a disabled one and a disabled selected one, then two radio buttons without a label](img/radio-buttons.png)

Each block holds a group of two labelled radio buttons with Option B selected, a disabled one of
each state, and a group of two radio buttons without a label.

The circle is one of the IntelliJ Platform's `radio*.svg` icons. Ruwel picks the file as it does for
a checkbox, with two suffixes: `Selected` when the radio button is selected, then `Disabled`,
`Focused`, `Pressed` or `Hovered`.

### How a radio button is activated

A radio button follows Compose's `selectable`, which Jewel uses:

A press of the pointer inside the radio button shows it pressed, and the release selects it if the
pointer is still inside. A release outside the radio button does nothing.

When Space or Enter goes down, the focused radio button shows the press. While the key stays down,
its repeats change nothing. When the key comes up, the radio button is selected, once.

Sometimes focus moves to another control while the key is still down, for example when the person
presses Tab. The radio button then stops showing the press right away, and nothing is selected when
the key comes up.

A disabled radio button takes no input from the pointer or the keyboard.

### Where Ruwel differs from Jewel

Jewel's `RadioButton`, the radio button without a label, takes no input at all. It draws the circle,
but it never uses the `modifier` it is given, so it cannot be clicked, never takes focus and ignores
the keyboard. Accessibility tools do not see it as a radio button. This is a bug in Jewel, described
in `docs/JEWEL_FINDINGS.md`.

Ruwel's `bare_radio` works the way `radio` does instead: the pointer, Space and Enter select it, and
Tab reaches it. A radio button that nobody can select would be of no use, so Ruwel does not copy
the bug.

### How radio buttons are tested

The `radios` parity fixture shows every kind of radio button twice, once in a light block and once
in a dark one. Each block has a group of two labelled radio buttons, a disabled one of each state,
and a group of two radio buttons without a label.

The parity run compares their trees and their pixels with Jewel's, at rest and forced into their
hovered and pressed states. Jewel's radio buttons without a label have no node in its tree, so the
fixture puts a tagged box around each of them. The parity run then compares their bounds and pixels.
It records their missing role and name in `parity/allowed/radios.json`, along with the Tab
order, since Tab skips them in Jewel.

Three scenarios drive the labelled radio buttons. In `click_and_keyboard`, a person clicks them,
presses Tab and taps Space. In `press_and_hover`, the pointer hovers over a radio button in each block, then presses and releases it. In
`held_keys`, Space and Enter are held with repeats, and Space is held while Tab moves focus on.
After every step, the parity run compares which option is selected and the focus with Jewel's.

The unit tests in `rune-intui/src/ruwel/checkbox.rs` run the keyboard rules on Rune's virtual clock.
A test in `rune-intui/parity/src/fixtures/radios.rs` checks that a radio button without a label takes a
click, Tab and Space, which the parity run cannot check against Jewel.

The showcase's Radio buttons page has a group of three, a disabled one and a group of two without a
label.

## Segmented controls

A segmented control is a row of buttons inside one border, with exactly one of them selected. It
matches Jewel's `SegmentedControl`.

```rust
const VIEWS: [(&str, &str); 3] = [("view_code", "Code"), ("view_split", "Split"), ("view_preview", "Preview")];

segmented_control(s, t, "view", &VIEWS, s.view, true, |s, i| s.view = i)
```

You give each button a key and a label. A label is any string: a literal, as above, or a `String`
built at run time, with the buttons in a `Vec<(&'static str, String)>` (#523). The control does
not select a button by itself. It calls
your function with the index of the button to select, and your app then selects it. The function
may be a closure that captures what it needs, such as the row the control is in. Accessibility tools see the control as a
group and each button as a radio button.

### What a segmented control draws

The control's style is `theme.segmented_control`, and its buttons' style is
`theme.segmented_control_button`. Both follow Jewel's `IntUiSegmentedControlStyling` and
`IntUiSegmentedControlButtonStyling`. Each button is at least 22 points tall, with 12 points of
padding at the sides and 6 above and below its label. The corners are 3 points.

The selected button draws its own border and background over the control's border. When the control
has focus, the selected button turns blue, and the focus outline goes around the whole control. A
disabled control greys out its labels and borders, and still shows which button is selected.

![Segmented controls in a light and a dark block: Day selected, then Week and Month, then a disabled control with Off selected](img/segmented-controls.png)

### How a segmented control is activated

The control takes focus as a whole, and its buttons never do. A click selects the button under the
pointer when the pointer comes up. With focus, Right selects the next button and Left the one
before. At either end, an arrow changes nothing. The arrows act when the key comes up, so a held
arrow selects once, on release. Space and Enter do nothing.

This is Jewel's behaviour, so the control does not use the shared code in `activation.rs`.

![The light control with focus, after Right selected Month; the dark block is unchanged](img/segmented-controls-focused.png)

### How segmented controls are tested

The `segmented_controls` parity fixture shows the controls in the first image, in a light block and
a dark block. The parity run compares their trees, their pixels and their behaviour with Jewel's. In
the `held_keys` scenario, Tab gives the light control focus, Right is held with repeats, and then
Left, Space, Enter and Right are each tapped until the selection reaches an end. After every step,
the parity run compares the selected button and the focus with Jewel's.

In Jewel the test tag is on the box around the control, but focus goes to the row inside it. So both
oracles report focus as the test tag of the focused node or, when that node has none, of its
nearest tagged ancestor. The control's labels sit inside its buttons, which have no key of their
own, so the parity run judges the pixels of every label under the control as text.

The tests in `rune-intui/parity/src/fixtures/segmented_controls.rs` cover a click, the arrows at both ends,
held arrows, Space and Enter, and a disabled control, and `rune-intui/src/ruwel/segmented_control.rs`
checks that the accessibility tree exposes the group and radio buttons without a button wrapper. The
state table in `rune-intui/src/ruwel/theme/state_table.rs` checks every colour against Jewel's in
every state.

The showcase's Buttons page shows two segmented controls below the chips. The first one switches
between Code, Split and Preview, and the second one is disabled.

## Links

A link is a line of link-coloured text that runs a function when it is activated. Ruwel has
Jewel's two kinds:

| Ruwel | Jewel | What it is |
| --- | --- | --- |
| `link` | `Link` | A link. |
| `external_link` | `ExternalLink` | A link with the external link icon after its text, for a target outside the app. |

```rust
external_link(s, t, icons, scale, "docs", "Documentation", true, |s| s.open_docs())
```

A link does not open anything by itself. It calls your function, and your app opens the target.
The function may be a closure that captures what it needs, such as the row the link is in.
Jewel's `ExternalLink` can also take a URI and open it in the browser; in Ruwel, your function opens
the URI. Accessibility tools see a link as a button, as in Jewel.

A link is laid out where its parent puts it. A Rune column stretches its children to its width, so
put a link in a row when it sits in a column. Otherwise its focus halo spans the column.

### What a link draws

A link's style is `theme.link`, which follows Jewel's `IntUiLinkStyling`. The text takes the link
colour of its state, and it is underlined while the pointer is over it. An external link adds the
theme's 16-point external link icon right after the text. A disabled link greys its text, and an
external link also greys its icon with the theme's disabled appearance.

`link_with_style` and `external_link_with_style` take a `LinkStyle` of their own instead of
`theme.link`, as Jewel's `Link` and `ExternalLink` take a `style`, and an `on_click` that takes the
transaction. The Got It tooltip's links use the theme's link style with their own colours. `links_given_a_style_take_its_colour` checks it.

Ruwel draws the underline itself, from the font's metrics, so it sits where Jewel puts it. Rune's
own text underline is a fixed 2 points below the baseline and 1 point thick. Jewel takes the
underline's position and thickness from the font, and Inter's is thinner and higher.

![Links in a light and a dark block: Docs with the external link icon, Website, and a disabled Offline. The light block also has the green link Seen](img/links.png)

### The visited colour

A link that was activated takes `content_visited` of its `LinkColors`, with the pointer, a key or assistive technology. This holds for
`link`, `external_link` and `dropdown_link`. The order is disabled, pressed, hovered, focused, visited, normal, as in Jewel. The
built-in themes use the normal colour for it, so you see it only if your theme sets another one.

`Ix` keeps the visit by the link's key. As in Jewel, a link forgets it when it goes from the window or is disabled, also when it
comes back later. The links inside a Markdown text have no visited colour, as in Jewel.

A link has its focused colour only when the keyboard moved the focus to it, not after a click, as in Jewel.

One thing differs: in Jewel, the underline of a pressed link keeps the hovered colour (`docs/JEWEL_FINDINGS.md`). Ruwel draws it in
the colour of the text.

### How a link is activated

Links are activated the same way as buttons. The pointer activates one on release, and Space or
Enter activates it once when the key comes up. Repeats of a held key do nothing. If focus moves on
while the key is down, the press ends without activating the link. A link that is disabled while
the key is down does not activate when the key comes up, and does not show the press when it is
enabled again. A disabled link takes no input, and Tab skips it.

A click focuses a link without drawing the focus halo. The halo appears only when the keyboard moves
focus to the link, as in Jewel, which counts a link as focused only in keyboard input mode.

![The light block's Docs link focused from the keyboard, with the focus halo around its text and icon](img/links-focused.png)

### What Ruwel's external link does not have yet

A right-click on Jewel's external link opens a menu with "Open link in browser" and "Copy link
address". Ruwel has no popup menus yet (epic #8), so its external link has no menu.

### How links are tested

The `links` parity fixture shows the links in the first image, in a light block and a dark block.
The parity run compares their trees, their pixels and their behaviour with Jewel's, at rest and in
their hovered and pressed states. Its four scenarios are `click_and_keyboard`, `press_and_hover`,
`held_keys` and `visited`. The last one uses the link Seen, which has a colour of its own for
each state. After every step, the parity run compares how many times each kind of link was activated, and the focus, with Jewel's.

The tests in `rune-intui/src/ruwel/link.rs` cover the keyboard rules, a link disabled during a held
press, the focus halo after a click and after Tab, the icon's place, and the underline's position.

The showcase's Links page has an external link, a link and a disabled external link.

## Sliders

A slider picks a value from a range with a thumb that moves along a track. It matches Jewel's
`Slider`. A slider can be continuous, or it can have steps: a slider with steps puts tick marks
under its track, and its thumb always comes to rest on one of them.

```rust
slider(s, t, "volume", s.volume, (0.0, 100.0), 0, true, |s, v| s.volume = v, |s| s.save())
```

The slider does not change its own value. It calls your first function with each new value, and
your app then shows that value. Both functions may be closures that capture what they need, such as
the row the slider is in. Your second function runs when a change finishes: at the end of a
click or a drag, and when a key comes up. Accessibility tools see a slider, with its value and its
range.

Give the slider its width, as the example in the showcase does with `.w(240.0)`. It is never
narrower than 100 points.

### What a slider draws

A slider's style is `theme.slider`, which follows Jewel's `IntUiSliderStyling`. The track is a
4-point line with round ends, and the part before the thumb is filled with the accent colour. The
thumb is a 14-point circle with a 1-point border. Hovering the thumb, pressing it and disabling the
slider change the thumb's border colour. With focus, the thumb draws the focus outline in place of
its border.

A slider with steps draws a tick mark under each step and at both ends, 11 points below the track.

![Sliders in a light and a dark block: a continuous slider at the middle, a slider with three steps at its second tick, and a disabled slider](img/sliders.png)

### How a slider is used with the pointer

A click on the slider moves the thumb to the click when the pointer comes up. A press alone does
not move it. A drag moves the thumb with the pointer, and past either end the thumb stays at that
end. While the drag lasts, the thumb shows the pressed colour. Hovering the thumb, not the track,
shows the hovered colour.

On a slider with steps, the thumb goes to the nearest step when the click or the drag ends. Both a
click and a drag call your second function once, when they end.

As in Compose, a drag starts once the pointer has moved an eighth of a point along the track, and
the thumb then stays that eighth of a point behind the pointer.

### How a slider is used with the keyboard

With focus, a slider takes these keys:

| Key | What it does |
| --- | --- |
| Right or Up | Adds a step. |
| Left or Down | Takes a step away. |
| Home | Goes to the start of the range. |
| End | Goes to the end of the range. |
| Page Down | Adds a page of steps. |
| Page Up | Takes a page of steps away. |

A slider without steps moves by 1% of its range per step. A page is a tenth of the steps, and
never fewer than 1 or more than 10 of them. Page Up taking steps away is Jewel's behaviour.

The keys act when they go down, and each repeat of a held key acts again. Your second function
runs once when the key comes up. Space and Enter do nothing. A slider that is disabled while a key
is held takes no more of that key, and it shows no press or focus when it is enabled again. A
disabled slider takes no input, and Tab skips it.

As in Jewel, a slider takes focus when a click or a drag on it ends, not when the pointer goes down.
While a drag lasts, focus stays where it was, so the thumb shows focus only after the drag. Rune
focuses the focusable element around a pressed one, so the element that takes focus lies behind the
track and the thumb, and the slider asks for focus with `Tx::focus` when the gesture ends.

![The light block's continuous slider with focus, after Right moved it four steps](img/sliders-focused.png)

### How sliders are tested

The `sliders` parity fixture shows the sliders in the first image, in a light block and a dark
block. The parity run compares their trees, their pixels and their behaviour with Jewel's. Its
four scenarios are `keyboard`, `held_keys`, `pointer` and `unfocused_drag`. In `pointer`, two drags on the slider
with steps end close to the middle between two steps, one on each side. In `unfocused_drag`, a drag
on a slider without focus compares the focus at the press, during the drag and after it. After every step, the
parity run compares each slider's value, in thousandths, and the number of finished changes with
Jewel's.

The tests in `rune-intui/src/ruwel/slider.rs` cover the steps and pages, held keys, a slider
disabled during a held key, a click, a drag inside and past the slop, snapping to a step, and the
slider's accessibility tree. The state table in `rune-intui/src/ruwel/theme/state_table.rs` checks
the thumb's colours against Jewel's in every state.

You can try sliders on the showcase's Sliders page. Its first slider sets a volume from 0 to 100,
its second sets a zoom in three steps, and its third is disabled. Each value shows below its slider.

## Tooltips

A tooltip is a small popup with text that shows while the pointer rests on a control. Ruwel's
tooltip is Jewel's `Tooltip`, with the `JewelTooltipArea` it is built on, in
`rune-intui/src/ruwel/tooltip.rs`. Like Ruwel's other popups ([popups.md](popups.md)), it is a
native popup window, so a long tooltip can reach past the window's edge.

![The showcase's Tooltips page in the light theme: the selected Show as list icon action button with its tooltip, "Show as list", 16 points below the pointer](img/tooltips.png)

![The same page in the dark theme](img/tooltips-dark.png)

A tooltip takes four pieces:

| Ruwel | What it does |
| --- | --- |
| `TooltipState` | The state of one tooltip area. Keep one per area in your app's state. |
| `tooltip_area` | Wraps a control. It starts the wait when the pointer enters or moves, and hides the tooltip when the pointer leaves or presses. |
| `tooltip_popup` | Draws the open tooltip. Attach it at the window root, after everything it covers. It returns `None` while the tooltip is closed. |
| `TooltipState::poll` | Steps the tooltip's timers. Call it from your app's poll hook. |

`tooltip_text` draws the text in the tooltip's colour, and wraps it at the window's width.

### How to add a tooltip

Wrap the control in a tooltip area. The area takes a function that returns the area's state:

```rust
let settings = button(s, t, "settings", "Settings", ButtonKind::Outlined, true, |s| s.clicks += 1);
let area = tooltip_area(&t.tooltip, |s: &mut App| &mut s.settings_tip, settings);
```

The function that reaches the tooltip's state may be a closure that captures what it needs, such as
the row the area is in: `move |s: &mut App| &mut s.rows[i].tip`.

Then draw the tooltip at the window root. The popup is anchored to the control by its key, here
`"settings"`:

```rust
if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "settings", "settings_tip",
    &s.settings_tip, || tooltip_text(t, &t.tooltip, scale, "Opens the project settings")) {
    root = root.child(p);
}
```

The tooltip opens at the pointer, moved by the placement's offset. `t.tooltip.metrics.placement`
is the tooltip style's placement: 4 points right of the pointer and 24 points below it. Jewel's icon
action buttons use another placement, 16 points below the pointer. For those buttons, pass
`icon_action_tooltip_placement()` instead:

```rust
let list = selectable_icon_action_button(s, t, icons, scale, "list", "Show as list", AllIconsKeys::Actions::ListFiles,
    s.view == 0, true, |s| s.view = 0);
let area = tooltip_area(&t.tooltip, |s: &mut App| &mut s.list_tip, list);
// At the window root:
let placement = icon_action_tooltip_placement();
if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &placement, "list", "list_tip", &s.list_tip,
    || tooltip_text(t, &t.tooltip, scale, "Show as list")) {
    root = root.child(p);
}
```

### The timer and the poll hook

A tooltip waits before it shows, and it hides itself some time after it shows. Both timers run on
the window's clock, so your app's poll hook has to step them. `TooltipState::poll` takes the
tooltip's style, the clock in seconds and `Ix::presses`. It returns whether the state changed, and
when the next timer is due. Ask Rune to wake the poll hook at that time with `Tx::wake_at`:

```rust
fn poll(s: &mut App, clock: f64, tx: &mut rune::Tx) -> bool {
    let (changed, next) = s.settings_tip.poll(&theme(s).tooltip, clock, s.ix.presses);
    if let Some(at) = next { tx.wake_at(at) }
    changed
}
```

The poll hook then runs only when a timer is due. It does not run on every frame.

### When a tooltip shows and hides

Ruwel uses the timings of Jewel's tooltip style:

- The tooltip shows 500 ms after the pointer enters the control or moves over it, while no mouse
  button is held. A move during the wait doesn't start the wait again.
- The tooltip stays at the point where it opened while the pointer moves. When the tooltip would
  cross the edge of the window, Ruwel moves it to the other side of the pointer.
- The tooltip hides when the pointer leaves the control, and when any mouse button goes down on the
  control. After the button comes up, the next move starts the wait again.
- The tooltip hides itself 10 seconds after it shows, and it doesn't come back while the pointer
  stays on the control.

The tooltip's popup takes no focus, so the keys and the focus stay with the control.

A longer tooltip is at most as wide as the window, and its text wraps there:

![The showcase's Tooltips page with the label's tooltip open: two lines of text, as wide as the window](img/tooltips-label.png)

### What tooltips do not do yet

- A press of the right or the middle button in a text field is not checked against Jewel yet. A
  press of the primary button in a text field hides the tooltip, as on any other Ruwel control
  (#285).
- The tooltip does not show when a control gets the keyboard focus. Jewel's tooltip area doesn't
  either: it shows on hover only.
- In a light theme, Jewel gives the content of a tooltip with a dark background a dark theme
  (`OverrideDarkMode`). Ruwel gives that content only the tooltip's text colour.

### How tooltips are tested

The `tooltips` parity fixture has an outlined button in a light and a dark block, and a label and a
slider with tooltips in the light block. The `icon_action_tooltips` fixture has the three kinds of
icon action buttons, each with a tooltip, in both blocks. The `tooltip_text_field` fixture has a
text field with a tooltip. It is a fixture of its own because Ruwel's text field does not yet look
like Jewel's (#6). The fixtures are timed: their clock moves only in the scenarios' clock steps, so
the parity run sees the tooltip at the same moment on both sides. Their scenarios cover the wait, a
press, leaving the control, the auto-hide, and a press on the label, on the slider and in the text
field.

The unit tests in `rune-intui/src/ruwel/tooltip.rs` cover the placement and the timers. The
showcase's test `the_tooltips_page_shows_and_hides_its_tooltips` rests the pointer on an icon action
button with the showcase's own poll hook.

You can try tooltips on the showcase's Tooltips page. It has four icon action buttons, a button and
a label, each with a tooltip.
