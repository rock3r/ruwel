# Settings

`ruwel_app::settings` is the settings dialog of an app, as in IntelliJ IDEA: a tree of pages, a search that finds single options, and
OK, Cancel and Apply. `ruwel_app_core::settings` has the pages, the search and the changes that are not saved yet. It draws nothing.

Both work on macOS, Windows and Linux, not in a browser. `ruwel_app_core::settings` needs the `settings` feature of `ruwel-app-core`.

![The settings of a pretend app: a search for "text" shows three pages, and an orange frame is around the option that it finds. The page Signature is blue, because it has changes](img/settings.png)

## Declare the settings

A setting is a flag ([feature-flags.md](feature-flags.md)). So it has a type and a default, the app reads it with `get`, and a file
keeps what the user changes. The pages say where each setting is:

```rust
use ruwel_app_core::flags::{Flag, Flags, Info, Sources};
use ruwel_app_core::settings::{Page, PageOption, Pages};

const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap long lines").description("Long text continues on the next row.");
const FONT: Flag<str> = Flag::choice("editor.font", "Inter", &["Inter", "JetBrains Mono"]).title("Font");
const SIZE: Flag<i64> = Flag::integer("editor.size", 13, 8, 40).title("Size");
const FLAGS: &[Info] = &[WRAP.info(), FONT.info(), SIZE.info()];

let pages = Pages::new([
    Page::new("editor", "Editor").option(WRAP.info()),
    Page::new("editor.font", "Font").parent("editor").keywords("text letters")
        .option(FONT.info())
        .option(PageOption::from(SIZE.info()).keywords("height zoom")),
]);
```

A page comes after its parent. Pages with the same parent are in the order of the list. `Pages::new` panics when two pages have the same
id, or when a parent is missing.

Keywords are words that the user may look for, but that the page doesn't show. The choices of a flag are keywords of its option already.

To keep the changes, give `Sources::saved` a path. If the app has a registry too, give each of the two its own list of flags. They can
have the same file, because a save changes only the lines of the changed flags.

## Show the dialog

```rust
use ruwel_app::settings::{self, Settings, settings_dialog, settings_popups};

// In the state of the app, which reads its settings there too, with WRAP.get(&s.settings.flags):
settings: Settings::new(flags, pages),
// In the handler of a menu item or a button:
settings::open(s, |s| &mut s.settings)
// Or with a search, for a link to one option:
settings::open_with_search(s, "font size", |s| &mut s.settings)
// At the root of the window, after everything else:
.children(settings_dialog(s, cx, &t, &icons, |s| &s.settings, |s| &mut s.settings, |ui, page| ui.options(page)))
.children(settings_popups(s, cx, &t, |s| &s.settings, |s| &mut s.settings, Vec::new))
```

A window can have one settings dialog. The open lists of its combo boxes are native windows.

`ui.options(page)` draws all options of the page, one under the other. For a page without options it draws links to the pages under it.

| Flag | Control |
| --- | --- |
| On or off | Checkbox |
| Whole number, or text | Text field |
| One of some words | Combo box |

The label is before a field or a combo box. In a narrow dialog it is above.

The texts of the dialog are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). The names of the pages and of
the settings are those of the app, and so is the reason when a page of the app refuses to save.

![The settings in Italian](img/settings-texts.png)

![The settings in Italian in the dark theme](img/settings-texts-dark.png)

## Draw a page yourself

The last closure of `settings_dialog` gets a `PageUi` and the id of the page, and returns what is on it. The dialog can be a window of
its own, which draws again without the app's view. So the closure owns what it uses, and takes the rest from the `PageUi`: `ui.state()`,
`ui.cx()` and `ui.theme()`. Use any Ruwel component there:

- `ui.option(id)` draws the control for one flag.
- `ui.mark(id, element)` puts the frame of the search around an option that you draw. The option must be on the `Page`, with
  `PageOption::new(id, label)`.

