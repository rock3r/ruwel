//! The popups that Rune's own host shows (`ruwel::shared_popup`), with its simulated host (#915).
#[path = "../examples/shared_popups.rs"]
#[allow(dead_code)]
mod shown;

use rune::{Env, Key, KeyEvent, Mods, PointerButton, PopupId, Runtime};
use ruwel::{AccessibilityValue as _, HasIx};
use shown::{SIZE, State};

struct Ui { rt: Runtime<State> }

impl Ui {
    fn new() -> Self {
        let mut ui = Ui { rt: shown::app().headless_runtime(SIZE, Env::new(false, 2.0)) };
        ui.settle();
        ui
    }
    fn settle(&mut self) { for _ in 0..12 { self.rt.frame(1.0 / 60.0); } }
    fn click(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        self.rt.pointer_move(x, y); self.rt.pointer_down(x, y); self.rt.pointer_up(x, y);
        self.settle();
    }
    fn key(&mut self, key: Key) {
        self.rt.key(KeyEvent { key: key.clone(), mods: Mods::default() }); self.rt.key_up(KeyEvent { key, mods: Mods::default() });
        self.settle();
    }
    fn id(&self, popup: &str) -> Option<PopupId> { ruwel::shared_popup::id::<State>(popup) }
    fn open(&self, popup: &str) -> PopupId { self.id(popup).unwrap_or_else(|| panic!("no native popup {popup}")) }
    /// Moves the pointer onto `key` in the native popup `popup`, and clicks it if `click`.
    fn point(&mut self, popup: &str, key: &str, click: bool) {
        let id = self.open(popup);
        let host = self.rt.state.ix_mut().popups.host();
        let (x, y) = host.popup_find(id, key).unwrap_or_else(|| panic!("no {key} in {popup}"));
        host.simulate_pointer_move(id, x, y);
        self.settle();
        if !click { return }
        self.rt.state.ix_mut().popups.host().simulate_click(id, x, y);
        self.settle();
    }
    fn texts(&mut self, popup: &str) -> Vec<String> {
        let id = self.open(popup);
        self.rt.state.ix_mut().popups.host().popup_elements(id).into_iter().filter_map(|e| e.text.map(|t| t.to_string())).collect()
    }
    fn focused(&self) -> Option<String> { self.rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key.map(|k| k.to_string())) }
}

#[test]
fn a_tooltip_is_a_native_popup() {
    let mut ui = Ui::new();
    let (x, y) = ui.rt.find("tipped").unwrap();
    ui.rt.pointer_move(x, y);
    for _ in 0..120 { ui.rt.frame(1.0 / 60.0); }
    assert_eq!(ui.texts("tip"), ["A tooltip"]);
    ui.rt.pointer_move(5.0, 250.0);
    ui.settle();
    assert_eq!(ui.id("tip"), None, "it goes when the pointer leaves");
}

#[test]
fn a_combo_box_list_takes_the_keys_of_the_window_and_the_pointer_of_the_popup() {
    let mut ui = Ui::new();
    ui.click("city");
    assert!(ui.texts("city_popup").contains(&"Berlin".to_owned()));
    ui.key(Key::Down);
    assert_eq!(ui.rt.state.city.selected, 1);
    ui.point("city_popup", "city_popup_2", true);
    assert_eq!((ui.rt.state.city.selected, ui.rt.state.city.open, ui.id("city_popup")), (2, false, None));
}

/// The key goes to the window. The list in the native popup has to scroll as well.
#[test]
fn a_key_scrolls_the_list_in_the_native_popup() {
    let mut ui = Ui::new();
    ui.click("city");
    let at = |ui: &mut Ui| { let id = ui.open("city_popup"); ui.rt.state.ix_mut().popups.host().popup_elements(id).into_iter().find(|e| e.key.as_deref() == Some("city_popup_15")).expect("the last item").rect[1] };
    let before = at(&mut ui);
    ui.key(Key::End);
    assert_eq!(ui.rt.state.city.selected, 15);
    assert!(at(&mut ui) < before - 20.0, "from {before} to {}", at(&mut ui));
}

