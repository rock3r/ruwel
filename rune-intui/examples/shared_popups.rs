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
use ruwel::{HasIx, Icons, Ix, ListComboBoxProps, ListComboState, Theme, TooltipState, popup};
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
}

impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), tip: TooltipState::default(), city: ListComboState::default(), menu: MenuButtonState::default(),
                context: None, context_menu: MenuState::default(), bar: MenuBarState::default(), picked: Vec::new() }
    }
}

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The parts whose places the scripts read.
const PARTS: [&str; 14] = ["corner", "tip", "tipped", "city", "menu", "area", "city_popup_2", "city_popup_15", "cut", "copy", "more", "paste", "one", "two"];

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
    let now = format!("STATE tip={} city={}/{} menu={}/{:?} context={} focus={:?} hover={:?} picked={:?}", s.tip.visible(s.ix.presses), s.city.open, s.city.selected, s.menu.open, s.menu.menu,
                      s.context.is_some(), s.ix.focused, s.ix.hovered, s.picked);
    SAID.with_borrow_mut(|said| if *said != now { println!("{now}"); *said = now });
}

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let presses = s.ix.presses;
    let (changed, next) = s.tip.poll(&Theme::light().tooltip, clock, presses);
    if let Some(at) = next { tx.wake_at(at) }
    say(s);
    changed
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    say(s);
    let t = &Theme::light();
    let scale = cx.env().scale;
    for name in PARTS {
        if let Some(r) = cx.window_layout(name) && PLACES.with_borrow_mut(|p| p.insert(name, r)) != Some(r) { println!("RECT {name} {} {} {} {}", r[0], r[1], r[2], r[3]) }
    }
    let menu = MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).entries(entries()).icons(&s.icons).view(s, cx, t);
    let bar = ruwel::menu_bar::window_bar(cx, s, t, &s.icons, "bar", |s| &s.bar, |s| &mut s.bar, bar_menus());
    let area = ruwel::context_menu::context_menu_area(cx, s, el().w_full().h(60.0).fill(t.global_colors.borders.normal), "area", |s: &mut State, at| { s.context = Some(at); popup::opened(s, "context") });
    let tipped = ruwel::tooltip_area(&t.tooltip, |s: &mut State| &mut s.tip, el().key("tipped").size(90.0, 24.0).fill(t.global_colors.borders.normal));
    let mut root = col().w_full().h_full().padding(16.0).gap(16.0).fill(t.global_colors.panel_background).preserve_focus_on_press(true)
        .child(row().gap(16.0).child(tipped).child(ruwel::list_combo_box(s, t, Some(&s.icons), scale, CITY)).child(menu.button))
        .child(area)
        .child(row().gap(16.0).center_y().child(text("Text").color(t.content_color)).child(bar.bar));
    root = root.child(el().key("corner").absolute(0.0, 0.0).size(12.0, 12.0).fill(rune::color::hex("#FF00FF").expect("a colour")));
    if s.city.open { root = root.child(ruwel::list_combo_box_popup(s, cx, t, CITY)) }
    root = root.children(menu.menu).children(ruwel::tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "tipped", "tip", &s.tip, || ruwel::tooltip_text(t, &t.tooltip, scale, "A tooltip")));
    root = root.children(bar.menu);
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
