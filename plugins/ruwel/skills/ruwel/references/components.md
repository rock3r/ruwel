# Components, by task

Find the task, then copy the example. Each example compiles against this version of Ruwel.

- [Run a command](#run-a-command) · [Turn something on or off](#turn-something-on-or-off) · [Pick one of many](#pick-one-of-many) · [Set a number in a range](#set-a-number-in-a-range)
- [Type text](#type-text) · [Show many items](#show-many-items) · [Open a menu](#open-a-menu) · [Ask or tell the user](#ask-or-tell-the-user)
- [Show progress](#show-progress) · [Arrange a window](#arrange-a-window) · [Show text, icons and pictures](#show-text-icons-and-pictures) · [Build your own](#build-your-own)

How to read the examples:

- `s: &App` is the state, `cx: &mut Cx<App>`, `t: &Theme`, `icons: &Icons`, and `scale` is `cx.env().scale`.
- A `// State:` line is a field of `App` and its first value.
- An example gives its elements. **`root`** is a popup: put it in the last `.children(..)` of the window's root.
- Keys and labels are literals here. A `String`, or `("row", i)` for a key, works too, except where a comment says so.

```rust
use ruwel::button::button_tx;
use ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::dialog::{self, DialogSpec, dialog, dialog_popups};
use ruwel::got_it::{GotItBalloonPosition, GotItButton, GotItContent, GotItTooltip, got_it_tooltip};
use ruwel::icons::AllIconsKeys;
use ruwel::interaction::in_popup_scope;
use ruwel::lazy_tree::{LazyTree, TreeAccess, lazy_tree};
use ruwel::link::dropdown_link;
use ruwel::list_combo_box::ListItems;
use ruwel::list_selection::SelectionMode;
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem, MenuProps, MenuState, Submenu};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::selectable_list::{ListAccess, ListItem, SelectableList, selectable_lazy_column};
use ruwel::speed_search::{SearchAccess, SpeedSearch, speed_searchable_lazy_column};
use ruwel::split_button::{SplitButton, SplitButtonKind, split_button, split_button_menu};
use ruwel::text_context_menu::{TextMenuKeys, text_context_menu};
use ruwel::text_field::TextArea;
use ruwel::tree::TreeItem;
use ruwel::wrapping::wrapping_text;
use ruwel::{
    AnimatedSectionState, BannerIcon, BannerKind, BannerLink, ButtonKind, ListComboBoxProps, ListComboState,
    Loading, LoadingState, MarkdownDocument, Orientation, Outline, Panes, ScrollKeys, SearchKeys, SearchTextField, SkeletonShape, SplitKeys, TabActions,
    TabItem, TabKind, TabStripKeys, TextField, Theme, ToggleableState, TooltipState, animated_section, badge, button,
    checkbox, circular_progress_indicator, default_banner, divider, external_link, group_header,
    horizontal_progress_bar, horizontal_split_layout, icon_action_button, icon_button,
    indeterminate_horizontal_progress_bar, info_text, link, list_combo_box, list_combo_box_popup, markdown, menu,
    on_off_button, popup, radio, segmented_control, skeleton, skeleton_like, slider, tab_strip, text_field_with_menu, title_bar,
    toggleable_chip, toggleable_icon_action_button, tooltip_area, tooltip_popup, tooltip_text, tri_state_checkbox,
    vertically_scrollable_container,
};
use rune::{Cx, El, TextEdit, Tx, col, row, text};
use std::rc::Rc;
```

## Run a command

**`button`**: a command with a text label. One `Default` button in a view, the others `Outlined`. **`button_tx`** also
gives the transaction, for the clipboard, the focus or the window.

```rust
// State: saved: bool = false
let save = button(s, t, "save", "Save", ButtonKind::Default, !s.saved, |s: &mut App| s.saved = true);
let copy = button_tx(s, t, "copy", "Copy Path", ButtonKind::Outlined, true, |_: &mut App, tx| tx.copy("/notes"));
(save, copy)
```

**`icon_action_button`**: a command in a toolbar. It shows only an icon, and the label is its name for a screen reader.
Add a tooltip. `icon_button` is the one for other places. For a toolbar made of actions with shortcuts, see
[app-parts.md](app-parts.md).

```rust
// State: refreshed: u32 = 0
icon_action_button(s, t, icons, scale, "refresh", "Refresh", AllIconsKeys::Actions::Refresh, true, |s: &mut App| s.refreshed += 1)
```

**`split_button`**: a main command, with variants of it in a menu.

```rust
// State: runs: u32 = 0
// State: run_open: bool = false
// State: run_menu: MenuState = MenuState::default()
let run = SplitButton {
    key: "run".into(), chevron_key: "run_more".into(), label: "Run".into(), kind: SplitButtonKind::Default, enabled: true,
    on_click: Rc::new(|s: &mut App| s.runs += 1), on_chevron: Rc::new(|_: &mut App| {}), open: Rc::new(|s: &App| s.run_open),
    on_open: Rc::new(|s: &mut App| { s.run_open = true; popup::opened(s, "run_menu") }),
};
let props: MenuProps<App> = MenuProps {
    key: "run_menu".into(), anchor: "run".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
    state: |s| &s.run_menu, state_mut: |s| &mut s.run_menu,
    on_dismiss: Rc::new(|s: &mut App, _, tx| { s.run_open = false; popup::closed(s, tx) }),
};
let entries = || vec![MenuEntry::Item(MenuItem::new("run_debug", "Debug", |s: &mut App| s.runs += 1))];
let el = split_button(cx, s, t, icons, &run, &props, entries());
let root = s.run_open.then(|| split_button_menu(cx, s, t, icons, &run, props.clone(), entries()));
(el, root)
```

**`link`**: go to another place in the app. **`external_link`**: open the browser. It has an arrow.

```rust
// State: page: &'static str = "home"
let settings = link(s, t, scale, "to_settings", "Settings", true, |s: &mut App| s.page = "settings");
let guide = external_link(s, t, icons, scale, "guide", "Read the guide", true, |s: &mut App| s.page = "guide");
(settings, guide)
```

## Turn something on or off

**`checkbox`**: a setting in a form, or one of several that can all be on. **`on_off_button`**: one setting that acts at
once. **`tri_state_checkbox`**: the parent of checkboxes that differ.

```rust
// State: wrap: bool = true
// State: sync: bool = false
let wrap = checkbox(s, t, icons, scale, "wrap", "Wrap lines", s.wrap, true, |s: &mut App| s.wrap = !s.wrap);
let sync = on_off_button(s, t, icons, scale, "sync", s.sync, true, |s: &mut App, on| s.sync = on).label("Sync notes");
let all = match (s.wrap, s.sync) { (true, true) => ToggleableState::On, (false, false) => ToggleableState::Off, _ => ToggleableState::Indeterminate };
let both = tri_state_checkbox(s, t, icons, scale, "both", "All", all, true, |s: &mut App| { let on = !(s.wrap && s.sync); (s.wrap, s.sync) = (on, on) });
(wrap, sync, both)
```

**`toggleable_icon_action_button`**: an on or off choice in a toolbar. **`toggleable_chip`**: a filter above a list.

```rust
// State: preview: bool = true
// State: only_mine: bool = false
let preview = toggleable_icon_action_button(s, t, icons, scale, "preview", "Preview", AllIconsKeys::Actions::ListFiles, s.preview, true, |s: &mut App| s.preview = !s.preview);
let mine = toggleable_chip(s, cx, t, "mine", "Only mine", s.only_mine, true, |s: &mut App| s.only_mine = !s.only_mine);
(preview, mine)
```

## Pick one of many

**`radio`**: two to five choices in a form. **`segmented_control`**: two to four short choices that change a view.
`radio_button_chip` does the same as a chip, and `selectable_icon_action_button` with icons.

```rust
// State: size: usize = 0
// State: tab: usize = 0
let radios = row().gap(12.0).children(["Small", "Large"].into_iter().enumerate()
    .map(|(i, label)| radio(s, t, icons, scale, ("size", i), label, s.size == i, true, move |s: &mut App| s.size = i)));
let views = segmented_control(s, t, "views", &[("view_list", "List"), ("view_board", "Board")], s.tab, true, |s: &mut App, i| s.tab = i);
(radios, views)
```

**`list_combo_box`**: more choices than fit. The state holds the selected index and whether the list is open.
`ListComboBoxProps::new` takes literal items. For a popup with other content than a list of labels, use `combo_box` and
`combo_box_popup`. Such a popup is as high as its content; `ComboBoxProps::with_max_popup_height` gives it a limit, and it scrolls.

```rust
// State: folder: ListComboState = ListComboState::default()
// State: folders: Vec<String> = vec!["Work".into(), "Home".into()]
let items: ListItems = s.folders.iter().cloned().collect();
let props = || ListComboBoxProps::keyed("folder", "folder_popup", true, items.clone(), |s: &App| &s.folder, |s: &mut App| &mut s.folder);
let el = list_combo_box(s, t, Some(icons), scale, props()).label("Folder").w(160.0);
let root = s.folder.open.then(|| list_combo_box_popup(s, cx, t, props()));
(el, root)
```

## Set a number in a range

**`slider`**: a value that does not have to be exact. For an exact number, use a `TextField` with a check.

```rust
// State: volume: f32 = 40.0
slider(s, t, "volume", "Volume", s.volume, (0.0, 100.0), 0, true, |s: &mut App, v| s.volume = v, |_: &mut App| {}).w(200.0)
```

## Type text

**`TextField`**: one line, at least 144 points wide. For a smaller one, write `.w(64.0).min_w(64.0)` after `view`. Check the text in the view: the outline and a line below the field say what is wrong. Show an
error only after the user typed (`on_change`) or tried to submit, and turn off the button that submits.

```rust
// State: email: TextEdit = TextEdit::new("ada")
// State: email_typed: bool = false
let wrong = s.email_typed && !s.email.text.contains('@');
let field = TextField::new("email").label("Email").placeholder("name@example.com")
    .outline(if wrong { Outline::Error } else { Outline::None })
    .on_edit(|s: &mut App| &mut s.email).on_change(|s: &mut App, _text, _tx| s.email_typed = true).on_submit(|_: &mut App, _tx| {})
    .view(s, t, &s.email).w(240.0);
let problem = wrong.then(|| text("An email address has an @.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(t.global_colors.text.error));
col().gap(4.0).child(field).children(problem)
```

A field is at least 144 points wide. For a number, make it narrower with `.w(64.0).min_w(64.0)` after `view`.

**`text_field_with_menu`**: a field with Cut, Copy and Paste on a right-click. One `text_context_menu` serves all fields.

```rust
// State: name: TextEdit = TextEdit::new("")
let field = text_field_with_menu(cx, s, t, TextMenuKeys::derived("name"), &s.name, "Name", true, |s: &mut App| &mut s.name).w(240.0);
let root = text_context_menu(cx, s, t, icons);
(field, root)
```

**`TextArea`**: more than one line. For code, give its `view` a theme with the font of the editor:
`Theme { default_text_style: t.editor_text_style.clone(), ..t.clone() }`. **`SearchTextField`**: a filter, with a button that clears it.
Both have `on_change`, and the clear button calls it too.

```rust
// State: body: TextEdit = TextEdit::new("")
// State: query: TextEdit = TextEdit::new("")
let area = TextArea::new(ScrollKeys { container: "body".into(), content: "body_text".into(), scrollbar: "body_bar".into() })
    .label("Text").placeholder("Write here").on_edit(|s: &mut App| &mut s.body).view(s, cx, t, &s.body).w(240.0).h(72.0);
let search = SearchTextField::new(SearchKeys { field: "search", clear: "search_clear", history: "search_history" })
    .decorated(true).label("Search notes").placeholder("Search notes").on_edit(|s: &mut App| &mut s.query).view(s, t, icons, scale, &s.query).w(240.0);
(area, search)
```

## Show many items

**`selectable_lazy_column`**: rows with a label that the user selects, with the mouse or the keys. It builds only the rows
in view, and scrolls by itself. Its key is a literal, and a row has the key of its `ListItem`.

- **Read the selection** with `files.selected_keys()`. **Select a row** with `files.selection = ListSelection::of(&["file3"], None)`.
- **Change the rows** in `files.items`. The selection stays, because it has keys. A new `SelectableList` starts without one.
- **Give the list a background** other than the panel's. In the dark theme, a selected row without the focus has the colour of
  the panel, so nobody sees it there. Ruwel has no token for it.
- A row is one line of text. For more in a row, see "Rows with controls in them" below: such rows have no selection.

```rust
// State: files: SelectableList = SelectableList::new((0..200).map(|i| ListItem::new(format!("file{i}"), format!("File {i}"))).collect(), SelectionMode::Single)
let list = selectable_lazy_column(s, t, "files", ListAccess::new(|s: &App| &s.files, |s: &mut App| &mut s.files));
col().w(200.0).h(120.0).fill(if t.is_dark { t.palette.gray(1) } else { t.palette.gray(14) }).child(list)
```

**`speed_searchable_lazy_column`**: the same list, and typing finds a row. `speed_searchable_tree` does it for a tree.

```rust
// State: people: SelectableList = SelectableList::new(vec![ListItem::new("ada", "Ada"), ListItem::new("alan", "Alan")], SelectionMode::Multiple)
// State: find: SpeedSearch = SpeedSearch::default()
let access = ListAccess::new(|s: &App| &s.people, |s: &mut App| &mut s.people);
let search = SearchAccess::new(|s: &App| &s.find, |s: &mut App| &mut s.find);
col().w(200.0).h(80.0).child(speed_searchable_lazy_column(s, cx, t, Some(icons), scale, "people", "people_input", access, search))
```

**`lazy_tree`**: items in folders. The closures get the key of the item that was clicked or opened with a double click.

- **Read `selected_keys()`,** and do not keep the clicked item: the arrow keys change the selection without a click. The user can
  select more than one row.
- **Change the items** with `project.set_roots(roots)`, which keeps the selection and the open folders. `toggle(key)` opens a folder.
- **To filter the tree,** make a `LazyTree::new(found, &folders)` with all its folders open, and copy `selection` and `focused` from
  the old tree. Keep the old `open_keys()`, for when the filter is empty again.
- A long name is cut at the edge without "…", and the lint reports it as `clip`. Allow it for the path `*/<key>/*`.

```rust
// State: project: LazyTree = LazyTree::new(vec![TreeItem::node("src", "src", vec![TreeItem::leaf("main", "main.rs")])], &["src"])
// State: opened: String = String::new()
let access = TreeAccess::new(|s: &App| &s.project, |s: &mut App| &mut s.project, |_: &mut App, _key: &str| {}, |s: &mut App, key: &str| s.opened = key.to_owned());
col().w(200.0).h(80.0).child(lazy_tree(s, t, icons, scale, "project", access))
```

**Rows with controls in them**: build them yourself, and put them in a scroll container. Make each key from the item's id,
also the key of the row, and find the item by its id in the callbacks. With an index, the focus goes to another row when
an item goes away.

```rust
// State: todos: Vec<(u32, String, bool)> = vec![(7, "Buy bread".into(), false), (9, "Call Ada".into(), true)]
let rows = s.todos.iter().map(|(id, title, done)| {
    let id = *id;
    row().key(format!("todo{id}")).w_full().px(8.0).gap(8.0).items_center().justify_between()
        .child(checkbox(s, t, icons, scale, format!("todo{id}_done"), title.clone(), *done, true,
            move |s: &mut App| if let Some(todo) = s.todos.iter_mut().find(|todo| todo.0 == id) { todo.2 = !todo.2 }))
        .child(icon_button(s, t, icons, scale, format!("todo{id}_delete"), format!("Delete {title}"), AllIconsKeys::General::Close, true,
            move |s: &mut App| s.todos.retain(|todo| todo.0 != id)))
});
let keys = ScrollKeys { container: "todos".into(), content: "todos_rows".into(), scrollbar: "todos_bar".into() };
vertically_scrollable_container(s, cx, t, scale, keys, &t.scrollbar.system_style(cx), col().w_full().children(rows)).w(240.0).h(120.0)
```

## Open a menu

Menus, lists and tooltips are always windows of the system, never drawn in your window.

**`MenuButton`**: a button that opens a menu. Use it before the lower parts `popup_menu` and `menu_opener`.
`MenuItem::with_tx` gives the transaction. The key of the menu is the key of the button with `.menu`, here `more.menu`.

```rust
// State: more: MenuButtonState = MenuButtonState::default()
// State: sort: u32 = 0
let view = MenuButton::new("more", "More", |s: &App| &s.more, |s: &mut App| &mut s.more).icons(icons).entries(vec![
    MenuEntry::Item(MenuItem::new("more_export", "Export…", |_: &mut App| {}).icon(AllIconsKeys::Ide::External_link_arrow).enabled(!s.saved)),
    MenuEntry::Separator,
    MenuEntry::Submenu(Submenu::new("more_sort", "more_sort_popup", "Sort By", vec![
        MenuEntry::Item(MenuItem::new("sort_name", "Name", |s: &mut App| s.sort = 0).checked(s.sort == 0)),
        MenuEntry::Item(MenuItem::new("sort_date", "Date", |s: &mut App| s.sort = 1).checked(s.sort == 1)),
    ])),
]).view(s, cx, t);
let root = view.menu;
(view.button, root)
```

**`dropdown_link`** opens the same menu from a link, and **`context_menu`** from a right-click:

```rust
// State: at: Option<(f32, f32)> = None
// State: note_menu: MenuState = MenuState::default()
let area = context_menu_area(cx, s, row().padding(8.0).child(text("Right-click me").font(t.body()).color(t.content_color)), "note", |s: &mut App, at| {
    (s.at, s.note_menu) = (Some(at), MenuState::default());
    popup::opened(s, "note_menu");
});
let props: MenuProps<App> = MenuProps {
    key: "note_menu".into(), anchor: "note".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
    state: |s| &s.note_menu, state_mut: |s| &mut s.note_menu,
    on_dismiss: Rc::new(|s: &mut App, _, tx| { s.at = None; popup::closed(s, tx) }),
};
let entries = vec![MenuEntry::Item(MenuItem::new("note_delete", "Delete", |_: &mut App| {}))];
let root = s.at.map(|at| context_menu(cx, s, t, icons, props, at, entries));
(area, root)
```

```rust
// State: sort_open: bool = false
// State: sort_menu: MenuState = MenuState::default()
let props: MenuProps<App> = MenuProps {
    key: "sort_menu".into(), anchor: "sort".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
    state: |s| &s.sort_menu, state_mut: |s| &mut s.sort_menu,
    on_dismiss: Rc::new(|s: &mut App, _, tx| { s.sort_open = false; popup::closed(s, tx) }),
};
let entries = || vec![MenuEntry::Item(MenuItem::new("by_name", "Name", |_: &mut App| {}))];
let el = dropdown_link(s, t, icons, scale, "sort", "Sort by", true, |s: &App| s.sort_open,
    |s: &mut App| { s.sort_open = true; popup::opened(s, "sort_menu") }, &props, entries());
let root = s.sort_open.then(|| menu::popup_menu(cx, s, t, icons, props.clone(), entries()));
(el, root)
```

**The menu bar** is `ruwel::menu_bar`: the system's on macOS, and `window_bar` in the window elsewhere. Make its items from
actions: [app-parts.md](app-parts.md).

## Ask or tell the user

**`dialog`**: a question that the user must answer first. Call `dialog::opened` as it opens and `dialog::closed` as it
closes. Escape calls the close function too. Popups of the controls in the dialog go in `dialog_popups`, not in the root,
and those controls are built in `in_popup_scope`. Give the first field, or else a button, `.autofocus()`.
In an app that uses Rune's own popup host (`ruwel::shared_popup::connect`), use `dialog_view` for a dialog with a text field: its
closures get the state, and a field in `dialog` takes no text there.

- **Keep the texts of the fields in the state after the dialog closes,** and clear them when it opens. Rune can call `on_edit` once
  more after the dialog closed. With an `Option<Draft>` and `get_or_insert_default()`, that call opens the dialog again.
- Return in a field presses the `default_button()`, unless the field has an `on_submit`. The width of the `DialogSpec` includes
  the padding.

```rust
// State: asking: bool = false
// State: title: TextEdit = TextEdit::new("")
// State: kind: ListComboState = ListComboState::default()
fn close(s: &mut App, tx: &mut Tx) { s.asking = false; dialog::closed(s, tx) }
let open = button(s, t, "new", "New Note…", ButtonKind::Outlined, true, |s: &mut App| { s.asking = true; dialog::opened(s, "new_note") });
let kinds = || ListComboBoxProps::new("kind", "kind_popup", true, &["Note", "List"], |s: &App| &s.kind, |s: &mut App| &mut s.kind);
let root = if s.asking {
    let body = in_popup_scope("new_note", || col().w_full().gap(8.0)
        .child(TextField::new("title").label("Title").placeholder("Title").on_edit(|s: &mut App| &mut s.title).view(s, t, &s.title).w_full().autofocus())
        .child(list_combo_box(s, t, Some(icons), scale, kinds()).label("Kind").w(120.0)));
    let ready = !s.title.text.trim().is_empty();
    vec![
        dialog(cx, t, DialogSpec::new("new_note", "New note", 320.0), close, || body, || vec![
            button_tx(s, t, "new_cancel", "Cancel", ButtonKind::Outlined, true, close),
            button_tx(s, t, "new_create", "Create", ButtonKind::Default, ready, close).default_button(),
        ]),
        dialog_popups(cx, "new_note", || s.kind.open.then(|| list_combo_box_popup(s, cx, t, kinds())).into_iter().collect()),
    ]
} else { Vec::new() };
(open, root)
```

**`default_banner`**: news about a whole page, at its top. **`inline_banner`**: about one part of it. For news that comes
while the user does something else, use a notification: [app-parts.md](app-parts.md).

```rust
// State: offline: bool = true
s.offline.then(|| default_banner(s, t, icons, scale, BannerKind::Warning, "You are offline.",
    &[BannerLink::new("retry", "Try Again", |s: &mut App| s.offline = false)], None,
    &[BannerIcon::new("offline_close", "Close", AllIconsKeys::General::Close, |s: &mut App| s.offline = false)]).w_full())
```

**`tooltip_area`**: a name or a hint for one control. The poll shows and hides it.

```rust
// State: tip: TooltipState = TooltipState::default()
let gear = icon_action_button(s, t, icons, scale, "gear", "Settings", AllIconsKeys::General::Settings, true, |_: &mut App| {});
let area = tooltip_area(&t.tooltip, |s: &mut App| &mut s.tip, gear);
let root = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "gear", "gear_tip", &s.tip, || tooltip_text(t, &t.tooltip, scale, "Settings"));
(row().child(area), root)
```

```rust
// In `AppSpec::poll`, for each `TooltipState`:
fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let (changed, wake) = s.tip.poll(&Theme::light().tooltip, clock, s.ix.presses);
    if let Some(at) = wake { tx.wake_at(at) }
    changed
}
```

**`got_it_tooltip`**: explains a new thing once, and points at it.

```rust
// State: tour: bool = true
let tip = GotItTooltip {
    key: "tour".into(), anchor_key: "board".into(), container_key: None, position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    content: GotItContent {
        body_key: "tour_body".into(), body: "Drag a note to another column.".into(), header: Some(("tour_header".into(), "The board".into())),
        icon_or_step: None, link: None, secondary: None, max_width: None, timeout: None, image: None,
        primary: Some(GotItButton { key: "tour_ok".into(), label: "Got It".into(), action: Rc::new(|_: &mut App| {}) }),
    },
};
let anchor = button(s, t, "board", "Board", ButtonKind::Outlined, true, |_: &mut App| {});
let (el, root) = got_it_tooltip(s, cx, t, icons, scale, s.tour, &tip, |s: &mut App| s.tour = false, anchor);
(el, root)
```

## Show progress

**`horizontal_progress_bar`** when you know how much is done, the other two when you don't. For work on another thread, use
the tasks of [app-parts.md](app-parts.md): they come with a bar, a list and Cancel.

```rust
(horizontal_progress_bar(t, 0.3).w(240.0), indeterminate_horizontal_progress_bar(t, 240.0, scale), circular_progress_indicator(t))
```

## Arrange a window

**`vertically_scrollable_container`**: content that can be taller than its place. Give it a height, or let it grow. There is
also `horizontally_scrollable_container`, `two_way_scrollable_container`, and `bottom_following_container` for a log. See
[Show many items](#show-many-items) for an example.

**`horizontal_split_layout`**: two panes with a divider that moves. Its keys are literals. `vertical_split_layout` puts one
above the other. **`tab_strip`**: open documents.

```rust
// State: split: f32 = 0.3
// State: open_tab: usize = 0
let tabs: Vec<TabItem> = ["Notes", "Board"].into_iter().enumerate()
    .map(|(i, label)| TabItem { key: ("tab", i).into(), close_key: ("tab_close", i).into(), label: label.into(), icon: None, closable: false }).collect();
let strip = tab_strip(s, cx, t, icons, scale,
    TabStripKeys { strip: "tabs".into(), area: "tabs_area".into(), content: "tabs_row".into(), scrollbar: "tabs_bar".into() },
    TabKind::Default, &t.tab.default, &t.scrollbar.system_tab_strip_style(cx), &tabs, s.open_tab,
    TabActions::new(|s: &mut App, i| s.open_tab = i, |_: &mut App, _| {})).w_full();
let panes = Panes { first: col(), second: col().w_full().child(strip), first_min: Some(80.0), second_min: Some(120.0) };
horizontal_split_layout(cx, t, scale, SplitKeys { container: "split", handle: "split_handle", label: "Files and note" }, s.split,
    |s: &mut App, f| s.split = f, panes).w(400.0).h(80.0)
```

**`group_header`**: the title of a part of a form. **`divider`**: a line between two parts. **`title_bar`**: the bar at the top
of a window.

```rust
let bar = title_bar(t, "bar", s.ix.window_active, None, |b| row().w_full().h_full().center().child(text("Notes").font(t.body()).color(b.content)));
(bar, group_header(t, "General", true, None, None), divider(t, Orientation::Horizontal).w(240.0))
```

**`animated_section`**: a part that opens and closes. Call `details.set(open)` in the handler, and `details.poll(clock)` in
the app's poll, as for a tooltip. When the poll returns `true` first, also call `tx.instant()`, or the part takes twice as long.

```rust
// State: details: AnimatedSectionState = AnimatedSectionState::new(true)
let content = col().key("details_content").child(info_text(t, scale, "Written on Monday"));
let height = cx.layout_size("details_content").map_or(0.0, |[_, h]| h);
col().children(animated_section(&s.details, "details", scale, height, content))
```

**`Loading`**: a skeleton while content loads, and then a fade to the content. Call `loading.set(false)` and `tx.instant()` when the
content arrives, and `loading.poll(clock)` in the app's poll. **`skeleton`** draws a generic shape. **`skeleton_like`** draws the blocks
of the app's own layout, built with stand-in data.

```rust
// State: loading: LoadingState = LoadingState::new(true)
let note = |words: &'static str| col().w_full().gap(4.0).child(info_text(t, scale, words));
col().w(240.0)
    .child(Loading::new("note", &s.loading).view(cx, t, || skeleton_like(t, note("Written on Monday")), || note("Written on Friday")))
    .child(skeleton(t, SkeletonShape::Row { diameter: 32.0, lines: 2 }))
```

## Show text, icons and pictures

A label is
`text(..).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(t.content_color)`. **`info_text`**: a grey help text.
**`wrapping_text`**: text of more than one line. **`badge`**: a short mark, such as New. `clickable_badge` acts on a click.

```rust
let help = info_text(t, scale, "Saved 2 minutes ago");
let long = wrapping_text(&t.default_text_style, scale, "A note can have more than one line of text.").color(t.content_color).w(160.0);
let new = badge(s, cx, t, "new", "New", &t.badge.blue_secondary, true);
let icon = icons.of(AllIconsKeys::General::Information).size(16.0).description("Information").view(cx, t);
(help, long, new, icon)
```

**`markdown`**: a Markdown text at a fixed width. Parse it in the handler that changes it, not in the view. `lazy_markdown` is for a
long document, `markdown_with` for text that can be selected and code with colours, and `markdown_with_images` for pictures.
`markdown_with_menu` and `lazy_markdown_with_menu` add a Copy menu.

```rust
// State: note: MarkdownDocument = MarkdownDocument::parse("Read [the guide](https://example.com).")
markdown(s, cx, t, "note", &s.note, 320.0, true, &t.scrollbar.system_style(cx), |_: &mut App, _url| {})
```

**`ruwel::image::async_image`**: a picture from a file or the network. It loads and caches it on another thread. Read the documentation
of `ruwel::image::ImageLoader` first, because the state has to keep a loader and an `ImagePresentation`.

## Build your own

First look for a variant:

| You need | Use |
| --- | --- |
| Your own content in a control | `button_with`, `button_tx_with`, `checkbox_with`, `tri_state_checkbox_with`, `radio_with`, `chip_with`, `toggleable_chip_with`, `radio_button_chip_with`, `segmented_control_with`, `IconButton` |
| A control without its label, for example in a table | `bare_checkbox`, `bare_tri_state_checkbox`, `bare_radio` |
| Another look | `button::styled_button`, `button::styled_button_with`, `link::link_with_style`, `link::external_link_with_style`, `title_bar_with_style`, `divider_with` |
| An icon button that shows a state, not in a toolbar | `selectable_icon_button`, `toggleable_icon_button` |
| Another size | `circular_progress_indicator_big`, `indeterminate_horizontal_progress_bar_filling` |
| The look of a list row, in a list of your own | `selectable_list::simple_list_item`, `selectable_list::simple_list_item_matched` |
| The found letters of a search in a label | `search::matched_text` |
| A scrollbar over a list that scrolls by itself | `scroll_indicator` |

For a new control, see [interaction-and-state.md](interaction-and-state.md). For a new popup, use `popup::popup_layer`, or
`popup::popup_view` in an app that uses Rune's own popup host (`ruwel::shared_popup::connect`), and see
[overlays-and-motion.md](overlays-and-motion.md). **`memo_pure`** keeps an expensive part until its props change.
