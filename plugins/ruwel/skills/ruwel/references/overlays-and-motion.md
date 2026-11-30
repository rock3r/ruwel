# Overlays, Modals, Scrollable Containers, and Motion

## Contents
- [Popups and Anchor Positioning](#popups-and-anchor-positioning)
- [Modal Dialogs and Preview Key Ordering](#modal-dialogs-and-preview-key-ordering)
- [Scrollable Lists and Standard Scrollbars](#scrollable-lists-and-standard-scrollbars)
- [Transaction Timing, Spinners, and Scheduled Wakes](#transaction-timing-spinners-and-scheduled-wakes)

---

## Popups and Anchor Positioning

- **Prefer high-level Ruwel popup controls:** Start with `ruwel::menu::MenuButton` for a button that opens a menu (one call; attach its `menu` at the window root), `ruwel::menu::popup_menu`, `ruwel::list_combo_box`, `ruwel::link::dropdown_link`, and `ruwel::tooltip_area` + `tooltip_popup` rather than writing custom overlay trees.
- **Every Ruwel popup is a native window (`#389`, `#435`, `#438`):** menus and submenus, context menus, combo box lists, tooltips, Got It balloons and the speed search open through `ruwel::popup::popup_layer`, each on a native popup surface, as Jewel 0.43's native popups do. Their content stays in the window's element tree, keys and focus stay in the window, and a click outside reaches what it lands on and then closes the popup. Don't draw a component's popup inside the window. `ruwel::in_window_popup` remains only for an app's own special case that must stay clipped to its window; it is not recommended and no Ruwel component uses it.
- **Clean up state on dismiss:** Always wire `on_dismiss` to close popup state and clear `Ix::popup` so controls underneath receive hover and pointer events again.

## Modal Dialogs and Preview Key Ordering

- **Use the dialog shell (`#492`):** `ruwel::dialog::dialog` builds a modal dialog in a native popup window, centred in the window; attach it at the window root after everything it covers. Don't add a dimmed in-window scrim: no Ruwel component draws one. Attach the popups that controls inside the dialog open (a combo box's list, a menu) with `ruwel::dialog::dialog_popups`, right after the dialog (`#662`): attached anywhere else they take no input, because the dialog is modal. An app that must show a modal clipped to its window builds it with `ruwel::in_window_popup` as its own special case, and then follows the rules below.
- **Hide backdrop scrims from accessibility:** Mark modal backdrop scrims with `.a11y_hidden()` and do not add `.role("button")` to a non-interactive backdrop click-catcher unless it is intentionally modeled as a named button.
- **Keep focus inside the active modal:** Mark background UI behind an open modal with `.inert().a11y_hidden()` so Tab focus and pointer clicks stay inside the modal. Where a backdrop press should keep active text selection or focus before closing, use `.preserve_focus_on_press(true)` / `.keeps_text_selection()` as `ruwel::popup` does.
- **Order `Escape` in `.on_key_preview(...)`:** Handle `Escape` in preview pass (`on_key_preview` returning `true` when handled) from top layer to bottom layer:
  1. Close any open dropdown, popup menu, or submenu first without closing the modal underneath.
  2. Close the active modal dialog next without clearing outer window selection.
  3. Run window shortcuts only when no overlay handled the key.

## Scrollable Lists and Standard Scrollbars

- **Use `vertically_scrollable_container` or `horizontally_scrollable_container`:** Replace manual `"N more"` or `"Scroll to top"` bands on bounded lists with Ruwel's `Scrolls`, `HasScrolls`, and `ScrollKeys` containers.
- **Respect platform and `Visibility` width rules:** Only **macOS** `AlwaysVisible` trailing scrollbars (`ScrollbarPlatform::MacOs`) reserve track space alongside overflowing content. On Windows and Linux (and with `WhenScrolling` on every platform), scrollbars draw on top of content, so leave right-side row padding clear of the scrollbar thumb to keep trailing buttons clickable.

## Transaction Timing, Spinners, and Scheduled Wakes

- **Keep `Tx::instant()` boundaries clear (`#443`, `#451`):** `interactive()` and `button_tx` call `tx.instant()` inside press and focus handlers so state updates appear in one frame instead of animating layout. To animate an expand or reveal that a Ruwel control toggles, keep the control as it is and use `animated_section` (`#667`): the handler calls `AnimatedSectionState::set`, the app's poll calls `AnimatedSectionState::poll` and wakes at the time it returns, and the view passes the content's measured height (`Cx::layout_size`); the section grows from 0 on Compose's 300 ms `FastOutSlowIn` tween, clipped with the content's bottom first, faded, and kept in the tree until it has closed. For Rune's springs instead, mark the column that holds the section and what it pushes with `El::keeps_motion()` (`#443`, `rune-keeps-motion.patch`): that subtree's layout, opacity and entrances keep their motion in the instant commit, while its colours and everything outside it land (see [../../rune/references/core-and-layout.md](../../rune/references/core-and-layout.md) for `El::instant_changes()` and `tx.settle()`). Note that `TextField` sets `.motion(rune::Spring::NONE)` since `#451`, so text-field focus transitions never animate.
- **Use built-in progress widgets:** Use `ruwel::circular_progress_indicator` / `circular_progress_indicator_big` and `ruwel::indeterminate_horizontal_progress_bar` instead of static `"..."` labels or manual spinner frames. The horizontal bars take their width as Jewel's take it from a modifier: `horizontal_progress_bar(t, p).w(240.0)` or `.w_full()`, `indeterminate_horizontal_progress_bar(t, 240.0, scale)`, or `indeterminate_horizontal_progress_bar_filling(t, key, scale)` to fill the parent (`fillMaxWidth()`, #564).
- **Use `tx.wake_after(...)` for delayed work:** Schedule delayed reveals, debounces, or transient status timers with `tx.wake_after(...)` + `poll` rather than polling threads.
