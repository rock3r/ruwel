---
name: ruwel
description: Build, style, debug, and test IntelliJ New UI (Jewel-parity) desktop apps in Rust with the `ruwel` crates on `rune`. Use when starting an app with Ruwel, choosing a component, writing or refactoring screens and custom controls (`Ix`/`HasIx`, `Theme`, `ComponentState`), adding popups, dialogs, menus, toolbars, shortcuts, notifications, background tasks, logs or settings (`ruwel-app`, `ruwel-app-core`), testing with `ruwel-test`, or fixing `ruwel::layout_lint` findings.
compatibility: Requires a Rust project using the `ruwel` and `rune` crates.
---

# Ruwel

Ruwel is Jewel's Int UI in Rust, on the `rune` UI crate. Read the reference for your task before you write code: the Rust
examples in `start.md`, `components.md` and `app-parts.md` compile against this version, and what you remember may not.

| Task | Read |
| --- | --- |
| Start an app, `Cargo.toml`, `main.rs`, fonts, icons, state traits, run it, take a picture | [references/start.md](references/start.md) |
| Find a component by what the user does, with an example to copy | [references/components.md](references/components.md) |
| Commands and shortcuts, toolbar, command palette, background tasks, notifications, logs, crash and bug reports, About, flags | [references/app-parts.md](references/app-parts.md) |
| Test an app, read a layout lint finding, use the inspector, drive the running app | [references/testing-and-linting.md](references/testing-and-linting.md) |
| Write a control that Ruwel does not have | [references/interaction-and-state.md](references/interaction-and-state.md) |
| Popups, Escape, scrollbars, timers, motion | [references/overlays-and-motion.md](references/overlays-and-motion.md) |
| Colours, borders, fonts, text that wraps | [references/theme-contrast-and-layout.md](references/theme-contrast-and-layout.md) |
| `El`, `Cx`, `Tx`, flex layout, keys, handlers of Rune | [../rune/SKILL.md](../rune/SKILL.md) |

An exact signature is in the source of the crate: `rune-intui/src/ruwel/<module>.rs`, `rune-intui/app/src/`,
`rune-intui/app-core/src/` and `rune-intui/test/src/`. The icon keys are in `rune-intui/embedded/keys.rs`, but
only a few have a file: see [Icons](references/start.md#icons).

## Do

- **Look for it first.** Ruwel has most controls, and `ruwel-app` has most parts around them. Write your own only when
  `components.md` and `app-parts.md` have none.
- **Wire the root once:** `Ix::tracking_activation()` in the state, and `track_window_activation::<S>(root)` around a root that
  fills the window. With `Ix::default()` all controls look inactive.
- **Put each popup at the window's root,** after everything that it covers. Popups of controls in a dialog go in `dialog_popups`.
- **Call the poll of each part that has one,** in `AppSpec::poll`: tooltips, animated sections, tasks, notifications, logs.
- **Make a key from the item's id,** such as `format!("note{id}")`, on the row and on its controls. A key is the identity of an
  element, and must be there once in a window.
- **Give each control a name.** An icon has no text, so its label is what a screen reader says.
- **Read colours and sizes from `&Theme`,** and `scale` from `cx.env()`.

## Do not

- **Do not draw a popup, a dialog or a dark layer inside the window.** Ruwel's popups are always windows of the system.
  `ruwel::in_window_popup` is only for an app's own special case.
- **Do not use a push button as a switch or in a toolbar.** Use a checkbox, `on_off_button`, a chip or `segmented_control` for a
  choice, and icon action buttons in a toolbar.
- **Do not put a border around a control that has one,** such as a `TextField` or a `segmented_control`.
- **Do not change a theme token because a contrast check fails.** The tokens are Jewel's. Change your own colours.
- **Do not turn off a lint rule to make a test pass.** Correct the layout.
- **Do not copy a part of `ruwel::interactive`** in a helper of your own. Such a helper misses the focus, the press or the name.

## Common mistakes

| What you see | Cause |
| --- | --- |
| Rune's error about two versions of `rune`, or a trait of Ruwel "is not implemented" | `rune` is not the commit that Ruwel uses. See `start.md` |
| Code in another font than JetBrains Mono | The app starts with `rune::App::new`. See `start.md` |
| A tooltip, a task or a balloon never shows or never goes away | Its poll is missing |
| A shortcut does nothing | No `use_keys` on the root, no `App::keymap`, or no `bind_action` |
| A dialog opens again as it closes | `on_edit` makes the state of the dialog again. See `dialog` in `components.md` |
| An icon is an empty box | Its file is not in the program. See Icons in `start.md` |
| A menu opens in the wrong place, or does not close | `popup::opened` or `popup::closed` is not called |
| The focus jumps to another row | The key has the index and not the id |
| A list is empty, or pushes the rest out of the window | The list needs a height, or `.grow(1.0).min_h(0.0)` on each column above it |

## Before you say that it is done

1. `cargo test`, with `ruwel-test`: open each screen, act as the user does, and check the result. Each step also checks the
   layout. Test an empty state, long text, the smallest window and the dark theme.
2. Look at each screen in both themes, with `--snap` or in the running app.
3. Open each popup in the running app too. A picture and a test draw it, but not as a window of the system. If you can't, say so.
