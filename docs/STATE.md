# Component state and colour resolution

Every Ruwel component turns its state into colours in one way: it builds a `ComponentState`, then
asks its style's colour struct for each colour. The priority rules live in one place,
`rune-intui/src/ruwel/interaction.rs`. This is how Jewel does it, and the unit tests check every
state combination against Jewel's styling dump.

```mermaid
flowchart LR
    rune["Rune events<br/>hover, drag, focus, window focus"] --> ix["Ix<br/>(app state)"]
    ix -- "Ix::state(key, enabled)" --> st["ComponentState"]
    comp["component<br/>(checked, selected)"] -- "with_selected" --> st
    st --> colors["style colours<br/>background_for, content_for,<br/>border_for, caret_for"]
    colors -- "choose / choose_border" --> color["Color"]
```

## The state

`ComponentState` has the seven flags of Jewel's `CommonStateBitMask`
(`foundation/.../state/CommonStateBitMask.kt`):

| Flag | Set by | Jewel |
| --- | --- | --- |
| `enabled` | the component's `enabled` argument | `Enabled` |
| `focused` | `Ix`, from Rune's `on_focus_change` | `Focused` |
| `hovered` | `Ix`, from Rune's `on_hover_change`; masked while a press has left the element | `Hovered` |
| `pressed` | `Ix`, from Rune's `on_drag` while the pointer is inside | `Pressed` |
| `active` | `Ix::window_active`, from Rune's `on_window_focus` | `Active` |
| `selected` | the component: a checked checkbox, a selected radio button | `Selected` |
| `indeterminate` | the component (no Ruwel component sets it yet) | `Indeterminate` |

The default is Jewel's `ButtonState.of()`: enabled and active, every other flag off. As in Jewel's
bit mask, an indeterminate checkbox has both `selected` and `indeterminate` set.

App state holds the flags in an `Ix`, which the app reaches through the `HasIx` trait. The
`interactive` helper wires hover, press and focus for one element. `Ix::forced` overrides one
element's state, for fixtures that check colour resolution alone.

## Keys built at run time

