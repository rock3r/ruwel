# Overlays, Modals, Scrollable Containers, and Motion

## Contents
- [Popups and Anchor Positioning](#popups-and-anchor-positioning)
- [Modal Focus Scrims and Preview Key Ordering](#modal-focus-scrims-and-preview-key-ordering)
- [Scrollable Lists and Standard Scrollbars](#scrollable-lists-and-standard-scrollbars)
- [Transaction Timing, Spinners, and Scheduled Wakes](#transaction-timing-spinners-and-scheduled-wakes)

---

## Popups and Anchor Positioning

- **Prefer high-level Ruwel popup controls:** Start with `ruwel::menu::popup_menu`, `ruwel::list_combo_box`, `ruwel::link::dropdown_link`, and `ruwel::tooltip_area` + `tooltip_popup` rather than writing custom overlay trees.
- **Note on in-window popups (`#389`, `#435`, `#438`):** Ruwel is moving menus, popups, and tooltips to native OS popup windows, keeping in-window popups as an explicit opt-in. For today's in-window `popup_layer` overlays, read the anchor's current bounds with `cx.window_layout(anchor_key)` during render instead of caching coordinates outside layout, so scrolled or resized anchors do not leave the popup in the wrong place.
- **Clean up state on dismiss:** Always wire `on_dismiss` to close popup state and clear `Ix::popup` so controls underneath receive hover and pointer events again.

## Modal Focus Scrims and Preview Key Ordering

- **Hide backdrop scrims from accessibility:** Mark modal backdrop scrims with `.a11y_hidden()` and do not add `.role("button")` to a non-interactive backdrop click-catcher unless it is intentionally modeled as a named button.
- **Keep focus inside the active modal:** Mark background UI behind an open modal with `.inert().a11y_hidden()` so Tab focus and pointer clicks stay inside the modal. Where a backdrop press should keep active text selection or focus before closing, use `.preserve_focus_on_press(true)` / `.keeps_text_selection()` as `ruwel::popup` does.
- **Order `Escape` in `.on_key_preview(...)` (Ruwel patch):** Handle `Escape` in preview pass (`on_key_preview` **(Ruwel patch)** returning `true` when handled) from top layer to bottom layer:
  1. Close any open dropdown, popup menu, or submenu first without closing the modal underneath.
  2. Close the active modal dialog next without clearing outer window selection.
  3. Run window shortcuts only when no overlay handled the key.

## Scrollable Lists and Standard Scrollbars

- **Use `vertically_scrollable_container` or `horizontally_scrollable_container`:** Replace manual `"N more"` or `"Scroll to top"` bands on bounded lists with Ruwel's `Scrolls`, `HasScrolls`, and `ScrollKeys` containers.
- **Respect platform and `Visibility` width rules:** Only **macOS** `AlwaysVisible` trailing scrollbars (`ScrollbarPlatform::MacOs`) reserve track space alongside overflowing content. On Windows and Linux (and with `WhenScrolling` on every platform), scrollbars draw on top of content, so leave right-side row padding clear of the scrollbar thumb to keep trailing buttons clickable.

## Transaction Timing, Spinners, and Scheduled Wakes

- **Keep `Tx::instant()` boundaries clear (`#443`, `#451`):** `interactive()` and `button_tx` call `tx.instant()` inside press and focus handlers so state updates appear in one frame instead of animating layout. As a temporary workaround until `#443` scopes `tx.instant()` to the state being changed, omit `tx.instant()` (and `interactive()`) only on an animated expand or reveal toggle, while keeping `button_tx` / `tx.instant()` on sibling buttons (see [../../rune/references/core-and-layout.md](../../rune/references/core-and-layout.md) for `El::instant_changes()` and `tx.settle()`). Note that `TextField` sets `.motion(rune::Spring::NONE)` since `#451`, so text-field focus transitions never animate.
- **Use built-in progress widgets:** Use `ruwel::circular_progress_indicator` / `circular_progress_indicator_big` and `ruwel::indeterminate_horizontal_progress_bar` instead of static `"..."` labels or manual spinner frames. The horizontal bars take their width as Jewel's take it from a modifier: `horizontal_progress_bar(t, p).w(240.0)` or `.w_full()`, `indeterminate_horizontal_progress_bar(t, 240.0, scale)`, or `indeterminate_horizontal_progress_bar_filling(t, key, scale)` to fill the parent (`fillMaxWidth()`, #564).
- **Use `tx.wake_after(...)` for delayed work:** Schedule delayed reveals, debounces, or transient status timers with `tx.wake_after(...)` + `poll` rather than polling threads.
