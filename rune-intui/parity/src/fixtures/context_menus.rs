//! Context menus: the harness fixture for Jewel's context menu (#299), the same layout and keys as the
//! Jewel oracle's `ContextMenusFixture.kt`. A context area fills the window less its padding, with a
//! label in its corner, so a right-click can land near each edge. Its menu (`ruwel::context_menu`)
//! has Cut and Copy with icons, a separator, a disabled Paste, and Select All, as the oracle's
//! `ContextMenuItemOption`s, `ContextMenuDivider` and plain `ContextMenuItem`. Ruwel draws the menu
//! in the one window, under an element keyed `ctx_menu` at the window root, where the oracle puts the
//! nodes of Jewel's popup root. Scenarios: `scenarios/context_menus/`.
use super::Spec;
use rune::{Cx, El, col, el, row, text};
use ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::icons::AllIconsKeys;
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Where the open menu was asked for, in the area's points, or none while it is closed.
    pub at: Option<(f32, f32)>,
    /// How many times the menu was dismissed.
    pub dismissed: u32,
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    /// The menu's open submenus: none, as it has no submenu.
    pub menu: MenuState,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), at: None, dismissed: 0, clicked: Vec::new(), menu: MenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The menu's entries, as the oracle's items.
fn entries() -> Vec<MenuEntry<State>> {
    vec![
        MenuEntry::Item(MenuItem::new("ctx_cut", "Cut", |s: &mut State| s.clicked.push("ctx_cut")).icon(AllIconsKeys::Actions::MenuCut)),
        MenuEntry::Item(MenuItem::new("ctx_copy", "Copy", |s: &mut State| s.clicked.push("ctx_copy")).icon(AllIconsKeys::Actions::Copy)),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::new("ctx_paste", "Paste", |s: &mut State| s.clicked.push("ctx_paste")).enabled(false)),
        MenuEntry::Item(MenuItem::new("ctx_select_all", "Select All", |s: &mut State| s.clicked.push("ctx_select_all"))),
    ]
}

