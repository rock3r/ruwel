//! An app's menu bar, declared from its state (#540). On macOS it is the system's menu bar.
//!
//! Jewel has no menu bar of its own: a Compose Desktop app takes AWT's `MenuBar`, which on macOS is
//! the system's too. The app declares its menus each time it draws, and [`MenuBarState::show`]
//! gives them to Rune's native menu (`rune::AppHandle::set_menu`) when they differ from the ones
//! that are up, so a check mark or a disabled item follows the state by itself.
//!
//! An item's action is the one of the last draw: it may capture what that draw saw, without the
//! system's menus being built again for it.
//!
//! Where the system has no menu bar ([`IN_WINDOW`]), [`window_bar`] draws the same menus in the
//! window. Its titles look like the dropdowns of Jewel's title bar, and its menus are Jewel's popup
//! menus, in native popups (`ruwel::menu`).
use super::menu::{MenuEntry, MenuItem, MenuProps, MenuState, Submenu, menu_state, menu_state_mut, popup_menu_of_bar};
use super::menu_position::HorizontalAlignment;
use super::popup::KeyHandler;
use super::{ChainHandlers, HasIx, Icons, Label, Theme, UiKey, interactive, popup, window_keys};
use rune::{AppHandle, Chord, Cx, El, Key, KeyEvent, Mods, Shortcut, Tx, row, text};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What an item does when it is picked.
type Action<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// Opens the menu at a place in a bar.
type Open<S> = Rc<dyn Fn(&mut S, usize, &mut Tx)>;

/// Gets an app's menu bar from its state.
type Access<S> = fn(&S) -> &MenuBarState<S>;

/// [`Access`], to change it.
type AccessMut<S> = fn(&mut S) -> &mut MenuBarState<S>;

/// Whether an app draws its menu bar in its window, with [`window_bar`]: everywhere but macOS.
pub const IN_WINDOW: bool = !cfg!(target_os = "macos");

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
    hint: Option<String>,
    window_shortcut: Option<Shortcut>,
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
        BarItem { key: key.into(), title: title.into(), action: Rc::new(on_click), shortcut: None, hint: None, window_shortcut: None, enabled: true, checked: false }
    }
    /// The keys that pick the item from anywhere in the app: `"cmd+shift+d".parse()`. The menu
    /// shows them. `mod` is ⌘ on macOS and Ctrl elsewhere.
    pub fn shortcut(self, shortcut: Shortcut) -> Self { BarItem { shortcut: Some(shortcut), ..self } }
    /// The text of keys that something else handles, such as the window's keymap. Only [`window_bar`] shows it, and
    /// not next to a [`BarItem::shortcut`].
    pub fn shortcut_hint(self, hint: impl Into<String>) -> Self { BarItem { hint: Some(hint.into()), ..self } }
    /// The keys of [`BarItem::shortcut_hint`] for the system's menu bar. The window gets them first, and the item runs
    /// only if nothing there takes them. The menu shows them while the item is enabled: the system keeps the keys of a
    /// disabled item from the window.
    pub fn window_shortcut(self, shortcut: Shortcut) -> Self { BarItem { window_shortcut: Some(shortcut), ..self } }
    pub fn enabled(self, enabled: bool) -> Self { BarItem { enabled, ..self } }
    /// Whether the item has a check mark.
    pub fn checked(self, checked: bool) -> Self { BarItem { checked, ..self } }
}

/// What the system shows of one entry: two bars that look the same need no update.
#[derive(Clone, Debug, PartialEq)]
enum Look {
    Item { key: String, title: String, shortcut: Option<Shortcut>, window_shortcut: Option<Shortcut>, enabled: bool, checked: bool },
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
    /// The menu of a [`window_bar`] that is open, by its place in the bar.
    pub open: Option<usize>,
    /// What that open menu keeps.
    pub menu: MenuState,
}

impl<S> Default for MenuBarState<S> {
    fn default() -> Self { MenuBarState { connection: None, shown: RefCell::default(), actions: RefCell::default(), open: None, menu: MenuState::default() } }
}

