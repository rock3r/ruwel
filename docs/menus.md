# Menus

`ruwel::menu` is Jewel's `PopupMenu`: a menu of items, separators and submenus that opens in a
native popup window, as every Ruwel popup ([popups.md](popups.md)). The menu and each open submenu
are focusable native popups. The menu sits below the
control that opens it, and each submenu sits beside its item. A split button opens one from its
chevron ([split-buttons.md](split-buttons.md)), a dropdown link from its text
([dropdown-links.md](dropdown-links.md)), and a right-click opens one at the pointer as a context
menu ([context-menus.md](context-menus.md)).

![The showcase's Menus page in the light theme: an Edit button with its menu open below it, holding Cut, Copy and Paste with icons and keybindings, a separator, a Find item whose submenu is open beside it, and a disabled Go to Line item](img/menus.png)

![The same page in the dark theme](img/menus-dark.png)

## Using it

A button that opens a menu is one call, `MenuButton`. The app keeps one `MenuButtonState` for it,
with whether the menu is open and which submenus are open:

```rust
struct App { ix: Ix, edit: MenuButtonState, /* ... */ }

fn entries() -> Vec<MenuEntry<App>> {
    let find = Submenu::new("find", "find_menu", "Find", vec![
        MenuEntry::Item(MenuItem::new("find_text", "Find…", |s| s.find()).keybinding(&["⌘", "F"])),
    ]);
    vec![
        MenuEntry::Item(MenuItem::new("cut", "Cut", |s| s.cut()).icon(AllIconsKeys::Actions::MenuCut).keybinding(&["⌘", "X"])),
        MenuEntry::Separator,
        MenuEntry::Submenu(find),
        MenuEntry::Item(MenuItem::new("line", "Go to Line…", |s| s.go_to_line()).enabled(false)),
    ]
}

let edit = MenuButton::new("edit", "Edit", |s: &App| &s.edit, |s: &mut App| &mut s.edit)
    .entries(entries())
    .view(s, cx, t);
toolbar = toolbar.child(edit.button);
// ... later, at the window root, after everything the menu covers:
root = root.children(edit.menu);
```

`view` returns the button and, while the menu is open, the menu. The menu is a native popup, and
Rune places a native popup in window points, so the menu has to hang from the window root: put
`edit.menu` there. It is `None` while the menu is closed.

The button is an outlined button, and the menu opens below it, at its start. `kind`, `enabled`,
`alignment`, `menu_key` (the popup's key, `<key>.menu` by default) and `container_key` change that.
The menu needs no `Icons` from the app: without them, it draws the items' icons and the submenus'
chevrons with Ruwel's own embedded icons. An app that has its own `Icons` passes them with
`.icons(&icons)`.

`MenuButton` only puts Jewel's button and Jewel's `PopupMenu` together, as Jewel's samples do; Jewel
has no component of this name. It keeps everything the pieces below do: the keys go to the menu
while it is open, a dismissal closes the menu and resets its state, and the button has the focus
again after.

### The pieces

For a menu that a button can't open with `MenuButton`, such as a menu anchored somewhere else, use
the pieces `MenuButton` is made of. The menu and its opener are two elements. The opener hands its
keys to the menu while the menu is open:

```rust
fn props() -> MenuProps<App> {
    MenuProps {
        key: "edit_menu", anchor: "edit", alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.edit_menu, state_mut: |s| &mut s.edit_menu,
        on_dismiss: Rc::new(|s: &mut App, _mode, tx| { s.edit_open = false; popup::closed(s, tx) }),
    }
}

let edit = button(s, t, "edit", "Edit", ButtonKind::Outlined, true, |s| { s.edit_open = true; popup::opened(s, "edit_menu") });
let opener = menu_opener(edit, "edit", |s| s.edit_open, &props(), entries());
// ... later, at the window root:
if s.edit_open { root = root.child(popup_menu(cx, s, t, &icons, props(), entries())) }
```

The app keeps whether the menu is open, and a `MenuState` with the submenus that are open. Its
accessors, the opener's `open` and the items' callbacks may be closures that capture what they need,
such as the row of a table the opener is in. A capturing accessor goes through `menu_state` and
`menu_state_mut`, which give the closure the signature a struct literal can't:

```rust
fn row_props(i: usize) -> MenuProps<App, impl MenuStateRef<App>, impl MenuStateMut<App>> {
    MenuProps {
        key: ROW_KEYS[i].menu, anchor: ROW_KEYS[i].open, alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: menu_state(move |s: &App| &s.rows[i].menu), state_mut: menu_state_mut(move |s: &mut App| &mut s.rows[i].menu),
        on_dismiss: Rc::new(move |s: &mut App, _mode, tx| { s.rows[i].open = false; popup::closed(s, tx) }),
    }
}
```

An item's and an opener's function may capture its row too: `MenuItem::new` and `button` take
closures, and `MenuItem::with_tx` and `button_tx` give them the transaction as well. With
`focus_anchor_on_close`, the anchor takes the focus again as the menu closes, as Jewel's openers do; a
context menu turns it off ([context-menus.md](context-menus.md)). The menu calls `on_dismiss` when it
closes, with the input mode of the dismissal, as Jewel calls
`onDismissRequest(InputMode)`. An item's `on_click` runs before the menu closes. `MenuItem::new` takes a
plain `fn(&mut S)`; `MenuItem::with_tx` takes a closure that gets the transaction too, for the
clipboard, and may capture what it acts on, as the text menu's items capture their field's `TextEdit`
accessor.

Each entry is one of `MenuScope`'s:

| Ruwel | Jewel |
| --- | --- |
| `MenuEntry::Item(MenuItem)`, with `icon`, `keybinding`, `enabled` and `selected` | `selectableItem` |
| `MenuEntry::Submenu(Submenu)`, with `icon` and `enabled` | `submenu` |
| `MenuEntry::Passive`, a function that builds the content | `passiveItem` |
| `MenuEntry::Separator` | `separator()` |

## What the menu looks like

The colours and sizes come from Jewel's `MenuStyle` and `PopupContainerStyle` for Int UI, in
`Theme::menu` and `Theme::popup_container`.

- An item is at least 20 pt tall. Its background is a rounded rectangle, inset 6 pt from each side
  of the menu. The item is coloured by its state: disabled first, then pressed, hovered, focused,
  and normal.
- An item has an icon column when any item of its menu has an icon, and a keybinding column when
  any has a keybinding. On macOS the keybinding's parts are joined with nothing (`⌘X`), and on the
  other platforms with `+`. A screen reader gets the item's text and its keybinding with a comma
  between them, such as `Cut, ⌘X`. The keybinding draws Inter's own `⌘`, as Jewel does. Ruwel names the
  Inter family for it, because Rune draws keyboard symbols in a sans text with the system's UI
  symbol face, whose `⌘` is narrower. "⌘C" is then 23 pt wide at Inter 13, and the menu is as
  wide as Jewel's.
- Every item of a menu is as wide as the widest one.
- A submenu item shows a chevron at its end. While its submenu is open, it keeps its focused colour.
- A separator is a 1 pt line in a 9 pt box.

## How it works

Where Jewel decides a behaviour in its own code, Ruwel follows the code. Where Jewel leaves it to
Compose, such as focus traversal, Ruwel follows what the headless oracle measures on Jewel.

The keyboard:

- The menu opens with no item focused, unless an item is selected: then that item has the focus.
- Down and Tab move the focus to the next item, and Up and Shift-Tab to the previous one. The focus
  skips separators and disabled items, and goes round from the last item to the first. With no item
  focused, Down goes to the first item and Up to the last. Home and End do nothing.
- Enter or Space runs the focused item and closes the menu. When the focused item is a submenu
  item, Enter and Space open its submenu instead, as a click on it does. They never close it.
- When the focused item is a submenu item, Right opens its submenu. From then on the keys go to
  that submenu, because Compose gives the keys to the topmost popup, so Down focuses the submenu's
  first item. Left closes the submenu and gives the focus back to the item that opened it.
- Escape closes the menu and every submenu.

The pointer:

- Hovering an item focuses it, unless a mouse button is held. Hovering a disabled item does
  nothing.
- Hovering a submenu item opens its submenu. Hovering another item of the same menu closes it. A
  click on a submenu item opens its submenu and never closes it, as Jewel 0.43's does (JEWEL-1462;
  Jewel 0.42 closed it). The menu stays open, and the item runs no action of its own: only a click
  on an item that is not a submenu item runs that item and closes every level.
- Each menu and submenu keeps a focus of its own, as each popup does in Compose. With the keys in a
  submenu, moving the pointer onto the item that opened it leaves the submenu's item focused, so
  Enter clicks that item.
- A submenu goes beside its item on the screen, not in the window: near the window's end it opens
  past the window's edge, as Jewel's native submenu does. Only at the screen's edge does it move to
  the other side, or over the menu under it; it then takes the pointer there, so the menu's items
  under it aren't hovered.
- When the pointer leaves a menu's items, the item that had the focus loses it. For the menu itself,
  the opener has the focus again, and for a submenu, its item has it. The menu's padding counts as
  outside its items.
- A press dragged off an item clicks nothing, and no other item looks hovered while the press is
  held.

Placement:

- The menu goes below its opener. It goes above only when it doesn't fit below and there is more room
  above. Jewel's `AnchorVerticalMenuPositionProvider` decides, as for a combo box's list.
- A submenu goes beside its item, 2 pt away from it and 7 pt up. It goes at the item's end when it fits there, or when the
  end has at least as much room as the start; otherwise it goes at the item's start. Jewel's
  `AnchorHorizontalMenuPositionProvider` decides, and Ruwel ports it line for line
  (`menu_position.rs`).
- A menu is never wider than the window. When its items need more room, the menu is as wide as the
  window and their labels wrap onto more lines ([popups.md](popups.md)).

## Closing

| What happens | The menu | `on_dismiss` |
| --- | --- | --- |
| A click outside the menu and its submenus, with any button | The click reaches what it lands on; then the menu closes, when the button comes up | Called once for each open level, in `Touch` |
| A press on a menu, outside the submenus over it | Its submenus close, and their item has the focus again | Not called |
| Escape | Closes | Called once, in `Keyboard` |
| An item clicked, or run with Enter or Space | Closes, after the item's `on_click` | Called once, in the mode of the last input |
| The window goes inactive | Stays open | Not called |

The menu is a native popup, which in Jewel is a Compose scene of its own with its own input mode
([NATIVE_POPUPS.md](NATIVE_POPUPS.md)). The menu starts in `Keyboard` however it opens, switches to
`Keyboard` when the user presses an arrow key, Tab or Escape, and to `Touch` when the user presses a
mouse button inside the menu. Hovering an item doesn't change the mode, and neither do Enter and
Space. So if the user clicks the opener, hovers over an item and then presses Enter, the menu closes
in `Keyboard`, as measured on Jewel's screen. Each submenu has its own mode too, which `MenuState`
keeps for each open level. A click on a submenu item puts the menu in `Touch`, but its submenu
starts in `Keyboard`, so Enter on an item there closes the menu in `Keyboard`.

After every kind of closing, the control that opened the menu has the focus again, unless a click
outside the menu focused another control: that control keeps the focus, as in Jewel.

## Differences from Jewel

None known.

## Tests

- `popup_menus` (`rune-intui/parity/src/fixtures/popup_menus.rs`, `jewel-oracle/.../PopupMenusFixture.kt`):
  a menu in each theme, with icons, keybindings, a separator, a disabled item and a selected item.
  Its scenarios cover the keyboard and the pointer.
- `popup_submenus` (`rune-intui/parity/src/fixtures/popup_submenus.rs`, `PopupSubmenusFixture.kt`): a
  menu with a submenu, a nested submenu and a disabled submenu, light near the window's start and
  dark near its end. Its scenarios cover hover, the keys, the pointer on a menu while the keys are
  in its submenu, a press on the menu's separator, clicks on a submenu item, submenus that go to
  the start of their item, and closing. The fixture records the input mode of each `on_dismiss`.
- `popup_submenus_narrow` (`rune-intui/parity/src/fixtures/popup_submenus_narrow.rs`,
  `PopupSubmenusNarrowFixture.kt`): a window too narrow for the submenu, which covers its menu. Its
  scenario takes snapshots with the submenu over the menu. The pixel check leaves out the parts of
  a control that a popup over it covers (#263), and judges that popup's own pixels instead.
- Unit tests in `menu.rs` check `MenuButton` headless: a click opens its menu below it with its
  entries, an item picked runs and closes it, the keys go to the menu, Escape and a click outside
  close it and reset its state, a disabled button opens nothing, and the menu draws its icons
  without the app's `Icons`.
- Unit tests in `menu_position.rs` check both position providers in device pixels, and unit tests
  in `menu.rs` check that a passive item takes no focus and that the menu's 1 pt border draws over
  its clipped content without shifting item bounds.
