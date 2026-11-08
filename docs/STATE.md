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
| `LinkColors` | `content_for` | `choose` (Ruwel has no visited state yet) |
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

In an inactive window, only the window chrome changes colour in Jewel 0.42:

- the title bar uses `titleBar.colors.inactiveBackground`;
- the window border uses `decoratedWindow.colors.borderInactive`.

The spike components do not change. Every spike style passes its normal colour as `chooseValue`'s
`active` value. Jewel's buttons, checkboxes, radio buttons, links and text fields also never clear
their `Active` bit. Ruwel still feeds window activation into `ComponentState::active`, so a future
component whose style has a different active colour gets it without new wiring.

### Buttons in an inactive window

An inactive window draws the buttons as an active window does. A focused button keeps its focus
ring. The one difference from Jewel is hover: Ruwel ends it when the window loses focus.

| What | Jewel | Ruwel | How it was checked |
| --- | --- | --- | --- |
| Button colours | Unchanged | Unchanged | Source: every button style passes its normal colour as the `active` value. Parity scenario `scenarios/buttons/inactive_window.json`. |
| Focus and focus ring | Kept | Kept | Source: Compose's `ComposeSceneMediator.focusLost` does not release focus when the loss is temporary, and AWT reports the deactivation of the whole app as temporary. On screen at 2x, Jewel's OK stays focused while another app is in front, and after the oracle comes back. Rune keeps element focus in `Runtime::window_focus(false)`. The parity scenario observes `focused` after every step. |
| Hover on the element under the pointer | Kept | Ended | Source: Compose sends no hover exit on a focus loss. On screen and headless, Jewel's OK stays hovered. Rune's `window_focus(false)` makes the pointer leave the window, so the hover ends. |
| Hover after the pointer moves | Follows the pointer | Follows the pointer | Parity scenario: the pointer moves to Cancel while the window is inactive. |

Ruwel cannot keep the hover. Rune reports the hover exit before it reports the window focus
change, in the same way as for a pointer that leaves the window. So Ruwel cannot tell the two apart
when the exit arrives. The difference is recorded in `parity/allowed_differences.json` as the
`inactive-window-ends-hover-*` entries (issue #59). A fix needs Rune to keep the pointer, or to
report the focus change first.

To see it, open the showcase, focus OK with Tab and click another window. The Buttons page then
says that the window is inactive. `cargo run --bin showcase -- --snap out.png --scene buttons-inactive`
draws the same page headless.

These things are not covered yet:

- The title bar's inactive colour has no parity scenario: the buttons fixture has no title bar.
  The showcase tests check it against Jewel's styling dump.
- Compose hides a focused text field's caret while the window is inactive. Ruwel does not check
  this yet.

## Tests

| Test | What it checks |
| --- | --- |
| `theme::state_table` | Each table row is one state combination with the dump key Jewel picks. The tests compare Ruwel's colour with the dump value, for every theme and every spike component, for both active and inactive windows. One test draws the buttons, link, checkbox and radio button in every forced state and checks the drawn fill and text colour. |
| `showcase::tests` | The showcase drawn headless: the title bar fill changes to `inactiveBackground` when Rune reports that the window lost focus, and back when it regains focus, in all three themes. The button fills and OK's focus stay the same in an inactive window. |
| `fixtures::buttons::tests` | The inactive-window scenario through Rune's `Runtime`: OK keeps focus, hover ends when the window loses focus and follows the pointer afterwards, and `window_active` follows each `window` step. |
| Parity scenario `buttons/inactive_window` | Tree, behaviour and pixels against Jewel, headless and on screen: focus OK with a click, deactivate, capture, move to Cancel, capture, reactivate, capture. |
| `interaction::tests` | The two rules over all 32 combinations of enabled, focused, hovered, pressed and active, and how `Ix` reports window activation. |

The table rows are Jewel's `when` blocks written out, not generated from Ruwel's code. A change to
either rule makes at least one row fail.
