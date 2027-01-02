//! Shows Ruwel's popups with Rune's own `PopupHost`, from the app's one state (`PopupHost::open_shared`), without
//! Ruwel's patches to Rune (#915).
//!
//! An app asks for it with [`connect`]. Then its tooltips, combo box lists, menus and dialogs come this way, and so does what
//! the app opens with `popup::popup_view`, such as the Got It tooltips, and the input of the speed search. All popups of an app that isn't connected still take the way of the patches (`popup::native_root`).
//!
//! A popup is a tree of its own, with its own layout, focus, text input and accessibility. The window's tree has no copy of it.
//! It has these parts for it:
//!
//! - **What measures the content**, before the popup opens for the first time, because Rune opens no popup without a size. It is
//!   the content without its handlers. It draws nothing, takes no focus, and a screen reader doesn't find it. It goes as soon as
//!   the popup has a layout of its own, and from then on the size comes from there.
//! - **A key layer**, for a popup that takes the keys (`popup::outer_keys`). When such a popup opens, the control that opened it
//!   keeps the focus, as in Jewel, so the first key arrives in the window. Any other popup under this one has the same layer.
//!
//! Rune has one focus for the window and its popups. What a handler asks of `Tx` finds an element in any of them, such as
//! `Tx::focus` and `Tx::scroll_to_y`. The keys, the text and the input method go to the popup whose element has the focus.
// A browser has no native popups, so nothing there runs a turn.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
use super::popup;
use super::{HasIx, UiKey};
use rune::runtime::popup_api::{Adjust, DismissReason, Edge, Monitor, Anchor, PopupInput, PopupPosition, PopupRequest, ScreenGeometry, place_in_window};
use rune::{Cx, El, ElementInfo, PointerButton, PopupAnchorEdge, PopupAnchorRect, PopupDismissReason, PopupFallbackReason, PopupGravity, PopupHost, PopupId, PopupNotification, PopupOutcome, PopupPlacement, PopupSpec, SharedWindowSpec, Tx, WindowHandle, el};
#[cfg(not(target_arch = "wasm32"))]
use rune_host::runtime::api::config::SharedPopupSync;
#[cfg(not(target_arch = "wasm32"))]
use rune_host::runtime::api::shared_popup::{SharedPopupOp, SharedPopupOutcome};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

mod tab;
pub use tab::{passes_tab, tab_passes};
pub(super) use tab::{in_window as tab_stop, named_root, tab_from};

/// How many popups there can be at a time: as many as Rune's `PopupHost` takes.
const SLOTS: usize = 32;
/// How soon to look again at a popup that has to wait: about a frame.
const SOON: Duration = Duration::from_millis(16);
/// When Ruwel tries again to open a popup of a window that shows none for some time.
const LATER: Duration = Duration::from_millis(250);

/// How many turns a release waits: in a quick click it comes before the press has reached its handlers, and the focus that a
/// handler asked for comes one turn later.
const CLICK_TURNS: u8 = 2;

/// How many turns the focus can take to come back after the last popup is gone. Later than that, nothing gets it.
const FOCUS_TURNS: u8 = 4;

/// How many turns all that closed can take to go, and the control that gets the focus to come. A few are enough. Later than that, something the wait is for
/// doesn't exist any more.
const WAIT_TURNS: u8 = 20;

/// What a handler of a popup leaves for the tree that gets the focus after it: an `FnOnce(&mut S, &mut Tx)` in a box.
type Job = Box<dyn Any>;
type JobOf<S> = Box<dyn FnOnce(&mut S, &mut Tx)>;

type Observer = Rc<dyn Fn([f32; 2], PointerButton)>;

/// One popup that the view of the window wants open.
struct Popup {
    key: UiKey,
    /// Its content, as the window's view last built it.
    content: El,
    /// What its own view drew last. The window's view doesn't know the places in the popup, so what it built can look different.
    drawn: Option<El>,
    /// A [`Later`] that builds it anew from the app's state, for `popup::popup_view`.
    later: Option<Rc<dyn Any>>,
    /// The native popup, while there is one.
    id: Option<PopupId>,
    /// What Rune was asked for last, and what it has to be asked for.
    asked: Option<PopupPlacement>,
    wanted: Option<PopupPlacement>,
    /// Where the native popup is in the window, as Rune says.
    at: Option<[f32; 2]>,
    /// The size of the panel in the popup's own layout, and the one that the window's view knew last.
    size: Option<[f32; 2]>,
    known: Option<[f32; 2]>,
    /// What takes the keys for it in the trees under it, if it takes them.
    keys: Option<El>,
    /// Whether it is a modal popup.
    modal: bool,
    /// Whether the app closed it. Its native popup stays until the next turn, and can still hear the pointer.
    closed: bool,
    /// Which popup it is, counted as they open: a later one is over it.
    order: u64,
    /// Whether the popup goes when the window is no longer the active one.
    with_window: bool,
    /// How many elements of the window's tree hold it. Rune mounts a layer again when another one comes before it, in either
    /// order with the unmount of the old one, so the popup goes only when a turn finds none.
    mounted: i32,
    left: bool,
    /// Whether Rune refused it. It isn't asked for again until the popup closes.
    refused: bool,
    /// How often Rune said that the window can't have popups now.
    tries: u8,
    /// The element of the window that gets the focus when the popup closes around it.
    back: Option<UiKey>,
    /// Whether the focus is in it.
    focused: bool,
    /// Whether Tab goes from the window to its controls and back.
    tab: bool,
    /// The dialog whose popup this is, if it isn't focusable. Tab goes from here to the dialog, and never the other way.
    dialog: Option<UiKey>,
    /// What runs in a handler of its own tree, and how often something did.
    jobs: Vec<Job>,
    jobs_done: u64,
    /// The keymap that its tree has.
    keymap: Option<Rc<rune::Keymap>>,
}

impl Popup {
    /// Whether the app closed it, or its opener is gone. An opener that moved in the view is made anew, which also sets `left`.
    fn is_going(&self) -> bool { self.closed || self.left && self.mounted <= 0 }
}

/// An element in a popup that places another popup.
#[derive(Default)]
struct Anchored {
    /// The popup that it is in, and its box in that popup's points.
    at: Option<(UiKey, [f32; 4])>,
    /// Its box in the window's points, as the window's view knew it last.
    known: Option<[f32; 4]>,
}

type SetUp = Box<dyn FnOnce(&mut PopupHost)>;

/// What a window's view and its popups' views both use.
#[derive(Default)]
pub(super) struct Shared {
    /// By slot. The view of the popup in slot `n` is `slot_view::<S, n>`.
    slots: Vec<Option<Popup>>,
    /// Where the window is on the screen, in points, and the displays then.
    screen: Option<([f32; 2], Vec<rune::Display>)>,
    /// What hears a press outside a popup, by the popup's key.
    observers: HashMap<UiKey, Observer>,
    /// The elements of popups that place another popup, as a submenu's item does.
    anchors: HashMap<UiKey, Anchored>,
    /// The screen of a headless run, in place of `screen`.
    headless: Option<ScreenGeometry>,
    /// What changes the host of a headless run before its first popup.
    set_up: Option<SetUp>,
    /// Whether the window was not the active one in the last turn.
    inactive: bool,
    /// How many popups there were so far.
    opened: u64,
    /// The control of a dialog that gets the focus back after the dialog over it closed, and whether it can take it now.
    focus_back: Option<(UiKey, bool)>,
    /// The dialog that opened and has no focus in it yet, and how many turns it still waits for a control that asks for it.
    focus_first: Option<(UiKey, u8)>,
    /// The dialog in which no control may have the focus any more, and for how many turns nothing has it.
    focus_lost: Option<(UiKey, u8)>,
    /// The dialog that has the focus itself, or gets it, because no control in it has it.
    focus_held: Option<UiKey>,
    /// The Tab that goes from one tree to another now.
    tab: Option<tab::Pass>,
    /// The dialog that Tab goes to from a popup of its own, and whether it goes back (Shift+Tab). It goes on from the dialog's control that has
    /// the focus, if one has it.
    to_dialog: Option<(UiKey, bool)>,
    /// Whether a popup closed and the focus may not be back yet, and for how many turns all that closed is gone.
    returning: bool,
    gone: u8,
    /// For how many turns it waited before that.
    waited: u8,
    /// What waits for that ([`when_back`]).
    waiting: Vec<Job>,
    /// The keymap that a handler, perhaps in a popup, gave the window.
    new_keymap: Option<rune::Keymap>,
    /// What a handler left for the window ([`in_window`]).
    for_window: Vec<Job>,
    /// The key of the window's root.
    root: Option<String>,
    /// What goes over the content of each popup.
    cover: Option<Cover>,
}