/// Gives `app`, before it runs, the menu bar that its state keeps.
pub fn connect<S: 'static>(app: &rune::App<S>, state: Access<S>, state_mut: AccessMut<S>) {
    let handle = app.handle();
    app.handle().update(move |s, tx| {
        tx.instant();
        state_mut(s).connection = Some((handle, state));
    });
}

impl<S: 'static> MenuBarState<S> {
    /// Shows `menus`. Call it from the app's view. It does nothing where Rune has no native menu
    /// bar ([`IN_WINDOW`]).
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
            Look::Item { key, title: i.title.into_owned(), shortcut: i.shortcut, window_shortcut: i.window_shortcut, enabled: i.enabled, checked: i.checked }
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
        Look::Item { key, title, shortcut, window_shortcut, enabled, checked } => {
            let enabled = *enabled && enabled_menu;
            let id = key.clone();
            let item = rune::MenuItem::with_action(title, move |s: &mut S, tx| {
                if let Some(f) = state(s).action(&id) { tx.instant(); f(s, tx) }
            }).id(key).enabled(enabled).checked(*checked);
            match (shortcut, window_shortcut) {
                (Some(k), _) => item.key_equivalent(k.clone()),
                // A disabled item would keep its keys from the window: https://github.com/anomalyco/rune/issues/12740.
                (None, Some(k)) if enabled => item.key_equivalent(k.clone()).keys_first(),
                _ => item,
            }
        }
    }
}

/// What [`window_bar`] builds: the bar, to put where it sits, and its open menu, to attach at the
/// window root after everything it covers.
pub struct WindowBar {
    pub bar: El,
    pub menu: Option<El>,
}

/// What the keys need to know of a bar's menus.
struct Keys<S> {
    /// Every item, submenus' too.
    items: Vec<UiKey>,
    /// The submenu items that open.
    submenus: Vec<UiKey>,
    /// The shortcuts of the items that can be picked.
    shortcuts: Vec<(Chord, Action<S>)>,
}

