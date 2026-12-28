//! The model of the notifications: what shows, how long, and what stays in the history. The tests give the time.
use rune::Tx;
use ruwel_app_core::notifications::{Entry, Group, HISTORY, Kind, Muted, Notification, NotificationId, Notifications, SECONDS, Show, run};

#[derive(Default)]
struct Log(Vec<&'static str>);
struct State { list: Notifications<State>, log: Log }
type List = Notifications<State>;

fn list(muted: &str) -> List {
    Notifications::new([Group::new("build", "Build", Show::Balloon), Group::new("sync", "Sync", Show::Sticky), Group::new("log", "Log", Show::HistoryOnly)], Muted::read(muted).0)
}
fn note(group: &str, text: &str) -> Notification<State> { Notification::new(group, Kind::Info, text) }
#[track_caller]
fn notify(list: &mut List, group: &str, text: &str) -> NotificationId { list.notify(note(group, text), &mut Tx::default()).expect("not muted") }
fn texts<'a>(entries: impl IntoIterator<Item = &'a Entry<State>>) -> Vec<&'a str> { entries.into_iter().map(Entry::text).collect() }

#[test]
fn a_balloon_goes_after_ten_seconds_and_stays_in_the_history() {
    let mut list = list("");
    let id = notify(&mut list, "build", "Done");
    // The time starts when the balloon shows, however long the app did nothing before.
    assert_eq!(list.poll(1000.0, None, true), (false, Some(1000.0 + SECONDS)));
    assert_eq!(list.poll(1009.9, None, true), (false, Some(1000.0 + SECONDS)));
    assert_eq!(list.poll(1010.0, None, true), (true, None));
    assert!(!list.shows(id));
    assert_eq!((texts(list.history()), list.unread()), (vec!["Done"], 1), "nobody read it");
}

#[test]
fn no_time_passes_while_the_user_is_at_a_balloon_or_in_another_app() {
    let mut list = list("");
    let id = notify(&mut list, "build", "Done");
    list.poll(0.0, None, true);
    // Four seconds pass before the pointer comes, and three between the two.
    list.poll(4.0, Some(id), true);
    assert_eq!(list.poll(500.0, Some(id), true), (false, None));
    assert_eq!(list.poll(1000.0, None, true), (false, Some(1006.0)));
    list.poll(1003.0, None, false);
    assert_eq!(list.poll(2000.0, None, false), (false, None));
    assert_eq!(list.poll(3000.0, None, true), (false, Some(3003.0)));
    assert_eq!(list.poll(3003.0, None, true), (true, None));
}

#[test]
fn a_sticky_balloon_stays_and_history_only_has_none() {
    let mut list = list("");
    let id = notify(&mut list, "sync", "Conflict");
    notify(&mut list, "log", "Checked");
    list.poll(0.0, None, true);
    assert_eq!(list.poll(1e6, None, true), (false, None));
    assert_eq!(texts(list.balloons()), ["Conflict"]);
    assert_eq!(texts(list.history()), ["Conflict", "Checked"]);
    list.close(id);
    assert_eq!((list.balloons().count(), list.unread()), (0, 1), "closing it reads it");
    assert!(list.get(id).unwrap().read());
}

#[test]
fn the_oldest_balloon_goes_when_there_are_more_than_two() {
    let mut list = list("");
    let first = notify(&mut list, "sync", "1");
    for text in ["2", "3"] { notify(&mut list, "build", text); }
    // The user is at the oldest one, so the next one goes.
    list.poll(0.0, Some(first), true);
    assert_eq!(texts(list.balloons()), ["1", "3"]);
    notify(&mut list, "build", "4");
    list.poll(0.0, None, true);
    assert_eq!(texts(list.balloons()), ["3", "4"]);
    assert_eq!(texts(list.history()), ["1", "2", "3", "4"]);
}

#[test]
fn the_history_has_a_limit_and_can_be_read_and_emptied() {
    let mut list = list("");
    let sticky = notify(&mut list, "sync", "sticky");
    for i in 0..HISTORY { notify(&mut list, "log", &i.to_string()); }
    assert_eq!(list.history().len(), HISTORY);
    assert_eq!(texts(&list.history()[..2]), ["sticky", "1"], "the oldest one without a balloon went");
    assert!(list.shows(sticky));
    assert_eq!(list.unread(), HISTORY);
    list.mark_all_read();
    assert_eq!((list.unread(), list.history().len(), list.shows(sticky)), (0, HISTORY, true));
    let id = notify(&mut list, "log", "new");
    assert_eq!((list.unread(), list.history().last().unwrap().id()), (1, id));
    list.clear();
    assert_eq!((list.history().len(), list.balloons().count(), list.unread()), (0, 0, 0));
}

/// An app can notify many times before it draws.
#[test]
fn the_history_goes_back_to_its_limit_after_many_balloons_at_once() {
    let mut list = list("");
    for i in 0..HISTORY + 20 { notify(&mut list, "build", &i.to_string()); }
    list.poll(0.0, None, true);
    assert_eq!((list.history().len(), list.history()[0].text()), (HISTORY, "20"));
    assert_eq!(texts(list.balloons()), ["118", "119"]);
}