/// The popups of the runtime whose view is running: of the window or, in the view of a popup, of the popup's window.
#[derive(Default)]
struct Here(Rc<RefCell<Shared>>);

/// The native popups of the windows that show one state. Part of [`Ix`](super::Ix), because Rune takes its hosts from the app's state.
#[derive(Default)]
pub struct Popups {
    windows: Vec<OfWindow>,
    /// The key of the window that had the last turn. What runs in a popup runs in a turn of its window, and its `Tx` has no window key.
    turn: Option<Rc<str>>,
}

/// The native popups of one window.
#[derive(Default)]
struct OfWindow {
    key: Option<Rc<str>>,
    host: Option<PopupHost>,
    /// Its popups, since its first one. A handler gets the state, and no view is running then.
    shared: Option<Rc<RefCell<Shared>>>,
    window: Option<Arc<Window>>,
    /// Which of the handles of `window` the host has.
    bound: u32,
}

/// A window that [`connect`] or [`shared_window`] got.
#[derive(Default)]
struct Window {
    /// Its handle, once Rune made one, and how many it had so far.
    handle: Mutex<(Option<WindowHandle>, u32)>,
    /// How many turns each button that went up in it or in its popups still waits, and which button it was if Rune told.
    released: Mutex<Vec<(u8, Option<PointerButton>)>>,
}

impl Window {
    fn note(&self, handle: WindowHandle) {
        let mut known = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        *known = (Some(handle), known.1 + 1);
    }

    /// A button went up.
    fn note_release(&self, button: Option<PointerButton>) { self.released.lock().unwrap_or_else(PoisonError::into_inner).push((CLICK_TURNS, button)) }

    #[cfg(not(target_arch = "wasm32"))]
    fn wake(&self) { if let Some(handle) = &self.handle.lock().unwrap_or_else(PoisonError::into_inner).0 { handle.wake_app() } }

    /// Counts a turn. Returns the buttons that went up and no longer wait, and whether one still does.
    fn releases(&self) -> (Vec<Option<PointerButton>>, bool) {
        let mut released = self.released.lock().unwrap_or_else(PoisonError::into_inner);
        let went_up = released.extract_if(.., |(turns, _)| *turns == 0).map(|(_, button)| button).collect();
        released.iter_mut().for_each(|(turns, _)| *turns -= 1);
        (went_up, !released.is_empty())
    }
}

/// A copy of an app's state has no windows of its own.
impl Clone for Popups { fn clone(&self) -> Self { Popups::default() } }
impl std::fmt::Debug for Popups { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Popups") } }

/// What Ruwel does in a window's turn for the popups of one type of state.
#[cfg(not(target_arch = "wasm32"))]
type Turn<S> = fn(&mut S, &Arc<Window>, SharedPopupOp, &mut Tx) -> SharedPopupOutcome;

/// How to get from a state to its popups.
type Access<S> = (fn(&S) -> &Popups, fn(&mut S) -> &mut Popups);

/// How many handlers of window events there can be for one type of state.
const HANDLERS: usize = 8;

type Asked = Weak<RefCell<Shared>>;

thread_local! {
    /// The [`Turn`] of each type of state that has shown a popup. `fonts::app` knows only that a state is `'static`.
    static TURNS: RefCell<HashMap<TypeId, Rc<dyn Any>>> = RefCell::default();
    /// The [`Access`] of the same types of state, for what knows only that a state is `'static`.
    static ACCESS: RefCell<HashMap<TypeId, Rc<dyn Any>>> = RefCell::default();
    /// The popups that a window's view asked for, until the window's next turn: a view can't change the state. By the type of state and the
    /// window's key.
    static ASKED: RefCell<HashMap<(TypeId, Option<String>), Asked>> = RefCell::default();
    /// The types of state that [`connect`] got.
    static CONNECTED: RefCell<HashSet<TypeId>> = RefCell::default();
    /// The apps' own handlers (`Vec<OnEvent<S>>`) for each type of state `S`. Rune takes a plain function, which can hold no data, so
    /// [`window_event`] runs its own place of this.
    static OWN: RefCell<HashMap<TypeId, Box<dyn Any>>> = RefCell::default();
}

/// What an app does with an event of its window, as in Rune's `App::on_window_event`.
type OnEvent<S> = fn(&mut S, &rune::WindowEvent, &mut Tx) -> bool;

/// Lets Rune's own host show the tooltips, combo box lists and menus of `app`'s window. It uses the app's `popup_host`, so the app
/// can't have its own. It also uses `on_window`, `on_window_event` and `on_window_pointer`, and keeps what `app` has there. After this
/// call, an app adds its own with [`on_window`], [`on_window_event`] and [`on_window_pointer`](super::release::on_window_pointer).
///
/// A second window with a state of its own is an app too (`rune::WindowSpec`), so it also needs this call. It can have the same type of
/// state. A second window of the same state needs [`shared_window`].
///
/// In a browser it does nothing: Rune has no such popups there, and an app with an `on_window` doesn't start.
pub fn connect<S: 'static>(app: rune::App<S>) -> rune::App<S> {
    #[cfg(target_arch = "wasm32")]
    return app;
    #[cfg(not(target_arch = "wasm32"))]
    connect_native(app)
}

#[cfg(not(target_arch = "wasm32"))]
fn connect_native<S: 'static>(mut app: rune::App<S>) -> rune::App<S> {
    CONNECTED.with_borrow_mut(|c| c.insert(TypeId::of::<S>()));
    let window = Arc::<Window>::default();
    app.on_window_event = Some(handler::<S>(app.on_window_event));
    // `App::popup_host` takes a plain function, which couldn't tell which app it is.
    app.runtime.shared_popup_sync = Some(sync(window.clone()));
    let (handle, here) = (app.handle(), window.clone());
    let app = super::release::on_window_pointer(app, move |event| {
        if super::release::is_release(event) { here.note_release(event.button()); handle.update(|_, _| {}) }
    });
    on_window(app, move |handle| window.note(handle.clone()))
}

/// Lets Rune's own host show the popups of a second window of an app's one state, next to those of the app's other windows. The app
/// itself comes from `ruwel::fonts::app`. `open` gives `spec` to Rune:
///
/// ```ignore
/// shared_popup::shared_window(spec, |spec| app.shared_window(spec));
/// ```
///
/// `Tx::open_shared_window` and `AppHandle::open_shared_window` go there too. It uses the `popup_host`, the `on_window_event` and the
/// `on_window_pointer` of `spec`, and keeps what `spec` has in the last two.
#[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
pub fn shared_window<S: 'static>(mut spec: SharedWindowSpec<S>, open: impl FnOnce(SharedWindowSpec<S>) -> WindowHandle) -> WindowHandle {
    let window = Arc::<Window>::default();
    super::release::listens::<S>(Some(&spec.key));
    #[cfg(not(target_arch = "wasm32"))]
    {
        spec.on_window_event = Some(handler::<S>(spec.on_window_event));
        spec.shared_popup_sync = Some(sync(window.clone()));
        let (own, here) = (spec.options.window_pointer_hook().map(|hook| hook.0.clone()), window.clone());
        spec = spec.on_window_pointer(move |event| {
            if let Some(own) = &own { (own.lock().unwrap_or_else(PoisonError::into_inner))(event) }
            if super::release::is_release(event) { here.note_release(event.button()); here.wake() }
        });
    }
    let handle = open(spec);
    window.note(handle.clone());
    handle
}

/// What Rune calls in each turn of `window`.
#[cfg(not(target_arch = "wasm32"))]
fn sync<S: 'static>(window: Arc<Window>) -> SharedPopupSync<S> {
    Arc::new(move |s: &mut S, op: SharedPopupOp, tx: &mut Tx| {
        let turn = TURNS.with_borrow(|t| t.get(&TypeId::of::<S>()).cloned());
        turn.and_then(|t| t.downcast_ref::<Turn<S>>().copied()).map_or_else(SharedPopupOutcome::default, |turn| turn(s, &window, op, tx))
    })
}

/// Rune's `App::on_window_event` for an app of [`connect`]. Rune keeps one handler, and Ruwel needs it to close its popups, so a
/// call to Rune's own method takes Ruwel's handler away. Here both run, `f` first. A later call replaces `f`.
///
/// An event that `f` consumes by returning `true` also does nothing to Ruwel's popups.
#[must_use]
pub fn on_window_event<S: 'static>(app: rune::App<S>, f: OnEvent<S>) -> rune::App<S> {
    app.on_window_event(if connected::<S>() { handler::<S>(Some(f)) } else { f })
}

/// Rune's `App::on_window`, but what `app` already does with its new window stays, such as what [`connect`] does. `f` runs last.
#[must_use]
pub fn on_window<S: 'static>(mut app: rune::App<S>, mut f: impl FnMut(&WindowHandle) + 'static) -> rune::App<S> {
    let mut before = app.on_window.take();
    app.on_window(move |window| { if let Some(before) = &mut before { before(window) } f(window) })
}

