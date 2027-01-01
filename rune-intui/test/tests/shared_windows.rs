//! Popups in a second window of the same state (Rune's `App::shared_window`), with both hosts (#1128).
use rune::{App, AppSpec, Cx, Env, Key, KeyEvent, Mods, PopupId, Runtime, SharedWindowSpec, El, WindowHandle, col};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{HasIx, Icons, Ix, Theme, shared_popup};

const SIZE: (f32, f32) = (400.0, 300.0);

struct State { ix: Ix, icons: Icons, menu: MenuButtonState, picked: Vec<&'static str> }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), menu: MenuButtonState::default(), picked: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn with_menu(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let item = |key: &'static str, label: &'static str| MenuEntry::Item(MenuItem::new(key, label, move |s: &mut State| s.picked.push(key)));
    let menu = MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).entries(vec![item("cut", "Cut"), item("copy", "Copy")]).icons(&s.icons).view(s, cx, t);
    col().w_full().h_full().fill(t.global_colors.panel_background).child(menu.button).children(menu.menu)
}

fn without_menu(_: &State, _: &mut Cx<State>) -> El { col().w_full().h_full() }

struct Ui { rt: Runtime<State>, second: WindowHandle }

impl Ui {
    /// An app whose second window has the menu, and whose first one has the view `first`.
    fn new(connect: bool, first: fn(&State, &mut Cx<State>) -> El) -> Self {
        let app = ruwel::fonts::app(AppSpec::new("First", SIZE, State::default, first));
        let mut app = if connect { shared_popup::connect(app) } else { app };
        let spec = SharedWindowSpec::new("second", "Second", SIZE, with_menu).keep_running();
        let second = open(connect, &mut app, spec);
        let mut ui = Ui { rt: app.headless_runtime(SIZE, Env::default()), second };
        ui.settle();
        ui
    }

    fn settle(&mut self) { for _ in 0..12 { self.rt.frame(1.0 / 60.0); } }

    /// Runs `f` in the second window.
    fn second<R>(&mut self, f: impl FnOnce(&mut Runtime<State>) -> R) -> R {
        let out = self.rt.with_window("second", |w| { w.frame(1.0 / 60.0); let out = f(w); for _ in 0..12 { w.frame(1.0 / 60.0); } out }).expect("the second window");
        self.settle();
        out
    }

    fn click_menu(&mut self) { self.second(|w| click(w, "menu")) }

    fn key(&mut self, key: Key) {
        self.second(|w| { w.key(KeyEvent { key: key.clone(), mods: Mods::default() }); w.key_up(KeyEvent { key, mods: Mods::default() }); });
    }

    /// The popup of the menu that Rune's host shows in the second window.
    fn popup(&mut self) -> Option<PopupId> { self.second(|w| shared_popup::id(&w.state, "menu.menu")) }
}

fn open(connect: bool, app: &mut App<State>, spec: SharedWindowSpec<State>) -> WindowHandle {
    if connect { shared_popup::shared_window(spec, |spec| app.shared_window(spec)) } else { app.shared_window(spec) }
}

fn click(w: &mut Runtime<State>, key: &str) {
    let (x, y) = w.find(key).unwrap_or_else(|| panic!("no {key} in {:?}", w.elements()));
    w.pointer_move(x, y); w.pointer_down(x, y); w.pointer_up(x, y);
}

#[test]
fn a_menu_in_the_second_window_gets_the_keys() {
    for connect in [false, true] {
        let mut ui = Ui::new(connect, without_menu);
        ui.click_menu();
        assert!(ui.rt.state.menu.open);
        assert_eq!(ui.popup().is_some(), connect, "the host of the popup");
        for key in [Key::Down, Key::Down, Key::Enter] { ui.key(key) }
        assert_eq!((ui.rt.state.picked.as_slice(), ui.rt.state.menu.open), (["copy"].as_slice(), false), "connected: {connect}");
        assert_eq!(ui.popup(), None);
    }
}

/// Without a screen, Rune closes a window of the patches' way and tells its popups nothing, so this is for Rune's host alone.
#[test]
fn a_menu_goes_with_its_window_and_opens_again_in_it() {
    let mut ui = Ui::new(true, without_menu);
    ui.click_menu();
    assert!(ui.popup().is_some());
    assert!(ui.rt.request_close_window("second"));
    ui.settle();
    assert!(!ui.rt.state.menu.open, "the app hears it");
    assert_eq!(shared_popup::id(&ui.rt.state, "menu.menu"), None);
    ui.second.open();
    ui.settle();
    ui.click_menu();
    assert!(ui.rt.state.menu.open && ui.popup().is_some());
}

/// Both windows show the state's one menu, so it is open in both, with the patches too. Each window has a popup of its own for it.
#[test]
fn a_menu_of_two_windows_is_open_in_both() {
    for connect in [false, true] {
        let mut ui = Ui::new(connect, with_menu);
        ui.click_menu();
        assert_eq!((in_popup(connect, &mut ui.rt), ui.second(|w| in_popup(connect, w))), (true, true), "connected: {connect}");
        for key in [Key::Down, Key::Down, Key::Enter] { ui.key(key) }
        assert_eq!(ui.rt.state.picked, ["copy"], "connected: {connect}");
        assert_eq!((in_popup(connect, &mut ui.rt), ui.second(|w| in_popup(connect, w))), (false, false), "connected: {connect}");
    }
}

/// Whether the menu's item is in the window `w` or in a popup of it.
fn in_popup(connect: bool, w: &mut Runtime<State>) -> bool {
    w.frame(1.0 / 60.0);
    if !connect { return w.find("copy").is_some() }
    let id = shared_popup::id(&w.state, "menu.menu");
    id.is_some_and(|id| w.state.ix.popups.host().popup_find(id, "copy").is_some())
}