#[test]
fn a_menu_takes_the_keys_and_the_pointer() {
    let mut ui = Ui::new();
    ui.click("menu");
    assert!(ui.texts("menu.menu").contains(&"Copy".to_owned()));
    assert!(ui.rt.accessibility_value().to_string().contains("Copy"), "a screen reader reads the menu in the window");
    ui.key(Key::Down);
    assert_eq!(ui.focused().as_deref(), Some("cut"));
    // Hovering an item in the native popup moves the window's focus, so the keys go on from there.
    ui.point("menu.menu", "copy", false);
    assert_eq!(ui.focused().as_deref(), Some("copy"));
    ui.key(Key::Enter);
    assert_eq!((ui.rt.state.picked.as_slice(), ui.id("menu.menu"), ui.focused().as_deref()), (["copy"].as_slice(), None, Some("menu")));
    ui.click("menu");
    ui.point("menu.menu", "paste", true);
    assert_eq!((ui.rt.state.picked.as_slice(), ui.id("menu.menu")), (["copy", "paste"].as_slice(), None));
}

#[test]
fn a_submenu_is_a_native_popup_of_its_own() {
    let mut ui = Ui::new();
    ui.click("menu");
    ui.point("menu.menu", "more", false);
    assert!(ui.texts("more_popup").contains(&"One".to_owned()));
    ui.key(Key::Down);
    assert_eq!(ui.focused().as_deref(), Some("one"));
    ui.key(Key::Left);
    assert_eq!((ui.id("more_popup"), ui.focused().as_deref()), (None, Some("more")));
    ui.key(Key::Right);
    ui.point("more_popup", "two", true);
    assert_eq!((ui.rt.state.picked.as_slice(), ui.id("menu.menu"), ui.id("more_popup")), (["two"].as_slice(), None, None));
}

/// A press outside reaches what it lands on, and the menu goes after the release.
#[test]
fn a_menu_goes_after_a_click_outside() {
    let mut ui = Ui::new();
    ui.click("menu");
    let (x, y) = ui.rt.find("city").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.settle();
    assert!(ui.id("menu.menu").is_some() && ui.rt.state.city.open, "the press opens the list, and the menu is still there");
    ui.rt.pointer_up(x, y);
    ruwel::shared_popup::note_release(PointerButton::Primary);
    ui.rt.invalidate();
    ui.settle();
    assert!(ui.id("menu.menu").is_none() && ui.rt.state.city.open);
}

#[test]
fn a_secondary_press_opens_a_context_menu_at_the_pointer() {
    let mut ui = Ui::new();
    let (x, y) = ui.rt.find("area").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.button_down(x, y, PointerButton::Secondary);
    ui.rt.button_up(x, y, PointerButton::Secondary);
    ui.settle();
    let id = ui.open("context");
    let at = ui.rt.state.ix_mut().popups.host().root_relative_rect(id).unwrap();
    assert!((at.x() - x).abs() < 12.0 && (at.y() - y).abs() < 12.0, "at {} {}, pointer {x} {y}", at.x(), at.y());
    ui.key(Key::Escape);
    assert_eq!((ui.rt.state.context, ui.id("context")), (None, None));
}

/// Another popup that comes before it in the window's tree doesn't close it.
#[test]
fn a_context_menu_stays_while_a_tooltip_shows() {
    let mut ui = Ui::new();
    let (x, y) = ui.rt.find("area").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.button_down(x, y, PointerButton::Secondary);
    ui.rt.button_up(x, y, PointerButton::Secondary);
    ui.settle();
    let menu = ui.open("context");
    let (x, y) = ui.rt.find("tipped").unwrap();
    ui.rt.pointer_move(x, y);
    for _ in 0..120 { ui.rt.frame(1.0 / 60.0); }
    assert!(ui.id("tip").is_some());
    assert_eq!(ui.id("context"), Some(menu));
}

/// The menus of a bar in the window: the keys and the titles are in the window, the items in the popup.
#[test]
fn a_menu_bar_opens_native_popups_and_moves_between_them() {
    let mut ui = Ui::new();
    ui.key(Key::Function(10));
    let file = ui.open("bar_0_menu");
    assert!(ui.texts("bar_0_menu").contains(&"Save".to_owned()));
    ui.key(Key::Right);
    assert_eq!((ui.id("bar_0_menu"), ui.rt.state.bar.open), (None, Some(1)));
    assert_ne!(ui.open("bar_1_menu"), file);
    let (x, y) = ui.rt.find("bar_0").unwrap();
    ui.rt.pointer_move(x, y);
    ui.settle();
    assert_eq!((ui.id("bar_1_menu"), ui.rt.state.bar.open), (None, Some(0)), "the pointer on a title opens its menu");
    ui.key(Key::Down);
    assert_eq!(ui.focused().as_deref(), Some("open"));
    ui.point("bar_0_menu", "save", true);
    assert_eq!((ui.rt.state.picked.as_slice(), ui.rt.state.bar.open, ui.id("bar_0_menu")), (&["save"][..], None, None));
}