/// Ruwel's handler of window events, with `own` before it.
fn handler<S: 'static>(own: Option<OnEvent<S>>) -> OnEvent<S> {
    let Some(own) = own else { return |s, event, tx| heard(s, event, None, tx) };
    let places: [OnEvent<S>; HANDLERS] = [window_event::<S, 0>, window_event::<S, 1>, window_event::<S, 2>, window_event::<S, 3>, window_event::<S, 4>, window_event::<S, 5>, window_event::<S, 6>, window_event::<S, 7>];
    let at = OWN.with_borrow_mut(|all| {
        let all = all.entry(TypeId::of::<S>()).or_insert_with(|| Box::new(Vec::<OnEvent<S>>::new())).downcast_mut::<Vec<OnEvent<S>>>().expect("the handlers of S");
        all.iter().position(|f| std::ptr::fn_addr_eq(*f, own)).unwrap_or_else(|| { all.push(own); all.len() - 1 })
    });
    places.get(at).copied().unwrap_or_else(|| {
        popup::warn(&format!("ruwel: more than {HANDLERS} handlers of window events for {}, so popups don't hear the events of this window", std::any::type_name::<S>()));
        own
    })
}

fn window_event<S: 'static, const N: usize>(s: &mut S, event: &rune::WindowEvent, tx: &mut Tx) -> bool {
    let own = OWN.with_borrow(|all| all.get(&TypeId::of::<S>()).and_then(|f| f.downcast_ref::<Vec<OnEvent<S>>>()).and_then(|f| f.get(N).copied()));
    heard(s, event, own, tx)
}

/// Does what Ruwel's popups need after `event`, which `own` hears first.
fn heard<S: 'static>(s: &mut S, event: &rune::WindowEvent, own: Option<OnEvent<S>>, tx: &mut Tx) -> bool {
    let consumed = own.is_some_and(|f| f(s, event, tx));
    // A window that isn't there has shown no popup yet.
    let Some(here) = popups(s).and_then(|p| p.at(p.key(tx))) else { return consumed };
    // A wake that a window event handler asks for is lost when the handler changes nothing.
    #[cfg(not(target_arch = "wasm32"))]
    if matches!(event, rune::WindowEvent::Focused(_)) && let Some(window) = here.host.as_ref().and_then(PopupHost::parent_window) { window.wake_app() }
    consumed
}

/// Where the native popup keyed `popup` is, in the window's points, if it is open.
pub(super) fn rect<S: 'static>(popup: &str) -> Option<[f32; 4]> {
    let shared = of::<S>()?;
    let shared = shared.borrow();
    let p = shared.slots.iter().flatten().find(|p| p.key.as_str() == popup)?;
    let ([x, y], [w, h]) = (p.at?, p.size?);
    Some([x, y, w, h])
}

fn host<S: HasIx>(s: &mut S) -> &mut PopupHost { s.ix_mut().popups.host() }

#[cfg(not(target_arch = "wasm32"))]
fn turn<S: HasIx>(s: &mut S, window: &Arc<Window>, op: SharedPopupOp, tx: &mut Tx) -> SharedPopupOutcome {
    let run = <PopupHost as rune_host::app::SharedPopupHost>::shared_popup_op_for::<S>;
    let popups = &mut s.ix_mut().popups;
    popups.turn = tx.window_key().map(Rc::from);
    let here = popups.here();
    here.window = Some(window.clone());
    // Rune drops a request for the focus that finds no element in this turn. So the window's first popup opens in it, before its `on_mount`.
    let asked = ASKED.with_borrow_mut(|asked| asked.remove(&(TypeId::of::<S>(), tx.window_key().map(str::to_owned))));
    if let Some(shared) = asked.and_then(|asked| asked.upgrade()) { here.shared = Some(shared) }
    let req = match &op {
        SharedPopupOp::Sync(req) => req,
        SharedPopupOp::ParentClosed => {
            let mut outcome = run(s, host::<S>, op, tx);
            outcome.mutated |= notes(s, tx);
            s.ix_mut().popups.forget();
            return outcome;
        }
        _ => return run(s, host::<S>, op, tx),
    };
    // Rune tells only the root element that the window is no longer the active one, and the root is the app's.
    let active = req.parent_window_focused;
    let shared = s.ix().popups.shared();
    let was_inactive = shared.as_ref().is_some_and(|shared| std::mem::replace(&mut shared.borrow_mut().inactive, !active));
    if was_inactive == active { host(s).handle_parent_focus_changed(active) }
    left(s, tx);
    let opened = s.ix_mut().popups.here().settle::<S>(tx);
    let mut outcome = run(s, host::<S>, op, tx);
    let mut changed = opened | notes(s, tx);
    if let Some(shared) = &shared {
        let host = host(s);
        for p in shared.borrow_mut().slots.iter_mut().flatten() {
            let at = p.id.and_then(|id| host.root_relative_rect(id)).map(|r| [r.x(), r.y()]);
            changed |= at != p.at || p.size != p.known;
            (p.at, p.known) = (at, p.size);
        }
        // Each change asks for one new view. The view may no longer want what changed, as when a submenu closed.
        let places: Vec<_> = { let shared = shared.borrow(); shared.anchors.iter().map(|(key, a)| (key.clone(), shared.in_window(a))).collect() };
        for (key, at) in places {
            if let Some(a) = shared.borrow_mut().anchors.get_mut(&key) { changed |= a.known != at; a.known = at }
        }
    }
    if let Some(shared) = &shared {
        let in_dialog = tab::in_dialog(&shared.borrow(), host(s));
        if tab::turn(&mut shared.borrow_mut(), in_dialog, tx) { tx.wake_after(SOON) }
    }
    if let Some((key, _)) = shared.as_ref().and_then(|shared| shared.borrow_mut().focus_back.take_if(|f| f.1)) { tx.focus(key, false); changed = true }
    if let Some(shared) = &shared {
        let mut shared = shared.borrow_mut();
        match &mut shared.focus_first {
            Some((_, turns)) if *turns > 0 => { *turns -= 1; changed = true }
            first => if let Some((dialog, _)) = first.take() {
                tx.focus_next_in(dialog_key(&dialog), tx.focus_visible());
                // Rune says nothing when the dialog has no control.
                (shared.focus_lost, changed) = (Some((dialog, 0)), true)
            }
        }
        changed |= shared.hold_focus(tx);
    }
    changed |= keymap::<S>(s, tx);
    let jobs = shared.as_ref().map(|shared| std::mem::take(&mut shared.borrow_mut().for_window)).unwrap_or_default();
    changed |= !jobs.is_empty();
    run_jobs(jobs, s, tx);
    let (went_up, waits) = window.releases();
    changed |= !went_up.is_empty() | waits;
    for button in went_up { super::release::went_up(s, button, tx) }
    changed |= focus_is_back(s, waits, tx);
    outcome.mutated |= changed;
    outcome
}

/// Gives each popup the window's keymap. Rune has one for each tree, and the app sets only the window's. Returns whether a view has to run.
#[cfg(not(target_arch = "wasm32"))]
fn keymap<S: HasIx>(s: &S, tx: &mut Tx) -> bool {
    let Some(shared) = s.ix().popups.shared() else { return false };
    if let Some(keymap) = shared.borrow_mut().new_keymap.take() { tx.set_keymap(keymap); return true }
    let Some(snapshot) = tx.cold().and_then(|cold| cold.keymap_snapshot.as_deref()) else { return false };
    let mut changed = false;
    for p in shared.borrow_mut().slots.iter_mut().flatten().filter(|p| p.keymap != snapshot.keymap) {
        p.keymap = snapshot.keymap.clone();
        let keymap = p.keymap.clone();
        let job: JobOf<S> = Box::new(move |_, tx| match keymap { Some(keymap) => tx.set_keymap((*keymap).clone()), None => tx.clear_keymap() });
        p.jobs.push(Box::new(job));
        changed = true;
    }
    changed
}

