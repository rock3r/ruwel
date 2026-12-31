//! Shows Ruwel's popups with Rune's own `PopupHost`, from the app's one state (`PopupHost::open_shared`), without
//! Ruwel's patches to Rune (#915).
//!
//! An app asks for it with [`connect`]. Then its tooltips, combo box lists and menus come this way. All other popups, and all
//! popups of an app that isn't connected, still take the way of the patches (`popup::native_root`): a popup with a text field
//! can't come this way, because the field in the native popup gets no keys and no input method.
//!
//! A popup is in two places:
//!
//! - **The window's copy** is part of the window's tree, clipped to nothing, so it draws nothing and the pointer never finds
//!   it. It has the size that Rune needs before it opens a popup. It has the focus, and it takes the keys and the text, because the
//!   system gives those to the window while a popup has no grab. A screen reader reads it.
//! - **The native popup** draws the same content and takes the pointer. Its handlers get the app's own state. A
//!   screen reader doesn't read it, or it would find everything twice.
//!
//! What a handler in the popup asks of the window's focus (`popup::focus`) goes to the window after the popup's turn.
use super::popup;
use super::{ChainHandlers, HasIx, UiKey};
use rune::runtime::popup_api::{Adjust, DismissReason, Edge, Monitor, Anchor, PopupInput, PopupPosition, PopupRequest, ScreenGeometry, place_in_window};
use rune::{Cx, El, PointerButton, PopupAnchorEdge, PopupAnchorRect, PopupDismissReason, PopupFallbackReason, PopupGravity, PopupHost, PopupId, PopupNotification, PopupOutcome, PopupPlacement, PopupSpec, Tx, WindowHandle, el};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// How many popups there can be at a time: as many as Rune's `PopupHost` takes.
const SLOTS: usize = 32;
/// How soon to look again at a popup that has to wait: about a frame.
const SOON: Duration = Duration::from_millis(16);

type Observer = Rc<dyn Fn(PointerButton, [f32; 2])>;

/// One popup that the view of the window wants open.
struct Popup {
    key: UiKey,
    /// Its content, as the window's view last built it.
    content: El,
    /// The native popup, while there is one.
    id: Option<PopupId>,
    /// What Rune was asked for last, and what it has to be asked for.
    asked: Option<PopupPlacement>,
    wanted: Option<PopupPlacement>,
    /// Where the native popup is in the window, as Rune says.
    at: Option<[f32; 2]>,
    /// The last scroll that a handler in the window asked for: the key, the offset, and which one it was.
    scroll: Option<(String, f32, u64)>,
    /// Whether the popup goes when the window is no longer the active one.
    with_window: bool,
    /// How many elements of the window's tree hold it. Rune mounts a layer again when another one comes before it, in either
    /// order with the unmount of the old one, so the popup goes only when a turn finds none.
    mounted: i32,
    left: bool,
    /// Whether Rune refused it. It isn't asked for again until the popup closes.
    refused: bool,
}

/// What a window's view and its popups' views both use.
#[derive(Default)]
pub(super) struct Shared {
    /// By slot. The view of the popup in slot `n` is `slot_view::<S, n>`.
    slots: Vec<Option<Popup>>,
    /// Where the window is on the screen, in points, and the displays then.
    screen: Option<([f32; 2], Vec<rune::Display>)>,
    /// What hears a press outside a popup, by the popup's key.
    observers: HashMap<UiKey, Observer>,
}

/// The native popups of a window. Part of [`Ix`](super::Ix), because Rune takes its host from the app's state.
#[derive(Default)]
pub struct Popups { host: Option<PopupHost> }

