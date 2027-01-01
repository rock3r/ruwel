//! Dialogs that Rune's own popup host shows (`ruwel::shared_popup`), with its simulated host (#762).
use rune::{AppSpec, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col};
use ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::dialog::{DialogSpec, closed, dialog_popups, dialog_view, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuButtonView, MenuEntry, MenuItem, MenuProps, MenuState};
use ruwel::text_context_menu::{HasTextMenu, TextMenuKeys, TextMenuState};
use ruwel::{ButtonKind, HasIx, Ix, TextField, Theme, button::button_tx};

const SIZE: (f32, f32) = (420.0, 300.0);

#[derive(Default)]
struct State { ix: Ix, open: Vec<&'static str>, pressed: Vec<&'static str>, name: rune::TextEdit, menu: MenuButtonState, context: Option<(f32, f32)>, context_menu: MenuState, text_menu: TextMenuState<State>,
    /// No control of the first dialog asks for the focus.
    plain: bool }
impl HasIx for State { fn ix(&self) -> &Ix { &self.ix } fn ix_mut(&mut self) -> &mut Ix { &mut self.ix } }

impl HasTextMenu for State { fn text_menu(&self) -> &TextMenuState<State> { &self.text_menu } fn text_menu_mut(&mut self) -> &mut TextMenuState<State> { &mut self.text_menu } }

fn close(s: &mut State, tx: &mut Tx) { s.open.pop(); closed(s, tx) }
fn close_one(s: &mut State, tx: &mut Tx) { s.open.retain(|dialog| *dialog != "one"); closed(s, tx) }
fn menu(s: &State, cx: &Cx<State>) -> MenuButtonView {
    let item = MenuEntry::Item(MenuItem::new("copy", "Copy", |s: &mut State| s.pressed.push("copy")));
    ruwel::interaction::in_popup_scope("one", || MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).menu_key("menu_popup").entries(vec![item]).view(s, cx, &Theme::light()))
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().child(button_tx(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| { s.pressed.push("open"); s.open.push("one"); opened(s, "one") }));
    if s.open.contains(&"one") {
        root = root.child(dialog_view(s, cx, t, DialogSpec::new("one", "One", 300.0), close_one, |s, _| TextField::new("name").label("Name").on_edit(|s: &mut State| &mut s.name).view(s, &Theme::light(), &s.name), |s, cx| vec![
            button_tx(s, &Theme::light(), "count", "Count", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| s.pressed.push("count")),
            button_tx(s, &Theme::light(), "more", "More", ButtonKind::Default, true, |s: &mut State, _: &mut Tx| { s.open.push("two"); opened(s, "two") }),
            menu(s, cx).button].into_iter().enumerate().map(|(i, b)| if i == 1 && !s.plain { b.autofocus() } else { b }).collect()))
            .child(dialog_popups(cx, "one", || menu(s, cx).menu.into_iter().collect()));
    }
    if s.open.contains(&"two") {
        root = root.child(dialog_view(s, cx, t, DialogSpec::new("two", "Two", 200.0), close, |_, _| col(), |s, _| vec![button_tx(s, &Theme::light(), "done", "Done", ButtonKind::Default, true, close).autofocus()]));
    }
    root
}

struct Ui(Runtime<State>);
impl Ui {
    fn new() -> Self {
        let mut ui = Ui(ruwel::shared_popup::connect(ruwel::fonts::app(AppSpec::new("dialogs", SIZE, State::default, view))).headless_runtime(SIZE, Env::new(false, 2.0)));
        ui.settle();
        ui
    }
    fn settle(&mut self) { for _ in 0..12 { self.0.frame(1.0 / 60.0); } }
    fn click(&mut self, popup: &str, key: &str) {
        let id = ruwel::shared_popup::id::<State>(popup).unwrap_or_else(|| panic!("no popup {popup}"));
        let host = self.0.state.ix.popups.host();
        let (x, y) = host.popup_find(id, key).unwrap();
        host.simulate_pointer_move(id, x, y); host.simulate_click(id, x, y);
        self.settle();
    }
    fn key(&mut self, key: Key) { self.0.key(KeyEvent { key, mods: Mods::default() }); self.settle() }
    fn focus(&mut self) -> Vec<String> {
        let mut all: Vec<_> = self.0.elements().into_iter().filter(|e| e.focused).filter_map(|e| e.key).map(|k| k.to_string()).collect();
        for (_, id) in ruwel::shared_popup::open::<State>() { all.extend(self.0.state.ix.popups.host().popup_elements(id).into_iter().filter(|e| e.focused).filter_map(|e| e.key).map(|k| k.to_string())) }
        all
    }
}

