//! Jewel's `PopupMenu` (J `Menu.kt`), in-window as Jewel draws its popups by default, on Ruwel's
//! popup layer (`ruwel::popup`): a focusable `PopupContainer` placed by
//! `AnchorVerticalMenuPositionProvider`, holding the menu's items (#256).
//!
//! The menu and its opener are two elements, as with every Ruwel popup: the opener goes where it
//! sits and hands the keys to the menu while it is open ([`menu_opener`]), and [`popup_menu`], while
//! the menu is open, goes at the window root after everything it covers. The app keeps whether the
//! menu is open; `on_dismiss` closes it and calls `popup::closed`.
//!
//! What the menu does, from Jewel, and as the headless oracle measures it where Jewel leaves it to
//! Compose (scenarios `popup_menus/`):
//! - An item is `MenuItemLayout` (1126-1176): at least `min_height` tall, an icon column when any
//!   item has an icon, the text, and a keybinding column when any item has one, its parts joined
//!   with nothing on macOS (951-956). Its background is a rounded rectangle inset by `outer_padding`
//!   (1178-1194), and its colours come from `MenuItemColors` by state: disabled, then pressed,
//!   hovered, focused, normal. Every item is as wide as the widest (`useIntrinsicWidth`).
//! - A separator is a `Divider` in a box `separator_height` tall (888-898). It takes no focus.
//! - The menu opens with no item focused, unless one is selected: that one takes the focus
//!   (1014-1016).
//! - Down and Tab move the focus to the next item, Up and Shift-Tab to the previous one, past the
//!   separators and the disabled items, and round from the last to the first and back. With no item
//!   focused, Down goes to the first and Up to the last. Home and End do nothing (Popup.kt:492-530,
//!   and Compose's one-dimensional focus search, as measured).
//! - Hovering an enabled item focuses it (991-995), unless a press is held. Hovering a disabled one
//!   leaves the focus where it is. The pointer leaving the items, onto the menu's padding or out of
//!   the menu, clears the focus (519): the opener has it again, and Down starts from the first item.
//! - A click, or Space or Enter on the focused item, runs its `on_click` and closes the menu
//!   (`closeAll(force = true)`, 1005-1008). A press dragged off the item clicks nothing. A disabled
//!   item takes no click, and a press on it leaves the menu open.
//!
//!
//! Submenus (`MenuScope.submenu`, `MenuSubmenuItem` 1051-1124, `Submenu` 1207-1249):
//! - A submenu item shows a chevron at its end. Hovering it, with no press held, opens its submenu
//!   and focuses it; hovering another item of its menu closes it (582, 567). A click on it opens it
//!   and never closes it (1076-1081, Jewel 0.43), and so do Enter and Space. Right on it opens it (1082-1089). The item
//!   keeps its focus look while its submenu is open, as its menu's layer keeps its focus (1069).
//! - A submenu is a focusable popup of its own beside its item, placed by
//!   `AnchorHorizontalMenuPositionProvider` (`menu_position`), 7 pt up and 2 pt past the item's end unless the
//!   start has more room. It doesn't consume the pointer outside it (1235): a press on the menu under
//!   it reaches that menu, and closes the submenus over the level it lands on, unless it lands on
//!   the item whose submenu is open, which leaves it open. Like Left, that press gives the focus back
//!   to the item whose submenu closed (scenario `press_separator`). Where a submenu covers the menu
//!   under it, as when it fits on neither side and is moved inside the window, it alone takes the
//!   pointer, so the items it covers aren't hovered (scenario `popup_submenus_narrow/covered`).
//! - The keys go to the last submenu opened, as Compose gives them to the topmost focusable layer:
//!   Down, Up and Tab move the focus among its items, and from none to its first or last; Left
//!   closes it and gives the focus back to its item (Popup.kt:518-526); Escape closes every level.
//! - Each level keeps its own focus, as each popup has its own focus owner in Compose. Hovering the
//!   item whose submenu is open leaves the focus in that submenu, so Enter then clicks the
//!   submenu's focused item; if a nested submenu was open, it closes and its item has the focus
//!   again (headless oracle, scenario `hover_parent`).
//!   Enter and Space on an item of a menu under an open submenu do nothing.
//! - The pointer leaving a submenu's items, while no submenu of its own is open, gives the focus back
//!   to its item.
//!
//! The app keeps which submenus are open in a [`MenuState`]: the keys of their items, outermost
//! first.
//!
//! Closing, with the input mode `on_dismiss` hears ([`InputMode`]):
//! - A press outside every level, of any button, closes the menu and goes no further. Each open
//!   level hears it as a press outside, so `on_dismiss` hears it once per level, in `Touch`
//!   (MenuController.kt:86-93, 1230, as measured).
//! - A press inside a level, outside the submenus over it, closes those submenus only, and their
//!   item has the focus again: an unforced `Touch` dismissal stops at the menu the pointer is over.
//! - Escape closes every level, once, in `Keyboard` (Popup.kt:513-517). An item activated closes
//!   every level, once, in the mode of the last input: `Touch` after a press, `Keyboard` after the
//!   arrows, Tab or Escape (`closeAll(inputMode, force = true)`, 1005-1008).
//! - The window going inactive leaves the menu open, as Compose's in-window popup stays.
//! - The control that opened the menu has the focus again (`popup::closed`).
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
use super::activation::activation_key_down;
use super::interaction::{focus_change, in_popup_scope, track_hover, track_press};
use super::menu_position::{AnchorHorizontalMenuPositionProvider, AnchorVerticalMenuPositionProvider, HorizontalAlignment, Margin, VerticalAlignment};
use super::popup::{self, KeyHandler, PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties};
use super::theme::menu::MenuStyle;
use super::{ChainHandlers, ComponentState, HasIx, Icons, Theme, UiKey};
use super::icons::{BlendMode, IconKey, IconLayout, Tint};
use rune::{Cx, El, Key, KeyEvent, Tx, col, el, row, text};
use std::rc::Rc;

/// What closes the menu: `MenuProps::on_dismiss`, Jewel's `onDismissRequest`, with the input mode
/// of the dismissal.
pub type Dismiss<S> = Rc<dyn Fn(&mut S, InputMode, &mut Tx)>;

/// What an item does when it is activated.
type Action<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// Compose's `InputMode`, as Jewel's menus report it to `onDismissRequest`: `Keyboard` after the
/// arrows, Tab or Escape, `Touch` after a press. Hovering changes nothing, and neither do Enter and
/// Space (as measured).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode { #[default] Touch, Keyboard }

impl std::fmt::Display for InputMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(match self { InputMode::Touch => "Touch", InputMode::Keyboard => "Keyboard" }) }
}

/// One of `MenuScope`'s entries.
pub enum MenuEntry<S> {
    /// `selectableItem`.
    Item(MenuItem<S>),
    /// `submenu`.
    Submenu(Submenu<S>),
    /// `passiveItem`: content that takes no part in the menu's focus or clicks, such as a header.
    Passive(Rc<dyn Fn() -> El>),
    /// `separator()`.
    Separator,
}

/// `MenuScope.selectableItem(selected, iconKey, keybinding, onClick, enabled, content)`, with its
/// text as the content. `key` names the item in the accessibility tree and for focus.
pub struct MenuItem<S> {
    pub key: UiKey,
    pub text: super::Label,
    pub icon: Option<IconKey>,
    /// The keybinding's parts, such as `["⌘", "X"]`.
    pub keybinding: Vec<super::Label>,
    pub enabled: bool,
    /// Whether the item is selected: it takes the focus when the menu opens (1014-1016).
    pub selected: bool,
    /// Whether the item has a check mark, in the place of its icon. Jewel's items have none: a
    /// menu bar's do ([`super::menu_bar`]).
    pub checked: bool,
    /// What a click, Enter or Space on the item does, before the menu closes.
    pub on_click: Action<S>,
    caller: &'static std::panic::Location<'static>,
}

impl<S: 'static> MenuItem<S> {
    /// An enabled item with no icon and no keybinding.
    #[track_caller]
    pub fn new(key: impl Into<UiKey>, text: impl Into<super::Label>, on_click: impl Fn(&mut S) + 'static) -> MenuItem<S> {
        let caller = std::panic::Location::caller();
        MenuItem {
            key: key.into(),
            text: text.into(),
            icon: None,
            keybinding: Vec::new(),
            checked: false,
            enabled: true,
            selected: false,
            on_click: Rc::new(move |s: &mut S, _: &mut Tx| on_click(s)),
            caller,
        }
    }
    /// [`MenuItem::new`] with an action that takes the transaction, for the clipboard, and may
    /// capture what it acts on, such as a text field's `TextEdit` accessor.
    #[track_caller]
    pub fn with_tx(key: impl Into<UiKey>, text: impl Into<super::Label>, on_click: impl Fn(&mut S, &mut Tx) + 'static) -> MenuItem<S> {
        MenuItem {
            key: key.into(),
            text: text.into(),
            icon: None,
            keybinding: Vec::new(),
            checked: false,
            enabled: true,
            selected: false,
            on_click: Rc::new(on_click),
            caller: std::panic::Location::caller(),
        }
    }
    pub fn icon(self, icon: IconKey) -> Self { MenuItem { icon: Some(icon), ..self } }
    pub fn keybinding(self, parts: &'static [&'static str]) -> Self { MenuItem { keybinding: parts.iter().map(|p| (*p).into()).collect(), ..self } }
    /// [`MenuItem::keybinding`] with parts known at run time, such as a shortcut's keycaps.
    pub fn keycaps(self, parts: Vec<String>) -> Self { MenuItem { keybinding: parts.into_iter().map(Into::into).collect(), ..self } }
    pub fn checked(self, checked: bool) -> Self { MenuItem { checked, icon: if checked { Some(super::icons::AllIconsKeys::Actions::Checked) } else { self.icon }, ..self } }
    pub fn enabled(self, enabled: bool) -> Self { MenuItem { enabled, ..self } }
    pub fn selected(self, selected: bool) -> Self { MenuItem { selected, ..self } }
}

/// `MenuScope.submenu(enabled, iconKey, submenu, content)`, with its text as the content. `key`
/// names the item, and `popup_key` the submenu's popup, in the accessibility tree.
pub struct Submenu<S> {
    pub key: UiKey,
    pub popup_key: UiKey,
    pub text: super::Label,
    pub icon: Option<IconKey>,
    pub enabled: bool,
    pub entries: Vec<MenuEntry<S>>,
    caller: &'static std::panic::Location<'static>,
}

