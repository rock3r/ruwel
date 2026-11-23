# Interaction, State, and Custom Controls

## Contents
- [The `Ix` and `interactive()` Contract](#the-ix-and-interactive-contract)
- [Callback Signatures and Dynamic Keys](#callback-signatures-and-dynamic-keys)
- [Preventing Local Wrapper Drift](#preventing-local-wrapper-drift)
- [Click-Focus, Hover, and Disable Hygiene](#click-focus-hover-and-disable-hygiene)
- [Hover and Focus Handlers Add Up](#hover-and-focus-handlers-add-up)

---

## The `Ix` and `interactive()` Contract

Ruwel separates UI interaction state (`Ix`, reached through `HasIx`) from application data:

1. **Root wiring:** Initialize state with `Ix::tracking_activation()` and wrap the window root in `ruwel::track_window_activation::<S>(root)`. `ComponentState::active` calls `Ix::active()` (`tracks_activation && window_active`). Because `Ix::default()` sets `tracks_activation` to `false`, controls stay inactive even after a window-focus event, and stay inactive in headless tests.
2. **State precedence:** Read `let st = s.ix().state(key, enabled)` (add `.with_selected(...)` or `.with_indeterminate(...)` if needed). Resolve colors with `st.choose(normal, disabled, focused, pressed, hovered, active)` (6 arguments) and borders with `st.choose_border(normal, disabled, focused, pressed, hovered)` (5 arguments).
3. **Focus rings and roles:** Built-in Ruwel widgets paint Jewel focus outlines from `ComponentState` + `t.global_colors.outlines.focused` and call `.no_focus_ring()` on the underlying Rune element. Never add `.no_focus_ring()` to a custom focusable control unless you paint your own focus outline, and always attach both `.role(...)` and `.label(...)` when calling `ruwel::interactive::<S>(el, key, enabled)`.
4. **One-frame state updates:** Standard `interactive()`, press, and focus handlers call `tx.instant()` so hover, press, focus, and selection changes apply in one frame without animating neighboring layout.

## Callback Signatures and Dynamic Keys

- **Check widget callback bounds:** Most Ruwel widget callbacks accept `impl Fn(...) + Clone + 'static` (or `Rc<dyn Fn(...)>` via constructors such as `BannerLink::new` and `BannerIcon::new`), so a callback can capture a row index or item identifier directly. Always check the signature. Since `#442`, component callbacks take closures, but a few APIs still take `fn` pointers: the `view` of `ruwel::fonts::runtime`, the `render` of `ruwel::memo_pure`, and the `is_dark` of `ruwel::inspector::attach`.
- **Building custom inline controls:** When a widget's signature does not accept your inline content or callback shape (`#440`, `#442`), keep your custom control small. Derive every color, radius, border, and padding value from `&Theme`, and attach `ruwel::interactive::<S>(el, key, enabled)` rather than rewriting hover and press tracking.
- **Keys built at run time (`#524`):** `Ix` holds `ruwel::UiKey`s (a literal, a `String`, or `("row", i)` for `"row_i"`), so `interactive::<S>(el, UiKey::from(("row", i)), enabled)` tracks hover, press and focus for each row, and `ix.state(&key, enabled)` reads it with a borrowed key. Read `Ix`'s keys with `.as_deref()` (`ix.focused.as_deref() == Some("row_2")`). The simple controls take `impl Into<UiKey>` too (`#525`): `button(s, t, ("open", i), ...)`. The tab strip and the scrollable containers take run-time keys and data (`#585`): `TabItem`'s keys are `UiKey`s and its label a `Label`, so an app's open documents become tabs, and `ScrollKeys` and `TabStripKeys` hold `UiKey`s (a `const` writes them with `UiKey::lit`). Menus, popups, combo boxes, list combo boxes, `dropdown_link`, context menus and split buttons take run-time keys too (`#584`): `MenuItem::new(format!("cmd_{id}"), ...)`, `MenuProps { key: ..., anchor: ... }` and `PopupPlacement` anchors are `UiKey`s (a literal there needs `.into()`), `ComboBoxProps::keyed` and `ListComboBoxProps::keyed` take run-time keys, and the latter run-time items (`ListItems`, collect them from any labels). Their `new` stays `const` for literal keys. Text fields take run-time keys too (`#583`): `text_field(t, format!("note{id}"), ...)`, and `text_field_with_menu` takes `TextMenuKeys::derived(format!("note{id}"))`, which derives the menu's six keys from the field's (`note7.menu`, `note7.cut`, ...); a `const` table writes them with `UiKey::lit`. Splits keep `&'static str` keys until the rest of `#526`; there, use fixed indexed key tables. Never `Box::leak` a key.
- **Lists built at run time (`#527`):** build each row from the item's id, never its index, on the row container as well as its controls: `row().key(format!("task{id}")).child(checkbox(s, t, icons, scale, format!("task{id}_done"), ...))`. Rune names an unkeyed element by its place among its siblings in the focus path, so an unkeyed row changes its controls' focus path when a row goes in or out above it, and with no focus fallback (a **Ruwel patch**) the focus is gone; `Ix::focused` only hears of it at the next event. Find the item by id in its callbacks (`s.tasks.iter().position(|t| t.id == id)`), since its index moves. The showcase's Runtime list page and `runtime_list_hover_and_focus_follow_their_rows` show it; a test should read Rune's focus (`rt.elements()`, the element with `focused`), not `Ix::focused`.

## Preventing Local Wrapper Drift

App-local wrapper helpers create bugs when they copy only part of `ruwel::interactive`:

- **Do not duplicate `interactive()` with missing updates:** Omitting `Ix::presses` stops `tooltip_area` from hiding tooltips on press. Omitting `tx.instant()` causes button clicks to animate layout changes over several frames. Omitting `.role(...)`, `.label(...)`, or `.disabled(!enabled)` breaks `ruwel::layout_lint` accessibility checks.
- **Delete temporary shims when upstream ships the widget:** Replace custom spinners, local popup layers, and manual scroll bands with `ruwel::circular_progress_indicator`, `ruwel::indeterminate_horizontal_progress_bar`, `ruwel::menu::popup_menu`, `ruwel::vertically_scrollable_container`, and `ruwel::tooltip_area`.

## Click-Focus, Hover, and Disable Hygiene

- **Match Jewel click-focus rules:** Built-in Ruwel controls acquire focus on pointer press via `interactive()` (`focusable(enabled)` + focus handling; sliders focus at gesture end). If clicking a custom row button shows no focus ring and ignores keyboard shortcuts afterward, check whether `.focusable(enabled)` or press focus handling is missing.
- **Complete every custom focusable control:** Do not leave a custom focusable element with only `.focusable(true)` and `.on_press_tx(...)`. Add `.role(...)`, `.label(...)`, `.disabled(!enabled)`, `Key::Enter` / `Key::Text(" ")` activation, and either Rune's default focus ring or `ruwel::interactive::<S>` + a Jewel focus border with `.no_focus_ring()`. As a temporary workaround for `#443` on an animated reveal toggle, omit `tx.instant()` and `interactive()` on that toggle and wire focus, accessibility, and key handlers directly so the height or reveal transition can animate.
- **Clear state when controls unmount or disable:** A control built with `interactive` drops its stale focus, hover and press in `Ix` when it mounts again (`#555`), so it comes back unfocused as in Compose; while `Ix` holds the key, `interactive` sets the element's `on_mount`, so put an app's own `on_mount` on a wrapper. When an action disables or removes the focused or hovered element, make sure your own modal or busy flags do not wait for an `Up` or `Leave` event that never runs on the removed node. Verify `Ix` and busy state in multi-frame headless tests.

## Hover and Focus Handlers Add Up

- **You can add `on_hover_change` or `on_focus_change` (Ruwel patch) to an element that `interactive()` wires:** `ruwel::interactive` sets `on_hover_change`, `on_drag`, and `on_focus_change` **(Ruwel patch)** on the element. With Ruwel's Rune patches, a second hover or focus handler on the same element runs after the first one, and the first one keeps running (`#488`). This holds whether you set your handler before or after `interactive()`: `Ix` keeps tracking hover and focus for the key, and your handler runs too. The handlers run in the order they were set, so a handler set after `interactive()` already sees the new hover or focus in `Ix`. `on_drag` still replaces the one set before it, so don't add your own `on_drag` to the control. Never put `on_focus_change` **(Ruwel patch)** on an unfocusable wrapper; see [../../rune/references/handlers-and-input.md](../../rune/references/handlers-and-input.md).
