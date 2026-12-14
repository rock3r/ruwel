//! An app's menu bar, declared from its state (#540). On macOS it is the system's menu bar.
//!
//! Jewel has no menu bar of its own: a Compose Desktop app takes AWT's `MenuBar`, which on macOS is
//! the system's too. The app declares its menus each time it draws, and [`MenuBarState::show`]
//! gives them to Rune's native menu (`rune::AppHandle::set_menu`) when they differ from the ones
//! that are up, so a check mark or a disabled item follows the state by itself.
//!
//! An item's action is the one of the last draw: it may capture what that draw saw, without the
//! system's menus being built again for it.
use super::{Label, UiKey};
use rune::{AppHandle, Shortcut, Tx};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What an item does when it is picked.
type Action<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// Gets an app's menu bar from its state.
type Access<S> = fn(&S) -> &MenuBarState<S>;

/// A menu of the bar, or a submenu of one ([`BarEntry::Submenu`]).
pub struct BarMenu<S> {
    title: Label,
    entries: Vec<BarEntry<S>>,
    enabled: bool,
}

impl<S> BarMenu<S> {
    /// A menu called `title`. On macOS a menu named as one the system has, such as "Edit" or
    /// "Window", adds its entries to that one.
    pub fn new(title: impl Into<Label>, entries: Vec<BarEntry<S>>) -> Self {
        BarMenu { title: title.into(), entries, enabled: true }
    }
    /// Whether the menu's items can be picked.
    pub fn enabled(self, enabled: bool) -> Self { BarMenu { enabled, ..self } }
}

/// One line of a menu.
pub enum BarEntry<S> {
    Item(BarItem<S>),
    Separator,
    Submenu(BarMenu<S>),
}

/// An item of a menu: enabled, unchecked and without a shortcut until told otherwise.
pub struct BarItem<S> {
    key: UiKey,
    title: Label,
    action: Action<S>,
    shortcut: Option<Shortcut>,
    enabled: bool,
    checked: bool,
}

impl<S> BarItem<S> {
    /// An item called `title`. No other item of the bar has its `key`.
    pub fn new(key: impl Into<UiKey>, title: impl Into<Label>, on_click: impl Fn(&mut S) + 'static) -> Self {
        Self::with_tx(key, title, move |s, _| on_click(s))
    }
    /// [`BarItem::new`], with Rune's transaction, for example to copy text or to quit.
    pub fn with_tx(key: impl Into<UiKey>, title: impl Into<Label>, on_click: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        BarItem { key: key.into(), title: title.into(), action: Rc::new(on_click), shortcut: None, enabled: true, checked: false }
    }
    /// The keys that pick the item from anywhere in the app: `"cmd+shift+d".parse()`. The menu
    /// shows them. `mod` is ⌘ on macOS and Ctrl elsewhere.
    pub fn shortcut(self, shortcut: Shortcut) -> Self { BarItem { shortcut: Some(shortcut), ..self } }
    pub fn enabled(self, enabled: bool) -> Self { BarItem { enabled, ..self } }
    /// Whether the item has a check mark.
    pub fn checked(self, checked: bool) -> Self { BarItem { checked, ..self } }
}

/// What the system shows of one entry: two bars that look the same need no update.
#[derive(Clone, Debug, PartialEq)]
enum Look {
    Item { key: String, title: String, shortcut: Option<Shortcut>, enabled: bool, checked: bool },
    Separator,
    Menu { title: String, enabled: bool, entries: Vec<Look> },
}

/// The menu bar of an app, which keeps it in its state and connects it once ([`connect`]).
pub struct MenuBarState<S: 'static> {
    /// The running app, and how to get from its state to this one.
    connection: Option<(AppHandle<S>, Access<S>)>,
    /// What the system's menu bar shows.
    shown: RefCell<Option<Vec<Look>>>,
    /// The actions of the last draw, by item key.
    actions: RefCell<HashMap<String, Action<S>>>,
}

impl<S> Default for MenuBarState<S> {
    fn default() -> Self { MenuBarState { connection: None, shown: RefCell::default(), actions: RefCell::default() } }
}

/// Gives `app`, before it runs, the menu bar that its state keeps.
pub fn connect<S: 'static>(app: &rune::App<S>, state: Access<S>, state_mut: fn(&mut S) -> &mut MenuBarState<S>) {
    let handle = app.handle();
    app.handle().update(move |s, tx| {
        tx.instant();
        state_mut(s).connection = Some((handle, state));
    });
}