/// `menus` as a bar keyed `key`, drawn in the window, for where the system has no menu bar
/// ([`IN_WINDOW`]). It suits a title bar, whose colours it has: put it in one, or in a row of that
/// colour. `state` and `state_mut` reach the bar's state in the app, which needs no [`connect`].
///
/// A click on a title opens its menu. While one is open, the pointer on another title, or Left and
/// Right, open that one instead. F10 opens the first menu, and the shortcuts work wherever the
/// focus is, but not while a popup is open. The titles never take the focus.
#[allow(clippy::too_many_arguments)]
pub fn window_bar<S: HasIx>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, key: impl Into<UiKey>, state: Access<S>, state_mut: AccessMut<S>,
                            menus: Vec<BarMenu<S>>) -> WindowBar {
    let key: UiKey = key.into();
    let open = state(s).open;
    let enabled: Vec<bool> = menus.iter().map(|m| m.enabled).collect();
    let mut keys = Keys { items: Vec::new(), submenus: Vec::new(), shortcuts: Vec::new() };
    let mut titles = Vec::new();
    let mut open_entries = None;
    for (i, m) in menus.into_iter().enumerate() {
        let entries = menu_entries(m.entries, &format!("{key}_{i}"), m.enabled, &mut keys);
        titles.push((UiKey::from(format!("{key}_{i}")), m.title));
        if open == Some(i) { open_entries = Some((i, entries)) }
    }
    let Keys { items, submenus, shortcuts } = keys;
    let items = Rc::new(items);
    let (open_key, open_items) = (key.clone(), items.clone());
    let open_menu: Open<S> = Rc::new(move |s, i, tx| {
        let (key, items) = (&open_key, &open_items);
        tx.instant();
        let other = OPEN.replace(Some((popup_key(key, i), items.clone())));
        let bar = state_mut(s);
        let was = bar.open.replace(i);
        if was == Some(i) { return }
        bar.menu = MenuState::default();
        match (was, other) {
            (Some(_), _) => popup::switched(s, popup_key(key, i), items, tx),
            // The other bar's menu stays until the release of the press closes it, and keeps this
            // one's record then (`popup::outside_clicks`). What it recorded as the focus behind
            // stays, and a control of it gives the focus back, as for the bar's own next menu.
            (None, Some((_, controls))) => {
                let behind = s.ix().focused_behind.clone();
                popup::opened(s, popup_key(key, i));
                let ix = s.ix_mut();
                ix.focused_behind = behind;
                if ix.focused.as_ref().is_some_and(|f| controls.contains(f)) {
                    ix.focused = ix.focused_behind.clone();
                    match ix.focused.clone() { Some(k) => tx.focus(k, false), None => tx.blur() }
                }
            }
            (None, None) => {
                popup::opened(s, popup_key(key, i));
                if let Some(field) = super::text_field::focused(tx) { s.ix_mut().focused_behind = Some(field.into()) }
            }
        }
    });
    // While a menu of the bar is open, it gives the bar its keys. While another popup is open, the bar takes none.
    let key_open = open_menu.clone();
    let takes = enabled.clone();
    let keys: KeyHandler<S> = Rc::new(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
        let bar = state(s);
        let step = match bar.open {
            None if s.ix().popup.is_some() => return false,
            None if k.key == Key::Function(10) && k.mods == Mods::default() => {
                let Some(first) = takes.iter().position(|e| *e) else { return false };
                key_open(s, first, tx);
                return true;
            }
            None => {
                let Some((_, action)) = shortcuts.iter().find(|(chord, _)| chord.matches_tx(k, tx)) else { return false };
                tx.instant();
                action(s, tx);
                return true;
            }
            Some(_) if k.mods != Mods::default() => return false,
            Some(_) => match k.key {
                // Left closes a submenu first, and Right opens the focused item's.
                Key::Left if bar.menu.path.is_empty() => takes.len() - 1,
                Key::Right if !s.ix().focused.as_ref().is_some_and(|f| submenus.contains(f) && !bar.menu.path.contains(f)) => 1,
                _ => return false,
            },
        };
        let n = takes.len();
        let at = bar.open.unwrap_or_default();
        let Some(next) = (1..=n).map(|i| (at + i * step) % n).find(|&i| takes[i]) else { return false };
        key_open(s, next, tx);
        true
    });
    let layer = (open.is_none() && s.ix().popup.is_none()).then(|| window_keys::layer(&key, keys.clone()));
    let menu = open_entries.map(|(i, entries)| {
        let (items, bar_key) = (items.clone(), key.clone());
        let on_dismiss = move |s: &mut S, _, tx: &mut Tx| {
            // A press outside may have opened another menu of the bar by now.
            if state(s).open != Some(i) { return }
            state_mut(s).open = None;
            // A menu of another bar took its place, as a switch to the next menu does.
            let closed = popup_key(&bar_key, i);
            if !OPEN.with_borrow(|open| open.as_ref().is_some_and(|(k, _)| *k == closed)) { return }
            OPEN.set(None);
            // Or it gave the focus to something else, which keeps it.
            if tx.focused().is_some_and(|f| !items.iter().any(|i| *i == *f)) {
                s.ix_mut().focused_behind = None;
                super::text_field::collapse_kept(s);
            }
            popup::closed(s, tx)
        };
        popup_menu_of_bar(cx, s, t, icons, MenuProps {
            key: popup_key(&key, i), anchor: titles[i].0.clone(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
            state: menu_state(move |s: &S| &state(s).menu), state_mut: menu_state_mut(move |s: &mut S| &mut state_mut(s).menu),
            on_dismiss: Rc::new(on_dismiss),
        }, entries, keys.clone())
    });
    let titles: Vec<_> = titles.into_iter().zip(&enabled).enumerate().map(|(i, ((key, title), &enabled))| {
        let mut st = s.ix().state(&key, enabled);
        st.hovered |= open == Some(i) && !super::interaction::is_shown(&key);
        let d = &t.title_bar.dropdown_style;
        let c = &d.colors;
        let pad = d.metrics.content_padding.start;
        let el = row().key(key.as_str()).role("menuitem").label(title.clone()).focusable(false).disabled(!enabled).preserve_focus_on_press(true)
            .h(d.metrics.min_size.height).pl(pad).pr(pad).center_y().radius(d.metrics.corner_size)
            .fill(st.choose(c.background, c.background_disabled, c.background_focused, c.background_pressed, c.background_hovered, c.background))
            .child(text(title).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)
                // The dropdown's disabled text looks enabled, so a disabled title takes its arrow's colour.
                .color(st.choose(c.content, c.icon_tint_disabled, c.content_focused, c.content_pressed, c.content_hovered, c.content)));
        let el = interactive::<S>(el, key, enabled);
        if !enabled { return el }
        let (click, hover) = (open_menu.clone(), open_menu.clone());
        el.on_press(move |s: &mut S, tx: &mut Tx| click(s, i, tx))
            .chain_on_hover_change(move |s: &mut S, inside, tx| if inside && state(s).open.is_some() { hover(s, i, tx) })
    }).collect();
    let bar = row().role("menubar").center_y().children(titles).children(layer);
    WindowBar { bar, menu }
}

