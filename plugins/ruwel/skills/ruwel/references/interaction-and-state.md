# Write your own control

First look in [components.md](components.md). Many controls take your own content: `button_with`, `checkbox_with`, `chip_with`,
`segmented_control_with`, `IconButton`.

## The contract

`Ix` (through `HasIx`) keeps which control has the pointer, the press and the focus. Never keep a second copy. A control needs all of
these:

```rust
use ruwel::{HasIx, Theme, interactive};
use rune::{El, Key, KeyEvent, Tx, col};

/// A coloured square that the user can press.
fn swatch<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &str, color: rune::Color, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    let st = s.ix().state(key, enabled);
    let colors = &t.button.outlined.colors;
    let border = if st.focused { t.global_colors.outlines.focused } else { st.choose_border(colors.border, colors.border_disabled.unwrap_or(colors.border), colors.border_focused, colors.border_pressed, colors.border_hovered) };
    let (press, by_key) = (on_click.clone(), on_click);
    interactive::<S>(
        col().size(24.0, 24.0).radius(4.0).fill(color).border(1.0, border)
            .role("button").label(label.to_owned()).focusable(enabled).disabled(!enabled)
            .no_focus_ring(), // only because the border above shows the focus
        key, enabled,
    )
    .on_press(move |s: &mut S, tx: &mut Tx| if enabled { tx.instant(); press(s) })
    .on_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
        let pressed = enabled && (ev.key == Key::Enter || ev.key == Key::Text(" ".into()));
        if pressed { by_key(s) }
        pressed
    })
}
```

```rust
// State: color: u32 = 0
swatch(s, t, "red", "Red", rune::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }, true, |s: &mut App| s.color = 1)
```

- **Colours by state:** `st.choose(normal, disabled, focused, pressed, hovered, active)` and
  `st.choose_border(normal, disabled, focused, pressed, hovered)`. `st.with_selected(on)` is for a control that can be on.
- **`tx.instant()`** in the press shows the change in one frame. Without it, the layout around the control moves for some frames.
- **`interactive` comes with** hover, press, focus and the count `Ix::presses`, which hides tooltips. Set `.role(..)` and `.label(..)`
  yourself.

## Handlers

- **Your own hover or focus handler** on an element of `interactive`: set it before `interactive` with `on_hover_change` or
  `on_focus_change`, or after it with `chain_on_hover_change` (`ruwel::ChainHandlers`) or `chain_on_focus_change`. `on_*` after
  `interactive` replaces its handler.
- **A second `on_press`, `on_key` or `on_drag` replaces the first one.** So never add `on_drag` to an element of `interactive`.
- `interactive` can set `on_mount`. Put your own `on_mount` on an element around it.
- More rules: [../../rune/references/handlers-and-input.md](../../rune/references/handlers-and-input.md).

## Keys and labels

- **A key** is `impl Into<UiKey>`: a literal, a `String`, or `("row", 3)` for `row_3`. In a struct, write `"x".into()`, and in a
  `const`, `UiKey::lit("x")`. Only the split layout, the search field, the lists and the trees still take a literal. Never use
  `Box::leak`.
- **Derive the keys of the parts** from the key of the control, such as `format!("{key}.menu")`. No `/` in a key.
- **A label** is `impl Into<Label>`: a literal or a `String`.
- **Callbacks** take closures, so capture the id of the item. Only `fonts::runtime`, `memo_pure`, `inspector::attach` and the
  functions of `AppSpec` need a plain `fn`.
- **Read the focus** with `s.ix.focused.as_deref() == Some("row_2")`.

## When a control goes away

A control that is turned off or removed while it has the focus or the pointer gets no more events. So a flag of your own, such as
"busy", must not wait for one. Set it in the handler that removes the control.
