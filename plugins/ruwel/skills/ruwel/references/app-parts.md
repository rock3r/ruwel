# The parts that every app needs

Two more crates come with Ruwel. **`ruwel-app-core`** draws nothing, and **`ruwel-app`** draws with Ruwel's components. Look here
before you write a thread with a channel, a list of shortcuts, a toast, a log file or a crash handler of your own.

| The app needs | Use | Place |
| --- | --- | --- |
| Commands with shortcuts, in menus and toolbars | `ruwel_app_core::{actions, keymap, keys, scope}`, `ruwel_app::{toolbar, menu}` | [Commands, tasks and notifications](#commands-tasks-and-notifications) |
| A list of all commands to search in | `ruwel_app::command_palette` | [the same example](#commands-tasks-and-notifications) |
| Work that takes longer than a frame, with progress and Cancel | `ruwel_app_core::tasks`, `ruwel_app::tasks` | [the same example](#commands-tasks-and-notifications) |
| News for the user, with a history | `ruwel_app_core::notifications`, `ruwel_app::notifications` | [the same example](#commands-tasks-and-notifications) |
| Menus made from actions, and a menu bar | `ruwel_app::menu::ActionMenu` | [Menus of actions](#menus-of-actions) |
| A page where the user changes the shortcuts | `ruwel_app::keymap_page::{KeymapPage, view}` | `docs/actions.md` in Ruwel's repository |
| A field that records a shortcut | `ruwel_app::shortcut_field::ShortcutField` | `docs/actions.md` in Ruwel's repository |
| Log files, and a viewer for them | `ruwel_app_core::logs`, `ruwel_app::log_viewer` | [Logs, crashes and bug reports](#logs-crashes-and-bug-reports) |
| A report after a crash or a freeze, and a bug report dialog | `ruwel_app_core::{crash, freeze, report}`, `ruwel_app::bug_report` | [Logs, crashes and bug reports](#logs-crashes-and-bug-reports) |
| Boxes, arrows, a crop and hidden areas in a picture | `ruwel_app_core::markup`, with the feature `markup` | `docs/bug-report.md` in Ruwel's repository |
| An app that goes on after a panic in a handler or a view | `ruwel_app::bug_report::{caught, error_page, notify_error}` | [Logs, crashes and bug reports](#logs-crashes-and-bug-reports) |
| A Send button in the bug report dialog, for an app with a server | `BugReport::set_outbox`, `ruwel_app::bug_report::unsent_banner` | `docs/bug-report.md` in Ruwel's repository |
| An About dialog | `ruwel_app::about` | [About](#about) |
| How much memory and CPU the app uses, in the status bar | `ruwel_app_core::usage`, `ruwel_app::usage::{UsageIndicator, usage_indicator, usage_tooltip}` | `docs/usage.md` in Ruwel's repository |
| Which frames are slow, and which part of the view: a panel in the app | `ruwel_app::profiler`, `ruwel_app_core::profiler::frames`, `ruwel::view_times::timed` | `docs/profiler.md` in Ruwel's repository |
| Why the app is slow: a recording of its work and of each frame, for Perfetto | `ruwel_app_core::trace::{section, async_section, counter, start, stop, frames}` | `docs/tracing.md` in Ruwel's repository |
| A file goes to the app's own server, with progress, cancel and an honest result | `ruwel_app_core::upload::{Uploader, UploadId, Receipt, UploadError}` | `docs/uploads.md` in Ruwel's repository |
| Files wait on the disk until the app's server has them, also after a restart | `ruwel_app_core::outbox::{Outbox, Config, State}` | `docs/uploads.md` in Ruwel's repository |
| Packages for macOS, Windows and Linux, signed | Rune's tool `rune bundle`, and `rune::set_app_id` with the ID of the package | `docs/packaging.md` in Ruwel's repository |
| The app says that a new version exists, from a feed that the developer signed | `ruwel_app::updates::{Updates, check, updates_banner, updates_dialog}`, with `ruwel_update::Checker` from the package `ruwel-update` | `docs/updates.md` in Ruwel's repository |
| The app installs the new version itself, and comes back if that one doesn't start | `ruwel_app::updates::self_update::{start, Program, SelfUpdate}`, with the feature `self-update` of `ruwel-app`. `start` is the first line of `main` | `docs/updates.md` in Ruwel's repository |
| A settings dialog with pages and a search | `ruwel_app_core::settings`, `ruwel_app::settings` | [Settings](#settings) |
| After failed starts, a start without the user's settings | `ruwel_app_core::safe_mode::{Start, Config}`, `ruwel_app::safe_mode::{SafeMode, safe_mode_banner}` | `docs/safe-mode.md` in Ruwel's repository |
| Advanced settings and feature flags | `ruwel_app_core::flags`, `ruwel_app::registry` | [Flags](#flags) |

Most parts need a line in three places: in the state, in `AppSpec::poll`, and as a popup at the window's root. **When a part does
nothing, look first for the missing line in the poll.** On the web only the actions, the notifications, the menus, the
toolbar, the command palette, the page with the shortcuts and the shortcut field work.

**These keys belong to the parts:** `about`, `bug_report`, `command_palette`, `keymap_page`, `log_viewer`, `notifications`, `notification_history`,
`registry`, `safe_mode`, `settings`, `tasks` and `usage`, also with a dot and more after them. An element of yours with such a key breaks the part.

## Commands, tasks and notifications

An app whose one command runs on another thread and then tells the user. It shows where each line goes.

```rust
use ruwel::icons::{AllIconsKeys, Embedded};
use ruwel::theme::AppTexts;
use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, info_text, track_window_activation};
use ruwel_app::command_palette::{self, CommandPalette, HasCommandPalette};
use ruwel_app::notifications::{self, Balloons, balloon_menu, balloons};
use ruwel_app::tasks::{self, TaskList, task_indicator, task_popup};
use ruwel_app::toolbar::ActionToolbar;
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{Keys, UseKeys};
use ruwel_app_core::notifications::{Group, Kind, Muted, Notification, Notifications, Show};
use ruwel_app_core::palette::RecentActions;
use ruwel_app_core::scope::{BindAction, Binding};
use ruwel_app_core::tasks::{Outcome, connect};
use rune::{App, AppSpec, Cx, El, KeyPlatform, Tx, col, el, row};
use std::sync::Arc;

struct Notes {
    ix: Ix, scrolls: Scrolls, icons: Icons, notes: Vec<String>,
    actions: Actions, keymap: Keymap, keys: Keys, toolbar: ActionToolbar, palette: CommandPalette,
    background: TaskList<Notes>, balloons: Balloons<Notes>,
}

impl HasIx for Notes {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for Notes { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasCommandPalette for Notes {
    fn command_palette(&self) -> &CommandPalette { &self.palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.palette }
    fn actions(&self) -> &Actions { &self.actions }
    fn keymap(&self) -> &Keymap { &self.keymap }
}

impl Notes {
    fn new() -> Self {
        let mut actions = Actions::new();
        for action in [
            Action::new("export", "Export Notes").in_group("File").with_shortcuts(&["mod+e"]), // mod is ⌘ on macOS, and Ctrl elsewhere
            Action::new("find", "Find Action…").with_shortcuts(&["mod+shift+a"]),
        ] { actions.register(action).expect("each id is there once, and the shortcuts are valid") }
        let os = match KeyPlatform::current() { KeyPlatform::Mac => Os::MacOs, KeyPlatform::Windows => Os::Windows, _ => Os::Linux };
        let keymap = Keymap::new(&actions, &UserKeymap::new(), os);
        let groups = [Group::new("export", "Export", Show::Balloon)];
        Self {
            ix: Ix::tracking_activation(), scrolls: Scrolls::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(),
            notes: vec!["Buy bread".into(), "Call Ada".into()],
            keys: Keys::new(&keymap), actions, keymap, toolbar: ActionToolbar::new("toolbar"), palette: CommandPalette::new("find", RecentActions::default()),
            background: TaskList::default(),
            // The closure saves what the user muted: `s.balloons.notifications.muted().to_string()`.
            balloons: Balloons::new(Notifications::new(groups, Muted::default()), |_, _| {}),
        }
    }

    fn export(&mut self, _: &mut Tx) {
        let notes = self.notes.clone(); // the work gets its own data, because it runs on another thread
        self.background.tasks.start("Export notes", move |task| {
            for i in 0..notes.len() {
                task.check()?; // ends the work here when the user cancels it
                task.report(i as f32 / notes.len() as f32, format!("{i} of {}", notes.len()));
            }
            Ok(notes.len())
        }, |s: &mut Notes, outcome, tx| { // on the UI thread again
            let note = match outcome {
                Outcome::Finished(count) => Notification::new("export", Kind::Info, format!("{count} notes are exported.")),
                Outcome::Failed(error) => Notification::new("export", Kind::Error, error.to_string()).title("Export failed").closing_action("Try Again", |s: &mut Notes, tx| s.export(tx)),
                Outcome::Panicked(message) => Notification::new("export", Kind::Error, message),
                Outcome::Cancelled => return,
            };
            s.balloons.notifications.notify(note, tx);
        });
    }
}

fn view(s: &Notes, cx: &mut Cx<Notes>) -> El {
    let env = cx.env();
    let (t, scale, icons) = (if env.system_dark { Theme::dark() } else { Theme::light() }, env.scale, &s.icons);
    let b = s.toolbar.buttons(s, cx, &t, icons, &s.actions, &s.keymap, |s| &s.toolbar, |s| &mut s.toolbar);
    let bar = b.bar(vec![b.button("export", AllIconsKeys::Ide::External_link_arrow), b.button("find", AllIconsKeys::Actions::Find)]);
    let status = row().w_full().h(28.0).px(8.0).items_center().child(info_text(&t, scale, &format!("{} notes", s.notes.len()))).child(el().grow(1.0))
        .children(task_indicator(s, cx, &t, icons, |s| &s.background, |s| &mut s.background));
    let can_export = if s.notes.is_empty() || !s.background.tasks.running().is_empty() { Binding::Disabled } else { Binding::Enabled };
    // The root fills the window. What an action does is bound here, or on the part of the window that it is about.
    let root = col().w_full().h_full().fill(t.global_colors.panel_background)
        .bind_action("export", can_export, Notes::export)
        .bind_action("find", Binding::Enabled, command_palette::open::<Notes>)
        .use_keys::<Notes>(&s.keys)
        .child(bar).child(col().w_full().grow(1.0)).child(status)
        .children(b.popups())
        .children(task_popup(s, cx, &t, icons, |s| &s.background, |s| &mut s.background))
        .children(balloons(s, cx, &t, icons, |s| &s.balloons, |s| &mut s.balloons))
        .children(balloon_menu(s, cx, &t, icons, |s| &s.balloons, |s| &mut s.balloons))
        .children(command_palette::view(s, cx, &t, icons));
    track_window_activation::<Notes>(root)
}

fn poll(s: &mut Notes, clock: f64, tx: &mut Tx) -> bool {
    let (tips, wake) = s.toolbar.poll(&Theme::light().tooltip, clock, s.ix.presses);
    if let Some(at) = wake { tx.wake_at(at) }
    // `|` and not `||`: each of them must run.
    tips | tasks::poll(s, tx, |s| &mut s.background) | notifications::poll(s, tx, &AppTexts::ENGLISH, |s| &mut s.balloons)
}

fn app() -> App<Notes> {
    let spec = AppSpec { poll: Some(poll), ..AppSpec::new("Notes", (640.0, 480.0), Notes::new, view) };
    let app = ruwel::fonts::app(spec).keymap(Notes::new().keys.rune());
    connect(&app, |s| &mut s.background.tasks);
    app
}

fn main() { app().run() }

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel_test::{TestWindow, text};
    use std::time::{Duration, Instant};

    #[test]
    fn the_shortcut_exports_the_notes_and_says_so() {
        let mut ui = TestWindow::new(640.0, 480.0).open_app(app());
        ui.press("mod+e");
        // The work runs on a real thread, which does not follow the clock of the test.
        let start = Instant::now();
        while !ui.has(text("2 notes are exported.")) {
            assert!(start.elapsed() < Duration::from_secs(10), "{}", ui.tree());
            std::thread::sleep(Duration::from_millis(5));
            ui.settle();
        }
        assert!(ui.rt.state.icons.missing().is_empty()); // an icon that is not in the program is an empty box
    }
}
```

- **When the user changes a shortcut,** make a new `Keymap` and new `Keys`, and call
  `ruwel::popup::set_keymap(s, keys.rune(), tx)`. `tx.set_keymap` in a popup or a dialog changes only the keymap of that popup.
- **A button in a popup that runs an action** calls `ruwel::popup::dispatch_action(s, id, tx)`. Items of menus do it by themselves.
- **A handler in a popup or a dialog that asks for something about the window,** such as `tx.capture_frame`, `tx.set_title` or
  `tx.toggle_maximized`, does it inside `ruwel::popup::in_window(s, job, tx)`. Rune drops the request otherwise.
- **The names of the keys** in a shortcut are the letters and digits, `f1`, `enter`, `escape`, `delete`, `backspace`, `space`, `comma`,
  `plus`, `pageup`, `home`, `left` and so on. `mod+c`, `mod+v`, `mod+x`, `mod+a` and `mod+z` belong to the text fields.
- **An action that works on the part with the focus,** such as the file of a pane: bind it once on the root, let each pane call
  `provide_data(&FILE, id)` of `ruwel_app_core::scope`, and read it with `cx.data(&FILE, s)` and `tx.data(&FILE, s)`. See `docs/actions.md`.
- **A shortcut that does nothing** has no `bind_action` between the element with the focus and the root, or there is no `use_keys`.
- **In a dialog,** give it the keys with `DialogSpec::around(move |el| el.use_keys::<App>(&keys))`.
- **An action of a notification** with `closing_action` also closes the balloon. With `action`, the balloon stays.
- **In a narrow status bar,** the text of the task indicator gets shorter. Let the other texts of the bar shrink too:
  `.truncate().grow(1.0).min_w(0.0)`.
- **In a test,** `ruwel_app::tasks` has the keys `SHOW`, `CANCEL` and `cancel_key(id)`, and `ruwel_app::notifications` has
  `action_key(id, 0)` and `close_key(id)`. An action of a balloon is a `button`.
- **The history of the notifications** is `notifications::history`, with `history_button` for the toolbar.

The next examples use the names of [components.md](components.md#components-by-task), and these:

```rust
use log::LevelFilter;
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry};
use ruwel::theme::AppTexts;
use ruwel::{ButtonKind, button};
use ruwel_app::about::{self, About, ICON, about_dialog, system_info};
use ruwel_app::bug_report::{self, BugReport, bug_report_dialog, caught, crash_banner, error_page, notify_error};
use ruwel_app::log_viewer::{LogViewer, log_viewer, log_viewer_popup};
use ruwel_app::menu::ActionMenu;
use ruwel_app::notifications::Balloons;
use ruwel_app::registry::{Registry, registry, registry_popup};
use ruwel_app::settings::{self, Settings, settings_dialog, settings_popups};
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::crash::{self, Crashes, crash_dir};
use ruwel_app_core::flags::{Flag, Flags, Info, Sources};
use ruwel_app_core::freeze::Freezes;
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::logs::{Config, Files, Logs, log_dir};
use ruwel_app_core::notifications::{Group, Muted, Notifications, Show};
use ruwel_app_core::report::Source;
use ruwel_app_core::settings::{Page, PageOption, Pages};
use rune::{Tx, Waker, col};
```

## Menus of actions

`items` gives menu items with the title, the shortcut and the state of an action. `item` is for a menu, and `bar_item` for the
`BarEntry::Item` of `ruwel::menu_bar`. Keep one `ActionMenu` for each menu.

```rust
// State: actions: Actions = { let mut a = Actions::new(); a.register(Action::new("rename", "Rename").with_shortcuts(&["f6"])).unwrap(); a }
// State: keymap: Keymap = Keymap::new(&Actions::new(), &UserKeymap::new(), Os::Linux)
// State: edit: MenuButtonState = MenuButtonState::default()
// State: edit_items: ActionMenu = ActionMenu::new("edit_item")
let items = s.edit_items.items(cx, s.edit.open, &s.actions, &s.keymap);
let menu = MenuButton::new("edit", "Edit", |s: &App| &s.edit, |s: &mut App| &mut s.edit).icons(icons)
    .entries(vec![MenuEntry::Item(items.item("rename"))]).view(s, cx, t);
let root = menu.menu;
(menu.button, root)
```

## Logs, crashes and bug reports

First in `main`, before the app. Then log with `log::info!` of the `log` crate.

```rust
fn install() -> (Logs, Crashes) {
    let id = "com.example.notes";
    let mut config = Config::default().level_for("wgpu_core", LevelFilter::Warn);
    if let Some(dir) = log_dir(id) { config = config.files(Files::new(dir)) }
    let logs = Logs::install(config).expect("the first logger of the program");
    let dir = crash_dir(id).unwrap_or_else(|| std::env::temp_dir().join(id));
    let crashes = Crashes::install(crash::Config::new(dir, "Notes 0.1.0").logs(&logs));
    (logs, crashes)
}
```

The state gets them, for example from a `OnceLock`. The dialog collects a report, shows it, and saves it as a zip. It sends nothing. The user can add a screenshot of the
app's window, and draw on it. It needs no code. A password that the user shows is in that picture, until the user hides it.

```rust
// State: logs: Logs = Logs::new(Config::default())
// State: viewer: LogViewer = LogViewer::new(Logs::new(Config::default()))
// State: balloons: Balloons<App> = Balloons::new(Notifications::new([Group::new("errors", "Internal errors", Show::Sticky)], Muted::default()), |_, _| {})
// State: report: BugReport = BugReport::new("Notes", || vec![Source::system(&system_info("Notes", "0.1.0"))])
let open = button(s, t, "report", "Report a Bug…", ButtonKind::Outlined, true, |s: &mut App| bug_report::open(s, |s| &mut s.report));
let after_crash = crash_banner(s, t, icons, scale, |s| &s.report, |s: &mut App| &mut s.report);
let viewer = col().w(600.0).h(300.0).child(log_viewer(s, cx, t, icons, scale, |s: &App| &s.viewer, |s: &mut App| &mut s.viewer));
let root = [
    log_viewer_popup(s, cx, t, |s: &App| &s.viewer, |s: &mut App| &mut s.viewer),
    bug_report_dialog(s, cx, t, icons, |s: &App| &s.report, |s: &mut App| &mut s.report),
].into_iter().flatten().collect::<Vec<_>>();
(after_crash, open, viewer, root)
```

Without more, a panic in a handler or a view ends the app. This goes on after it, with a notification that offers to report it. The state stays as the
handler left it. A second panic within 5 seconds shows the error page. Put the window's own title bar above it, if there is one.

```rust
fn recover(app: rune::App<App>) -> rune::App<App> {
    app.recover_panics_with(|s, panic, cx| error_page(s, panic, cx, &Theme::light(), |s: &App| &s.report, |s: &mut App| &mut s.report))
        .on_panic(|s, panic, tx| if caught(s, panic, tx, &AppTexts::ENGLISH, |s: &mut App| &mut s.report) {
            notify_error(&mut s.balloons.notifications, "errors", tx, &AppTexts::ENGLISH, |s: &mut App| &mut s.report);
        })
}
```

A window that hangs leaves a report too, with the `freeze` feature. Keep the `Freezes` until the app ends:

```rust
fn watch(app: rune::App<App>, crashes: &Crashes) -> (rune::App<App>, Freezes) {
    let freezes = Freezes::new(crashes);
    (freezes.watch(app), freezes)
}
```

Around a wait that the app wants on its UI thread, hold `freezes.expected_wait()`.

Add `.crashes(&crashes)` to the `BugReport`, and `Source::logs(&logs)` to its sources. Both parts need a waker and a poll:

```rust
fn setup(s: &mut App, waker: Waker) {
    let other = waker.clone();
    s.viewer.set_waker(move || waker());
    s.report.set_waker(move || other());
}
fn poll(s: &mut App, _: f64, tx: &mut Tx) -> bool { s.viewer.poll(tx) | s.report.poll(tx, &AppTexts::ENGLISH) | s.settings.poll(tx, &AppTexts::ENGLISH) }
```

## About

`watch_gpu` of `ruwel_app_core::system`, around the `App`, adds the name of the GPU.

```rust
// State: about: Option<About> = None
let open = button(s, t, "show_about", "About Notes", ButtonKind::Outlined, true, |s: &mut App| {
    about::open(s, About::new(system_info("Notes", "0.1.0")).link("Website", "https://example.com"), |s| &mut s.about);
});
let icon = icons.icon("expui/general/settings.svg", t.is_dark, ICON, scale); // the icon of the app
let root = about_dialog(s, cx, t, icons, Some(icon), |s: &App| &s.about, |s: &mut App| &mut s.about);
(open, root)
```

## Flags

A flag is a typed setting that the command line, the environment, a file or the user can change. An id never changes.

```rust
const WRAP: Flag<bool> = Flag::bool("editor.wrap-lines", true).group("Editor").title("Wrap long lines");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).group("Editor").title("Tab size");
const FLAGS: &[Info] = &[WRAP.info(), TAB.info()];
fn load() -> Flags {
    let (flags, _arguments) = Flags::load(FLAGS, Sources { arguments: std::env::args_os().skip(1).collect(), prefix: "NOTES_".into(), ..Sources::default() });
    flags
}
```

```rust
// State: settings: Registry = Registry::new(load())
let wraps = WRAP.get(&s.settings.flags);
let page = col().w(600.0).h(300.0).child(registry(s, cx, t, icons, |s: &App| &s.settings, |s: &mut App| &mut s.settings));
let root = registry_popup(s, cx, t, |s: &App| &s.settings, |s: &mut App| &mut s.settings);
(wraps.then_some(page), root)
```

## Settings

Each setting is a flag. The dialog changes a copy, and the app gets the new values after Apply or OK. The search finds the words of the
titles, the descriptions and the keywords. Don't put a flag in the settings and in a registry: each has a copy of its values.

```rust
// State: preferences: Settings<App> = Settings::new(load(), Pages::new([Page::new("editor", "Editor").option(WRAP.info()), Page::new("editor.tabs", "Tabs").parent("editor").option(PageOption::from(TAB.info()).keywords("indent"))]))
let open = button(s, t, "open_settings", "Settings…", ButtonKind::Outlined, true, |s: &mut App| settings::open(s, |s| &mut s.preferences));
let root = [
    settings_dialog(s, cx, t, icons, |s: &App| &s.preferences, |s: &mut App| &mut s.preferences, |ui, page| ui.options(page)),
    settings_popups(s, cx, t, |s: &App| &s.preferences, |s: &mut App| &mut s.preferences, Vec::new),
].into_iter().flatten().collect::<Vec<_>>();
(WRAP.get(&s.preferences.flags).then_some(open), root)
```

- **A page that you draw** has other components in place of `ui.options(page)`, made from `ui.state()`, `ui.cx()` and `ui.theme()`. `ui.option(id)` draws the control for one flag, and
  `ui.mark(id, element)` lets the search find an option of yours.
- **A page that changes something else than flags** needs `Settings::own_page`, with what Apply and Reset do. See `docs/settings.md` in
  Ruwel's repository.
- **In a test,** `ruwel_app::settings` has the keys `SEARCH`, `OK`, `APPLY` and `CANCEL`, `row_key(page)` and `option_key(option)`.
