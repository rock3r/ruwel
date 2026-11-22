# Colour, Blending, and Headless `Runtime` Testing

## Contents

- [Linear-Light sRGB `Color` Construction](#linear-light-srgb-color-construction)
- [`srgb_blend` Defaults Across `App`, `Runtime`, and `Renderer`
  (`#446`)](#srgb_blend-defaults-across-app-runtime-and-renderer-446)
- [Headless `Runtime` Basics and Wake-Aware Loops](#headless-runtime-basics-and-wake-aware-loops)
- [Offscreen GPU Pixel Rendering](#offscreen-gpu-pixel-rendering)

---

## Linear-Light sRGB `Color` Construction

`rune::Color` (`rune::color::Color { r, g, b, a }`) stores **linear-light sRGB** channels (`0.0..=1.0`) with straight
alpha. Note that `Color` has **no** `Color::rgb(...)` or `Color::rgba(...)` constructors, and `hex` / `srgb_decode` live
in `rune::color` (and `rune::theme`), not at the crate root.

- **Never pass sRGB byte ratios into `Color { r, g, b, a }`:** Writing `Color { r: 37.0 / 255.0, g: 99.0 / 255.0, b:
  235.0 / 255.0, a: 1.0 }` treats gamma-encoded sRGB values as linear light, so the renderer gamma-encodes them a second
  time and colors render pale and washed out.
- **Use `rune::color::hex` or `rune::color::srgb_decode`:**

```rust
use rune::Color;
use rune::color::{hex, srgb_decode};

fn surface_bg() -> Color {
    hex("#F8FAFC").unwrap()
}

fn brand_blue() -> Color {
    Color {
        r: srgb_decode(37.0 / 255.0),
        g: srgb_decode(99.0 / 255.0),
        b: srgb_decode(235.0 / 255.0),
        a: 1.0,
    }
}

// Straight alpha is already linear (`48.0 / 255.0`); RGB channels use `srgb_decode` (or 8-digit `hex`).
fn hairline_border() -> Color {
    hex("#00000030").unwrap()
}
```

## `srgb_blend` Defaults Across `App`, `Runtime`, and `Renderer` (`#446`)

Translucent colors (such as `#00000030` over a light surface) composite differently in sRGB space versus linear light:

| Type | Default `srgb_blend` | Setter |
|---|---|---|
| `rune::App` | `true` (sRGB space, like Skia/Compose/CSS) | `app.srgb_blend(bool)` |
| `rune::Runtime` | `false` (linear light, `#446`) | `rt.set_srgb_blend(true)` |
| `rune::render::Renderer` | `false` (linear light, `#446`) | `renderer.set_srgb_blend(true)` |
| `rune::native_surface::SurfaceRenderer` | `false` (linear light, `#446`) | `surface_renderer.set_srgb_blend(true)` |

- **Match on-screen windows in headless tests:** Call `rt.set_srgb_blend(true)` right after creating `Runtime` (there is
  no `BlendMode` enum or `.blend_mode(...)` builder on `Runtime`).
- **Linear-light windows:** When intentionally rendering in linear light (`!rune::theme::blends_srgb()`), pass
  sRGB-authored translucent colors over a known opaque backdrop through `rune::theme::for_blend(color, bg)`.

## Headless `Runtime` Basics and Wake-Aware Loops

```rust
use rune::{Env, Key, KeyEvent, Mods, Runtime};

let mut rt = Runtime::new(state, view_fn, (360.0, 160.0), Env::new(false, 2.0));
rt.set_srgb_blend(true); // match on-screen `App` blending (#446)
rt.poll = Some(poll_fn); // optional logical-clock poll callback
```

A headless `Runtime` doesn't call `AppSpec::setup`, so a test builds what `setup` would: give the state its `Icons`
with `ruwel::Icons::new(std::sync::Arc::new(|| {})).blocking()` (decoded before the frame, so pixels and sizes are
ready), and set `rt.poll` to the app's `AppSpec::poll` when the view depends on it.

*(In `ruwel` projects, prefer `ruwel::fonts::runtime(state, view_fn, (w, h), env)` so Inter, JetBrains Mono,
`skia_pens`, whole-pixel text widths and no focus fallback **(Ruwel patches)** are configured; still call `rt.set_srgb_blend(true)` when matching window blending.)*

Critical stepping rules:

1. **Run an initial frame before hit queries:** `Runtime::new` does not run `view` or layout. Calling
   `rt.find("start_btn")` before `rt.frame(0.0)` returns `None`.
2. **Input methods only queue actions until `rt.frame(dt)` runs:** `rt.pointer_down(x, y)`, `rt.pointer_up(x, y)`,
   `rt.pointer_move(x, y)`, `rt.key(KeyEvent { key, mods })`, and `rt.key_up(...)` enqueue input without running
   handlers. `rt.state`, focus, `on_focus_change`, and layout do **not** update until you call `rt.frame(0.0)` (or
   `rt.frame(1.0 / 60.0)`), including between `Tab` presses, drag moves, `Escape` cancels, and `rt.state` assertions.
3. **Enable `set_full_keyboard_access(true)` when testing `Key::Tab` across buttons:** Plain `Runtime::new` defaults to
   AppKit `Tab` stops (`text_input`, elements with `.on_key(...)`, and list/tree/grid groups), skipping buttons that
   only set `.focusable(true)` and `.on_press`. Call `rt.set_full_keyboard_access(true)` (or
   `rt.set_tab_visits_controls(true)`) when `Tab` should visit every focusable button.
4. **Change state through the runtime, not `rt.state` alone:** assigning to `rt.state.x` runs no view and commits
   nothing, so the next `rt.frame(..)` draws the old tree. Use `rt.update(|s, tx| ...)` (it commits on the next frame,
   with the motion `tx` asks for), send input, or let `poll` return `true`.
5. **An exiting element is gone for `rt.find`:** while an element plays its exit transition, `rt.find(key)` returns
   `None`; `rt.presented(key)` still reads it, as its drawn `[x, y, w, h]` and effective opacity. To check that
   something left at once, commit with `tx.instant()`; to check it fades, read `rt.presented`.
6. **Read layout from a view, the drawn frame from the runtime:** inside a view, `cx.layout(key)` gives
   `[x, y, w, h]` at the end of the last layout and `cx.layout_size(key)` gives `[f32; 2]`; `Runtime` has no
   `layout`. From a test, `rt.presented(key)` gives where the last frame drew it, motion included.
7. **Never hide missing wakes behind an unconditional `for _ in 0..60 { rt.frame(1.0 / 60.0); }` loop:** Each
   `rt.frame(dt)` advances the clock even if the app forgot `tx.wake_after(...)`. Drive animations and timers using
   `moving` (returned by `rt.frame`) and `rt.wake_deadline() -> Option<f64>` (logical-clock seconds, **not** `Duration`;
   there is no `rt.next_wake()`):

```rust
rt.frame(0.0);
let (x, y) = rt.find("start_btn").unwrap();
rt.pointer_down(x, y);
rt.pointer_up(x, y);

let mut moving = rt.frame(0.0); // runs the queued press handler and updates `rt.state`
assert!(rt.state.started);
let mut steps = 0;
while moving || rt.wake_deadline().is_some() {
    moving = rt.frame(1.0 / 60.0);
    steps += 1;
    assert!(steps < 600, "animation or wake loop did not settle");
}
assert!(steps > 0, "expected action to schedule a wake or animation");
```

## Offscreen GPU Pixel Rendering

When rendering `Runtime` output to pixels with `rune::render::{Offscreen, OFFSCREEN_FORMAT, Renderer}` for sRGB-blended
parity:

- Format: when `srgb_blend` is `true`, create both `Offscreen::with_format(device, w, h, format)` and
  `Renderer::new(device, format)` with `OFFSCREEN_FORMAT.remove_srgb_suffix()` (`Rgba8Unorm`), call
  `rt.set_srgb_blend(true)` and `renderer.set_srgb_blend(true)`, and clear the pass with `rt.clear_color()`.
- In linear-light mode (`srgb_blend: false`), use `Offscreen::new(device, w, h)` (`OFFSCREEN_FORMAT`, which is
  `Rgba8UnormSrgb`).
