# Notifications

An app can tell its user that something happened, without a dialog. A balloon shows in the bottom right corner of the window, and
goes after a while. The notification stays in a history, so the user can read it later. A panel shows the history.

The code is the same on macOS, Windows and Linux, and in a browser. "How it works" says where it was tried. `ruwel_app_core::notifications` has the notifications, the history and what
the user muted. It needs the `notifications` feature of `ruwel-app-core`, and only Rune. `ruwel_app::notifications` draws the
balloons and the panel, and needs Ruwel.

![Two balloons: a build that failed, with a link to its log, and below it a question about two versions of a note](img/notifications.png)

## Use it

```rust
use ruwel::theme::AppTexts;
use ruwel_app::notifications::{self, Balloons, balloon_menu, balloons};
use ruwel_app_core::notifications::{Group, Kind, Muted, Notification, Notifications, Show};

// In the state of the app:
balloons: Balloons<Notes>,
// As the state is made. `text` is what the last run of the app saved:
let groups = [Group::new("sync", "Sync", Show::Balloon), Group::new("index", "Indexing", Show::HistoryOnly)];
let (muted, errors) = Muted::read(&text);
let balloons = Balloons::new(Notifications::new(groups, muted), |s: &mut Notes, _| save(s.balloons.notifications.muted().to_string()));
// In the poll of the app. It says whether to draw again. The texts are for a screen reader:
notifications::poll(s, tx, &AppTexts::ENGLISH, |s| &mut s.balloons)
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

## Other languages

The texts that Ruwel adds are in English, unless the app [translates them](THEME.md#the-parts-of-ruwel-app). Give `poll` the same texts as
the theme. The title, the text and the actions of a notification come from the app, which translates them itself.

![The panel in Italian: Notifiche, Cancella tutto, and a menu with Rimuovi and Non mostrare più](img/notifications-texts.png)

![The same in the dark theme](img/notifications-texts-dark.png)

## Don't show again

The button with the three dots opens a menu with "Don't show again". After that, `notify` does nothing for such notifications. They
are not in the history either, as in IntelliJ IDEA. The other balloons that it is about close too.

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

`history()` has the last 100 notifications, the oldest first. `unread()` counts those that the user has not read. `mark_all_read()` and
`clear()` do what they say. `clear()` also closes the balloons. `remove(id)` takes one notification out, and closes its balloon.

`Entry::time()` is the time when a notification came, in milliseconds since 1970. It comes from the clock of the computer, also in a
browser. A test can set this clock with `Runtime::set_wall_time`.

A notification is read after one of these:

- The user closed its balloon, muted it, or ran one of its actions.
- The panel of the history showed it, and then went away.

It is not read when the time of its balloon was over.

The history is only in memory. It is empty after a restart.

## The panel of the history

`history` is an element that shows the history, the newest notification at the top. It fills the space that the app gives it.
`history_button` is a button with a bell for a toolbar or a status bar. The app keeps whether the panel shows.

![The panel with four notifications. The two new ones have a background. Above it is the button with the bell, which has a red dot](img/notifications-history.png)

```rust
use ruwel_app::notifications::{history, history_button};

