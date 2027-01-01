# Popups, scrollbars and motion

[components.md](components.md) has the examples. This page has the rules behind them.

## Popups

- **All popups are windows of the system.** Their elements stay in the tree of your window, and keys and focus too. A click outside
  closes the popup, and also reaches what is under it.
- **Opening and closing:** the state says if the popup is open. As it opens, call `popup::opened(s, key)`, and in `on_dismiss` call
  `popup::closed(s, tx)`, which gives the focus back. `MenuButton`, the combo boxes and the text menu do this themselves. For a dialog,
  use `dialog::opened` and `dialog::closed`.
- **At the root, last.** An element that comes later is in front.
- **A popup of your own** is `ruwel::popup::popup_view`, with `PopupHandlers::dismiss(..)`. Build its content in the closure that it
  takes, from the state that the closure gets: Ruwel can call it again later. Read the place of the anchor with `cx.window_layout(key)`, never from a position that you kept, because the content can
  scroll.

## Dialogs and Escape

- `dialog` keeps the focus and the pointer inside. It has no dark layer behind it, as in Jewel. Don't add one.
- A popup in a dialog goes in `dialog_popups(cx, dialog_key, || ..)`. In another place it gets no clicks.
- **Escape closes only the top layer:** first the menu or the list, then the dialog. Ruwel's popups do this. If you handle Escape
  yourself, use `.on_key_preview(..)`, close the top layer, and return true.
- **A modal of your own inside the window** is a special case. Then the content behind it needs `.inert().a11y_hidden()`, and the layer
  behind the modal needs `.a11y_hidden()` and no role.

## Scrollbars

- Use the containers of Ruwel, never a "show more" row or a bar of your own. `t.scrollbar.system_style(cx)` is the style that the
  user chose in the system.
- The bar can be over the content. Leave space at the right for a button at the end of a row:
  `ruwel::scrollable_container::scrollbar_content_safe_padding(&style)`.

## Motion and timers

- **A press shows its result in one frame,** because Ruwel's controls call `tx.instant()`. Keep it that way.
- **To animate a part that opens,** use `animated_section` and not a trick in the handler. It takes 300 ms, as in Compose.
  Rune's own springs do not run in a commit that a control's handler made instant.
- **To do something later,** call `tx.wake_after(duration)`, keep the time in the state, and compare it with the clock in the poll. Never
  use a thread that sleeps.
- **To show that something runs,** use the progress components, never a text with dots.
