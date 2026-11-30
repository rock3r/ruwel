---
name: ruwel
description: Build, style, debug, and test IntelliJ New UI (Jewel-parity) desktop interfaces in Rust with the `ruwel` crate on `rune`. Use when creating or refactoring Ruwel screens and widgets, wiring custom controls to `Ix`/`HasIx`, resolving `Theme` and `ComponentState` tokens for light/dark themes, implementing Ruwel popups/modals/scrollbars, fixing `ruwel::layout_lint` findings, or testing Ruwel UIs with `ruwel::fonts::runtime`.
compatibility: Requires a Rust project using the `ruwel` and `rune` crates.
---

# Ruwel

Build Jewel-parity Rust desktop UIs on `rune` by using Ruwel's shared contracts (`Ix`, `Theme`, `ComponentState`, `fonts`, and `ruwel::layout_lint`) as one system. For Rune fundamentals — element keys, `El`/`Cx`/`Tx`, `pin` and flex layout, which handlers add up and which replace, linear sRGB `Color`, and headless `Runtime` mechanics — load [../rune/SKILL.md](../rune/SKILL.md) alongside this skill.

## Before Editing UI Code

1. **Check exact signatures before writing code.** Read [references/api-cheatsheet.md](references/api-cheatsheet.md) for `ruwel` signatures and [../rune/SKILL.md](../rune/SKILL.md) for `rune` APIs instead of guessing. Check built-in widgets (`button_tx`, `styled_button`, `icon_action_button`, `toggleable_icon_action_button`, `segmented_control`, `TextField`, `chip`, `checkbox`, `radio`, `link`, `slider`, `list_combo_box`, `MenuButton`, `popup_menu`, `tooltip_area`, `default_banner`, `circular_progress_indicator`, `indeterminate_horizontal_progress_bar`, `vertically_scrollable_container`, `memo_pure`) before writing a custom control.
2. **Replace local workarounds when `ruwel` adds a widget.** Remove app-level spinners, popup containers, and hand-written focus wrappers once `ruwel` provides the widget. Local wrappers that copy `interaction.rs` miss updates to focus, `Tx::instant()`, and tooltip press hiding (`Ix::presses`).
3. **Check `Ix`, `Theme`, and font setup.** Confirm that app and test states start with `Ix::tracking_activation()`, the root view wraps its element in `track_window_activation::<S>(root)`, and fonts come from `ruwel::fonts::text_system()` or `ruwel::fonts::runtime(...)`.

## Mandatory App and Test Wiring

- **Root window activation:** Initialize state with `Ix::tracking_activation()` and wrap the root `El` in `ruwel::track_window_activation::<S>(root)`. `ComponentState::active` checks `Ix::active()` (`tracks_activation && window_active`). Because `Ix::default()` sets `tracks_activation` to `false`, components stay inactive even after a window-focus event, and stay inactive in headless tests.
- **Font setup:** Build `TextSystem` with `ruwel::fonts::text_system()` (which bundles `JEWEL_FONTS` with `FAMILIES`), or use `ruwel::fonts::runtime(...)` in headless tests. Do not test layout or truncation against a plain `Runtime` without Ruwel fonts. Rune text measurement reads the last `TextSystem` created in the process.
- **Release inspector opt-in:** When an app enables the runtime inspector in release builds, call `ruwel::inspector::enable_in_release()` once at startup before launching the window.

## Core Rules

