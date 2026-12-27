# Menu bar

`ruwel::menu_bar` gives an app a menu bar with submenus, shortcuts, check marks and disabled items.
The app declares it from its state, and it follows the state by itself.

On macOS it is the system's menu bar. On Windows, Linux and the web, where the system has none, the
app draws the same menus in its window.

The showcase declares a View menu: the three themes, with a check mark on the current one, a Go to
Page submenu with a check mark on the current page, and Next Page with its shortcut. macOS adds
Enter Full Screen itself.

| The View menu | Go to Page |
| --- | --- |
| ![The showcase's View menu on macOS: Light checked, Light with Light Header, Dark, Go to Page, Next Page with ⇧⌘N, and Enter Full Screen](img/menu-bar-view.png) | ![The Go to Page submenu, listing every page of the showcase with Buttons checked](img/menu-bar-go-to-page.png) |

Jewel has no menu bar of its own. A Compose Desktop app uses AWT's `MenuBar`, which on macOS is the
system's too.

## Using it

The app keeps a `MenuBarState`, connects it once before it runs, and shows its menus from its view:

```rust
struct App { ix: Ix, menu_bar: MenuBarState<App>, dark: bool, /* ... */ }

fn menus(s: &App) -> Vec<BarMenu<App>> {
    vec![BarMenu::new("View", vec![
        BarEntry::Item(BarItem::new("dark", "Dark Theme", |s: &mut App| s.dark = !s.dark).checked(s.dark)
            .shortcut("mod+shift+d".parse().unwrap())),
        BarEntry::Separator,
        BarEntry::Submenu(BarMenu::new("Zoom", vec![
            BarEntry::Item(BarItem::new("zoom_in", "Zoom In", |s: &mut App| s.zoom_in()).enabled(s.can_zoom_in())),
        ])),
    ])]
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    s.menu_bar.show(menus(s)); // macOS
    let bar = menu_bar::IN_WINDOW.then(|| // everywhere else
        menu_bar::window_bar(cx, s, &s.theme, &s.icons, "bar", |s| &s.menu_bar, |s| &mut s.menu_bar, menus(s)));
    let (bar, menu) = bar.map_or((None, None), |b| (Some(b.bar), b.menu));
    col().child(title_bar(/* ... */).children(bar)).child(/* ... */)
        .children(menu) // at the window root, after everything it covers
}

fn main() {
    let app = ruwel::fonts::app(spec());
    ruwel::menu_bar::connect(&app, |s| &s.menu_bar, |s| &mut s.menu_bar);
    app.run();
}
```

- Each item has a key of its own, which no other item of the bar has.
- An item's closure may capture values. The item runs the closure of the last draw, so the values
  are never out of date.
- `BarItem::with_tx` also gets Rune's transaction, for example to copy text or to quit.
- A shortcut works wherever the focus is. `mod` is ⌘ on macOS and Ctrl elsewhere. The system takes
  the keys before a text field does, and so does a bar in the window, so don't use the ones that
  edit text.
- For keys that the window handles itself, use `BarItem::shortcut_hint` and `BarItem::window_shortcut`. The menu then
  only shows them, and the window gets them first. [The menus of actions](actions.md#menus) do that.
- The system's menus are built again only when what they show changes.

On macOS the app menu, Edit and Window are already there. A menu with one of those two names adds
its entries to the system's.

## In the window

`window_bar` gives the bar, to put in the title bar or in a row of its colour, and the open menu, to
attach at the window root.

- A click on a title opens its menu. While a menu is open, the pointer on another title opens that
  one instead.
- F10 opens the first menu. Left and Right go to the menus beside the open one, after they close or
  open a submenu. The rest of the keys are a popup menu's (see [menus.md](menus.md)).
- The titles never take the focus. When the menu closes, the control or text field that had the
  focus has it again, and the field keeps its selection, for a Copy item to act on.
- Shortcuts don't work while a menu or another focusable popup is open.

The menus are native popups. Rune draws no images in those yet (#548), so on screen the check marks
are missing until it does. They show in the headless snapshots.

## Differences from Jewel

Jewel has no menu bar to draw in a window. Compose Desktop's is AWT's, drawn by Swing, which Ruwel
doesn't have. So `window_bar` is an addition of Ruwel's, part of epic #12, and there is no parity
fixture for it. Nothing in it is a colour or a size of Ruwel's own:

| Part | From |
| --- | --- |
| A title's background, hover, press, corners, height and side padding | The dropdown in Jewel's title bar (`TitleBarStyle.dropdownStyle`), in each theme. An open title looks hovered. |
| A title's text | The same dropdown's content colour. A disabled title takes the dropdown's disabled arrow colour, since the dropdown's disabled text has the colour of its enabled text. |
| The menus | Jewel's popup menu, unchanged |
| The check mark | The IntelliJ Platform's `AllIcons.Actions.Checked`, in the place of the item's icon |

## Tests

`rune-intui/showcase/tests/menu_bar.rs` runs the showcase headless and picks its items with a script
(`{"menu": "<key>"}`), on every platform. The unit test in `menu_bar.rs` checks that an item runs
the closure of the last draw, and those of `window_bar` open its menus with the pointer and the
keys, and check its shortcuts, its focus and its colours.
