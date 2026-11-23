//! Dropdown links: the harness fixture for Jewel's `DropdownLink` (#115), the same layout as the
//! Jewel oracle's `DropdownLinksFixture.kt`. A light row holds an enabled (Sort by) and a disabled
//! (Group by) dropdown link; a dark row below holds the same, labelled Filter and Show. Each enabled
//! one opens a menu of two items, a separator and a third item.
//! Scenarios: `scenarios/dropdown_links/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::link::dropdown_link;
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState, popup_menu};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::{HasIx, Icons, Ix, Theme, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each enabled dropdown link's menu is open: light Sort by, dark Filter.
    pub open: [bool; 2],
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    pub menus: [MenuState; 2],
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 2], clicked: Vec::new(), menus: Default::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One row: its enabled link's key, text, menu key and items, and its disabled link's key and text.
struct Row { key: &'static str, text: &'static str, menu: &'static str, items: [(&'static str, &'static str); 3], off: (&'static str, &'static str) }
const ROWS: [Row; 2] = [
    Row { key: "dl_sort", text: "Sort by", menu: "dl_sort_menu", items: [("dl_sort_name", "Name"), ("dl_sort_date", "Date"), ("dl_sort_size", "Size")],
          off: ("dl_group", "Group by") },
    Row { key: "dark_dl_filter", text: "Filter", menu: "dark_dl_filter_menu",
          items: [("dark_dl_filter_all", "All"), ("dark_dl_filter_open", "Open"), ("dark_dl_filter_closed", "Closed")], off: ("dark_dl_show", "Show") },
];

/// Each row's handlers: whether its menu is open, opening it, closing it, its menu's state, and
/// its items' clicks.
struct Handlers {
    is_open: fn(&State) -> bool, open: fn(&mut State), close: fn(&mut State),
    state: fn(&State) -> &MenuState, state_mut: fn(&mut State) -> &mut MenuState, items: [fn(&mut State); 3],
}
macro_rules! handlers {
    ($i:literal) => {
        Handlers {
            is_open: |s| s.open[$i],
            open: |s| { s.open[$i] = true; opened(s, ROWS[$i].menu) },
            close: |s| s.open[$i] = false,
            state: |s| &s.menus[$i],
            state_mut: |s| &mut s.menus[$i],
            items: [|s| s.clicked.push(ROWS[$i].items[0].0), |s| s.clicked.push(ROWS[$i].items[1].0), |s| s.clicked.push(ROWS[$i].items[2].0)],
        }
    };
}
const HANDLERS: [Handlers; 2] = [handlers!(0), handlers!(1)];

fn entries(r: &Row, h: &Handlers) -> Vec<MenuEntry<State>> {
    let item = |i: usize| MenuEntry::Item(MenuItem::new(r.items[i].0, r.items[i].1, h.items[i]));
    vec![item(0), item(1), MenuEntry::Separator, item(2)]
}

fn props(r: &Row, h: &Handlers) -> MenuProps<State> {
    let close = h.close;
    let on_dismiss: Dismiss<State> = Rc::new(move |s: &mut State, _mode, tx| { close(s); closed(s, tx) });
    MenuProps { key: r.menu.into(), anchor: r.key.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                state: h.state, state_mut: h.state_mut, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let themes = [Theme::light(), Theme::dark()];
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root);
    for (i, r) in ROWS.iter().enumerate() {
        let (t, h) = (&themes[i], &HANDLERS[i]);
        let on = dropdown_link(s, t, &s.icons, scale, r.key, r.text, true, h.is_open, h.open, &props(r, h), entries(r, h));
        let off = dropdown_link(s, t, &s.icons, scale, r.off.0, r.off.1, false, |_| false, |_| {}, &props(r, h), vec![]);
        root = root.child(row().w_full().grow(1.0).fill(t.global_colors.panel_background).padding(16.0).gap(24.0).items_start()
            .child(on).child(off));
    }
    for (i, r) in ROWS.iter().enumerate() {
        if s.open[i] { root = root.child(popup_menu(cx, s, &themes[i], &s.icons, props(r, &HANDLERS[i]), entries(r, &HANDLERS[i]))) }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "dropdown_links";
    const SIZE: (f32, f32) = (360.0, 340.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};
    use rune::{Key, KeyEvent, Mods};

    fn press(rt: &mut rune::Runtime<State>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
        settle(rt);
    }
    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }

    /// As the oracle measures Jewel's: a click opens the menu and a second click only closes it;
    /// Enter opens it from the keyboard, Down focuses its first item, and Enter picks it and gives
    /// the focus back to the link; the disabled link opens nothing.
    #[test]
    fn a_dropdown_link_opens_its_menu_as_jewels_does() {
        let mut rt = runtime::<State>();
        click(&mut rt, "dl_sort");
        assert!(rt.state.open[0]);
        click(&mut rt, "dl_sort");
        assert!(!rt.state.open[0], "the second click closes the menu and doesn't open it again");
        press(&mut rt, Key::Enter);
        assert!(rt.state.open[0]);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dl_sort_name"));
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open[0], rt.state.ix.focused.as_deref()), (&["dl_sort_name"][..], false, Some("dl_sort")));
        click(&mut rt, "dl_group");
        assert!(!rt.state.open.iter().any(|o| *o));
    }

    /// A link the keyboard focused keeps its halo when the pointer hovers an item of its open menu
    /// and then leaves the menu, which gives the link the focus back, as Jewel's does: Rune's ring
    /// shows on it, with the ring it had when the menu opened.
    #[test]
    fn the_pointer_leaving_the_menu_leaves_the_keyboard_halo() {
        let mut rt = runtime::<State>();
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Enter);
        assert!(rt.state.open[0]);
        let (x, y) = rt.find("dl_sort_date").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        rt.pointer_move(300.0, 150.0); settle(&mut rt);
        assert_eq!((rt.state.open[0], rt.state.ix.focused.as_deref()), (true, Some("dl_sort")));
        let ring = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("dl_sort")).unwrap().focus_visible;
        assert!(ring, "the link shows its focus ring again");
    }
}
