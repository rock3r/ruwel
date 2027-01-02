# Event Handlers, Keyboard Routing, and Pointer Gestures

## Contents

- [Handlers That Add Up and Handlers That Replace (`#488`)](#handlers-that-add-up-and-handlers-that-replace-488)
- [Combining Handlers with `ruwel::interactive`](#combining-handlers-with-ruwelinteractive)
- [Button Keyboard Activation (`Space` vs. `Enter`) and
  `tx.by_keys()`](#button-keyboard-activation-space-vs-enter-and-txby_keys)
- [Key Routing Order: `key_layer`, `on_key_preview`, and
  `on_key`](#key-routing-order-key_layer-on_key_preview-and-on_key)
- [Pointer Drags and Cancellation (`Drag::cancelled`)](#pointer-drags-and-cancellation-dragcancelled)

---

## Handlers That Add Up and Handlers That Replace (`#488`)

`on_hover_change`, `on_hover_change_any`, `on_focus_change`, `on_window_focus` and the `on_pointer_move*` setters replace the
handler the element has. To add one and keep the first, use `chain_on_focus_change` (Rune), or `chain_on_hover_change`,
`chain_on_hover_change_any`, `chain_on_window_focus`, `chain_on_pointer_move_local` and `chain_on_pointer_move_any` from the
trait `ruwel::ChainHandlers`. The handlers run in the order they were set (`#488`, `#561`). Ruwel sets its own this way. So an
app may set its own `on_window_focus` or `on_pointer_move_local` on the root before `ruwel::track_window_activation` wires it,
or add them after it with `chain_on_*`, and `Ix::window_active` keeps following the window.

Every other `El` event builder stores a single `Option<Rc<...>>` callback on the element, and a second call replaces
the first with no compiler warning:

- Upstream `rune`: `on_press` / `on_press` (same press slot), `on_secondary_press`, `on_click`, `on_drag`, `on_key`,
  `on_key_up`, `on_layout`, `on_visible`, `on_scroll`
- Also upstream `rune`: `on_key_preview`, `key_layer` / `key_layer_up`, `on_mount`, `on_any_press`
- Also upstream, on the `App`: `App::on_window_pointer`, which hears each button go down and up anywhere in the window

For these, combine both actions inside one closure:

```rust
let item = rune::row()
    .key("item")
    .focusable(true)
    .on_press(|s: &mut AppState, tx: &mut Tx| {
        tx.instant();
        s.runs += 1;
        s.last_action = Some("item");
    });
```

## Combining Handlers with `ruwel::interactive`

`ruwel::interactive::<S>(el, key, enabled)` attaches three handlers onto `el`: `on_hover_change`, `on_drag`, and
`on_focus_change`. Note that `ruwel::Ix` exposes public fields (`ix.hovered`, `ix.pressed`,
`ix.focused`, `ix.press_left`, `ix.focus_requested`) and `ix.state(key, enabled)` — it has **no** `set_hovered` or
`set_focused` methods.

Follow these rules when you need custom hover or focus behaviour on a `ruwel::interactive` control:

1. **Read `Ix` in `view` first:** When you only need to show a preview or change styling while hovered or focused, read
   `let st = s.ix().state(key, enabled);` (`st.hovered`, `st.focused`) directly in `view` without adding another
   handler.
2. **Add your own hover or focus handler to the control itself:** Set it before `interactive` with `on_*`, or
   after it with `chain_on_*`. Both run together with `interactive`'s, and `Ix` keeps tracking hover and focus. A handler
   added after `interactive` already sees the new state in `Ix`. A plain `on_*` after `interactive` replaces its handler.
3. **Never put `on_focus_change` on an unfocusable wrapper:** `on_focus_change` fires
   **only** on the focused element itself, never on ancestor containers.
4. **Don't add your own `on_drag`:** it replaces `interactive`'s press tracking.

```rust
let btn = rune::row()
    .key("save_btn")
    .focusable(true)
    .on_hover_change(|s: &mut FormState, inside, tx| {
        tx.instant();
        s.details_shown = inside;
    });
let btn = interactive::<FormState>(btn, "save_btn", true)
    .chain_on_focus_change(|s: &mut FormState, focused, tx| {
        if focused {
            tx.instant();
            s.focus_count += 1;
        }
    });
```

## Button Keyboard Activation (`Space` vs. `Enter`) and `tx.by_keys()`

- **AppKit button rule in Rune:** Focusing an element with `.on_press` / `.on_press` and pressing **Space**
  (`Key::Text(" ")`) triggers `on_press` with `tx.by_keys() == true`. Pressing **Return** (`Key::Enter`) triggers
  `.default_button()` in the window, **not** the focused element's `on_press`.
- **`El` has `.on_key(...)` and `.on_key_up(...)` (there is no `.on_key_down_tx`):** To activate a menu trigger or
  custom button on `Key::Enter` as well, attach `.on_key(|s: &mut S, ev: &KeyEvent, tx| ...)`, ignore repeats with
  `!tx.key_repeat()`, and return `true` when handled.
- **Distinguish keyboard vs. pointer opens with `tx.by_keys()`:** Inside `on_press` (and `on_key`), `tx.by_keys()` is
  `true` for keyboard activation and `false` for mouse/touch presses. Use it to highlight and focus the first menu item
  only on keyboard open, and pair menu item dismissal with `tx.return_focus(trigger_key, s.opened_by_keys)`:

```rust
fn open_menu(s: &mut MenuState, tx: &mut rune::Tx) {
    let by_keys = tx.by_keys();
    s.open = true;
    s.opened_by_keys = by_keys;
    s.selected_idx = by_keys.then_some(0);
    if by_keys {
        tx.focus("file_menu.first", true);
    }
}

let trigger = rune::row()
    .key("file_trigger")
    .role("button")
    .label("File")
    .focusable(true)
    .on_press(open_menu)
    .on_key(|s: &mut MenuState, ev, tx| {
        if matches!(ev.key, rune::Key::Enter) && !tx.key_repeat() {
            open_menu(s, tx);
            return true;
        }
        false
    });

// When closing any menu item, call `tx.return_focus("file_trigger", s.opened_by_keys)`:
// - restores focus without a ring after a mouse open (`s.opened_by_keys == false`), and
// - yields automatically if that menu item also opens a modal with `.autofocus()`.
```

Key names: `rune::Key::{Left, Right, Up, Down}` for the arrows, `Key::Enter`, `Key::Escape`, `Key::Tab`,
`Key::Backspace`, `Key::Home`, `Key::End`, and `Key::Text(" ")` for Space or any typed text. A function key is
`Key::Function(n)` (`Key::Function(8)` for F8). A character typed with ⌘ (Ctrl off macOS) arrives as
`Key::Command(c)`, lowercased (`Key::Command('p')` for ⌘P), with `mods.shift`, `mods.alt` (⌥) or `mods.ctrl` set
when those were held too; `KeyEvent::is_command` also matches Cmd-Space, which arrives as `Text(" ")`. Modifiers are
`rune::Mods { shift, cmd, alt, ctrl, logo }`: `cmd` is the primary shortcut modifier (⌘ on macOS, Ctrl elsewhere),
`logo` the Super/Windows key.

- **Window shortcuts go in `AppSpec::on_key`, not on the root `El`:** keys bubble from the focused element outward
  (see the routing order below), so an `.on_key(...)` on the root element hears nothing while no element has focus,
  or after the focused element unmounts. `AppSpec::on_key` gets the keys the focused control left, and every key
  while nothing has focus (`tx.focused()` says which); return `true` to consume one. In a headless test set
  `rt.on_key = Some(on_key)` to the same function.

## Key Routing Order: `key_layer`, `on_key_preview`, and `on_key`

On each key-down, patched `rune` routes keys in this exact order:

0. **Window hook — `App::on_key_capture`:** Runs once for the window, before every element.
1. **Active `El::key_layer`:** The last mounted, non-exiting, reachable `key_layer` in tree order
   intercepts keys while focus stays behind a focusable popup. Only this one layer gets the key. With
   `modal_exempt(true)` on the same element it also hears keys while a modal is open: the Layout Inspector takes
   `Escape` this way to cancel pick mode before a modal of the app is dismissed (#560). Ruwel's `window_bar` has
   such a layer while no popup is open, so put an app's own `key_layer` after the bar in the tree, and keep it there
   only while it can take a key.
2. **Preview pass — `El::on_key_preview`:** Runs from the **outermost ancestor down to the focused
   element** (even when focus is inside a `text_input`). Returning `true` consumes the key before descendants see it.
   Note: the method is `.on_key_preview(...)`, not `.on_key_capture(...)`.
3. **Focused `text_input` editing:** Handles typing and navigation keys left unconsumed by previews (except `Escape`,
   which bubbles).
4. **Bubble pass — `El::on_key`:** Runs from the **focused element outward** to the root.

Use `.on_key_preview` whenever an outer banner, tooltip anchor, or container must intercept
`Key::Escape` before a focused child control's `.on_key` handler consumes it.

## Pointer Drags and Cancellation (`Drag::cancelled`)

`El::on_drag(|s: &mut S, d: &mut Drag, tx: &mut Tx| ...)` reports `d.phase` as `Phase::Down`, `Phase::Move`, or
`Phase::Up` (`Phase` has no `Cancel` variant).

- Pressing `Escape` during an active drag or losing window focus cancels the gesture and immediately dispatches one
  final `Phase::Up` with **`d.cancelled() == true`**.
- Always check `if d.cancelled()` on `Phase::Up` to restore the pre-drag value instead of committing the cancelled drag:

```rust
el().key("splitter").on_drag(|s: &mut SplitState, d: &mut rune::Drag, _tx| match d.phase {
    rune::Phase::Down => s.start_w = s.sidebar_w,
    rune::Phase::Move => s.sidebar_w = (s.start_w + d.dx).max(140.0),
    rune::Phase::Up => {
        if d.cancelled() {
            s.sidebar_w = s.start_w;
        } else {
            s.saved_w = s.sidebar_w;
        }
    }
})
```
