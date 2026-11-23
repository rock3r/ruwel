//! Split buttons: the harness fixture for Jewel's `DefaultSplitButton` and `OutlinedSplitButton`
//! (#114), the same layout as the Jewel oracle's `SplitButtonsFixture.kt`. A light row holds a
//! default (Run) and an outlined (Save) split button, then both disabled; a dark row below holds the
//! same, labelled Debug and Export. Each enabled one opens a menu of two items, a separator and a
//! third item.
//! Scenarios: `scenarios/split_buttons/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::menu::{Dismiss, MenuEntry, MenuItem, MenuProps, MenuState};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::split_button::{SplitButton, SplitButtonKind, split_button, split_button_menu};
use ruwel::{HasIx, Icons, Ix, Theme, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each enabled split button's menu is open: light Run and Save, dark Debug and Export.
    pub open: [bool; 4],
    /// The main clicks, the chevron clicks and the items clicked, in order, by key.
    pub clicked: Vec<&'static str>,
    pub menus: [MenuState; 4],
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 4], clicked: Vec::new(), menus: Default::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One split button: its key, chevron key, menu key, label, kind, and its menu's items by key and
/// text, or none when it is disabled.
struct Split {
    key: &'static str, chevron: &'static str, menu: &'static str, label: &'static str, kind: SplitButtonKind,
    items: Option<[(&'static str, &'static str); 3]>,
}
const fn split(key: &'static str, chevron: &'static str, menu: &'static str, label: &'static str, kind: SplitButtonKind,
               items: Option<[(&'static str, &'static str); 3]>) -> Split {
    Split { key, chevron, menu, label, kind, items }
}
use SplitButtonKind::{Default as D, Outlined as O};
/// The two rows, light then dark: the enabled Run (Debug) and Save (Export), then both disabled.
const ROWS: [[Split; 4]; 2] = [
    [split("sb_run", "sb_run_chevron", "sb_run_menu", "Run", D,
           Some([("sb_run_one", "Run with Profiler"), ("sb_run_two", "Run with Coverage"), ("sb_run_three", "Run Configurations")])),
     split("sb_save", "sb_save_chevron", "sb_save_menu", "Save", O,
           Some([("sb_save_one", "Save with Profiler"), ("sb_save_two", "Save with Coverage"), ("sb_save_three", "Save Configurations")])),
     split("sb_run_off", "sb_run_off_chevron", "sb_run_off_menu", "Run", D, None),
     split("sb_save_off", "sb_save_off_chevron", "sb_save_off_menu", "Save", O, None)],
    [split("dark_sb_run", "dark_sb_run_chevron", "dark_sb_run_menu", "Debug", D,
           Some([("dark_sb_run_one", "Debug with Profiler"), ("dark_sb_run_two", "Debug with Coverage"), ("dark_sb_run_three", "Debug Configurations")])),
     split("dark_sb_save", "dark_sb_save_chevron", "dark_sb_save_menu", "Export", O,
           Some([("dark_sb_save_one", "Export with Profiler"), ("dark_sb_save_two", "Export with Coverage"), ("dark_sb_save_three", "Export Configurations")])),
     split("dark_sb_run_off", "dark_sb_run_off_chevron", "dark_sb_run_off_menu", "Debug", D, None),
     split("dark_sb_save_off", "dark_sb_save_off_chevron", "dark_sb_save_off_menu", "Export", O, None)],
];

/// Each enabled split button's handlers, by its index in `open`: its click, its chevron's click,
/// whether its menu is open, opening it, its menu's state, and its menu's three items.
struct Handlers {
    click: fn(&mut State), chevron: fn(&mut State), is_open: fn(&State) -> bool, open: fn(&mut State),
    close: fn(&mut State), state: fn(&State) -> &MenuState, state_mut: fn(&mut State) -> &mut MenuState, items: [fn(&mut State); 3],
}
macro_rules! handlers {
    ($i:literal, $row:literal, $col:literal) => {
        Handlers {
            click: |s| s.clicked.push(ROWS[$row][$col].key),
            chevron: |s| s.clicked.push(ROWS[$row][$col].chevron),
            is_open: |s| s.open[$i],
            open: |s| { s.open[$i] = true; opened(s, ROWS[$row][$col].menu) },
            close: |s| s.open[$i] = false,
            state: |s| &s.menus[$i],
            state_mut: |s| &mut s.menus[$i],
            items: [|s| s.clicked.push(item(&ROWS[$row][$col], 0)), |s| s.clicked.push(item(&ROWS[$row][$col], 1)),
                    |s| s.clicked.push(item(&ROWS[$row][$col], 2))],
        }
    };
}
fn item(s: &Split, i: usize) -> &'static str { s.items.as_ref().map_or("", |items| items[i].0) }
const HANDLERS: [Handlers; 4] = [handlers!(0, 0, 0), handlers!(1, 0, 1), handlers!(2, 1, 0), handlers!(3, 1, 1)];

/// The index in `open` of the enabled split button at `row`, `col`.
fn index(row: usize, col: usize) -> Option<usize> { (col < 2).then_some(row * 2 + col) }

