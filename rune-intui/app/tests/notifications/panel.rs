//! The panel of the history, and its button.
use super::*;
use ruwel_app::notifications::{CLEAR, HISTORY, HISTORY_BUTTON, REMOVE, entry_action_key, entry_key, entry_more_key, history_button};
use ruwel_app_core::notifications::HISTORY as LIMIT;
use rune::{HourCycle, LocalTime, time::{SystemTime, UNIX_EPOCH}};
use std::time::Duration;

const VIEW: &str = "notification_history.view";

/// A window with the panel, which has a list 340 points high.
fn open() -> Rt {
    let mut rt = start();
    rt.update(|s, _| s.panel = true);
    settle(&mut rt);
    rt
}
/// These notifications are only in the history, the last one is the newest.
fn log(rt: &mut Rt, count: usize) -> Vec<NotificationId> { (0..count).map(|i| notify(rt, note("log", &format!("Title {i}"), "One line."))).collect() }
#[track_caller]
fn top(rt: &Rt, id: NotificationId) -> f32 { rect(rt, &entry_key(id))[1] }
#[track_caller]
fn name(rt: &Rt, key: &str) -> String { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label).unwrap_or_else(|| panic!("no {key}")) }
fn read(rt: &Rt, id: NotificationId) -> bool { rt.state.list.notifications.get(id).unwrap().read() }
/// Moves the focus to the newest entry, as a user does.
fn tab_to_the_list(rt: &mut Rt) {
    click(rt, "other");
    // The buttons `beside` and `under`, and "Clear all".
    for _ in 0..4 { key(rt, Key::Tab, Mods::NONE); }
}

/// 14:05 on 10 March 2026, wherever this runs.
fn afternoon() -> SystemTime {
    let utc = 1_773_151_500;
    UNIX_EPOCH + Duration::from_secs((utc - i64::from(LocalTime::at(utc * 1000).offset)) as u64)
}

#[test]
fn the_newest_one_is_at_the_top_with_the_time_when_it_came() {
    let mut rt = open();
    let hours = |n: u64| Duration::from_secs(n * 3600);
    rt.set_system_hour_cycle(HourCycle::H24);
    let ids = [afternoon() - hours(24 * 9), afternoon() - hours(24), afternoon() - hours(14), afternoon()].map(|time| {
        rt.set_wall_time(time);
        notify(&mut rt, note("log", "Title", "Text."))
    });
    assert!(ids.is_sorted_by(|old, new| top(&rt, *old) > top(&rt, *new)));
    let times = |rt: &Rt| ids.map(|id| name(rt, &entry_key(id)).rsplit(". ").next().unwrap().to_owned());
    assert_eq!(times(&rt), ["1 Mar 2026, 14:05", "Yesterday 14:05", "00:05", "14:05"]);
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Yesterday 14:05")));
    rt.set_system_hour_cycle(HourCycle::H12);
    settle(&mut rt);
    assert_eq!(times(&rt)[2..], ["12:05 AM", "2:05 PM"]);
    // The next day starts, and nothing else happens.
    let mut hours = 0.0;
    while hours < 9.9 {
        assert_eq!(times(&rt)[3], "2:05 PM");
        let wake = rt.next_wake().expect("the window wakes by itself").as_secs_f64();
        hours += wake / 3600.0;
        pass(&mut rt, wake + 0.1);
    }
    assert_eq!(times(&rt)[3], "Yesterday 2:05 PM");
}

#[test]
fn all_are_read_when_the_panel_goes_away() {
    let mut rt = start();
    let old = notify(&mut rt, note("sync", "Conflict", "Two files."));
    let show = |rt: &mut Rt, show| { rt.update(|s, _| s.panel = show); settle(rt) };
    show(&mut rt, true);
    assert!(!shows(&rt, old), "the panel has it");
    let new = notify(&mut rt, note("sync", "Conflict", "Two files."));
    assert!(shows(&rt, new) && !read(&rt, old) && !read(&rt, new));
    assert!(name(&rt, &entry_key(new)).starts_with("Not read. "));
    show(&mut rt, false);
    assert!(read(&rt, old) && read(&rt, new) && shows(&rt, new));
    show(&mut rt, true);
    assert_eq!(name(&rt, &entry_key(new)).split(". ").next(), Some("Notification: Conflict"));
}