#[test]
fn a_notification_keeps_the_time_when_it_arrived() {
    let now = || rune::Tx::default().unix_ms();
    let (mut list, before) = (list(""), now());
    let id = notify(&mut list, "log", "Checked");
    let time = list.get(id).unwrap().time();
    assert!((before..=now()).contains(&time), "{time}");
}

#[test]
fn one_notification_can_go_and_all_balloons_can_close() {
    let mut list = list("");
    let [first, second, third] = ["1", "2", "3"].map(|text| notify(&mut list, "sync", text));
    list.remove(second);
    assert!(!list.shows(second));
    assert_eq!((texts(list.history()), texts(list.balloons())), (vec!["1", "3"], vec!["1", "3"]));
    list.remove(second);
    list.hide_balloons();
    assert!(!list.shows(first) && !list.shows(third));
    assert_eq!((list.history().len(), list.unread()), (2, 2), "nobody read them");
}

#[test]
fn an_action_runs_and_can_close_the_balloon() {
    let mut s = State { list: list(""), log: Log::default() };
    let note = note("sync", "Conflict").action("Show", |s: &mut State, _| s.log.0.push("show")).closing_action("Keep mine", |s: &mut State, _| s.log.0.push("keep"));
    let id = s.list.notify(note, &mut Tx::default()).unwrap();
    let press = |s: &mut State, i| run(s, &mut Tx::default(), id, i, |s| &mut s.list);
    press(&mut s, 0);
    press(&mut s, 0);
    assert_eq!((&s.log.0[..], s.list.shows(id), s.list.unread()), (&["show", "show"][..], true, 0));
    press(&mut s, 1);
    // The second click of a double click.
    press(&mut s, 1);
    press(&mut s, 0);
    assert_eq!((&s.log.0[..], s.list.shows(id)), (&["show", "show", "keep"][..], false));
    assert_eq!((s.list.history().len(), s.list.get(id).unwrap().actions().len()), (1, 0));
}

#[test]
fn a_muted_notification_does_not_come_back() {
    let mut list = list("");
    let own = |list: &mut List| list.notify(note("build", "Slow").title("Slow build").mute_as("build.slow", "Slow builds"), &mut Tx::default());
    let id = own(&mut list).unwrap();
    list.mute(id);
    assert!(!list.shows(id) && own(&mut list).is_none());
    assert_eq!(list.history().len(), 1, "a muted one is not in the history either");
    // Without an id of its own, it is about the group.
    let id = notify(&mut list, "build", "Done");
    list.mute(id);
    assert!(list.notify(note("build", "Failed"), &mut Tx::default()).is_none());
    assert_eq!(list.muted().iter().collect::<Vec<_>>(), [("build.slow", "Slow builds"), ("build", "Build")]);
    list.muted_mut().remove("build");
    assert!(list.notify(note("build", "Failed"), &mut Tx::default()).is_some() && own(&mut list).is_none());
}

#[test]
fn muting_closes_the_other_balloons_with_the_same_id() {
    let mut list = list("");
    let slow = |list: &mut List| list.notify(note("sync", "Slow").mute_as("sync.slow", "Slow syncs"), &mut Tx::default()).unwrap();
    let (first, second, other) = (slow(&mut list), slow(&mut list), notify(&mut list, "sync", "Conflict"));
    list.mute(second);
    assert!(!list.shows(first) && !list.shows(second) && list.shows(other));
    let muted = |id| list.is_muted(list.get(id).unwrap());
    assert!(muted(first) && !muted(other));
    assert_eq!((list.history().len(), list.unread()), (3, 1));
}

#[test]
fn the_muted_ones_are_text_and_keep_the_lines_of_a_newer_version() {
    let text = "mute build.slow Slow builds\nmute sync\nsnooze build 3 days\n";
    let (muted, errors) = Muted::read(&format!("\n{text}"));
    assert_eq!(muted.to_string(), text);
    assert_eq!(muted.iter().collect::<Vec<_>>(), [("build.slow", "Slow builds"), ("sync", "")]);
    assert_eq!(errors.iter().map(ToString::to_string).collect::<Vec<_>>(), ["line 4: it is not `mute`, an id and a name"]);
    let mut list = list(text);
    assert!(list.notify(note("sync", "Conflict"), &mut Tx::default()).is_none());
    // A name has one line, whatever the app gives.
    let id = list.notify(note("build", "Done").mute_as("done", "Two\nlines"), &mut Tx::default()).unwrap();
    list.mute(id);
    assert_eq!(list.muted().to_string(), format!("{text}mute done Two lines\n"));
    assert_eq!(Muted::read(&list.muted().to_string()).0, *list.muted());
    assert_eq!(Muted::read("mute sync Old\nmute sync New\n").0.to_string(), "mute sync New\n");
}

#[test]
#[should_panic(expected = "no group of notifications has the id \"typo\"")]
fn an_unknown_group_is_a_mistake() { notify(&mut list(""), "typo", "Done"); }

#[test]
#[should_panic(expected = "an id is one word")]
fn an_id_has_no_spaces() { Group::new("my group", "My group", Show::Balloon); }
