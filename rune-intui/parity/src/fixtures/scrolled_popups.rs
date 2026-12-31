//! Scrolled popups: the harness fixture for popups anchored inside a scrolled container (#306), the
//! same layout and keys as the Jewel oracle's `ScrolledPopupsFixture.kt`. Two vertically scrolling
//! columns side by side, 160 by 160: the first holds, 100 pt down its content, an Edit button that
//! opens a menu (`ruwel::menu`); the second holds, 168 pt down, a context menu area
//! (`ruwel::context_menu`). Each opens scrolled to its end, 68 and 168 pt (`ScrollSpec::stick_bottom`),
//! as the oracle's start past the end and Compose clamps them. Scenarios: `scenarios/scrolled_popups/`.
use super::Spec;
use rune::{Cx, El, ScrollSpec, col, row, text};
use ruwel::context_menu::{context_menu, context_menu_area};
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
    /// Whether the Edit button's menu is open.
    pub menu_open: bool,
    /// Where the open context menu was asked for, in the area's points, or none while it is closed.
    pub ctx_at: Option<(f32, f32)>,
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    pub menu: MenuState,
    pub ctx_menu: MenuState,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), menu_open: false, ctx_at: None,
                clicked: Vec::new(), menu: MenuState::default(), ctx_menu: MenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}


fn entries() -> Vec<MenuEntry<State>> {
    vec![
        MenuEntry::Item(MenuItem::new("sp_cut", "Cut", |s: &mut State| s.clicked.push("sp_cut"))),
        MenuEntry::Item(MenuItem::new("sp_copy", "Copy", |s: &mut State| s.clicked.push("sp_copy"))),
    ]
}

fn ctx_entries() -> Vec<MenuEntry<State>> {
    vec![
        MenuEntry::Item(MenuItem::new("sp_ctx_rename", "Rename", |s: &mut State| s.clicked.push("sp_ctx_rename"))),
        MenuEntry::Item(MenuItem::new("sp_ctx_delete", "Delete", |s: &mut State| s.clicked.push("sp_ctx_delete"))),
    ]
}

/// The Edit button's menu: at the start of the button; a dismissal closes it.
fn props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _, tx| { s.menu_open = false; closed(s, tx) });
    MenuProps { key: "sp_menu".into(), anchor: "sp_open".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: Some("sp_menu_box".into()),
                state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
}

/// The context menu: anchored to the area; a dismissal closes it.
fn ctx_props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _, tx| { s.ctx_at = None; closed(s, tx) });
    MenuProps { key: "sp_ctx_menu".into(), anchor: "sp_area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                state: |s| &s.ctx_menu, state_mut: |s| &mut s.ctx_menu, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let open: fn(&mut State) = |s| { s.menu_open = true; opened(s, "sp_menu") };
    let edit = button(s, &t, "sp_open", "Edit", ButtonKind::Outlined, true, open);
    let area = col().w_full().h(60.0).items_start().child(col().padding(8.0).child(text("Right-click here").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    let open_ctx = |s: &mut State, at: (f32, f32)| { s.ctx_at = Some(at); s.ctx_menu = MenuState::default(); opened(s, "sp_ctx_menu") };
    // A keyed box around `Modifier.fillMaxSize().verticalScroll(state)`, at its end.
    let list = |key: &'static str, content: El| col().key(key).w(160.0).h(160.0)
        .child(col().w_full().h_full().min_h(0.0).scroll(ScrollSpec { stick_bottom: true })
            .child(col().w_full().px(8.0).items_start().child(content)));
    let first = col().w_full().items_start()
        .child(col().h(100.0))
        .child(menu_opener(edit, "sp_open", |s: &State| s.menu_open, &props(), entries()))
        .child(col().h(100.0));
    let second = col().w_full().items_start()
        .child(col().h(168.0))
        .child(context_menu_area(cx, s, area, "sp_area", open_ctx))
        .child(col().h(100.0));
    // As in the other menu fixtures: a press on empty space keeps the focus, as in Compose.
    let root = row().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let lists = row().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0).gap(16.0).items_start()
        .child(list("sp_list", first)).child(list("sp_list2", second));
    let mut root = track_window_activation::<State>(root).child(lists);
    if s.menu_open { root = root.child(popup_menu(cx, s, &t, &s.icons, props(), entries())) }
    if let Some(at) = s.ctx_at { root = root.child(context_menu(cx, s, &t, &s.icons, ctx_props(), at, ctx_entries())) }
    root
}

impl Spec for State {
    const NAME: &'static str = "scrolled_popups";
    const SIZE: (f32, f32) = (368.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("menu_shown".into(), self.menu_open.into());
        into.insert("ctx_menu_shown".into(), self.ctx_at.is_some().into());
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// The rects of `keys` after the first step of `scenarios/scrolled_popups/{name}.json`, which
    /// opens the menu.
    fn rects(name: &str, keys: &[&str]) -> Vec<[f32; 4]> {
        let path = format!("{}/../../scenarios/scrolled_popups/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let steps = &sc["steps"].as_array().unwrap()[..1];
        let (_, rt) = play::<State>(&serde_json::json!({"name": name, "steps": steps}));
        keys.iter().map(|k| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(*k)).unwrap_or_else(|| panic!("no {k}")).rect).collect()
    }

    /// Where the headless oracle puts Jewel's menus in the scrolled lists (#306): the Edit button's
    /// menu 2 pt below the button as the scroll draws it, at y 78 for the button's 48 to 76, and the
    /// context menu 2 pt below the press at y 40. Before the fix the Edit menu stayed where the
    /// button was before the scroll, 68 pt lower.
    #[test]
    fn menus_follow_their_anchor_as_the_list_scrolls() {
        let [button, menu] = rects("menu", &["sp_open", "sp_menu"])[..] else { unreachable!() };
        assert_eq!((button[0], button[1], button[3]), (24.0, 48.0, 28.0));
        assert_eq!((menu[0], menu[1]), (24.0, 78.0), "the menu, 2 pt below the button as drawn");
        let [ctx] = rects("context", &["sp_ctx_menu"])[..] else { unreachable!() };
        assert_eq!((ctx[0], ctx[1]), (250.0, 42.0), "the context menu, 2 pt below the press");
    }
}