fn entries(sp: &Split, h: &Handlers) -> Vec<MenuEntry<State>> {
    let Some(items) = sp.items else { return vec![] };
    let item = |i: usize| MenuEntry::Item(MenuItem::new(items[i].0, items[i].1, h.items[i]));
    vec![item(0), item(1), MenuEntry::Separator, item(2)]
}

fn props(sp: &Split, h: &Handlers) -> MenuProps<State> {
    let close = h.close;
    let on_dismiss: Dismiss<State> = Rc::new(move |s: &mut State, _mode, tx| { close(s); closed(s, tx) });
    MenuProps { key: sp.menu.into(), anchor: sp.key.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                state: h.state, state_mut: h.state_mut, on_dismiss }
}

fn button_of(sp: &Split, h: Option<&Handlers>) -> SplitButton<State> {
    let none: fn(&mut State) = |_| {};
    let closed: fn(&State) -> bool = |_| false;
    SplitButton { key: sp.key.into(), chevron_key: sp.chevron.into(), label: sp.label.into(), kind: sp.kind, enabled: h.is_some(),
                  on_click: Rc::new(h.map_or(none, |h| h.click)), on_chevron: Rc::new(h.map_or(none, |h| h.chevron)),
                  open: Rc::new(h.map_or(closed, |h| h.is_open)), on_open: Rc::new(h.map_or(none, |h| h.open)) }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let themes = [Theme::light(), Theme::dark()];
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root);
    for (r, splits) in ROWS.iter().enumerate() {
        let t = &themes[r];
        let mut line = row().w_full().grow(1.0).fill(t.global_colors.panel_background).padding(16.0).gap(8.0).items_start();
        for (c, sp) in splits.iter().enumerate() {
            let h = index(r, c).map(|i| &HANDLERS[i]);
            let b = button_of(sp, h);
            let fallback = &HANDLERS[0];
            line = line.child(split_button(cx, s, t, &s.icons, &b, &props(sp, h.unwrap_or(fallback)), entries(sp, h.unwrap_or(fallback))));
        }
        root = root.child(line);
    }
    for (r, splits) in ROWS.iter().enumerate() {
        for (c, sp) in splits.iter().enumerate() {
            let Some(i) = index(r, c) else { continue };
            if s.open[i] {
                let (h, b) = (&HANDLERS[i], button_of(sp, Some(&HANDLERS[i])));
                root = root.child(split_button_menu(cx, s, &themes[r], &s.icons, &b, props(sp, h), entries(sp, h)));
            }
        }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "split_buttons";
    const SIZE: (f32, f32) = (440.0, 340.0);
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

    fn ev(k: Key) -> KeyEvent { KeyEvent { key: k, mods: Mods::default() } }
    fn press(rt: &mut rune::Runtime<State>, k: Key) { rt.key(ev(k.clone())); rt.key_up(ev(k)); settle(rt); }
    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }

    /// Down held on Run opens its menu once, and its repeats go to the menu, as Jewel's do
    /// (scenario `held_keys`): two repeats focus the second item.
    #[test]
    fn down_held_opens_the_menu_and_its_repeats_move_in_it() {
        let mut rt = runtime::<State>();
        press(&mut rt, Key::Tab);
        rt.key(ev(Key::Down)); settle(&mut rt);
        assert!(rt.state.open[0]);
        // Both repeats in one frame, as the scenario's `key_repeat` step sends them.
        for _ in 0..2 { rt.repeat_key(ev(Key::Down)); }
        settle(&mut rt);
        rt.key_up(ev(Key::Down)); settle(&mut rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sb_run_two"));
    }

    /// A click on the chevron runs its action, opens the menu and focuses the button; a second click
    /// on it is a click outside the open menu, which reaches the chevron, runs its action again, and
    /// then closes the menu, as Jewel's native popup does (scenario `pointer`). A disabled split
    /// button takes no click.
    #[test]
    fn the_chevron_opens_the_menu_and_a_second_click_closes_it() {
        let mut rt = runtime::<State>();
        click(&mut rt, "sb_run_chevron");
        assert_eq!((rt.state.open[0], rt.state.ix.focused.as_deref(), rt.state.clicked.as_slice()), (true, Some("sb_run"), &["sb_run_chevron"][..]));
        click(&mut rt, "sb_run_chevron");
        assert_eq!((rt.state.open[0], rt.state.clicked.as_slice()), (false, &["sb_run_chevron", "sb_run_chevron"][..]));
        click(&mut rt, "sb_run_off_chevron");
        click(&mut rt, "sb_run_off");
        assert_eq!(rt.state.clicked.as_slice(), &["sb_run_chevron", "sb_run_chevron"][..]);
    }

    /// A click on the chevron opens the menu in `Keyboard`, as every native popup starts (each of
    /// Jewel's has an input mode of its own), even after a Space press on the button that the focus
    /// left before the release.
    #[test]
    fn the_chevron_opens_the_menu_in_keyboard() {
        let space = || ev(Key::Text(" ".into()));
        let mut rt = runtime::<State>();
        press(&mut rt, Key::Tab);
        rt.key(space()); settle(&mut rt);
        press(&mut rt, Key::Tab);
        rt.key_up(space()); settle(&mut rt);
        click(&mut rt, "sb_run_chevron");
        assert_eq!((rt.state.open[0], rt.state.menus[0].input_mode), (true, ruwel::menu::InputMode::Keyboard));
    }
}