impl<S> Submenu<S> {
    /// An enabled submenu item with no icon.
    #[track_caller]
    pub fn new(key: impl Into<UiKey>, popup_key: impl Into<UiKey>, text: impl Into<super::Label>, entries: Vec<MenuEntry<S>>) -> Submenu<S> {
        Submenu {
            key: key.into(),
            popup_key: popup_key.into(),
            text: text.into(),
            icon: None,
            enabled: true,
            entries,
            caller: std::panic::Location::caller(),
        }
    }
    pub fn icon(self, icon: IconKey) -> Self { Submenu { icon: Some(icon), ..self } }
    pub fn enabled(self, enabled: bool) -> Self { Submenu { enabled, ..self } }
}

/// What the menu keeps while it is open, which the app holds: which submenus are open, the keys of
/// their items, outermost first, as Jewel's `MenuContent` remembers each level's
/// `selectedSubMenu`; and the input mode, as Compose's `InputModeManager` keeps it for the window.
/// The mode starts as `Keyboard` when Space or Enter on the opener opens the menu, and as `Touch`
/// when a press does: Ruwel follows it while the menu is open only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub path: Vec<UiKey>,
    pub input_mode: InputMode,
    /// The item the pointer last entered where no submenu over its level covers it.
    hover: Option<UiKey>,
    /// The item an arrow or Tab last moved the focus to, until it hears of its focus: Rune routes
    /// the keys of one frame before it moves the focus, so a second repeat of a held arrow in the
    /// same frame moves on from here.
    moving: Option<UiKey>,
    /// Whether the opener showed its focus ring when the menu opened: a key opened it with the
    /// ring showing. Compose keeps a control's focus look from how it got the focus, so the opener
    /// keeps it while the menu is open and has it again after.
    opener_ring: bool,
    /// The input mode of each open submenu, by its item, as `path` holds them: each of Jewel's
    /// native popups is a Compose scene of its own, whose mode starts as `Keyboard` and turns to
    /// `Touch` only on a press inside it (docs/NATIVE_POPUPS.md). `input_mode` is the menu's own.
    submenu_modes: Vec<(UiKey, InputMode)>,
}

impl MenuState {
    /// The input mode of the level at `depth`: the menu at 0, then each open submenu. A submenu
    /// with no mode of its own yet is in `Keyboard`, as it opens.
    fn mode_at(&self, depth: usize) -> InputMode {
        if depth == 0 { return self.input_mode }
        let open = self.path.iter().zip(&self.submenu_modes).take_while(|(p, (k, _))| *p == k).count();
        if depth <= open { self.submenu_modes[depth - 1].1 } else { InputMode::Keyboard }
    }

    /// Sets the input mode of the level at `depth`, as [`MenuState::mode_at`] reads it.
    fn set_mode(&mut self, depth: usize, mode: InputMode) {
        if depth == 0 { self.input_mode = mode; return }
        self.sync_modes();
        if let Some(m) = self.submenu_modes.get_mut(depth - 1) { m.1 = mode }
    }

    /// Keeps a mode for each open submenu only: one that closed drops its mode, and one that opens
    /// starts in `Keyboard`. Called after each change of `path`.
    fn sync_modes(&mut self) {
        let open = self.path.iter().zip(&self.submenu_modes).take_while(|(p, (k, _))| *p == k).count();
        self.submenu_modes.truncate(open);
        let more: Vec<_> = self.path[open..].iter().map(|k| (k.clone(), InputMode::Keyboard)).collect();
        self.submenu_modes.extend(more);
    }

    /// Whether the opener showed its focus ring when the menu opened, which it keeps while the
    /// menu is open, as Compose keeps the focus behind its popups.
    pub fn opener_ring(&self) -> bool { self.opener_ring }
}

/// A keybinding hint's text style: `style`, with Inter named rather than given as the sans family.
/// Rune 3c430c61 draws keyboard symbols such as `⌘` in a sans text with the system's UI symbol
/// face (its #4822), whose `⌘` is narrower than Inter's. Jewel draws Inter's own `⌘`, so "⌘C" at
/// Inter 13 is 22.51 points in CoreText. Rune keeps a named family's own glyphs.
fn hint_style(style: rune::TextStyle) -> rune::TextStyle {
    let family = match style.family { rune::Family::Sans => rune::Family::Named(super::fonts::FAMILIES.0), other => other };
    rune::TextStyle { family, ..style }
}

/// The keybinding as the item shows it: on macOS Jewel joins its parts with nothing, elsewhere
/// with `+` (951-956). Ruwel follows the platform it runs on, as Jewel's `hostOs` does.
fn keybinding_hint<P: std::borrow::Borrow<str>>(parts: &[P]) -> String { parts.join(if cfg!(target_os = "macos") { "" } else { "+" }) }

/// How a menu reads its state in the app: a `fn`, or a closure that captures what it needs, such as
/// the row the menu's opener is in (#442). It is `Copy`, as a `fn` is.
pub trait MenuStateRef<S>: Fn(&S) -> &MenuState + Copy + 'static {}
impl<S, F: Fn(&S) -> &MenuState + Copy + 'static> MenuStateRef<S> for F {}

/// How a menu changes its state in the app, as [`MenuStateRef`] reads it.
pub trait MenuStateMut<S>: Fn(&mut S) -> &mut MenuState + Copy + 'static {}
impl<S, F: Fn(&mut S) -> &mut MenuState + Copy + 'static> MenuStateMut<S> for F {}

/// `f`, as a [`MenuProps::state`] that captures what it needs, such as a row's index:
/// `state: menu_state(move |s: &App| &s.rows[i].menu)`. A closure in a struct literal has no
/// signature to take its lifetimes from; this gives it one.
pub fn menu_state<S, F: Fn(&S) -> &MenuState + Copy + 'static>(f: F) -> F { f }
/// [`menu_state`] for [`MenuProps::state_mut`].
pub fn menu_state_mut<S, F: Fn(&mut S) -> &mut MenuState + Copy + 'static>(f: F) -> F { f }

/// A menu: its key (the popup's), the key of the element it is anchored to, its horizontal
/// alignment on that anchor, the key of its container if it has one (a test tag in the `modifier`
/// Jewel's `PopupMenu` takes), where the app keeps its [`MenuState`], and what closes it.
/// `on_dismiss` runs on Escape, on a press outside, and after an item's `on_click`, with the input
/// mode: it closes the menu and calls `popup::closed`. The menu clears its `MenuState` first. As in
/// Jewel, a press outside calls it once for each level open (the menu and each submenu).
///
/// `anchor` is also the opener: the control whose keys `menu_opener` forwards, and which has the
/// focus again after the menu closes, with the focus ring it had when the menu opened. A menu
/// anchored to something other than its opener would give the focus to the anchor.
pub struct MenuProps<S, A = fn(&S) -> &MenuState, M = fn(&mut S) -> &mut MenuState> {
    pub key: UiKey,
    pub anchor: UiKey,
    pub alignment: HorizontalAlignment,
    /// Whether the anchor takes the focus again as the menu closes, as an opener does. A context
    /// menu's anchor is its area, which never had it: there `popup::closed` gives the focus back to
    /// the control that had it as the menu opened, or leaves it nowhere, as Jewel's (#299).
    pub focus_anchor_on_close: bool,
    pub container_key: Option<UiKey>,
    /// Where the menu keeps its state: `fn`s, or closures that capture what they need.
    pub state: A,
    pub state_mut: M,
    pub on_dismiss: Dismiss<S>,
}
impl<S, A: Copy, M: Copy> Clone for MenuProps<S, A, M> {
    fn clone(&self) -> Self {
        MenuProps { key: self.key.clone(), anchor: self.anchor.clone(), alignment: self.alignment, focus_anchor_on_close: self.focus_anchor_on_close, container_key: self.container_key.clone(), state: self.state,
                    state_mut: self.state_mut, on_dismiss: self.on_dismiss.clone() }
    }
}

/// `closeAll(mode, force = true)`: the menu and every submenu close, and `on_dismiss` hears it once.
fn close_all<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(p: &MenuProps<S, A, M>) -> Dismiss<S> {
    let (state_mut, dismiss) = (p.state_mut, p.on_dismiss.clone());
    let (key, anchor, focus_anchor) = (p.key.clone(), p.anchor.clone(), p.focus_anchor_on_close);
    Rc::new(move |s: &mut S, mode: InputMode, tx: &mut Tx| {
        let ring = state_mut(s).opener_ring;
        *state_mut(s) = MenuState::default();
        popup::close_under(s, &key, |s, tx| dismiss(s, mode, tx), tx);
        if focus_anchor { give_focus_back(&anchor, ring, tx) }
    })
}

/// Gives the focus back to the opener `anchor` after the menu closed, with the ring it had when the
/// menu opened. It comes after the app's `on_dismiss`, whose `popup::closed` focuses the opener
/// with no ring, so it wins. Only for a menu with `focus_anchor_on_close`.
fn give_focus_back(anchor: &UiKey, ring: bool, tx: &mut Tx) {
    tx.focus(anchor.as_str(), ring);
}

/// A press outside every level: each open level's popup hears it as a press outside, and passes it
/// on to its menu's `closeAll(Touch, force = false)` and so to the menu's `onDismissRequest`
/// (1230, MenuController.kt:86-93), and the menu's own popup hears it too, so `on_dismiss` hears it
/// once for each level open, as measured. An unforced `Touch` dismissal is ignored while its menu is
/// hovered, which a press outside every level never is: a press inside a level closes the submenus
/// over it only (`menu_level`'s `press`).
///
/// The menu is a native popup, which closes after the click outside has reached what it landed on
/// (`popup::popup_layer`). A click that focused a control behind the menu leaves the focus there, as
/// on Jewel's screen: the anchor takes the focus back only from the menu's items, or from nothing.
fn close_on_press_outside<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(p: &MenuProps<S, A, M>, tree: &[MenuEntry<S>]) -> Action<S> {
    let (state, state_mut, dismiss, anchor, focus_anchor) = (p.state, p.state_mut, p.on_dismiss.clone(), p.anchor.clone(), p.focus_anchor_on_close);
    let items = Rc::new(all_item_keys(tree));
    Rc::new(move |s: &mut S, tx: &mut Tx| {
        let levels = state(s).path.len() + 1;
        let ring = state(s).opener_ring;
        let focus_in_menu = s.ix().focused.as_ref().is_none_or(|f| *f == anchor || items.contains(f));
        // An app switch closes every level in `Keyboard`, as Jewel's JDialogRenderer calls each
        // popup's `onDismissRequest(Keyboard)` then (#623); a press outside does it in `Touch`.
        let mode = if super::popup::dismissing_for_app_switch() { InputMode::Keyboard } else { InputMode::Touch };
        *state_mut(s) = MenuState::default();
        for _ in 0..levels { dismiss(s, mode, tx) }
        if focus_anchor && focus_in_menu { give_focus_back(&anchor, ring, tx) }
    })
}

