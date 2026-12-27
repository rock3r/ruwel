//! The list of an app's actions, for its menus, shortcuts and toolbars. See `docs/actions.md`.
use std::{collections::HashMap, fmt};

pub use crate::shortcut::{Shortcut, ShortcutError};

/// An operating system that can have default shortcuts of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os { MacOs, Windows, Linux }

/// Something that the user can do in an app.
#[derive(Clone, Debug)]
pub struct Action {
    id: String,
    title: String,
    group: Option<String>,
    common: Vec<Shortcut>,
    /// By [`Os`].
    own: [Option<Vec<Shortcut>>; 3],
    /// The first shortcut that can't be read, for [`Actions::register`].
    unreadable: Option<ShortcutError>,
}

impl Action {
    /// `id` stays the same between versions of the app, because the user's keymap names the action by it.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), group: None, common: Vec::new(), own: [None, None, None], unreadable: None }
    }

    pub fn in_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// The default shortcuts, as [`Shortcut::parse`] reads them, for each OS without its own.
    pub fn with_shortcuts(mut self, shortcuts: &[&str]) -> Self {
        self.common = self.read(shortcuts);
        self
    }

    /// The default shortcuts on `os`, instead of the common ones. An empty list leaves it without any.
    pub fn with_shortcuts_on(mut self, os: Os, shortcuts: &[&str]) -> Self {
        self.own[os as usize] = Some(self.read(shortcuts));
        self
    }

    fn read(&mut self, shortcuts: &[&str]) -> Vec<Shortcut> {
        let mut read = Vec::with_capacity(shortcuts.len());
        for text in shortcuts {
            match Shortcut::parse(text) {
                Ok(shortcut) => read.push(shortcut),
                Err(error) => { self.unreadable.get_or_insert(error); }
            }
        }
        read
    }

    pub fn id(&self) -> &str { &self.id }

    pub fn title(&self) -> &str { &self.title }

    pub fn group(&self) -> Option<&str> { self.group.as_deref() }

    /// The default shortcuts on `os`, in the order that the app gave them.
    pub fn shortcuts(&self, os: Os) -> &[Shortcut] { self.own[os as usize].as_ref().unwrap_or(&self.common) }
}

/// Why an action was not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionError {
    /// Another action has this id.
    DuplicateId(String),
    /// The id is empty or has a control character, such as a line break. A saved keymap can't hold it.
    InvalidId(String),
    /// A default shortcut of the action with id `action` can't be read.
    Shortcut { action: String, error: ShortcutError },
}

impl fmt::Display for ActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "there is already an action `{id}`"),
            Self::InvalidId(id) => write!(f, "{id:?} can't be the id of an action"),
            Self::Shortcut { action, error } => write!(f, "action `{action}`: {error}"),
        }
    }
}

impl std::error::Error for ActionError {}

/// An app's actions, in the order of registration.
#[derive(Clone, Debug, Default)]
pub struct Actions {
    list: Vec<Action>,
    /// The place in `list` of each id.
    by_id: HashMap<String, usize>,
}

impl Actions {
    pub fn new() -> Self { Self::default() }

    /// Adds `action`, unless its id is taken or invalid, or one of its shortcuts can't be read.
    pub fn register(&mut self, action: Action) -> Result<(), ActionError> {
        if action.id.is_empty() || action.id.contains(char::is_control) { return Err(ActionError::InvalidId(action.id)); }
        if self.by_id.contains_key(&action.id) { return Err(ActionError::DuplicateId(action.id)); }
        if let Some(error) = action.unreadable { return Err(ActionError::Shortcut { action: action.id, error }); }
        self.by_id.insert(action.id.clone(), self.list.len());
        self.list.push(action);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Action> { self.by_id.get(id).map(|&i| &self.list[i]) }

    pub fn iter(&self) -> impl Iterator<Item = &Action> { self.list.iter() }

    /// Each group once, in the order that its first action was registered.
    pub fn groups(&self) -> Vec<&str> {
        let mut groups = Vec::new();
        for group in self.list.iter().filter_map(Action::group) {
            if !groups.contains(&group) { groups.push(group); }
        }
        groups
    }
}
