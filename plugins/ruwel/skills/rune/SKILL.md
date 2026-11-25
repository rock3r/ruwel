---
name: rune
description: Build and test Rust desktop UIs with the `rune` crate (`El`, `Cx`, `Tx`, `Runtime`, `App`, `Color`, `Spring`, `ScrollSpec`, `TextEdit`). Use when writing or debugging Rune view functions, element keys, flex or `pin` layout, `Tx` focus/scroll/timer/motion actions (`instant`, `settle`, `by_keys`, `wake_after`), `on_hover_change`/`on_focus_change` handlers, linear sRGB colors and `srgb_blend`, headless `Runtime` tests, or Ruwel's Rune patches.
compatibility: Requires a Rust project using the `rune` crate (with Ruwel's patches when used in Ruwel).
---

# Rune

Rune builds desktop UIs from pure Rust view functions (`fn(&S, &mut Cx<S>) -> El`), Taffy layout, spring tracks, and a
`wgpu` renderer. When your app also uses `ruwel` (`Theme`, `Ix`, `ComponentState`, or Jewel-parity controls), load
[../ruwel/SKILL.md](../ruwel/SKILL.md) alongside this skill.

APIs marked **(Ruwel patch)** come from Ruwel's patches on vendored `rune` (`./setup.sh`, documented in
`docs/RUNE_PATCHES.md`), not upstream `rune`. See [references/ruwel-patches.md](references/ruwel-patches.md) for the
full list.

## Keys Are Element Identity

- **`El::key` is element identity:** Rune uses an element's key to retain its node across frames, keep focus, scroll
  offset, and `TextEdit` state, drive layout springs and exit fades, set AccessKit automation IDs, resolve
  `Runtime::find` and `Cx::layout`, and match parity trees.
- **Keep every mounted key unique per frame:** Duplicate sibling keys are renamed (`key#dup1`) with a warning, and
  duplicate mounted keys anywhere fail `ruwel::layout_lint` (`duplicate-key`). Bare-key lookups (`Runtime::find`,
  `Tx::focus`, `Tx::scroll_into_view`) match the **first** node in tree order.
- **Derive child keys from the parent's key:** Pass `key: &str` into reusable controls and derive sub-keys such as
  `format!("{key}.popup")`, `format!("{key}.opt.{i}")`, and `format!("{key}.clear")`. Never put `/` inside a key because
  Rune joins ancestor paths with `/`.
- **Never copy a Jewel test tag as a key (`#494`):** A shared tag such as `"Jewel.ComboBox.Popup"` collides as soon as
  two instances mount in the same window, causing focus, state, and exit transitions to jump between them. Ruwel derives
  those keys from the component's key (`ruwel::derived_keys`, such as `<popup_key>.container`) and maps them back to
  Jewel's tags only in its parity harness.

## Core Model: `El`, `Cx`, and `Tx`

- **Views run on commits only:** `fn view(s: &S, cx: &mut Cx<S>) -> El` runs when a handler, `poll`, or resize commits
  state. Scroll frames and spring ticks reuse the committed tree without calling `view`.
- **`Cx<S>` reads environment and previous-frame geometry:**
  - Read `cx.env()` (`Env { system_dark, scale }`) or `cx.system_dark()`.
  - Prefer `cx.layout_with(key, |r| r[2] >= 500.0)` over `cx.layout(key)` so `view` re-runs only when the derived
    boolean or bucket changes.
  - Reserve `cx.window_layout(key)` for post-scroll popup anchoring; reading it inside a scrolling view re-runs `view`
    on every scroll frame.
- **`Tx` queues actions for the commit:**
  - **Focus and input origin:** `tx.focus(key, ring)` focuses `key`; `tx.return_focus(key, ring)` restores focus when a
    menu or popover closes without stealing focus from a modal opened in the same commit; `tx.by_keys()` is `true` for
    keyboard activation and `false` for pointer presses.
  - **Scroll:** `tx.scroll_into_view(key)` and `tx.scroll_center(key)` target the nearest scrollable ancestor of the
    first matching `key`. Prefer `tx.scroll_into_view_in(scope, key)` and `tx.scroll_center_in(scope, key)` to target a
    specific viewport.
  - **Timers on the logical clock:** Call `tx.wake_after(Duration)` (or `tx.wake_at(due)`) and store `tx.clock() + secs`
    in state. Handle expiry in `AppSpec::poll` or `Runtime.poll` instead of spawning `std::thread::sleep` threads.
  - **Window-wide `tx.instant()` (`#443`) and `tx.settle()`:** `on_press`, `on_key`, and `on_submit` animate layout by
    default. Calling `tx.instant()` snaps **every** layout, scroll, and mount/unmount change in the **whole window** for
    that commit, while leaving earlier tracks toward unchanged targets running. Call `tx.settle()` to also land all
    in-flight springs and scroll glides immediately (for example, when switching sessions). To keep one subtree snappy
    inside an animated commit, set `El::instant_changes()` on that subtree (or `.motion(rune::Spring::NONE)` /
    `.transition(rune::Transition::none())` on one element). To keep one subtree animating inside an instant commit
    (a section a Ruwel checkbox opens), set `El::keeps_motion()` on it (Ruwel's `rune-keeps-motion.patch`).

## Layout Shapes Easy to Get Wrong

- **`El::pin` is left, top, right, bottom:** `el.pin(left, top, right, bottom)` takes four `Option<f32>` insets in
  **LTRB** order inside the parent's padding box (`el.pin(None, Some(6.0), Some(8.0), None)` pins 6 pt from top and 8 pt
  from right). By contrast, `border_sides([top, right, bottom, left], c)` is TRBL and `corners([tl, tr, br, bl])` is
  clockwise from top-left.
