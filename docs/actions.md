# Actions

An action is something that the user can do in an app, such as Save. An app registers each action once, in
`ruwel_app_core::actions`. This part needs neither Ruwel nor Rune.

There are the list, the scopes, the keymap that the user can change, menus, toolbar buttons, a command palette and a
field that records a shortcut. A page to change the keymap comes later: see [#412](https://github.com/rock3r/ruwel/issues/412).

![The Actions page of the showcase, with its Edit menu open over two panes](img/actions.png)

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
- `register` refuses an id that is taken, empty or has a line break, and a shortcut that can't be read. The error
  says which.
- `iter` and `groups` keep the order of registration.

Two actions can have the same shortcut: `register` doesn't check that, and [the keymap](#the-keymap) reports it.

## What an action does

Elements bind actions, so the same action can do something else in each part of a window. This needs the crate's
`scope` feature, which brings in Rune.

```rust
use ruwel_app_core::scope::{BindAction, Binding, CanRun};

let copy = if s.selection.is_empty() { Binding::Disabled } else { Binding::Enabled };
editor.bind_action("edit.copy", copy, |s: &mut App, tx| s.copy(tx))
```

A shortcut and `Tx::dispatch_action` run the nearest enabled binding, from the element with the focus to the root. In a handler of
a popup, call [`popup::dispatch_action`](popups.md#actions-and-shortcuts-in-a-popup) instead.

| Binding | What happens |
| --- | --- |
| `Enabled` | It runs, and no binding further out does |
| `Disabled` | The next binding outward runs. If there is none, the key goes on to the focused element |
| `Blocking` | Nothing runs, and the key does nothing else |

The window's keymap has rules for sequences and for [the keys of a text field](#keys-that-a-text-field-keeps).

`cx.can_run("edit.copy")` says in a view whether something would run, for a menu or a button that shows the action.
The view is built again when the answer changes. `Tx` has the same method.

Binding very many actions on one element makes every view slower: 1,000 took about 8 ms in all, and 100 about 0.2 ms, in
a release build on a busy Mac. Bind an action in the pane that it belongs to rather than all of them on the root. See
[#934](https://github.com/rock3r/ruwel/issues/934).

`can_run` doesn't know handlers added with Rune's own `El::on_action_id`. Its answer can also be wrong when the
focus is in a disabled element and that element or one around it has a `Blocking` binding, because Rune skips the
handlers of a disabled element but not its key context.

### What the action works on

An action of the window often works on the part that has the focus: the file of a pane, or the selected row of a list. That part
can say what it is about, so the app binds the action once instead of in every pane.

```rust
use ruwel_app_core::scope::{BindAction, Binding, DataKey, ProvideData, ReadData};

const FILE: DataKey<App, File> = DataKey::new("file", |s, id| s.files.iter().find(|f| f.id == id).cloned());

let rename = if cx.data(&FILE, s).is_some() { Binding::Enabled } else { Binding::Disabled };
root.bind_action("file.rename", rename, |s: &mut App, tx| if let Some(file) = tx.data(&FILE, s) { s.rename(file) })
    .children(s.open.iter().map(|file| pane(s, file).provide_data(&FILE, &file.id)))
```

- **`provide_data`** says which one the element is about, as a text such as an id.
- **`data`** gives the data for the nearest element that provides the key, from the one with the focus to the root. The view is built
  again when the focus gets to an element with other data.
- **The data comes from the app's state,** through the function of the key. The function runs only when something asks for the data.
- **An element with nothing to say** doesn't call `provide_data`. Then an element further out counts. When the function finds
  nothing, `data` gives `None`, and doesn't look further out.
- **From a menu, a toolbar or the command palette,** the action gets the data of the pane that it runs in.
- **A disabled element** still provides its data.

This is what `Modifier.provideData` does in Jewel for the IDE's actions. There, an element gives the values themselves.

## Menus

`ruwel_app::menu` makes the items of a menu from the ids of actions. An item has the action's title and the first
shortcut that the keymap has for it, so a change by the user shows at once. It is enabled when the action can run.

```rust
use ruwel_app::menu::ActionMenu;

// In the app's state, one for each menu or menu bar: `edit_menu: ActionMenu::new("edit_item")`.
let items = s.edit_menu.items(cx, s.menu_open, &s.actions, &s.keymap);
let entries = vec![MenuEntry::Item(items.item("edit.copy")), MenuEntry::Item(items.item("edit.paste"))];
```

- **Popup and context menus** take `item`, and [the menu bar](menu-bar.md) takes `bar_item`. Submenus take the same.
- **Call `items` in every draw,** also while the menu is closed. The menu asks which actions can run as it opens, for
  the element that has the focus then, and keeps the answers until it closes.
- **If an action can't run any more** when the user picks its item, nothing happens. The next time the menu opens, the
  item is disabled.
- **An item runs the action** as a shortcut does: the nearest enabled binding from the focus outward. A menu button
  takes the focus, so its menu shows the bindings around the button.
- **The system's menu bar on macOS** gives a shortcut to the window first, so claims, sequences and the nearest
  binding work as without the menu. It doesn't show a sequence, or the shortcut of a disabled item. macOS keeps the
  keys of a disabled item from the window ([rune#12740](https://github.com/anomalyco/rune/issues/12740)), so Ruwel
  doesn't give them to it. These shortcuts work all the same.
- **An id that isn't registered** panics as the menu is built.

## Toolbar buttons

`ruwel_app::toolbar` makes icon buttons from the ids of actions. A button has the action's title as its name, is enabled
when the action can run, and has a tooltip with the title and the first shortcut.

![A toolbar over two panes, with the tooltip of its first button open](img/action-toolbar.png)

![The same toolbar with the menu of its last button open](img/action-toolbar-menu.png)

```rust
use ruwel_app::toolbar::ActionToolbar;

// In the app's state, one for each toolbar: `toolbar: ActionToolbar::new("toolbar")`.
let b = s.toolbar.buttons(s, cx, &theme, &icons, &s.actions, &s.keymap, |s| &s.toolbar, |s| &mut s.toolbar);
let bar = b.bar(vec![
    b.button("edit.copy", AllIconsKeys::Actions::Copy),
    b.toggle("view.wrap", AllIconsKeys::Actions::ToggleSoftWrap, s.wrap),
    b.split("run.start", AllIconsKeys::Actions::Execute, "Other Ways to Run", vec![MenuEntry::Item(b.item("run.debug"))]),
    b.menu("more", "More", AllIconsKeys::Actions::ListFiles, vec![MenuEntry::Item(b.item("edit.rename"))]),
]);
root.child(bar).child(editor).children(b.popups())
```

- **`toggle`** shows whether something is on, which the app says. The action turns it on and off.
- **`menu`** opens a menu below the button, and a second click closes it. The first text tells it from the toolbar's other
  menus, and the second is its name. `item` makes the items, also for a submenu.
- **`split`** is an action's button with an arrow beside it, which opens a menu of other actions.
- **`popups`** has the open menu and the tooltip. Call it after the buttons are made, and put them at the window's root.
- **For the tooltips,** call `toolbar.poll(&theme.tooltip, clock, s.ix().presses)` from the app's poll. Wake at the time
  that it returns.
- **A click leaves the focus where it is,** on a disabled button too. So the action runs in the pane that the user is in.
- **Tab moves the focus onto a button.** The buttons go on showing what the pane that the user came from can do. Space
  or Return gives the focus back to that pane and runs the action there, and the focus stays in the pane. If the pane is
  gone or disabled by then, the action runs from the button's own place.
- **An item of a button's menu** runs its action in that pane too, and the focus is in the pane after it. Escape gives the
  focus back to where it was, the button or the pane. While any menu is open, the buttons show what they showed before.
- **Other content in the toolbar,** such as a search field, is not a pane, and neither is another toolbar. From there the
  buttons still act on the pane that had the focus before.
- **A text field keeps its selection** while the focus is in a toolbar, so Cut and Copy work from a button. It loses the
  selection when the focus goes somewhere else.
- **A pane of your own** has to record its focus in `Ix::focused`, as Ruwel's controls do. Ruwel's text fields need
  nothing. Otherwise the toolbar doesn't know where the user came from, and Space runs the action from the button's own
  place.
- **An id that isn't registered** panics as the toolbar is built.

This is not what IntelliJ does, on purpose. Its toolbar buttons take the focus only while a screen reader is active. An
action runs for the toolbar's `targetComponent`, or without one for the component with the focus, which is then the
button itself. In Ruwel everyone can reach the buttons with the keyboard, so a button has to act on the pane that the
user was in, and an app doesn't have to name it.

## The command palette

`ruwel_app::command_palette` is a popup in which the user finds an action by its name and runs it, as in IntelliJ's Find
Action.

![The command palette over the Actions page, with the actions that match "e"](img/command-palette.png)

```rust
use ruwel_app::command_palette::{self, CommandPalette, HasCommandPalette};
use ruwel_app_core::palette::RecentActions;

// In the app's state: `palette: CommandPalette::new("palette.open", RecentActions::read(&saved_text))`.
impl HasCommandPalette for App {
    fn command_palette(&self) -> &CommandPalette { &self.palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.palette }
    fn actions(&self) -> &Actions { &self.actions }
    fn keymap(&self) -> &Keymap { &self.keymap }
}

// On the window's root, in the view.
root.bind_action("palette.open", Binding::Enabled, command_palette::open::<App>)
    .child(content)
    .children(command_palette::view(s, cx, &theme, &icons))
```

- **It lists what can run** in the pane that had the focus when it opened, also when a toolbar button or a menu opened it.
  *Include disabled actions* adds the others, which can't be picked. The action that opens the palette isn't in the list.
- **The best match comes first:** the same title, then titles that start with the text, then titles that contain it, then
  the others that [speed search](lists.md#speed-search) finds, such as *Rename File* for `rf`. An action matches by its group too, after the titles.
- **Without a text,** it lists the actions that were picked last. Before any was picked, it lists all of them by title.
  `palette.recent().to_string()` is the text to save. It keeps 20.
- **Up, Down, Page Up and Page Down** move the selection while the focus stays in the field, and a screen reader says the
  selected row. Return or a click runs the action. Tab goes to the checkbox and back.
- **Picking an action closes the palette,** gives the focus back to the pane and runs the action there.
- **If the action can't run there any more,** nothing happens. The same goes when the pane is gone, and when a binding
  would run that isn't the one the palette saw.
- **If the app moves the focus** in the same frame in which the action starts, the action runs from where the focus goes.
- **Escape or a press outside** closes the palette and runs nothing. After a press on another control, that one has the
  focus.
- **A pane of your own** has to record its focus in `Ix::focused`, as for [the toolbar](#toolbar-buttons).

In IntelliJ, the palette stays open after an action that turns something on or off, and it shows recent actions only in
internal builds. Ruwel's palette always closes, and shows them to everyone.

## The keymap

A `Keymap` has the shortcuts of each action on one OS: the defaults, with the user's changes on top.

```rust
use ruwel_app_core::actions::Shortcut;
use ruwel_app_core::keymap::{Keymap, UserKeymap};

let (mut user, errors) = UserKeymap::read(&saved_text);
user.hide("file.save", Shortcut::parse("mod+s")?);
user.add("file.save", Shortcut::parse("ctrl+k ctrl+s")?);
let keymap = Keymap::new(&actions, &user, Os::Linux);
```

- **Changes.** `add` gives an action one more shortcut, `hide` takes one away, and `reset` forgets the changes to an
  action, and `reset_all` those to every action. To replace a shortcut, hide the old one and add the new one.
- **Saving.** `user.to_string()` has one change on each line, such as `add ctrl+k ctrl+s -> file.save`. The app
  keeps that text where it likes.
- **A line that can't be read**, for example because a newer version of the app wrote it, changes nothing.
  `errors` says which line it is and why, and saving writes it again as it was.
- **An action that no longer exists** keeps its lines in the user's keymap, and has no shortcut in `Keymap`.
- **Conflicts.** `keymap.conflicts()` lists the pairs of shortcuts with the same keys, and the pairs where one
  starts the other, such as `ctrl+k` and `ctrl+k ctrl+c`. They get in each other's way only where both actions can
  run, so an app can have some on purpose.
- **Search by keys.** `keymap.starting_with(&shortcut)` gives the bindings whose shortcut is this one or starts with it.

## The shortcut field

`ruwel_app::shortcut_field` is a field in which the user presses a shortcut instead of typing its text, for the app's
settings.

![A shortcut field with Ctrl+K Ctrl+C in it, and the menu of its button open](img/shortcut-field.png)

```rust
use ruwel_app::shortcut_field::ShortcutField;

// In the app's state: `shortcut: ShortcutField::new("shortcut", Os::Linux)`, with the OS of the keymap.
let record = s.shortcut.view(s, cx, &theme, &icons, "Shortcut", |s| &s.shortcut, |s| &mut s.shortcut);
root.child(record.field).children(record.menu)
```

- **It records one stroke or two.** A third one starts again. `shortcut()` is what is in the field, and `set` changes it.
- **The app's own shortcuts don't run** while the focus is in the field, and neither do claims. The field records them.
- **Some keys leave the field:** Tab and Shift+Tab move the focus, Escape goes to the dialog, and so does Return once there
  is a shortcut. With another modifier, such as `ctrl+enter`, the field records them.
- **The button adds those keys** from a menu, which can also clear the field. Tab reaches the button.
- **`menu`** is the open menu. Put it where the other popups of the window or of the dialog are.
- **A shortcut that is taken** is recorded all the same. `Keymap::starting_with` and `conflicts` find the others.
- **A character is recorded by the key,** without what Shift does to it: `shift+/` rather than `?`. `keys::stroke` reads a
  key press in the same way, for a field of your own.
- **Not tested:** a physical keyboard and an input method. The tests send the keys that Rune reports for them.

## The keymap page

`ruwel_app::keymap_page` is the page of an app's settings where the user changes the shortcuts of its actions.

![The keymap page with Duplicate selected: its own shortcut Ctrl+K hides Ctrl+K Ctrl+R of Rename](img/keymap-page.png)

![The same page in the dark theme](img/keymap-page-dark.png)

![The page in Italian: Cerca per nome, Ripristina tutto, Aggiungi, Ripristina, and a warning. The actions keep the names that the app gave them](img/keymap-page-texts.png)

![The page in Italian in the dark theme](img/keymap-page-texts-dark.png)

```rust
use ruwel_app::keymap_page::{self, HasKeymapPage, KeymapPage};

let (user, errors) = UserKeymap::read(&saved_text);
let page = KeymapPage::new(actions.clone(), user, errors, Os::Linux); // in the app's state

impl HasKeymapPage for App {
    fn keymap_page(&self) -> &KeymapPage { &self.page }
    fn keymap_page_mut(&mut self) -> &mut KeymapPage { &mut self.page }
    fn keymap_changed(&mut self, tx: &mut Tx) {
        save(self.page.user().to_string());
        self.keys = Keys::new(self.page.keymap());
        ruwel::popup::set_keymap(self, self.keys.rune(), tx);
    }
}

// In the app's poll.
let (changed, next) = s.page.poll(&theme.tooltip, clock, s.ix.presses);
if let Some(at) = next { tx.wake_at(at) }

// In the view.
let view = keymap_page::view(s, cx, &theme, &icons);
root.child(view.page.h_full()).children(view.popups)
```

- **The list** has the actions by group, with their shortcuts at the end. An action that the user changed is bold, and has the
  colour of a link unless it is selected. The arrows, Page Up, Page Down, Home and End move the selection.
- **The search** is by name, also the name of a group, and by shortcut. With both, an action has to match both. `ctrl+k`
  also finds `ctrl+k ctrl+c`.
- **Below the list** the user adds a shortcut to the selected action, takes one away, or resets the action. "Reset All"
  forgets the changes to every action.
- **Each change calls `keymap_changed`** at once. The page has no OK button, and the app does the saving.
- **Conflicts are warnings.** Both actions get a warning sign. Its tooltip, and the sentences below the list, name the other
  action. The sentences also say what the recorded shortcut would do, before the user adds it. The user can keep both, because the two may never run in the same place.
- **Lines that can't be read** are at the bottom with the reason. They stay in what the app saves, also after "Reset All".
- **`popups`** are the open menus of the page's two shortcut fields and the tooltip. Put them where the popups of the window are.
- **The texts** are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). This is so for the palette and the
  shortcut field too.
- **Not in the page:** keymaps with a name, mouse shortcuts, and import or export.

## The keys of a window

`Keys` makes a window follow a keymap. It needs the crate's `keys` feature, which brings in Rune.

```rust
use ruwel_app_core::keys::{ClaimKey, Keys, UseKeys};

let keys = Keys::new(&keymap);
app.keymap(keys.rune());                   // and `popup::set_keymap(s, keys.rune(), tx)` when the user changes a shortcut
root.use_keys::<App>(&s.keys);             // on the window's root element, in the view
list.claim_key("q".parse()?, |s: &mut App, _| s.close_preview());
```

- **Sequences.** After the first stroke of `ctrl+k ctrl+c`, the next one has two seconds. A stroke that doesn't go on
  with the sequence ends it and does nothing else. Escape, a press of the pointer and another window with the focus end
  it too, and so does a stroke that comes when the focus is on another element than after the last one. A modifier alone
  doesn't.
- **A stroke starts a sequence, or goes on with it,** only towards an action that can run or that is `Blocking`.
  Where there is none, the first stroke goes to the focused element.
- **A short shortcut that starts a longer one** runs at once, also when it is a sequence itself. The longer one works
  only where the short one's action can't run.
- **Several windows** can share one `Keys`. Each window has its own sequence.
- **Dialogs.** A modal element gets no keys from the window's root. There, shortcuts of one stroke still run, but
  sequences and claims need `use_keys` inside it. For `ruwel::dialog`, that is
  `DialogSpec::new(…).around(move |content| content.use_keys::<App>(&keys))`, with a clone of the window's `Keys`. On
  the element that `dialog` returns, it does nothing.
- **Menus.** An open menu keeps every key, also over a dialog.
- **Claims.** An element can claim a key while the focus is in it, whatever the keymap and a text field do with that
  key. The nearest claim runs, and it ends a sequence.
- **Input methods.** While an input method is composing in a Ruwel field, the field gets every key.

### Keys that a text field keeps

A shortcut doesn't take a key that the text field with the focus uses, also when the user chose it. Any other
key, such as `f5` or `escape`, goes to the keymap first, and reaches the field when no action can use it.

`x` in the first column is any character. *Editable* is a field that isn't read-only, and *area* is a field of
several lines.

| Keys | Field | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| `x` | editable | alone, `shift`, `alt`, `alt+shift` | alone, `shift`, `ctrl+alt`, `ctrl+alt+shift` | alone, `shift`, `ctrl+alt`, `ctrl+alt+shift` |
| `left` `right` | any | alone, `shift`, `alt`, `alt+shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` |
| `up` `down` | area | alone, `shift`, `alt`, `alt+shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` |
| `home` `end` | any | alone, `shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` |
| `backspace` `delete` | editable | alone, `shift`, `alt`, `alt+shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` | alone, `shift`, `mod`, `mod+shift` |
| `enter` | editable area | alone, `shift` | alone, `shift` | alone, `shift` |
| `tab` | editable area | alone | alone | alone |
| `a` `c` | any | `mod` | `mod` | `mod` |
| `v` `x` | editable | `mod` | `mod` | `mod` |
| `z` | editable | `mod`, `mod+shift` | `mod`, `mod+shift` | `mod`, `mod+shift` |
| `y` | editable | | `mod` | `mod` |
| `insert` | any | | `mod` | `mod` |
| `insert` | editable | | `shift` | `shift` |
| `a` `b` `e` `f` `n` `p` | any | `ctrl`, `ctrl+shift` | | |
| `d` `h` `k` | editable | `ctrl`, `ctrl+shift` | | |

- **Ctrl+Alt with a character** can be AltGr on Windows and Linux. The field keeps it only when it types a character.
  Otherwise a shortcut of one stroke runs. A sequence that starts so can't be used in a field.
- **On macOS, `ctrl+k`** deletes to the end of the line, so a sequence that starts with it can't be used in a field.
- **A field that isn't Ruwel's** needs the key context itself: see `TEXT_FIELD` and the constants after it in `keys`.
- **AltGr and dead keys on Linux** were measured on GNOME 50.1 with Wayland, with a virtual keyboard and the German and
  Polish layouts. AltGr+Q types `@` and AltGr+L types `ł`, and `ctrl+alt+q` and `ctrl+alt+l` don't run. With the left
  Alt they run, and nothing is typed. A dead key and a letter type `é`, and the keymap doesn't see the dead key.
- **Ctrl+AltGr** arrives without `alt`. In the Polish layout, Ctrl+AltGr+L is the same event as Ctrl+L, so it should run
  a `ctrl+l` shortcut.
- **Not measured:** input methods, X11, KDE, a physical keyboard, Windows and macOS. To see the keys on a system, run
  `cargo run -p ruwel-app --example key_check -- ctrl+alt+q ctrl+alt+l` in `rune-intui`. Click its text
  field first. It prints each key that arrives, the shortcut that runs and the text in the field.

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
