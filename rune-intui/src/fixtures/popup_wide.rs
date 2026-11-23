//! A popup wider than its window (#267), the same layout as the Jewel oracle's
//! `PopupWideFixture.kt`: a File button in a 180 pt window opens a menu (`ruwel::menu`) of New, Open
//! and a last item wider than the window. The popup layer gives its content the window's size as its maximum,
//! as Compose does, so the menu is as wide as the window and the last item's text wraps, spaced as
//! Compose spaces it (`wrapping::wrapping_text`).
//! Scenarios: `scenarios/popup_wide/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState, menu_opener, popup_menu};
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
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    pub menu: MenuState,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: false, clicked: Vec::new(), menu: MenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The menu: New, Open, and a last item wider than the window.
fn entries() -> Vec<MenuEntry<State>> {
    vec![MenuEntry::Item(MenuItem::new("w_new", "New", |s: &mut State| s.clicked.push("w_new"))),
         MenuEntry::Item(MenuItem::new("w_open", "Open", |s: &mut State| s.clicked.push("w_open"))),
         MenuEntry::Item(MenuItem::new("w_long", "Another template, longer still", |s: &mut State| s.clicked.push("w_long")))]
}

fn props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _mode, tx| { s.open = false; closed(s, tx) });
    MenuProps { key: "w_menu".into(), anchor: "w_button".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: Some("w_menu_box".into()),
                state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0)
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let b = button(s, t, "w_button", "File", ButtonKind::Outlined, true, |s: &mut State| { s.open = true; opened(s, "w_menu") });
    let mut root = track_window_activation::<State>(root).child(row().child(menu_opener(b, "w_button", |s| s.open, &props(), entries())));
    if s.open { root = root.child(popup_menu(cx, s, t, &s.icons, props(), entries())) }
    root
}

impl Spec for State {
    const NAME: &'static str = "popup_wide";
    const SIZE: (f32, f32) = (180.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("menu_shown".into(), self.open.into());
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};

    fn rect(rt: &rune::Runtime<State>, k: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect
    }

    /// The menu is a native popup (#389): at most as wide as the screen, not the window, so it keeps
    /// its own width, 204.5 pt, below its button and past the 180 pt window, as the oracle measures
    /// Jewel's native menu. Its items keep one line each.
    #[test]
    fn a_menu_wider_than_the_window_keeps_its_width() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("w_button").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!(rect(&rt, "w_menu"), [16.0, 46.0, 204.5, 84.5], "its own width, past the window");
        let long = rect(&rt, "w_long");
        assert_eq!((long[2], long[3]), (200.5, 23.5), "one line");
    }
}