/// Notes whether the focus is back after a popup that closed, and then runs what waits for it: in the popup that has the focus, or here for the
/// window. `closes` is whether a click still waits to close a popup. Returns whether a turn has to follow.
#[cfg(not(target_arch = "wasm32"))]
fn focus_is_back<S: HasIx>(s: &mut S, closes: bool, tx: &mut Tx) -> bool {
    let Some(shared) = s.ix().popups.shared().filter(|shared| shared.borrow().returning) else { return false };
    let jobs = {
        let shared = &mut *shared.borrow_mut();
        let waits = closes || shared.focus_back.is_some() || shared.slots.iter().flatten().any(Popup::is_going);
        if waits && shared.waited < WAIT_TURNS { (shared.waited, shared.gone) = (shared.waited + 1, 0); return true }
        // The dialog lost the control while another one was over it. Its first control gets the focus, as when it opened.
        if shared.focus_back.take().is_some() && let Some(p) = shared.slots.iter().flatten().filter(|p| p.modal && !p.is_going()).max_by_key(|p| p.order) {
            shared.focus_first = Some((p.key.clone(), 0));
            return true;
        }
        shared.gone += 1;
        let focused = tx.focused_path().is_some() || shared.slots.iter().flatten().any(|p| p.focused);
        // Rune moves the focus after the turn that asks for it.
        if shared.gone < if focused { 2 } else { FOCUS_TURNS } { return true }
        (shared.returning, shared.gone, shared.waited) = (false, 0, 0);
        let jobs = std::mem::take(&mut shared.waiting);
        match shared.slots.iter_mut().flatten().filter(|p| p.focused).max_by_key(|p| p.order) {
            Some(p) => { p.jobs.extend(jobs); return true }
            None => jobs,
        }
    };
    run_jobs(jobs, s, tx);
    true
}

fn run_jobs<S: 'static>(jobs: Vec<Job>, s: &mut S, tx: &mut Tx) {
    for job in jobs { if let Ok(job) = job.downcast::<JobOf<S>>() { job(s, tx) } }
}

/// Leaves `keymap` for the window of `tx`, whose next turn sets it.
pub(super) fn set_keymap<S: HasIx>(s: &S, keymap: &rune::Keymap, tx: &mut Tx) {
    let Some(shared) = s.ix().popups.of(tx) else { return };
    shared.borrow_mut().new_keymap = Some(keymap.clone());
    tx.request_poll()
}

/// Leaves `job` for the next turn of the window of `tx`. Returns it if no popup of Rune's own host is open.
pub(super) fn in_window<S: HasIx>(s: &S, job: JobOf<S>, tx: &mut Tx) -> Option<JobOf<S>> {
    let Some(shared) = s.ix().popups.of(tx).filter(|shared| shared.borrow().slots.iter().any(Option::is_some)) else { return Some(job) };
    shared.borrow_mut().for_window.push(Box::new(job));
    tx.request_poll();
    None
}

/// Leaves `job` for the tree that has the focus after the popups that close now. Returns it if no popup of Rune's own host is open.
pub(super) fn when_back<S: HasIx>(s: &S, job: JobOf<S>, tx: &mut Tx) -> Option<JobOf<S>> {
    let Some(shared) = s.ix().popups.of(tx) else { return Some(job) };
    let mut waits = shared.borrow_mut();
    if !waits.returning && waits.slots.iter().all(Option::is_none) { return Some(job) }
    waits.wait();
    waits.waiting.push(Box::new(job));
    drop(waits);
    tx.request_poll();
    None
}

/// Takes the hover and the focus from the popups that go in this turn. Their trees go with them, and nothing in them hears it.
#[cfg(not(target_arch = "wasm32"))]
fn left<S: HasIx>(s: &mut S, tx: &mut Tx) {
    let Some(shared) = s.ix().popups.shared() else { return };
    let gone: Vec<_> = shared.borrow().slots.iter().flatten().filter(|p| p.left && p.mounted <= 0).map(|p| (p.key.clone(), p.back.clone().filter(|_| p.focused))).collect();
    for (key, back) in gone {
        let ix = s.ix_mut();
        if let Some((control, _)) = ix.hover_scope.take_if(|h| h.1 == key) {
            for slot in [&mut ix.hovered, &mut ix.hover_in_popup] { slot.take_if(|h| *h == control); }
        }
        if let Some(back) = back { tx.focus(back, tx.focus_visible()) }
    }
}

/// Gives the focus to the element of the window keyed `to` when the popup keyed `key` closes with the focus in it. Rune's
/// `El::focus_return` finds only what is in the popup's own tree.
pub(super) fn returns_focus<S: 'static>(key: &UiKey, to: UiKey) {
    if let Some(shared) = of::<S>() && let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.key == *key) { p.back = Some(to) }
}

/// Gives the focus to the element keyed `key`, which a popup that closes now hangs from. In a dialog it waits for the dialog's tree, where the
/// element may take no focus before.
pub(super) fn focus_anchor<S: HasIx>(s: &S, key: &str, ring: bool, tx: &mut Tx) {
    match s.ix().popups.of(tx).cloned().filter(|shared| shared.borrow().popup_of(key).is_some()) {
        Some(shared) => { shared.borrow_mut().give_back(key.to_owned().into()); tx.request_poll() }
        None => tx.focus(key, ring),
    }
}

/// Hears what became of the popups. Returns whether a view has to run again.
fn notes<S: HasIx>(s: &mut S, tx: &mut Tx) -> bool {
    let mut changed = false;
    let Some(shared) = s.ix().popups.shared() else { return false };
    for note in host(s).take_notifications() {
        let (id, reason) = match note {
            // The app didn't close it, so it opens again at its place in the window. Rune's Windows and X11 hosts do this when they can't place a popup again after the window moved.
            PopupNotification::Dismissed { id, reason: PopupDismissReason::ParentMoved | PopupDismissReason::ParentResized } => {
                if let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.id == Some(id)) { p.id = None; p.asked = None; tx.wake_after(SOON) }
                continue;
            }
            PopupNotification::Dismissed { id, reason } => (id, match reason {
                PopupDismissReason::OutsideClick => DismissReason::OutsideClick,
                PopupDismissReason::Escape => DismissReason::Escape,
                PopupDismissReason::ParentDeactivated => DismissReason::ParentDeactivated,
                PopupDismissReason::ParentClosed => DismissReason::ParentClosed,
                _ => continue,
            }),
            PopupNotification::FallbackRequired { id, reason } => {
                if let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.id == Some(id)) { p.id = None; p.refuse(&format!("{reason:?}")); changed = true }
                continue;
            }
            // The window hears no button of a popup, and Rune doesn't say which one it was.
            PopupNotification::PointerButtonOnPopup { pressed: false, .. } => {
                if let Some(window) = &s.ix_mut().popups.here().window { window.note_release(None) }
                changed = true;
                continue;
            }
            _ => continue,
        };
        let key = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.id == Some(id)).map(|p| { p.id = None; p.refused = true; p.key.clone() });
        if let Some(key) = key { popup::on_popup::<S>(s, &key, rune::runtime::popup_api::PopupEvent::Dismissed(reason), tx); changed = true }
    }
    changed
}

impl Popups {
    /// The key of the window that `tx` is for, also in a popup.
    pub(super) fn key<'a>(&'a self, tx: &'a Tx) -> Option<&'a str> { tx.window_key().or(self.turn.as_deref()) }

    fn at(&self, key: Option<&str>) -> Option<&OfWindow> { self.windows.iter().find(|w| w.key.as_deref() == key) }

    /// The entry of the window keyed `key`. One without a key is of a test that took the host before the window's first turn.
    fn entry(&mut self, key: Option<Rc<str>>) -> &mut OfWindow {
        let at = self.windows.iter().position(|w| w.key == key).or_else(|| self.windows.iter().position(|w| w.key.is_none())).unwrap_or_else(|| {
            self.windows.push(OfWindow::default());
            self.windows.len() - 1
        });
        let entry = &mut self.windows[at];
        entry.key = key;
        entry
    }

    /// The window that had the last turn.
    fn here(&mut self) -> &mut OfWindow { self.entry(self.turn.clone()) }

    /// The popups of the window that had the last turn.
    fn shared(&self) -> Option<Rc<RefCell<Shared>>> { self.at(self.turn.as_deref())?.shared.clone() }

    /// The popups of the window that `tx` is for.
    pub(super) fn of(&self, tx: &Tx) -> Option<&Rc<RefCell<Shared>>> { self.at(self.key(tx))?.shared.as_ref() }

    /// The popups of each window. Two windows with the same view have popups with the same key.
    fn all(&self) -> impl Iterator<Item = &Rc<RefCell<Shared>>> { self.windows.iter().filter_map(|w| w.shared.as_ref()) }

    /// The window that had the last turn closed. Its view can come back, and then it starts anew.
    fn forget(&mut self) {
        let turn = self.turn.take();
        if let Some(shared) = self.at(turn.as_deref()).and_then(|w| w.shared.clone()) { *shared.borrow_mut() = Shared::default() }
        self.windows.retain(|w| w.key != turn);
        self.turn = self.windows.first().and_then(|w| w.key.clone());
    }

    /// Gives the focus to `key` in the dialog under the one that closes now.
    pub(super) fn give_back(&self, key: UiKey, tx: &Tx) { if let Some(shared) = self.of(tx) { shared.borrow_mut().give_back(key) } }

