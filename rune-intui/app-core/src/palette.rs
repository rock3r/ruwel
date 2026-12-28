//! What a command palette lists: the actions that a text finds, in order, and the ones picked last. See
//! `docs/actions.md`.
use std::fmt;

use crate::actions::Action;

/// The actions among `actions` that `text` finds, best first. `matches` says whether the text finds a name.
///
/// The order is the one of IntelliJ's Find Action: the action with this title, titles that start with the text, titles
/// that have it, then the others. An action found only by its group comes after those found by their titles.
pub fn find<'a>(actions: impl Iterator<Item = &'a Action>, text: &str, matches: impl Fn(&str) -> bool) -> Vec<&'a Action> {
    let text = text.trim().to_lowercase();
    let mut found: Vec<_> = actions.filter_map(|action| {
        let title = action.title();
        let by_title = matches(title);
        let in_group = |group: &str| matches(&format!("{group} {title}")) || matches(&format!("{title} {group}"));
        if !by_title && !action.group().is_some_and(in_group) { return None }
        let name = sorted_name(action);
        let distance = if name == text { 0 } else if name.starts_with(&text) { 1 } else if name.contains(&text) { 2 } else { 3 };
        Some(((distance, !by_title, name), action))
    }).collect();
    found.sort_by(|(a, _), (b, _)| a.cmp(b));
    found.into_iter().map(|(_, action)| action).collect()
}

/// The title without the dots that say that a dialog opens.
fn sorted_name(action: &Action) -> String { action.title().trim_end_matches(['.', '…']).to_lowercase() }

/// The ids of the actions that the user picked last in a palette. The app saves its text form, which has one id on each
/// line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentActions(Vec<String>);

impl RecentActions {
    /// Reads the text form.
    pub fn read(text: &str) -> Self {
        let mut recent = Self::default();
        for id in text.lines().rev().filter(|id| !id.is_empty()) { recent.add(id); }
        recent
    }

    /// The user picked `id`. Only the last 20 stay.
    pub fn add(&mut self, id: &str) {
        self.0.retain(|other| other != id);
        self.0.insert(0, id.to_owned());
        self.0.truncate(20);
    }

    /// What a palette lists before the user types: those among `actions` that were picked last, the last one first. When
    /// there are none, all `actions` by title.
    pub fn list<'a>(&self, actions: impl Iterator<Item = &'a Action>) -> Vec<&'a Action> {
        let mut all: Vec<_> = actions.collect();
        let recent: Vec<_> = self.0.iter().filter_map(|id| all.iter().copied().find(|a| a.id() == id)).collect();
        if !recent.is_empty() { return recent }
        all.sort_by_cached_key(|action| sorted_name(action));
        all
    }
}

impl fmt::Display for RecentActions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.0.iter().try_for_each(|id| writeln!(f, "{id}")) }
}
