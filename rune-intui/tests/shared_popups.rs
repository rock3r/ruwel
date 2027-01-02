//! The popups that Rune's own host shows (`ruwel::shared_popup`), with its simulated host (#915).
#[path = "../examples/shared_popups.rs"]
#[allow(dead_code)]
mod shown;

use rune::{Env, Key, KeyEvent, Mods, PointerButton, PopupId, Runtime};
use ruwel::{AccessibilityValue as _, HasIx, popup};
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
    fn id(&self, popup: &str) -> Option<PopupId> { ruwel::shared_popup::id(&self.rt.state, popup) }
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
    /// The one element with the focus, and the popup that it is in, if it is in one.
    fn focus(&mut self) -> Option<(Option<&'static str>, String)> {
        let mut all: Vec<_> = self.rt.elements().into_iter().filter(|e| e.focused).map(|e| (None, e.key.unwrap_or_default())).collect();
        for popup in ["tip", "city_popup", "menu.menu", "more_popup", "context", "bar_0_menu", "bar_1_menu", "find_popup"] {
            let Some(id) = self.id(popup) else { continue };
            all.extend(self.rt.state.ix_mut().popups.host().popup_elements(id).into_iter().filter(|e| e.focused).map(|e| (Some(popup), e.key.unwrap_or_default())));
        }
        assert!(all.len() < 2, "one focus: {all:?}");
        all.pop()
    }
    fn focused(&mut self) -> Option<String> { self.focus().map(|f| f.1) }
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
    assert!(!ui.rt.accessibility_value().to_string().contains("Copy"), "the window has no copy of the menu");
    assert_eq!(ui.focus(), Some((None, "menu".into())), "the control that opens a menu keeps the focus, as in Jewel");
    ui.key(Key::Down);
    assert_eq!(ui.focus(), Some((Some("menu.menu"), "cut".into())));
    // Hovering an item moves the focus, so the keys go on from there.
    ui.point("menu.menu", "copy", false);
    assert_eq!(ui.focused().as_deref(), Some("copy"));
    ui.key(Key::Enter);
    assert_eq!((ui.rt.state.picked.as_slice(), ui.id("menu.menu")), (["copy"].as_slice(), None));
    assert_eq!(ui.focus(), Some((None, "menu".into())), "the focus is back in the window");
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

/// Nothing in Int UI moves or fades when a state changes: what an open menu holds is in its new place at once.
#[test]
fn a_popup_that_changes_does_not_animate() {
    let mut ui = Ui::new();
    ui.click("menu");
    ui.rt.update(|s, _| s.more = true);
    for frame in 0..12 {
        ui.rt.frame(1.0 / 60.0);
        assert_eq!(ui.rt.state.ix_mut().popups.host().next_motion_delay(), None, "frame {frame}");
    }
    assert!(ui.texts("menu.menu").contains(&"New".to_owned()));
}

/// The highlight goes to the next item at once, as in Int UI.
#[test]
fn the_highlight_of_an_item_does_not_fade() {
    let mut ui = Ui::new();
    ui.click("menu");
    for step in 0..3 {
        ui.rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
        ui.rt.key_up(KeyEvent { key: Key::Down, mods: Mods::default() });
        for frame in 0..12 {
            ui.rt.frame(1.0 / 60.0);
            assert_eq!(ui.rt.state.ix_mut().popups.host().next_motion_delay(), None, "step {step}, frame {frame}");
        }
    }
}

/// An item whose submenu closed can move. The view doesn't ask for its place any more, and it still runs once for it, not for ever.
#[test]
fn an_item_that_moves_after_its_submenu_closed_leaves_the_window_at_rest() {
    let mut ui = Ui::new();
    ui.click("menu");
    ui.point("menu.menu", "more", false);
    ui.key(Key::Down);
    ui.key(Key::Left);
    assert_eq!(ui.id("more_popup"), None);
    let place = |ui: &mut Ui| { let id = ui.open("menu.menu"); ui.rt.state.ix_mut().popups.host().popup_find(id, "more").unwrap() };
    let before = place(&mut ui);
    ui.rt.update(|s, _| s.more = true);
    for _ in 0..5 { ui.settle() }
    assert!(place(&mut ui).1 > before.1, "the item moved");
    let views = ui.rt.stats.commits;
    ui.settle();
    assert_eq!(ui.rt.stats.commits - views, 0, "views of a window where nothing changes");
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
    ui.settle();
    assert!(ui.id("menu.menu").is_none() && ui.rt.state.city.open);
}

