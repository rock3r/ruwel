//! Ruwel's popups on one page, for a browser (#1121): a popup that takes no focus, a combo box's list, a menu, a dialog with a
//! list in it, and the input of a speed search. `./web.sh --popups` builds it, and `tests/web/popups.mjs` plays it with the
//! browser's mouse and keys. It also runs on the desktop: `cargo run -p ruwel-parity --example web_popups`.
//!
//! It writes `STATE …` when the state changes, and `RECT <key> x y w h` when a part moves, in window points: to the console in a
//! browser, and to the standard output elsewhere.
use rune::{AppSpec, Cx, El, Tx, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, dialog_popups, opened};
use ruwel::list_selection::SelectionMode;
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::selectable_list::{ListAccess, ListItem, SelectableList};
use ruwel::speed_search::{SearchAccess, SpeedSearch, speed_searchable_lazy_column};
use ruwel::{ButtonKind, HasIx, Icons, Ix, ListComboBoxProps, ListComboState, Theme, button, button::button_tx, list_combo_box, list_combo_box_popup};
use std::cell::RefCell;
use std::collections::HashMap;

struct State { ix: Ix, icons: Icons, hint: bool, city: ListComboState, menu: MenuButtonState, dialog: bool, size: ListComboState, list: SelectableList, search: SpeedSearch, picked: Vec<&'static str> }

impl Default for State {
    fn default() -> Self {
        let fruit = ["apple", "pear", "peach", "plum"].map(|name| ListItem::new(name, name)).to_vec();
        State { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})), hint: false, city: ListComboState::default(), menu: MenuButtonState::default(), dialog: false,
                size: ListComboState::default(), list: SelectableList::new(fruit, SelectionMode::Single), search: SpeedSearch::default(), picked: Vec::new() }
    }
}

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const LIST: ListAccess<State> = ListAccess::new(|s| &s.list, |s| &mut s.list);
const SEARCH: SearchAccess<State> = SearchAccess::new(|s| &s.search, |s| &mut s.search);
const CITY: ListComboBoxProps<State> = ListComboBoxProps::new("city", "city_popup", true, &["Amsterdam", "Berlin", "Cairo"], |s| &s.city, |s| &mut s.city);
const SIZE: ListComboBoxProps<State> = ListComboBoxProps::new("size", "size_popup", true, &["Small", "Medium", "Large"], |s| &s.size, |s| &mut s.size);
const PARTS: [&str; 17] = ["hint", "hint_popup", "city", "city_popup", "city_popup_1", "menu", "menu.menu", "copy", "behind", "open", "dialog", "size", "size_popup", "size_popup_2", "ok", "list", "input"];

#[cfg(target_arch = "wasm32")]
fn write(line: &str) {
    use wasm_bindgen::prelude::wasm_bindgen;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console)]
        fn log(line: &str);
    }
    log(line);
}
#[cfg(not(target_arch = "wasm32"))]
fn write(line: &str) { println!("{line}") }

/// Writes what is not the same as the last time.
fn say(name: &'static str, now: String) {
    thread_local! { static SAID: RefCell<HashMap<&'static str, String>> = RefCell::default(); }
    SAID.with_borrow_mut(|said| if said.get(name) != Some(&now) { write(&format!("{name} {now}")); said.insert(name, now); });
}

fn report(s: &State, cx: &Cx<State>) {
    for name in PARTS {
        let at = cx.window_layout(name).map_or("none".to_string(), |r| r.map(|v| v.to_string()).join(" "));
        say(name, at);
    }
    say("STATE", format!("hint={} city={}/{} menu={} dialog={} size={}/{} search={:?} picked={}", s.hint, s.city.open, s.city.selected, s.menu.open, s.dialog, s.size.open, s.size.selected,
                         s.search.visible.then(|| s.search.input_text()), s.picked.join(",")));
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    report(s, cx);
    let t = &Theme::light();
    let scale = cx.env().scale;
    let item = |key: &'static str, label: &'static str| MenuEntry::Item(MenuItem::new(key, label, move |s: &mut State| s.picked.push(key)));
    let menu = MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).entries(vec![item("cut", "Cut"), item("copy", "Copy")]).icons(&s.icons).view(s, cx, t);
    let plain = |key: &'static str, label: &'static str, press: fn(&mut State, &mut Tx)| button_tx(s, t, key, label, ButtonKind::Outlined, true, press);
    let mut root = col().w_full().h_full().padding(12.0).gap(12.0).fill(t.global_colors.panel_background).preserve_focus_on_press(true)
        .child(row().gap(12.0)
            .child(plain("hint", "Hint", |s, tx| { s.hint = true; ruwel::popup::opened(s, "hint_popup"); tx.instant() }))
            .child(list_combo_box(s, t, Some(&s.icons), scale, CITY)).child(menu.button))
        .child(row().gap(12.0).child(plain("behind", "Behind", |s, _| s.picked.push("behind"))).child(plain("open", "Open", |s, _| { s.dialog = true; opened(s, "dialog") })))
        .child(col().w(160.0).h(100.0).child(speed_searchable_lazy_column(s, cx, t, Some(&s.icons), scale, "list", "input", LIST, SEARCH)));
    if s.hint {
        let handlers = PopupHandlers::dismiss(|s: &mut State, tx: &mut Tx| { s.hint = false; ruwel::popup::closed(s, tx) });
        let place = PopupPlacement::Anchored { anchor: "hint".into(), side: rune::Side::Right, align: rune::Align::Start, gap: 2.0 };
        root = root.child(popup_view(s, cx, "hint_popup", PopupProperties::NOT_FOCUSABLE, handlers, place, |_, _| col().size(80.0, 30.0).fill(Theme::light().popup_container.colors.background)));
    }
    if s.city.open { root = root.child(list_combo_box_popup(s, cx, t, CITY)) }
    root = root.children(menu.menu);
    if !s.dialog { return root }
    root.child(dialog(cx, t, DialogSpec::new("dialog", "Options", 240.0), |s: &mut State, tx: &mut Tx| { s.dialog = false; closed(s, tx) },
                      || list_combo_box(s, t, Some(&s.icons), scale, SIZE),
                      || vec![button(s, t, "ok", "OK", ButtonKind::Default, true, |s: &mut State| s.picked.push("ok"))]))
        .child(dialog_popups(cx, "dialog", || s.size.open.then(|| list_combo_box_popup(s, cx, t, SIZE)).into_iter().collect()))
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    rune::task::start_runners();
    ruwel::fonts::app(AppSpec::new("popups", (420.0, 320.0), State::default, view)).run();
}
