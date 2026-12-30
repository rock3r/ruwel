# Start an app

## Contents
- [Cargo.toml](#cargotoml)
- [The smallest complete app](#the-smallest-complete-app)
- [What the state needs](#what-the-state-needs)
- [Icons](#icons)
- [Run it and look at it](#run-it-and-look-at-it)

## Cargo.toml

```toml
[package]
name = "notes"
version = "0.1.0"
edition = "2024"

[dependencies]
ruwel = { package = "rune-intui", path = "../ruwel/rune-intui" }
# The same line as `rune` in rune-intui/Cargo.toml. Another Rune does not compile with Ruwel.
rune = { git = "https://github.com/rock3r/rune.git", rev = "<the rev in rune-intui/Cargo.toml>" }
# Only when the app uses them. See app-parts.md.
ruwel-app = { path = "../ruwel/rune-intui/app" }
ruwel-app-core = { path = "../ruwel/rune-intui/app-core" }

[dev-dependencies]
ruwel-test = { path = "../ruwel/rune-intui/test" }
```

`ruwel-app` turns on all features of `ruwel-app-core`. An app without `ruwel-app` names the ones that it uses.

Instead of `path`, all of Ruwel's crates can have `git` and one same `rev`. Use the Rust version of Ruwel's
`rust-toolchain.toml`.

## The smallest complete app

`src/main.rs`, with its tests. Copy it, then change it.

```rust
use ruwel::{ButtonKind, HasInspector, HasIx, Icons, Inspector, Ix, TextField, Theme, button, checkbox, icons::Embedded, inspector, track_window_activation};
use rune::{App, AppSpec, Cx, El, TextEdit, col, row};
use std::{cell::Cell, sync::Arc};

struct Note { id: u32, title: String, done: bool }

// `dark` is the theme of the last frame, for the inspector's own window.
struct Notes { ix: Ix, dark: Cell<bool>, inspector: Inspector, icons: Icons, title: TextEdit, notes: Vec<Note>, next_id: u32 }

impl HasIx for Notes {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasInspector for Notes {
    fn inspector(&self) -> &Inspector { &self.inspector }
    fn inspector_mut(&mut self) -> &mut Inspector { &mut self.inspector }
}

impl Notes {
    fn new() -> Self {
        // The icons of `Embedded` are in the program, so they can load before the first frame.
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        Self { ix: Ix::tracking_activation(), dark: Cell::default(), inspector: Inspector::default(), icons, title: TextEdit::new(""), notes: Vec::new(), next_id: 0 }
    }

    fn add(&mut self) {
        let title = std::mem::replace(&mut self.title, TextEdit::new("")).text.trim().to_owned();
        if title.is_empty() { return }
        self.notes.push(Note { id: self.next_id, title, done: false });
        self.next_id += 1;
    }
}

fn view(s: &Notes, cx: &mut Cx<Notes>) -> El {
    let env = cx.env();
    s.dark.set(env.system_dark);
    let t = if env.system_dark { Theme::dark() } else { Theme::light() };
    // The inspector stands next to the content while it is open, and else this adds nothing.
    inspector::wrap(s, cx, &t, |s, _| content(s, &t, env.scale))
}

fn content(s: &Notes, t: &Theme, scale: f32) -> El {
    let field = TextField::new("title").label("New note").placeholder("New note")
        .on_edit(|s: &mut Notes| &mut s.title).on_submit(|s: &mut Notes, _| s.add()).view(s, t, &s.title);
    let add = button(s, t, "add", "Add", ButtonKind::Default, !s.title.text.trim().is_empty(), |s: &mut Notes| s.add());
    let rows = s.notes.iter().map(|note| {
        let id = note.id; // the key and the callback use the id, because the place of a row changes
        row().key(format!("note{id}")).child(checkbox(s, t, &s.icons, scale, format!("note{id}_done"), note.title.clone(), note.done, true, move |s: &mut Notes| {
            if let Some(note) = s.notes.iter_mut().find(|note| note.id == id) { note.done = !note.done }
        }))
    });
    track_window_activation::<Notes>(col().w_full().h_full().padding(16.0).gap(12.0).items_start().fill(t.global_colors.panel_background)
        .child(row().gap(8.0).items_center().child(field.w(240.0)).child(add))
        .children(rows))
    // Popups go here, as the last children of the root.
}

fn with_notes(s: &mut Notes) { for title in ["Buy bread", "Call Ada"] { s.title = TextEdit::new(title); s.add() } }

fn app() -> App<Notes> {
    let spec = AppSpec {
        min_size: Some((360.0, 240.0)),
        scenes: &[("notes", with_notes)], // states for `--snap`
        ..AppSpec::new("Notes", (480.0, 360.0), Notes::new, view)
    };
    inspector::attach(spec, |s| s.dark.get()) // F12 opens the inspector. The function says if its own window is dark.
}

fn main() { app().run() }

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel_test::{TestWindow, role, text};

    #[test]
    fn a_note_can_be_added_and_done() {
        let mut ui = TestWindow::new(480.0, 360.0).open_app(app());
        assert!(ui.get("add").is("disabled"));
        ui.click("title");
        ui.type_text("Buy bread");
        ui.press("enter");
        ui.click(role("checkbox", "Buy bread"));
        assert!(ui.rt.state.notes[0].done);
    }

    #[test]
    fn f12_opens_the_inspector() {
        let mut ui = TestWindow::new(900.0, 520.0).open_app(app());
        ui.press("f12");
        assert!(ui.has(text("Inspector")));
    }

    #[test]
    fn a_long_note_fits_in_a_small_dark_window() {
        let mut s = Notes::new();
        s.title = TextEdit::new("Ask Ada for the address");
        s.add();
        TestWindow::new(360.0, 240.0).dark().open(s, view); // this also checks the layout
    }
}
```

## What the state needs

A component says in its bounds what it needs from the state. Each trait has one or two getters.

| Trait | Field | Needed by |
| --- | --- | --- |
| `HasIx` | `ix: Ix`, from `Ix::tracking_activation()` | Every control. The root needs `track_window_activation` |
| `HasScrolls` | `scrolls: Scrolls`, with only `fn scrolls(&self) -> &Scrolls` | Scroll containers, `TextArea`, tabs, Markdown, the history of notifications, the log viewer |
| `HasTextMenu` | `text_menu: TextMenuState<App>` | Text fields with a Cut, Copy and Paste menu |
| `HasInspector` | `inspector: Inspector` | `inspector::attach`, and `inspector::wrap` in the view |
| `HasCommandPalette` | the palette, the actions and the keymap | The command palette |

- **Start the app** with `inspector::attach(spec, is_dark)` or `ruwel::fonts::app(spec)`, never with `rune::App::new`.
  They set what Ruwel needs to draw as Jewel, its fonts too. With `fonts` and `families` of `AppSpec`, an app takes its own.
- **Work between frames:** `AppSpec::poll` is `fn(&mut S, clock: f64, &mut Tx) -> bool`. It returns whether to draw
  again. Tooltips, animated sections, tasks and notifications need it.
- **Work from another thread:** use the tasks of [app-parts.md](app-parts.md). For your own threads, `AppSpec::setup`
  gives a waker that makes `poll` run.
- **The theme as a setting:** keep the choice in the state, and read `cx.env().system_dark` in the view for "System". The
  `is_dark` of `inspector::attach` colours only the inspector's own window.

## Icons

**Most keys of `AllIconsKeys` draw nothing.** There are 1400 keys, and `Embedded` has the files of only these. Another key leaves
an empty box. In a debug build, the program prints a warning about it.

```rust
use ruwel::icons::AllIconsKeys::{Actions, Debugger, FileTypes, General, Ide, MeetNewUi, Nodes, Status, ToolbarDecorator, Toolwindows};
use rune::row;
```

```rust
let in_the_program = [
    // Edit
    Actions::Copy, Actions::MenuCut, Actions::MenuPaste, Actions::Undo, Actions::Redo, Actions::Edit, Actions::Selectall, General::Add,
    General::Remove, General::Delete, General::Reset, Actions::Replace, Actions::Find, General::Filter, General::SortBy,
    // Files
    Actions::MenuOpen, Actions::MenuSaveall, Actions::AddFile, Actions::NewFolder, Actions::Attach, Actions::Preview, General::Print,
    ToolbarDecorator::Import, General::Export, Actions::Download, Actions::Upload, Nodes::Folder, Nodes::Class, FileTypes::Any_type,
    FileTypes::Text, FileTypes::Json, FileTypes::Markdown, FileTypes::Image,
    // Move and open
    General::ChevronUp, General::ChevronDown, General::ChevronLeft, General::ChevronRight, Actions::Back, Actions::Forward,
    Actions::PreviousOccurence, Actions::NextOccurence, Actions::MoveUp, Actions::MoveDown, Actions::Expandall, Actions::Collapseall,
    Ide::External_link_arrow, Actions::OpenNewTab, General::Locate,
    // Run
    Actions::Execute, Actions::Suspend, Actions::Pause, Actions::Resume, Actions::Rerun, Actions::Restart, Actions::StartDebugger,
    Actions::Refresh, General::RefreshAuto,
    // The window
    General::Settings, General::Menu, Actions::More, Actions::MoreHorizontal, Actions::Cancel, Actions::Close, General::HideToolWindow,
    General::Show, General::Pin, Actions::ListFiles, Actions::ShowAsTree, Actions::ToggleSoftWrap, Debugger::RestoreLayout,
    MeetNewUi::DarkTheme, MeetNewUi::LightTheme, Toolwindows::Notifications, Toolwindows::ToolWindowPalette,
    // Say something
    General::Information, General::Warning, General::Error, Status::Success, Actions::Checked, Actions::Help, General::History,
    General::User, Ide::Readonly, Ide::Readwrite,
];
row().wrap().children(in_the_program.map(|key| icons.of(key).view(cx, t)))
```

`Ide::Readonly` is a closed lock, `Ide::Readwrite` an open one.

For any other icon, put your own SVG files in the program:

1. Make a constant: `Bundle::new(&[("app/rocket.svg", include_bytes!("../icons/rocket.svg"))])`, with `ruwel::icons::Bundle`. Add
   `app/rocket_dark.svg` for the dark theme.
2. Give it to the icons: `Icons::with_sources(waker, vec![Box::new(APP_ICONS), Box::new(Embedded)])`.
3. Use it with `ruwel::icons::IconKey::path("app/rocket.svg")`.

**Test it:** open each screen, then `assert!(ui.rt.state.icons.missing().is_empty())`. Use these sources and not `Icons::new` or
`with_app_sources`: those also read a file of Ruwel's repository, so an icon can show on your computer and not on the user's.

## Run it and look at it

```sh
cargo run
cargo test
cargo run -- --snap out.png --scene notes --scale 2 --theme dark --size 480x360
```

`--snap` writes a picture without a window. On Linux it also worked without a GPU. `--scene` names an entry of
`AppSpec::scenes`. Look at each screen in both themes. The picture also has the open dialogs and menus: a scene opens them
with `dialog::opened(s, key)` or `popup::opened(s, key)` and their state. It draws them in the picture and not as windows, so
check them in the real app too.