/// The keys of every item and submenu item of `entries`, at every level.
fn all_item_keys<S>(entries: &[MenuEntry<S>]) -> Vec<UiKey> {
    entries.iter().flat_map(|e| match e {
        MenuEntry::Item(i) => vec![i.key.clone()],
        MenuEntry::Submenu(m) => std::iter::once(m.key.clone()).chain(all_item_keys(&m.entries)).collect(),
        _ => vec![],
    }).collect()
}

/// The entries of the level that `path` opens: the menu's own for an empty path.
fn level<'a, S>(entries: &'a [MenuEntry<S>], path: &[UiKey]) -> Option<&'a [MenuEntry<S>]> {
    let mut at = entries;
    for k in path { at = &submenu_in(at, k)?.entries; }
    Some(at)
}

/// The submenu item keyed `key` among `entries`.
fn submenu_in<'a, S>(entries: &'a [MenuEntry<S>], key: &str) -> Option<&'a Submenu<S>> {
    entries.iter().find_map(|e| match e { MenuEntry::Submenu(m) if m.key == key => Some(m), _ => None })
}

/// The keys of the items that take the focus, in order: the enabled ones, submenu items too.
fn focusable_keys<S>(entries: &[MenuEntry<S>]) -> Vec<UiKey> {
    entries.iter().filter_map(|e| match e {
        MenuEntry::Item(i) if i.enabled => Some(i.key.clone()),
        MenuEntry::Submenu(m) if m.enabled => Some(m.key.clone()),
        _ => None,
    }).collect()
}

/// The depth of the open level whose items hold `key`, if any.
fn depth_of<S>(tree: &[MenuEntry<S>], path: &[UiKey], key: &str) -> Option<usize> {
    (0..=path.len()).find(|&d| level(tree, &path[..d]).is_some_and(|l| focusable_keys(l).iter().any(|k| k == key)))
}

/// Moves the focus one item on (`forward`) or back, round the ends, from the focused item, or from
/// none to the first or the last. The focused item is the one the focus is moving to, if a key
/// earlier in this frame moved it.
fn move_focus<S: HasIx>(s: &mut S, state_mut: impl MenuStateMut<S>, keys: &[UiKey], forward: bool, tx: &mut Tx) {
    if keys.is_empty() { return }
    let moving = state_mut(s).moving.clone();
    let behind = s.ix().focused.clone();
    let focused = moving.or(behind);
    let at = focused.and_then(|f| keys.iter().position(|k| *k == f));
    let n = keys.len();
    let next = match (at, forward) {
        (None, true) => 0,
        (None, false) => n - 1,
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
    };
    tx.instant();
    state_mut(s).moving = Some(keys[next].clone());
    tx.focus(keys[next].as_str(), false);
}

/// The menu's key handler (`handlePopupMenuOnKeyEvent`, and a submenu item's Right), for the last
/// level opened, which takes the keys: Down, Up, Tab and Shift-Tab move the focus among its items;
/// Right on a submenu item opens its submenu; Left closes a submenu and gives the focus back to its
/// item; Escape closes every level. The arrows, Tab and Escape put the input mode to `Keyboard`.
fn on_key<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(tree: Rc<Vec<MenuEntry<S>>>, p: &MenuProps<S, A, M>) -> impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + use<S, A, M> {
    let (state, state_mut, close_all) = (p.state, p.state_mut, close_all(p));
    move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
        let path = state(s).path.clone();
        let Some(entries) = level(&tree, &path) else { return false };
        let keys = focusable_keys(entries);
        if matches!(k.key, Key::Down | Key::Up | Key::Tab | Key::Left | Key::Escape) { state_mut(s).set_mode(path.len(), InputMode::Keyboard) }
        match k.key {
            Key::Down => { move_focus(s, state_mut, &keys, true, tx); true }
            Key::Up => { move_focus(s, state_mut, &keys, false, tx); true }
            Key::Tab => { move_focus(s, state_mut, &keys, !k.mods.shift, tx); true }
            Key::Escape => { tx.instant(); close_all(s, InputMode::Keyboard, tx); true }
            Key::Right => match s.ix().focused.as_deref().and_then(|f| submenu_in(entries, f)) {
                Some(m) if m.enabled => { tx.instant(); let st = state_mut(s); st.path.push(m.key.clone()); st.sync_modes(); true }
                _ => false,
            },
            Key::Left => match path.last() {
                Some(item) => { tx.instant(); let item = item.clone(); let st = state_mut(s); st.path.pop(); st.sync_modes(); tx.focus(item.as_str(), false); true }
                None => false,
            },
            _ => false,
        }
    }
}

fn handlers<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(p: &MenuProps<S, A, M>, tree: Rc<Vec<MenuEntry<S>>>) -> PopupHandlers<S> {
    let outside = close_on_press_outside(p, &tree);
    PopupHandlers::dismiss(move |s: &mut S, tx| outside(s, tx)).key(on_key(tree, p))
}

/// `el`, the enabled control keyed `key` that opens the menu `entries` builds: while `open(s)` holds,
/// its keys go to the menu; otherwise Space and Enter press it, as a button's do. The menu starts in
/// the `Keyboard` input mode however it opens, as Jewel's native popup does, and turns to `Touch` on
/// a press inside it.
pub fn menu_opener<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(el: El, key: impl Into<UiKey>, open: impl Fn(&S) -> bool + 'static, p: &MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>) -> El {
    let key: UiKey = key.into();
    let activate_key = key.clone();
    menu_opener_with(el, key, open, p, entries, move |s: &mut S, k, tx| activation_key_down(s, &activate_key, k, tx))
}

/// [`menu_opener`] whose keys, while the menu is closed, go to `closed`, as a split button's Down
/// opens its menu and its Space and Enter click it. A key `closed` takes starts the menu in the
/// `Keyboard` input mode, if it opens it.
pub fn menu_opener_with<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(el: El, key: impl Into<UiKey>, open: impl Fn(&S) -> bool + 'static, p: &MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>,
                                  closed: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> El {
    let key: UiKey = key.into();
    let handlers = handlers(p, Rc::new(entries));
    let state_mut = p.state_mut;
    // The menu is a native popup, a Compose scene of its own in Jewel, whose input mode starts as
    // `Keyboard` and turns to `Touch` only on a press inside it (docs/NATIVE_POPUPS.md, measured
    // on screen): a press on the opener leaves the menu it opens in `Keyboard`. The opener's press
    // tracking (`interactive`) is this handler's own `track_press`.
    el.on_drag(move |s: &mut S, d, tx| {
        if d.phase == rune::Phase::Down {
            let st = state_mut(s);
            st.input_mode = InputMode::Keyboard;
            st.opener_ring = false;
        }
        track_press(s, &key, d, tx)
    })
    .on_key(move |s: &mut S, k, tx| {
        if open(s) { return popup::forward_keys(s, k, tx, PopupProperties::FOCUSABLE, &handlers) }
        let took = closed(s, k, tx);
        if took {
            let st = state_mut(s);
            st.input_mode = InputMode::Keyboard;
            // The ring the opener shows as the key goes down: a key that opens it keeps it.
            st.opener_ring = tx.focus_visible();
        }
        took
    })
}

/// A submenu's popup: focusable, and leaving the pointer outside it to what is under it (1235).
const SUBMENU: PopupProperties = PopupProperties { consume_pointer_input_outside: false, ..PopupProperties::FOCUSABLE };

/// The menu, and its open submenus over it, to attach at the window root after everything they
/// cover while the menu is open.
pub fn popup_menu<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>) -> El {
    popup_menu_at_least(cx, s, t, icons, p, entries, 0.0)
}

/// [`popup_menu`] whose menu is at least `min_width` wide, as a split button's is at least as wide
/// as the button (`Modifier.widthIn(min = buttonWidth)`). The submenus keep their own width.
pub fn popup_menu_at_least<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>,
                                     min_width: f32) -> El {
    let root = below_anchor(cx, t, &p);
    popup_menu_placed(cx, s, t, icons, p, entries, min_width, root)
}

/// Places the menu of `p` below its anchor.
fn below_anchor<S: 'static, A, M>(cx: &Cx<S>, t: &Theme, p: &MenuProps<S, A, M>) -> Rc<dyn PopupPositionProvider> {
    let m = &t.popup_container.metrics;
    let margin = Margin { start: m.menu_margin.start, top: m.menu_margin.top, end: m.menu_margin.end, bottom: m.menu_margin.bottom };
    Rc::new(AnchorVerticalMenuPositionProvider { offset: (m.offset.x, m.offset.y), margin, alignment: p.alignment, scale: cx.env().scale })
}

/// [`popup_menu`] of a menu bar: `first` gets each key before the menu and its submenus do.
pub(crate) fn popup_menu_of_bar<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>,
                                     first: KeyHandler<S>) -> El {
    let root = below_anchor(cx, t, &p);
    menu_levels(cx, s, t, icons, p, entries, 0.0, root, Some(first))
}

/// [`popup_menu_at_least`] whose menu `root` places on its anchor, as a context menu goes at the
/// press point (`ruwel::context_menu`). The submenus go beside their items as always.
#[allow(clippy::too_many_arguments)]
pub fn popup_menu_placed<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>,
                                   min_width: f32, root: Rc<dyn PopupPositionProvider>) -> El {
    menu_levels(cx, s, t, icons, p, entries, min_width, root, None)
}

