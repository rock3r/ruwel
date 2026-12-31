//! Context submenus: the harness fixture for the submenus of Jewel's context menu (#299), the same
//! layout and keys as the Jewel oracle's `ContextSubmenusFixture.kt`. The area fills the window less
//! its padding, as in `context_menus`, and its menu (`ruwel::context_menu`) has Cut, a Share submenu
//! with Link, Email and a nested More submenu holding Print, and Select All, as the oracle's
//! `ContextSubmenu`s. Scenarios: `scenarios/context_submenus/`.
use super::Spec;
use rune::{Cx, El, col, row, text};
use ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::icons::AllIconsKeys;
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState, Submenu};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::{HasIx, Icons, Ix, Theme, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Where the open menu was asked for, in the area's points, or none while it is closed.
    pub at: Option<(f32, f32)>,
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    /// The menu's open submenus.
    pub menu: MenuState,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), at: None, clicked: Vec::new(), menu: MenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The menu's entries, as the oracle's items.
fn entries() -> Vec<MenuEntry<State>> {
    let more = Submenu::new("csm_more", "csm_more_menu", "More", vec![
        MenuEntry::Item(MenuItem::new("csm_print", "Print", |s: &mut State| s.clicked.push("csm_print"))),
    ]);
    let share = Submenu::new("csm_share", "csm_share_menu", "Share", vec![
        MenuEntry::Item(MenuItem::new("csm_link", "Link", |s: &mut State| s.clicked.push("csm_link"))),
        MenuEntry::Item(MenuItem::new("csm_email", "Email", |s: &mut State| s.clicked.push("csm_email"))),
        MenuEntry::Submenu(more),
    ]);
    vec![
        MenuEntry::Item(MenuItem::new("csm_cut", "Cut", |s: &mut State| s.clicked.push("csm_cut")).icon(AllIconsKeys::Actions::MenuCut)),
        MenuEntry::Submenu(share),
        MenuEntry::Item(MenuItem::new("csm_select_all", "Select All", |s: &mut State| s.clicked.push("csm_select_all"))),
    ]
}

/// The menu's props: anchored to the area; a dismissal closes it.
fn props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _, tx| { s.at = None; closed(s, tx) });
    MenuProps { key: "csm_menu".into(), anchor: "csm_area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let area = col().w_full().h_full().items_start()
        .child(col().padding(8.0).child(text("Right-click anywhere here").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    let open = |s: &mut State, at: (f32, f32)| { s.at = Some(at); s.menu = MenuState::default(); opened(s, "csm_menu") };
    // As in the other menu fixtures: a press on empty space keeps the focus, as in Compose.
    let root = row().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root)
        .child(col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0).child(context_menu_area(cx, s, area, "csm_area", open)));
    if let Some(at) = s.at {
        root = root.child(context_menu(cx, s, &t, &s.icons, props(), at, entries()));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "context_submenus";
    const SIZE: (f32, f32) = (360.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("menu_shown".into(), self.at.is_some().into());
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// Whether the menu shows, what is focused, what was clicked, and which submenus are open.
    type Step = (bool, Option<String>, Vec<String>, Vec<&'static str>);

    /// After each step of `scenarios/context_submenus/{name}.json`: whether the menu shows, what is
    /// focused, what was clicked, and which submenus are open, by key. Each step is played from
    /// the scenario's start, so the runtime's elements show the popups open after it.
    fn steps(name: &str) -> Vec<Step> {
        let path = format!("{}/../../scenarios/context_submenus/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let all = sc["steps"].as_array().unwrap();
        (1..=all.len()).map(|n| {
            let (obs, rt) = play::<State>(&serde_json::json!({"name": name, "steps": all[..n]}));
            let o = obs.last().unwrap();
            let open = ["csm_share_menu", "csm_more_menu"].into_iter().filter(|k| rt.elements().iter().any(|e| e.key.as_deref() == Some(*k))).collect();
            (o["menu_shown"] == true, o["focused"].as_str().map(str::to_owned),
             o["clicked"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect(), open)
        }).collect()
    }

    fn t(focused: Option<&str>, open: &[&'static str]) -> Step {
        (true, focused.map(str::to_owned), vec![], open.to_vec())
    }

    /// The pointer's steps as the headless oracle measures Jewel's (#299): hovering Share opens its
    /// submenu and focuses it, hovering More opens the nested one, and clicking Print runs it and
    /// closes every menu. Near the window's right edge the submenus open the same way.
    #[test]
    fn the_pointer_opens_the_submenus_as_jewels_does() {
        let (share, more) = (&["csm_share_menu"][..], &["csm_share_menu", "csm_more_menu"][..]);
        assert_eq!(steps("hover"), [t(None, &[]), t(Some("csm_share"), share), t(Some("csm_more"), more),
            (false, None, vec!["csm_print".to_owned()], vec![])]);
        assert_eq!(steps("near_right"), [t(None, &[]), t(Some("csm_share"), share), t(Some("csm_more"), more), (false, None, vec![], vec![])]);
    }

    /// The keys, as Jewel's: Right opens a submenu with its item still focused, and Down then
    /// enters it at its first item; Left closes the innermost submenu with its item focused again,
    /// and Escape closes the whole menu.
    #[test]
    fn the_keys_open_and_close_the_submenus_as_jewels_do() {
        let (share, more) = (&["csm_share_menu"][..], &["csm_share_menu", "csm_more_menu"][..]);
        assert_eq!(steps("keyboard"), [t(None, &[]), t(Some("csm_cut"), &[]), t(Some("csm_share"), &[]), t(Some("csm_share"), share),
            t(Some("csm_link"), share), t(Some("csm_email"), share), t(Some("csm_more"), share), t(Some("csm_more"), more),
            t(Some("csm_print"), more), t(Some("csm_more"), share), (false, None, vec![], vec![])]);
    }
}
