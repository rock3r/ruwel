# Notifications

An app can tell its user that something happened, without a dialog. A balloon shows in the bottom right corner of the window, and
goes after a while. The notification stays in a history, so the user can read it later.

The code is the same on macOS, Windows and Linux, and in a browser. "How it works" says where it was tried. `ruwel_app_core::notifications` has the notifications, the history and what
the user muted. It needs the `notifications` feature of `ruwel-app-core`, and only Rune. `ruwel_app::notifications` draws the
balloons, and needs Ruwel. Ruwel has no panel for the history yet.

![Two balloons: a build that failed, with a link to its log, and below it a question about two versions of a note](img/notifications.png)

## Use it

```rust
use ruwel_app::notifications::{self, Balloons, balloon_menu, balloons};
use ruwel_app_core::notifications::{Group, Kind, Muted, Notification, Notifications, Show};

// In the state of the app:
balloons: Balloons<Notes>,
// As the state is made. `text` is what the last run of the app saved:
let groups = [Group::new("sync", "Sync", Show::Balloon), Group::new("index", "Indexing", Show::HistoryOnly)];
let (muted, errors) = Muted::read(&text);
let balloons = Balloons::new(Notifications::new(groups, muted), |s: &mut Notes, _| save(s.balloons.notifications.muted().to_string()));
// In the poll of the app. It says whether to draw again:
notifications::poll(s, tx, |s| &mut s.balloons)
// At the root of the window, after everything else:
.children(balloons(s, cx, &t, &icons, |s| &s.balloons, |s| &mut s.balloons))
.children(balloon_menu(s, cx, &t, &icons, |s| &s.balloons, |s| &mut s.balloons))
```

The root must fill the window. It needs `track_window_activation`, so that the time stops while the window
is not active.

Then notify the user from any handler:

```rust
s.balloons.notifications.notify(
    Notification::new("sync", Kind::Warning, "todo.md changed on two computers.")
        .title("Two versions of a note")
        .action("Compare", |s: &mut Notes, tx| s.compare(tx))
        .closing_action("Keep Mine", |s: &mut Notes, _| s.keep_mine()),
    tx,
);
```

The title and the actions are optional. `action` leaves the balloon open, so the user can run it again. `closing_action` closes the
balloon. After it, no action of this notification can run again.

## Groups

Each notification belongs to a group. The group says how its notifications show.

| `Show` | What the user sees |
| --- | --- |
| `Balloon` | A balloon that goes after 10 seconds |
| `Sticky` | A balloon that stays until the user closes it |
| `HistoryOnly` | No balloon. The notification is only in the history |

**Two balloons show at the same time.** The newest one is at the top. When a third one comes, the oldest one goes, also when it is
sticky. It stays in the history as not read. So do not use a balloon for a question that needs an answer. Use a dialog.

## The time

**The time stops while the user is at a balloon:** while the pointer is on it, while it has the keyboard focus, and while its menu is
open. It also stops while the window is not active. Then it goes on with the seconds that were left. It stops for all balloons, so
that nothing moves under the pointer.

The time comes from Rune's clock. A test can move the clock, and needs no waiting.

## The keyboard and the screen reader

**A balloon never takes the focus by itself.** A click on a balloon does not move the focus either, so the user can go on typing. Tab
reaches the balloons after everything before them in the window. Give the user a shortcut that calls `notifications::focus`. It moves
the focus to the newest balloon.

| Key, with the focus in a balloon | What it does |
| --- | --- |
| Tab, Shift+Tab | Goes to the next or previous link or button |
| Enter, Space | Presses it |
| Page Up, Page Down | Scrolls a long text |
| Escape | Closes the balloon |

When the balloon with the focus closes, the focus goes back to where it was before.

A screen reader says each notification that has a balloon: its kind, its title and its text. An error interrupts what it says now. The
others wait. Each button has the title in its name, such as "Close Build failed".

## Don't show again

The button with the three dots opens a menu with "Don't show again". After that, `notify` does nothing for such notifications. They
are not in the history either, as in IntelliJ IDEA.

By default, this is about the whole group. `mute_as` gives a notification an id of its own. Then it is only about the notifications
with that id:

```rust
Notification::new("build", Kind::Info, "Build finished.").mute_as("build.finished", "Finished builds")
```

The app keeps the choice. `Muted` has a text form with one line for each id. Its name is there for the user:

```text
mute build.finished Finished builds
```

`Muted::read` also returns the lines that it can't read. They mute nothing, and they stay in the text, because a newer version of the
app may know them. To show a notification again, call `notifications.muted_mut().remove(id)`, and save. `muted().iter()` has the ids and
names for a settings page.

## The history

`history()` has the last 100 notifications, the oldest first. `unread()` counts those that the user has not read. A notification is read
after the user closed its balloon, muted it, or ran an action. It is not read when its time was over. `mark_all_read()` and `clear()`
do what they say. `clear()` also closes the balloons.

The history is only in memory. It is empty after a restart.

## What is different from IntelliJ IDEA

Jewel has no notification balloon. The size, the space, the colours and the time come from the source of the IntelliJ Platform, not from
a comparison of pixels. Like there, a balloon is dark in the light theme too. These parts are different:

| Here | In the IntelliJ Platform | Why |
| --- | --- | --- |
| The pointer and the focus stop the time | They do not | The user needs time to read, and to reach a button |
| The balloon that the user is at keeps its place when a new one comes | The oldest one always goes | It would go under the pointer |
| A sticky balloon stays | It goes after 5 minutes | The documentation there says that the user must close it |
| Each notification has a balloon of its own | Those of one group share one, with a link to the rest | The link needs the panel of the history |
| Closed notifications stay in the history, as read | A closed sticky one goes, and so does one whose action closed it | The user can still look at what they closed |
| The buttons to close and for the menu always show | They show under the pointer | The keyboard needs them too |
| Actions that don't fit go to the next line | They go to a menu | It needs no second menu |
| A long text shows 10 lines, and then scrolls | It shows a part, and a link for the rest | It needs one step less |
| The space around the text depends on whether there are a title, a text and actions | It also depends on the number of lines | The number of lines is not known before the layout |
| No shadow | A weak shadow | The border and the dark colour are enough |
| The menu only has "Don't show again" | It also has the settings, and the same for one project | A Ruwel app has no such settings page and no projects |
| Escape closes the balloon that has the focus | There is no such key in the source | The keyboard needs a short way to close it |

## How it works

**The balloons are drawn in the window.** Other popups of Ruwel are windows of their own. But a balloon belongs to the corner of its
window, and moves with it. The IntelliJ Platform also draws it in the window. The menu of a balloon is a popup window.

Only the balloons take the pointer. A click or the wheel beside them, or between two of them, reaches what is under it.

`notify` puts the notification in the history. `poll` starts the time, closes the balloons whose time is over, and asks Rune for a
wake-up at the next end. So a window with a balloon draws no frames while nothing changes.

The tests are in `rune-intui/app-core/tests/notifications.rs` and `rune-intui/app/tests/notifications.rs`. The showcase has a
Notifications page.

These were also tried in a real window on GNOME with Wayland: the time, the pointer, the focus and the menu that stop it, the keys,
an action, and clicks beside and on a balloon, in the light and the dark theme. No screen reader was tried. macOS, Windows and the
browser were not tried.
