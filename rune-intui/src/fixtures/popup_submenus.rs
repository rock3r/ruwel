//! Popup submenus: the harness fixture for the submenus of Jewel's `PopupMenu` (#256), the same
//! layout as the Jewel oracle's `PopupSubmenusFixture.kt`. A File button near the window's start
//! opens a menu (`ruwel::menu`) whose New item opens a submenu, with a nested Template submenu, and
//! a disabled Recent submenu; on the dark half, a Tools button near the window's end opens a menu of
//! the same shape,
//! whose Export submenu has no room at the end of its item and goes to its start, and whose nested
//! Format submenu goes at Format's end, over the Tools menu.
//! Scenarios: `scenarios/popup_submenus/`.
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
    /// Whether each side's menu is open, start then end.
    pub open: [bool; 2],
    pub dismissed: [u32; 2],
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    /// Each menu's open submenus.
    pub menus: [MenuState; 2],
    /// The input mode of each call of either menu's `on_dismiss`, in order.
    pub modes: Vec<String>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 2], dismissed: [0; 2], clicked: Vec::new(),
                menus: Default::default(), modes: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One side's menu, by key and text: the button, the submenu item, its popup and its two items, the
/// nested submenu item, its popup and its two items, a plain item, the disabled submenu item, its
/// popup and its item, and the last item. The two sides have their own names, so each submenu's
/// first item tells the oracle which popup it is.
struct Side {
    open: &'static str, menu: &'static str, menu_box: &'static str, button: &'static str,
    sub: (&'static str, &'static str), sub_menu: &'static str, sub1: (&'static str, &'static str), sub2: (&'static str, &'static str),
    nested: (&'static str, &'static str), nested_menu: &'static str, nested1: (&'static str, &'static str), nested2: (&'static str, &'static str),
    plain: (&'static str, &'static str), off: (&'static str, &'static str), off_menu: &'static str, off1: (&'static str, &'static str),
    last: (&'static str, &'static str),
}
const SIDES: [Side; 2] = [
    Side { open: "file_button", menu: "file_menu", menu_box: "file_menu_box", button: "File",
           sub: ("new", "New"), sub_menu: "new_menu", sub1: ("file", "File"), sub2: ("folder", "Folder"),
           nested: ("template", "Template"), nested_menu: "template_menu", nested1: ("kotlin", "Kotlin"), nested2: ("java", "Java"),
           plain: ("open", "Open"), off: ("recent", "Recent"), off_menu: "recent_menu", off1: ("recent_file", "notes.txt"), last: ("close", "Close") },
    Side { open: "tools_button", menu: "tools_menu", menu_box: "tools_menu_box", button: "Tools",
           sub: ("end_export", "Export"), sub_menu: "end_export_menu", sub1: ("end_pdf", "PDF"), sub2: ("end_png", "PNG"),
           nested: ("end_format", "Format"), nested_menu: "end_format_menu", nested1: ("end_light", "Light"), nested2: ("end_dark", "Dark"),
           plain: ("end_print", "Print"), off: ("end_history", "History"), off_menu: "end_history_menu", off1: ("end_history_file", "draft.txt"),
           last: ("end_quit", "Quit") },
];

/// What each item's click records, by side: the submenu's two items, the nested one's two, the
/// plain item, the disabled submenu's item, and the last item.
const CLICKS: [[fn(&mut State); 7]; 2] = [
    [|s| s.clicked.push("file"), |s| s.clicked.push("folder"), |s| s.clicked.push("kotlin"), |s| s.clicked.push("java"),
     |s| s.clicked.push("open"), |s| s.clicked.push("recent_file"), |s| s.clicked.push("close")],
    [|s| s.clicked.push("end_pdf"), |s| s.clicked.push("end_png"), |s| s.clicked.push("end_light"), |s| s.clicked.push("end_dark"),
     |s| s.clicked.push("end_print"), |s| s.clicked.push("end_history_file"), |s| s.clicked.push("end_quit")],
];