/// A copy of an app's state has no windows of its own.
impl Clone for Popups { fn clone(&self) -> Self { Popups::default() } }
impl std::fmt::Debug for Popups { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Popups") } }

/// A focus that a handler in a popup asked for: a key and whether it shows the ring, or no focus.
type Focus = Option<(String, bool)>;

/// What Ruwel does in a window's turn for the popups of one type of state.
type Turn<S> = fn(&mut S, u64, &mut Tx) -> bool;

thread_local! {
    /// The [`Turn`] of each type of state that has shown a popup. `fonts::app` knows only that a state is `'static`.
    static TURNS: RefCell<HashMap<TypeId, Rc<dyn Any>>> = RefCell::default();
    /// The window of each app by its type of state, until its host has it.
    static WINDOWS: RefCell<HashMap<TypeId, WindowHandle>> = RefCell::default();
    /// What wakes the window of each app. A wake that a window event handler asks for is lost when the handler changes nothing.
    static WAKES: RefCell<HashMap<TypeId, Rc<dyn Fn()>>> = RefCell::default();
    /// The popups of each app that [`connect`] got, by its type of state.
    static CONNECTED: RefCell<HashMap<TypeId, Rc<RefCell<Shared>>>> = RefCell::default();
    /// The buttons that went up in the window since the last turn.
    static RELEASED: RefCell<Vec<PointerButton>> = const { RefCell::new(Vec::new()) };
    /// Whether popups' views and handlers are running, and what they asked of the window's focus.
    static IN_POPUPS: Cell<bool> = const { Cell::new(false) };
    static FOCUS: RefCell<Option<Focus>> = const { RefCell::new(None) };
}

/// Lets Rune's own host show the tooltips, combo box lists and menus of `app`'s window. It uses the app's `on_window`,
/// `on_window_event` and `popup_host`, so the app can't have its own. A second window with the same type of state isn't covered.
pub fn connect<S: 'static>(app: rune::App<S>) -> rune::App<S> {
    CONNECTED.with_borrow_mut(|c| c.insert(TypeId::of::<S>(), Rc::default()));
    let handle = app.handle();
    WAKES.with_borrow_mut(|w| w.insert(TypeId::of::<S>(), Rc::new(move || handle.wake())));
    // The host has no size, so making one costs nothing.
    app.popup_host(|_: &mut S| Box::leak(Box::new(Connection))).on_window_event(|_, event, _| {
        // Rune has no handler of an element for a release elsewhere. The turn comes after what the click landed on heard it.
        if let rune::WindowEvent::PointerButton { button, pressed: false, .. } = event {
            note_release(*button);
            if let Some(wake) = WAKES.with_borrow(|w| w.get(&TypeId::of::<S>()).cloned()) { wake() }
        }
        false
    }).on_window(|window| WINDOWS.with_borrow_mut(|w| { w.insert(TypeId::of::<S>(), window.clone()); }))
}

/// Notes that `button` went up in the window. A headless run calls no `App::on_window_event`, so its tests call this.
pub fn note_release(button: PointerButton) { RELEASED.with_borrow_mut(|r| r.push(button)) }

/// Rune asks for the app's host in each turn of the window.
struct Connection;

impl rune_host::app::SharedPopupHost for Connection {
    fn sync_shared_for<S: 'static>(state: &mut S, _: fn(&mut S) -> &mut Self, commit: u64, tx: &mut Tx) -> bool {
        let turn = TURNS.with_borrow(|t| t.get(&TypeId::of::<S>()).cloned());
        turn.and_then(|t| t.downcast_ref::<Turn<S>>().copied()).is_some_and(|turn| turn(state, commit, tx))
    }
}

/// Notes that a handler wants the focus on `key`, or nowhere. In a popup's handler the window gets it after the popup's turn.
/// Returns whether that is so.
pub(super) fn wants_focus(focus: Focus) -> bool {
    if !IN_POPUPS.get() { return false }
    FOCUS.set(Some(focus));
    true
}

/// Scrolls `key` to `y` in the native popups too: `Tx::scroll_to_y` reaches only the tree whose handler runs.
pub(super) fn scroll_to_y<S: 'static>(key: &str, y: f32) {
    let Some(shared) = of::<S>() else { return };
    for p in shared.borrow_mut().slots.iter_mut().flatten() { p.scroll = Some((key.to_owned(), y, p.scroll.as_ref().map_or(0, |s| s.2 + 1))) }
}

/// Whether the views and handlers of native popups are running.
pub(super) fn in_popups() -> bool { IN_POPUPS.get() }

fn host<S: HasIx>(s: &mut S) -> &mut PopupHost { s.ix_mut().popups.host() }

fn turn<S: HasIx>(s: &mut S, commit: u64, tx: &mut Tx) -> bool {
    let mut changed = s.ix_mut().popups.settle::<S>(tx);
    struct In;
    impl Drop for In { fn drop(&mut self) { IN_POPUPS.set(false) } }
    IN_POPUPS.set(true);
    let inside = In;
    changed |= <PopupHost as rune_host::app::SharedPopupHost>::sync_shared_for(s, host::<S>, commit, tx);
    drop(inside);
    changed |= notes(s, tx);
    if let Some(shared) = of::<S>() {
        let host = host(s);
        for p in shared.borrow_mut().slots.iter_mut().flatten() {
            let at = p.id.and_then(|id| host.root_relative_rect(id)).map(|r| [r.x(), r.y()]);
            changed |= at != p.at;
            p.at = at;
        }
    }
    for button in RELEASED.take() { changed |= popup::released(s, button, tx) }
    if let Some(focus) = FOCUS.take() {
        match focus { Some((key, ring)) => tx.focus(key, ring), None => tx.blur() }
        changed = true;
    }
    changed
}

