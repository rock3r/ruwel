# Dropdown links

`ruwel::link::dropdown_link` is Jewel's `DropdownLink`: a link with a chevron after its text, which
opens a menu below it. The menu is a `ruwel::menu` ([menus.md](menus.md)).

![The showcase's Links page in the light theme: a Sort by dropdown link with its menu open below it, holding Name, Date and Size](img/links-dropdown.png)

![The same page in the dark theme](img/links-dropdown-dark.png)

## Using it

The link and its menu are two elements, because the menu has to sit at the window root, after
everything it covers:

```rust
fn props() -> MenuProps<App> {
    MenuProps {
        key: "sort_menu", anchor: "sort", alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.sort_menu, state_mut: |s| &mut s.sort_menu,
        on_dismiss: Rc::new(|s: &mut App, _mode, tx| { s.sort_open = false; popup::closed(s, tx) }),
    }
}

let sort = dropdown_link(s, t, &icons, scale, "sort", "Sort by", true, |s| s.sort_open,
    |s| { s.sort_open = true; popup::opened(s, "sort_menu") }, &props(), entries());
// ... later, at the window root:
if s.sort_open { root = root.child(popup_menu(cx, s, t, &icons, props(), entries())) }
```

The app keeps whether the menu is open, and a `MenuState` for it. The link's activation opens the
menu, and `on_dismiss` closes it.

## What it looks like

The link draws its text in the link colours of Jewel's `LinkStyle`, and underlines it while the
pointer is over it, as Ruwel's other links do. After the text comes the theme's dropdown chevron,
at the link's icon size. A disabled dropdown link draws its text and chevron in the disabled
colours.

## How it behaves

Ruwel matches each of these behaviours to Jewel's, as the headless oracle records them.

- A click on the link opens the menu. A second click on the link is a click outside the open
  menu, so it closes the menu and doesn't open it again.
- When the link has the focus, Enter or Space opens the menu. The keys then go to the menu: Down,
  Up and Tab move through its items, Enter picks one, and Escape closes it.
- After the menu closes, the link has the focus again.
- If the keyboard gave the link its focus, the link shows its focus halo while the menu is open
  and after the menu closes. If a click gave the link its focus, the link shows no halo.
- When the dropdown link is disabled, a click or a key on it does nothing, so its menu can't open.

## Tests

- `dropdown_links` (`rune-intui/parity/src/fixtures/dropdown_links.rs`, `DropdownLinksFixture.kt`): an
  enabled and a disabled dropdown link in each theme. Its scenarios cover the keys, the pointer and
  the dark theme.
- A unit test in the fixture checks the clicks and keys above, and a showcase test checks the
  dropdown link on the Links page.