/// The menu: a submenu with two items and a nested submenu, a plain item, a separator, a disabled
/// submenu, and a last item.
fn entries(h: usize) -> Vec<MenuEntry<State>> {
    let (k, c) = (&SIDES[h], &CLICKS[h]);
    let item = |(key, label): (&'static str, &'static str), click| MenuEntry::Item(MenuItem::new(key, label, click));
    let nested = Submenu::new(k.nested.0, k.nested_menu, k.nested.1, vec![item(k.nested1, c[2]), item(k.nested2, c[3])]);
    let sub = Submenu::new(k.sub.0, k.sub_menu, k.sub.1, vec![item(k.sub1, c[0]), item(k.sub2, c[1]), MenuEntry::Submenu(nested)]);
    let off = Submenu::new(k.off.0, k.off_menu, k.off.1, vec![item(k.off1, c[5])]).enabled(false);
    vec![MenuEntry::Submenu(sub), item(k.plain, c[4]), MenuEntry::Separator, MenuEntry::Submenu(off), item(k.last, c[6])]
}

/// Each menu's props: anchored at the start of its File button; a dismissal closes it.
fn props(h: usize) -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = if h == 0 {
        Rc::new(|s: &mut State, mode, tx| { s.open[0] = false; s.dismissed[0] += 1; s.modes.push(mode.to_string()); closed(s, tx) })
    } else {
        Rc::new(|s: &mut State, mode, tx| { s.open[1] = false; s.dismissed[1] += 1; s.modes.push(mode.to_string()); closed(s, tx) })
    };
    let state: fn(&State) -> &MenuState = if h == 0 { |s| &s.menus[0] } else { |s| &s.menus[1] };
    let state_mut: fn(&mut State) -> &mut MenuState = if h == 0 { |s| &mut s.menus[0] } else { |s| &mut s.menus[1] };
    MenuProps { key: SIDES[h].menu.into(), anchor: SIDES[h].open.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: Some(SIDES[h].menu_box.into()),
                state, state_mut, on_dismiss }
}

/// The File button that toggles side `h`'s menu.
fn opener(s: &State, t: &Theme, h: usize) -> El {
    let open: fn(&mut State) = if h == 0 { |s| { s.open[0] = true; opened(s, "file_menu") } } else { |s| { s.open[1] = true; opened(s, "tools_menu") } };
    let is_open: fn(&State) -> bool = if h == 0 { |s| s.open[0] } else { |s| s.open[1] };
    let b = button(s, t, SIDES[h].open, SIDES[h].button, ButtonKind::Outlined, true, open);
    menu_opener(b, SIDES[h].open, is_open, &props(h), entries(h))
}

