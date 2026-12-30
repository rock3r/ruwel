//! Text context menu: the harness fixture for Jewel's `TextContextMenu`, the same layout and keys as
//! the Jewel oracle's `TextContextMenuFixture.kt`: a text field holding "Hello brave world" and an
//! Other button below it. The field has Jewel's menu (`ruwel::text_context_menu`). Scenarios:
//! `scenarios/text_context_menu/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col};
use ruwel::text_context_menu::{HasTextMenu, TextMenuKeys, TextMenuState, text_context_menu};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, text_field_with_menu, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub edit: TextEdit,
    pub text_menu: TextMenuState<State>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new("Hello brave world"), text_menu: TextMenuState::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasTextMenu for State {
    fn text_menu(&self) -> &TextMenuState<State> { &self.text_menu }
    fn text_menu_mut(&mut self) -> &mut TextMenuState<State> { &mut self.text_menu }
}

/// The field's keys, as the oracle's test tag and derived keys name them.
const KEYS: TextMenuKeys = TextMenuKeys { field: ruwel::UiKey::lit("tcm_field"), menu: ruwel::UiKey::lit("tcm_menu"), cut: ruwel::UiKey::lit("tcm_cut"), copy: ruwel::UiKey::lit("tcm_copy"), paste: ruwel::UiKey::lit("tcm_paste"), select_all: ruwel::UiKey::lit("tcm_select_all") };

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let field = text_field_with_menu(cx, s, &t, KEYS, &s.edit, "", true, |s: &mut State| &mut s.edit).w(200.0).min_w(200.0);
    let other = button(s, &t, "tcm_other", "Other", ButtonKind::Outlined, true, |_: &mut State| {});
    // As in the other menu fixtures: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0).gap(12.0).items_start()
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root).child(field).child(other);
    if let Some(menu) = text_context_menu(cx, s, &t, &s.icons) { root = root.child(menu) }
    root
}