// In a toolbar:
.child(history_button(s, cx, &t, &icons, &s.balloons.notifications, s.history_open, |s: &mut Notes, _| s.history_open = !s.history_open))
// Where the panel goes. It needs `balloon_menu` at the root of the window:
.children(s.history_open.then(|| history(s, cx, &t, &icons, |s| &s.balloons, |s| &mut s.balloons)))
```

**All notifications become read when the panel goes away.** While it shows, those that are not read have a background. So the user can
see what is new, also when a notification comes while the panel is open. If your app always shows the panel, nothing makes them read
in this way. Then call `mark_all_read()` at a moment that fits your app.

When the panel opens, all balloons close, because the panel has their notifications. A notification that comes later still gets a
balloon.

The bell has a dot while there are notifications that are not read. The dot is red when one of them is an error, and blue otherwise. On the blue
button of an open panel, it is white instead of blue. The name of the button says how many there are.

The panel shows the time of a notification from today, such as 14:05. Before that, it also shows "Yesterday" or the date, in the
language of the texts. The settings of the computer say whether the time has 12 or 24 hours.

The button with the three dots shows on the notification that has the pointer or the focus. Its menu has "Remove" and "Don't show
again".

| Key, with the focus in the panel | What it does |
| --- | --- |
| Up, Down | Goes to the notification above or below |
| Home, End | Goes to the newest or the oldest one |
| Page Up, Page Down | Goes one page up or down. Scrolls first when the notification does not fit in the panel |
| Tab, Shift+Tab | Goes to the links and the button of this notification, and then out of the list |
| Delete, Backspace | Takes the notification out of the history. The focus goes to the one below it |

**A new notification moves neither the focus nor the notification that the user is at.** That is the one with the open menu, with the
focus, or under the pointer. The new one comes above it. When the history is full and the notification with the focus goes, the
focus goes to the oldest one that is left.

For a screen reader, the panel is a list. The name of each item says whether it is not read, its kind, its title, its text and its time.

## What is different from IntelliJ IDEA

Jewel has no notification balloon and no panel for them. The size, the space, the colours and the time come from the source of the IntelliJ Platform, not from
a comparison of pixels. Like there, a balloon is dark in the light theme too. These parts are different:

| Here | In the IntelliJ Platform | Why |
| --- | --- | --- |
| The pointer and the focus stop the time | They do not | The user needs time to read, and to reach a button |
| The balloon that the user is at keeps its place when a new one comes | The oldest one always goes | It would go under the pointer |
| A sticky balloon stays | It goes after 5 minutes | The documentation there says that the user must close it |
| Each notification has a balloon of its own | Those of one group share one, with a link to the rest | It is simpler. The panel shows all of them |
| Closed notifications stay in the history, as read | A closed sticky one goes, and so does one whose action closed it | The user can still look at what they closed |
| The buttons to close and for the menu always show | They show under the pointer | The keyboard needs them too |
| Actions that don't fit go to the next line | They go to a menu | It needs no second menu |
| A long text shows 10 lines, and then scrolls | It shows a part, and a link for the rest | It needs one step less |
| The space around the text depends on whether there are a title, a text and actions | It also depends on the number of lines | The number of lines is not known before the layout |
| No shadow | A weak shadow | The border and the dark colour are enough |
| The menu of a balloon only has "Don't show again" | It also has the settings, and the same for one project | A Ruwel app has no such settings page and no projects |
| Escape closes the balloon that has the focus | There is no such key in the source | The keyboard needs a short way to close it |
| The panel is an element without a frame | It is a tool window | The app says where it goes |
| The panel has one list | It has a second list above it, for suggestions | Ruwel has no suggestions |
| The panel has no field to search | It has one | 100 notifications are few |
| The keys go from one notification to the next | There are no such keys in the source | The keyboard needs a way through a long list |
| The user can remove one notification | Only "Clear all" is there | It is a short way to keep only what matters |
| A muted notification stays in the panel | It goes | The user can still look at it |
| The links go after a closing action | They stay, but are disabled | It is the same as in the balloon |
| The time of a notification from yesterday or before is always there | It is in a tooltip | The keyboard has no tooltip |

## How it works

**The balloons are drawn in the window.** Other popups of Ruwel are windows of their own. But a balloon belongs to the corner of its
window, and moves with it. The IntelliJ Platform also draws it in the window. The menu of a balloon is a popup window.

Only the balloons take the pointer. A click or the wheel beside them, or between two of them, reaches what is under it.

`notify` puts the notification in the history. `poll` tells a screen reader about it, starts the time, closes the balloons whose time is over, and asks Rune for a
wake-up at the next end. So a window with a balloon draws no frames while nothing changes.

The panel draws all of its rows, and not only those in the view. This was measured on Linux with 100 notifications of two lines and two
links each, without a window, in a release build. A frame took 3.5 ms. With a key press it took 7.5 ms, and with a new
notification 6.5 ms. A screen with 60 frames a second leaves 16.7 ms.

The tests are in `rune-intui/app-core/tests/notifications.rs` and `rune-intui/app/tests/notifications.rs`, with those of the panel in
the folder `notifications` beside it. The showcase has a
Notifications page.

These were also tried in a real window on GNOME with Wayland: the time, the pointer, the focus and the menu that stop it, the keys,
an action, and clicks beside and on a balloon, in the light and the dark theme. For the panel, these were the keys, the menu, the bell
and the background of what is new. No screen reader was tried. macOS, Windows and the
browser were not tried.