    /// Records that the app closed the popup keyed `key`, and with it what opened over it.
    pub(super) fn note_closed(&self, key: &UiKey) {
        for shared in self.all() {
            let mut shared = shared.borrow_mut();
            let Some(order) = shared.slots.iter().flatten().find(|p| p.key == *key).map(|p| p.order) else { continue };
            for p in shared.slots.iter_mut().flatten().filter(|p| p.order >= order) { p.closed = true }
            shared.wait();
        }
    }

    /// Whether a popup closed and the focus may not be back yet.
    pub(super) fn is_returning(&self) -> bool { self.all().any(|shared| shared.borrow().returning) }

    /// Whether the app closed the popup keyed `key`, while Rune's own host still shows it.
    pub(super) fn is_closed(&self, key: &UiKey) -> bool { self.all().any(|shared| shared.borrow().slots.iter().flatten().any(|p| p.key == *key && p.closed)) }

    /// Rune's host of the window that had the last turn. Tests read the popups' trees and pixels from it.
    pub fn host(&mut self) -> &mut PopupHost { self.here().host() }
}

impl OfWindow {
    fn host(&mut self) -> &mut PopupHost { self.host.get_or_insert_with(PopupHost::new) }

    /// Opens, moves and closes the native popups so that they are what the view wants. Returns whether a view has to run again.
    fn settle<S: HasIx>(&mut self, tx: &mut Tx) -> bool {
        let Some(shared) = self.shared.clone() else { return false };
        if let Some((Some(handle), count)) = self.window.as_ref().map(|w| w.handle.lock().unwrap_or_else(PoisonError::into_inner).clone()) && count != self.bound {
            self.bound = count;
            self.host().bind_window(handle);
        }
        let set_up = shared.borrow_mut().set_up.take();
        if let Some(set_up) = set_up { set_up(self.host()) }
        let mut gone = Vec::new();
        {
            let shared = &mut *shared.borrow_mut();
            for slot in &mut shared.slots {
                if let Some(p) = slot.take_if(|p| p.left && p.mounted <= 0) { shared.observers.remove(&p.key); gone.extend(p.id) }
            }
            let slots = &shared.slots;
            shared.anchors.retain(|_, a| a.at.as_ref().is_none_or(|(popup, _)| slots.iter().flatten().any(|p| p.key == *popup)));
        }
        for id in gone { self.host().dismiss(id, PopupDismissReason::Programmatic) }
        let mut changed = false;
        let count = shared.borrow().slots.len();
        for n in 0..count {
            let (id, wanted, with_window) = match &shared.borrow().slots[n] {
                Some(p) if p.asked != p.wanted && !p.refused => (p.id, p.wanted, p.with_window),
                _ => continue,
            };
            let Some(place) = wanted else { continue };
            let result = match id {
                Some(id) => {
                    // Rune moves only a popup that is on the screen.
                    if !self.host().state(id).is_some_and(rune::PopupState::is_mapped) { tx.wake_after(SOON); continue }
                    match self.host().reposition(id, place) {
                        Ok(_) => Ok(id),
                        // A popup that can't move opens again at its new place.
                        Err(_) => {
                            self.host().dismiss(id, PopupDismissReason::Programmatic);
                            if let Some(p) = &mut shared.borrow_mut().slots[n] { p.id = None }
                            tx.wake_after(SOON);
                            continue;
                        }
                    }
                }
                None => {
                    let spec = PopupSpec::new(place).dismiss_on_outside_click(false).dismiss_on_escape(false).dismiss_on_parent_deactivate(with_window);
                    match self.host().open_shared(&spec, views::<S>()[n]) {
                        PopupOutcome::Native(handle) => { changed = true; Ok(handle.id()) }
                        // Before the first frame of the window there is no renderer yet, and Windows shows the window only after it.
                        PopupOutcome::FallbackInWindow(PopupFallbackReason::NoSurfaceRenderer) => { tx.wake_after(SOON); continue }
                        // A minimised window can't have popups either, and it can stay so for long.
                        PopupOutcome::FallbackInWindow(PopupFallbackReason::ParentNotAvailable) => {
                            let tries = shared.borrow_mut().slots[n].as_mut().map_or(0, |p| { p.tries = p.tries.saturating_add(1); p.tries });
                            tx.wake_after(if tries < 120 { SOON } else { LATER });
                            continue;
                        }
                        PopupOutcome::FallbackInWindow(why) => Err(format!("{why:?}")),
                    }
                }
            };
            if let Some(p) = &mut shared.borrow_mut().slots[n] {
                match result { Ok(id) => { p.id = Some(id); p.asked = Some(place) } Err(why) => { p.refuse(&why); changed = true } }
            }
        }
        changed
    }
}

impl Popup {
    /// A popup is a window of its own or it isn't there: Ruwel never draws it inside the window instead. So a popup that Rune
    /// refuses is a bug to see.
    fn refuse(&mut self, why: &str) {
        self.refused = true;
        popup::warn(&format!("ruwel: popup {}: Rune opened no native popup for it: {why}. It isn't shown (docs/popups.md)", self.key));
    }
}

impl Shared {
    /// The displays in the window's points. `None` where the system tells no app where its window is, as on Wayland.
    fn geometry(&self, scale: f32) -> Option<ScreenGeometry> {
        if self.headless.is_some() { return self.headless.clone() }
        let (origin, displays) = self.screen.as_ref()?;
        if displays.is_empty() || displays.iter().any(|d| matches!(d.native_id(), Some(rune::NativeDisplayId::Wayland(_)))) { return None }
        let primary = displays.iter().find(|d| d.primary).unwrap_or(&displays[0]).position;
        let monitors = displays.iter().map(|d| {
            let ((x, y), (w, h)) = d.work_area();
            // On macOS a point is as large on each display. Elsewhere the window's own scale counts (`El::on_screen_layout`).
            if cfg!(target_os = "macos") {
                let ([bx, by, ..], s) = (d.native_bounds(), d.scale);
                return Monitor::new([(bx + f64::from(x - d.position.0) / s) as f32, (by + f64::from(y - d.position.1) / s) as f32, (f64::from(w) / s) as f32, (f64::from(h) / s) as f32], s as f32);
            }
            Monitor::new([(x - primary.0) as f32 / scale, (y - primary.1) as f32 / scale, w as f32 / scale, h as f32 / scale], scale)
        }).collect();
        Some(ScreenGeometry { origin: *origin, monitors })
    }
}

/// The popups of the window whose view, or whose popup's view, is running, if [`connect`] got apps with this type of state. Only for a
/// view: a handler takes them from its state ([`Popups::shared`]).
pub(super) fn of<S: 'static>() -> Option<Rc<RefCell<Shared>>> { connected::<S>().then(|| rune::runtime_slot(Here::default, None).borrow().0.clone()) }

/// [`of`] for a test, which has the window's runtime.
fn of_runtime<S: 'static>(rt: &rune::Runtime<S>) -> Option<Rc<RefCell<Shared>>> {
    let _slots = rt.host.companion.scope(rt.commit.commits);
    of::<S>()
}

/// What `state` has of its window's popups, for what knows only that it is `'static`. `None` until an app with this type of state has shown a popup.
fn popups<S: 'static>(state: &S) -> Option<&Popups> { Some(access::<S>()?.0(state)) }

/// The popups of the window that had the last turn.
fn of_state<S: 'static>(state: &S) -> Option<Rc<RefCell<Shared>>> { popups(state)?.shared() }

/// The box of the element keyed `key` in the popup that it is in, in that popup's points. See [`Shared::anchor`].
pub(super) fn in_own_popup<S: 'static>(key: &UiKey) -> Option<[f32; 4]> { of::<S>()?.borrow().anchors.get(key)?.at.as_ref().map(|at| at.1) }

/// Lets Tab get from the controls of the popup keyed `key` to those of its `dialog`, or to those of the window and back. Returns whether the
/// window has to hold a [`tab_stop`] for it.
pub(super) fn takes_tab<S: 'static>(key: &UiKey, dialog: Option<UiKey>) -> bool {
    of::<S>().is_some_and(|shared| shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.key == *key)
        .is_some_and(|p| { (p.tab, p.dialog) = (dialog.is_none(), dialog); p.tab }))
}

/// Whether Rune's own host shows the popup keyed `key`, or is asked to. For a view.
pub(super) fn shows<S: 'static>(key: &UiKey) -> bool { of::<S>().is_some_and(|shared| shared.borrow().slots.iter().flatten().any(|p| p.key == *key)) }

/// The native popup keyed `key`, if it is open in the window of `state` that had the last turn. Tests use it with [`Popups::host`].
pub fn id<S: 'static>(state: &S, key: &str) -> Option<PopupId> { of_state(state)?.borrow().id(key) }

/// What the Layout Inspector puts over the content of a popup, from the popup's key and its place in the window's points.
pub(super) type Cover = Rc<dyn Fn(&str, [f32; 4]) -> Vec<El>>;