#[test]
fn a_dialog_over_a_dialog_takes_all_the_input_until_it_closes() {
    let mut ui = Ui::new();
    ui.0.click("open"); ui.settle();
    ui.click("one", "more");
    assert_eq!(ui.focus(), ["done"]);
    ui.click("one", "count");
    assert_eq!((ui.0.state.pressed.clone(), ui.focus()), (vec!["open"], vec!["done".to_string()]), "the dialog below is inert");
    ui.key(Key::Escape);
    assert_eq!((ui.0.state.open.clone(), ui.focus()), (vec!["one"], vec!["more".to_string()]));
    ui.click("one", "count");
    assert_eq!(ui.0.state.pressed, ["open", "count"]);
    ui.key(Key::Escape);
    assert_eq!((ui.0.state.open.len(), ui.focus()), (0, vec!["open".to_string()]));
}

#[test]
fn a_text_field_in_a_dialog_takes_the_text_and_tab_goes_on_from_it() {
    let mut ui = Ui::new();
    ui.0.click("open"); ui.settle();
    ui.click("one", "name");
    for c in ["h", "i"] { ui.key(Key::Text(c.into())) }
    assert_eq!(ui.0.state.name.text.to_string(), "hi");
    ui.key(Key::Tab);
    assert_eq!(ui.focus(), ["count"]);
}

#[test]
fn a_dialog_stays_open_when_another_app_becomes_active() {
    let mut ui = Ui::new();
    ui.0.click("open"); ui.settle();
    ui.0.window_focus(false); ui.settle();
    ui.0.window_focus(true); ui.settle();
    assert!(ruwel::shared_popup::id::<State>("one").is_some());
    assert_eq!(ui.focus(), ["more"]);
}

#[test]
fn the_first_control_gets_the_focus_when_none_asks_for_it() {
    let mut ui = Ui::new();
    ui.0.state.plain = true;
    ui.0.click("open"); ui.settle();
    ui.key(Key::Text("h".into()));
    assert_eq!(ui.0.state.name.text.to_string(), "h");
}

/// Rune's host takes a limited number of popups, and refuses the dialogs after that.
#[test]
fn a_dialog_that_rune_refuses_leaves_what_is_under_it_usable_and_escape_closes_it() {
    let mut ui = Ui::new();
    let spec = rune::PopupSpec::new(rune::PopupPlacement::at_point(0.0, 0.0, (10.0, 10.0)));
    let host = ui.0.state.ix.popups.host();
    let all: Vec<_> = std::iter::from_fn(|| host.open(&spec).into_handle()).map(|h| h.id()).collect();

    ui.0.click("open"); ui.settle();
    assert_eq!(ruwel::shared_popup::id::<State>("one"), None, "Rune refused it");
    ui.key(Key::Enter); ui.0.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() }); ui.settle();
    ui.0.click("open"); ui.settle();
    assert_eq!(ui.0.state.pressed, ["open"; 3], "the window takes keys and clicks");
    ui.key(Key::Escape);
    assert!(ui.0.state.open.is_empty());

    // Room for one dialog, and not for the one over it.
    ui.0.state.ix.popups.host().dismiss(all[0], rune::PopupDismissReason::Programmatic);
    ui.0.click("open"); ui.settle();
    ui.click("one", "more");
    assert_eq!((ruwel::shared_popup::id::<State>("two"), ui.focus()), (None, vec!["more".to_string()]));
    ui.click("one", "count");
    assert_eq!(ui.0.state.pressed.last(), Some(&"count"), "the dialog below takes clicks");
    ui.key(Key::Escape);
    assert_eq!(ui.0.state.open, ["one"], "Escape closes the dialog that nobody sees first");
    ui.key(Key::Escape);
    assert!(ui.0.state.open.is_empty());
}

