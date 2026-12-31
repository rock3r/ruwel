//! Popup menus: the harness fixture for Jewel's `PopupMenu` (#256), the same layout as the Jewel
//! oracle's `PopupMenusFixture.kt`. Each half of the window, light and dark, has an Edit button that
//! opens a menu (`ruwel::menu`) with icons, keybindings, a separator and a disabled item; the dark
//! menu's Copy is selected. Ruwel
//! draws each menu in the one window, under an element keyed `menu` or `dark_menu` at the window
//! root, where the oracle puts the nodes of Jewel's popup root. Scenarios: `scenarios/popup_menus/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::AllIconsKeys;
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
    /// Whether each half's menu is open, light then dark.
    pub open: [bool; 2],
    /// How many times each menu was dismissed.
    pub dismissed: [u32; 2],
    /// The items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    /// Each menu's open submenus: none, as these menus have no submenu.
    pub menus: [MenuState; 2],
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 2], dismissed: [0; 2], clicked: Vec::new(),
                menus: Default::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Each half's keys: the opener, the menu, its container, and its items, as the oracle keys them.
struct Keys { open: &'static str, menu: &'static str, menu_box: &'static str, cut: &'static str, copy: &'static str, paste: &'static str, select_all: &'static str }
const KEYS: [Keys; 2] = [
    Keys { open: "menu_open", menu: "menu", menu_box: "menu_box", cut: "cut", copy: "copy", paste: "paste", select_all: "select_all" },
    Keys { open: "dark_menu_open", menu: "dark_menu", menu_box: "dark_menu_box", cut: "dark_cut", copy: "dark_copy", paste: "dark_paste", select_all: "dark_select_all" },
];

/// What each item's click records, light then dark.
const CLICKS: [[fn(&mut State); 4]; 2] = [
    [|s| s.clicked.push("cut"), |s| s.clicked.push("copy"), |s| s.clicked.push("paste"), |s| s.clicked.push("select_all")],
    [|s| s.clicked.push("dark_cut"), |s| s.clicked.push("dark_copy"), |s| s.clicked.push("dark_paste"), |s| s.clicked.push("dark_select_all")],
];

/// The menu's entries: Cut and Copy with an icon and a keybinding, a separator, a disabled Paste,
/// and Select All. The dark menu's Copy is selected, so it takes the focus as that menu opens.
fn entries(h: usize) -> Vec<MenuEntry<State>> {
    let (k, c) = (&KEYS[h], &CLICKS[h]);
    vec![
        MenuEntry::Item(MenuItem::new(k.cut, "Cut", c[0]).icon(AllIconsKeys::Actions::MenuCut).keybinding(&["⌘", "X"])),
        MenuEntry::Item(MenuItem::new(k.copy, "Copy", c[1]).icon(AllIconsKeys::Actions::Copy).keybinding(&["⌘", "C"]).selected(h == 1)),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::new(k.paste, "Paste", c[2]).keybinding(&["⌘", "V"]).enabled(false)),
        MenuEntry::Item(MenuItem::new(k.select_all, "Select All", c[3]).keybinding(&["⌘", "A"])),
    ]
}

/// Each menu's props: anchored at the start of its Edit button; a dismissal closes it.
fn props(h: usize) -> MenuProps<State> {
    let on_dismiss: Dismiss<State> = if h == 0 {
        Rc::new(|s: &mut State, _, tx| { s.open[0] = false; s.dismissed[0] += 1; closed(s, tx) })
    } else {
        Rc::new(|s: &mut State, _, tx| { s.open[1] = false; s.dismissed[1] += 1; closed(s, tx) })
    };
    let state: fn(&State) -> &MenuState = if h == 0 { |s| &s.menus[0] } else { |s| &s.menus[1] };
    let state_mut: fn(&mut State) -> &mut MenuState = if h == 0 { |s| &mut s.menus[0] } else { |s| &mut s.menus[1] };
    MenuProps { key: KEYS[h].menu.into(), anchor: KEYS[h].open.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: Some(KEYS[h].menu_box.into()),
                state, state_mut, on_dismiss }
}

fn theme(h: usize) -> Theme { if h == 1 { Theme::dark() } else { Theme::light() } }

