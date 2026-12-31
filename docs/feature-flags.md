# Feature flags and the registry

An app can have settings that change what it does without a new build: a feature that is not ready, a limit, the address of a test
server. `ruwel_app_core::flags` declares and reads them. `ruwel_app::registry` is a page where advanced users find and change them, as
in the Registry dialog of IntelliJ IDEA.

They work on macOS, Windows and Linux, not in a browser. `ruwel_app_core::flags` needs the `flags` feature of `ruwel-app-core`. It
needs neither Rune nor Ruwel, and adds no dependency.

![The registry of a pretend app: changed flags are bold and blue, the command line sets one, and one waits for a restart](img/feature-flags.png)

## Declare the flags

Put each flag in a constant, and all of them in one list:

```rust
use ruwel_app_core::flags::{Flag, Flags, Info, Sources};

const WRAP: Flag<bool> = Flag::bool("editor.wrap-lines", true)
    .group("Editor").title("Wrap long lines").description("A line that is wider than the window continues on the next row.");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).group("Editor").title("Tab size");
const SERVER: Flag<str> = Flag::text("sync.server", "https://notes.example.com").group("Sync").title("Server");
const RENDERER: Flag<str> = Flag::choice("ui.renderer", "auto", &["auto", "gpu", "software"]).group("Window").title("Renderer").needs_restart();

const FLAGS: &[Info] = &[WRAP.info(), TAB.info(), SERVER.info(), RENDERER.info()];
```

| Type | Made with | `get` returns |
| --- | --- | --- |
| On or off | `Flag::bool(id, default)` | `bool` |
| Whole number | `Flag::integer(id, default, min, max)` | `i64` |
| One line of text | `Flag::text(id, default)` | `&str` |
| One of some words | `Flag::choice(id, default, choices)` | `&str` |

An id has letters, digits, `.`, `-` and `_`. Never change the id of a flag, because the files of your users have it.

## Read them

Load the flags once, when the app starts:

```rust
let (flags, arguments) = Flags::load(FLAGS, Sources {
    arguments: env::args_os().skip(1).collect(),
    variables: env::vars_os().collect(),
    prefix: "NOTES_".to_owned(),
    saved: Some(config_folder.join("flags")),
    overrides: Some("/etc/notes/flags".into()),
});
for problem in flags.problems() { log::warn!("Ignored {problem}") }
```

`arguments` has what is left for the app itself. Then read a flag where you need it. This can't fail:

```rust
if WRAP.get(&flags) { … }
```

**The module reads only what you give it.** It never looks at the environment by itself, so a test can give it other values. A source
that you leave out has no values.

**A flag that is not in the list always has its default.** So add each new flag to the list.

## Which value wins

The first of these that has a value for the flag wins:

| | Source | How it looks |
| --- | --- | --- |
| 1 | The command line | `--flag=editor.tab-size=8` |
| 2 | The environment | `NOTES_EDITOR_TAB_SIZE=8` |
| 3 | The user, in the registry | `editor.tab-size = 8` in the file `saved` |
| 4 | The overrides file, for example from a company or an installer | `editor.tab-size = 8` in the file `overrides` |
| 5 | The default | `Flag::integer("editor.tab-size", 4, 1, 16)` |

- **Command line.** A flag is always one argument, `--flag=<id>=<value>`. All other arguments stay with the app, and so does each
  argument after `--`. When a flag is there twice, the last one wins.
- **Environment.** The name is your prefix and the id in upper case, with `_` in place of `.` and `-`. For this reason
  `editor.tab-size` and `editor.tab_size` can't be in one app. Choose a prefix that no other program has.
- **Values.** On or off is `true` or `false`, or `1` or `0`. Spaces around a value don't count.

`Flags::state(id)` has the value and its source.

**A value that can't be used is ignored, and the next source counts.** `Flags::problems()` says what was ignored, and where: a number
out of its range, an unknown word, a line that can't be read, an id that no flag has. The registry shows it too. Two things are not
reported. An unknown id in the user's file can be from another version of the app. An unknown variable can be from another
program.

