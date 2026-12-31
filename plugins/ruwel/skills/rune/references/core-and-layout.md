# Core Model, `Cx`, `Tx`, and Layout

## Contents

- [Element Identity and Key Derivation](#element-identity-and-key-derivation)
- [`El` Constructors and Text Inputs](#el-constructors-and-text-inputs)
- [`Cx` Environment and Layout Reads](#cx-environment-and-layout-reads)
- [`Tx` Focus, Scroll, Timers, and Motion (`#443`)](#tx-focus-scroll-timers-and-motion-443)
- [Layout Geometry, `pin`, Borders, and Flex Chains](#layout-geometry-pin-borders-and-flex-chains)

---

## Element Identity and Key Derivation

Rune identifies mounted elements by their path of `El::key` segments joined with `/`. Keys drive:

- node retention, scroll offset, and `TextEdit` caret/undo state across commits;
- spring layout flights (`El::motion`) and enter/exit transitions (`El::transition`, default `0.2 s` enter / `0.15 s`
  exit opacity fade);
- focus target names (`Tx::focus`, `Tx::return_focus`, `Tx::focused`);
- AccessKit automation identifiers (`AXIdentifier` / `AutomationId`) and Ruwel parity matching;
- `Runtime::find`, `Cx::layout`, and `Tx::scroll_into_view` lookups (bare keys match the **first** node in tree order).

```rust
pub fn select_box(key: &str, label: &str, items: &[&str], open: bool) -> rune::El {
    let trigger = rune::row().key(key).role("button").label(label).focusable(true);
    let mut root = rune::col().key(format!("{key}.wrap")).gap(4.0).child(trigger);
    if open {
        let mut popup = rune::col().key(format!("{key}.popup")).role("listbox").label(label);
        for (i, &item) in items.iter().enumerate() {
            popup = popup.child(
                rune::row().key(format!("{key}.item.{i}")).role("option").label(item).child(rune::text(item)),
            );
        }
        root = root.child(popup);
    }
    root
}
```

- Never reuse a constant component tag such as `"Jewel.ComboBox.Popup"` across instances (`#494`).
- Never put `/` inside a key string; pass `"parent/child"` only when querying a path.

## `El` Constructors and Text Inputs

Top-level constructors re-exported at `rune::*`:

- Containers and space: `row()`, `col()`, `el()`, `spacer()`
- Text and media: `text(s)`, `rich(s, spans)`, `icon(&ICON, size)`, `canvas(shape)`
- Editable text: `text_input(&s.edit, style)` is **multi-line by default**. Add `.single_line()` for a single-line
  field, and bind edits with `.on_edit(|s: &mut S| &mut s.edit)` (or `rune::edit_access`).
- Subtree caching: `rune::memo(key, version, state, build)` skips rebuilding when `version` matches.
- Text style: `El::size(w, h)` is the box size, not the font size, and `El` has no `.weight()`. Style text with
  `text(s).font(rune::TextStyle::new(size, weight))`, for example `TextStyle::new(13.0, 600.0)`; `.mono()` or
  `.family(rune::Family::Mono)` picks the monospaced family, and `.lh(height)` the line height.

Patched text/element builders (**Ruwel patch**, see [ruwel-patches.md](ruwel-patches.md)):

- `El::text_box_trim(rune::TextBoxTrim::Both)`: Rune's own trim of the leading above the first line and below the last
  line. A Ruwel patch makes its height Compose's (`LineHeightStyle.Trim.Both`). Pair it with `El::rounded_lines()`.
- `El::text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)`: with `text_box_trim`, keeps an inline image,
  a larger run or a taller fallback font inside the text's box. Without it, they reach past the box.
- `El::read_only(bool)`: on a `text_input`, keeps focus, caret, selection, and Copy while blocking edits.
- `El::inline(at, w, h, align, child)` **(Ruwel patch)**: embeds a child `El` inline before byte `at`
  (`rune::InlineAlign` **(Ruwel patch)**).

## `Cx` Environment and Layout Reads

`Cx<S>` is passed to `fn view(s: &S, cx: &mut Cx<S>) -> El`:

- `cx.env() -> Env` (`Env { system_dark: bool, scale: f32 }`), `cx.system_dark() -> bool`
- `cx.foreground(color)` and `cx.focus_ring(width, offset, color)` set window-wide defaults
- `cx.retype::<Sub>()` and `cx.absorb(sub_cx)` adapt `Cx` across nested state types

Reading previous-frame layout rects (`[x, y, w, h]` in points; `None` on the first frame before layout runs):

```rust
// Good: view only re-runs when `two_column` flips across 600 pt (use a non-capturing closure).
let two_column = cx.layout_with("split_pane", |r| r[2] >= 600.0).unwrap_or(false);

// Avoid in scrolling views: window_layout is post-scroll and re-runs `view` on every scroll frame!
// Reserve `cx.window_layout(anchor_key)` for anchoring popups over scrolled content.
```

- `cx.layout(key)` / `cx.layout_size(key)`: unscrolled layout coordinates; unaffected by scrolling. `layout` is `[x, y, w, h]`, `layout_size` is `[w, h]` (`[f32; 2]`). `Runtime` has no `layout`; a test reads the drawn frame with `rt.presented(key)`.
- Padding on one axis is `.px(p)` (left and right) and `.py(p)` (top and bottom); `.pt`, `.pb`, `.pl`, `.pr` set one side.
- `cx.layout_with(key, f)`: stores `f(rect)` (`T: PartialEq + 'static`) and schedules a commit after layout only when
  the derived value changes. Keep `f` non-capturing so its `TypeId` stays stable.
- `cx.window_layout(key)` / `cx.window_layout_with(key, f)`: post-scroll window coordinates.

## `Tx` Focus, Scroll, Timers, and Motion (`#443`)

| Task | `Tx` methods |
|---|---|
| Focus | `tx.focus(key, ring)`, `tx.return_focus(key, ring)`, `tx.blur()`, `tx.focused() -> Option<&str>` |
| Input modality | `tx.by_keys() -> bool`, `tx.focus_visible() -> bool`, `tx.key_repeat() -> bool`, `tx.mods() -> Mods` |
| Reveal / center | `tx.scroll_into_view(key)`, `tx.scroll_into_view_in(scope, key)`, `tx.scroll_center(key)`, `tx.scroll_center_in(scope, key)`, `tx.scroll_center_in_instant(scope, key)` |
| Direct scroll | `tx.scroll_to(key, x, y)`, `tx.scroll_to_instant(key, x, y)`, `tx.scroll_to_y(key, y)`, `tx.scroll_to_bottom(key)`, `tx.scroll_page(key, pages)` |
| Logical timers | `tx.clock() -> f64`, `tx.wake_after(Duration)`, `tx.wake_at(due: f64)` |
| Motion control | `tx.instant()`, `tx.settle()`, `tx.animated()`, `tx.motion(spring)`, `tx.live_only()` |

Key rules:

1. **Menu close focus handoff:** Use `tx.return_focus(trigger_key, s.opened_by_keys)` when closing a menu item. Unlike
   `tx.focus(...)`, `return_focus` yields if the same commit mounts a modal with `.autofocus()` or focuses another
   control, and passing `s.opened_by_keys` avoids forcing a keyboard focus ring after a mouse click.
2. **Scoped scrolling:** `tx.scroll_into_view(key)` and `tx.scroll_center(key)` search from the first node matching
   `key`. When a window has multiple scroll panes (`nav_list`, `results_list`), give rows pane-prefixed keys and call
   `tx.scroll_center_in("results_list", format!("results_list.row.{i}"))`. Note that `tx.scroll_to(key, x, y)` takes
   **three** arguments (`key`, `x`, `y`), and `Tx` has no `tx.layout(...)` method.
3. **Timers via `poll`, never threads:** Record `s.deadline = Some(tx.clock() + 2.0);
   tx.wake_after(Duration::from_secs(2));` in the handler, and check `clock >= until` inside `fn poll(s: &mut S, clock:
   f64, tx: &mut Tx) -> bool`, returning `true` when state changed.
4. **Window-wide `tx.instant()` (`#443`) vs. `El::instant_changes()` vs. `tx.settle()`:**
   - `tx.instant()` is a **commit-wide** flag on the window (`#443`). Do not call `tx.instant()` inside a handler whose
     commit should animate a drawer or reveal; keep `tx.instant()` on sibling buttons that should snap in one frame.
   - When a drawer animates open, keep neighboring popups or overlays from animating their internal rows by marking the
     subtree with `.instant_changes()` (not a nonexistent `.geometry_group()`).
   - `tx.instant()` leaves already-running animations toward unchanged targets moving. When switching sessions,
     documents, or tabs, call `tx.settle()` so in-flight scroll glides and springs land immediately.
   - Rune has no opposite of `instant_changes()`: nothing keeps one subtree's springs in a commit that a handler made
     instant. Ruwel's `animated_section` moves there, because it steps its own height.
   - To disable motion on one element permanently, use `.motion(rune::Spring::NONE)` (`Spring::NONE` is a `const`) and
     `.transition(rune::Transition::none())` (`Transition::none()` is a `fn`).

```rust
// `expand_btn` animates its panel; `suggest_list` snaps its subtree; `close_tab` settles glides.
let expand = rune::row().key("expand_btn").on_press(|s: &mut S| s.panel_open = !s.panel_open);
let reset = rune::row().key("reset_btn").on_press(|s: &mut S, tx: &mut Tx| { tx.instant(); s.query.clear(); });
let switch = rune::row().key("close_tab").on_press(|s: &mut S, tx: &mut Tx| { tx.settle(); s.tab_idx += 1; });
let overlay = rune::col().key("suggest_list").instant_changes();
```

## Layout Geometry, `pin`, Borders, and Flex Chains

| Builder | Argument order | Notes |
|---|---|---|
| `El::pin(left, top, right, bottom)` | **LTRB** (`Option<f32>` x 4) | Out-of-flow (`Position::Absolute`) inside parent's padding box |
| `El::clip_fade(left, top, right, bottom)` | **LTRB** (`f32` x 4) | Edge fade widths on clipped/scroll boxes |
| `El::border_sides([top, right, bottom, left], c)` | **TRBL** (`[f32; 4]`) | CSS side order |
| `El::corners([tl, tr, br, bl])` | **TL, TR, BR, BL** | Clockwise from top-left (same for `clip_corners`) |
| `El::gaps(row, column)` | **(row, col)** | Vertical gap between rows first, horizontal second |

Three classic layout bugs:

- **Top-right pinned badge:** Use `.pin(None, Some(6.0), Some(8.0), None)` for `6 pt` from top and `8 pt` from right —
  `.pin(Some(6.0), Some(8.0), None, None)` pins `left = 6.0, top = 8.0`.
- **Scrollable list inside flex columns:** Every intermediate `col().grow(1.0)` above `.scroll(ScrollSpec { .. })` must
  set `.min_h(0.0)` (and `.w_full()` when stretching rows), otherwise Taffy's `min-height: auto` expands the column to
  the full list height and disables scrolling.
- **Children scrolled out of view:** Add `.a11y_clip()` to an element that scrolls. Without it, a screen reader does not
  reach the children out of view. Ruwel's own containers and lists have it.
- **`el()` lays out like `row()`:** `el()` is a row (`FlexDirection::Row`), so wrapping text inside it overflows unless
  the text has `.w_full().min_w(0.0)`; `.wrap()` alone does not wrap there, because the row gives the text no width.
  Use `col()` for a block of wrapped text, or give the text that width.
- **A box with a fixed ratio:** `El::aspect_ratio(w / h)` sizes the other side when one side is set (a video, a
  preview); a picture that sets one side already takes its image's ratio.
- **Truncated text in a row & non-overlapping borders:** Give flexible row labels `.grow(1.0).min_w(0.0).truncate()`
  inside width-constrained ancestors (`.w_full()`). Because `.border(1.0, c)` takes `0 pt` in layout, add
  `.padding(1.0)` or `.border_layout()` on bordered cards so children do not sit under the border stroke.