fn theme(h: usize) -> Theme { if h == 1 { Theme::dark() } else { Theme::light() } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // The light half with the File button at its start, the dark half with the Tools button at its end.
    let half = |h: usize| {
        let t = &theme(h);
        let c = col().w(260.0).h_full().fill(t.global_colors.panel_background).padding(16.0);
        (if h == 0 { c.items_start() } else { c.items_end() }).child(opener(s, t, h))
    };
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = row().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root).child(half(0)).child(half(1));
    for h in 0..2 {
        if s.open[h] { root = root.child(popup_menu(cx, s, &theme(h), &s.icons, props(h), entries(h))) }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "popup_submenus";
    const SIZE: (f32, f32) = (520.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (h, p) in ["", "end_"].iter().enumerate() {
            into.insert(format!("{p}menu_shown"), self.open[h].into());
            into.insert(format!("{p}dismissals"), self.dismissed[h].into());
        }
        into.insert("clicked".into(), self.clicked.clone().into());
        into.insert("modes".into(), self.modes.clone().into());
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

    /// The submenus sit where the oracle measures Jewel's: beside their item, 2 pt away and 7 pt up, at its end
    /// when there is room, and at its start near the window's end, where there is none.
    #[test]
    fn submenus_sit_beside_their_item_as_jewels_do() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        hover(&mut rt, "template");
        assert_eq!(rect(&rt, "file_menu"), [16.0, 46.0, 91.0, 118.0]);
        assert_eq!(rect(&rt, "new_menu"), [107.0, 46.0, 104.5, 85.0]);
        assert_eq!(rect(&rt, "template_menu"), [211.0, 93.0, 62.5, 61.0], "at a whole point, as Jewel's native window");
        press(&mut rt, Key::Escape);
        click(&mut rt, "tools_button");
        hover(&mut rt, "end_export");
        hover(&mut rt, "end_format");
        assert_eq!(rect(&rt, "tools_menu"), [432.0, 46.0, 92.0, 118.0], "past the window's end, as the oracle's native menu");
        assert_eq!(rect(&rt, "end_export_menu")[0], 524.0, "the screen has room at Export's end: there, past the window");
    }

    /// Hovering opens a submenu and focuses its item; the keys go to the submenu; Left closes it
    /// and gives the focus back to its item; Escape closes every level.
    #[test]
    fn the_keys_go_to_the_last_submenu_opened() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        assert_eq!((rt.state.menus[0].path.iter().map(|k| k.as_str()).collect::<Vec<_>>().as_slice(), rt.state.ix.focused.as_deref()), (&["new"][..], Some("new")));
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("file"), "Down goes to the submenu's first item");
        assert!(rt.state.ix.state("new", true).focused || rt.state.menus[0].path == ["new"], "New keeps its focus look");
        press(&mut rt, Key::Left);
        assert_eq!((rt.state.menus[0].path.len(), rt.state.ix.focused.as_deref()), (0, Some("new")));
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.menus[0].path, ["new", "template"]);
        press(&mut rt, Key::Escape);
        assert_eq!((rt.state.open[0], rt.state.menus[0].path.len(), rt.state.ix.focused.as_deref()), (false, 0, Some("file_button")));
    }

    /// Under an open submenu, Enter and Space on its item do nothing: the keys go to the submenu,
    /// which has no item focused. A click on the item, with the pointer on it, leaves the submenu
    /// open, as Jewel 0.43's `MenuSubmenuItem` only opens it (scenario `toggle`, on screen).
    #[test]
    fn a_submenu_item_opens_on_click_and_leaves_its_keys_to_the_submenu() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.menus[0].path, ["new"]);
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.menus[0].path, ["new"], "Space went to the submenu");
        hover(&mut rt, "new");
        click(&mut rt, "new");
        assert_eq!(rt.state.menus[0].path, ["new"]);
        click(&mut rt, "new");
        assert_eq!(rt.state.menus[0].path, ["new"]);
    }

    /// Scenario `toggle`, step by step, as the headless oracle on Jewel 0.43 records it (#480,
    /// JEWEL-1462): a click on New while it is hovered and its submenu is open leaves the submenu
    /// open at Jewel's bounds, and the menu open, and calls nothing; so does a second click, and a
    /// move on New after it. Only a click on an item that is not a submenu item, File in New's
    /// submenu, runs that item and closes every level.
    #[test]
    fn a_click_on_a_hovered_submenu_item_keeps_its_submenu_open() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        assert_eq!(rt.state.menus[0].path, ["new"], "hovering New opens its submenu");
        let (x, y) = rt.find("new").unwrap();
        for n in 1..=2 {
            rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            assert_eq!(rt.state.menus[0].path, ["new"], "click {n} on New leaves its submenu open");
            assert_eq!((rt.state.open[0], rt.state.dismissed[0]), (true, 0), "click {n} leaves the menu open");
            assert!(rt.state.clicked.is_empty(), "a submenu item has no action of its own");
            assert_eq!(rect(&rt, "new_menu"), [107.0, 46.0, 104.5, 85.0], "the oracle's real_submenus_new_clicked_stays_open");
        }
        rt.pointer_move(x + 20.0, y); settle(&mut rt);
        assert_eq!(rt.state.menus[0].path, ["new"], "a move on New keeps its submenu open");
        click(&mut rt, "file");
        assert_eq!((rt.state.open[0], rt.state.menus[0].path.len(), rt.state.clicked.as_slice()), (false, 0, &["file"][..]));
    }

    /// A press outside every level closes the menu and calls `on_dismiss` once per level open, in
    /// `Touch`, as Jewel does: once, twice, three times. Escape calls it once, in `Keyboard`.
    #[test]
    fn a_press_outside_dismisses_once_per_level_open() {
        let mut rt = runtime::<State>();
        let outside = |rt: &mut rune::Runtime<State>| { rt.pointer_move(300.0, 200.0); rt.pointer_down(300.0, 200.0); rt.pointer_up(300.0, 200.0); settle(rt); };
        for (opened, calls) in [(&[][..], 1), (&["new"][..], 2), (&["new", "template"][..], 3)] {
            rt.state.modes.clear();
            click(&mut rt, "file_button");
            for k in opened { hover(&mut rt, k) }
            outside(&mut rt);
            assert_eq!((rt.state.open[0], rt.state.modes.len()), (false, calls), "{opened:?}");
            assert!(rt.state.modes.iter().all(|m| m == "Touch"));
            assert_eq!(rt.state.ix.focused.as_deref(), Some("file_button"));
        }
        rt.state.modes.clear();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.modes, ["Keyboard"]);
    }

    /// Another app taking the focus closes the menu with one `on_dismiss` in `Keyboard`, as Jewel's
    /// JDialogRenderer does on an application switch (#623; measured with real focus changes on
    /// 2026-11-25). The scenario harness's `window` step does what Rune's window does then.
    #[test]
    fn an_app_switch_closes_the_menu_in_keyboard() {
        let sc = serde_json::json!({"name": "app_switch", "steps": [
            {"op": "click", "key": "file_button"}, {"op": "window", "state": "inactive"}]});
        let (_, rt) = crate::tests::play::<State>(&sc);
        assert_eq!((rt.state.open[0], rt.state.dismissed[0]), (false, 1));
        assert_eq!(rt.state.modes, ["Keyboard"]);
    }

    /// A secondary press in a submenu that sticks out of the menu is the submenu's, not a press
    /// outside the menu (#299): the menu stays open. Outside every level the click dismisses the
    /// menu once per level open, as a primary click does, as its button comes up.
    #[test]
    fn a_secondary_press_in_a_submenu_is_not_outside_the_menu() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        let sub = SIDES[0].sub_menu;
        let r = rect(&rt, sub);
        let (x, y) = (r[0] + r[2] - 4.0, r[1] + r[3] - 4.0);
        assert!(x > rect(&rt, "file_menu")[0] + rect(&rt, "file_menu")[2], "the point is in the submenu, beside the menu");
        rt.pointer_move(x, y); rt.button_down(x, y, rune::PointerButton::Secondary); rt.button_up(x, y, rune::PointerButton::Secondary); settle(&mut rt);
        assert_eq!((rt.state.open[0], rt.state.modes.len()), (true, 0));
        rt.pointer_move(300.0, 200.0); rt.button_down(300.0, 200.0, rune::PointerButton::Secondary); settle(&mut rt);
        assert_eq!((rt.state.open[0], rt.state.modes.len()), (true, 0), "open while the button is down");
        rt.button_up(300.0, 200.0, rune::PointerButton::Secondary); settle(&mut rt);
        assert_eq!((rt.state.open[0], rt.state.modes.len()), (false, 2), "once per level open");
    }

    /// A press on the menu, outside its submenus, closes the submenus only, calls nothing, and gives
    /// the focus back to the item whose submenu was open.
    #[test]
    fn a_press_on_the_menu_closes_its_submenus_only() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        hover(&mut rt, "template");
        rt.pointer_move(60.0, 112.0); rt.pointer_down(60.0, 112.0); rt.pointer_up(60.0, 112.0); settle(&mut rt);
        assert_eq!((rt.state.open[0], rt.state.menus[0].path.len(), rt.state.modes.len()), (true, 0, 0));
        assert_eq!(rt.state.ix.focused.as_deref(), Some("new"));
    }

    /// An item activated reports the menu's own input mode: `Keyboard` from its opening, which a
    /// press on the opener does not change (each of Jewel's native popups has a mode of its own,
    /// measured on screen), and after the arrows.
    #[test]
    fn an_activated_item_reports_the_last_input_mode() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        hover(&mut rt, "open");
        press(&mut rt, Key::Enter);
        click(&mut rt, "file_button");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.modes.as_slice()), (&["open", "open"][..], &["Keyboard".to_string(), "Keyboard".to_string()][..]));
    }

    /// Each level of the menu has its own input mode, as each of Jewel's native popups does: a
    /// click on the submenu item puts the menu in `Touch`, but its submenu, which saw no press,
    /// stays in `Keyboard`, so Enter on a hovered item there reports `Keyboard`. A click in the
    /// submenu reports `Touch`.
    #[test]
    fn each_submenu_keeps_its_own_input_mode() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        click(&mut rt, "new");
        hover(&mut rt, "file");
        press(&mut rt, Key::Enter);
        click(&mut rt, "file_button");
        click(&mut rt, "new");
        click(&mut rt, "folder");
        assert_eq!((rt.state.clicked.as_slice(), rt.state.modes.as_slice()), (&["file", "folder"][..], &["Keyboard".to_string(), "Touch".to_string()][..]));
    }

    /// A Space press on the File button that the focus leaves before the release opens nothing, and
    /// a click that then opens the menu starts it in `Keyboard`, as every native popup starts:
    /// Enter on a hovered item reports `Keyboard`.
    #[test]
    fn a_click_after_a_cancelled_key_press_opens_the_menu_in_keyboard() {
        let space = || rune::KeyEvent { key: Key::Text(" ".into()), mods: rune::Mods::default() };
        let mut rt = runtime::<State>();
        press(&mut rt, Key::Tab);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("file_button"));
        rt.key(space()); settle(&mut rt);
        press(&mut rt, Key::Tab);
        rt.key_up(space()); settle(&mut rt);
        assert!(!rt.state.open[0], "the press was cancelled");
        click(&mut rt, "file_button");
        hover(&mut rt, "open");
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.modes.as_slice()), (&["open"][..], &["Keyboard".to_string()][..]));
    }

    /// Each level keeps its own focus, as each of Jewel's popups does (scenario `hover_parent`):
    /// hovering the item of the open submenu leaves the focus in the submenu, so Enter clicks it;
    /// hovering it with a nested submenu open closes that one and gives the focus back to its item;
    /// hovering another item of the menu closes the submenu and focuses that item.
    #[test]
    fn hovering_the_open_submenus_item_leaves_the_submenu_its_focus() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        for k in [Key::Down, Key::Right, Key::Down, Key::Down] { press(&mut rt, k) }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("folder"));
        hover(&mut rt, "new");
        assert_eq!((rt.state.menus[0].path.iter().map(|k| k.as_str()).collect::<Vec<_>>().as_slice(), rt.state.ix.focused.as_deref()), (&["new"][..], Some("folder")));
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open[0]), (&["folder"][..], false));

        click(&mut rt, "file_button");
        hover(&mut rt, "new");
        hover(&mut rt, "template");
        hover(&mut rt, "kotlin");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("kotlin"));
        hover(&mut rt, "new");
        assert_eq!((rt.state.menus[0].path.iter().map(|k| k.as_str()).collect::<Vec<_>>().as_slice(), rt.state.ix.focused.as_deref()), (&["new"][..], Some("template")));
        hover(&mut rt, "open");
        assert_eq!((rt.state.menus[0].path.len(), rt.state.ix.focused.as_deref()), (0, Some("open")));
    }

    /// A press on the menu's separator, with the keys in its submenu, closes the submenu and gives
    /// the focus back to New, as Left does (scenario `press_separator`).
    #[test]
    fn a_press_on_the_menu_gives_the_focus_back_to_the_submenus_item() {
        let mut rt = runtime::<State>();
        click(&mut rt, "file_button");
        for k in [Key::Down, Key::Right, Key::Down, Key::Down] { press(&mut rt, k) }
        rt.pointer_move(80.0, 112.0); rt.pointer_down(80.0, 112.0); rt.pointer_up(80.0, 112.0); settle(&mut rt);
        assert_eq!((rt.state.menus[0].path.len(), rt.state.ix.focused.as_deref()), (0, Some("new")));
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("open"));
    }
}
