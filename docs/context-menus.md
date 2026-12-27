# Context menus

`ruwel::context_menu` is Jewel's context menu: `ContextMenuRepresentation` in `ContextMenu.kt`,
which shows the items of Compose's `ContextMenuArea` as a Jewel menu where the pointer is. A
secondary press in the area opens it, as the button goes down. The menu is a `ruwel::menu`
([menus.md](menus.md)), with the same items, keys, hover and dismissal. Only where it opens
differs.

![The showcase's Context menus page in the light theme: a box that says to right-click in it, with a context menu open at the pointer, holding Cut, Copy and Paste with icons, a separator, a Share item with its submenu of Copy Link and Email open beside it, a disabled Go to Line item and Select All](img/context-menus.png)

![The same page in the dark theme](img/context-menus-dark.png)

## Using it

The area and the menu are two elements, because the menu has to sit at the window root, after
everything it covers. The app keeps where the menu was opened, and a `MenuState` for it:

```rust
fn props() -> MenuProps<App> {
    MenuProps {
        key: "file_menu", anchor: "file_area", alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
        state: |s| &s.file_menu, state_mut: |s| &mut s.file_menu,
        on_dismiss: Rc::new(|s: &mut App, _mode, tx| { s.file_menu_at = None; popup::closed(s, tx) }),
    }
}

let open = |s: &mut App, at: (f32, f32)| { s.file_menu_at = Some(at); s.file_menu = MenuState::default(); popup::opened(s, "file_menu") };
let area = context_menu_area(cx, s, file_row(s), "file_area", open);
// ... later, at the window root:
if let Some(at) = s.file_menu_at { root = root.child(context_menu(cx, s, t, &icons, props(), at, entries())) }
```

`open` may be a closure that captures what it needs, such as the row the area is in, and the menu's
accessors may too (see [menus.md](menus.md)). It gets the press point in window points, and `context_menu` turns it into the area's points with
the area as drawn, after any scrolling around it (#306): a rect the view read before a scroll can be
stale by the press, as a viewport that scrolled without the view running again leaves it. The
menu's `anchor` is the area, and `focus_anchor_on_close` is false: the area never had the focus, so when the menu closes the focus
goes back to the control that had it as the menu opened, or stays nowhere. Jewel closes a context
menu that has no items at once, so an app with nothing to offer opens no menu.

The area observes the press (`El::on_any_press`, from rune-input-requests.patch) instead of taking
Rune's secondary gesture, which runs only as the button comes up. That opens the menu as the button
goes down, as Compose's `contextMenuOpenDetector` does, and only for a pointer: like Compose's, no
key opens it, where Rune's gesture would also answer the Menu key and Shift+F10. The area counts a
press only when it lands on it by Rune's hit test (`PressSeen::on_self`): not on the part of it a
scrolling list hides, nor on something drawn over it.

## Where it opens

The menu's top-left corner goes at the press point, 2 pt lower (`MenuMetrics.offset`, which Jewel's
`ContextMenu` passes to Compose's `PopupPositionProviderAtPosition`). The menu is a native popup
window, like every Ruwel popup ([popups.md](popups.md)), so the provider works on the screen, as
Jewel's native renderer gives it: where the menu would pass the screen's right or bottom edge, less
4 pt, it goes to the point's other side on that axis, and it never comes closer than 4 pt to the
screen's left or top edge. Near the window's edge it does not flip: it reaches past the window, as
Jewel's native menu does.

## How it behaves

- **Nothing is focused when it opens**, as in Jewel. Down then focuses the first item, and moves
  past the separator and disabled items. Hovering an item focuses it.
- **The keys reach the menu wherever the focus is**, on a control behind it or nowhere. The menu is
  a key layer ([popups.md](popups.md)), so a text field behind it gets no key while it is open.
- **A click on an item** runs it and closes the menu. A click on a disabled item does nothing.
- **Escape, a click outside, and a right-click outside** close it, after the click has reached what
  it lands on, when the button comes up. The release of the right button that opened the menu
  leaves it open, as the menu never saw that press. A right-click elsewhere in the area while the
  menu is open only closes it, as in Jewel: the area reads whether a popup was open as the view was
  built, and doesn't open the menu again.
- **After it closes**, the focus is where it was before, or nowhere (`focused_before`).
- **Leaving the menu** takes the focus off the item the pointer focused when nothing had it before
  the menu opened, so Down starts from the first item again (`leave_menu`).

## Submenus

A `MenuEntry::Submenu` in the entries is Jewel's `ContextSubmenu`, which `ContextMenuRepresentation`
shows as a menu submenu ([menus.md](menus.md)): hovering its item opens it beside the menu, and a
nested one opens beside that. A submenu with no room on its menu's right opens on its left, and
each one decides alone: near the window's right edge Share opens on the left, and More, nested in
it, opens on Share's right again, over the first menu, as in Jewel. The keys are Jewel's: Right opens the focused item's submenu with the item still focused, Down then enters it
at its first item, Left closes the innermost submenu with its item focused again, and Escape closes
the whole menu. A click on an item of any submenu runs it and closes them all.

## Text fields

`text_field_with_menu` is a text field with Jewel's `TextContextMenu` (`ruwel::text_context_menu`):
Cut, Copy and Paste with their icons, a divider, and Select all, each with its keybinding hint
(`⌘X` on macOS, `Ctrl+X` elsewhere). It is the same context menu: it opens where the secondary
button goes down, 2 pt lower. The app keeps one `TextMenuState` for all its fields, as one menu
opens at a time, implements `HasTextMenu`, and attaches `text_context_menu` at the window root.
The field's binding may be a closure that captures what it needs, such as the row the field is in;
the open menu keeps it to reach that field's text.

![The showcase's Text fields page in the light theme: a text field holding "Ada Lovelace" with the word Ada selected, and below the pointer the text menu with Cut and Copy, a disabled Paste, their icons and keybinding hints, a separator and Select all](img/text-fields-menu.png)

![The same page in the dark theme](img/text-fields-menu-dark.png)

What the right press does, as the headless oracle measures Jewel's (`text_context_menu` fixture):

- **The focus doesn't move.** An unfocused field stays unfocused, and a control that had the
  focus keeps it. The items act on the field all the same.
- **The selection.** A press outside the selection, or with none, selects the word under the
  pointer, the word a double-click selects. A press inside the selection keeps it.
- **The items.** Cut and Copy are enabled with a selection; Paste when the clipboard holds text,
  which the menu reads as it opens. Copy leaves the caret at the selection's end, Cut removes the
  selection, and Select all selects the whole text.

The field takes its secondary press itself, so Rune's own field menu, which focuses the field and
moves its caret, stays shut. The area reads the byte under the press from `PressSeen::text_offset`
and the word from `rune::text::word_at` (rune-input-requests.patch, [RUNE_PATCHES.md](RUNE_PATCHES.md)).

A Markdown document whose text people can select has the same menu with only Copy
([markdown.md](markdown.md#markdown-selection)).

## Tests

The `context_menus` fixture is the same area on both sides, filling the window less its padding,
with a menu of Cut and Copy with icons, a separator, a disabled Paste, and Select All. Its scenarios,
in `scenarios/context_menus/`, are `open`, `held_right`, `near_edges`, `item`, `outside`,
`keyboard`, `leave_menu` and `focused_before`; `held_right` holds the secondary button down before it lets go, and the menu shows from
the press on, as in Jewel.
`the_context_menu_takes_the_steps_jewels_does` checks what each step shows, focuses and clicks
against the headless oracle's Jewel, and `the_menu_goes_where_jewels_does` checks the menu's bounds
at four points, near each edge and in the corner. The showcase's
`the_context_menus_page_opens_its_menu_at_the_pointer` opens the page's menu with a right-click.
`a_popup_at_a_position_goes_to_the_point_or_its_other_side_near_an_edge` in `menu_position.rs`
checks the placement on its own, right to left included, and
`a_press_where_the_area_is_scrolled_out_of_view_opens_nothing` checks an area in a list scrolled
partly out of view: a right-click over the hidden part opens nothing, and one on the visible part
opens the menu where the pointer is.

The `context_submenus` fixture opens a menu with Cut, a Share submenu holding Link, Email and a
nested More submenu with Print, and Select All. Its scenarios, `hover`, `keyboard` and
`near_right`, open both submenus by pointer and by key, and near the right edge;
`the_pointer_opens_the_submenus_as_jewels_does` and
`the_keys_open_and_close_the_submenus_as_jewels_do` check each step's focus, clicks and open
submenus against the headless oracle's Jewel. The one-item More submenu's corners and shadow edge
antialias a little darker than Jewel's, as every Ruwel popup's do, which a menu that small shows
over the chrome budget in `near_right`: an allowed difference records it, owned by #307.

The `text_context_menu` fixture is a field holding "Hello brave world" and an Other button. Its
scenarios `caret`, `in_selection`, `outside_selection`, `cut` and `select_all` measure the focus, the
selection and the text after each step, which `the_text_menu_takes_the_steps_jewels_does` checks.
The oracle gives the field a clipboard in memory, empty at each scenario: Compose's desktop
clipboard is the system's, which Cut would overwrite on the machine that runs it. The headless
Rune runs have no clipboard, so `cut_and_paste_go_through_the_clipboard` checks Paste with Rune's
memory clipboard. The showcase's `the_text_fields_page_opens_the_text_menu` opens the menu on the
Text fields page.
