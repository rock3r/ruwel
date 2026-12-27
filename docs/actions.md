# Actions

An action is something that the user can do in an app, such as Save. An app registers each action once, in
`ruwel_app_core::actions`. This part needs neither Ruwel nor Rune.

For now there are the list and the scopes. Menus, a keymap that the user can change and the command palette
are to use them: see [#12](https://github.com/rock3r/ruwel/issues/12) and [#398](https://github.com/rock3r/ruwel/issues/398).

```rust
use ruwel_app_core::actions::{Action, Actions, Os};

let mut actions = Actions::new();
actions.register(Action::new("file.save", "Save").in_group("File").with_shortcuts(&["mod+s"]))?;
actions.register(
    Action::new("edit.redo", "Redo")
        .in_group("Edit")
        .with_shortcuts(&["mod+shift+z", "mod+y"])
        .with_shortcuts_on(Os::MacOs, &["mod+shift+z"]),
)?;
```

- **The id** must stay the same between versions of the app, because the user's keymap will name the action by it.
- **The default shortcuts** are the same on every OS, unless the action has its own for one. Those replace the
  common ones, and an empty list leaves that OS without any.
- `register` refuses an action whose id is taken, and one with a shortcut that can't be read. The error says which.
- `iter` and `groups` keep the order of registration.

Two actions can have the same shortcut: `register` doesn't check that.

## What an action does

Elements bind actions, so the same action can do something else in each part of a window. This needs the crate's
`scope` feature, which brings in Rune.

```rust
use ruwel_app_core::scope::{BindAction, Binding, CanRun};

let copy = if s.selection.is_empty() { Binding::Disabled } else { Binding::Enabled };
editor.bind_action("edit.copy", copy, |s: &mut App, tx| s.copy(tx))
```

A shortcut and `Tx::dispatch_action` run the nearest enabled binding, from the element with the focus to the root.

| Binding | What happens |
| --- | --- |
| `Enabled` | It runs, and no binding further out does |
| `Disabled` | The next binding outward runs. If there is none, the key goes on to the focused element |
| `Blocking` | Nothing runs, and the key does nothing else |

**Keys that a text field needs.** Rune's keymap comes before the text field with the focus. So a shortcut such as
`backspace` or `a` takes that key from every field inside an element with an `Enabled` or a `Blocking` binding of
its action. Until the keymap of [#893](https://github.com/rock3r/ruwel/issues/893) prevents this, don't give an
action such a key.

`cx.can_run("edit.copy")` says in a view whether something would run, for a menu or a button that shows the action.
The view is built again when the answer changes. `Tx` has the same method.

`can_run` doesn't know handlers added with Rune's own `El::on_action_id`. Its answer can also be wrong when the
focus is in a disabled element and that element or one around it has a `Blocking` binding, because Rune skips the
handlers of a disabled element but not its key context.

## The text of a shortcut

A shortcut is one stroke or more, with spaces between them: `mod+s`, or `ctrl+k ctrl+c`. A stroke is a key after
its modifiers, with `+` between them.

| Part | Text |
| --- | --- |
| Modifiers | `mod` (⌘ on macOS, Ctrl elsewhere), `ctrl`, `alt` (Option on macOS), `shift`, `super` (⌘ on macOS, the Windows key elsewhere) |
| Characters | The character, such as `s`, `1` or `/` |
| Characters with a name | `plus`, `comma`, `space` |
| Other keys | `f1` to `f24`, `enter`, `tab`, `escape`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `left`, `right`, `up`, `down`, `contextmenu`, `printscreen`, `pause` |

Upper case and the order of the modifiers don't matter. For `{` and `}`, write `shift+[` and `shift+]`.

`rune::Keymap` reads the same text. It also takes other names, such as `cmd` and `esc`. This list has one name for
each key, so that two equal shortcuts have equal text.