/// The press on the combo box opens its list, and the button goes up over the list. The window doesn't hear that.
#[test]
fn a_menu_goes_when_the_button_goes_up_in_another_popup() {
    let mut ui = Ui::new();
    ui.click("menu");
    let (x, y) = ui.rt.find("city").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.settle();
    assert!(ui.id("menu.menu").is_some(), "the menu waits for the release");
    let list = ui.open("city_popup");
    let host = ui.rt.state.ix_mut().popups.host();
    let (x, y) = host.popup_find(list, "city_popup_2").unwrap();
    host.simulate_pointer_button(list, x, y, PointerButton::Primary, false);
    ui.settle();
    assert_eq!(ui.id("menu.menu"), None);
}

/// Two windows of the same app, or of two apps, can have the same type of state. Each has popups of its own.
#[test]
fn two_windows_with_the_same_type_of_state_keep_their_popups_apart() {
    let (mut one, mut two) = (Ui::new(), Ui::new());
    one.click("menu");
    two.settle();
    assert!(one.id("menu.menu").is_some() && two.id("menu.menu").is_none(), "only the first window has the menu");
    two.click("find");
    one.settle();
    assert_eq!((one.id("find_popup"), two.id("menu.menu")), (None, None));
    assert!(one.id("menu.menu").is_some() && two.id("find_popup").is_some(), "both stay open");
    two.key(Key::Text("h".into()));
    one.point("menu.menu", "cut", true);
    assert_eq!((one.rt.state.picked.as_slice(), two.rt.state.picked.as_slice()), (&["cut"][..], &[][..]), "a click picks in its own window");
    assert_eq!((one.rt.state.query.text.to_string(), two.rt.state.query.text.to_string()), (String::new(), "h".to_string()), "the keys go to their own window");
    assert!(one.id("menu.menu").is_none() && two.id("find_popup").is_some(), "the click closes only its own menu");

    // The release of a click outside closes the menu of its own window, also when the other one has a turn first.
    one.click("menu");
    let (x, y) = one.rt.find("city").unwrap();
    one.rt.pointer_move(x, y);
    one.rt.pointer_down(x, y);
    one.rt.pointer_up(x, y);
    two.rt.invalidate();
    two.settle();
    one.rt.invalidate();
    one.settle();
    assert!(one.id("menu.menu").is_none() && two.id("find_popup").is_some());
}

