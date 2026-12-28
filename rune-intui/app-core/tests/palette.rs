//! The actions that a command palette lists, and their order.
use ruwel_app_core::actions::{Action, Actions};
use ruwel_app_core::palette::{RecentActions, find};

/// Actions with their titles as ids, as `group/title` or `title`.
fn actions(list: &[&str]) -> Actions {
    let mut actions = Actions::new();
    for name in list {
        let action = match name.split_once('/') {
            Some((group, title)) => Action::new(*name, title).in_group(group),
            None => Action::new(*name, *name),
        };
        actions.register(action).unwrap();
    }
    actions
}

fn ids<'a>(found: &[&'a Action]) -> Vec<&'a str> { found.iter().map(|a| a.id()).collect() }

/// The letters of `text` are in the name, in order.
fn letters(text: &str) -> impl Fn(&str) -> bool {
    let text = text.to_lowercase();
    move |name| {
        let mut name = name.chars().flat_map(char::to_lowercase);
        text.chars().all(|c| name.any(|n| n == c))
    }
}

/// As IntelliJ's `GotoActionModel` orders them.
#[test]
fn the_closest_titles_come_first() {
    let actions = actions(&["Sort Amounts Very Early", "Autosave", "Save/Export", "Save as Template", "Close", "save all", "Unsaved", "Save…"]);
    let found = find(actions.iter(), " save ", letters("save"));
    assert_eq!(ids(&found), [
        "Save…",
        "save all", "Save as Template",
        "Autosave", "Unsaved",
        "Sort Amounts Very Early",
        "Save/Export",
    ], "the same title, titles that start with it, titles that have it, the other matches, the group's name");
}

#[test]
fn before_any_text_the_last_picked_actions_are_listed_or_else_all() {
    let all = actions(&["open", "Save", "close", "Print"]);
    let mut recent = RecentActions::default();
    assert_eq!(ids(&recent.list(all.iter())), ["close", "open", "Print", "Save"], "none picked yet");
    for id in ["open", "Save", "an action of an older version", "close", "open"] { recent.add(id); }
    assert_eq!(ids(&recent.list(all.iter())), ["open", "close", "Save"], "the last one first, each once");
    assert_eq!(ids(&recent.list(all.iter().filter(|a| a.id() == "Print"))), ["Print"], "none of them can run now");
    assert_eq!(RecentActions::read(&recent.to_string()), recent, "after a restart");
}

#[test]
fn only_the_last_twenty_picked_actions_are_kept() {
    let names: Vec<String> = (0..25).map(|i| format!("{i:02}")).collect();
    let all = actions(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let mut recent = RecentActions::default();
    for name in &names { recent.add(name); }
    let kept = recent.list(all.iter());
    assert_eq!((kept.len(), kept[0].id(), kept[19].id()), (20, "24", "05"));
}
