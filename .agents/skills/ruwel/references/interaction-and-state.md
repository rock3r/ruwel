# Interaction, State, and Custom Controls

## Contents
- [The `Ix` and `interactive()` Contract](#the-ix-and-interactive-contract)
- [Callback Signatures and Dynamic Keys](#callback-signatures-and-dynamic-keys)
- [Preventing Local Wrapper Drift](#preventing-local-wrapper-drift)
- [Click-Focus, Hover, and Disable Hygiene](#click-focus-hover-and-disable-hygiene)

---

## The `Ix` and `interactive()` Contract

Ruwel separates UI interaction state (`Ix`, reached through `HasIx`) from application data:

1. **Root wiring:** Initialize state with `Ix::tracking_activation()` and wrap the window root in `ruwel::track_window_activation::<S>(root)`. `ComponentState::active` calls `Ix::active()` (`tracks_activation && window_active`). Because `Ix::default()` sets `tracks_activation` to `false`, controls stay inactive even after a window-focus event, and stay inactive in headless tests.
2. **State precedence:** Read `let st = s.ix().state(key, enabled)` (add `.with_selected(...)` or `.with_indeterminate(...)` if needed). Resolve colors with `st.choose(normal, disabled, focused, pressed, hovered, active)` (6 arguments) and borders with `st.choose_border(normal, disabled, focused, pressed, hovered)` (5 arguments).
3. **Focus rings and roles:** Built-in Ruwel widgets paint Jewel focus outlines from `ComponentState` + `t.global_colors.outlines.focused` and call `.no_focus_ring()` on the underlying Rune element. Never add `.no_focus_ring()` to a custom focusable control unless you paint your own focus outline, and always attach both `.role(...)` and `.label(...)` when calling `ruwel::interactive::<S>(el, key, enabled)`.
4. **One-frame state updates:** Standard `interactive()`, press, and focus handlers call `tx.instant()` so hover, press, focus, and selection changes apply in one frame without animating neighboring layout.

## Callback Signatures and Dynamic Keys

- **Check widget callback bounds:** Most Ruwel widget callbacks accept `impl Fn(...) + Clone + 'static` (or `Rc<dyn Fn(...)>` via constructors such as `BannerLink::new` and `BannerIcon::new`), so a callback can capture a row index or item identifier directly. Always check the widget's signature, because a few older widgets and state-accessor APIs still take `fn` pointers (`#442`).
- **Building custom inline controls:** When a widget's signature does not accept your inline content or callback shape (`#440`, `#442`), keep your custom control small. Derive every color, radius, border, and padding value from `&Theme`, and attach `ruwel::interactive::<S>(el, key, enabled)` rather than rewriting hover and press tracking.
- **Dynamic `&'static str` keys:** Until `#441` replaces `&'static str` keys with owned keys, use fixed indexed key tables or a small bounded key cache for dynamic rows. Do not call `Box::leak` on strings that change on every keystroke or render pass.

## Preventing Local Wrapper Drift

App-local wrapper helpers create bugs when they copy only part of `ruwel::interactive`:

- **Do not duplicate `interactive()` with missing updates:** Omitting `Ix::presses` stops `tooltip_area` from hiding tooltips on press. Omitting `tx.instant()` causes button clicks to animate layout changes over several frames. Omitting `.role(...)`, `.label(...)`, or `.disabled(!enabled)` breaks `ruwel::layout_lint` accessibility checks.
- **Delete temporary shims when upstream ships the widget:** Replace custom spinners, local popup layers, and manual scroll bands with `ruwel::circular_progress_indicator`, `ruwel::indeterminate_horizontal_progress_bar`, `ruwel::popup_menu`, `ruwel::vertically_scrollable_container`, and `ruwel::tooltip_area`.

## Click-Focus, Hover, and Disable Hygiene

- **Match Jewel click-focus rules:** Built-in Ruwel controls acquire focus on pointer press via `interactive()` (`focusable(enabled)` + focus handling; sliders focus at gesture end). If clicking a custom row button shows no focus ring and ignores keyboard shortcuts afterward, check whether `.focusable(enabled)` or press focus handling is missing.
- **Complete every custom focusable control:** Do not leave a custom focusable element with only `.focusable(true)` and `.on_press_tx(...)`. Add `.role(...)`, `.label(...)`, `.disabled(!enabled)`, `Key::Enter` / `Key::Text(" ")` activation, and either Rune's default focus ring or `ruwel::interactive::<S>` + a Jewel focus border with `.no_focus_ring()`. As a temporary workaround for `#443` on an animated reveal toggle, omit `tx.instant()` and `interactive()` on that toggle and wire focus, accessibility, and key handlers directly so the height or reveal transition can animate.
- **Clear state when controls unmount or disable:** When an action disables or removes the focused or hovered element, make sure modal or busy flags do not wait for an `Up` or `Leave` event that never runs on the removed node. Verify `Ix` and busy state in multi-frame headless tests.