/// Hears what became of the popups. Returns whether a view has to run again.
fn notes<S: HasIx>(s: &mut S, tx: &mut Tx) -> bool {
    let mut changed = false;
    let Some(shared) = of::<S>() else { return false };
    for note in host(s).take_notifications() {
        let (id, reason) = match note {
            PopupNotification::Dismissed { id, reason } => (id, match reason {
                PopupDismissReason::OutsideClick => DismissReason::OutsideClick,
                PopupDismissReason::Escape => DismissReason::Escape,
                PopupDismissReason::ParentDeactivated => DismissReason::ParentDeactivated,
                PopupDismissReason::ParentClosed => DismissReason::ParentClosed,
                _ => continue,
            }),
            PopupNotification::FallbackRequired { id, reason } => {
                if let Some(p) = shared.borrow_mut().slots.iter_mut().flatten().find(|p| p.id == Some(id)) { p.id = None; p.refuse(&format!("{reason:?}")) }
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
    /// Rune's host. Tests read the popups' trees and pixels from it.
    pub fn host(&mut self) -> &mut PopupHost { self.host.get_or_insert_with(PopupHost::new) }

    /// Opens, moves and closes the native popups so that they are what the view wants.
    fn settle<S: HasIx>(&mut self, tx: &mut Tx) -> bool {
        let Some(shared) = of::<S>() else { return false };
        if let Some(window) = WINDOWS.with_borrow_mut(|w| w.remove(&TypeId::of::<S>())) {
            self.host().bind_window(window);
            if let Some(wake) = WAKES.with_borrow(|w| w.get(&TypeId::of::<S>()).cloned()) { self.host().set_waker(move || wake()) }
        }
        let mut gone = Vec::new();
        {
            let shared = &mut *shared.borrow_mut();
            for slot in &mut shared.slots {
                if let Some(p) = slot.take_if(|p| p.left && p.mounted <= 0) { shared.observers.remove(&p.key); gone.extend(p.id) }
            }
        }
        for id in gone { self.host().dismiss(id, PopupDismissReason::Programmatic) }
        let mut opened = false;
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
                        PopupOutcome::Native(handle) => { opened = true; Ok(handle.id()) }
                        // Before the first frame of the window there is no renderer yet.
                        PopupOutcome::FallbackInWindow(PopupFallbackReason::NoSurfaceRenderer) => { tx.wake_after(SOON); continue }
                        PopupOutcome::FallbackInWindow(why) => Err(format!("{why:?}")),
                    }
                }
            };
            if let Some(p) = &mut shared.borrow_mut().slots[n] {
                match result { Ok(id) => { p.id = Some(id); p.asked = Some(place) } Err(why) => p.refuse(&why) }
            }
        }
        opened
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

/// The popups of the app whose state is an `S`, if it is connected.
pub(super) fn of<S: 'static>() -> Option<Rc<RefCell<Shared>>> { CONNECTED.with_borrow(|c| c.get(&TypeId::of::<S>()).cloned()) }

/// The native popup keyed `key` of the app whose state is an `S`, if it is open. Tests use it with [`Popups::host`].
pub fn id<S: 'static>(key: &str) -> Option<PopupId> { of::<S>()?.borrow().slots.iter().flatten().find(|p| p.key.as_str() == key).and_then(|p| p.id) }

/// Room on each side of a window whose place the system hides.
const FAR: f32 = 1.0e5;

impl Shared {
    /// The screen, for a popup's place. Where the system hides it, a screen without near edges.
    pub(super) fn screen(&self, scale: f32) -> ScreenGeometry {
        self.geometry(scale).unwrap_or_else(|| ScreenGeometry { origin: [0.0, 0.0], monitors: vec![Monitor::new([-FAR, -FAR, 2.0 * FAR, 2.0 * FAR], scale)] })
    }

    /// The size of the largest display, in points: no popup is larger.
    fn largest(&self, scale: f32) -> (f32, f32) {
        self.screen.iter().flat_map(|(_, d)| d).map(|d| d.work_area().1).fold(None, |m: Option<(u32, u32)>, (w, h)| Some(m.map_or((w, h), |m| (m.0.max(w), m.1.max(h)))))
            .map_or((FAR, FAR), |(w, h)| (w as f32 / scale, h as f32 / scale))
    }

    /// Keeps what hears a press outside the popup keyed `key`: also a press on another popup.
    pub(super) fn observe(&mut self, key: &UiKey, f: Observer) { self.observers.insert(key.clone(), f); }
}

/// What opens a popup of `shared`.
pub(super) struct Opener(pub Rc<RefCell<Shared>>);

impl Opener {

    /// The popup keyed `key` as part of the window's tree: the window's copy of `panel`, and what opens and moves the native popup.
    /// `max` is the room of the screen.
    pub(super) fn root<S: HasIx>(&self, cx: &Cx<S>, key: &UiKey, request: &PopupRequest, max: (f32, f32), panel: El) -> El {
        let shared = &self.0;
        TURNS.with_borrow_mut(|t| { t.entry(TypeId::of::<S>()).or_insert_with(|| Rc::new(turn::<S> as Turn<S>)); });
        let scale = cx.env().scale;
        let size = cx.layout(key).map(|r| [r[2].floor().max(1.0), r[3].floor().max(1.0)]);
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
        let wanted = size.map(|size| match known {
            Some(_) => PopupPlacement::at_point(at[0], at[1], (size[0], size[1])).flip_x(false).flip_y(false).slide_x(false).slide_y(false),
            None => placement(anchor, &request.position, size),
        });
        let content = el().absolute(0.0, 0.0).size(max.0, max.1).child(panel.max_w(max.0).max_h(max.1).absolute(0.0, 0.0));
        {
            let mut shared = shared.borrow_mut();
            let with_window = request.input != PopupInput::None;
            match shared.slots.iter_mut().flatten().find(|p| p.key == *key) {
                Some(p) => { p.content = content.clone(); p.with_window = with_window; p.wanted = wanted.or(p.wanted) }
                None => {
                    let popup = Some(Popup { key: key.clone(), content: content.clone(), id: None, at: None, scroll: None, mounted: 0, left: false, asked: None, wanted, with_window, refused: false });
                    match shared.slots.iter().position(Option::is_none) {
                        Some(free) => shared.slots[free] = popup,
                        None if shared.slots.len() < SLOTS => shared.slots.push(popup),
                        None => popup::warn(&format!("ruwel: popup {key}: {SLOTS} popups are open, so it isn't shown")),
                    }
                }
            }
        }
        let (came, left) = (key.clone(), key.clone());
        let copy = el().absolute(at[0] - from[0], at[1] - from[1]).size(0.0, 0.0).clip_rounded(0.0).child(content);
        el().key(format!("{key}__native")).role("presentation").absolute(0.0, 0.0).size(0.0, 0.0)
            .on_mount(move |_: &mut S, _| held::<S>(&came, 1))
            .on_unmount(move |_: &mut S, _| held::<S>(&left, -1))
            .on_screen_layout(|_: &mut S, r| if let Some(shared) = of::<S>() { shared.borrow_mut().screen = Some(([r[0], r[1]], rune::displays())) })
            .chain_on_window_focus(|s: &mut S, active, _| s.ix_mut().popups.host().handle_parent_focus_changed(active))
            .child(copy)
    }
}

/// An element that holds the popup keyed `key` came (1) or went (-1).
fn held<S: 'static>(key: &UiKey, by: i32) {
    let Some(shared) = of::<S>() else { return };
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

/// The view of the native popup in slot `N`.
fn slot_view<S: HasIx, const N: usize>(_: &S, cx: &mut Cx<S>) -> El {
    cx.no_focus_rescue();
    let Some(shared) = of::<S>() else { return el() };
    let shared = shared.borrow();
    let Some(p) = shared.slots.get(N).and_then(Option::as_ref) else { return el() };
    let at = p.at.unwrap_or_default();
    el().w_full().h_full().a11y_hidden().child(p.content.clone())
        .children(p.scroll.clone().map(|(key, y, n)| el().key(format!("{}__scroll {n}", p.key)).absolute(0.0, 0.0).size(0.0, 0.0).on_mount(move |_: &mut S, tx| tx.scroll_to_y(key.as_str(), y))))
        // A press here is outside the other popups.
        .on_any_press(move |_: &mut S, button, e: rune::PointerEvent, _| {
            let hear: Vec<Observer> = of::<S>().map_or_else(Vec::new, |p| p.borrow().observers.values().cloned().collect());
            for f in hear { f(button, [at[0] + e.window_x, at[1] + e.window_y]) }
        })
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
