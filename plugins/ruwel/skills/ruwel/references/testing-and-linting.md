# Headless Testing, Motion Verification, and `ruwel::layout_lint`

## Contents
- [Test an App with `ruwel-test`](#test-an-app-with-ruwel-test)
- [Headless `Runtime` Setup and Multi-Frame Stepping](#headless-runtime-setup-and-multi-frame-stepping)
- [Verifying Wakes and Animations Accurately](#verifying-wakes-and-animations-accurately)
- [Running and Fixing `ruwel::layout_lint` Checks](#running-and-fixing-ruwellayout_lint-checks)
- [Runtime Inspector Setup](#runtime-inspector-setup)

---

## Test an App with `ruwel-test`

Start here for an app's tests. Add `ruwel-test` as a dev-dependency, from the same commit as Ruwel. It opens a view without a window, settles after each action, runs `layout_lint` on each state, and finds elements in popups and menus too:

```rust
let mut ui = ruwel_test::TestWindow::new(420.0, 320.0).open(state, view); // or .open_app(ruwel::fonts::app(spec))
ui.click("new");                                                         // a key, role(..), text(..) or a point
ui.type_text("Call Ada");
ui.press("enter");                                                       // "shift+tab", "mod+c"
assert!(ui.get(role("checkbox", "Call Ada")).is("unchecked"));
ui.assert_snapshot("two_tasks");                                         // RUWEL_UPDATE_SNAPSHOTS=1 writes the file
```

- `println!("{}", ui.tree())` shows all roles, names and keys. A failed lookup lists what is there.
- `ui.rt` is the `Runtime`: `ui.rt.state` is the app's state. Call `ui.settle()` after a direct change.
- A spinner never rests: call `ui.allow_endless_motion(true)` before it shows. For a tooltip or a timer, call `ui.advance(seconds)`.
- An app's allowed layout problems go in its own file, with `"scope": "app"`: `.allowed_lint("tests/allowed_lint.json")`. Correct the layout first.

The full guide is `docs/testing-apps.md` in the Ruwel repository, and `rune-intui/test/examples/todo.rs` is an app with its tests to copy. The sections below are for tests that use the `Runtime` directly.

## Headless `Runtime` Setup and Multi-Frame Stepping

- **Initialize Jewel fonts and active `Ix`:** Build headless test runtimes with `ruwel::fonts::runtime(state, view, (width, height), Env::new(dark, scale))` so Rune measures text with `JEWEL_FONTS` (`FAMILIES = ("Inter", "JetBrains Mono")`), and initialize state with `Ix::tracking_activation()` so components start active without needing a native window-focus event. Remember that Rune text measurement reads the last `TextSystem` created in the process.
- **Snapshots from the command line:** an app built on `rune::App` takes `--snap out.png --scene NAME --scale 2 --theme light|dark` (and `--size WxH`): it renders headless, without a window, and writes the image. `NAME` is one of `AppSpec::scenes`, a list of `(name, fn(&mut S))` pairs that each change the initial state, such as an open menu or a filled form. It renders on the GPU, so it needs a GPU device (Metal on macOS): inside a sandbox that hides the GPU it fails, so run it outside one, and use a headless `Runtime` test for anything that doesn't need pixels.
- **Step multiple frames before reading results:**
  1. Run initial settle frames (`rt.frame(1.0 / 60.0)`) before reading hit bounds (`rt.find(key)`).
  2. Drive full pointer and key sequences (`rt.pointer_move`, `rt.pointer_down`, `rt.pointer_up`, `rt.key`, `rt.key_up`) with settle frames in between.
  3. Test both light and dark `Env` values at default and minimum window widths.

## Verifying Wakes and Animations Accurately

- **Do not run unconditional `rt.frame` loops:** Stepping `rt.frame(1.0 / 60.0)` unconditionally in a fixed `for` loop masks missing `tx.wake_after(...)` calls because each call forces a redraw.
- **Match window wake scheduling:** Advance frames only while the previous `rt.frame(...)` returned `moving == true` or `rt.wake_deadline().is_some()`. This checks that spinners, progress bars, and delayed transitions actually schedule their next frame (see [../../rune/references/color-and-testing.md](../../rune/references/color-and-testing.md)).

## Running and Fixing `ruwel::layout_lint` Checks

Run `ruwel::layout_lint` against key views and states (empty, populated, long strings, narrow window, open popups, open modals, error states). All 19 rule names below match `ruwel::layout_lint::RULES`:

| Rule | Common Cause | Fix |
|---|---|---|
| `text-overflow` / `unnecessary-ellipsis` | Tight fixed width on label, or `.truncate()` where the row can grow | Set `.grow(1.0).min_w(0.0)`, widen the row, or remove the fixed width |
| `clip` / `escape` / `offscreen` | Child wider than viewport, or fixed overlay offset outside bounds | Let containers shrink or wrap, and position popups with Ruwel popup APIs |
| `text-overlap` / `control-overlap` | Missing spacing or pinned overlay overlapping row elements | Use row/column gaps instead of overlapping `.pin(...)` elements |
| `text-hygiene` | Visible text with `U+FFFD`, a control character, an unformatted `{}` or `{:?}` placeholder, or trailing whitespace | Format the value before you show it, and trim the text. The rule skips editable fields. Text with the `code` role may contain placeholders and trailing whitespace |
| `duplicate-key` | Two mounted elements in one frame share a key: a literal reused across rows or branches, or a run-time `UiKey` built the same way twice | Give each visible item its own key, such as `("row", i)` or `format!("row_{id}")` |
| `focus-occluded` | Focus outline clipped by parent padding | Add outer padding equal to `t.global_metrics.outline_width` |
| `caret-clipped` | Input box too short or border stroke overlaps text area | Match `TextField` / `t.global_metrics.row_height` padding and place borders outside padding |
| `border-overpaint` | Pinned border overlay overlaps child text | Inset child text past the border width or render the border outside content padding |
| `a11y-unnamed-control` / `a11y-input-role` | Focusable control lacks `.label(...)`, single-line input lacks single-line role, or scrim lacks `.a11y_hidden()` | Set `.role(...)` and `.label(...)` on controls; mark decorative scrims `.a11y_hidden()` |
| `tiny-hit-target` | Icon trigger smaller than `12x12 pt` | Increase interactive wrapper size/padding while keeping the visual icon centered |
| `icon-raster-mismatch` / `icon-pixel-grid` | Icon stretched across DPI scale or placed off the pixel grid | Pass window `scale` to `Icons` and align icon sizes to integer pixels |
| `invisible-text-contrast` | Low-contrast text or low-alpha overlay shifting under linear-light headless blending (`rt.srgb_blend() == false`) | Use opaque `&Theme` tokens; check `rune::theme::for_blend` or `rt.set_srgb_blend(...)` when comparing with on-screen windows |
| `hover-shift` | Hover state changes border thickness or adds elements without reserving space | Keep rest and hover dimensions identical (`choose_border` with constant width) |

Do not silence lint rules or loosen test assertions to hide clipping, focus occlusion, or low contrast.

## Runtime Inspector Setup

- **Shortcuts the inspector takes:** While the inspector is enabled (debug builds have it unless `RUWEL_INSPECTOR=0` is set), it handles these keys at window level: `F12`, `Ctrl+Shift+I` or `Cmd+Option+I` open and close it, `Ctrl+Shift+C` or `Cmd+Shift+C` start and stop picking an element while it is open (a closed inspector leaves them to the app), and `Escape` cancels picking. `Ctrl+Alt+Click` also opens it on an element. To keep one of these keys for the app, remap or turn the shortcut off with `inspector.shortcuts`, an `InspectorShortcuts` of `rune::Chord`s (an empty list turns a shortcut off, `click_pick: None` turns off the click), or test in a build with the inspector off.
- In release builds that expose the layout inspector, call `ruwel::inspector::enable_in_release()` once at startup or gate it with `ruwel::inspector::inspector_enabled(is_debug, feature_on, app_opt_in, cli_flag, env_value)`.