/// An app that gave its popups to Rune's host, with a modal popup that it opens with `popup_layer`, which the patches show.
fn patched_view(s: &State, cx: &mut Cx<State>) -> El {
    use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, child_popups, popup_layer};
    const PLACE: fn(&'static str) -> PopupPlacement = |anchor| PopupPlacement::Anchored { anchor: anchor.into(), side: rune::Side::Bottom, align: rune::Align::Start, gap: 0.0 };
    let t = &Theme::light();
    let button = |key: &'static str, label: &'static str| button_tx(s, t, key, label, ButtonKind::Outlined, true, move |s: &mut State, _: &mut Tx| s.pressed.push(key));
    let modal = PopupProperties { modal: true, dismiss_on_click_outside: false, ..PopupProperties::FOCUSABLE };
    let root = col().w_full().h_full().child(button("behind", "Behind"));
    if s.open.is_empty() { return root }
    root.child(popup_layer(cx, "ask", modal, PopupHandlers::dismiss(close), PLACE("behind"), || button("answer", "Answer")))
        .child(child_popups(cx, "ask", || vec![ruwel::popup::popup_view(s, cx, "hint", PopupProperties::NOT_FOCUSABLE, PopupHandlers::dismiss(|_: &mut State, _| {}), PLACE("answer"),
            |s, _| button_tx(s, &Theme::light(), "pick", "Pick", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| s.pressed.push("pick")))]))
}

#[test]
fn a_modal_popup_of_the_patches_blocks_the_window_also_in_an_app_that_uses_runes_host() {
    let state = || State { open: vec!["ask"], ..State::default() };
    let mut rt = ruwel::shared_popup::connect(ruwel::fonts::app(AppSpec::new("patched", SIZE, state, patched_view))).headless_runtime(SIZE, Env::new(false, 2.0));
    ruwel::popup::headless_host(&mut rt);
    let mut ui = Ui(rt);
    ui.settle();
    for key in ["behind", "answer", "pick"] { ui.0.click(key); ui.settle(); }
    assert_eq!(ui.0.state.pressed, ["answer", "pick"]);
}

/// The dialog's own view builds the button and its menu too, with other coordinates than the window's. When the two disagree about
/// the place of the menu, it moves to and fro and the window never comes to rest.
#[test]
fn a_menu_of_a_dialog_stays_at_its_button() {
    let mut ui = Ui::new();
    ui.0.click("open"); ui.settle();
    ui.click("one", "menu");
    assert_eq!(ui.0.next_wake(), None, "the window is at rest");
    ui.click("menu_popup", "copy");
    assert_eq!(ui.0.state.pressed, ["open", "copy"]);
}

/// A dialog with a text field and an area, each with a context menu, which the window's view builds.
fn menus_view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let content = |s: &State, cx: &Cx<State>| ruwel::interaction::in_popup_scope("one", || {
        let area = context_menu_area(cx, s, rune::el().size(200.0, 60.0), "area", |s: &mut State, at| { s.context = Some(at); opened(s, "context") });
        col().child(area).child(ruwel::text_field_with_menu(cx, s, &Theme::light(), TextMenuKeys::derived("name"), &s.name, "", true, |s: &mut State| &mut s.name))
    });
    let root = col().w_full().h_full().child(button_tx(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| { s.open.push("one"); opened(s, "one") }));
    if s.open.is_empty() { return root }
    let icons = ruwel::Icons::new(std::sync::Arc::new(|| {}));
    let menu = |at| {
        let props = MenuProps { key: "context".into(), anchor: "area".into(), alignment: ruwel::menu_position::HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
            state: ruwel::menu::menu_state(|s: &State| &s.context_menu), state_mut: ruwel::menu::menu_state_mut(|s: &mut State| &mut s.context_menu),
            on_dismiss: std::rc::Rc::new(|s: &mut State, _, tx: &mut Tx| { s.context = None; ruwel::popup::closed(s, tx) }) };
        context_menu(cx, s, t, &icons, props, at, vec![MenuEntry::Item(MenuItem::new("copy", "Copy", |s: &mut State| s.pressed.push("copy")))])
    };
    root.child(dialog_view(s, cx, t, DialogSpec::new("one", "One", 300.0), close, content, |_, _| vec![]))
        .child(dialog_popups(cx, "one", || s.context.map(menu).into_iter().chain(ruwel::text_context_menu::text_context_menu(cx, s, t, &icons)).collect()))
}