/// The menu and its open submenus. `first`, if any, gets each key before them.
#[allow(clippy::too_many_arguments)]
fn menu_levels<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S, A, M>, entries: Vec<MenuEntry<S>>,
                                   min_width: f32, root: Rc<dyn PopupPositionProvider>, first: Option<KeyHandler<S>>) -> El {
    let tree = Rc::new(entries);
    let m = &t.popup_container.metrics;
    let margin = Margin { start: m.menu_margin.start, top: m.menu_margin.top, end: m.menu_margin.end, bottom: m.menu_margin.bottom };
    let scale = cx.env().scale;
    let mut layers = vec![menu_level(cx, s, t, icons, &p, &tree, 0, p.key.clone(), p.container_key.clone(), PopupProperties::FOCUSABLE,
        PopupPlacement::Provider { anchor: p.anchor.clone(), provider: root }, min_width, first.clone())];
    let path = (p.state)(s).path.clone();
    let offset = &t.menu.metrics.submenu_metrics.offset;
    for (depth, item) in path.iter().enumerate() {
        let Some(sub) = level(&tree, &path[..depth]).and_then(|l| submenu_in(l, item)) else { break };
        let provider = Rc::new(AnchorHorizontalMenuPositionProvider { offset: (offset.x, offset.y), margin, alignment: VerticalAlignment::TOP, scale });
        layers.push(menu_level(cx, s, t, icons, &p, &tree, depth + 1, sub.popup_key.clone(), None, SUBMENU,
            PopupPlacement::Provider { anchor: item.clone(), provider }, 0.0, first.clone()));
    }
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).children(layers)
}

thread_local! {
    /// The icons of a [`MenuButton`] that was given none: the embedded icons (and natively the JAR).
    /// Natively they are decoded as they are drawn ([`Icons::blocking`]), so a submenu's chevron and
    /// the items' icons show in the first frame. Nothing wakes the window for them or advances their
    /// clock: an animated icon stays on its first frame, and on the web, where a draw cannot wait
    /// for its icon (`Image::wait`), an icon shows only in a frame drawn after it was decoded. An app
    /// with animated icons, or on the web, passes its own [`Icons`] with [`MenuButton::icons`].
    static DEFAULT_ICONS: Icons = default_icons();
}

/// [`DEFAULT_ICONS`]: blocking natively only, as [`Icons::blocking`] is.
fn default_icons() -> Icons {
    let icons = Icons::new(std::sync::Arc::new(|| {}));
    #[cfg(not(target_arch = "wasm32"))]
    let icons = icons.blocking();
    icons
}

/// What a [`MenuButton`] keeps in the app's state: whether its menu is open, and the menu's
/// [`MenuState`] (its open submenus and input mode). One field of this type is all the state a menu
/// button needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuButtonState {
    pub open: bool,
    pub menu: MenuState,
}

/// A button that opens a popup menu below it, in one call: the button, its click that opens the
/// menu (`popup::opened`), the opener that hands the keys to the menu ([`menu_opener`]), the menu's
/// [`MenuProps`] with an `on_dismiss` that closes it (`popup::closed`), and the menu itself
/// ([`popup_menu`]), all from one description and one [`MenuButtonState`] in the app.
///
/// ```ignore
/// let easel = MenuButton::new("menubar.easel", "Easel", |s: &App| &s.easel_menu, |s: &mut App| &mut s.easel_menu)
///     .entries(easel_entries(s))
///     .view(s, cx, t);
/// bar = bar.child(easel.button);
/// // ...
/// root = root.children(easel.menu);
/// ```
///
/// The menu is a native popup (#389), which Rune places in window points, so it must hang from the
/// window root, after everything it covers: [`MenuButtonView::menu`] is the element to attach there
/// while the menu is open, and `None` while it is closed. Jewel has no component of this name: its
/// samples open a `PopupMenu` from an `OutlinedButton` the same way, and this helper only puts the
/// two together. The button is Jewel's button and the menu is Jewel's `PopupMenu`, unchanged.
///
/// For more control (a menu anchored somewhere else, a split button, a context menu), use the pieces
/// themselves: [`MenuProps`], [`menu_opener`] and [`popup_menu`].
pub struct MenuButton<'a, S, A, M> {
    key: UiKey,
    menu_key: UiKey,
    label: super::Label,
    kind: super::ButtonKind,
    enabled: bool,
    alignment: HorizontalAlignment,
    container_key: Option<UiKey>,
    state: A,
    state_mut: M,
    entries: Vec<MenuEntry<S>>,
    icons: Option<&'a Icons>,
}

/// What [`MenuButton::view`] builds: the button, to put where it sits, and the menu while it is
/// open, to attach at the window root after everything it covers.
pub struct MenuButtonView {
    pub button: El,
    pub menu: Option<El>,
}

impl<'a, S, A, M> MenuButton<'a, S, A, M>
where S: HasIx, A: Fn(&S) -> &MenuButtonState + Copy + 'static, M: Fn(&mut S) -> &mut MenuButtonState + Copy + 'static {
    /// The menu button keyed `key`, showing `label`, whose [`MenuButtonState`] `state` and
    /// `state_mut` reach in the app. It is an outlined button, enabled, with an empty menu keyed
    /// `<key>.menu`, at the start of the button.
    pub fn new(key: impl Into<UiKey>, label: impl Into<super::Label>, state: A, state_mut: M) -> Self {
        let key: UiKey = key.into();
        let menu_key = UiKey::from(format!("{key}.menu"));
        MenuButton { key, menu_key, label: label.into(), kind: super::ButtonKind::Outlined, enabled: true, alignment: HorizontalAlignment::START,
                     container_key: None, state, state_mut, entries: Vec::new(), icons: None }
    }

    /// The menu's entries.
    pub fn entries(self, entries: Vec<MenuEntry<S>>) -> Self { MenuButton { entries, ..self } }
    /// The button's kind: outlined by default.
    pub fn kind(self, kind: super::ButtonKind) -> Self { MenuButton { kind, ..self } }
    /// Whether the button is enabled. A disabled button opens no menu. A menu that is open as its
    /// button is disabled stays open, with its keys, until it is dismissed.
    pub fn enabled(self, enabled: bool) -> Self { MenuButton { enabled, ..self } }
    /// The menu's key, the popup's: `<key>.menu` by default.
    pub fn menu_key(self, key: impl Into<UiKey>) -> Self { MenuButton { menu_key: key.into(), ..self } }
    /// Where the menu sits along the button: at its start by default.
    pub fn alignment(self, alignment: HorizontalAlignment) -> Self { MenuButton { alignment, ..self } }
    /// The key of the menu's container, as [`MenuProps::container_key`].
    pub fn container_key(self, key: impl Into<UiKey>) -> Self { MenuButton { container_key: Some(key.into()), ..self } }
    /// The app's icons, to draw the items' icons and the submenus' chevrons with. Without them, the
    /// menu draws them with Ruwel's own embedded icons, which nothing wakes the window for: pass the
    /// app's own for animated icons, and on the web.
    pub fn icons(self, icons: &'a Icons) -> Self { MenuButton { icons: Some(icons), ..self } }

    /// The [`MenuProps`] of the menu: anchored to the button, which has the focus again as it closes,
    /// and closed by a dismissal, which calls `popup::closed`.
    pub fn props(&self) -> MenuProps<S, impl MenuStateRef<S> + use<'a, S, A, M>, impl MenuStateMut<S> + use<'a, S, A, M>> {
        let (state, state_mut) = (self.state, self.state_mut);
        MenuProps {
            key: self.menu_key.clone(), anchor: self.key.clone(), alignment: self.alignment, focus_anchor_on_close: true,
            container_key: self.container_key.clone(),
            state: menu_state(move |s: &S| &state(s).menu), state_mut: menu_state_mut(move |s: &mut S| &mut state_mut(s).menu),
            on_dismiss: Rc::new(move |s: &mut S, _, tx: &mut Tx| { state_mut(s).open = false; popup::closed(s, tx) }),
        }
    }

    /// The button, and the menu while it is open.
    #[track_caller]
    pub fn view(self, s: &S, cx: &Cx<S>, t: &Theme) -> MenuButtonView {
        let props = self.props();
        let (state, state_mut, menu_key) = (self.state, self.state_mut, self.menu_key.clone());
        let button = super::button::button(s, t, self.key.clone(), self.label.clone(), self.kind, self.enabled, move |s: &mut S| {
            if state_mut(s).open { return }
            state_mut(s).open = true;
            popup::opened(s, menu_key.clone());
        });
        let open = state(s).open;
        let menu = open.then(|| match self.icons {
            Some(icons) => popup_menu(cx, s, t, icons, props.clone(), self.entries.clone()),
            None => DEFAULT_ICONS.with(|icons| popup_menu(cx, s, t, icons, props.clone(), self.entries.clone())),
        });
        // A menu whose button is disabled under it needs no opener: as a focusable popup it is a key
        // layer, which takes the keys while it is open (`popup` module docs).
        let button = if self.enabled { menu_opener(button, self.key, move |s: &S| state(s).open, &props, self.entries) } else { button };
        MenuButtonView { button, menu }
    }
}

impl<S> Clone for MenuItem<S> {
    fn clone(&self) -> Self {
        MenuItem { key: self.key.clone(), text: self.text.clone(), icon: self.icon, keybinding: self.keybinding.clone(), checked: self.checked, enabled: self.enabled,
                   selected: self.selected, on_click: self.on_click.clone(), caller: self.caller }
    }
}

impl<S> Clone for Submenu<S> {
    fn clone(&self) -> Self {
        Submenu { key: self.key.clone(), popup_key: self.popup_key.clone(), text: self.text.clone(), icon: self.icon, enabled: self.enabled,
                  entries: self.entries.clone(), caller: self.caller }
    }
}

impl<S> Clone for MenuEntry<S> {
    fn clone(&self) -> Self {
        match self {
            MenuEntry::Item(i) => MenuEntry::Item(i.clone()),
            MenuEntry::Submenu(m) => MenuEntry::Submenu(m.clone()),
            MenuEntry::Passive(f) => MenuEntry::Passive(f.clone()),
            MenuEntry::Separator => MenuEntry::Separator,
        }
    }
}

/// One level of the menu: the menu itself (`depth` 0) or a submenu, as a popup keyed `key`.
#[allow(clippy::too_many_arguments)]
fn menu_level<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: &MenuProps<S, A, M>, tree: &Rc<Vec<MenuEntry<S>>>, depth: usize,
                        key: UiKey, container_key: Option<UiKey>, props: PopupProperties, placement: PopupPlacement,
                        min_width: f32, first: Option<KeyHandler<S>>) -> El {
    let path = (p.state)(s).path.clone();
    let entries = level(tree, &path[..depth]).unwrap_or(&[]);
    let keys = Rc::new(focusable_keys(entries));
    // The frame and the placement are the `PopupContainer`'s: Jewel's `PopupMenu` draws them with
    // `PopupContainerStyle` (Menu.kt:121-141, 430-439, 1214-1219). Of `MenuStyle` it reads the
    // content padding, the items' colours and metrics, the submenu offset and the chevron only.
    let style = &t.popup_container;
    let (m, c) = (&style.metrics, &style.colors);
    let scale = cx.env().scale;
    let corner = m.corner_size.resolve(popup::layout(cx, &key).map_or(0.0, |r| r[2]), 0.0);
    // `popupShadowAndBorder`, as the combo box's popup: the border, and no shadow in a native popup's
    // content, whose window the system draws the shadow of (#389).
    // Only the selectable items count, as Jewel's `MenuContentImpl` counts them (482-487).
    let any_icon = entries.iter().any(|e| matches!(e, MenuEntry::Item(i) if i.icon.is_some()));
    let any_keybinding = entries.iter().any(|e| matches!(e, MenuEntry::Item(i) if !i.keybinding.is_empty()));
    let ms = &t.menu;
    let cp = &ms.metrics.content_padding;
    let (state, state_mut) = (p.state, p.state_mut);
    // A press inside this level that no item takes closes the submenus over it, as each of them
    // takes it as a press outside (1230), and their item has the focus again, as this level's layer
    // kept it there. It puts the input mode to `Touch`.
    let level_keys = keys.clone();
    let mut handlers = handlers(p, tree.clone()).press(move |s: &mut S, tx| {
        tx.instant();
        let st = state_mut(s);
        st.set_mode(depth, InputMode::Touch);
        if st.path.len() <= depth { return }
        let item = st.path[depth].clone();
        st.path.truncate(depth);
        st.sync_modes();
        if !s.ix().focused.as_ref().is_some_and(|f| level_keys.contains(f)) { tx.focus(item.as_str(), false) }
    });
    if let Some(first) = first {
        let own = handlers.on_key.take();
        handlers.on_key = Some(Rc::new(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| first(s, k, tx) || own.as_ref().is_some_and(|f| f(s, k, tx))));
    }
    // Each submenu over this level is a popup that takes the pointer in its bounds, so the items
    // it covers aren't hovered there (Compose gives the pointer to the topmost layer).
    let covers: Vec<[f32; 4]> = (depth + 1..=path.len())
        .filter_map(|d| level(tree, &path[..d - 1]).and_then(|l| submenu_in(l, &path[d - 1])))
        .filter_map(|m| popup::layout(cx, &m.popup_key)).collect();
    let covers = Rc::new(covers);
    let handlers = handlers.covered_by(covers.clone());
    // A popup of Rune's own host has a pointer of its own: this level hears nothing of it where a submenu is.
    let covers = if popup::shares::<S>() { Rc::default() } else { covers };
    let ctx = Level { depth, tree: tree.clone(), covers, close_all: close_all(p), state, state_mut, any_icon, any_keybinding, scale };
    // Built in the menu's own popup scope, whatever level this is: the submenus are part of the
    // menu, whose popup `Ix` knows as the one open.
    let root = p.key.clone();
    // The border is the platform's, not Jewel's (`popup::native_border`).
    let border = popup::native_border(t);
    let record_key = key.clone();
    let container = move || in_popup_scope(root, || {
        // The items' column, inside the menu's content padding. Its hover is the level's (519): the
        // padding is outside it, and the pointer leaving it gives the focus back.
        let items = col().chain_on_hover_change(clear_focus_on_leave::<S>(keys.clone(), depth, state))
            .children(entries.iter().map(|e| match e {
                MenuEntry::Item(i) => item(s, t, ms, icons, &ctx, Entry::Item(i)),
                MenuEntry::Submenu(m) => item(s, t, ms, icons, &ctx, Entry::Submenu(m)),
                MenuEntry::Passive(f) => f(),
                MenuEntry::Separator => separator(ms),
            }));
        let frame = col().min_w(min_width).fill(c.background).radius(corner)
            .child(col().clip_rounded(corner).pl(cp.start).pr(cp.end).pt(cp.top).pb(cp.bottom).child(items))
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(corner).border(border.0, border.1).inert().a11y_hidden());
        if let Some(ck) = container_key {
            super::inspector::record_component(
                &ck,
                "PopupMenu",
                std::panic::Location::caller(),
                None,
                || vec![("depth", depth.to_string())],
            );
            frame.key(ck.as_str())
        } else {
            super::inspector::record_component(
                &record_key,
                "PopupMenu",
                std::panic::Location::caller(),
                None,
                || vec![("depth", depth.to_string())],
            );
            frame
        }
    });
    popup::shared_layer(cx, key, props, handlers, placement, container)
}

