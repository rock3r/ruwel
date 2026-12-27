# Setting the macOS menus again puts the app's items after AppKit's own item

Not needed any more: Rune a0965e85 has this itself, its f62c79a06, for
[anomalyco/rune#11983](https://github.com/anomalyco/rune/issues/11983). `rune-menu-foreign-tail.patch` was removed on
2026-12-27.

Draft of an issue for Rune, for #749. Filed as [anomalyco/rune#11983](https://github.com/anomalyco/rune/issues/11983). The prototype is `rune-menu-foreign-tail.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`, macOS 27.3.

AppKit can add **Enter Full Screen** to a menu titled View. The item comes after the app's items. After the app calls `AppHandle::set_menu` again, for example to move a check mark, it comes first.

## Measured

An app calls `AppHandle::set_menu` three times with the same three items in a menu named View. To have the same item at the same place on every run, the test adds it to the `NSMenu` itself, right after the first call. It then reads the titles from the `NSMenu` after each call.

| When | View menu |
| --- | --- |
| After the first `set_menu` | Light, Dark, Next Page, Enter Full Screen |
| After the second | Enter Full Screen, Light, Dark, Next Page |
| After the third | Enter Full Screen, Light, Dark, Next Page |

The same order change was seen in an app on an earlier build, `4918969f`, with the item that AppKit adds.

## Cause, read in the source

In `rune-shell/src/native_menu/macos.rs`, `Native::clear` removes the app's items and keeps a menu that still holds another item. `Native::set` then appends the new items, so they go after AppKit's.

## Request

Before the app's items are removed, remember for each menu the first item after the last of them that is not the app's. Insert the new items before it if it is still in the menu, and append them otherwise. Items placed with `after`, and the app menu, keep their own rules.