#[test]
fn the_arrow_keys_go_through_the_entries_and_tab_to_the_links_of_one() {
    let mut rt = open();
    let ids: Vec<_> = (0..12).map(|i| notify(&mut rt, note("log", &format!("{i}"), "Text.").action("Show", |s: &mut State, _| s.clicks.push("show")))).collect();
    let press = |rt: &mut Rt, k| { key(rt, k, Mods::NONE); focused(rt) };
    tab_to_the_list(&mut rt);
    assert_eq!(focused(&rt), entry_key(ids[11]));
    assert_eq!(press(&mut rt, Key::Down), entry_key(ids[10]));
    assert_eq!(press(&mut rt, Key::Tab), entry_more_key(ids[10]));
    assert_eq!(press(&mut rt, Key::Tab), entry_action_key(ids[10], 0));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.clicks, ["other", "show"]);
    assert_eq!(press(&mut rt, Key::Down), entry_key(ids[9]), "from a link too");
    assert_eq!(press(&mut rt, Key::Up), entry_key(ids[10]));
    assert_eq!(press(&mut rt, Key::End), entry_key(ids[0]));
    // The view follows.
    let ([_, y, _, h], view) = (rect(&rt, &entry_key(ids[0])), rect(&rt, VIEW));
    assert!(y >= view[1] && y + h <= view[1] + view[3], "{y} {h} {view:?}");
    assert_eq!(press(&mut rt, Key::Home), entry_key(ids[11]));
    // Tab leaves the list after the links of this one, and comes back to it.
    press(&mut rt, Key::Down);
    for _ in 0..3 { press(&mut rt, Key::Tab); }
    assert!(!focused(&rt).starts_with(HISTORY), "{}", focused(&rt));
    key(&mut rt, Key::Tab, SHIFT);
    assert_eq!(focused(&rt), entry_action_key(ids[10], 0));
}

#[test]
fn the_page_keys_go_as_far_as_the_view_shows() {
    let mut rt = open();
    let ids = log(&mut rt, 20);
    tab_to_the_list(&mut rt);
    let one = top(&rt, ids[18]) - top(&rt, ids[19]);
    // So many are in the view together.
    let page = ((rect(&rt, VIEW)[3] + 10.0) / one) as usize;
    assert!(page > 2, "{page}");
    key(&mut rt, Key::PageDown, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[20 - page]));
    key(&mut rt, Key::PageDown, Mods::NONE);
    key(&mut rt, Key::PageUp, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[20 - page]));
    for _ in 0..3 { key(&mut rt, Key::PageUp, Mods::NONE); }
    assert_eq!(focused(&rt), entry_key(ids[19]));
    // One that is higher than the view scrolls first.
    let high = notify(&mut rt, note("log", "Long", &"A line of the log.\n".repeat(40)));
    key(&mut rt, Key::Home, Mods::NONE);
    let start = top(&rt, high);
    key(&mut rt, Key::PageDown, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(high));
    assert!(top(&rt, high) < start - 200.0);
    for _ in 0..2 { key(&mut rt, Key::PageDown, Mods::NONE); }
    assert_eq!(focused(&rt), entry_key(ids[19]));
}

#[test]
fn a_new_one_moves_neither_the_focus_nor_the_entry_that_has_it() {
    let mut rt = open();
    let ids = log(&mut rt, 10);
    click(&mut rt, "field");
    log(&mut rt, 1);
    assert_eq!(focused(&rt), "field");
    tab_to_the_list(&mut rt);
    key(&mut rt, Key::Down, Mods::NONE);
    for _ in 0..2 {
        let (at, before) = (focused(&rt), top(&rt, ids[9]));
        assert_eq!(at, entry_key(ids[9]));
        rt.update(|s, tx| { s.list.notifications.notify(note("log", "New", "One line."), tx); });
        // Not for one frame.
        rt.frame(0.016);
        assert_eq!(top(&rt, ids[9]), before);
        settle(&mut rt);
        assert_eq!((focused(&rt), top(&rt, ids[9])), (at, before));
    }
    // The pointer is on an entry, and the focus elsewhere.
    click(&mut rt, "field");
    let before = top(&rt, ids[8]);
    let [x, ..] = rect(&rt, &entry_key(ids[8]));
    rt.pointer_move(x + 100.0, before + 5.0);
    settle(&mut rt);
    log(&mut rt, 1);
    assert_eq!(top(&rt, ids[8]), before);
    // Without them, the new one shows.
    rt.pointer_move(600.0, 20.0);
    settle(&mut rt);
    key(&mut rt, Key::Tab, Mods::NONE);
    tab_to_the_list(&mut rt);
    key(&mut rt, Key::Home, Mods::NONE);
    click(&mut rt, "field");
    let new = log(&mut rt, 1)[0];
    assert_eq!(top(&rt, new), rect(&rt, VIEW)[1]);
}