impl<S: 'static> MenuBarState<S> {
    /// Shows `menus`. Call it from the app's view. It does nothing where Rune has no native menu
    /// bar, which today is everywhere but macOS.
    pub fn show(&self, menus: Vec<BarMenu<S>>) {
        let Some((handle, state)) = &self.connection else { return };
        let mut actions = HashMap::new();
        let looks: Vec<_> = menus.into_iter().map(|m| menu_look(m, &mut actions)).collect();
        self.actions.replace(actions);
        if self.shown.borrow().as_ref() == Some(&looks) { return }
        let state = *state;
        let items = looks.iter().flat_map(|l| match l {
            Look::Menu { title, enabled, entries } => entries.iter().map(|e| native(e, *enabled, state).menu(title)).collect(),
            _ => Vec::new(),
        });
        match handle.set_menu(items) {
            // The next draw tries again.
            Err(rune::MenuError::NotRunning) => return,
            Ok(()) | Err(rune::MenuError::Unsupported) => {}
            Err(error) => eprintln!("ruwel: the menu bar can't be shown: {error}"),
        }
        self.shown.replace(Some(looks));
    }

    fn action(&self, key: &str) -> Option<Action<S>> { self.actions.borrow().get(key).cloned() }
}

fn menu_look<S>(menu: BarMenu<S>, actions: &mut HashMap<String, Action<S>>) -> Look {
    let entries = menu.entries.into_iter().map(|e| match e {
        BarEntry::Item(i) => {
            let key = i.key.to_string();
            actions.insert(key.clone(), i.action);
            Look::Item { key, title: i.title.into_owned(), shortcut: i.shortcut, enabled: i.enabled, checked: i.checked }
        }
        BarEntry::Separator => Look::Separator,
        BarEntry::Submenu(m) => menu_look(m, actions),
    });
    Look::Menu { title: menu.title.into_owned(), enabled: menu.enabled, entries: entries.collect() }
}

/// Rune's item for `look`, which a disabled menu around it disables too.
fn native<S: 'static>(look: &Look, enabled_menu: bool, state: Access<S>) -> rune::MenuItem<S> {
    match look {
        Look::Separator => rune::MenuItem::separator(),
        Look::Menu { title, enabled, entries } =>
            rune::MenuItem::submenu(title, entries.iter().map(|e| native(e, true, state))).enabled(*enabled && enabled_menu),
        Look::Item { key, title, shortcut, enabled, checked } => {
            let id = key.clone();
            let item = rune::MenuItem::with_action(title, move |s: &mut S, tx| {
                if let Some(f) = state(s).action(&id) { tx.instant(); f(s, tx) }
            }).id(key).enabled(*enabled && enabled_menu).checked(*checked);
            match shortcut { Some(k) => item.key_equivalent(k.clone()), None => item }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct St { menu_bar: MenuBarState<St>, picked: u32 }

    fn looks(menus: Vec<BarMenu<St>>) -> (Vec<Look>, HashMap<String, Action<St>>) {
        let mut actions = HashMap::new();
        (menus.into_iter().map(|m| menu_look(m, &mut actions)).collect(), actions)
    }
    fn menus(value: u32, checked: bool) -> Vec<BarMenu<St>> {
        vec![BarMenu::new("File", vec![BarEntry::Separator, BarEntry::Submenu(BarMenu::new("Open", vec![
            BarEntry::Item(BarItem::new("one", "One", move |s: &mut St| s.picked = value).checked(checked)),
        ]))])]
    }

    /// Only what the system's menus show makes them differ, so a new closure alone doesn't have
    /// them built again, and the item still runs the last one.
    #[test]
    fn an_item_runs_the_action_of_the_last_draw() {
        let ((a, first), (b, last), (c, _)) = (looks(menus(1, false)), looks(menus(2, false)), looks(menus(1, true)));
        assert_eq!(a, b);
        assert_ne!(a, c);
        let mut s = St::default();
        s.menu_bar.actions.replace(first);
        s.menu_bar.actions.replace(last);
        let action = s.menu_bar.action("one").expect("the submenu's item");
        action(&mut s, &mut Tx::default());
        assert_eq!(s.picked, 2);
    }
}