/// Puts `over` over the content of each popup of the window whose view is running, until the next call.
pub(super) fn cover<S: 'static>(over: Option<Cover>) {
    if let Some(shared) = of::<S>() { shared.borrow_mut().cover = over }
}

/// What the path of each element of the popup keyed `key` begins with in [`elements`].
pub fn path_prefix(key: &str) -> String { format!("popup {key}/") }

/// `e` of the popup keyed `popup`, which is at `at` in the window's points, as an element of the window.
pub fn element_in_window(mut e: ElementInfo, popup: &str, at: [f32; 2]) -> ElementInfo {
    for rect in [&mut e.rect, &mut e.target, &mut e.visible].into_iter().chain(&mut e.caret) {
        rect[0] += at[0];
        rect[1] += at[1];
    }
    e.path.insert_str(0, &path_prefix(popup));
    e
}

/// Each open native popup, the lowest first: its key, its place in the window's points, and its elements in its own points.
pub fn trees<S: 'static>(state: &S) -> Vec<(UiKey, [f32; 4], Vec<ElementInfo>)> {
    let Some(host) = host_in(state) else { return Vec::new() };
    open(state).into_iter().filter_map(|(key, id)| {
        let r = host.root_relative_rect(id)?;
        Some((key, [r.x(), r.y(), r.width(), r.height()], host.popup_elements(id)))
    }).collect()
}

/// What a screen reader gets of the native popup keyed `key`, in the popup's own points.
pub fn accessibility<S: 'static>(state: &S, key: &str) -> Option<serde_json::Value> {
    let (host, id) = (host_in(state)?, id(state, key)?);
    Some(super::accessibility_value(&host.popup_accessibility_json(id)?.to_string(), &host.popup_elements(id)))
}

/// What Rune drew last of the native popup keyed `key`.
pub(super) fn drawn<S: 'static>(state: &S, key: &str) -> Option<super::layout_lint::Drawn> {
    host_in(state)?.popup_scene(id(state, key)?).map(super::layout_lint::Drawn::of_popup)
}

/// Adds the popup keyed `popup`, whose elements are `tree`, to the elements of the window in `all`.
pub fn add_to_window(all: &mut Vec<ElementInfo>, popup: &str, [x, y, ..]: [f32; 4], tree: Vec<ElementInfo>) {
    let first = all.len();
    all.extend(tree.into_iter().map(|e| ElementInfo { parent: e.parent.map(|at| first + at), ..element_in_window(e, popup, [x, y]) }));
}

/// Places the native popups of `rt` on `screen`, for a headless run, which has no display.
pub fn headless_screen<S: 'static>(rt: &rune::Runtime<S>, screen: ScreenGeometry) { if let Some(shared) = of_runtime(rt) { shared.borrow_mut().headless = Some(screen) } }

/// An app or a runtime with the state `S` starts without [`connect`]. What was connected before no longer counts.
pub(super) fn disconnect<S: 'static>() { CONNECTED.with_borrow_mut(|c| c.remove(&TypeId::of::<S>())); }

/// Whether [`connect`] got the last app whose state is an `S`.
pub fn connected<S: 'static>() -> bool { CONNECTED.with_borrow(|c| c.contains(&TypeId::of::<S>())) }

/// Changes the host of a headless run before its first popup opens, as `ruwel-test` does for a clock of its own.
pub fn on_headless_host<S: 'static>(rt: &rune::Runtime<S>, set_up: impl FnOnce(&mut PopupHost) + 'static) { if let Some(shared) = of_runtime(rt) { shared.borrow_mut().set_up = Some(Box::new(set_up)) } }

fn access<S: 'static>() -> Option<Access<S>> { ACCESS.with_borrow(|a| a.get(&TypeId::of::<S>()).cloned())?.downcast_ref::<Access<S>>().copied() }

/// Rune's host in `state`, for a test that doesn't know how the state holds it. `None` until the app has shown a popup.
pub fn host_in<S: 'static>(state: &S) -> Option<&PopupHost> { let popups = popups(state)?; popups.at(popups.turn.as_deref())?.host.as_ref() }

/// [`host_in`], to send input to a popup.
pub fn host_in_mut<S: 'static>(state: &mut S) -> Option<&mut PopupHost> { Some(access::<S>()?.1(state).host()) }

/// The open native popups in the window of `state` that had the last turn, by key, the lowest first. Tests use it with [`Popups::host`].
pub fn open<S: 'static>(state: &S) -> Vec<(UiKey, PopupId)> {
    let Some(shared) = of_state(state) else { return Vec::new() };
    let mut open: Vec<_> = shared.borrow().slots.iter().flatten().filter_map(|p| Some((p.order, p.key.clone(), p.id?))).collect();
    open.sort_by_key(|p| p.0);
    open.into_iter().map(|(_, key, id)| (key, id)).collect()
}

/// Room on each side of a window whose place the system hides.
const FAR: f32 = 1.0e5;

impl Shared {
    pub(super) fn id(&self, key: &str) -> Option<PopupId> { self.slots.iter().flatten().find(|p| p.key.as_str() == key).and_then(|p| p.id) }

    /// Gives the focus to `key`, in the dialog under the one that closes now. Rune gives the focus before it builds that
    /// dialog's tree again, which is still inert then, so the focus waits for the tree.
    pub(super) fn give_back(&mut self, key: UiKey) { self.focus_back = Some((key, false)); self.wait() }

    /// Gives the focus to the dialog itself when no control in it has it any more, as when the control was disabled or went. Rune gives the keys
    /// to the window then, which is inert, so Escape and Tab would do nothing. Returns whether another turn has to come.
    #[cfg(not(target_arch = "wasm32"))]
    fn hold_focus(&mut self, tx: &mut Tx) -> bool {
        // Rune gives the focus back itself as the window becomes the active one.
        if self.inactive { return false }
        let Some((dialog, turns)) = &mut self.focus_lost else { return false };
        // The window is inert, so only a popup can have the focus.
        if self.slots.iter().flatten().any(|p| p.focused) { self.focus_lost = None; return false }
        if self.focus_first.is_some() || self.focus_back.is_some() || self.returning || self.tab.is_some() || self.to_dialog.is_some() { *turns = 0; return true }
        let order = self.slots.iter().flatten().find(|p| p.key == *dialog && !p.is_going()).map(|p| p.order);
        // A popup over it that takes the keys, as a menu or another dialog does, gets the focus by itself.
        if order.is_none_or(|order| self.slots.iter().flatten().any(|p| p.order > order && p.keys.is_some())) { self.focus_lost = None; return false }
        *turns += 1;
        match *turns {
            // Rune moves the focus after the turn that asks for it.
            ..FOCUS_TURNS => {}
            // The dialog can take the focus only after its view ran.
            FOCUS_TURNS => self.focus_held = Some(dialog.clone()),
            _ => { tx.focus(dialog_key(dialog), false); self.focus_lost = None }
        }
        true
    }

    /// Starts to wait for the focus ([`focus_is_back`]).
    fn wait(&mut self) { (self.returning, self.waited) = (true, 0) }

    /// The screen, for a popup's place. Where the system hides it, a screen without near edges.
    pub(super) fn screen(&self, scale: f32) -> ScreenGeometry {
        self.geometry(scale).unwrap_or_else(|| ScreenGeometry { origin: [0.0, 0.0], monitors: vec![Monitor::new([-FAR, -FAR, 2.0 * FAR, 2.0 * FAR], scale)] })
    }

    /// The size of the largest display, in points: no popup is larger.
    fn largest(&self, scale: f32) -> (f32, f32) {
        self.screen.iter().flat_map(|(_, d)| d).map(|d| d.work_area().1).fold(None, |m: Option<(u32, u32)>, (w, h)| Some(m.map_or((w, h), |m| (m.0.max(w), m.1.max(h)))))
            .map_or((FAR, FAR), |(w, h)| (w as f32 / scale, h as f32 / scale))
    }

    /// The size of the popup keyed `key`: the one in its own layout or, before it has one, the one that the window measured.
    pub(super) fn size<S>(&self, cx: &Cx<S>, key: &UiKey) -> Option<[f32; 2]> {
        self.slots.iter().flatten().find(|p| p.key == *key).and_then(|p| p.size).or_else(|| cx.layout(key).map(|r| [r[2], r[3]]))
    }

    /// The box of the element keyed `key` of a popup, in the window's points. The popup's view looks for it from now on.
    pub(super) fn anchor(&mut self, key: &UiKey) -> Option<[f32; 4]> {
        let at = self.anchors.get(key).and_then(|a| self.in_window(a));
        self.anchors.entry(key.clone()).or_default().known = at;
        at
    }

    /// The popup that the element keyed `key` is in, if a popup hangs from it and it isn't in the window.
    fn popup_of(&self, key: &str) -> Option<UiKey> { self.anchors.iter().find(|(k, _)| k.as_str() == key)?.1.at.as_ref().map(|at| at.0.clone()) }