- **Pick the control Jewel would use:** A push button (`button`, `button_tx`, `styled_button`) has a text label only, and it never shows an on or off state. For an on or off choice, use a checkbox, `toggleable_chip`, `toggleable_icon_button` or `segmented_control`. In a toolbar, use icon action buttons (`icon_action_button`, `selectable_icon_action_button`, `toggleable_icon_action_button`), not push buttons.
- **Never change a theme token that matches Jewel only to pass a contrast check:** `Theme` tokens match Jewel's values, and `cargo test` compares them with Jewel's styling dump. When a contrast check or a reviewer flags such a value, keep it. Fix your own colors, or record the difference with its reason, as Ruwel's rules require.
- **Follow the full `interactive()` contract on custom controls:** Custom controls (buttons, switches, icon triggers) must set a distinct key, `.role(...)`, `.label(...)`, `.focusable(enabled)`, `.disabled(!enabled)`, `ruwel::interactive::<S>(el, key, enabled)`, `Key::Enter` / `Key::Text(" ")` activation, `.no_focus_ring()` paired with a Jewel focus outline (or omit `.no_focus_ring()` to keep Rune's default focus ring), and `tx.instant()`. Do not store a second hover or focus state outside `Ix`.
- **A key is identity, not a test tag (`#494`):** A Rune key carries an element's state, focus, animations and accessibility node, and must be unique in a frame. Jewel's test tags may repeat (`Jewel.ComboBox.Popup` is on every combo box popup), so never copy one as a key: derive child keys from the component's key, as Ruwel's combo box popup (`<popup_key>.container`), list combo box list (`<popup_key>.list`) and speed search input (`<list_key>.search_input`) do through `ruwel::derived_keys`. Only the parity harness maps those keys back to Jewel's tags.
- **Keep `Tx::instant()` intentional:** `interactive()` and `button_tx` call `tx.instant()` on press and focus events so button state changes appear in one frame without animating neighboring layout. To animate a section that a Ruwel control opens as Compose's `AnimatedVisibility` does (`#667`), use `animated_section` with an `AnimatedSectionState` that the handler sets and the app's poll steps: it grows, clips and fades the section on Compose's 300 ms tween, and what follows moves with it. `El::keeps_motion()` (`#443`) is only for Rune's springs on the layout such a press changes. Do not drop `tx.instant()` or `interactive()` from the toggle. Since `#451`, `TextField` sets `.motion(rune::Spring::NONE)`, so focus changes on text fields never animate.
- **Account for screen vs. headless color blending:** On-screen `rune::App` windows default to sRGB blending (`srgb_blend: true`), whereas headless `Runtime`, `Renderer`, and `SurfaceRenderer` default to linear-light blending (`#446` tracks making sRGB default everywhere). Low-alpha colors can look different in headless images than on screen. Use opaque `&Theme` tokens (`Theme::light()`, `Theme::dark()`) first, or apply `rune::theme::for_blend(color, background)` for translucent colors in linear-light runs.
- **Avoid stacked borders and clipped boxes:** Do not wrap a bordered Ruwel widget (`TextField`, `segmented_control`, outlined buttons) in another `.border(...)` or background container. Reserve space for border strokes and `.pin(...)` overlays so text and carets never paint over borders or clip.
- **Use Ruwel scrollbars and popup controls:** Use `vertically_scrollable_container` instead of manual `"N more"` or `"Scroll to top"` list bands. For overlays, use high-level controls (`popup_menu`, `list_combo_box`, `tooltip_area`) or `ruwel::popup::popup_layer`. Every Ruwel popup opens as a native OS popup window (`#389`, `#435`, `#438`); `ruwel::in_window_popup` is only for an app's own special case that must stay inside its window.

## Reference Guides

- **Exact `ruwel` and `rune` signatures, `Theme` tokens, and test helpers:** [references/api-cheatsheet.md](references/api-cheatsheet.md).
- **Custom controls, `Ix`/`HasIx`, callback signatures, and focus rules:** [references/interaction-and-state.md](references/interaction-and-state.md).
- **`Theme` tokens, sRGB vs. linear-light blending, borders, fonts, and DPI icons:** [references/theme-contrast-and-layout.md](references/theme-contrast-and-layout.md).
- **Popups, modal dialogs, `Escape` ordering, scrollbars, animations, and timers:** [references/overlays-and-motion.md](references/overlays-and-motion.md).
- **Headless multi-frame `Runtime` tests and fixing `ruwel::layout_lint` findings:** [references/testing-and-linting.md](references/testing-and-linting.md).

## Verification Gate

1. Run headless UI tests with `ruwel::fonts::runtime(...)` across multiple frames (`rt.frame(...)`). Verify initial layout, click-focus rings, hover, keyboard activation, disabled states, and scroll offsets.
2. Run Ruwel's layout linter (`ruwel::layout_lint`) across key screens, data states (empty, populated, long text, minimum window size, light and dark themes), and open overlays. Fix each root cause without suppressing rules.
3. Verify visual and interaction fixes on an actual window at target DPI as well as in headless tests.