**While 1 or 2 sets a flag, a change by the user waits.** The change is saved, and acts at the next start without that argument or
variable. The registry shows the value that the app has now, and says this.

### Remote flags

There are no flags from a server. They would be one more source, between the user and the overrides file. That way a user can still
change what the server says. They need the network layer first.

## A change that needs a restart

`needs_restart()` is for a flag that the app reads once, such as the renderer of the window. `get` then returns the same value until
the app ends, also after a change. So two parts of the app never see two values. `State::waits_for_restart()` says that a change
waits.

After `Flags::use_defaults()`, each flag has its default until the app ends, and all other values wait for a restart. It is for
[safe mode](safe-mode.md).

## The file with the user's changes

It has one line for each flag that the user changed, and nothing else:

```text
editor.tab-size = 8
sync.enabled = false
```

- **Only changes.** A flag that goes back to the value it has without the user leaves the file.
- **Other lines stay.** A line that starts with `#`, an id that this version does not know, and a line that can't be read are kept as
  they are.
- **Two windows.** Each save reads the file again and changes only its own lines. So two processes of an app don't undo each other's
  changes. A process sees the changes of the other one only after its next start. If both save at the same moment, one change
  can be lost.
- **No half file.** `Flags::set` writes another file in the same folder, waits until it is on the disk, and then renames it. This
  happens on the thread that calls it.
- **A failed save is an error of `set`, `reset` and `reset_all`.** The change acts anyway until the app ends, and the next change saves
  it too. The registry tells the user.

Don't put passwords in a flag. The file is plain text.

For a settings dialog with pages, see [settings.md](settings.md).

## The registry

```rust
use ruwel_app::registry::{Registry, registry, registry_popup};

// In the state of the app, which reads its flags there too, with WRAP.get(&s.registry.flags):
registry: Registry::new(flags),
// In the poll of the app. It says whether to draw again:
s.registry.poll(tx, &t.texts.app)
// The page:
registry(s, cx, &t, &icons, |s| &s.registry, |s| &mut s.registry)
// At the root of the window, after everything else:
.children(registry_popup(s, cx, &t, |s| &s.registry, |s| &mut s.registry))
```

The search finds words in the id, the title, the description and the group. A changed flag is bold, and blue when it is not selected. The last column says when the
command line, the environment or the overrides file sets the value, and when a change waits for a restart. The part below the list
describes the selected flag and changes it.

A text or a number acts after Enter, or when the user leaves the field. A value that the flag can't have gets a red border and a
line that says what it must be. "Reset All…" asks first.

| Key, with the focus in the list | What it does |
| --- | --- |
| Up, Down, Page Up, Page Down, Home, End | Selects another flag |
| Space | Turns the flag on or off |
| Enter | Goes to the control below the list |
| Delete, Backspace | Resets the flag |

In a text field, Escape brings the old value back.

The texts of the page are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). `poll` takes the same texts,
because a screen reader says it when a change is not saved. The titles, the descriptions and the groups are those of the app. What is wrong
with a value in a file, a variable or an argument stays in English, as in the log.

![The registry in Italian](img/registry-texts.png)

![The registry in Italian in the dark theme](img/registry-texts-dark.png)

IntelliJ IDEA's Registry is the reference. These parts are different:

- The control for a text, a number or a choice is below the list, not in the row.
- The flags are in groups. IntelliJ IDEA sorts them by id, with the changed ones first.
- IntelliJ IDEA changes the value at once and then asks for a restart. Here the old value stays until the restart.
- The page is not a dialog. The app can put it in one, or in its settings.

## How it is tested

The tests are in `rune-intui/app-core/tests/flags.rs` and `rune-intui/app/tests/registry.rs`. No test reads the real environment. The
showcase has a Registry page with the flags of a pretend app, which shows the values that the app uses.