/// What an item needs to know of its level.
struct Level<S, A, M> {
    depth: usize,
    tree: Rc<Vec<MenuEntry<S>>>,
    /// The bounds of the open submenus over this level, as last laid out: they take the pointer.
    covers: Rc<Vec<[f32; 4]>>,
    close_all: Dismiss<S>,
    state: A,
    state_mut: M,
    any_icon: bool,
    any_keybinding: bool,
    scale: f32,
}

/// The two kinds of item, which share `MenuItemLayout`.
enum Entry<'a, S> { Item(&'a MenuItem<S>), Submenu(&'a Submenu<S>) }

/// The items' column's hover handler: the pointer leaving it, while one of its items has the focus
/// and no submenu of this level is open, clears that focus. The menu's opener has it again, as
/// Compose never took it from it; for a submenu, its item has it again, as its menu's layer kept it.
fn clear_focus_on_leave<S: HasIx>(keys: Rc<Vec<UiKey>>, depth: usize, state: impl MenuStateRef<S>) -> impl Fn(&mut S, bool, &mut Tx) + 'static {
    move |s: &mut S, inside: bool, tx: &mut Tx| {
        if inside { return }
        let path = &state(s).path;
        if path.len() > depth { return }
        let ix = s.ix();
        let back: Option<super::UiKey> = if depth == 0 { ix.focused_behind.clone() } else { path.get(depth - 1).cloned() };
        if !ix.focused.as_ref().is_some_and(|f| keys.contains(f)) { return }
        tx.instant();
        match back {
            // The opener has it back with the ring it had when the menu opened, as Compose never
            // took its focus; a submenu's item shows none.
            Some(back) => tx.focus(back, depth == 0 && state(s).opener_ring),
            // A menu opened with nothing focused, as a context menu on content that takes no
            // focus: the item loses it, and Down starts from the first item again (#299,
            // `leave_menu`). Only while the menu is open: a level that goes as the menu closes
            // reports its leave too, after `popup::closed` gave the focus back.
            None if depth == 0 && s.ix().popup.is_some() => tx.blur(),
            None => {}
        }
    }
}

