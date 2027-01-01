//! Dialogs that Rune's own popup host shows (`ruwel::shared_popup`), with its simulated host (#762).
use rune::{AppSpec, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button::button_tx};

#[derive(Default)]
struct State { ix: Ix, open: Vec<&'static str>, pressed: Vec<&'static str> }
impl HasIx for State { fn ix(&self) -> &Ix { &self.ix } fn ix_mut(&mut self) -> &mut Ix { &mut self.ix } }

fn close(s: &mut State, tx: &mut Tx) { s.open.pop(); closed(s, tx) }
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().child(button_tx(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| { s.pressed.push("open"); s.open.push("one"); opened(s, "one") }));
    if s.open.contains(&"one") {
        root = root.child(dialog_view(s, cx, t, DialogSpec::new("one", "One", 300.0), close, |_, _| col(), |s, _| vec![
            button_tx(s, &Theme::light(), "count", "Count", ButtonKind::Outlined, true, |s: &mut State, _: &mut Tx| s.pressed.push("count")),
            button_tx(s, &Theme::light(), "more", "More", ButtonKind::Default, true, |s: &mut State, _: &mut Tx| { s.open.push("two"); opened(s, "two") }).autofocus()]));
    }
    if s.open.contains(&"two") {
        root = root.child(dialog_view(s, cx, t, DialogSpec::new("two", "Two", 200.0), close, |_, _| col(), |s, _| vec![button_tx(s, &Theme::light(), "done", "Done", ButtonKind::Default, true, close).autofocus()]));
    }
    root
}

struct Ui(Runtime<State>);
impl Ui {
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
    let app = ruwel::shared_popup::connect(ruwel::fonts::app(AppSpec::new("dialogs", (420.0, 300.0), State::default, view)));
    let mut ui = Ui(app.headless_runtime((420.0, 300.0), Env::new(false, 2.0)));
    ui.settle();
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
