# Event Handlers, Keyboard Routing, and Pointer Gestures

## Contents

- [Single-Slot Handlers and Safe Composition (`#488`)](#single-slot-handlers-and-safe-composition-488)
- [Combining Handlers with `ruwel::interactive`](#combining-handlers-with-ruwelinteractive)
- [Button Keyboard Activation (`Space` vs. `Enter`) and
  `tx.by_keys()`](#button-keyboard-activation-space-vs-enter-and-txby_keys)
- [Key Routing Order: `key_layer`, `on_key_preview`, and
  `on_key`](#key-routing-order-key_layer-on_key_preview-and-on_key)
- [Pointer Drags and Cancellation (`Drag::cancelled`)](#pointer-drags-and-cancellation-dragcancelled)

---

## Single-Slot Handlers and Safe Composition (`#488`)

Every `El` event builder stores a single `Option<Rc<...>>` callback on that element (`#488`):

- Upstream `rune`: `on_press` / `on_press_tx` (same press slot), `on_secondary_press`, `on_click`, `on_hover_change`,
  `on_drag`, `on_key`, `on_key_up`, `on_layout`, `on_visible`, `on_scroll`
- **Ruwel patches** ([ruwel-patches.md](ruwel-patches.md)): `on_focus_change` **(Ruwel patch)**, `on_key_preview`
  **(Ruwel patch)**, `key_layer` / `key_layer_up` **(Ruwel patch)**, `on_mount` **(Ruwel patch)**, `on_any_press`
  **(Ruwel patch)**

Calling the same builder twice on one `El` overwrites the first closure with no compiler warning. On a plain `El`,
combine both actions inside one closure:

```rust
let item = rune::row()
    .key("item")
    .focusable(true)
    .on_hover_change(|s: &mut AppState, inside, tx| {
        tx.instant();
        s.hovered = inside;
        s.tooltip_ready = inside;
    })
    .on_focus_change(|s: &mut AppState, focused, tx| { // (Ruwel patch)
        tx.instant();
        s.focused = focused;
        if focused {
            s.focus_count += 1;
        }
    });
```

## Combining Handlers with `ruwel::interactive`

`ruwel::interactive::<S>(el, key, enabled)` attaches three handlers onto `el`: `on_hover_change`, `on_drag`, and
`on_focus_change` **(Ruwel patch)**. Note that `ruwel::Ix` exposes public fields (`ix.hovered`, `ix.pressed`,
`ix.focused`, `ix.press_left`, `ix.focus_requested`) and `ix.state(key, enabled)` — it has **no** `set_hovered` or
`set_focused` methods.

Follow these three rules when you need custom hover or focus behaviour on a `ruwel::interactive` control:

1. **Read `Ix` in `view` first:** When you only need to show a preview or change styling while hovered or focused, read
   `let st = s.ix().state(key, enabled);` (`st.hovered`, `st.focused`) directly in `view` without adding another
   handler.
2. **Put extra `on_hover_change` on an outer wrapper:** Rune's hover hit-testing includes all descendants and does not
   block clicks. Wrapping `interactive(btn, "save_btn", true)` in `row().key("save_btn.wrap").on_hover_change(...)` runs
   both `Ix` hover tracking on `"save_btn"` and your custom hover callback on `"save_btn.wrap"`.
3. **Never put `on_focus_change` (Ruwel patch) on an unfocusable wrapper, and never overwrite `interactive`'s focus
   handler:** `on_focus_change` **(Ruwel patch)** fires **only** on the focused element itself, never on ancestor
   containers. Do not replace `interactive`'s `on_focus_change` with hand-written `s.ix_mut()` assignments either,
   because `interactive`'s crate-private `focus_change` also tracks `focus_left`, `focused_behind`, `focused_in`, and
   popup scope (`in_popup_scope`). When you need an imperative side-effect on focus entry while keeping `interactive`'s
   handler intact, mount an inert, hidden child conditioned on `s.ix().focused == Some(key)` with `El::on_mount`
   **(Ruwel patch)** and `Transition::none()` (it runs in the same frame before drawing, like Compose
   `LaunchedEffect(focused)`):

```rust
let btn = interactive::<FormState>(btn, "save_btn", true);

let mut wrap = rune::row()
    .key("save_btn.wrap")
    .on_hover_change(|s: &mut FormState, inside, tx| {
        tx.instant();
        s.details_shown = inside;
    })
    .child(btn);

if s.ix().focused == Some("save_btn") {
    wrap = wrap.child(
        rune::el()
            .key("save_btn.on_focus")
            .inert()
            .a11y_hidden()
            .transition(rune::Transition::none())
            .on_mount(|s: &mut FormState, tx| { // (Ruwel patch)
                tx.instant();
                s.focus_count += 1;
            }),
    );
}
```

## Button Keyboard Activation (`Space` vs. `Enter`) and `tx.by_keys()`

- **AppKit button rule in Rune:** Focusing an element with `.on_press` / `.on_press_tx` and pressing **Space**
  (`Key::Text(" ")`) triggers `on_press_tx` with `tx.by_keys() == true`. Pressing **Return** (`Key::Enter`) triggers
  `.default_button()` in the window, **not** the focused element's `on_press_tx`.
- **`El` has `.on_key(...)` and `.on_key_up(...)` (there is no `.on_key_down_tx`):** To activate a menu trigger or
  custom button on `Key::Enter` as well, attach `.on_key(|s: &mut S, ev: &KeyEvent, tx| ...)`, ignore repeats with
  `!tx.key_repeat()`, and return `true` when handled.
- **Distinguish keyboard vs. pointer opens with `tx.by_keys()`:** Inside `on_press_tx` (and `on_key`), `tx.by_keys()` is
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
    .on_press_tx(open_menu)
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

## Key Routing Order: `key_layer`, `on_key_preview`, and `on_key`

On each key-down, patched `rune` routes keys in this exact order:

1. **Active `El::key_layer` (Ruwel patch):** The last mounted, non-exiting, reachable `key_layer` in tree order
   intercepts keys while focus stays behind a focusable in-window popup.
2. **Preview pass — `El::on_key_preview` (Ruwel patch):** Runs from the **outermost ancestor down to the focused
   element** (even when focus is inside a `text_input`). Returning `true` consumes the key before descendants see it.
   Note: the method is `.on_key_preview(...)` **(Ruwel patch)**, not `.on_key_capture(...)`.
3. **Focused `text_input` editing:** Handles typing and navigation keys left unconsumed by previews (except `Escape`,
   which bubbles).
4. **Bubble pass — `El::on_key`:** Runs from the **focused element outward** to the root.

Use `.on_key_preview` **(Ruwel patch)** whenever an outer banner, tooltip anchor, or container must intercept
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