/// `MenuItemBase` and `MenuSubmenuItem`, both laid out by `MenuItemLayout`.
fn item<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(s: &S, t: &Theme, ms: &MenuStyle, icons: &Icons, lv: &Level<S, A, M>, e: Entry<S>) -> El {
    let (key, label, icon, enabled, selected, caller) = match e {
        Entry::Item(i) => (i.key.clone(), i.text.clone(), i.icon, i.enabled, i.selected, i.caller),
        Entry::Submenu(m) => (m.key.clone(), m.text.clone(), m.icon, m.enabled, false, m.caller),
    };
    let submenu = matches!(e, Entry::Submenu(_));
    let depth = lv.depth;
    // While a press is held, Compose sends the pointer to the element that took it, so no other
    // item is hovered: a press on Cut dragged onto Copy leaves Copy as it was. An item whose submenu
    // is open keeps its focus look: its menu's layer keeps the focus on it.
    let ix = s.ix();
    let st: ComponentState = ix.state(&key, enabled);
    let held = ix.pressed.as_ref().or(ix.press_left.as_ref());
    let open = (lv.state)(s).path.get(depth) == Some(&key);
    let st = ComponentState { hovered: st.hovered && held.is_none_or(|k| *k == key), focused: st.focused || (open && !super::interaction::is_shown(&key)), ..st };
    let (c, im) = (&ms.colors.item_colors, &ms.metrics.item_metrics);
    let content = st.choose(c.content, c.content_disabled, c.content_focused, c.content_pressed, c.content_hovered, c.content);
    let background = st.choose(c.background, c.background_disabled, c.background_focused, c.background_pressed, c.background_hovered, c.background);
    // `drawItemBackground`: a rounded rectangle inset by the outer padding, behind the row.
    let op = &im.outer_padding;
    let back = el().pin(Some(op.start), Some(op.top), Some(op.end), Some(op.bottom)).fill(background).radius(im.selection_corner_size).a11y_hidden();
    let cp = &im.content_padding;
    let mut r = row().gap(4.0).center_y().min_h(im.min_height).pl(cp.start).pr(cp.end).pt(cp.top).pb(cp.bottom).child(back);
    if lv.any_icon {
        r = r.child(match icon {
            Some(k) if st.enabled => icons.icon_key(k, t.is_dark, im.icon_size, lv.scale),
            Some(k) => {
                let d = &t.disabled_appearance_values;
                icons.icon_disabled(k.new_ui_path(), &super::IconHints::int_ui(t.is_dark), im.icon_size, lv.scale, [d.brightness, d.contrast, d.alpha])
            }
            None => el().size(im.icon_size, im.icon_size),
        }.a11y_hidden());
    }
    // The text and the keybinding are labels inside unkeyed rows, as a button's text is a label:
    // the parity run judges their pixels as text.
    // The label wraps, as Jewel's `Text` does (`softWrap`), when the window narrows the menu (#267).
    // The text takes no `shrink` of its own: the row around it shrinks. With both, a menu of no set
    // width is as tall as its text wraps at the narrowest width, though it is laid out wider (Rune
    // 8d5f8571 measures an absolute box's height that way).
    r = r.child(row().grow(1.0).shrink().child(super::wrapping::wrapping_text(&t.default_text_style, lv.scale, label.clone()).color(content)));
    let hint = match e { Entry::Item(i) => keybinding_hint(&i.keybinding), Entry::Submenu(_) => String::new() };
    super::inspector::record_component(
        &key,
        if submenu { "MenuSubmenuItem" } else { "MenuItem" },
        caller,
        Some(st),
        || {
            let mut insp_props = Vec::new();
            if !hint.is_empty() {
                insp_props.push(("keybinding", hint.clone()));
            }
            if let Some(ic) = icon {
                insp_props.push(("icon_asset", ic.new_ui_path().to_owned()));
            }
            if submenu {
                insp_props.push(("submenu_open", open.to_string()));
            }
            insp_props
        },
    );
    match e {
        Entry::Item(_) if lv.any_keybinding => {
            let tint = st.choose(c.keybinding_tint, c.keybinding_tint_disabled, c.keybinding_tint_focused, c.keybinding_tint_pressed,
                c.keybinding_tint_hovered, c.keybinding_tint);
            let kp = &im.keybindings_padding;
            r = r.child(row().pl(kp.start).pr(kp.end).pt(kp.top).pb(kp.bottom).child(text(hint.clone()).font(hint_style(t.body())).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(tint)));
        }
        Entry::Submenu(_) => {
            // The submenu's chevron, tinted as the item's icons are.
            let tint = st.choose(c.icon_tint, c.icon_tint_disabled, c.icon_tint_focused, c.icon_tint_pressed, c.icon_tint_hovered, c.icon_tint);
            let layout = IconLayout::new().tint(Tint { color: super::icon_button::rgba(tint), mode: BlendMode::SrcIn });
            r = r.child(icons.icon_laid_out(ms.icons.submenu_chevron.new_ui_path, t.is_dark, &layout, None, lv.scale)
                .size(im.icon_size, im.icon_size).a11y_hidden());
        }
        _ => {}
    }
    // One node, named by its text and keybinding, as Compose merges the item's descendants for a screen reader (#520). No
    // role, as Jewel's `selectable` and `clickable` set none: Rune's "group", as a tree's row.
    let r = r.key(key.as_str()).role("group").label(if hint.is_empty() { label.to_string() } else { format!("{label}, {hint}") }).focusable(enabled).disabled(!enabled).no_focus_ring();
    let r = if matches!(e, Entry::Item(i) if i.checked) { r.checked(true) } else { r };
    let popup = super::interaction::current_popup_scope();
    let moved = lv.state_mut;
    let focus_popup = popup.clone();
    let focus_key = key.clone();
    let r = r.chain_on_focus_change(move |s: &mut S, focused, tx| {
        // Any focus change of an item means the focus has landed where it was moving, or elsewhere.
        moved(s).moving = None;
        focus_change(s, &focus_key, focus_popup.as_ref(), focused, tx)
    });
    // A selected item takes the focus as the menu opens, when Rune first shows it.
    let r = if selected && enabled {
        let visible_key = key.clone();
        r.on_visible(move |_: &mut S, shown, tx| if shown { tx.instant(); tx.focus(visible_key.as_str(), false) })
    } else { r };
    if !enabled { return r }
    // What a click, Enter or Space does: an item runs its `on_click` and closes every level; a
    // submenu item opens or closes its submenu.
    let (state, state_mut) = (lv.state, lv.state_mut);
    let activate: Action<S> = match e {
        Entry::Item(i) => {
            let (on_click, close_all) = (i.on_click.clone(), lv.close_all.clone());
            Rc::new(move |s: &mut S, tx: &mut Tx| { let mode = state(s).mode_at(depth); on_click(s, tx); popup::pass_actions(s, tx); close_all(s, mode, tx) })
        }
        // Jewel 0.43's `MenuSubmenuItem` only opens its submenu on a click (`onSelectedChange(true)`,
        // 1076-1081): a click on the item whose submenu is open leaves it, and what it opened, open.
        Entry::Submenu(_) => {
            let key = key.clone();
            Rc::new(move |s: &mut S, _: &mut Tx| {
                let st = state_mut(s);
                if st.path.get(depth) == Some(&key) { return }
                st.path.truncate(depth);
                st.path.push(key.clone());
                st.sync_modes()
            })
        }
    };
    // Rune makes an element with a pointer handler a button, so the item has none, and keeps no
    // role of its own, as a list's row: a child that fills it takes the pointer. It
    // focuses the item when it is hovered (`LaunchedEffect(isHovered) { requestFocus() }`), unless
    // a press is held, as Compose hovers nothing else then; hovering also closes the submenus over
    // this level, and opens the item's own. The same child is `interactive` for the item's key, so
    // the item shows its hover and press, and takes its click.
    let (tree, covers) = (lv.tree.clone(), lv.covers.clone());
    // The item takes the pointer only where no open submenu over its level covers it: entering
    // that part is the item's hover, as Compose's. Rune gives pointer moves to the topmost element
    // hit only, so these handlers are on the same element as the press, after its own.
    let (leave_key, move_key) = (key.clone(), key.clone());
    let own_popup = popup.clone();
    let hover_focus = |el: El| el
        .chain_on_hover_change(move |s: &mut S, inside, tx| {
            if !inside && state(s).hover.as_ref() == Some(&leave_key) { tx.instant(); state_mut(s).hover = None }
        })
        .chain_on_pointer_move_local(move |s: &mut S, p, tx| {
            // The pointer can move once more over a menu that a click has closed. It must not take the focus back from the opener.
            if own_popup.as_ref().is_some_and(|popup| s.ix().popups.is_closed(popup)) { return }
            let key = &move_key;
            let covered = covers.iter().any(|r| p.window_x >= r[0] && p.window_x < r[0] + r[2] && p.window_y >= r[1] && p.window_y < r[1] + r[3]);
            if covered {
                if state(s).hover.as_ref() == Some(key) { tx.instant(); state_mut(s).hover = None }
                return
            }
            let ix = s.ix();
            if state(s).hover.as_ref() == Some(key) || ix.pressed.is_some() || ix.press_left.is_some() { return }
            tx.instant();
            state_mut(s).hover = Some(key.clone());
            let old = state(s).path.clone();
            let wanted: Vec<UiKey> = old.iter().take(depth).cloned().chain(submenu.then(|| key.clone())).collect();
            if old != wanted { tx.instant(); let st = state_mut(s); st.path = wanted.clone(); st.sync_modes() }
            // Each level is a popup with a focus of its own, and the keys go to the topmost. The
            // item takes its level's focus; when its own submenu stays open, that submenu keeps
            // its focus, or, if the focus was in a level this hover closes, its item has it again.
            let focused = s.ix().focused.as_deref().and_then(|f| depth_of(&tree, &old, f));
            let target = match focused {
                Some(d) if wanted.len() > depth && old.get(depth) == Some(key) && d > depth =>
                    if d <= wanted.len() { None } else { Some(old[wanted.len()].clone()) },
                _ => Some(key.clone()),
            };
            if let Some(f) = target && s.ix().focused.as_ref() != Some(&f) { tx.instant(); tx.focus(f.as_str(), false); s.ix_mut().focus_requested = Some(f) }
        });
    let click = activate.clone();
    // `interactive` for the item's key, with the press putting the input mode to `Touch`.
    let press_key = key.clone();
    let press = track_hover::<S>(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden(), key.clone())
        .on_drag(move |s: &mut S, d, tx| {
            if d.phase == rune::Phase::Down { state_mut(s).set_mode(depth, InputMode::Touch) }
            track_press(s, &press_key, d, tx)
        })
        .on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); click(s, tx) });
    let r = r.child(hover_focus(press));
    // Space and Enter, as `selectable` and `clickable` take them: the press on the way down, the
    // click on release while the item still has the focus. Under an open submenu they go to the
    // submenu, which Compose gives the keys to, so the item leaves them.
    let down_key = key.clone();
    r.on_key(move |s: &mut S, k, tx| {
            if let Some(p) = &popup && popup::preview_in_popup(p, s, k, tx) { return true }
            if state(s).path.len() > depth { return false }
            let took = activation_key_down(s, &down_key, k, tx);
            if took { popup::clear_previewed() }
            took
        })
        .on_key_up(move |s: &mut S, k, tx| {
            let activates = matches!(&k.key, Key::Enter) || matches!(&k.key, Key::Text(t) if t == " ");
            if !activates || s.ix().pressed.as_ref() != Some(&key) { return false }
            tx.instant();
            s.ix_mut().pressed = None;
            if tx.focused() == Some(key.as_str()) { activate(s, tx) }
            true
        })
}