impl Spec for State {
    const NAME: &'static str = "text_context_menu";
    const SIZE: (f32, f32) = (320.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        let (a, b) = self.edit.range();
        into.insert("text".into(), self.edit.text.clone().into());
        into.insert("selection".into(), vec![a, b].into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// After each step of `scenarios/text_context_menu/{name}.json`: what is focused, the field's
    /// selection and text, and whether the menu is open. Each step is played from the scenario's
    /// start, so the state after it can be read.
    fn steps(name: &str) -> Vec<(Option<String>, [usize; 2], String, bool)> {
        let path = format!("{}/../../scenarios/text_context_menu/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let all = sc["steps"].as_array().unwrap();
        (1..=all.len()).map(|n| {
            let (obs, rt) = play::<State>(&serde_json::json!({"name": name, "steps": all[..n]}));
            let o = obs.last().unwrap();
            let sel = o["selection"].as_array().unwrap();
            (o["focused"].as_str().map(str::to_owned), [sel[0].as_u64().unwrap() as usize, sel[1].as_u64().unwrap() as usize],
             o["text"].as_str().unwrap().to_owned(), rt.state.text_menu.open.is_some())
        }).collect()
    }

    fn t(focused: Option<&str>, sel: [usize; 2], text: &str, open: bool) -> (Option<String>, [usize; 2], String, bool) {
        (focused.map(str::to_owned), sel, text.to_owned(), open)
    }

    const TEXT: &str = "Hello brave world";

    /// Each scenario's steps as the headless oracle measures Jewel's: a right press moves no focus,
    /// selects the word under the pointer outside the selection and keeps the selection inside it;
    /// Copy leaves the caret at the selection's end, Cut removes it, and Select all selects the
    /// whole text without focusing the field.
    #[test]
    fn the_text_menu_takes_the_steps_jewels_does() {
        let f = Some("tcm_field");
        assert_eq!(steps("caret"), [t(None, [6, 11], TEXT, true), t(None, [6, 11], TEXT, false)]);
        assert_eq!(steps("in_selection"), [t(f, [6, 11], TEXT, false), t(f, [6, 11], TEXT, true), t(f, [11, 11], TEXT, false)]);
        assert_eq!(steps("outside_selection"), [t(f, [0, 5], TEXT, false), t(f, [12, 17], TEXT, true), t(f, [12, 17], TEXT, false)]);
        assert_eq!(steps("cut"), [t(f, [6, 11], TEXT, false), t(f, [6, 11], TEXT, true), t(f, [6, 6], "Hello  world", false)]);
        // Down focuses Cut, so the field loses the focus to its own menu and keeps its selection.
        assert_eq!(steps("cut_keyboard"), [t(f, [6, 11], TEXT, false), t(f, [6, 11], TEXT, true), t(Some("tcm_cut"), [6, 11], TEXT, true),
                                           t(f, [6, 6], "Hello  world", false)]);
        // A click outside the open menu reaches Other, which takes the focus, then closes the menu,
        // as Jewel's native popup does: the field loses the focus and its selection collapses.
        assert_eq!(steps("menu_outside"), [t(f, [6, 11], TEXT, false), t(f, [6, 11], TEXT, true), t(Some("tcm_cut"), [6, 11], TEXT, true),
                                           t(Some("tcm_other"), [11, 11], TEXT, false)]);
        let o = Some("tcm_other");
        assert_eq!(steps("select_all"), [t(o, [17, 17], TEXT, false), t(o, [6, 11], TEXT, true), t(o, [0, 17], TEXT, false)]);
    }

    /// With a clipboard (Rune's in memory here; the headless runs have none), Cut puts the word on
    /// it, and the next menu has Paste enabled, which puts it back where the press set the
    /// selection. A menu opened with an empty clipboard has Paste disabled, as Jewel's.
    #[test]
    fn cut_and_paste_go_through_the_clipboard() {
        use crate::tests::{runtime, settle};
        use rune::PointerButton;
        let board = rune::clipboard::memory();
        let mut rt = runtime::<State>();
        rt.use_clipboard(&board);
        settle(&mut rt);
        let right = |rt: &mut rune::Runtime<State>, x: f32| { rt.pointer_move(x, 30.0); rt.button_down(x, 30.0, PointerButton::Secondary); rt.button_up(x, 30.0, PointerButton::Secondary); settle(rt) };
        let click = |rt: &mut rune::Runtime<State>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); settle(rt); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt)
        };
        right(&mut rt, 75.0);
        assert!(rt.state.text_menu.open.is_some() && !rt.state.text_menu.can_paste, "an empty clipboard: Paste disabled");
        click(&mut rt, "tcm_cut");
        assert_eq!((rt.state.edit.text.as_str(), board.text().as_deref().map(String::as_str)), ("Hello  world", Some("brave")));
        right(&mut rt, 115.0);
        assert!(rt.state.text_menu.can_paste, "text on the clipboard: Paste enabled");
        assert_eq!(rt.state.edit.range(), (7, 12), "the press selected world");
        click(&mut rt, "tcm_paste");
        assert_eq!(rt.state.edit.text, "Hello  brave");
        assert!(rt.state.text_menu.open.is_none());
    }

    /// Paste from the menu takes the clipboard's text as a paste from the keyboard does: the field
    /// is single-line, so each line break becomes a space (`TextEdit::paste` sanitises it), as
    /// `text_field_exposes_single_line_role_and_joins_pasted_lines` checks for the keyboard.
    #[test]
    fn paste_from_the_menu_joins_lines_in_a_single_line_field() {
        use crate::tests::{runtime, settle};
        use rune::PointerButton;
        let board = rune::clipboard::memory();
        board.set_text("a\nb");
        let mut rt = runtime::<State>();
        rt.use_clipboard(&board);
        settle(&mut rt);
        rt.pointer_move(75.0, 30.0); rt.button_down(75.0, 30.0, PointerButton::Secondary); rt.button_up(75.0, 30.0, PointerButton::Secondary); settle(&mut rt);
        let (x, y) = rt.find("tcm_paste").expect("the menu's Paste");
        rt.pointer_move(x, y); settle(&mut rt); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!(rt.state.edit.text, "Hello a b world", "brave, which the press selected, replaced by the text with a space for its line break");
    }
}
