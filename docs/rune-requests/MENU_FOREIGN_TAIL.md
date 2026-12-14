# Request: keep AppKit's own menu items after the app's when the menus are set again

Draft of a request to Rune, from #749. It is not filed. `rune-menu-foreign-tail.patch` prototypes
it (see [RUNE_PATCHES.md](../RUNE_PATCHES.md)). The sections below are the text for Rune.

## Goal

An app that calls `App::set_menu` again, for example to check the item of its current theme, keeps
the order of each macOS menu. Items that AppKit adds to a menu by itself after the app's items stay
after them. The one an app meets first is the View menu's **Enter Full Screen**
(`toggleFullScreen:`), which AppKit adds to a menu titled View when a window can go full screen.

## The gap, read in source at Rune `4918969f`

- `Native::clear` in `native_menu/macos.rs` removes only the items of the last snapshot. A menu that
  still holds an item AppKit added stays in the bar with that item.
- `Native::set` then appends each new item of a named menu with `NSMenu::addItem`, so the new items
  go after AppKit's item.
- The first `set_menu` meets an empty menu, so its items come first and AppKit's item comes after
  them. Every later call moves AppKit's item to the top.

## Measured

A window that can go full screen, and an app whose items go in a menu named View with
`MenuItem::menu("View")`: three checkable theme items, a submenu and an action. A click in the window
changes the theme, and the app calls `App::set_menu` again to move the check mark. The View menu,
read through accessibility on macOS:

| When | View menu |
| --- | --- |
| After the first `set_menu` | Light, Light with Light Header, Dark, Go to Page, Next Page, Enter Full Screen |
| After the click, as Rune is | Enter Full Screen, Light, Light with Light Header, Dark, Go to Page, Next Page |
| After the click, with the prototype | Light, Light with Light Header, Dark, Go to Page, Next Page, Enter Full Screen |

## Request

Before `Native::set` takes out the last snapshot's items, remember, for each menu, the first item
after the last of them that is not one of them. Insert the new items of that menu before it while it
is still in the menu, and append them as now otherwise. Items the app placed with `after` or in the
app menu keep their own rules.

The prototype keeps that logic in `native_menu/tail.rs`. Its test, `tests/menu_tail_macos.rs`, runs
on the main thread with real `NSMenu`s and no window: a menu of `[a, b]` that the system then gives
`Enter Full Screen`, set again with `[x, y, z]` and then with `[w]`, keeps `Enter Full Screen` last;
with `addItem`, as now, it becomes first.