/// A press and release of `button` on `key`, in the popup `popup` of Rune's host or in the window's tree, and where it was in the window.
fn press(rt: &mut Runtime<State>, popup: &str, key: &str, button: rune::PointerButton) -> (f32, f32) {
    let id = ruwel::shared_popup::id::<State>(popup);
    let (x, y) = match id { Some(id) => rt.state.ix.popups.host().popup_find(id, key), None => rt.find(key) }.unwrap_or_else(|| panic!("no {key} in {popup}"));
    let corner = id.and_then(|id| rt.state.ix.popups.host().root_relative_rect(id)).map_or((0.0, 0.0), |r| (r.x(), r.y()));
    for down in [true, false] {
        match id {
            Some(id) => { let host = rt.state.ix.popups.host(); host.simulate_pointer_move(id, x, y); host.simulate_pointer_button(id, x, y, button, down); }
            None => { rt.pointer_move(x, y); if down { rt.button_down(x, y, button); } else { rt.button_up(x, y, button); } }
        }
        for _ in 0..12 { rt.frame(1.0 / 60.0); }
    }
    (corner.0 + x, corner.1 + y)
}

#[test]
fn a_right_click_in_a_dialog_opens_the_menu_at_the_pointer_with_both_hosts() {
    use rune::PointerButton::{Primary, Secondary};
    for shared in [false, true] {
        let app = ruwel::fonts::app(AppSpec::new("menus", SIZE, State::default, menus_view));
        let mut rt = if shared { ruwel::shared_popup::connect(app) } else { app }.headless_runtime(SIZE, Env::new(false, 2.0));
        if !shared { ruwel::popup::headless_host(&mut rt) }
        for _ in 0..12 { rt.frame(1.0 / 60.0); }
        rt.click("open"); for _ in 0..12 { rt.frame(1.0 / 60.0); }

        let at = press(&mut rt, "one", "area", Secondary);
        assert!(rt.state.context.is_some(), "shared={shared}: the context menu is open");
        let item = press(&mut rt, "context", "copy", Primary);
        assert!((item.0 - at.0).abs() < 60.0 && (item.1 - at.1).abs() < 40.0, "shared={shared}: pressed at {at:?}, and the item is at {item:?}");
        assert_eq!((rt.state.pressed.as_slice(), rt.state.context, rt.state.open.as_slice()), (["copy"].as_slice(), None, ["one"].as_slice()), "shared={shared}");

        rt.state.name = rune::TextEdit::new("some words");
        press(&mut rt, "one", "name", Secondary);
        let keys = rt.state.text_menu.open.clone().unwrap_or_else(|| panic!("shared={shared}: the field's menu is open")).keys;
        press(&mut rt, keys.menu.as_str(), keys.select_all.as_str(), Primary);
        assert_eq!((rt.state.name.selected(), rt.state.text_menu.open.is_none(), rt.state.open.as_slice()), ("some words", true, ["one"].as_slice()), "shared={shared}");
    }
}

#[test]
fn a_click_elsewhere_in_a_dialog_closes_its_menu_after_the_release_with_both_hosts() {
    use rune::PointerButton::{Primary, Secondary};
    for shared in [false, true] {
        let app = ruwel::fonts::app(AppSpec::new("menus", SIZE, State::default, menus_view));
        let mut rt = if shared { ruwel::shared_popup::connect(app) } else { app }.headless_runtime(SIZE, Env::new(false, 2.0));
        if !shared { ruwel::popup::headless_host(&mut rt) }
        for _ in 0..12 { rt.frame(1.0 / 60.0); }
        rt.click("open"); for _ in 0..12 { rt.frame(1.0 / 60.0); }
        press(&mut rt, "one", "area", Secondary);
        assert!(rt.state.context.is_some(), "shared={shared}: the release that opened the menu leaves it open");
        press(&mut rt, "one", "name", Primary);
        assert_eq!((rt.state.context, rt.state.open.as_slice()), (None, ["one"].as_slice()), "shared={shared}");
    }
}

