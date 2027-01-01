//! Dialogs that Rune's own popup host shows (`ruwel::shared_popup`), with its simulated host (#762).
use rune::{AppSpec, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::{ButtonKind, HasIx, Ix, TextField, Theme, button::button_tx};

const SIZE: (f32, f32) = (420.0, 300.0);

#[derive(Default)]
struct State { ix: Ix, open: Vec<&'static str>, pressed: Vec<&'static str>, name: rune::TextEdit,
    /// No control of the first dialog asks for the focus.
    plain: bool }
impl HasIx for State { fn ix(&self) -> &Ix { &self.ix } fn ix_mut(&mut self) -> &mut Ix { &mut self.ix } }

fn close(s: &mut State, tx: &mut Tx) { s.open.pop(); closed(s, tx) }
fn close_one(s: &mut State, tx: &mut Tx) { s.open.retain(|dialog| *dialog != "one"); closed(s, tx) }
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().child(button_tx(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| { s.pressed.push("open"); s.open.push("one"); opened(s, "one") }));
    if s.open.contains(&"one") {
        root = root.child(dialog_view(s, cx, t, DialogSpec::new("one", "One", 300.0), close_one, |s, _| TextField::new("name").label("Name").on_edit(|s: &mut State| &mut s.name).view(s, &Theme::light(), &s.name), |s, _| vec![
            button_tx(s, &Theme::light(), "count", "Count", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| s.pressed.push("count")),
            button_tx(s, &Theme::light(), "more", "More", ButtonKind::Default, true, |s: &mut State, _: &mut Tx| { s.open.push("two"); opened(s, "two") })].into_iter().enumerate().map(|(i, b)| if s.plain || i == 0 { b } else { b.autofocus() }).collect()));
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
