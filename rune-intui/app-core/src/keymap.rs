//! The shortcuts of an app's actions: the defaults with the user's changes on top. See `docs/actions.md`.
use std::fmt;

use crate::actions::{Actions, Os, Shortcut, ShortcutError};

/// The user's changes to the default shortcuts, for a file of the app.
///
/// The text form has one change on each line, such as `add ctrl+k ctrl+c -> edit.comment` or
/// `hide mod+s -> file.save`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserKeymap(Vec<Line>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Entry(Entry),
    /// Kept as it is, because a newer version of the app may know what it says.
    Unreadable(String),
}

impl Line {
    fn entry(&self) -> Option<&Entry> { if let Self::Entry(entry) = self { Some(entry) } else { None } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry { change: Change, action: String, shortcut: Shortcut }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change { Add, Hide }

impl UserKeymap {
    pub fn new() -> Self { Self::default() }

    /// Reads the text form. The lines that can't be read change nothing, and are written again as they are.
    pub fn read(text: &str) -> (Self, Vec<UserKeymapError>) {
        let (mut user, mut errors) = (Self::new(), Vec::new());
        for (i, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
            match read(line) {
                Ok((change, action, shortcut)) => user.change(change, action, shortcut),
                Err(reason) => {
                    user.0.push(Line::Unreadable(line.to_owned()));
                    errors.push(UserKeymapError { line: i + 1, reason });
                }
            }
        }
        (user, errors)
    }

    /// Gives `action` this shortcut too. To replace a shortcut, hide the old one as well.
    pub fn add(&mut self, action: &str, shortcut: Shortcut) { self.change(Change::Add, action, shortcut); }

    /// Takes this shortcut away from `action`, also when it is a default.
    pub fn hide(&mut self, action: &str, shortcut: Shortcut) { self.change(Change::Hide, action, shortcut); }

    /// Forgets the changes to `action`, which leaves its defaults.
    pub fn reset(&mut self, action: &str) { self.0.retain(|line| line.entry().is_none_or(|e| e.action != action)); }

    /// Forgets every change, which leaves the defaults. The lines that can't be read stay.
    pub fn reset_all(&mut self) { self.0.retain(|line| line.entry().is_none()); }

    /// The last change to a shortcut of an action is the one that counts.
    fn change(&mut self, change: Change, action: &str, shortcut: Shortcut) {
        self.0.retain(|line| line.entry().is_none_or(|e| e.action != action || e.shortcut != shortcut));
        self.0.push(Line::Entry(Entry { change, action: action.to_owned(), shortcut }));
    }
}

impl fmt::Display for UserKeymap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for line in &self.0 {
            match line {
                Line::Entry(Entry { change: Change::Add, action, shortcut }) => writeln!(f, "add {shortcut} -> {action}")?,
                Line::Entry(Entry { change: Change::Hide, action, shortcut }) => writeln!(f, "hide {shortcut} -> {action}")?,
                Line::Unreadable(line) => writeln!(f, "{line}")?,
            }
        }
        Ok(())
    }
}

fn read(line: &str) -> Result<(Change, &str, Shortcut), Reason> {
    let (change, rest) = match line.split_once(' ') {
        Some(("add", rest)) => (Change::Add, rest),
        Some(("hide", rest)) => (Change::Hide, rest),
        _ => return Err(Reason::NoChange),
    };
    // No shortcut has a `->`, so the first one ends it, whatever the action's id is.
    let (shortcut, action) = rest.split_once(" -> ").ok_or(Reason::NoAction)?;
    Ok((change, action, Shortcut::parse(shortcut).map_err(Reason::Shortcut)?))
}

/// A line of a saved [`UserKeymap`] that can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserKeymapError { line: usize, reason: Reason }

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reason { NoChange, NoAction, Shortcut(ShortcutError) }

impl UserKeymapError {
    /// The number of the line. The first one is 1.
    pub fn line(&self) -> usize { self.line }

    /// Why it can't be read, in English.
    pub fn why(&self) -> String {
        match &self.reason {
            Reason::NoChange => "it doesn't start with `add` or `hide`".to_owned(),
            Reason::NoAction => "there is no ` -> ` before the action".to_owned(),
            Reason::Shortcut(error) => error.to_string(),
        }
    }
}

