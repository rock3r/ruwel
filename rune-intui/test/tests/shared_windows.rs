//! Popups in a second window of the same state (Rune's `App::shared_window`), with both hosts (#1128).
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use rune::{Align, App, AppSpec, Cx, Env, Key, KeyEvent, Mods, PointerButton, PopupId, Runtime, SharedWindowSpec, El, Side, WindowHandle, WindowPointerKind, col, el};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{HasIx, Icons, Ix, Theme, shared_popup};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const SIZE: (f32, f32) = (400.0, 300.0);

struct State { ix: Ix, icons: Icons, menu: MenuButtonState, picked: Vec<&'static str>, notes: [bool; 2] }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), menu: MenuButtonState::default(), picked: Vec::new(), notes: [true; 2] } }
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
        let app = ruwel::fonts::app_with_patches(AppSpec::new("First", SIZE, State::default, first));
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

/// The button goes up later than it went down, and outside the window. The app hears it too.
#[test]
fn a_click_outside_closes_the_menu_of_the_second_window() {
    static HEARD: AtomicU32 = AtomicU32::new(0);
    for connect in [false, true] {
        HEARD.store(0, Relaxed);
        let app = ruwel::fonts::app_with_patches(AppSpec::new("First", SIZE, State::default, without_menu));
        let mut app = if connect { shared_popup::connect(app) } else { app };
        let spec = SharedWindowSpec::new("second", "Second", SIZE, with_menu).keep_running()
            .on_window_pointer(|e| if e.kind() == WindowPointerKind::Up { HEARD.fetch_add(1, Relaxed); });
        let second = shared_popup::shared_window(spec, |spec| app.shared_window(spec));
        let mut ui = Ui { rt: app.headless_runtime(SIZE, Env::default()), second };
        ui.settle();
        ui.click_menu();
        ui.second(|w| { w.pointer_move(390.0, 290.0); w.pointer_down(390.0, 290.0) });
        assert!(ui.rt.state.menu.open, "connected: {connect}: the menu waits for the release");
        ui.second(|w| { w.pointer_move(-20.0, -20.0); w.pointer_up(-20.0, -20.0) });
        assert!(!ui.rt.state.menu.open, "connected: {connect}");
        assert_eq!(HEARD.load(Relaxed), 2, "connected: {connect}");
    }
}

fn note<const AT: usize>(s: &State, cx: &mut Cx<State>) -> El {
    let root = col().w_full().h_full().child(el().key("anchor").size(40.0, 20.0));
    if !s.notes[AT] { return root }
    let place = PopupPlacement::Anchored { anchor: "anchor".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 };
    root.child(popup_view(s, cx, "note", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|s: &mut State, _| s.notes[AT] = false), place, |_, _| el().size(50.0, 30.0)))
}

/// A popup waits for the button that went down outside it, whichever that is. Another one that goes up doesn't close it.
#[test]
fn a_popup_closes_as_the_button_of_the_click_outside_goes_up() {
    use PointerButton::{Back, Forward, Middle, Primary, Secondary};
    for connect in [false, true] {
        for (button, other) in [(Primary, Secondary), (Secondary, Primary), (Middle, Primary), (Back, Primary), (Forward, Secondary)] {
            let app = ruwel::fonts::app_with_patches(AppSpec::new("First", SIZE, State::default, note::<0>));
            let mut rt = if connect { shared_popup::connect(app) } else { app }.headless_runtime(SIZE, Env::default());
            let settle = |rt: &mut Runtime<State>| for _ in 0..12 { rt.invalidate(); rt.frame(1.0 / 60.0); };
            settle(&mut rt);
            rt.pointer_move(390.0, 290.0);
            rt.button_down(390.0, 290.0, button);
            settle(&mut rt);
            assert!(rt.state.notes[0], "connected: {connect}: {button:?} is down");
            // Rune tells no observer of this press, because a button is down already.
            rt.button_down(390.0, 290.0, other);
            rt.button_up(390.0, 290.0, other);
            settle(&mut rt);
            assert!(rt.state.notes[0], "connected: {connect}: {other:?} went up, and {button:?} is down");
            rt.button_up(390.0, 290.0, button);
            settle(&mut rt);
            assert!(!rt.state.notes[0], "connected: {connect}: {button:?} went up");
        }
    }
}

/// Two windows can each have a popup with the same key that closes in a way of its own.
#[test]
fn a_click_outside_closes_the_popup_of_its_own_window() {
    for connect in [false, true] {
        for (at, button) in [(0, PointerButton::Primary), (1, PointerButton::Primary), (0, PointerButton::Middle), (1, PointerButton::Middle)] {
            let click_outside = |w: &mut Runtime<State>| { w.pointer_move(390.0, 290.0); w.button_down(390.0, 290.0, button); w.button_up(390.0, 290.0, button) };
            let app = ruwel::fonts::app_with_patches(AppSpec::new("First", SIZE, State::default, note::<0>));
            let mut app = if connect { shared_popup::connect(app) } else { app };
            let second = shared_popup::shared_window(SharedWindowSpec::new("second", "Second", SIZE, note::<1>).keep_running(), |spec| app.shared_window(spec));
            let mut ui = Ui { rt: app.headless_runtime(SIZE, Env::default()), second };
            ui.settle();
            ui.second(|_| {});
            if at == 0 { click_outside(&mut ui.rt) } else { ui.rt.with_window("second", click_outside); }
            // The windows draw in turns, as on a desktop.
            for _ in 0..12 { ui.rt.invalidate(); ui.rt.frame(1.0 / 60.0); ui.rt.with_window("second", |w| { w.invalidate(); w.frame(1.0 / 60.0) }); }
            assert_eq!(ui.rt.state.notes, [at != 0, at != 1], "connected: {connect}, a click of {button:?} in window {at}");
        }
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