#[test]
fn the_focus_stays_in_a_full_history_when_its_entry_goes() {
    let mut rt = open();
    let ids = log(&mut rt, LIMIT);
    tab_to_the_list(&mut rt);
    key(&mut rt, Key::End, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[0]));
    log(&mut rt, 1);
    assert_eq!(focused(&rt), entry_key(ids[1]));
}

#[test]
fn a_closing_action_leaves_the_focus_on_its_entry() {
    let mut rt = open();
    let id = notify(&mut rt, note("log", "Conflict", "Two files.").closing_action("Keep", |s: &mut State, _| s.clicks.push("keep")));
    tab_to_the_list(&mut rt);
    for _ in 0..2 { key(&mut rt, Key::Tab, Mods::NONE); }
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!((rt.state.clicks.last(), focused(&rt), read(&rt, id)), (Some(&"keep"), entry_key(id), true));
    assert!(rt.find(&entry_action_key(id, 0)).is_none());
}

#[test]
fn one_entry_can_go_and_the_focus_goes_to_the_next_one() {
    let mut rt = open();
    let ids = log(&mut rt, 4);
    tab_to_the_list(&mut rt);
    key(&mut rt, Key::Delete, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[2]));
    key(&mut rt, Key::End, Mods::NONE);
    key(&mut rt, Key::Backspace, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[1]));
    // By its menu.
    key(&mut rt, Key::Up, Mods::NONE);
    key(&mut rt, Key::Tab, Mods::NONE);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert!(rt.find(MENU).is_some());
    click(&mut rt, REMOVE);
    assert!(rt.find(MENU).is_none());
    assert_eq!((rt.state.list.notifications.history().len(), focused(&rt)), (1, entry_key(ids[1])));
    key(&mut rt, Key::Delete, Mods::NONE);
    assert!(focused(&rt).is_empty() && rt.elements().iter().any(|e| e.text.as_deref() == Some("Events and errors will appear here")));
}

#[test]
fn the_menu_of_an_entry_mutes_too() {
    let mut rt = open();
    let first = notify(&mut rt, note("sync", "Conflict", "Two files."));
    let second = notify(&mut rt, note("sync", "Conflict", "Two files."));
    // The pointer shows the button.
    let menu = |rt: &mut Rt, id| {
        let (x, y) = rt.find(&entry_more_key(id)).unwrap();
        rt.pointer_move(x, y);
        settle(rt);
        click_at(rt, x, y);
    };
    menu(&mut rt, first);
    let ([_, y, _, h], popup) = (rect(&rt, &entry_more_key(first)), rect(&rt, MENU));
    assert!((popup[1] - y - h).abs() < 10.0 && rt.find(REMOVE).is_some(), "{y} {h} {popup:?}");
    click(&mut rt, MUTE);
    assert!(!shows(&rt, first) && !shows(&rt, second));
    assert_eq!((rt.state.saved.as_str(), rt.state.list.notifications.history().len()), ("mute sync Sync\n", 2));
    assert_eq!(focused(&rt), entry_key(first));
    // Nothing is left to mute.
    menu(&mut rt, second);
    click(&mut rt, MUTE);
    assert!(rt.find(MENU).is_some());
    // The menu goes with the panel.
    rt.update(|s, _| s.panel = false);
    settle(&mut rt);
    assert!(rt.find(MENU).is_none() && rt.state.ix.popup.is_none());
}

#[test]
fn a_click_on_an_entry_moves_the_focus_there_and_its_text_can_be_copied() {
    let mut rt = open();
    let ids = log(&mut rt, 3);
    let [x, y, _, h] = rect(&rt, &entry_key(ids[1]));
    let (from, to) = ((x + 38.0, y + h - 18.0), (x + 200.0, y + h - 18.0));
    click_at(&mut rt, from.0, from.1);
    assert_eq!(focused(&rt), entry_key(ids[1]));
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
    settle(&mut rt);
    assert_eq!(rt.selected_text().as_deref(), Some("One line."));
    key(&mut rt, Key::Down, Mods::NONE);
    assert_eq!(focused(&rt), entry_key(ids[0]));
}