/// A click closes the menu, and the pointer moves once more over it before its native popup goes.
#[test]
fn a_late_move_over_a_closed_menu_leaves_the_focus_at_its_button() {
    let mut ui = Ui::new();
    ui.0.click("open"); ui.settle();
    ui.click("one", "menu");
    let id = ruwel::shared_popup::id::<State>("menu_popup").unwrap();
    let host = ui.0.state.ix.popups.host();
    let (x, y) = host.popup_find(id, "copy").unwrap();
    host.simulate_pointer_move(id, x, y);
    ui.settle();
    ui.0.state.ix.popups.host().simulate_pointer_button(id, x, y, rune::PointerButton::Primary, true);
    ui.0.frame(1.0 / 60.0);
    let host = ui.0.state.ix.popups.host();
    host.simulate_pointer_button(id, x, y, rune::PointerButton::Primary, false);
    host.simulate_pointer_move(id, x + 1.0, y);
    ui.settle();
    assert_eq!((ui.0.state.pressed.clone(), ui.focus()), (vec!["open", "copy"], vec!["menu".to_string()]));
    // The menu opens again, and hears the pointer.
    ui.click("one", "menu");
    ui.click("menu_popup", "copy");
    assert_eq!(ui.0.state.pressed, ["open", "copy", "copy"]);
    ui.key(Key::Escape);
    assert!(ui.0.state.open.is_empty());
}

thread_local! {
    static DRAWN: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    static HEIGHTS: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A closed dialog is on the screen until the next turn, and its content has no state to show any more.
#[test]
fn a_dialog_that_closes_keeps_its_last_content() {
    fn view(s: &State, cx: &mut Cx<State>) -> El {
        let t = &Theme::light();
        let root = col().w_full().h_full().child(button_tx(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| { s.open.push("one"); opened(s, "one") }));
        if s.open.is_empty() { return root }
        // As a scrollbar does, it looks at its own place, which only the dialog's own view knows.
        let content = |s: &State, cx: &Cx<State>| { DRAWN.with_borrow_mut(|d| d.push(!s.open.is_empty())); col().key("content").h(if cx.layout("content").is_some() { 80.0 } else { 40.0 })
            .on_layout_any(|r, tx| { HEIGHTS.with_borrow_mut(|h| h.push(r[3])); tx.live_only() }) };
        root.child(dialog_view(s, cx, t, DialogSpec::new("one", "One", 300.0), close, content, |s, _| vec![button_tx(s, &Theme::light(), "done", "Done", ButtonKind::Default, true, close).autofocus()]))
    }
    let mut ui = Ui(ruwel::shared_popup::connect(ruwel::fonts::app(AppSpec::new("closing", SIZE, State::default, view))).headless_runtime(SIZE, Env::new(false, 2.0)));
    ui.settle();
    for by_key in [true, false, true] {
        ui.0.click("open");
        // It closes as soon as it is complete, when the window's view is the one that ran last.
        for _ in 0..30 { if HEIGHTS.with_borrow(|h| h.last() == Some(&80.0)) { break } ui.0.frame(1.0 / 60.0); }
        HEIGHTS.take();
        let id = ruwel::shared_popup::id::<State>("one").unwrap();
        let (x, y) = ui.0.state.ix.popups.host().popup_find(id, "done").unwrap();
        if by_key { ui.0.key(KeyEvent { key: Key::Escape, mods: Mods::default() }); } else { ui.0.state.ix.popups.host().simulate_click(id, x, y); }
        ui.settle();
        assert_eq!(HEIGHTS.take(), Vec::<f32>::new(), "by_key={by_key}: its content has a new height");
        assert!(ui.0.state.open.is_empty() && ruwel::shared_popup::id::<State>("one").is_none(), "by_key={by_key}: it closed");
        let drawn = DRAWN.take();
        assert!(!drawn.is_empty() && drawn.iter().all(|open| *open), "by_key={by_key}: {drawn:?}");
    }
}