A page can also change something that is not a flag, for example the shortcuts. Then say what the dialog does with it:

```rust
Settings::new(flags, pages).own_page("signature", OwnPage {
    is_changed: |s: &App| s.edited != s.signature,
    // After an error, the dialog stays open and shows the text.
    apply: |s| { save(&s.edited).map_err(|error| error.to_string())?; s.signature = s.edited.clone(); Ok(()) },
    // For the Reset link, and each time that the dialog opens.
    reset: |s| s.edited = s.signature.clone(),
})
```

`own_page` panics when there is no page with the id. Such a page gets all the space at the right and must scroll by itself. The last argument of `settings_popups` builds its popups.

## Change, save and cancel

The dialog changes a copy. The app uses a new value only after Apply or OK. Cancel, and Escape without a search, drop the changes.

A page with changes has a blue name in the tree, and a Reset link at its title. The link brings back the values that the page had when
the dialog opened or after the last Apply. It does not bring back the defaults.

| Problem | What the dialog does |
| --- | --- |
| A value that the flag can't have | The field gets a red border and a line that says what it must be. OK and Apply save nothing and go to the field |
| The file can't be written | An error at the bottom. The app keeps its old values, and the dialog keeps the changes |
| A page of the app returns an error | The dialog goes to that page and shows the error. The flags, and the pages before it, are saved already |
| The file has a line or a value that can't be used | A warning. The line stays in the file |

Apply and OK write all changed flags at once, to a new file that then takes the place of the old one.

## The search

The search finds words in the titles and the keywords of pages, and in the labels, the descriptions and the keywords of options. Each
word of the search must be the start of a word there. Capital letters don't matter, and accents don't either: "cafe" finds "Café".
Words can also be in the titles of the pages above. "editor size" finds the option Size on the page Editor › Font, but one word at
least must be in the option or in its page.

The tree then shows the pages with a match, and what is above them. The current page stays if it is one of them. If not, the dialog goes to
the best match: a page with the word in its title comes first. An orange frame is around each option that matches.

Two limits:

- In languages that don't put spaces between words, the search finds only the start of a run of letters.
- Accents don't matter in the Latin letters of European languages. Other letters must be the same.

### Why the app declares its options

The other way is to draw all pages out of sight and to take the texts from them. We tried both, with 40 pages of 10 options each, in a
release build on Linux:

| | Declared options | Texts of drawn pages |
| --- | --- | --- |
| Time to make the index | 0.5 ms | 56 to 59 ms, and 4 to 6 ms to start |
| Finds keywords, and choices in a closed list | Yes | No |
| Finds options that the app draws itself | When the page declares them | Yes |
| Makes the index again | Never | When a page changes |

A search in the declared options took 13 to 32 µs. So each letter that the user types can search at once.

## The keys

| Key | What it does |
| --- | --- |
| Command+F on macOS, Ctrl+F on Windows and Linux | Goes to the search |
| Up, Down in the search | Selects another page |
| Up, Down, Home, End in the tree | Selects another page |
| Left, Right in the tree | Closes or opens a page |
| A letter in the tree | Goes on in the search |
| Enter | OK |
| Escape | Ends the search. Without a search, Cancel |

The focus starts in the search field. When the dialog closes, it goes back to where it was.

IntelliJ IDEA is the reference. These parts are different:

- The focus starts in the search. IntelliJ IDEA starts in the page.
- Enter in the search is OK. In IntelliJ IDEA it goes to the page.
- IntelliJ IDEA also makes the page darker around the options that the search finds. Here they have only the frame.
- The buttons have the same order on each system: Cancel, Apply, OK.

## How it is tested

The tests are in `rune-intui/app-core/tests/settings.rs` and `rune-intui/app/tests/settings.rs`. The showcase has a Settings page with the
settings of a pretend app. One of its pages, Signature, is drawn by the app and is not a flag.