#[test]
fn the_button_with_the_dots_shows_where_the_user_is() {
    let mut rt = open();
    let ids = log(&mut rt, 2);
    let shown = |rt: &Rt| [0, 1].map(|i| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(entry_more_key(ids[i]).as_str())).unwrap().opacity);
    assert_eq!(shown(&rt), [0.0, 0.0]);
    let [x, y, ..] = rect(&rt, &entry_key(ids[0]));
    rt.pointer_move(x + 50.0, y + 5.0);
    settle(&mut rt);
    assert_eq!(shown(&rt), [1.0, 0.0]);
    tab_to_the_list(&mut rt);
    assert_eq!(shown(&rt), [0.0, 1.0]);
}

#[test]
fn clear_all_empties_the_history_and_closes_the_balloons() {
    let mut rt = open();
    let id = notify(&mut rt, note("sync", "Conflict", "Two files."));
    assert!(shows(&rt, id));
    click(&mut rt, CLEAR);
    assert!(!shows(&rt, id) && rt.state.list.notifications.history().is_empty());
    assert!(rt.find(CLEAR).is_none() && focused(&rt).is_empty());
}

#[test]
fn a_screen_reader_knows_the_list_and_its_entries() {
    let mut rt = open();
    rt.set_system_hour_cycle(HourCycle::H24);
    rt.set_wall_time(afternoon());
    let id = notify(&mut rt, Notification::new("log", Kind::Error, "3 errors.").title("Build failed").action("Show", |_: &mut State, _| {}));
    notify(&mut rt, Notification::new("log", Kind::Warning, "Slow."));
    assert_eq!(names(&rt, "list-item"), ["Not read. Warning: Slow. 14:05", "Not read. Error: Build failed. 3 errors. 14:05"]);
    assert_eq!(names(&rt, "list"), ["Notifications"]);
    assert_eq!(name(&rt, &entry_more_key(id)), "More about Build failed");
}

#[test]
fn the_panel_is_drawn_in_the_colours_of_the_theme() {
    for dark in [false, true] {
        let mut rt = open();
        rt.update(|s, _| s.dark = dark);
        let old = log(&mut rt, 1)[0];
        rt.update(|s, _| s.list.notifications.mark_all_read());
        let new = notify(&mut rt, note("log", "New", "Text.").action("Show", |_: &mut State, _| {}));
        let (t, card) = (theme(dark), rect(&rt, &entry_key(new)));
        let within = |shapes: Shapes| shapes.into_iter().filter(|(r, _)| r[0] >= 0.0 && r[1] >= 60.0 && r[0] + r[2] <= 400.0 && r[1] + r[3] <= 460.0 && r[2] > 16.0).collect::<Vec<_>>();
        let unread = colour(if dark { t.palette.gray(3) } else { t.palette.gray(12) });
        let fills: Vec<_> = within(drawing(&mut rt).0).into_iter().filter(|(r, _)| r[2] == card[2]).collect();
        assert_eq!(fills, [(card, unread)], "dark: {dark}, only the new one");
        assert!(top(&rt, old) > card[1]);
        let count = |letters: &Letters, c: Color| letters.iter().filter(|(at, drawn)| at[1] > card[1] && at[1] < card[1] + card[3] && at[0] < 400.0 && *drawn == colour(c)).count();
        let letters = drawing(&mut rt).2;
        assert_eq!((count(&letters, t.content_color), count(&letters, t.link.colors.content)), (3 + 5, 4), "dark: {dark}");

        // The focus by a real Tab: one ring.
        tab_to_the_list(&mut rt);
        let ring = colour(t.global_colors.outlines.focused);
        for part in [entry_key(new), entry_more_key(new), entry_action_key(new, 0)] {
            assert_eq!(focused(&rt), part);
            let rings: Vec<_> = within(drawing(&mut rt).1).into_iter().filter(|(_, c)| *c == ring).collect();
            assert_eq!(rings.len(), 1, "dark: {dark}, {part}: {rings:?}");
            assert!(rings[0].0[1] >= rect(&rt, VIEW)[1], "the view does not cut the ring");
            key(&mut rt, Key::Tab, Mods::NONE);
        }
    }
}

