//! What the page that changes the keymap lists. See `docs/actions.md`.
use std::collections::HashSet;

use crate::{actions::{Action, Actions, Shortcut}, keymap::Keymap};

/// A line of the page's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// The name of a group, above its actions.
    Group(String),
    /// An action. `changed` says that its shortcuts aren't the defaults.
    Action { id: String, changed: bool },
}

/// The actions whose name `matches` finds, and that have a shortcut which starts with `pressed`, if that is given. An
/// action's name is its title or its group.
///
/// The actions without a group come first, then each group. The order is the one of registration.
pub fn rows(actions: &Actions, keymap: &Keymap, matches: impl Fn(&str) -> bool, pressed: Option<&Shortcut>) -> Vec<Row> {
    let by_keys: Option<HashSet<&str>> = pressed.map(|pressed| keymap.starting_with(pressed).map(|b| b.action.as_str()).collect());
    let mut rows = Vec::new();
    for group in std::iter::once(None).chain(actions.groups().into_iter().map(Some)) {
        let whole = group.is_some_and(&matches);
        let mut found = actions.iter()
            .filter(|a| a.group() == group && (whole || matches(a.title())) && by_keys.as_ref().is_none_or(|ids| ids.contains(a.id())))
            .map(|a| Row::Action { id: a.id().to_owned(), changed: is_changed(a, keymap) }).peekable();
        if let (Some(group), Some(_)) = (group, found.peek()) { rows.push(Row::Group(group.to_owned())) }
        rows.extend(found);
    }
    rows
}

/// Whether the shortcuts of `action` have other keys than its defaults, in whatever order.
pub fn is_changed(action: &Action, keymap: &Keymap) -> bool {
    let os = keymap.os();
    let now: HashSet<_> = keymap.shortcuts(action.id()).map(|s| s.keys(os)).collect();
    now != action.shortcuts(os).iter().map(|s| s.keys(os)).collect()
}
