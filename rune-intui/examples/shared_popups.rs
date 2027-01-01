//! A window whose tooltip, combo box list, menu, submenu, context menu and menu bar Rune's own popup host shows
//! (`ruwel::shared_popup`, #915). `trials/shared-popups/` drives it on a real X11 and Wayland desktop, and
//! `tests/shared_popups.rs` without one.
//!
//! It prints each change of its state, and the place of each part, in window points, when it moves.
//! The scripts find the window by the magenta square in its corner.
use rune::{App, AppSpec, Cx, El, Tx, col, el, row, text};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem, MenuProps, MenuState, Submenu};
use ruwel::menu_bar::{BarEntry, BarItem, BarMenu, MenuBarState};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties};
use ruwel::{ButtonKind, HasIx, Icons, Ix, ListComboBoxProps, ListComboState, Theme, TextField, TooltipState, button, button::button_tx, popup};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (420.0, 260.0);

pub struct State {
    ix: Ix,
    icons: Icons,
    pub tip: TooltipState,
    pub city: ListComboState,
    pub menu: MenuButtonState,
    pub context: Option<(f32, f32)>,
    context_menu: MenuState,
    pub bar: MenuBarState<State>,
    pub picked: Vec<&'static str>,
    pub find: bool,
    pub query: rune::TextEdit,
    /// Makes the popup with the text field higher, and gives the menu one more item, at the top.
    pub more: bool,
}

impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), tip: TooltipState::default(), city: ListComboState::default(), menu: MenuButtonState::default(),
                context: None, context_menu: MenuState::default(), bar: MenuBarState::default(), picked: Vec::new(), find: false, query: rune::TextEdit::default(), more: false }
    }
}

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The parts whose places the scripts read, in the window and in each popup.
const PARTS: [&str; 6] = ["corner", "tipped", "city", "menu", "area", "find"];
const IN_POPUPS: [(&str, &[&str]); 6] = [("tip", &["tip"]), ("city_popup", &["city_popup_2", "city_popup_15"]), ("menu.menu", &["cut", "copy", "more", "paste"]), ("more_popup", &["one", "two"]), ("context", &["cut", "copy"]), ("find_popup", &["query", "go", "space"])];

fn say_place(name: &'static str, r: [f32; 4]) {
    if PLACES.with_borrow_mut(|p| p.insert(name, r)) != Some(r) { println!("RECT {name} {} {} {} {}", r[0], r[1], r[2], r[3]) }
}

fn say_places_in_popups(s: &mut State) {
    for (popup, parts) in IN_POPUPS {
        let Some(id) = ruwel::shared_popup::id::<State>(popup) else { continue };
        let host = s.ix.popups.host();
        let Some(at) = host.root_relative_rect(id) else { continue };
        for e in host.popup_elements(id) {
            if let Some(name) = parts.iter().find(|p| e.key.as_deref() == Some(**p)) { say_place(name, [at.x() + e.rect[0], at.y() + e.rect[1], e.rect[2], e.rect[3]]) }
        }
    }
}

thread_local! { static PLACES: std::cell::RefCell<std::collections::HashMap<&'static str, [f32; 4]>> = std::cell::RefCell::default(); }

const CITIES: &[&str] = &["Amsterdam", "Berlin", "Cairo", "Dublin", "Edinburgh", "Florence", "Geneva", "Helsinki", "Istanbul", "Jakarta", "Kyoto", "Lisbon", "Madrid", "Nairobi", "Oslo", "Paris"];
const CITY: ListComboBoxProps<State> = ListComboBoxProps::new("city", "city_popup", true, CITIES, |s| &s.city, |s| &mut s.city);

fn bar_menus() -> Vec<BarMenu<State>> {
    let item = |key: &'static str, label: &'static str| BarEntry::Item(BarItem::new(key, label, move |s: &mut State| s.picked.push(key)));
    vec![BarMenu::new("File", vec![item("open", "Open"), item("save", "Save")]), BarMenu::new("Help", vec![item("about", "About")])]
}

fn entries() -> Vec<MenuEntry<State>> {
    let item = |key: &'static str, label: &'static str| MenuEntry::Item(MenuItem::new(key, label, move |s: &mut State| s.picked.push(key)));
    vec![item("cut", "Cut"), item("copy", "Copy"), MenuEntry::Submenu(Submenu::new("more", "more_popup", "More", vec![item("one", "One"), item("two", "Two")])), item("paste", "Paste")]
}

/// Prints the state when it is not the one that was printed last: from the view too, as nothing may poll after the last change.
fn say(s: &State) {
    thread_local! { static SAID: std::cell::RefCell<String> = std::cell::RefCell::default(); }
    let now = format!("STATE tip={} city={}/{} menu={}/{:?} context={} focus={:?} hover={:?} picked={:?} find={} query={:?}", s.tip.visible(s.ix.presses), s.city.open, s.city.selected, s.menu.open, s.menu.menu,
                      s.context.is_some(), s.ix.focused, s.ix.hovered, s.picked, s.find, s.query.text.to_string());
    SAID.with_borrow_mut(|said| if *said != now { println!("{now}"); *said = now });
}

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let presses = s.ix.presses;
    let (changed, next) = s.tip.poll(&Theme::light().tooltip, clock, presses);
    if let Some(at) = next { tx.wake_at(at) }
    say(s);
    say_places_in_popups(s);
    changed
}