#[test]
fn the_button_says_how_many_are_not_read() {
    fn bar(s: &State, cx: &mut Cx<State>) -> El {
        row().child(history_button(s, cx, &theme(s.dark), &s.icons, &s.list.notifications, s.panel, |s: &mut State, _| s.panel = !s.panel))
    }
    let mut rt = start_with(SIZE, bar);
    assert_eq!(name(&rt, HISTORY_BUTTON), "Notifications");
    log(&mut rt, 2);
    assert_eq!(name(&rt, HISTORY_BUTTON), "Notifications, 2 not read");
    click(&mut rt, HISTORY_BUTTON);
    assert!(rt.state.panel);
}

#[test]
fn the_app_translates_the_history() {
    fn bar(s: &State, cx: &mut Cx<State>) -> El {
        let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
        row().child(history_button(s, cx, &t, &s.icons, &s.list.notifications, s.panel, |_: &mut State, _| {}))
    }
    let mut rt = start_with(SIZE, bar);
    rt.state.texts = italian();
    let mut buttons = vec![name(&rt, HISTORY_BUTTON)];
    for _ in 0..2 { log(&mut rt, 1); buttons.push(name(&rt, HISTORY_BUTTON)); }
    assert_eq!(buttons[1..], ["Notifiche, una da leggere", "Notifiche, 2 da leggere"]);

    let mut rt = open();
    rt.update(|s, _| s.texts = italian());
    settle(&mut rt);
    let says = |rt: &Rt, text: &str| rt.elements().iter().any(|e| e.text.as_deref() == Some(text));
    assert!(says(&rt, "Niente di nuovo"));
    rt.set_system_hour_cycle(HourCycle::H24);
    rt.set_wall_time(afternoon());
    let old = notify(&mut rt, Notification::new("log", Kind::Info, "Tutto a posto."));
    rt.update(|s, _| s.list.notifications.mark_all_read());
    let id = notify(&mut rt, Notification::new("log", Kind::Warning, "3 file.").title("Conflitto"));
    assert_eq!(names(&rt, "list-item"), ["Da leggere: 14:05, Avviso: Conflitto. 3 file", "14:05, Notifica: Tutto a posto"]);
    assert_eq!(names(&rt, "list"), ["Notifiche"]);
    assert!(says(&rt, "Notifiche") && says(&rt, "Cancella tutto"));
    assert_eq!(name(&rt, &entry_more_key(old)), "Altro su Tutto a posto.");
    // The pointer shows the button.
    let (x, y) = rt.find(&entry_more_key(id)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    click_at(&mut rt, x, y);
    assert!(says(&rt, "Rimuovi") && says(&rt, "Non mostrare più"));
}

/// The language says how a date looks. The clock is the one of the system, also when the language has the other one.
#[test]
fn the_time_is_in_the_language_of_the_app_and_on_the_clock_of_the_system() {
    let days = [9, 1, 0].map(|days| afternoon() - Duration::from_secs(days * 24 * 3600));
    let times = |language: &'static str, yesterday: &'static str, cycle: HourCycle| {
        let mut rt = open();
        rt.update(|s, _| s.texts = AppTexts { language: language.into(), notifications: NotificationTexts { entry_unread: "{time}".into(), yesterday: yesterday.into(), ..NotificationTexts::default() }, ..AppTexts::default() });
        rt.set_system_hour_cycle(cycle);
        for time in days { rt.set_wall_time(time); log(&mut rt, 1); }
        names(&rt, "list-item")
    };
    assert_eq!(times("en-US", "Yesterday {time}", HourCycle::H24), ["14:05", "Yesterday 14:05", "Mar 1, 2026, 14:05"]);
    assert_eq!(times("en-US", "Yesterday {time}", HourCycle::H12), ["2:05 PM", "Yesterday 2:05 PM", "Mar 1, 2026, 2:05 PM"]);
    assert_eq!(times("it", "Ieri alle {time}", HourCycle::H24), ["14:05", "Ieri alle 14:05", "1 mar 2026, 14:05"]);
    assert_eq!(times("it", "Ieri alle {time}", HourCycle::H12), ["2:05 PM", "Ieri alle 2:05 PM", "1 mar 2026, 2:05 PM"]);
    // The tag has an extension already: Arabic with Western digits.
    assert_eq!(times("ar-EG-u-nu-latn", "{time}", HourCycle::H24)[0], "14:05");
}
