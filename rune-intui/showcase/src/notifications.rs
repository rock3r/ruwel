//! The showcase's Notifications page (#399): the balloons of a pretend app, in the corner of the window, and their
//! history. Hot reload has `notifications_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button::button_tx, link, theme::AppTexts};
use ruwel_app::notifications::{self, Balloons, balloon_menu, balloons, history, history_button};
use ruwel_app_core::notifications::{Group, Kind, Muted, Notification, Notifications, Show};
use rune::{Cx, El, Tx, col, el, row, text};

/// The notifications, what the last action did, and whether the panel shows.
pub struct NotificationsPage<S: 'static> { balloons: Balloons<S>, last: &'static str, panel: bool }

impl<S> Default for NotificationsPage<S> {
    fn default() -> Self {
        let groups = [Group::new("build", "Build", Show::Balloon), Group::new("sync", "Sync", Show::Sticky), Group::new("log", "Indexing", Show::HistoryOnly),
                      Group::new("errors", "Internal errors", Show::Sticky)];
        // An app writes what is muted to a file. This page forgets it.
        Self { balloons: Balloons::new(Notifications::new(groups, Muted::default()), |_, _| {}), last: "No action ran yet.", panel: true }
    }
}

type Make<S, G> = fn(G) -> Notification<S>;

fn finished<S, G>(_: G) -> Notification<S> {
    Notification::new("build", Kind::Info, "Build finished in 12 s.").mute_as("build.finished", "Finished builds")
}
fn failed<S: 'static, G: Fn(&mut S) -> &mut NotificationsPage<S> + 'static>(get_mut: G) -> Notification<S> {
    Notification::new("build", Kind::Error, "The file notes.rs has 3 errors, and 2 other files need it.").title("Build failed")
        .action("Show Log", move |s: &mut S, _| get_mut(s).last = "Show Log ran. The balloon is still there.")
}
fn conflict<S: 'static, G: Fn(&mut S) -> &mut NotificationsPage<S> + Copy + 'static>(get_mut: G) -> Notification<S> {
    Notification::new("sync", Kind::Warning, "todo.md changed on two computers. Which one do you want to keep?").title("Two versions of a note")
        .closing_action("Keep Mine", move |s: &mut S, _| get_mut(s).last = "Keep Mine ran, and closed the balloon.")
        .closing_action("Keep Theirs", move |s: &mut S, _| get_mut(s).last = "Keep Theirs ran, and closed the balloon.")
}
fn indexed<S, G>(_: G) -> Notification<S> { Notification::new("log", Kind::Info, "240 files are in the index.") }

impl<S: 'static> NotificationsPage<S> {
    /// For the notifications of another page.
    #[cfg_attr(target_family = "wasm", expect(dead_code))]
    pub fn notes(&mut self) -> &mut Notifications<S> { &mut self.balloons.notifications }

    /// With two balloons, or with the panel of the history.
    pub fn sample(panel: bool, get_mut: impl Fn(&mut S) -> &mut Self + Copy + 'static) -> Self {
        let (mut page, mut tx) = (Self { panel, ..Self::default() }, Tx::default());
        let list = &mut page.balloons.notifications;
        if panel {
            for note in [indexed(get_mut), finished(get_mut)] { list.notify(note, &mut tx); }
            list.mark_all_read();
        }
        for note in [conflict(get_mut), failed(get_mut)] { list.notify(note, &mut tx); }
        page
    }
}

pub fn poll<S: HasIx>(s: &mut S, tx: &mut Tx, texts: &AppTexts, get_mut: impl Fn(&mut S) -> &mut NotificationsPage<S>) -> bool { notifications::poll(s, tx, texts, |s| &mut get_mut(s).balloons) }

pub fn page<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &NotificationsPage<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut NotificationsPage<S> + Copy + 'static) -> El {
    let body = |content: String| text(content).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both);
    let info = t.global_colors.text.info;
    let caption = "Balloons show at the bottom right of the window. Build balloons go after 10 seconds, except while the pointer or the focus is on them. \
                   Sync balloons stay until you close them. Indexing notifications are only in the history. Two balloons show at the same time. \
                   The button with the bell opens the history. What is new there has a background, until you close it.";
    let notify = |key: &'static str, label: &'static str, make: Make<S, _>| button_tx(s, t, key, label, ButtonKind::Outlined, true, move |s: &mut S, tx| {
        get_mut(s).balloons.notifications.notify(make(get_mut), tx);
    });
    let list = &get(s).balloons.notifications;
    let muted = list.muted().iter().map(|(id, name)| {
        let (key, id) = (format!("nt_unmute.{id}"), id.to_owned());
        row().key(format!("nt_muted.{id}")).gap(12.0).center_y().child(body(format!("You don't see: {name}")).color(t.content_color))
            .child(link(s, t, cx.env().scale, key, "Show Again", true, move |s: &mut S| get_mut(s).balloons.notifications.muted_mut().remove(&id)))
    });
    col().w_full().gap(12.0)
        .child(body(caption.to_owned()).color(info).wrap())
        .child(row().gap(8.0).child(notify("nt_finished", "Finish Build", finished)).child(notify("nt_failed", "Fail Build", failed)).child(notify("nt_conflict", "Find Conflict", conflict)).child(notify("nt_indexed", "Index Files", indexed)))
        .child(row().gap(8.0)
            .child(button_tx(s, t, "nt_focus", "Go to Balloon", ButtonKind::Outlined, list.balloons().next().is_some(), move |s: &mut S, tx| notifications::focus(s, tx, |s| &mut get_mut(s).balloons)))
            .child(button_tx(s, t, "nt_read", "Mark All Read", ButtonKind::Outlined, list.unread() > 0, move |s: &mut S, _| get_mut(s).balloons.notifications.mark_all_read())))
        .child(body(get(s).last.to_owned()).key("nt_last").color(info))
        .children(muted)
        .child(row().gap(8.0).center_y()
            .child(history_button(s, cx, t, icons, list, get(s).panel, move |s: &mut S, _| { let page = get_mut(s); page.panel = !page.panel }))
            .child(body(format!("In the history: {}. Not read: {}.", list.history().len(), list.unread())).key("nt_history").color(t.content_color)))
        .children(get(s).panel.then(|| el().key("nt_panel").w_full().max_w(420.0).h(320.0).border(1.0, t.global_colors.borders.normal)
            .child(history(s, cx, t, icons, move |s| &get(s).balloons, move |s| &mut get_mut(s).balloons))))
}

/// The balloons and their menu, for the root of the window.
pub fn popup<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &NotificationsPage<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut NotificationsPage<S> + Copy + 'static) -> Vec<El> {
    let balloons = balloons(s, cx, t, icons, move |s| &get(s).balloons, move |s| &mut get_mut(s).balloons);
    let menu = balloon_menu(s, cx, t, icons, move |s| &get(s).balloons, move |s| &mut get_mut(s).balloons);
    balloons.into_iter().chain(menu).collect()
}