    fn in_window(&self, a: &Anchored) -> Option<[f32; 4]> {
        let (popup, [x, y, w, h]) = a.at.as_ref()?;
        let [px, py] = self.slots.iter().flatten().find(|p| p.key == *popup)?.at?;
        Some([px + x, py + y, *w, *h])
    }

    /// Keeps what hears a press outside the popup keyed `key`: also a press on another popup.
    pub(super) fn observe(&mut self, key: &UiKey, f: Observer) { self.observers.insert(key.clone(), f); }
}

/// Ruwel has something to do in the turns of the windows that show a state `S`.
pub(super) fn takes_turns<S: HasIx>() {
    #[cfg(not(target_arch = "wasm32"))]
    TURNS.with_borrow_mut(|t| { t.entry(TypeId::of::<S>()).or_insert_with(|| Rc::new(turn::<S> as Turn<S>)); });
}

/// What opens a popup of `shared`, and whether what it hangs from has a place yet. The popup opens once it has. The last one is
/// whether Tab goes from the window to its controls and back ([`tab_stop`]).
pub(super) struct Opener(pub Rc<RefCell<Shared>>, pub bool, pub bool);

impl Opener {
    /// Whether the popup keyed `key` is open.
    pub(super) fn is_open(&self, key: &UiKey) -> bool { self.0.borrow().id(key.as_str()).is_some() }

    /// Whether Rune refused the popup keyed `key`, which is still open for the app.
    pub(super) fn refused(&self, key: &UiKey) -> bool { self.0.borrow().slots.iter().flatten().any(|p| p.key == *key && p.refused) }

    /// The part of the window's tree that opens and moves the native popup keyed `key`, with `panel` in it. `max` is the room of
    /// the screen, and `keys` what takes the keys for the popup in the trees under it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn root<S: HasIx>(&self, cx: &Cx<S>, key: &UiKey, request: &PopupRequest, max: (f32, f32), panel: El, keys: Option<El>, modal: bool, later: Option<Later<S>>) -> El {
        let shared = &self.0;
        takes_turns::<S>();
        ACCESS.with_borrow_mut(|a| { a.entry(TypeId::of::<S>()).or_insert_with(|| { let access: Access<S> = (|s| &s.ix().popups, |s| &mut s.ix_mut().popups); Rc::new(access) }); });
        ASKED.with_borrow_mut(|asked| asked.insert((TypeId::of::<S>(), cx.window_key().map(str::to_owned)), Rc::downgrade(shared)));
        let scale = cx.env().scale;
        let size = shared.borrow().size(cx, key).map(|r| [r[0].floor().max(1.0), r[1].floor().max(1.0)]);
        let known = shared.borrow().geometry(scale);
        let largest = shared.borrow().largest(scale);
        let max = (max.0.min(largest.0), max.1.min(largest.1));
        let anchor = match &request.anchor { Anchor::Rect(r) => *r, Anchor::Key(k) => cx.window_layout(k).unwrap_or_default() };
        let screen = shared.borrow().screen(scale);
        let resolved = place_in_window(&screen, anchor, size.unwrap_or([0.0, 0.0]), request.min_size, &request.position).rect;
        // Where the compositor places the popup, Rune says where that is.
        let placed = if known.is_some() { None } else { shared.borrow().slots.iter().flatten().find(|p| p.key == *key).and_then(|p| p.at) };
        let at = placed.unwrap_or([resolved[0].floor(), resolved[1].floor()]);
        let from = cx.window_layout(&popup::layer_key(key)).map_or([0.0, 0.0], |l| [l[0], l[1]]);
        // On most systems Ruwel gives Rune the exact place, so Rune moves nothing.
        let wanted = size.filter(|_| self.1).map(|size| match known {
            Some(_) => PopupPlacement::at_point(at[0], at[1], (size[0], size[1])).flip_x(false).flip_y(false).slide_x(false).slide_y(false),
            None => placement(anchor, &request.position, size),
        }.reactive(request.position.reactive));
        let holder = move |panel: El| el().absolute(0.0, 0.0).size(max.0, max.1).child(panel.max_w(max.0).max_h(max.1).absolute(0.0, 0.0));
        let content = holder(panel);
        let later = later.map(|panel| Rc::new(Rc::new(move |s: &S, cx: &Cx<S>| holder(panel(s, cx))) as Later<S>) as Rc<dyn Any>);
        let measures = {
            let mut shared = shared.borrow_mut();
            let with_window = request.input != PopupInput::None && !modal;
            match shared.slots.iter_mut().flatten().find(|p| p.key == *key) {
                Some(p) => { p.content = content.clone(); p.later = later; p.with_window = with_window; p.wanted = wanted.or(p.wanted); p.keys = keys.clone(); p.known = p.size; p.closed = false }
                None => {
                    shared.opened += 1;
                    let order = shared.opened;
                    let popup = Some(Popup { key: key.clone(), content: content.clone(), drawn: None, later, id: None, at: None, size: None, known: None, keys: keys.clone(), modal, closed: false, order, mounted: 0, left: false, asked: None, wanted, with_window, tries: 0, refused: false, back: None, focused: false, tab: false, dialog: None, jobs: Vec::new(), jobs_done: 0, keymap: None });
                    match shared.slots.iter().position(Option::is_none) {
                        Some(free) => shared.slots[free] = popup,
                        None if shared.slots.len() < SLOTS => shared.slots.push(popup),
                        None => popup::warn(&format!("ruwel: popup {key}: {SLOTS} popups are open, so it isn't shown")),
                    }
                }
            }
            shared.slots.iter().flatten().any(|p| p.key == *key && p.size.is_none() && !p.refused)
        };
        let (came, left, here, there, placed) = (key.clone(), key.clone(), shared.clone(), shared.clone(), shared.clone());
        let measured = measures.then(|| el().absolute(at[0] - from[0], at[1] - from[1]).size(0.0, 0.0).clip_rounded(0.0).a11y_hidden().inert().trace_name(MEASURED).child(bare(content)));
        el().key(format!("{key}__native")).role("presentation").absolute(0.0, 0.0).size(0.0, 0.0)
            // Rune drops the release of a key when nothing in the window hears releases, also when the popup with the focus does.
            .on_key_up(|_: &mut S, _, _| false)
            .on_mount(move |s: &mut S, tx| {
                let popups = &mut s.ix_mut().popups;
                let window = tx.window_key().map(Rc::from);
                if popups.windows.is_empty() { popups.turn = window.clone() }
                popups.entry(window).shared.get_or_insert_with(|| here.clone());
                held(&here, &came, 1);
            })
            .on_unmount(move |_: &mut S, _| held(&there, &left, -1))
            .on_screen_layout(move |_: &mut S, r| placed.borrow_mut().screen = Some(([r[0], r[1]], rune::displays())))
            .children(measured).children(keys)
    }
}

/// The trace name of what holds the copy of a popup's content that the window lays out to measure it. The copy never shows, and it is there until the
/// app's view runs again after the popup opened. The layout lint skips it.
pub(super) const MEASURED: &str = "ruwel.measured_popup";

/// `el` with its layout and nothing else: no handler runs in it, and it takes no focus.
fn bare(mut e: El) -> El {
    std::mem::swap(&mut e.handlers, &mut el().handlers);
    e.children = std::mem::take(&mut e.children).into_iter().map(bare).collect();
    e.focusable(false)
}

/// The element around the panel of the dialog keyed `key`, in the dialog's own tree. A screen reader hears that it is modal. The first control in it gets the focus when the
/// dialog opens and no control asks for it, as Rune's `El::modal` gives it.
pub(super) fn dialog<S: HasIx>(key: &UiKey) -> El {
    let (opened, lost) = (key.clone(), key.clone());
    el().key(dialog_key(key)).role("dialog").a11y_modal()
        .on_mount(move |s: &mut S, tx| if let Some(shared) = s.ix().popups.of(tx) { shared.borrow_mut().focus_first = Some((opened.clone(), 1)) })
        .on_focus_within_change(move |s: &mut S, within, tx| if let Some(shared) = s.ix().popups.of(tx) {
            if within { shared.borrow_mut().focus_first = None } else {
                shared.borrow_mut().focus_lost = Some((lost.clone(), 0));
                tx.request_poll()
            }
        })
}

/// The key of the element around the panel of the dialog keyed `dialog`.
fn dialog_key(dialog: &UiKey) -> String { format!("{dialog}__dialog") }

