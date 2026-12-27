//! Menus whose items are actions. See `docs/actions.md`.
use std::{cell::RefCell, collections::HashMap};

use ruwel::ruwel::{menu::MenuItem, menu_bar::BarItem};
use ruwel_app_core::{actions::Actions, keymap::Keymap, scope::CanRun};
use rune::Cx;

/// What a menu, or a menu bar, knows of its actions. The app keeps one for each in its state.
///
/// While the menu is open the focus moves onto its items, where the actions have no binding. So the menu asks which
/// actions can run as it opens, and keeps the answers until it closes.
pub struct ActionMenu {
    key: String,
    can_run: RefCell<Option<HashMap<String, bool>>>,
}

impl ActionMenu {
    /// The items' element keys are `key`, a dot and the action's id.
    pub fn new(key: impl Into<String>) -> Self { Self { key: key.into(), can_run: RefCell::default() } }

    /// Makes the items for this draw. Call it in every draw, also while the menu is closed (`open`).
    pub fn items<'a, S>(&'a self, cx: &'a Cx<S>, open: bool, actions: &'a Actions, keymap: &'a Keymap) -> ActionItems<'a, S> {
        let mut can_run = self.can_run.borrow_mut();
        if !open { *can_run = None; }
        // For every action, because a submenu's items may be made only once it is open.
        else if can_run.is_none() { *can_run = Some(actions.iter().map(|a| (a.id().to_owned(), cx.can_run(a.id()))).collect()); }
        drop(can_run);
        ActionItems { menu: self, cx, actions, keymap }
    }
}

/// Makes a menu's items from ids of actions. An id that isn't registered is a mistake in the app, and panics.
pub struct ActionItems<'a, S> {
    menu: &'a ActionMenu,
    cx: &'a Cx<S>,
    actions: &'a Actions,
    keymap: &'a Keymap,
}

impl<S: 'static> ActionItems<'_, S> {
    /// An item for a popup menu or a context menu.
    #[track_caller]
    pub fn item(&self, id: &str) -> MenuItem<S> {
        let action = id.to_owned();
        MenuItem::with_tx(self.key(id), self.title(id), move |_, tx| tx.dispatch_action(action.as_str()))
            .keycaps(self.keymap.label(id).into_iter().collect())
            .enabled(self.can_run(id))
    }

    /// An item for a menu bar.
    #[track_caller]
    pub fn bar_item(&self, id: &str) -> BarItem<S> {
        let action = id.to_owned();
        let item = BarItem::with_tx(self.key(id), self.title(id), move |_, tx| tx.dispatch_action(action.as_str())).enabled(self.can_run(id));
        let Some(label) = self.keymap.label(id) else { return item };
        let item = item.shortcut_hint(label);
        // The system's menu bar has no room for a sequence, which can't be read as one shortcut.
        match self.keymap.shortcuts(id).next().and_then(|s| s.as_str().parse().ok()) { Some(shortcut) => item.window_shortcut(shortcut), None => item }
    }

    fn key(&self, id: &str) -> String { format!("{}.{id}", self.menu.key) }

    #[track_caller]
    fn title(&self, id: &str) -> String {
        self.actions.get(id).unwrap_or_else(|| panic!("no action has the id {id:?}")).title().to_owned()
    }

    fn can_run(&self, id: &str) -> bool {
        match &*self.menu.can_run.borrow() { Some(kept) => kept.get(id).is_some_and(|can| *can), None => self.cx.can_run(id) }
    }
}