fn find_handlers() -> PopupHandlers<State> { PopupHandlers::dismiss(|s: &mut State, tx: &mut Tx| { s.find = false; popup::closed(s, tx) }) }

/// A popup of the app's own with a text field, which has the focus as the popup opens.
fn find_popup(s: &State, cx: &Cx<State>) -> El {
    let content = |s: &State, _: &Cx<State>| {
        let t = &Theme::light();
        col().w(180.0).padding(8.0).gap(6.0).fill(t.popup_container.colors.background)
        .child(TextField::new("query").placeholder("Find").on_edit(|s: &mut State| &mut s.query).view(s, t, &s.query))
        .child(button(s, t, "go", "Go", ButtonKind::Outlined, true, |s: &mut State| s.picked.push("go")))
        .children(s.more.then(|| el().key("space").h(30.0).on_drag(|_: &mut State, _, _| {})))
    };
    popup::popup_view(s, cx, "find_popup", PopupProperties::FOCUSABLE, find_handlers(), PopupPlacement::Anchored { anchor: "find".into(), side: rune::Side::Bottom, align: rune::Align::Start, gap: 2.0 }, content)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    say(s);
    let t = &Theme::light();
    let scale = cx.env().scale;
    for name in PARTS {
        if let Some(r) = cx.window_layout(name) { say_place(name, r) }
    }
    let mut items = entries();
    if s.more { items.insert(0, MenuEntry::Item(MenuItem::new("new", "New", |s: &mut State| s.picked.push("new")))) }
    let menu = MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).entries(items).icons(&s.icons).view(s, cx, t);
    let bar = ruwel::menu_bar::window_bar(cx, s, t, &s.icons, "bar", |s| &s.bar, |s| &mut s.bar, bar_menus());
    let area = ruwel::context_menu::context_menu_area(cx, s, el().w_full().h(60.0).fill(t.global_colors.borders.normal), "area", |s: &mut State, at| { s.context = Some(at); popup::opened(s, "context") });
    let tipped = ruwel::tooltip_area(&t.tooltip, |s: &mut State| &mut s.tip, el().key("tipped").size(90.0, 24.0).fill(t.global_colors.borders.normal));
    let find = button_tx(s, t, "find", "Find", ButtonKind::Outlined, true, |s: &mut State, tx: &mut Tx| if !s.find { s.find = true; popup::opened(s, "find_popup"); tx.focus("query", false) });
    let mut root = col().w_full().h_full().padding(16.0).gap(16.0).fill(t.global_colors.panel_background).preserve_focus_on_press(true)
        .child(row().gap(16.0).child(tipped).child(ruwel::list_combo_box(s, t, Some(&s.icons), scale, CITY)).child(menu.button))
        .child(area)
        .child(row().gap(16.0).center_y().child(text("Text").color(t.content_color)).child(bar.bar).child(popup::button_opener(find, "find", |s: &State| s.find, PopupProperties::FOCUSABLE, find_handlers())));
    root = root.child(el().key("corner").absolute(0.0, 0.0).size(12.0, 12.0).fill(rune::color::hex("#FF00FF").expect("a colour")));
    if s.city.open { root = root.child(ruwel::list_combo_box_popup(s, cx, t, CITY)) }
    root = root.children(menu.menu).children(ruwel::tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "tipped", "tip", &s.tip, || ruwel::tooltip_text(t, &t.tooltip, scale, "A tooltip")));
    root = root.children(bar.menu).children(s.find.then(|| find_popup(s, cx)));
    if let Some(at) = s.context {
        let props = MenuProps { key: "context".into(), anchor: "area".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
            state: ruwel::menu::menu_state(|s: &State| &s.context_menu), state_mut: ruwel::menu::menu_state_mut(|s: &mut State| &mut s.context_menu),
            on_dismiss: Rc::new(|s: &mut State, _, tx: &mut Tx| { s.context = None; popup::closed(s, tx) }) };
        root = root.child(ruwel::context_menu::context_menu(cx, s, t, &s.icons, props, at, entries()));
    }
    root
}

pub fn app() -> App<State> {
    ruwel::shared_popup::connect(ruwel::fonts::app(AppSpec { poll: Some(poll), ..AppSpec::new("shared popups", SIZE, State::default, view) }))
}

#[allow(dead_code)]
fn main() { app().run() }