/// The content of a popup whose dialog, the only child, has the focus itself ([`Shared::focus_held`]). As soon as a control takes it, Tab doesn't stop at the dialog any more.
fn holds_focus<S: HasIx>(mut content: El) -> El {
    let hold = |dialog: El| dialog.focusable(true).on_focus_change(|s: &mut S, has, tx| if !has && let Some(shared) = s.ix().popups.of(tx) { shared.borrow_mut().focus_held = None });
    content.children = std::mem::take(&mut content.children).into_iter().map(hold).collect();
    content
}

/// An element that holds the popup keyed `key` came (1) or went (-1).
fn held(shared: &RefCell<Shared>, key: &UiKey, by: i32) {
    if let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.key == *key) { p.mounted += by; p.left |= by < 0 }
}

/// `position` in Rune's own words, for a system that places the popup itself.
fn placement(anchor: [f32; 4], position: &PopupPosition, size: [f32; 2]) -> PopupPlacement {
    let edge = |e: Edge| match (e.x(), e.y()) {
        (-1, -1) => PopupAnchorEdge::TopLeft, (0, -1) => PopupAnchorEdge::Top, (1, -1) => PopupAnchorEdge::TopRight,
        (-1, 0) => PopupAnchorEdge::Left, (1, 0) => PopupAnchorEdge::Right,
        (-1, 1) => PopupAnchorEdge::BottomLeft, (0, 1) => PopupAnchorEdge::Bottom, (1, 1) => PopupAnchorEdge::BottomRight,
        _ => PopupAnchorEdge::None,
    };
    let gravity = |e: Edge| match (e.x(), e.y()) {
        (-1, -1) => PopupGravity::TopLeft, (0, -1) => PopupGravity::Top, (1, -1) => PopupGravity::TopRight,
        (-1, 0) => PopupGravity::Left, (1, 0) => PopupGravity::Right,
        (-1, 1) => PopupGravity::BottomLeft, (0, 1) => PopupGravity::Bottom, (1, 1) => PopupGravity::BottomRight,
        _ => PopupGravity::None,
    };
    let has = |a: Adjust| position.adjust.contains(a);
    // A place that Ruwel computed without the screen can be outside it, so the compositor may move the popup in.
    let free = position.adjust == Adjust::NONE;
    PopupPlacement::new(PopupAnchorRect::new(anchor[0], anchor[1], anchor[2].max(1.0), anchor[3].max(1.0)), (size[0], size[1]))
        .anchor(edge(position.anchor_edge)).gravity(gravity(position.gravity)).offset(position.offset[0], position.offset[1]).gap_xy(position.gap[0], position.gap[1])
        .flip_x(has(Adjust::FLIP_X)).flip_y(has(Adjust::FLIP_Y)).slide_x(free || has(Adjust::SLIDE_X)).slide_y(free || has(Adjust::SLIDE_Y))
}

/// What builds a popup's content from the app's state.
type Later<S> = Rc<dyn Fn(&S, &Cx<S>) -> El>;

/// The view of the native popup in slot `N`.
fn slot_view<S: HasIx, const N: usize>(s: &S, cx: &mut Cx<S>) -> El {
    cx.no_focus_rescue();
    super::app_view::count_run();
    let Some(popups) = s.ix().popups.shared() else { return el() };
    // A popup has a runtime of its own, and the popups that open from it are its window's.
    rune::runtime_slot(Here::default, None).borrow_mut().0 = popups.clone();
    let mut shared = popups.borrow_mut();
    let Some(p) = shared.slots.get_mut(N).and_then(Option::as_mut) else { return el() };
    if let Some(r) = cx.layout(&p.key) { p.size = Some([r[2], r[3]]) }
    let (me, key) = (p.key.clone(), p.key.clone());
    let later = p.later.as_ref().and_then(|l| l.downcast_ref::<Later<S>>().cloned());
    // It stays on the screen until the next turn after it closed, and the app's state has nothing to show in it any more.
    let closed = p.is_going();
    let held = shared.focus_held.as_ref() == Some(&me);
    let Some(p) = shared.slots.get_mut(N).and_then(Option::as_mut) else { return el() };
    let (at, size, order, tab, dialog) = (p.at.unwrap_or_default(), p.size.unwrap_or_default(), p.order, p.tab, p.dialog.clone());
    let drawn = if closed { p.drawn.clone() } else { None };
    // Only a handler can do something in this tree, and a new element runs one.
    let jobs = (!p.jobs.is_empty()).then(|| {
        let (popups, me) = (popups.clone(), me.clone());
        el().key(format!("{me}__jobs{}", p.jobs_done)).absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden().on_mount(move |s: &mut S, tx| {
            let jobs = popups.borrow_mut().slots.iter_mut().flatten().find(|p| p.key == me).map(|p| { p.jobs_done += 1; std::mem::take(&mut p.jobs) });
            run_jobs(jobs.unwrap_or_default(), s, tx)
        })
    });
    let content = (drawn.is_none() && later.is_none()).then(|| p.content.clone());
    // While this popup has the focus, the keys come here also when a later popup is over it.
    let mut over: Vec<_> = shared.slots.iter().flatten().filter(|p| p.order > order && (p.id.is_some() || p.modal && p.refused)).filter_map(|p| Some((p.order, p.keys.clone()?))).collect();
    over.sort_by_key(|o| o.0);
    for (key, a) in &mut shared.anchors {
        match cx.window_layout(key) {
            Some(r) => a.at = Some((me.clone(), r)),
            None => { a.at.take_if(|(popup, _)| *popup == me); }
        }
    }
    // Each popup is a tree of its own, so a modal one that opened later makes this tree inert, as it does the window's.
    let covered = shared.slots.iter().flatten().any(|p| p.modal && p.id.is_some() && p.order > order && p.mounted > 0);
    if let Some((key, ready)) = &mut shared.focus_back && !covered && cx.window_layout(key).is_some() { *ready = true }
    drop(shared);
    // What only stays on the screen takes no input, and it can't take the focus back from the control that gets it.
    let content = drawn.map(El::inert).unwrap_or_else(|| {
        let content = content.unwrap_or_else(|| later.map_or_else(el, |build| build(s, cx)));
        if let Some(p) = popups.borrow_mut().slots.get_mut(N).and_then(Option::as_mut) { p.drawn = Some(content.clone()) }
        if held { holds_focus::<S>(content) } else { content }
    });
    // A press on what takes no focus leaves it where it is, as in the app's root (`ruwel::popup`).
    // Int UI animates no change of state. Rune builds this view after a change in the window without the `Tx::instant` of the
    // handler, so the popup says it itself: `instant_changes` for places and sizes, and no spring for colours. Content that animates
    // on its own account uses `El::animated_changes` and `El::motion`.
    let root = el().w_full().h_full().instant_changes().motion(rune::Spring::NONE).preserve_focus_on_press(true);
    let cover = popups.borrow().cover.clone();
    let root = if covered { root.inert() } else { root };
    let content = if tab { tab::around::<S>(&key, content).into() } else { vec![content] };
    let root = match dialog { Some(dialog) => root.on_key(tab::to_dialog::<S>(dialog)), None => root };
    root.children(content).children(jobs)
        .on_focus_within_change(move |s: &mut S, within, tx| {
            if let Some(shared) = s.ix().popups.of(tx) && let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.key == key) { p.focused = within }
        })
        .children(over.into_iter().map(|o| o.1))
        // A press here is outside the other popups.
        .on_any_press(move |s: &mut S, button, e: rune::PointerEvent, tx| {
            let hear: Vec<Observer> = s.ix().popups.of(tx).map_or_else(Vec::new, |p| p.borrow().observers.values().cloned().collect());
            for f in hear { f([at[0] + e.window_x, at[1] + e.window_y], button) }
            popup::went_down(s, tx);
        })
        .children(cover.map(|over| over(me.as_str(), [at[0], at[1], size[0], size[1]])).unwrap_or_default())
}

type View<S> = fn(&S, &mut Cx<S>) -> El;

fn views<S: HasIx>() -> [View<S>; SLOTS] {
    [
        slot_view::<S, 0>, slot_view::<S, 1>, slot_view::<S, 2>, slot_view::<S, 3>, slot_view::<S, 4>, slot_view::<S, 5>, slot_view::<S, 6>, slot_view::<S, 7>,
        slot_view::<S, 8>, slot_view::<S, 9>, slot_view::<S, 10>, slot_view::<S, 11>, slot_view::<S, 12>, slot_view::<S, 13>, slot_view::<S, 14>, slot_view::<S, 15>,
        slot_view::<S, 16>, slot_view::<S, 17>, slot_view::<S, 18>, slot_view::<S, 19>, slot_view::<S, 20>, slot_view::<S, 21>, slot_view::<S, 22>, slot_view::<S, 23>,
        slot_view::<S, 24>, slot_view::<S, 25>, slot_view::<S, 26>, slot_view::<S, 27>, slot_view::<S, 28>, slot_view::<S, 29>, slot_view::<S, 30>, slot_view::<S, 31>,
    ]
}