/// The menu's props: anchored to the area; a dismissal closes it.
fn props() -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = Rc::new(|s: &mut State, _, tx| { s.at = None; s.dismissed += 1; closed(s, tx) });
    MenuProps { key: "ctx_menu".into(), anchor: "ctx_area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                state: |s| &s.menu, state_mut: |s| &mut s.menu, on_dismiss }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let area = col().w_full().h_full().items_start()
        // Not keyed, as the oracle's isn't: the area's own check covers its pixels.
        .child(col().padding(8.0).child(text("Right-click anywhere here").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)))
        // A control that can have the focus before the menu opens, at the bottom centre as the oracle's.
        .child(el().grow(1.0))
        .child(row().w_full().justify_center().pb(8.0).child(button(s, &t, "ctx_other", "Other", ButtonKind::Outlined, true, |_: &mut State| {})));
    let open = |s: &mut State, at: (f32, f32)| { s.at = Some(at); s.menu = MenuState::default(); opened(s, "ctx_menu") };
    // As in the other menu fixtures: a press on empty space keeps the focus, as in Compose.
    let root = row().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root)
        .child(col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0).child(context_menu_area(cx, s, area, "ctx_area", open)));
    if let Some(at) = s.at {
        root = root.child(context_menu(cx, s, &t, &s.icons, props(), at, entries()));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "context_menus";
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

    /// The observations after each step of `scenarios/context_menus/{name}.json`: whether the menu
    /// shows, what is focused, and what was clicked.
    fn steps(name: &str) -> Vec<(bool, Option<String>, Vec<String>)> {
        let path = format!("{}/../../scenarios/context_menus/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        obs.iter().map(|o| (o["menu_shown"] == true, o["focused"].as_str().map(str::to_owned),
            o["clicked"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())).collect()
    }

    fn t(shown: bool, focused: Option<&str>, clicked: &[&str]) -> (bool, Option<String>, Vec<String>) {
        (shown, focused.map(str::to_owned), clicked.iter().map(|c| c.to_string()).collect())
    }

    /// Each scenario's steps as the headless oracle measures Jewel's (#299): a right press opens
    /// the menu with nothing focused, Escape and a press outside close it, a right-click elsewhere
    /// while it is open only closes it, an item's click runs it and closes the menu while the
    /// disabled Paste does nothing, and Down moves past the separator and Paste, Enter running the
    /// item it reached. After the menu closes, nothing has the focus.
    #[test]
    fn the_context_menu_takes_the_steps_jewels_does() {
        let (open, closed) = (t(true, None, &[]), t(false, None, &[]));
        assert_eq!(steps("open"), [closed.clone(), open.clone(), closed.clone()]);
        assert_eq!(steps("near_edges"), [open.clone(), closed.clone(), open.clone(), closed.clone(), open.clone(), closed.clone()]);
        let copy = &["ctx_copy"];
        assert_eq!(steps("item"), [open.clone(), t(true, Some("ctx_copy"), &[]), t(false, None, copy), t(true, None, copy), t(true, None, copy), t(false, None, copy)]);
        assert_eq!(steps("outside"), [open.clone(), closed.clone(), open.clone(), closed.clone(), closed.clone()]);
        assert_eq!(steps("keyboard"), [open.clone(), t(true, Some("ctx_cut"), &[]), t(true, Some("ctx_copy"), &[]), t(true, Some("ctx_select_all"), &[]),
            t(false, None, &["ctx_select_all"])]);
        // The menu opens as the secondary button goes down, as Jewel's does, and its release changes
        // nothing. This fails with the area on Rune's `on_secondary_press`, which runs on the release.
        assert_eq!(steps("held_right"), [closed.clone(), open.clone(), open.clone(), closed.clone()]);
        // Hovering Copy focuses it; leaving the menu takes the focus away again, as nothing had it
        // before the menu opened, so Down starts from Cut; Escape leaves the focus nowhere.
        assert_eq!(steps("leave_menu"), [open.clone(), t(true, Some("ctx_copy"), &[]), open.clone(), t(true, Some("ctx_cut"), &[]), closed]);
        // A control focused before the menu opened has the focus back when it closes, by Escape
        // or by a click outside, and keeps it while the menu is open.
        let other = Some("ctx_other");
        assert_eq!(steps("focused_before"), [t(false, other, &[]), t(true, other, &[]), t(false, other, &[]), t(true, other, &[]), t(false, other, &[])]);
        // And by an item's click, in the frame the pointer enters the item, whose hover asks Rune
        // to focus it: `popup::closed` reads that request (`Ix::focus_requested`). Without it, the
        // focus went to the item, which the closing menu took away, and nothing had it.
        assert_eq!(steps("item_focused_before"), [t(false, other, &[]), t(true, other, &[]), t(false, other, &["ctx_copy"])]);
    }

    /// The menu shows at once, at full opacity, as Int UI animates nothing: the area's handler
    /// commits with `Tx::instant`, as every Ruwel handler does.
    #[test]
    fn the_menu_opens_without_a_fade() {
        let mut rt = crate::tests::runtime::<State>();
        rt.pointer_move(80.0, 60.0);
        rt.button_down(80.0, 60.0, rune::PointerButton::Secondary);
        rt.button_up(80.0, 60.0, rune::PointerButton::Secondary);
        for _ in 0..2 { rt.frame(1.0 / 60.0); }
        let cut = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ctx_cut")).expect("the menu is open");
        assert_eq!(cut.opacity, 1.0);
    }

    /// The menu sits where the oracle dumps Jewel's native menu: at the press point moved 2 pt down.
    /// It is a native popup placed on the screen (#389), so near the window's right and bottom
    /// edges it does not flip: it reaches past the window, as the oracle's (`near_edges`).
    #[test]
    fn the_menu_goes_where_jewels_does() {
        let menu_at = |at: (f32, f32)| {
            let mut rt = crate::tests::runtime::<State>();
            rt.pointer_move(at.0, at.1);
            rt.button_down(at.0, at.1, rune::PointerButton::Secondary);
            rt.button_up(at.0, at.1, rune::PointerButton::Secondary);
            crate::tests::settle(&mut rt);
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ctx_menu")).expect("the menu").rect
        };
        assert_eq!(menu_at((80.0, 60.0)), [80.0, 62.0, 105.5, 119.0]);
        assert_eq!(menu_at((320.0, 40.0)), [320.0, 42.0, 105.5, 119.0]);
        assert_eq!(menu_at((60.0, 170.0)), [60.0, 172.0, 105.5, 119.0]);
        assert_eq!(menu_at((330.0, 175.0)), [330.0, 177.0, 105.5, 119.0]);
    }
}