/// `MenuSeparator`: a divider of `separator_thickness` inside `separator_padding`, in a box
/// `separator_height` tall.
fn separator(ms: &MenuStyle) -> El {
    let im = &ms.metrics.item_metrics;
    let sp = &im.separator_padding;
    col().h(im.separator_height).child(el().h(im.separator_thickness).fill(ms.colors.item_colors.separator)
        .ml(sp.start).mr(sp.end).mt(sp.top).mb(sp.bottom)).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keybinding hint keeps Inter's own `⌘`, as Jewel draws it: "⌘C" at Inter 13 is 22.51
    /// points, 46 device pixels at 2x (Rune 3c430c61's UI symbol face gives 44). The named family
    /// is still Jewel's Inter, which kerns "Settings" to 100 device pixels, not a system Inter.
    #[test]
    fn a_keybinding_hint_draws_jewels_inter() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let _text = crate::ruwel::fonts::text_system();
        let style = hint_style(rune::TextStyle::new(26.0, 400.0));
        let width = |s: &str| rune::text::measure(s, &[], style, None).0;
        assert_eq!((width("⌘C"), width("⌘X"), width("Settings")), (46.0, 44.0, 100.0), "Inter 13 at 2x");
    }
    use crate::ruwel::{ButtonKind, Ix, button};
    use rune::{Env, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct St { ix: Ix, open: bool, menu: MenuState }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    fn props() -> MenuProps<St> {
        MenuProps { key: "menu".into(), anchor: "open".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None, state: |s| &s.menu,
                    state_mut: |s| &mut s.menu, on_dismiss: Rc::new(|s: &mut St, _, tx| { s.open = false; popup::closed(s, tx) }) }
    }

    /// A passive header, then two items.
    fn entries() -> Vec<MenuEntry<St>> {
        vec![
            MenuEntry::Passive(Rc::new(|| text("Header").key("header").h(20.0))),
            MenuEntry::Item(MenuItem::new("one", "One", |_| {})),
            MenuEntry::Item(MenuItem::new("two", "Two", |_| {})),
        ]
    }

    fn view(s: &St, cx: &mut Cx<St>) -> El {
        let t = &Theme::light();
        let b = button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; popup::opened(s, "menu") });
        let mut root = col().w_full().h_full().padding(16.0).child(row().child(menu_opener(b, "open", |s| s.open, &props(), entries())));
        if s.open {
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            root = root.child(ICONS.with(|i| popup_menu(cx, s, t, i, props(), entries())));
        }
        root
    }

    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }

    #[derive(Default)]
    struct Rows { ix: Ix, open: [bool; 2], menus: [MenuState; 2], picked: [u32; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    /// Each row's opener, menu and item keys.
    const ROWS: [(&str, &str, &str); 2] = [("open_0", "menu_0", "item_0"), ("open_1", "menu_1", "item_1")];

    /// Menus built from rows, each reaching its state, its open flag and its item's row through
    /// closures that capture the row's index (#442): a menu opens, moves its focus and runs its item
    /// in its own row only.
    #[test]
    fn menus_capture_their_row() {
        fn props(r: usize) -> MenuProps<Rows, impl MenuStateRef<Rows>, impl MenuStateMut<Rows>> {
            MenuProps { key: ROWS[r].1.into(), anchor: ROWS[r].0.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                        state: menu_state(move |s: &Rows| &s.menus[r]), state_mut: menu_state_mut(move |s: &mut Rows| &mut s.menus[r]),
                        on_dismiss: Rc::new(move |s: &mut Rows, _, tx| { s.open[r] = false; popup::closed(s, tx) }) }
        }
        fn entries(r: usize) -> Vec<MenuEntry<Rows>> {
            vec![MenuEntry::Item(MenuItem::new(ROWS[r].2, "Pick", move |s: &mut Rows| s.picked[r] += 1))]
        }
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).gap(8.0);
            for (r, &(open, menu, _)) in ROWS.iter().enumerate() {
                let b = crate::ruwel::button::button_tx(s, t, open, "Open", ButtonKind::Outlined, true, move |s: &mut Rows, _: &mut Tx| { s.open[r] = true; popup::opened(s, menu) });
                root = root.child(row().child(menu_opener(b, open, move |s: &Rows| s.open[r], &props(r), entries(r))));
            }
            for r in 0..2 {
                if s.open[r] {
                    thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
                    root = root.child(ICONS.with(|i| popup_menu(cx, s, t, i, props(r), entries(r))));
                }
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (240.0, 240.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("open_1").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.open, [false, true]);
        for k in [Key::Down, Key::Enter] {
            rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        }
        assert_eq!(rt.state.picked, [0, 1], "the item of row one ran");
        assert_eq!(rt.state.open, [false, false], "row one's menu closed");
    }

    /// A menu built from the app's data (#584): the opener, the menu, each item and a submenu and
    /// its popup are keyed at run time from a document's id and its commands. Down moves to the
    /// submenu item, Right opens the submenu, and Enter runs the submenu's first command.
    #[test]
    fn a_menu_keyed_at_run_time() {
        struct Doc { ix: Ix, id: u32, commands: Vec<String>, recent: Vec<String>, open: bool, menu: MenuState, ran: Vec<String> }
        impl HasIx for Doc {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn props(s: &Doc) -> MenuProps<Doc> {
            MenuProps { key: format!("doc{}_menu", s.id).into(), anchor: format!("doc{}_open", s.id).into(), alignment: HorizontalAlignment::START,
                        focus_anchor_on_close: true, container_key: None, state: |s| &s.menu, state_mut: |s| &mut s.menu,
                        on_dismiss: Rc::new(|s: &mut Doc, _, tx| { s.open = false; popup::closed(s, tx) }) }
        }
        fn entries(s: &Doc) -> Vec<MenuEntry<Doc>> {
            let mut e: Vec<MenuEntry<Doc>> = s.commands.iter().map(|c| {
                let c2 = c.clone();
                MenuEntry::Item(MenuItem::new(format!("doc{}_{c}", s.id), c.clone(), move |s: &mut Doc| s.ran.push(c2.clone())))
            }).collect();
            let recent = s.recent.iter().map(|r| {
                let r2 = r.clone();
                MenuEntry::Item(MenuItem::new(format!("doc{}_recent_{r}", s.id), r.clone(), move |s: &mut Doc| s.ran.push(r2.clone())))
            }).collect();
            e.push(MenuEntry::Submenu(Submenu::new(format!("doc{}_recent", s.id), format!("doc{}_recent_menu", s.id), "Recent", recent)));
            e
        }
        fn doc_view(s: &Doc, cx: &mut Cx<Doc>) -> El {
            let t = &Theme::light();
            let (open, menu) = (format!("doc{}_open", s.id), format!("doc{}_menu", s.id));
            let b = button(s, t, open.clone(), "Open", ButtonKind::Outlined, true, move |s: &mut Doc| { s.open = true; popup::opened(s, menu.clone()) });
            let mut root = col().w_full().h_full().padding(16.0).child(row().child(menu_opener(b, open, |s: &Doc| s.open, &props(s), entries(s))));
            if s.open {
                thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
                root = root.child(ICONS.with(|i| popup_menu(cx, s, t, i, props(s), entries(s))));
            }
            root
        }
        let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let doc = Doc { ix: Ix::default(), id: 7, commands: strings(&["save", "close"]), recent: strings(&["a.md", "b.md"]), open: false, menu: MenuState::default(), ran: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(doc, doc_view, (320.0, 240.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("doc7_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(rt.state.open);
        for k in [Key::Down, Key::Down, Key::Down, Key::Right] {
            rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        }
        assert_eq!(rt.state.menu.path, vec![UiKey::from("doc7_recent")], "the submenu keyed at run time opened");
        for k in [Key::Down, Key::Enter] {
            rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        }
        assert_eq!(rt.state.ran, vec!["a.md".to_string()]);
        assert!(!rt.state.open, "the menu closed");
    }
    fn key(rt: &mut Runtime<St>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt);
    }

    /// A passive item (`passiveItem`) is drawn in the menu, above the items, and takes no part in
    /// its focus: Down goes from none to the first item and round past it, and Up from the first to
    /// the last.
    #[test]
    fn a_passive_item_is_drawn_and_takes_no_focus() {
        let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (240.0, 200.0), Env::new(false, 2.0));
        settle(&mut rt);
        let (x, y) = rt.find("open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        let rect = |rt: &Runtime<St>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect;
        assert!(rect(&rt, "header")[1] < rect(&rt, "one")[1], "the header is above the items");
        let mut seen = vec![];
        for k in [Key::Down, Key::Down, Key::Down, Key::Up] { key(&mut rt, k); seen.push(rt.state.ix.focused.clone().map_or("-".to_string(), String::from)); }
        assert_eq!(seen, ["one", "two", "one", "two"]);
    }

    /// A screen reader hears an item's text and its keybinding as two things, "One, K" and not "OneK" (#520).
    #[test]
    fn an_items_name_separates_its_text_from_its_keybinding() {
        fn names_view(s: &St, cx: &mut Cx<St>) -> El {
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let entries = || vec![MenuEntry::Item(MenuItem::new("one", "One", |_: &mut St| {}).keybinding(&["K"])), MenuEntry::Item(MenuItem::new("two", "Two", |_: &mut St| {}))];
            let t = &Theme::light();
            let b = button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; popup::opened(s, "menu") });
            let mut root = col().w_full().h_full().padding(16.0).child(row().child(menu_opener(b, "open", |s| s.open, &props(), entries())));
            if s.open { root = root.child(ICONS.with(|i| popup_menu(cx, s, t, i, props(), entries()))); }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(St::default(), names_view, (240.0, 200.0), Env::new(false, 2.0));
        settle(&mut rt);
        let (x, y) = rt.find("open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        let els = rt.elements();
        let name = |key: &str| els.iter().find(|e| e.key.as_deref() == Some(key)).unwrap().label.clone();
        assert_eq!([name("one").as_deref(), name("two").as_deref()], [Some("One, K"), Some("Two")]);
    }

    /// The theme's padding of the keybinding counts on all four sides, as in Jewel's `MenuItemLayout`. The built-in themes have
    /// one only at the start.
    #[test]
    fn a_keybinding_has_the_themes_padding_on_each_side() {
        fn shortcut_view(s: &St, cx: &mut Cx<St>) -> El {
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let entries = || vec![MenuEntry::Item(MenuItem::new("one", "One", |_: &mut St| {}).keybinding(&["K"]))];
            let t = &Theme::light();
            let b = button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; popup::opened(s, "menu") });
            let mut root = col().w_full().h_full().padding(16.0).child(row().child(menu_opener(b, "open", |s| s.open, &props(), entries())));
            if s.open { root = root.child(ICONS.with(|i| popup_menu(cx, s, t, i, props(), entries()))); }
            root
        }
        // How far the shortcut's text is from the item's end, and from its middle.
        let place = || {
            let mut rt = crate::ruwel::fonts::runtime(St::default(), shortcut_view, (240.0, 200.0), Env::new(false, 2.0));
            settle(&mut rt);
            let (x, y) = rt.find("open").unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            let els = rt.elements();
            let item = els.iter().find(|e| e.key.as_deref() == Some("one")).unwrap().rect;
            let text = els.iter().find(|e| e.text.as_deref() == Some("K")).unwrap().rect;
            (item[0] + item[2] - text[0] - text[2], text[1] + text[3] / 2.0 - item[1] - item[3] / 2.0)
        };
        let (end, middle) = place();
        let padded = |change: fn(&mut crate::ruwel::theme::Theme)| crate::ruwel::theme::with_changed_themes(change, place);
        assert_eq!(padded(|t| t.menu.metrics.item_metrics.keybindings_padding.end += 6.0), (end + 6.0, middle));
        assert_eq!(padded(|t| t.menu.metrics.item_metrics.keybindings_padding.top += 4.0), (end, middle + 2.0));
        assert_eq!(padded(|t| t.menu.metrics.item_metrics.keybindings_padding.bottom += 4.0), (end, middle - 2.0));
    }

    /// The menu's 1 pt border draws after its clipped items (`Menu.kt:180`), while keeping the
    /// items' layout bounds unshifted (#312).
    #[test]
    fn the_menu_paints_its_border_over_its_clipped_content_without_shifting_bounds() {
        for scale in [1.0, 2.0] {
            let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (240.0, 200.0), Env::new(false, scale));
            settle(&mut rt);
            let (x, y) = rt.find("open").unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            let els = rt.elements();
            let menu_el = els.iter().find(|e| e.key.as_deref() == Some("menu")).unwrap();
            let header_el = els.iter().find(|e| e.key.as_deref() == Some("header")).unwrap();
            let pad_top = Theme::light().menu.metrics.content_padding.top;
            assert!((header_el.rect[1] - (menu_el.rect[1] + pad_top)).abs() < 0.01, "header y is not shifted by border width");

            // On light macOS the platform's native popup draws no border (`popup::native_border`).
            if crate::ruwel::popup::native_border(&Theme::light()).0 == 0.0 { continue }
            let mr = menu_el.rect.map(|v| v * scale);
            let first_border_idx = rt.instances.iter().enumerate()
                .filter(|(_, i)| i.params[0] > 0.0 && i.border[3] > 0.0
                    && (i.rect[0] - mr[0]).abs() < 0.5 && (i.rect[1] - mr[1]).abs() < 0.5
                    && (i.rect[2] - mr[2]).abs() < 0.5 && (i.rect[3] - mr[3]).abs() < 0.5)
                .map(|(idx, _)| idx)
                .min()
                .expect("menu border instance");
            let last_glyph_idx = rt.instances.iter().enumerate()
                .filter(|(_, i)| i.params[1] == rune::render::KIND_GLYPH
                    && i.rect[0] >= mr[0] && i.rect[0] < mr[0] + mr[2]
                    && i.rect[1] >= mr[1] && i.rect[1] < mr[1] + mr[3])
                .map(|(idx, _)| idx)
                .max()
                .expect("menu item glyphs");
            assert!(
                first_border_idx > last_glyph_idx,
                "at {scale}x menu border (#{first_border_idx}) must paint after menu glyphs (#{last_glyph_idx})"
            );
        }
    }

    /// The title bar dropdown's menu style is the menu's own `MenuStyle` (#485): the menu draws
    /// with it, and it holds the same values as the theme's menu style. Before #485 the title bar
    /// had a copy of the type in `theme/window.rs`, and this test did not compile.
    #[test]
    fn the_title_bar_dropdown_uses_the_menu_style() {
        for t in [Theme::light(), Theme::light_with_light_header(), Theme::dark()] {
            let ms: &MenuStyle = &t.title_bar.dropdown_style.menu_style;
            let _ = separator(ms);
            assert_eq!(ms, &t.menu);
        }
    }

    /// An app with one menu button and nothing else: one `MenuButtonState` and one call (#538).
    #[derive(Default)]
    struct Mb { ix: Ix, file: MenuButtonState, picked: Vec<&'static str>, enabled: bool, disable_when_open: bool }
    impl HasIx for Mb {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// New and Open with icons, a separator, and a Recent submenu.
    fn file_entries() -> Vec<MenuEntry<Mb>> {
        use crate::ruwel::icons::AllIconsKeys::Actions;
        vec![
            MenuEntry::Item(MenuItem::new("file_new", "New", |s: &mut Mb| s.picked.push("New")).icon(Actions::Copy)),
            MenuEntry::Item(MenuItem::new("file_open", "Open", |s: &mut Mb| s.picked.push("Open")).icon(Actions::MenuPaste)),
            MenuEntry::Separator,
            MenuEntry::Submenu(Submenu::new("file_recent", "file_recent_menu", "Recent", vec![
                MenuEntry::Item(MenuItem::new("file_recent_a", "a.txt", |s: &mut Mb| s.picked.push("a.txt"))),
            ])),
        ]
    }

    /// The app's whole view: the button in a row, and its menu at the root while it is open. No
    /// `Icons` anywhere.
    fn mb_view(s: &Mb, cx: &mut Cx<Mb>) -> El {
        let t = &Theme::light();
        let file = MenuButton::new("file", "File", |s: &Mb| &s.file, |s: &mut Mb| &mut s.file)
            .entries(file_entries()).enabled(s.enabled && !(s.disable_when_open && s.file.open)).view(s, cx, t);
        col().w_full().h_full().padding(16.0).child(row().child(file.button)).children(file.menu)
    }

    /// The app with its button enabled.
    fn mb_runtime() -> Runtime<Mb> {
        let mut rt = crate::ruwel::fonts::runtime(Mb { enabled: true, ..Mb::default() }, mb_view, (320.0, 240.0), Env::new(false, 2.0));
        settle_mb(&mut rt);
        rt
    }
    fn settle_mb(rt: &mut Runtime<Mb>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn click_mb(rt: &mut Runtime<Mb>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle_mb(rt);
    }
    fn press_mb(rt: &mut Runtime<Mb>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
        settle_mb(rt);
    }

    /// A click on a menu button opens its menu below it, as a native popup keyed `<key>.menu`,
    /// with its entries, and the popup layer knows it is open.
    #[test]
    fn a_menu_button_opens_its_menu_on_click() {
        let mut rt = mb_runtime();
        assert!(rt.find("file.menu").is_none(), "the menu is closed at first");
        click_mb(&mut rt, "file");
        assert!(rt.state.file.open, "the click opened the menu");
        assert_eq!(rt.state.ix.popup.as_deref(), Some("file.menu"), "the popup layer knows the menu is open");
        for k in ["file.menu", "file_new", "file_open", "file_recent"] { assert!(rt.find(k).is_some(), "{k} is shown") }
        let els = rt.elements();
        let rect = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap().rect;
        let (button, menu) = (rect("file"), rect("file.menu"));
        assert!(menu[1] >= button[1] + button[3], "the menu is below the button: {menu:?} vs {button:?}");
        assert!((menu[0] - button[0]).abs() < 1.0, "the menu starts at the button's start: {menu:?} vs {button:?}");
        // A second click while it is open is a click outside the menu, which closes it.
        click_mb(&mut rt, "file");
        assert!(!rt.state.file.open, "a click on the button closes its open menu");
    }

    /// A click on an item runs it and closes the menu, and the button has the focus again.
    #[test]
    fn a_menu_button_runs_the_picked_item_and_closes() {
        let mut rt = mb_runtime();
        click_mb(&mut rt, "file");
        click_mb(&mut rt, "file_open");
        assert_eq!(rt.state.picked, ["Open"]);
        assert_eq!(rt.state.file, MenuButtonState::default(), "the menu closed and its state was reset");
        assert!(rt.find("file.menu").is_none(), "the menu is gone");
        assert_eq!(rt.state.ix.popup, None);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("file"), "the button has the focus again");
    }

    /// The keys go to the open menu: Down moves through the items, Right opens the submenu, and
    /// Enter runs the submenu's item.
    #[test]
    fn a_menu_button_hands_its_keys_to_the_menu() {
        let mut rt = mb_runtime();
        click_mb(&mut rt, "file");
        for k in [Key::Down, Key::Down, Key::Down, Key::Right] { press_mb(&mut rt, k) }
        assert_eq!(rt.state.file.menu.path, vec![UiKey::from("file_recent")], "Right opened Recent");
        press_mb(&mut rt, Key::Down);
        press_mb(&mut rt, Key::Enter);
        assert_eq!(rt.state.picked, ["a.txt"]);
        assert_eq!(rt.state.file, MenuButtonState::default());
    }

    /// Escape, and a click outside, dismiss the menu: it closes, its `MenuState` is reset with its
    /// open submenus, and the popup layer forgets it.
    #[test]
    fn a_menu_button_resets_its_state_on_dismiss() {
        let mut rt = mb_runtime();
        click_mb(&mut rt, "file");
        let (x, y) = rt.find("file_recent").unwrap();
        rt.pointer_move(x, y); settle_mb(&mut rt);
        assert_eq!(rt.state.file.menu.path, vec![UiKey::from("file_recent")], "hover opened Recent");
        press_mb(&mut rt, Key::Escape);
        assert_eq!(rt.state.file, MenuButtonState::default(), "Escape closed the menu and reset its state");
        assert_eq!(rt.state.ix.popup, None);
        assert!(rt.find("file.menu").is_none() && rt.find("file_recent_menu").is_none());

        click_mb(&mut rt, "file");
        assert!(rt.state.file.open);
        rt.pointer_move(300.0, 220.0); rt.pointer_down(300.0, 220.0); rt.pointer_up(300.0, 220.0);
        settle_mb(&mut rt);
        assert_eq!(rt.state.file, MenuButtonState::default(), "a click outside closed the menu");
        assert_eq!(rt.state.ix.popup, None);
        assert!(rt.state.picked.is_empty(), "no item ran");
    }

    /// A menu button needs no `Icons` from the app: its menu draws the items' icons and the
    /// submenu's chevron with Ruwel's own.
    #[test]
    fn a_menu_button_draws_its_icons_without_the_apps() {
        let mut rt = mb_runtime();
        click_mb(&mut rt, "file");
        let scale = 2.0;
        let images_in = |rt: &Runtime<Mb>, key: &str| {
            let r = rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect.map(|v| v * scale);
            rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_IMAGE
                && i.rect[0] >= r[0] && i.rect[0] < r[0] + r[2] && i.rect[1] >= r[1] && i.rect[1] < r[1] + r[3]).count()
        };
        assert_eq!(images_in(&rt, "file_new"), 1, "New's icon is drawn");
        assert_eq!(images_in(&rt, "file_recent"), 1, "Recent's chevron is drawn");
    }

    /// A disabled menu button opens nothing.
    #[test]
    fn a_disabled_menu_button_opens_nothing() {
        let mut rt = crate::ruwel::fonts::runtime(Mb::default(), mb_view, (320.0, 240.0), Env::new(false, 2.0));
        settle_mb(&mut rt);
        click_mb(&mut rt, "file");
        press_mb(&mut rt, Key::Enter);
        assert!(!rt.state.file.open);
        assert!(rt.find("file.menu").is_none());
    }

    /// A button disabled while its menu is open leaves the menu working: the menu's key layer takes
    /// its keys, and Escape closes it and resets its state, as `MenuButton::enabled` says.
    #[test]
    fn a_menu_button_disabled_under_its_open_menu_still_closes_it() {
        let app = Mb { enabled: true, disable_when_open: true, ..Mb::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, mb_view, (320.0, 240.0), Env::new(false, 2.0));
        settle_mb(&mut rt);
        click_mb(&mut rt, "file");
        assert!(rt.state.file.open && rt.find("file.menu").is_some(), "the menu opened, and its button is now disabled");
        press_mb(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("file_new"), "Down still reaches the menu");
        press_mb(&mut rt, Key::Escape);
        assert_eq!(rt.state.file, MenuButtonState::default(), "Escape closed the menu");
        assert_eq!(rt.state.ix.popup, None);
        assert!(rt.find("file.menu").is_none());
    }
}
