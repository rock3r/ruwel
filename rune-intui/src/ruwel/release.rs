//! Tells Ruwel when a mouse button goes up, wherever the pointer is then.
//!
//! An element of Rune sees each press in the window (`El::on_any_press`), but only its own release. A popup goes once a click outside
//! it has reached what it landed on, and the press of a text area ends with a release anywhere. So Ruwel takes it from
//! `App::on_window_pointer`, which Rune calls on every platform, also for a release outside the window.
//!
//! That call has no state, and in a quick click it comes before the press has reached its handlers. So [`went_up`] runs later:
//!
//! - In an app of [`fonts::app`](super::fonts::app), after the window's next view ([`app_view`](super::app_view)), as Rune runs
//!   it after the handlers.
//! - In an app of [`shared_popup::connect`](super::shared_popup::connect), in one of the window's next turns. Rune's popup host tells
//!   of the buttons in a popup.
//!
//! Rune tells only of the primary and the secondary button, and of touch ([`hears`]). A popup closes as another button goes down: Rune
//! gives such a click to its target only when the button goes up.
//!
//! Rune doesn't say which button it was. So with two buttons down, the first one that goes up ends both presses.
use super::HasIx;
use rune::{App, PointerButton, Tx, WindowPointerEvent, WindowPointerKind};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type WentUp<S> = fn(&mut S, &mut Tx);

/// A window, by the type of its state and its key.
type OfWindow = (TypeId, Option<String>);

thread_local! {
    /// [`went_up`] for each type of state that waits for a release. `fonts::app` knows only that a state is `'static`.
    static WAITS: RefCell<HashMap<TypeId, Rc<dyn Any>>> = RefCell::default();
    /// What asks Rune to run [`went_up`], for the windows where a button went up since their last view.
    static WENT_UP: RefCell<HashMap<OfWindow, Box<dyn Fn()>>> = RefCell::default();
    /// The windows that Ruwel hears a release of.
    static LISTENS: RefCell<HashSet<OfWindow>> = RefCell::default();
    /// The windows that [`check`] has warned of.
    static WARNED: RefCell<HashSet<OfWindow>> = RefCell::default();
}

/// Rune's `App::on_window_pointer` for an app of [`fonts::app`](super::fonts::app). Rune keeps one handler, and Ruwel needs it to
/// close its popups, so a call to Rune's own method takes Ruwel's handler away. Here both run, the earlier one first.
#[must_use]
pub fn on_window_pointer<S: 'static>(mut app: App<S>, mut f: impl FnMut(&WindowPointerEvent) + 'static) -> App<S> {
    let before = app.runtime.core.on_window_pointer.take();
    app.on_window_pointer(move |event| { if let Some(before) = &before { (before.borrow_mut())(event) } f(event) })
}

/// Whether `event` is a button that goes up, or a finger that leaves the screen.
pub(super) fn is_release(event: &WindowPointerEvent) -> bool { event.kind() == WindowPointerKind::Up }

/// Whether Rune tells when `button` goes up.
pub(super) fn hears(button: PointerButton) -> bool { matches!(button, PointerButton::Primary | PointerButton::Secondary) }

/// Runs [`went_up`] after each release in the window of `app`.
pub(super) fn listen<S: 'static>(app: App<S>) -> App<S> {
    let handle = app.handle();
    on_window_pointer(app, move |event| {
        if !is_release(event) || super::shared_popup::connected::<S>() { return }
        let Some(went_up) = WAITS.with_borrow(|w| w.get(&TypeId::of::<S>()).and_then(|f| f.downcast_ref::<WentUp<S>>().copied())) else { return };
        let later = handle.clone();
        WENT_UP.with_borrow_mut(|w| w.insert((TypeId::of::<S>(), event.window().map(str::to_owned)), Box::new(move || later.update(went_up))));
        handle.update(|_, _| {});
    })
}

/// Ruwel hears a release in the window keyed `window`.
pub(super) fn listens<S: 'static>(window: Option<&str>) {
    if cfg!(debug_assertions) { LISTENS.with_borrow_mut(|l| l.insert((TypeId::of::<S>(), window.map(str::to_owned)))); }
}

/// Warns once, in a debug build, if a popup that waits for a release opens in a second window that Ruwel doesn't hear.
pub(super) fn check<S: 'static>(window: Option<&str>) {
    let (true, Some(key)) = (cfg!(debug_assertions), window) else { return };
    let here = (TypeId::of::<S>(), Some(key.to_owned()));
    if LISTENS.with_borrow(|l| l.contains(&here)) || !WARNED.with_borrow_mut(|w| w.insert(here)) { return }
    eprintln!("ruwel: a click outside a popup of the window \"{key}\" doesn't close it. Open that window with ruwel::shared_popup::shared_window.");
}

/// The view of the window keyed `window` runs, and what was clicked has heard it.
pub(super) fn heard<S: 'static>(window: Option<&str>) {
    let update = WENT_UP.with_borrow_mut(|w| w.remove(&(TypeId::of::<S>(), window.map(str::to_owned))));
    if let Some(update) = update { update() }
}

/// The state `S` has something that ends with a release. A view or a handler calls it before the press.
pub(super) fn waits<S: HasIx>() {
    WAITS.with_borrow_mut(|w| { w.entry(TypeId::of::<S>()).or_insert_with(|| Rc::new(went_up::<S> as WentUp<S>)); });
    super::shared_popup::takes_turns::<S>();
}

/// A button went up, and what the click landed on has heard it.
pub(super) fn went_up<S: HasIx>(s: &mut S, tx: &mut Tx) {
    if s.ix_mut().field_pressed.take().is_some() { tx.instant() }
    super::popup::released(s, tx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
    use crate::ruwel::{Ix, shared_popup};
    use rune::{Align, AppSpec, Cx, El, Env, SharedWindowSpec, Side, col, el};

    #[derive(Default)]
    struct State { ix: Ix }
    impl HasIx for State {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    const SIZE: (f32, f32) = (200.0, 100.0);

    fn popup(s: &State, cx: &mut Cx<State>) -> El {
        let place = PopupPlacement::Anchored { anchor: "opener".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 };
        col().w_full().h_full().child(el().key("opener").size(40.0, 20.0))
            .child(popup_view(s, cx, "popup", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|_, _| {}), place, |_, _| el().size(50.0, 30.0)))
    }

    /// A window that Ruwel doesn't hear keeps its popup open after a click outside, and nothing else tells why.
    #[test]
    fn a_popup_in_a_shared_window_of_rune_s_own_method_gives_a_warning() {
        fn app() -> App<State> { crate::ruwel::fonts::app(AppSpec::new("first", SIZE, State::default, popup)) }
        let second = || SharedWindowSpec::new("second", "second", SIZE, popup).keep_running();
        let warned = |mut app: App<State>, open: &dyn Fn(&mut App<State>)| {
            WARNED.take();
            LISTENS.take();
            open(&mut app);
            let mut rt = app.headless_runtime(SIZE, Env::default());
            for _ in 0..4 { rt.frame(1.0 / 60.0); rt.with_window("second", |w| w.frame(1.0 / 60.0)); }
            WARNED.take().into_iter().map(|w| w.1).collect::<Vec<_>>()
        };
        assert_eq!(warned(app(), &|app| { app.shared_window(second()); }), [Some("second".to_string())]);
        assert!(warned(app(), &|app| { shared_popup::shared_window(second(), |spec| app.shared_window(spec)); }).is_empty());
    }
}
