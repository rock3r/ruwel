# Split buttons

`ruwel::split_button` is Jewel's `DefaultSplitButton` and `OutlinedSplitButton`: a button with a
chevron at its end that opens a menu. The main part runs the button's own action, and the menu
offers others. The menu is a `ruwel::menu` ([menus.md](menus.md)), and it opens below the button.

![The showcase's Split buttons page in the light theme: a default Run split button with its menu open below it, holding Run with Coverage, Run with Profiler, a separator and Edit Configurations, and a disabled outlined Save split button beside it](img/split-buttons.png)

![The same page in the dark theme](img/split-buttons-dark.png)

## Using it

The split button and its menu are two elements, because the menu has to sit at the window root,
after everything it covers:

```rust
fn run_button() -> SplitButton<App> {
    SplitButton {
        key: "run", chevron_key: "run_chevron", label: "Run".into(), kind: SplitButtonKind::Default, enabled: true,
        on_click: Rc::new(|s: &mut App| s.run()), on_chevron: Rc::new(|_: &mut App| {}), open: Rc::new(|s: &App| s.run_open),
        on_open: Rc::new(|s: &mut App| { s.run_open = true; popup::opened(s, "run_menu") }),
    }
}

fn props() -> MenuProps<App> {
    MenuProps {
        key: "run_menu", anchor: "run", alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.run_menu, state_mut: |s| &mut s.run_menu,
        on_dismiss: Rc::new(|s: &mut App, _mode, tx| { s.run_open = false; popup::closed(s, tx) }),
    }
}

let run = split_button(cx, s, t, &icons, &run_button(), &props(), entries());
// ... later, at the window root:
if s.run_open { root = root.child(split_button_menu(cx, s, t, &icons, &run_button(), props(), entries())) }
```

The label is a `Label` (`Cow<'static, str>`): a literal with `.into()`, as above, or a `String`
built at run time, such as `format!("Run {name}").into()` (#523).

The app keeps whether the menu is open, and a `MenuState` for it. `on_open` opens the menu, and
`on_dismiss` closes it. `on_chevron` is Jewel's `secondaryOnClick`, which runs when the chevron is
clicked. Every callback of a split button is an `Rc` closure, `open` too, though it only reads the
app's state, so the button holds one kind of callback; each may capture what it needs, such as the
row the button is in.

## What it looks like

The colours and sizes come from Jewel's `SplitButtonStyle` for Int UI, in `Theme::split_button`.
Its button styles are the theme's default and outlined button styles.

- The button draws its label inside its padding, and then draws the chevron in a box that is as
  wide as the button is tall.
- A divider 1 pt thick runs down the start of the chevron's box, 4 pt from the button's top and
  bottom.
- The default split button strokes its chevron in white. The outlined one draws it as the icon
  file has it, except in the dark theme, which strokes it in a light grey.
- A disabled split button draws its label, divider and chevron in the disabled colours.

## How it behaves

Ruwel copies the behaviour that Jewel's source code sets. For the behaviour that Compose sets, the
headless oracle runs Jewel and records what it does, and Ruwel matches that.

- A click on the label runs `on_click`. Space and Enter click the focused split button once, on
  release, as a button's keys do.
- A click on the chevron runs `on_chevron`, opens the menu, and focuses the button. The chevron
  takes no focus of its own. A screen reader says "Show menu" for it, where Jewel has "Chevron", and an app can
  [translate it](THEME.md#translating-the-components-texts).
- Down on the focused split button opens the menu. While the menu is open, the button looks
  focused, and the keys go to the menu: Down, Up and Tab move through its items, Enter or Space
  picks one, and Escape closes it.
- The menu is at least as wide as the button.
- A click on the chevron while the menu is open is a click outside the menu: it closes the menu,
  and `on_chevron` doesn't run.
- After the menu closes, the split button has the focus again.
- When the split button is disabled, a click or a key on it does nothing, so its menu can't open.

## Tests

- `split_buttons` (`rune-intui/parity/src/fixtures/split_buttons.rs`, `SplitButtonsFixture.kt`): a
  default and an outlined split button, each also disabled, in both themes. Its scenarios cover the
  keys, held keys, the pointer and the dark theme.
- The fixture's unit tests check that a held Down opens the menu and moves through it, and that the
  chevron opens and closes the menu. A showcase test checks the Split buttons page.
