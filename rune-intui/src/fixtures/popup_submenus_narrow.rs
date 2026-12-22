//! Popup submenus in a narrow window: a harness fixture for Jewel's `PopupMenu` (#256), the same
//! layout as the Jewel oracle's `PopupSubmenusNarrowFixture.kt`. The submenu fits on neither side
//! of its item, so it is moved inside the window and covers its menu. A File button opens a menu
//! (`ruwel::menu`) whose New item opens a submenu too wide to fit beside it, then Open and Close.
//! Scenarios: `scenarios/popup_submenus_narrow/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState, Submenu, menu_opener, popup_menu};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub open: bool,
    pub dismissed: u32,
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    pub menu: MenuState,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: false, dismissed: 0, clicked: Vec::new(),
                menu: MenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The menu: New, whose submenu has two items, then Open and Close.
fn entries() -> Vec<MenuEntry<State>> {
    let sub = Submenu::new("n_new", "n_new_menu", "New", vec![
        MenuEntry::Item(MenuItem::new("n_long1", "Template from file", |s: &mut State| s.clicked.push("n_long1"))),
        MenuEntry::Item(MenuItem::new("n_long2", "Template from Git", |s: &mut State| s.clicked.push("n_long2"))),
    ]);
    vec![MenuEntry::Submenu(sub),
         MenuEntry::Item(MenuItem::new("n_open", "Open", |s: &mut State| s.clicked.push("n_open"))),
         MenuEntry::Item(MenuItem::new("n_close", "Close", |s: &mut State| s.clicked.push("n_close")))]
}

fn props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _mode, tx| { s.open = false; s.dismissed += 1; closed(s, tx) });
    MenuProps { key: "n_menu".into(), anchor: "n_button".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: Some("n_menu_box".into()),
                state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let b = button(s, t, "n_button", "File", ButtonKind::Outlined, true, |s: &mut State| { s.open = true; opened(s, "n_menu") });
    let mut root = track_window_activation::<State>(root).child(row().child(menu_opener(b, "n_button", |s| s.open, &props(), entries())));
    if s.open { root = root.child(popup_menu(cx, s, t, &s.icons, props(), entries())) }
    root
}

impl Spec for State {
    const NAME: &'static str = "popup_submenus_narrow";
    const SIZE: (f32, f32) = (180.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("menu_shown".into(), self.open.into());
        into.insert("dismissals".into(), self.dismissed.into());
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};
    use rune::{Key, KeyEvent, Mods};

    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }
    fn hover(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y);
        settle(rt);
    }
    fn press(rt: &mut rune::Runtime<State>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
        settle(rt);
    }
    fn rect(rt: &rune::Runtime<State>, k: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect
    }

    /// The submenu is a native popup (#389): the screen has room at New's end, so it opens there,
    /// past the window, as the oracle measures Jewel's native submenu. The pointer over it reaches
    /// its items (scenario `covered`), so it stays open, and Enter clicks its focused item.
    #[test]
    fn a_submenu_past_the_window_takes_the_pointer() {
        let mut rt = runtime::<State>();
        click(&mut rt, "n_button");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Right);
        assert_eq!(rect(&rt, "n_new_menu"), [92.0, 46.0, 139.5, 61.0], "at New's end, past the window, as the oracle measures");
        let hover_at = |rt: &mut rune::Runtime<State>, x, y| { rt.pointer_move(x, y); settle(rt); };
        hover_at(&mut rt, 120.0, 64.0);
        assert_eq!((rt.state.menu.path.iter().map(|k| k.as_str()).collect::<Vec<_>>().as_slice(), rt.state.ix.focused.as_deref()), (&["n_new"][..], Some("n_long1")));
        hover_at(&mut rt, 120.0, 87.0);
        assert_eq!((rt.state.menu.path.iter().map(|k| k.as_str()).collect::<Vec<_>>().as_slice(), rt.state.ix.focused.as_deref()), (&["n_new"][..], Some("n_long2")), "past the window, its items take the pointer");
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open), (&["n_long2"][..], false));
        let _ = hover;
    }
}