thread_local! {
    /// The popup of the open menu of a [`window_bar`], and the keys of its bar's items. With two
    /// bars, a click that opens a menu of one closes the other's after that.
    static OPEN: std::cell::RefCell<Option<(UiKey, Rc<Vec<UiKey>>)>> = const { std::cell::RefCell::new(None) };
}

/// Whether a menu of a [`window_bar`] is open: a field that loses the focus to it keeps its
/// selection, which the menu's Copy acts on.
pub(crate) fn is_open() -> bool { OPEN.with_borrow(Option::is_some) }

/// The key of the popup of the menu at `i` in the bar keyed `key`.
fn popup_key(key: &UiKey, i: usize) -> UiKey { format!("{key}_{i}_menu").into() }

/// `entries` as a popup menu's, in a menu keyed `key` that can be picked from or not (`enabled`).
fn menu_entries<S: 'static>(entries: Vec<BarEntry<S>>, key: &str, enabled: bool, keys: &mut Keys<S>) -> Vec<MenuEntry<S>> {
    entries.into_iter().enumerate().map(|(i, e)| match e {
        BarEntry::Separator => MenuEntry::Separator,
        BarEntry::Item(i) => {
            let enabled = enabled && i.enabled;
            keys.items.push(i.key.clone());
            // The layout's own letter, as a menu's shortcut goes by.
            let chord = i.shortcut.as_ref().and_then(|k| k.to_string().parse().ok());
            if let Some(chord) = chord && enabled { keys.shortcuts.push((chord, i.action.clone())) }
            let action = i.action;
            MenuEntry::Item(MenuItem::with_tx(i.key, i.title, move |s: &mut S, tx| action(s, tx)).enabled(enabled).checked(i.checked)
                .keycaps(i.shortcut.map(|k| k.menu_keycaps()).or(i.hint.map(|h| vec![h])).unwrap_or_default()))
        }
        BarEntry::Submenu(m) => {
            let (key, enabled) = (format!("{key}_{i}"), enabled && m.enabled);
            keys.items.push(key.clone().into());
            if enabled { keys.submenus.push(key.clone().into()) }
            let entries = menu_entries(m.entries, &key, enabled, keys);
            MenuEntry::Submenu(Submenu::new(key.clone(), format!("{key}_menu"), m.title, entries).enabled(enabled))
        }
    }).collect()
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

    /// macOS gives a menu item's keys to the menu before the window, and keeps those of a disabled item from both.
    #[test]
    fn the_system_menu_leaves_the_windows_shortcuts_to_the_window() {
        let entries = |disabled: bool| {
            let item = |key| BarItem::new(key, key, |_: &mut St| {}).window_shortcut("mod+j".parse().unwrap());
            vec![BarEntry::Item(item("one")), BarEntry::Item(item("off").enabled(!disabled)),
                BarEntry::Item(BarItem::new("own", "own", |_: &mut St| {}).shortcut("mod+k".parse().unwrap()))]
        };
        let shown = |menu| match &looks(vec![menu]).0[0] {
            Look::Menu { enabled, entries, .. } => entries.iter().map(|e| native(e, *enabled, |s: &St| &s.menu_bar))
                .map(|i| (i.key_equivalent_shortcut().map(|k| k.to_string()), i.is_keys_first())).collect::<Vec<_>>(),
            look => panic!("{look:?}"),
        };
        let (j, k) = ("mod+j".parse::<Shortcut>().unwrap().to_string(), "mod+k".parse::<Shortcut>().unwrap().to_string());
        assert_eq!(shown(BarMenu::new("Edit", entries(true))), [(Some(j), true), (None, false), (Some(k.clone()), false)]);
        assert_eq!(shown(BarMenu::new("Edit", entries(false)).enabled(false)), [(None, false), (None, false), (Some(k), false)]);
    }

    /// An app with a bar in its window: a text field, and File, View and a disabled Run menu.
    #[derive(Default)]
    struct Win { ix: crate::ruwel::Ix, bar: MenuBarState<Win>, second: MenuBarState<Win>, field: rune::TextEdit, other: rune::TextEdit, wrap: bool, picked: Vec<&'static str> }
    impl HasIx for Win {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }

    fn win_view(s: &Win, cx: &mut Cx<Win>) -> El {
        let item = |key, title: &'static str| BarItem::new(key, title, move |s: &mut Win| s.picked.push(title));
        let menus = vec![
            BarMenu::new("File", vec![
                BarEntry::Item(item("new", "New").shortcut("mod+k".parse().unwrap())),
                BarEntry::Submenu(BarMenu::new("Recent", vec![BarEntry::Item(item("recent", "ruwel"))])),
                BarEntry::Item(item("save", "Save").shortcut("mod+j".parse().unwrap()).enabled(false)),
            ]),
            BarMenu::new("Run", vec![BarEntry::Item(item("run", "Run").shortcut("mod+u".parse().unwrap()))]).enabled(false),
            BarMenu::new("View", vec![BarEntry::Item(BarItem::new("wrap", "Wrap", |s: &mut Win| s.wrap = !s.wrap).checked(s.wrap))]),
        ];
        let t = &Theme::light();
        let icons = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]);
        let bar = window_bar(cx, s, t, &icons, "bar", |s| &s.bar, |s| &mut s.bar, menus);
        let menus = vec![BarMenu::new("Edit", vec![BarEntry::Item(item("copy", "Copy").shortcut("mod+l".parse().unwrap()))])];
        let second = window_bar(cx, s, t, &icons, "second", |s| &s.second, |s| &mut s.second, menus);
        rune::col().w_full().h_full().child(rune::row().gap(40.0).child(bar.bar).child(second.bar)).child(rune::col().padding(8.0).pt(80.0)
            .child(crate::ruwel::text_field::TextField::<Win>::new("field").on_edit(|s: &mut Win| &mut s.field).view(s, t, &s.field))
            .child(crate::ruwel::text_field::TextField::<Win>::new("other").on_edit(|s: &mut Win| &mut s.other).view(s, t, &s.other)))
            .children(bar.menu).children(second.menu)
    }

    type Rt = rune::Runtime<Win>;
    fn settle(rt: &mut Rt) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn win() -> Rt {
        let mut rt = crate::ruwel::fonts::runtime(Win::default(), win_view, (400.0, 300.0), rune::Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn point(rt: &mut Rt, key: &str) -> (f32, f32) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
        rt.pointer_move(x, y);
        settle(rt);
        (x, y)
    }
    fn click(rt: &mut Rt, key: &str) {
        let (x, y) = point(rt, key);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    fn press(rt: &mut Rt, key: Key, mods: Mods) {
        rt.key(rune::KeyEvent { key: key.clone(), mods });
        rt.key_up(rune::KeyEvent { key, mods });
        settle(rt);
    }
    fn plain(rt: &mut Rt, key: Key) { press(rt, key, Mods::default()) }
    fn command(rt: &mut Rt, c: char) {
        let mac = cfg!(target_os = "macos");
        press(rt, Key::Command(c), Mods { cmd: true, ctrl: !mac, logo: mac, ..Mods::default() })
    }
    /// The field has the focus: what is typed goes in it.
    fn types(rt: &mut Rt) -> bool {
        let before = rt.state.field.text.len();
        plain(rt, Key::Text("x".into()));
        rt.state.field.text.len() == before + 1
    }

    #[test]
    fn a_click_opens_a_menu_of_the_window_bar_and_its_item_runs() {
        let mut rt = win();
        click(&mut rt, "field");
        for c in ["a", "b"] { plain(&mut rt, Key::Text(c.into())) }
        rt.update(|s, _| s.field.set_selection(0, 2));
        settle(&mut rt);
        click(&mut rt, "bar_0");
        assert_eq!(rt.state.bar.open, Some(0));
        assert_eq!(rt.state.ix.popup.as_deref(), Some("bar_0_menu"));
        click(&mut rt, "new");
        assert_eq!((rt.state.picked.as_slice(), rt.state.bar.open, rt.state.ix.popup.clone()), (&["New"][..], None, None));
        assert_eq!(rt.state.field.selected(), "ab", "the field kept its selection");
        plain(&mut rt, Key::Right);
        assert!(types(&mut rt), "the field kept the focus");
        // The check mark follows the state.
        for wrap in [true, false] {
            click(&mut rt, "bar_2");
            assert_eq!(rt.state.bar.open, Some(2));
            click(&mut rt, "wrap");
            assert_eq!(rt.state.wrap, wrap);
        }
    }

    #[test]
    fn a_click_on_the_open_title_or_outside_and_escape_close_the_menu() {
        let mut rt = win();
        for close in [|rt: &mut Rt| click(rt, "bar_0"), |rt: &mut Rt| plain(rt, Key::Escape),
                      |rt: &mut Rt| { rt.pointer_move(390.0, 290.0); rt.pointer_down(390.0, 290.0); rt.pointer_up(390.0, 290.0); settle(rt) }] {
            click(&mut rt, "bar_0");
            assert_eq!(rt.state.bar.open, Some(0));
            close(&mut rt);
            assert_eq!((rt.state.bar.open, rt.state.ix.popup.clone()), (None, None));
        }
    }

    /// A click outside that gives the focus to another field leaves it there, and the first field
    /// loses its selection, whether or not the menu took the focus from it.
    #[test]
    fn a_click_on_another_field_keeps_the_focus_there() {
        for hover in [false, true] {
            let mut rt = win();
            rt.update(|s, _| { s.field.insert("ab"); s.other.insert("cd") });
            click(&mut rt, "field");
            rt.update(|s, _| s.field.set_selection(0, 2));
            settle(&mut rt);
            click(&mut rt, "bar_2");
            if hover { point(&mut rt, "wrap"); }
            assert_eq!(rt.state.field.selected(), "ab", "the menu leaves the selection");
            click(&mut rt, "other");
            assert_eq!(rt.state.bar.open, None);
            assert_eq!(rt.state.field.selected(), "", "hover {hover}");
            assert!(!types(&mut rt));
            assert_eq!(rt.state.other.text.len(), 3);
        }
    }

    /// A menu that took the focus and gave it back to the field leaves nothing behind that a later
    /// menu collapses.
    #[test]
    fn a_second_menu_closed_with_escape_keeps_the_fields_selection() {
        let mut rt = win();
        rt.update(|s, _| s.field.insert("ab"));
        click(&mut rt, "field");
        rt.update(|s, _| s.field.set_selection(0, 2));
        settle(&mut rt);
        for hover in [true, false] {
            click(&mut rt, "bar_2");
            if hover { point(&mut rt, "wrap"); }
            plain(&mut rt, Key::Escape);
            assert_eq!(rt.state.bar.open, None);
            assert_eq!(rt.state.field.selected(), "ab", "hover {hover}");
        }
    }

    #[test]
    fn the_pointer_and_the_arrows_go_from_menu_to_menu() {
        let mut rt = win();
        click(&mut rt, "field");
        point(&mut rt, "bar_2");
        assert_eq!(rt.state.bar.open, None, "the pointer alone opens nothing");
        click(&mut rt, "bar_0");
        point(&mut rt, "new");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("new"));
        point(&mut rt, "bar_1");
        assert_eq!(rt.state.bar.open, Some(0), "a disabled menu doesn't open");
        point(&mut rt, "bar_2");
        assert_eq!((rt.state.bar.open, rt.state.ix.popup.as_deref()), (Some(2), Some("bar_2_menu")));
        assert!(rt.find("new").is_none() && rt.find("wrap").is_some());
        // Past the ends, and over the disabled menu.
        for open in [0, 2, 0] {
            plain(&mut rt, if open == 0 { Key::Right } else { Key::Left });
            assert_eq!(rt.state.bar.open, Some(open));
        }
        // Right opens the submenu of the focused item, and Left closes it, before they leave.
        plain(&mut rt, Key::Down);
        plain(&mut rt, Key::Down);
        plain(&mut rt, Key::Right);
        assert_eq!((rt.state.bar.open, rt.state.bar.menu.path.as_slice()), (Some(0), &[UiKey::from("bar_0_1")][..]));
        plain(&mut rt, Key::Left);
        assert_eq!((rt.state.bar.open, rt.state.bar.menu.path.len()), (Some(0), 0));
        plain(&mut rt, Key::Left);
        assert_eq!(rt.state.bar.open, Some(2));
        plain(&mut rt, Key::Escape);
        assert!(types(&mut rt), "the field has the focus again");
    }

    #[test]
    fn f10_opens_the_first_menu_and_a_shortcut_picks_its_item_from_a_field() {
        let mut rt = win();
        click(&mut rt, "field");
        for c in ['k', 'j', 'u'] { command(&mut rt, c) }
        assert_eq!(rt.state.picked, ["New"], "a disabled item and a disabled menu's run nothing");
        plain(&mut rt, Key::Function(10));
        assert_eq!(rt.state.bar.open, Some(0));
        command(&mut rt, 'k');
        assert_eq!(rt.state.picked, ["New"], "an open menu has the keys");
        plain(&mut rt, Key::Down);
        plain(&mut rt, Key::Enter);
        assert_eq!(rt.state.picked, ["New", "New"]);
    }

    /// The bar's keys go before the focused field and an open modal, and those of the second bar work too.
    #[test]
    fn the_bars_have_their_keys_behind_a_modal() {
        fn view(s: &Win, cx: &mut Cx<Win>) -> El {
            let modal = rune::el().key("modal").size(50.0, 50.0).modal(true, |s: &mut Win| s.picked.push("dismissed"));
            win_view(s, cx).child(modal)
        }
        let mut rt = crate::ruwel::fonts::runtime(Win::default(), view, (400.0, 300.0), rune::Env::new(false, 2.0));
        settle(&mut rt);
        command(&mut rt, 'k');
        assert_eq!(rt.state.picked, ["New"]);
        command(&mut rt, 'l');
        assert_eq!(rt.state.picked, ["New", "Copy"], "the second bar's shortcut");
        plain(&mut rt, Key::Function(10));
        assert_eq!(rt.state.bar.open, Some(0));
    }

    #[test]
    fn return_runs_an_item_of_a_submenu_after_the_arrows_changed_menu() {
        let mut rt = win();
        click(&mut rt, "field");
        for changes in [0, 2] {
            plain(&mut rt, Key::Function(10));
            for _ in 0..changes { plain(&mut rt, Key::Right) }
            assert_eq!(rt.state.bar.open, Some(0));
            plain(&mut rt, Key::Down);
            plain(&mut rt, Key::Down);
            plain(&mut rt, Key::Right);
            plain(&mut rt, Key::Down);
            assert_eq!((rt.state.bar.menu.path.len(), rt.state.ix.focused.as_deref()), (1, Some("recent")), "after {changes} changes");
            plain(&mut rt, Key::Enter);
            assert_eq!((std::mem::take(&mut rt.state.picked), rt.state.bar.open), (vec!["ruwel"], None), "after {changes} changes");
        }
    }

    /// The open title and the hovered one look like the title bar's dropdown under the pointer.
    #[test]
    fn a_title_has_the_colours_of_the_title_bar() {
        let mut rt = win();
        let d = Theme::light().title_bar.dropdown_style;
        let fill = |rt: &Rt, key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().fill;
        assert_eq!(fill(&rt, "bar_0"), d.colors.background);
        point(&mut rt, "bar_0");
        assert_eq!(fill(&rt, "bar_0"), d.colors.background_hovered);
        click(&mut rt, "bar_0");
        point(&mut rt, "new");
        assert_eq!(fill(&rt, "bar_0"), d.colors.background_hovered, "while its menu is open");
    }

    #[test]
    fn an_item_shows_its_check_mark_and_its_shortcut() {
        let shortcut: Shortcut = "mod+shift+d".parse().unwrap();
        let item = BarItem::new("dark", "Dark", |_: &mut Win| {}).checked(true).shortcut(shortcut.clone());
        let mut keys = Keys { items: Vec::new(), submenus: Vec::new(), shortcuts: Vec::new() };
        let entries = menu_entries(vec![BarEntry::Item(item)], "bar_0", true, &mut keys);
        let [MenuEntry::Item(item)] = entries.as_slice() else { panic!("one item") };
        assert!(item.checked && item.icon.is_some());
        assert_eq!(item.keybinding, shortcut.menu_keycaps());
    }

    /// Without the pointer passing over it first, as on a touch screen, a press on another title
    /// opens that menu, and the one that closes leaves it open.
    #[test]
    fn a_press_on_another_title_opens_its_menu() {
        let mut rt = win();
        click(&mut rt, "bar_0");
        let (x, y) = rt.find("bar_2").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!((rt.state.bar.open, rt.state.ix.popup.as_deref()), (Some(2), Some("bar_2_menu")));
    }

    /// The bar that closes, after the other has opened, leaves the field's selection to the one
    /// that is open.
    #[test]
    fn a_menu_of_another_bar_keeps_the_fields_selection() {
        let mut rt = win();
        rt.update(|s, _| s.field.insert("ab"));
        click(&mut rt, "field");
        rt.update(|s, _| s.field.set_selection(0, 2));
        settle(&mut rt);
        click(&mut rt, "bar_0");
        click(&mut rt, "second_0");
        assert_eq!((rt.state.bar.open, rt.state.second.open), (None, Some(0)));
        point(&mut rt, "copy");
        assert_eq!(rt.state.field.selected(), "ab");
        click(&mut rt, "copy");
        assert_eq!((rt.state.picked.as_slice(), rt.state.second.open), (&["Copy"][..], None));
        assert!(!is_open());
    }

    /// A menu of another bar takes the place of one whose item has the focus: closing it gives the
    /// focus back to the field, not to the item, which went.
    #[test]
    fn a_menu_of_another_bar_gives_the_focus_back_to_the_field() {
        let mut rt = win();
        click(&mut rt, "field");
        click(&mut rt, "bar_0");
        plain(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("new"));
        click(&mut rt, "second_0");
        assert_eq!((rt.state.bar.open, rt.state.second.open), (None, Some(0)));
        plain(&mut rt, Key::Escape);
        assert_eq!((rt.state.second.open, rt.state.ix.popup.clone()), (None, None));
        assert!(types(&mut rt), "the field has the focus again");
    }
}