- **Scroll and truncation inside flex chains:** `.grow(g)` sets `flex: g 1 0`. Add `.min_h(0.0)` on **every** flex
  column between a bounded height and `.scroll(...)`, and add `.min_w(0.0)` on grown children in a `row()` (with
  `.w_full()` down column ancestors) so `.truncate()` or wrapping works instead of overflowing.
- **Borders take zero layout space:** `.border(width, color)` paints inside the box over fill and children without
  adding inset. Add `.padding(width)` or call `.border_layout()` so borders do not paint over content.

## Which Handlers Replace Earlier Ones (`#488`)

- **Hover, focus, window focus and pointer move handlers add up:** With Ruwel's Rune patches, `on_hover_change`,
  `on_hover_change_any`, `on_focus_change` **(Ruwel patch)**, `on_window_focus` and `on_pointer_move` /
  `on_pointer_move_local` / `on_pointer_move_any` run a second handler on the same `El` after the first one, in the
  order they were set (`#488`, `#561`). So an app handler on an element that `ruwel::interactive::<S>(el, key, enabled)`
  or `ruwel::track_window_activation` wires runs together with Ruwel's, set before or after it, and `Ix` keeps tracking
  hover, focus and window activation.
- **Other handlers replace:** Calling `on_press` / `on_press_tx`, `on_drag`, `on_key`, `on_key_preview` **(Ruwel
  patch)**, `on_window_key` **(Ruwel patch)**, `key_layer` **(Ruwel patch)**, `on_mount` **(Ruwel patch)**, or `on_any_press` **(Ruwel patch)** a second
  time on the same `El` silently replaces the earlier closure. Run both effects inside one closure, and don't add your
  own `on_drag` to an `interactive` control.
- **Focus fires only on the focused node:** Never put `on_focus_change` **(Ruwel patch)** on an unfocusable wrapper; it
  fires only on the focused node itself (see [references/handlers-and-input.md](references/handlers-and-input.md)).

## Colour and Headless Testing (`#446`)

- **`rune::Color` is linear-light sRGB:** Never write `Color { r: 37.0 / 255.0, .. }` with raw sRGB bytes; colors will
  gamma-encode twice and look washed out. Decode sRGB with `rune::color::hex("#2563EB")` or
  `rune::color::srgb_decode(v)`.
- **`srgb_blend` defaults differ (`#446`):** `rune::App` defaults to `srgb_blend: true`, whereas `rune::Runtime`,
  `rune::render::Renderer`, and `rune::native_surface::SurfaceRenderer` default to `false` (linear light). Call
  `rt.set_srgb_blend(true)` (and `renderer.set_srgb_blend(true)` when rendering pixels) to match on-screen windows, or
  compensate translucent colors in linear-light mode with `rune::theme::for_blend(color, bg)`.
- **Headless `Runtime` basics:** Call `rt.frame(0.0)` before `rt.find(key)`. Input methods (`pointer_down`,
  `pointer_up`, `pointer_move`, `key`, `key_up`) only queue actions; always call `rt.frame(0.0)` after input before
  reading `rt.state` or layout, and advance timers or springs only while `moving || rt.wake_deadline().is_some()`.

## Reference Guides

- Read [references/core-and-layout.md](references/core-and-layout.md) when constructing `El` trees, reading layout from
  `Cx`, queuing focus/scroll/timer/motion actions on `Tx` (`#443`), or laying out `pin` and scrolling flex containers.
- Read [references/handlers-and-input.md](references/handlers-and-input.md) when combining handlers on one element
  (`#488`), handling `Enter` vs. `Space` activation, cancelling `on_drag` gestures, or routing keys with
  `on_key_preview` **(Ruwel patch)**.
- Read [references/color-and-testing.md](references/color-and-testing.md) when decoding sRGB into linear `Color`,
  aligning `srgb_blend` across `App`, `Runtime`, and `Renderer` (`#446`), or writing headless `Runtime` tests.
- Read [references/ruwel-patches.md](references/ruwel-patches.md) when checking which `rune` APIs and behaviour changes
  come from Ruwel's patches (`docs/RUNE_PATCHES.md`).
