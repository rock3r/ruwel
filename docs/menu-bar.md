# Menu bar

`ruwel::menu_bar` gives an app a menu bar with submenus, shortcuts, check marks and disabled items.
The app declares it from its state, and it follows the state by itself.

On macOS it is the system's menu bar. On Windows, Linux and the web, an app has no menu bar yet:
the same declaration shows nothing there (#540).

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
    s.menu_bar.show(menus(s));
    // ...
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
  the keys before a text field does, so don't use the ones that edit text.
- The system's menus are built again only when what they show changes.

On macOS the app menu, Edit and Window are already there. A menu with one of those two names adds
its entries to the system's.

## Tests

`rune-intui/tests/menu_bar.rs` runs the showcase headless and picks its items with a script
(`{"menu": "<key>"}`), on every platform. The unit test in `menu_bar.rs` checks that an item runs
the closure of the last draw.