impl fmt::Display for UserKeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "line {}: {}", self.line, self.why()) }
}

impl std::error::Error for UserKeymapError {}

/// One shortcut of one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding { pub action: String, pub shortcut: Shortcut }

/// Two bindings that can get in each other's way. They do only where both actions can run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Both have the same keys. The first one's action was registered first.
    SameKeys(Binding, Binding),
    /// `short` runs at once, so `long`, which starts with the same keys, can't be finished.
    Hides { short: Binding, long: Binding },
}

/// The shortcuts of each registered action on one OS.
#[derive(Clone, Debug)]
pub struct Keymap { os: Os, bindings: Vec<Binding> }

impl Keymap {
    /// A change to an action that isn't registered does nothing here, and stays in `user`.
    pub fn new(actions: &Actions, user: &UserKeymap, os: Os) -> Self {
        let mut bindings = Vec::new();
        for action in actions.iter() {
            let mut left: Vec<&Shortcut> = Vec::new();
            let defaults = action.shortcuts(os).iter().map(|shortcut| (Change::Add, shortcut));
            let changes = user.0.iter().filter_map(Line::entry).filter(|e| e.action == action.id()).map(|e| (e.change, &e.shortcut));
            for (change, shortcut) in defaults.chain(changes) {
                let there = left.iter().position(|s| s.keys(os) == shortcut.keys(os));
                match (change, there) {
                    (Change::Add, None) => left.push(shortcut),
                    (Change::Hide, Some(i)) => { left.remove(i); }
                    _ => {}
                }
            }
            bindings.extend(left.into_iter().map(|s| Binding { action: action.id().to_owned(), shortcut: s.clone() }));
        }
        Self { os, bindings }
    }

    pub(crate) fn os(&self) -> Os { self.os }

    #[cfg(feature = "keys")]
    pub(crate) fn bindings(&self) -> &[Binding] { &self.bindings }

    /// The shortcuts of `action`: the defaults that are left, then the user's.
    pub fn shortcuts(&self, action: &str) -> impl Iterator<Item = &Shortcut> {
        self.bindings.iter().filter(move |b| b.action == action).map(|b| &b.shortcut)
    }

    /// The bindings whose shortcut is `keys` or goes on after them, for a search by keys.
    pub fn starting_with(&self, keys: &Shortcut) -> impl Iterator<Item = &Binding> {
        let keys = keys.keys(self.os);
        self.bindings.iter().filter(move |b| b.shortcut.keys(self.os).starts_with(&keys))
    }

    /// For the page where the user changes the keymap.
    pub fn conflicts(&self) -> Vec<Conflict> {
        let bindings: Vec<_> = self.bindings.iter().map(|b| (b, b.shortcut.keys(self.os))).collect();
        let pairs = bindings.iter().enumerate().flat_map(|(i, a)| bindings[i + 1..].iter().map(move |b| (a, b)));
        pairs.filter_map(|(a, b)| conflict(a, b)).collect()
    }

    /// The conflicts that `binding` would bring, before the user adds it. None when its action has the same keys already.
    pub fn conflicts_with(&self, binding: &Binding) -> Vec<Conflict> {
        let new = (binding, binding.shortcut.keys(self.os));
        let bindings: Vec<_> = self.bindings.iter().map(|b| (b, b.shortcut.keys(self.os))).collect();
        if bindings.iter().any(|(b, keys)| b.action == binding.action && *keys == new.1) { return Vec::new() }
        bindings.iter().filter_map(|b| conflict(b, &new)).collect()
    }
}

/// How two bindings, with their keys, get in each other's way.
fn conflict<K: PartialEq>((a, a_keys): &(&Binding, Vec<K>), (b, b_keys): &(&Binding, Vec<K>)) -> Option<Conflict> {
    let hides = |short: &Binding, long: &Binding| Some(Conflict::Hides { short: short.clone(), long: long.clone() });
    if a_keys == b_keys { Some(Conflict::SameKeys((*a).clone(), (*b).clone())) }
    else if b_keys.starts_with(a_keys) { hides(a, b) }
    else if a_keys.starts_with(b_keys) { hides(b, a) }
    else { None }
}