/// An app's own window handlers run next to Ruwel's, if the app sets them before `connect` or after it. A headless run has only
/// `App::on_window_pointer`, so the test does what Rune's window does with the others.
#[test]
fn an_apps_own_window_handlers_leave_ruwel_s_alone() {
    use ruwel::release::on_window_pointer;
    use ruwel::shared_popup::{connect, on_window, on_window_event};
    use rune::{WindowEvent, WindowPointerEvent, WindowPointerKind};
    use std::cell::Cell;
    thread_local! { static HEARD: Cell<[u32; 3]> = const { Cell::new([0; 3]) } }
    fn hears(n: usize) { let mut heard = HEARD.get(); heard[n] += 1; HEARD.set(heard) }
    fn event(_: &mut State, _: &WindowEvent, _: &mut rune::Tx) -> bool { hears(0); true }
    fn window(_: &rune::WindowHandle) { hears(1) }
    fn pointer(event: &WindowPointerEvent) { if event.kind() == WindowPointerKind::Up { hears(2) } }
    fn plain() -> rune::App<State> { ruwel::fonts::app_with_patches(rune::AppSpec::new("handlers", SIZE, State::default, shown::view)) }
    fn before() -> rune::App<State> { connect(on_window_pointer(plain().on_window_event(event).on_window(window), pointer)) }
    fn after() -> rune::App<State> { on_window_pointer(on_window(on_window_event(connect(plain()), event), window), pointer) }
    for (name, app) in [("before", before as fn() -> rune::App<State>), ("after", after)] {
        HEARD.set([0; 3]);
        let mut app = app();
        let native = app.on_window_event.expect("a handler of window events");
        app.on_window.as_mut().expect("a handler of the new window")(&rune::WindowHandle::new("test"));
        let mut ui = Ui { rt: app.headless_runtime(SIZE, Env::new(false, 2.0)) };
        ui.settle();
        let mut consumed = false;
        ui.rt.update(|s, tx| consumed = native(s, &WindowEvent::Focused(true), tx));
        ui.click("menu");
        assert!(ui.id("menu.menu").is_some(), "{name}: the menu is open");
        ui.click("city");
        assert!(ui.id("menu.menu").is_none(), "{name}: the click outside closes it");
        assert_eq!((consumed, HEARD.get()), (true, [1, 1, 2]), "{name}: the app's own handlers");
    }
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

/// Nothing had the focus before the menu, so nothing has it after: the menu opens again without the item that was clicked looking focused.
#[test]
fn a_menu_that_closes_leaves_no_focus_behind() {
    let mut ui = Ui::new();
    let (x, y) = ui.rt.find("area").unwrap();
    let open = |ui: &mut Ui| {
        ui.rt.pointer_move(x, y);
        ui.rt.button_down(x, y, PointerButton::Secondary);
        ui.rt.button_up(x, y, PointerButton::Secondary);
        ui.settle();
    };
    open(&mut ui);
    assert_eq!(ui.rt.state.ix().focused, None);
    ui.point("context", "copy", false);
    assert_eq!(ui.rt.state.ix().focused.as_deref(), Some("copy"));
    ui.point("context", "copy", true);
    assert_eq!((ui.id("context"), ui.rt.state.ix().focused.clone()), (None, None));
    open(&mut ui);
    assert_eq!((ui.id("context").is_some(), ui.rt.state.ix().focused.clone()), (true, None));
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

/// The popup's content is only in the popup's own tree, where a screen reader finds it.
#[test]
fn a_screen_reader_finds_the_content_of_a_popup_once() {
    let mut ui = Ui::new();
    for (opener, popup, part) in [("menu", "menu.menu", "Copy"), ("city", "city_popup", "Berlin"), ("find", "find_popup", "Go")] {
        ui.click(opener);
        assert!(!ui.rt.accessibility_value().to_string().contains(part), "{popup}: not in the window");
        let id = ui.open(popup);
        let all = ui.rt.state.ix_mut().popups.host().popup_elements(id);
        let named: Vec<_> = all.iter().filter(|e| e.key.is_some() && e.accessible_name.as_deref() == Some(part)).collect();
        assert!(named.len() == 1 && !named[0].inert, "{popup}: {named:?}");
        ui.key(Key::Escape);
        assert_eq!(ui.id(popup), None);
    }
}

#[test]
fn a_text_field_in_a_popup_takes_the_text_and_the_input_method() {
    let mut ui = Ui::new();
    ui.click("find");
    assert_eq!(ui.focus().map(|f| f.0), Some(Some("find_popup")), "the window's handler gave the field the focus");
    for c in ["a", "b"] { ui.key(Key::Text(c.into())); }
    assert_eq!(ui.rt.state.query.text.to_string(), "ab");
    ui.rt.ime(rune::Ime::Preedit("n".into(), Some((1, 1)), Vec::new()));
    ui.settle();
    assert!(ui.rt.state.query.preedit().is_some());
    ui.rt.ime(rune::Ime::Commit("\u{4f60}".into()));
    ui.settle();
    assert_eq!(ui.rt.state.query.text.to_string(), "ab\u{4f60}");
    ui.key(Key::Tab);
    assert_eq!(ui.focus(), Some((Some("find_popup"), "go".into())));
    ui.key(Key::Text(" ".into()));
    assert_eq!(ui.rt.state.picked, ["go"]);
    ui.key(Key::Tab);
    assert_ne!(ui.focused().as_deref(), Some("go"), "Tab goes round in the popup");
    ui.key(Key::Escape);
    assert_eq!((ui.id("find_popup"), ui.focus()), (None, Some((None, "find".into()))));
    ui.key(Key::Text("c".into()));
    assert_eq!(ui.rt.state.query.text.to_string(), "ab\u{4f60}", "the popup is gone");
}

/// The focus is in the window, and the key goes to the popup.
#[test]
fn tab_goes_from_the_window_into_a_popup() {
    let mut ui = Ui::new();
    for (mods, want) in [(Mods::default(), None), (Mods { shift: true, ..Mods::default() }, Some("go"))] {
        ui.click("find");
        ui.rt.update(|_, tx| tx.focus("find", false));
        ui.settle();
        assert_eq!(ui.focus(), Some((None, "find".into())));
        ui.rt.key(KeyEvent { key: Key::Tab, mods });
        ui.settle();
        let focus = ui.focus().expect("a focus");
        assert_eq!(focus.0, Some("find_popup"));
        if let Some(want) = want { assert_eq!(focus.1, want) } else { assert_ne!(focus.1, "go") }
        ui.key(Key::Escape);
    }
}

/// The focus goes from the opener to an item, back, and to an item again. Rune reports the item's gain before the opener's loss.
#[test]
fn the_focus_comes_back_after_it_went_there_twice() {
    let mut ui = Ui::new();
    ui.click("menu");
    for _ in 0..2 {
        ui.point("menu.menu", "copy", false);
        assert_eq!(ui.focus(), Some((Some("menu.menu"), "copy".into())));
        assert!(ui.rt.state.ix().state("menu", true).focused, "the opener keeps its look");
        let id = ui.open("menu.menu");
        ui.rt.state.ix_mut().popups.host().simulate_pointer_leave(id);
        ui.settle();
        assert_eq!(ui.focus(), Some((None, "menu".into())));
    }
    ui.point("menu.menu", "copy", false);
    ui.key(Key::Escape);
    assert_eq!(ui.focus(), Some((None, "menu".into())));
    assert_eq!(ui.rt.state.ix().focused.as_deref(), Some("menu"));
}

/// The size of the popup is that of its own content, also when the content changes.
#[test]
fn a_popup_follows_the_size_of_its_content() {
    let mut ui = Ui::new();
    ui.click("find");
    let id = ui.open("find_popup");
    let size = |ui: &mut Ui| { let r = ui.rt.state.ix_mut().popups.host().configured_rect(id).unwrap(); (r.width(), r.height()) };
    let before = size(&mut ui);
    ui.rt.update(|s, _| s.more = true);
    ui.settle();
    assert_eq!((ui.open("find_popup"), size(&mut ui)), (id, (before.0, before.1 + 36.0)));
    ui.point("find_popup", "query", true);
    ui.point("find_popup", "space", true);
    assert_eq!(ui.focus().map(|f| f.0), Some(Some("find_popup")), "a press on what takes no focus leaves it where it is");
}

/// A press in the window, outside the list, closes the list. The list has no copy in the window that hears it.
#[test]
fn a_press_in_the_window_closes_a_combo_box_list() {
    let mut ui = Ui::new();
    ui.click("city");
    assert_eq!(ui.focus(), Some((None, "city".into())), "the field keeps the focus");
    ui.click("corner");
    assert_eq!((ui.rt.state.city.open, ui.id("city_popup")), (false, None));
    ui.click("city");
    let (x, y) = ui.rt.find("corner").unwrap();
    ui.rt.button_down(x, y, PointerButton::Secondary); ui.rt.button_up(x, y, PointerButton::Secondary);
    ui.settle();
    assert_eq!((ui.rt.state.city.open, ui.id("city_popup")), (false, None), "also a press that leaves the focus in the field");
}

/// The focus is in one popup, and a menu opens over it.
#[test]
fn a_menu_over_a_popup_with_the_focus_takes_the_keys() {
    let mut ui = Ui::new();
    ui.click("find");
    ui.rt.update(|s, _| { s.menu.open = true; popup::opened(s, "menu.menu") });
    ui.settle();
    assert_eq!(ui.focus().map(|f| f.0), Some(Some("find_popup")));
    ui.key(Key::Down);
    assert_eq!(ui.focus(), Some((Some("menu.menu"), "cut".into())));
}

/// Rune drops a request for the focus if the turn that gets it ends without a popup. A key right after the click starts
/// such a turn before the next frame.
#[test]
fn the_first_popup_gets_the_focus_when_a_key_comes_before_the_next_frame() {
    let mut ui = Ui { rt: shown::app().headless_runtime(SIZE, Env::new(false, 2.0)) };
    ui.settle();
    let (x, y) = ui.rt.find("find").unwrap();
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.rt.pointer_up(x, y);
    ui.rt.key(KeyEvent { key: Key::Text("a".into()), mods: Mods::default() });
    ui.settle();
    ui.key(Key::Text("b".into()));
    assert!(ui.rt.state.query.text.to_string().ends_with('b'), "{:?} has the focus", ui.focused());
}