`Ix` names each control by its key, a `UiKey` (#524). A control's key can be:

- a string literal, such as `"ok"`;
- a `String` built at run time, such as `format!("row_{id}")`;
- a key and an index, such as `("open", i)`, which is the key `"open_i"`.

So a row of controls built from the app's data keys each control on its own:

```rust
for (i, name) in files.iter().enumerate() {
    row = row.child(button(s, t, ("open", i), format!("Open {name}"), ButtonKind::Outlined, true,
        move |s: &mut App| s.open(i)));
}
```

The simple controls take `impl Into<UiKey>` (#525): buttons, icon buttons and `IconButton::new`,
links, badges, chips, checkboxes, radio buttons, the on/off button and the slider. Composite controls,
such as menus, `dropdown_link`, combo boxes, popups, tabs, splits and text fields, still take
`&'static str` keys (#526).

A key must be unique in a frame: it is the element's identity in Rune, which carries its state, focus,
animations and accessibility node. Ruwel builds keys two ways. The `i`th of a series takes `_i` after
the series' key, as `("open", i)` does and as a combo box's items are `<popup_key>_<i>`. A fixed part
of a component takes `.<part>` after the component's key, as a search field's clear button is
`<field>.clear` (#494).

`Ix` reads a key as a `str`: `ix.state(&key, enabled)` takes a borrowed key, and
`ix.focused.as_deref() == Some("open_2")` compares the focused control's key.

The Buttons page of the showcase has a row of buttons keyed this way.

## A control that unmounts

Rune tells no handler of an element that unmounts, so `Ix` keeps whatever it held for the control's
key: the focus, the hover and the press it had when it went. In Compose a node that leaves the
composition loses its focus, and comes back unfocused, unhovered and unpressed. So `interactive`
gives a control whose key `Ix` holds an `on_mount` handler (#555): as the control mounts again, `Ix`
drops the hover and the press it held for the key, and the focus too unless Rune has given the
control the focus again. The control comes back drawn without a focus outline, as Jewel's does, and
Enter doesn't reach it, since Rune didn't give it the focus. Tab focuses it again as usual.

Only a control whose key `Ix` holds gets the handler: `Ix::state` notes it as the control reads its
state, just before it calls `interactive`. Rune commits again after a frame that mounts an element
with `on_mount`, so a handler on every control would cost a commit each time a list row scrolls into
view. Rune also runs the handler as an element on screen first carries one, in the commit that first
finds the key held; `Ix` notes that commit for each held key, and the handler drops nothing in it or
the one after, since a control that went and came back was missing from one commit at least.

An app that sets `on_mount` on a control built with `interactive` replaces Ruwel's handler while
the control holds state: put the app's own on an element around the control.

The `remount` behaviour fixture (`rune-intui/parity/src/fixtures/remount.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/RemountFixture.kt`) removes a focused button and adds it back,
and compares the focus, the clicks and the image with Jewel's at each step.

## A control removed or disabled during a gesture

What `Ix` holds for a control that goes, or is disabled, while the pointer is on it, it is pressed
or it has the focus (#443). Each line is checked frame by frame in
`rune-intui/src/ruwel/scoped_motion_tests.rs`.

**Removed while pressed** (`a_control_removed_while_pressed_comes_back_unpressed`):

- Rune draws nothing of it from the frame of the commit that removes it: an instant commit plays no
  exit.
- Rune ends its hover, and its focus goes nowhere (`Cx::no_focus_rescue`).
- The release that follows clicks nothing, as in Compose, where a node that left the composition
  gets no more input.
- `Ix` keeps the press and the focus of the removed key, as Rune tells no handler of the element
  that goes. Nothing draws them. Code that reads `Ix::pressed` or `Ix::focused` directly sees the
  removed key until the control mounts again or another control takes the press or the focus.
- As it mounts again, `Ix` drops both in that commit (see [A control that unmounts](#a-control-that-unmounts)):
  it draws unpressed and unfocused in its first frame back, and hovered in the next if the pointer
  is on it.

**Disabled while hovered, focused or pressed**
(`a_control_disabled_while_hovered_and_focused_draws_disabled_at_once`,
`a_control_disabled_while_pressed_drops_the_press_on_release`). Jewel's `hoverable`, `clickable` and
`focusable` end their hover, press and focus when `enabled` turns false, and so does Ruwel:

- `Ix` drops the hover and the press in the commit that disables the control, so it draws as a
  disabled control at rest from the first frame. Rune tells the element nothing, so `interactive`
  gives a disabled control that `Ix` still holds a child of no size, with a mount handler that drops
  them: the child mounts in that commit, and goes once `Ix` no longer holds the control.
- Rune takes the focus from the disabled element in the next frame, and `Ix` hears it through
  `on_focus_change`, which a disabled control keeps.
- The release of a press that began on it clicks nothing.
- `Ix::state` also reports a disabled control as neither hovered nor pressed.
- Enabled again with the pointer still on it, it is hovered after the pointer next moves. The
  `disable` fixture enables it with the pointer away, so this case is not compared with Jewel.

The `disable` behaviour fixture (`rune-intui/parity/src/fixtures/disable.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/DisableFixture.kt`) disables a focused button under the
pointer, and a pressed one, and compares the focus, the hover, the clicks and the image with Jewel's
at each step (`scenarios/disable/under_the_pointer.json`).

## What a press snaps

Every Ruwel handler that changes `Ix` or a control's value calls `tx.instant()`. Rune applies it to
the whole commit, the app's own changes in the same handler too. A section the press opens
animates on its own with `animated_section`, which the app's poll steps on Compose's tween (see
[A checkbox that opens an animated section](controls.md#a-checkbox-that-opens-an-animated-section)).
An app that wants Rune's springs for the layout the press changes marks it with `El::keeps_motion`:

```mermaid
flowchart LR
    press["press on a checkbox"] --> h["Ruwel's handler:<br/>tx.instant(), Ix, on_toggle"]
    h --> c["one commit"]
    c --> out["outside keeps_motion:<br/>layout, entrances and colours land"]
    c --> keep["inside keeps_motion:<br/>layout and entrances move on springs,<br/>colours land"]
```

## The two priority rules

Jewel has two orders in which state flags win. Ruwel has both on `ComponentState`, and nowhere else:

| Rule | Order | Jewel source | Used for |
| --- | --- | --- | --- |
| `choose` | disabled, pressed, hovered, focused, active, normal | `FocusableComponentState.chooseValue` | backgrounds, content, link colour, all text field colours |
| `choose_border` | disabled, focused, pressed, hovered, normal | `ButtonColors.borderFor` | button borders |

The difference matters for a focused button under the pointer. Its background is the hovered
background, but its border stays the focused border.

Ruwel has no Swing compatibility mode. Jewel's rules ignore pressed and hovered in that mode, so
Ruwel always follows the standalone behaviour.

Each colour struct in the theme has methods named after Jewel's:

| Struct | Methods | Rule |
| --- | --- | --- |
| `ButtonColors` | `background_for`, `content_for`, `border_for` | `choose`, `choose`, `choose_border` |
| `LinkColors` | `content_for` | disabled, pressed, hovered, focused, visited, normal |
| `TextFieldColors` | `background_for`, `content_for`, `border_for`, `caret_for` | `choose` |
| `CheckboxColors` | `content_for` | disabled, then selected (not indeterminate), then normal |
| `RadioButtonColors` | `content_for` | disabled (selected or not), selected and hovered, selected, hovered, normal |
| `TitleBarColors` | `background_for(active)` | inactive background when the window is not active |
| `DecoratedWindowColors` | `border_for(active)` | inactive border when the window is not active |

A component must call these methods. It must not compare state flags to pick a colour itself.

## Window activation

Jewel tracks window activation with `Modifier.trackWindowActivation`
(`foundation/.../modifier/Activation.kt`). Ruwel's equivalent is `track_window_activation` on the
app's root element. It sets `Ix::window_active` from Rune's `on_window_focus`. A headless run never
reports window focus, so it draws an active window.

A component's `active` state follows Jewel's `onActivated`. It is true only when the app tracks
activation and its window is active. Without tracking, Jewel never reports an active component,
whatever the window does. Ruwel records tracking in `Ix::tracks_activation`. An app that tracks
activation starts its state with `Ix::tracking_activation()`, because Rune reports the window's
focus only when it changes. `track_window_activation` also sets the flag when the first report
arrives. Of the controls so far, only a selected icon button looks different when it is active: it
turns blue.

In an inactive window, only the window chrome changes colour in Jewel (the two values below were checked on 0.43.0; that nothing else changes was checked on 0.42):

- the title bar uses `titleBar.colors.inactiveBackground`;
- the window border uses `decoratedWindow.colors.borderInactive`. In Int UI it has the same value
  as the active border, so the border does not change.

### The title bar in an inactive window

Ruwel's title bar is `ruwel::title_bar` (`rune-intui/src/ruwel/title_bar.rs`). It draws what
Jewel's `TitleBarImpl` draws (`decorated-window/.../window/TitleBar.kt`). The table lists every
title bar value and whether it follows window activation. It was checked in the Jewel source at
version 0.43.0 and in the 0.43.0 JAR's bytecode with `javap`.

| Value | Follows activation | Jewel source (`TitleBar.kt`) |
| --- | --- | --- |
| Bar fill | Yes: `inactiveBackground` while the window is inactive | line 102, `style.colors.backgroundFor(state)` |
| Both ends of the project-colour gradient | Yes: the same resolved background | lines 106-120 |
| Dark mode of the content, for icons | Yes: `background.isDark()` of the resolved background | line 141, `OverrideDarkMode` |
| Content colour (title text) | No: `titleBar.colors.content` | line 137 |
| Border under the bar | No: `titleBar.colors.border` | line 156 |
| Dropdown and icon button colours | No | `IntUiTitleBarStyling.kt` |

In all three Int UI themes the inactive background is as dark, or as light, as the active one, so
the icons keep their variant. Ruwel uses Jewel's `isDark` rule (contrast against black under 4.5,
a relative luminance under 0.175). Before this, the showcase used a luminance under 0.5, which
differs for mid greys.

On Linux, Jewel also draws the window control buttons with their `Inactive` icons
(`TitleBar.Linux.kt` line 103). Ruwel draws no window control buttons yet.

The parity fixture `title_bar` cannot use Jewel's `TitleBar` itself. That composable needs a real
`ComposeWindow` (the headless oracle has none), and on macOS it also sets up the JetBrains
Runtime's custom title bar. So the Jewel fixture (`jewel-oracle/.../fixtures/TitleBarFixture.kt`)
copies the drawing part of `TitleBarImpl` and calls Jewel's own `backgroundFor`, `isDark` and
`OverrideDarkMode`. It reads activation from `LocalWindowInfo.isWindowFocused`, which the `window`
step sets headless, and which Compose takes from the window's focus on screen.

So the fixture checks Ruwel against Jewel's own colour choices and Jewel's drawing of the bar. It
does not cover these parts of Jewel's `TitleBar`:

- the macOS integration with the JetBrains Runtime: the custom title bar, the space it keeps for the
  traffic lights, and the full-screen control colours (`TitleBar.MacOS.kt`);
- the Linux and Windows title bars, including the Linux window control buttons and their
  `Inactive` icons (`TitleBar.Linux.kt`, `TitleBar.Windows.kt`);
- the title bar's measure policy, which places content with `TitleBarScope.align` around the
  window controls (`TitleBarMeasurePolicy`). The fixture centres its one title in a `Box` instead.

Headless at 2x, the Rune and Jewel renders of the bar, the gradient and the border are identical
(largest channel difference 0, outside the title text) in all three scenario frames. A Ruwel bar in
the active colours would differ by up to 20 on 76 % of those pixels.

The spike components do not change. Every spike style passes its normal colour as `chooseValue`'s
`active` value. Jewel's buttons, checkboxes, radio buttons, links and text fields also never clear
their `Active` bit. Ruwel still feeds window activation into `ComponentState::active`, so a future
component whose style has a different active colour gets it without new wiring.

### Buttons in an inactive window

An inactive window draws the buttons as an active window does. A focused button keeps its focus
ring, and the button under the pointer stays hovered, as in Jewel.

| What | Jewel | Ruwel | How it was checked |
| --- | --- | --- | --- |
| Button colours | Unchanged | Unchanged | Source: every button style passes its normal colour as the `active` value. Parity scenario `scenarios/buttons/inactive_window.json`. |
| Focus and focus ring | Kept | Kept | Source: Compose's `ComposeSceneMediator.focusLost` does not release focus when the loss is temporary, and AWT reports the deactivation of the whole app as temporary. On screen at 2x, Jewel's OK stays focused while another app is in front, and after the oracle comes back. Rune keeps element focus in `Runtime::window_focus(false)`. The parity scenario observes `focused` after every step. |
| Hover on the element under the pointer | Kept | Kept | Source: Compose sends no hover exit on a focus loss. On screen and headless, Jewel's OK stays hovered. Rune's `window_focus(false)` ends the hover, and Ruwel gives it back (see below). Parity scenario, and `showcase::tests::an_inactive_window_keeps_the_hover_until_the_pointer_moves`. |
| Hover after the pointer moves | Follows the pointer | Follows the pointer | Parity scenario: the pointer moves to Cancel while the window is inactive. |

Rune ends the hover when the window loses focus, and reports that hover exit before the window
focus change, in the same commit. A pointer that leaves the window reports only the exit. So
`track_hover` records the control that the pointer left last, with the commit it left in
(`Ix::hover_left`). When `track_window_activation` hears the window lose focus in that same commit,
it gives the hover back to that control (`Ix::hover_kept`). Rune hears no more of that hover, so the
next pointer move or hover ends it, and so does the window's return to active. Rune then hovers
what is under the pointer again on its own (issue #2).

To see it, open the showcase, focus OK with Tab and click another window. The Buttons page then
says that the window is inactive. `cargo run --bin showcase -- --snap out.png --scene buttons-inactive`
draws the same page headless.

The `buttons-inactive`, `buttons-inactive-lightheader` and `buttons-inactive-dark` scenes draw the
inactive title bar in each theme.

This is not covered yet:

- Compose hides a focused text field's caret while the window is inactive. Ruwel does not check
  this yet.

## Your own handlers beside Ruwel's

**After a Ruwel function has set up an element, add your handlers with Rune's `chain_on_*` setters.** Rune's `on_*` setters
replace the handler that is there, and Ruwel's controls need theirs. This is for hover, focus, window focus, pointer
moves and presses anywhere in the window. A handler that you set before the Ruwel function runs stays, so there `on_*` is fine.

```rust
use ruwel::ChainHandlers;

let root = ruwel::track_window_activation(root)
    .chain_on_window_focus(|s: &mut App, active, tx| s.note_window(active, tx));
```

`ruwel::ChainHandlers` adds the setters that Rune does not have in this form.

**An app that sets its own `App::on_key_capture` calls `ruwel::window_keys::capture` from it.** Rune has one such hook for a
window, and `ruwel::fonts::app` sets it. Without the call, Escape no longer ends the inspector's pick mode:

```rust
let app = ruwel::fonts::app(spec()).on_key_capture(|s, key, tx| {
    ruwel::window_keys::capture(s, key, tx) || my_keys(s, key, tx)
});
```

## Tests

| Test | What it checks |
| --- | --- |
| `theme::state_table` | Each table row is one state combination with the dump key Jewel picks. The tests compare Ruwel's colour with the dump value, for every theme and every spike component, for both active and inactive windows. One test draws the buttons, link, checkbox and radio button in every forced state and checks the drawn fill and text colour. |
| `showcase::tests` | The showcase drawn headless: the title bar fill changes to `inactiveBackground` when Rune reports that the window lost focus, and back when it regains focus, in all three themes. Each `buttons-inactive*` scene draws the inactive bar. The button fills and OK's focus stay the same in an inactive window. |
| `fixtures::buttons::tests` | The inactive-window scenario through Rune's `Runtime`: OK keeps focus, hover ends when the window loses focus and follows the pointer afterwards, and `window_active` follows each `window` step. |
| `title_bar::tests` | Only the background and the dark mode follow activation, in every theme. `is_dark` uses Jewel's threshold. A style passed to `title_bar_with_style` is drawn in place of the theme's. The scope carries the style's icon button and dropdown styles in both window states. |
| `fixtures::title_bar::tests` | The title bar scenario through Rune's `Runtime`: the bar fill is `background`, then `inactiveBackground`, then `background` again, and the title keeps the content colour. |
| `TitleBarFixtureTest` (oracle) | The Jewel fixture draws `background` in a focused window and `inactiveBackground` otherwise; the border stays. |
| Parity scenario `title_bar/inactive_window` | Tree, behaviour and pixels against Jewel: an active, an inactive and an active again frame. |
| Parity scenario `buttons/inactive_window` | Tree, behaviour and pixels against Jewel, headless and on screen: focus OK with a click, deactivate, capture, move to Cancel, capture, reactivate, capture. |
| `scoped_motion_tests` | A press on a checkbox or button that opens a `keeps_motion` section: the control draws its end state in the first frame while the section animates. A control removed while pressed, disabled while hovered and focused, and disabled while pressed, frame by frame. |
| `interaction::tests` | The two rules over all 32 combinations of enabled, focused, hovered, pressed and active, and how `Ix` reports window activation. |

The table rows are Jewel's `when` blocks written out, not generated from Ruwel's code. A change to
either rule makes at least one row fail.