/// One half: its panel background and its Edit button, which toggles the menu.
fn half(s: &State, h: usize) -> El {
    let t = &theme(h);
    let open: fn(&mut State) = if h == 0 { |s| { s.open[0] = true; opened(s, "menu") } } else { |s| { s.open[1] = true; opened(s, "dark_menu") } };
    let is_open: fn(&State) -> bool = if h == 0 { |s| s.open[0] } else { |s| s.open[1] };
    let b = button(s, t, KEYS[h].open, "Edit", ButtonKind::Outlined, true, open);
    col().w(240.0).h_full().fill(t.global_colors.panel_background).padding(16.0).items_start()
        .child(menu_opener(b, KEYS[h].open, is_open, &props(h), entries(h)))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = row().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root).child(half(s, 0)).child(half(s, 1));
    for h in 0..2 {
        if s.open[h] { root = root.child(popup_menu(cx, s, &theme(h), &s.icons, props(h), entries(h))) }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "popup_menus";
    const SIZE: (f32, f32) = (480.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (h, p) in ["", "dark_"].iter().enumerate() {
            into.insert(format!("{p}menu_shown"), self.open[h].into());
            into.insert(format!("{p}dismissals"), self.dismissed[h].into());
        }
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel::AccessibilityValue;
    use crate::tests::{runtime, settle};
    use rune::{Key, KeyEvent, Mods};

    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }
    fn press(rt: &mut rune::Runtime<State>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
        settle(rt);
    }
    fn rect(rt: &rune::Runtime<State>, k: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect
    }

    /// The widest of the menu's keybinding hints with their parts joined by `join`, measured as
    /// the menu draws a hint: in the body font, on whole lines, at the fixture's 2x.
    fn widest_hint(join: &str) -> f32 {
        struct Hint(String);
        fn view(s: &Hint, _: &mut Cx<Hint>) -> El {
            row().child(rune::text(s.0.clone()).font(Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).key("hint"))
        }
        ["X", "C", "V", "A"].iter().map(|k| {
            let mut rt = ruwel::fonts::runtime(Hint(format!("⌘{join}{k}")), view, (200.0, 40.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("hint")).expect("the hint").rect[2]
        }).fold(0.0, f32::max)
    }

    /// The menu and its items sit where the oracle dumps Jewel's: the popup 2 pt below the Edit
    /// button, 167.5 pt wide, its items 24 pt tall inside its 2 and 7 pt content padding, and the
    /// separator's 9 pt box between Copy and Paste.
    ///
    /// The oracle runs on macOS, where Jewel joins a keybinding's parts with nothing ("⌘C").
    /// Elsewhere Jewel joins them with `+` ("⌘+C", `Menu.kt` 951-956), and Ruwel does the same
    /// (`menu::keybinding_hint`), so there the menu is wider by what `+` adds to the widest hint,
    /// and nothing else changes (#577).
    #[test]
    fn the_menu_and_its_items_sit_where_jewels_do() {
        let mut rt = runtime::<State>();
        click(&mut rt, "menu_open");
        let wider = widest_hint(if cfg!(target_os = "macos") { "" } else { "+" }) - widest_hint("");
        if cfg!(target_os = "macos") { assert_eq!(wider, 0.0); } else { assert!(wider > 0.0, "{wider}"); }
        assert_eq!(rect(&rt, "menu"), [16.0, 46.0, 167.5 + wider, 119.0], "wider by {wider}");
        assert_eq!(rect(&rt, "cut"), [18.0, 53.0, 163.5 + wider, 24.0]);
        assert_eq!(rect(&rt, "copy"), [18.0, 77.0, 163.5 + wider, 24.0]);
        assert_eq!(rect(&rt, "paste"), [18.0, 110.0, 163.5 + wider, 24.0]);
        assert_eq!(rect(&rt, "select_all"), [18.0, 134.0, 163.5 + wider, 24.0]);
    }

    /// Down and Up go past the separator and the disabled Paste, round both ends; Home and End do
    /// nothing; Enter clicks the focused item and closes the menu, and the Edit button has the focus
    /// again. As the oracle measures Jewel.
    #[test]
    fn the_arrows_skip_what_takes_no_focus_and_wrap() {
        let mut rt = runtime::<State>();
        click(&mut rt, "menu_open");
        let mut seen = vec![];
        for k in [Key::Down, Key::Down, Key::Down, Key::Down, Key::Up, Key::Up, Key::Home, Key::End] {
            press(&mut rt, k);
            seen.push(rt.state.ix.focused.clone().map_or("-".to_string(), String::from));
        }
        assert_eq!(seen, ["cut", "copy", "select_all", "cut", "select_all", "copy", "copy", "copy"]);
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.open[0], rt.state.clicked.as_slice(), rt.state.ix.focused.as_deref()), (false, &["copy"][..], Some("menu_open")));
    }

    /// Hovering an item focuses it, a disabled one doesn't take the focus, and the pointer leaving
    /// the items, onto the menu's padding, gives the focus back to the Edit button.
    #[test]
    fn hover_focuses_an_item_and_leaving_clears_it() {
        let mut rt = runtime::<State>();
        click(&mut rt, "menu_open");
        let (x, y) = rt.find("copy").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("copy"));
        let (x, y) = rt.find("paste").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("copy"), "the disabled item takes no focus");
        rt.pointer_move(100.0, 49.0); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("menu_open"));
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("select_all"));
    }

    /// A press on an item shows it pressed; dragged onto another item it clicks nothing, and the
    /// first keeps the focus. A click on the disabled Paste clicks nothing and leaves the menu open.
    /// The items take no role, as Jewel's: Rune's group.
    #[test]
    fn a_press_dragged_off_an_item_or_on_a_disabled_one_clicks_nothing() {
        let mut rt = runtime::<State>();
        click(&mut rt, "menu_open");
        fn role_of(n: &Value, key: &str) -> Option<String> {
            if n["key"] == key { return n["role"].as_str().map(str::to_string) }
            n["children"].as_array()?.iter().find_map(|c| role_of(c, key))
        }
        assert_eq!(role_of(&rt.accessibility_value(), "cut").as_deref(), Some("group"));
        let (x, y) = rt.find("cut").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
        assert_eq!((rt.state.ix.pressed.as_deref(), rt.state.ix.focused.as_deref()), (Some("cut"), Some("cut")));
        let (x2, y2) = rt.find("copy").unwrap();
        rt.pointer_move(x2, y2); settle(&mut rt);
        rt.pointer_up(x2, y2); settle(&mut rt);
        assert_eq!((rt.state.clicked.len(), rt.state.open[0], rt.state.ix.focused.as_deref()), (0, true, Some("cut")));
        click(&mut rt, "paste");
        assert_eq!((rt.state.clicked.len(), rt.state.open[0]), (0, true));
        click(&mut rt, "copy");
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open[0], rt.state.ix.focused.as_deref()), (&["copy"][..], false, Some("menu_open")));
    }

    /// The dark menu's Copy is selected, so it has the focus as that menu opens, as in Jewel, and
    /// Down goes on from it. It has it again each time the menu opens again: Rune's `on_visible`
    /// reports each new item, as the menu's items mount again.
    #[test]
    fn a_selected_item_takes_the_focus_as_the_menu_opens() {
        let mut rt = runtime::<State>();
        click(&mut rt, "dark_menu_open");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_copy"));
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_select_all"));
        press(&mut rt, Key::Text(" ".into()));
        assert!(!rt.state.open[1]);
        for _ in 0..2 {
            click(&mut rt, "dark_menu_open");
            assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_copy"), "Copy has the focus again as the menu opens again");
            press(&mut rt, Key::Escape);
            assert!(!rt.state.open[1]);
        }
    }

    /// `right_press_outside` (#299): the secondary button going down outside the open menu leaves it
    /// open, and its release dismisses it once, as Jewel's native popup does after a click outside
    /// (docs/NATIVE_POPUPS.md); a right-click with the menu closed opens nothing. This fails without
    /// the release observer (rune-popup-outside-click.patch).
    #[test]
    fn a_secondary_click_outside_dismisses_the_menu_as_it_comes_up() {
        let path = format!("{}/../../scenarios/popup_menus/right_press_outside.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = crate::tests::play::<State>(&sc);
        let shown: Vec<bool> = obs.iter().map(|o| o["menu_shown"] == true).collect();
        let dismissals: Vec<u64> = obs.iter().map(|o| o["dismissals"].as_u64().unwrap()).collect();
        assert_eq!(shown, vec![true, true, false, false]);
        assert_eq!(dismissals, vec![0, 0, 1, 1]);
    }
}

