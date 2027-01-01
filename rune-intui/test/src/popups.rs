//! The popups that Rune's own host shows (`ruwel::shared_popup`): each is a tree of its own, with its own points. Here they are
//! part of the window, in the window's points, as the popups of Rune's patches are.
use crate::Ui;
use ruwel::popup::HEADLESS_SCREEN_MARGIN;
use ruwel::{AccessibilityValue, layout_lint::{Violation, lint_core}, shared_popup};
use rune::clipboard::MemoryClipboard;
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use rune::{ElementInfo, PointerButton, PopupAnchorRect, PopupHost, PopupId, Runtime};
use rune_host::runtime::RuntimeCore;
use rune_shell::popup::host::{a11y::MockPopupA11y, simulated::SimulatedBackend};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What the driver keeps of the popups.
pub(crate) struct Popups {
    seen: Rc<Seen>,
    /// The popups' clock. It goes with the window's.
    clock: Rc<Cell<Instant>>,
    start: Instant,
    /// Where the pointer is, and where it was pressed: a drag goes to the popup where it began. The window is `None`.
    over: Option<PopupId>,
    held: Option<Option<PopupId>>,
}

/// What a popup's tree says at the end of its frame.
#[derive(Default)]
struct Seen {
    trees: RefCell<HashMap<PopupId, Value>>,
    /// The layout problems, while the driver asks for them.
    problems: RefCell<Option<Vec<Violation>>>,
}

/// Reads a popup's tree in the place of a screen reader: Rune has no other way to get it. It is a hook of Rune's own tests, so
/// a public call takes its place when Rune has one.
struct Reader { id: PopupId, seen: Rc<Seen> }

impl MockPopupA11y for Reader {
    fn focus(&mut self, _: bool) {}
    fn bounds(&mut self, _: [f64; 4], _: [f64; 4]) {}
    fn receive_core(&mut self, _: &mut RuntimeCore, _: &str) -> bool { false }
    fn sync_core(&mut self, tree: &mut RuntimeCore) {
        self.seen.trees.borrow_mut().insert(self.id, tree.accessibility_value());
        if let Some(problems) = &mut *self.seen.problems.borrow_mut() { problems.extend(lint_core(tree, tree.viewport)) }
    }
}

/// An open popup, and its place in the window's points.
struct Open { key: String, id: PopupId, rect: [f32; 4] }

impl Open {
    fn has(&self, (x, y): (f32, f32)) -> bool {
        let [left, top, width, height] = self.rect;
        x >= left && y >= top && x < left + width && y < top + height
    }
    /// What the paths of its elements begin with.
    fn prefix(&self) -> String { format!("popup {}/", self.key) }
}

/// The open popups, the lowest first.
fn open<S: 'static>(rt: &Runtime<S>) -> Vec<Open> {
    let Some(host) = shared_popup::host_in(&rt.state) else { return Vec::new() };
    shared_popup::open::<S>().into_iter().filter_map(|(key, id)| {
        let r = host.root_relative_rect(id)?;
        Some(Open { key: key.as_str().to_owned(), id, rect: [r.x(), r.y(), r.width(), r.height()] })
    }).collect()
}

impl Popups {
    /// For an app that `ruwel::shared_popup::connect` got: the same screen as `ruwel::popup::headless_host`.
    pub(crate) fn new<S: 'static>(rt: &Runtime<S>, clipboard: &MemoryClipboard) -> Self {
        let start = Instant::now();
        let new = Self { seen: Rc::default(), clock: Rc::new(Cell::new(start)), start, over: None, held: None };
        let ((w, h), m) = (rt.viewport, HEADLESS_SCREEN_MARGIN);
        let screen = [w + 2.0 * m, h + 2.0 * m];
        shared_popup::headless_screen::<S>(ScreenGeometry { origin: [m, m], monitors: vec![Monitor::new([0.0, 0.0, screen[0], screen[1]], rt.env.scale)] });
        let (seen, clock, clipboard, scale) = (new.seen.clone(), new.clock.clone(), clipboard.clone(), rt.env.scale);
        shared_popup::on_headless_host::<S>(move |host| {
            let bounds = PopupAnchorRect::new(-m, -m, screen[0], screen[1]);
            *host = PopupHost::with_mock_backend_and_clock(Box::new(SimulatedBackend::new(0, bounds)), clock);
            // It keeps the clock, and takes the input of `simulate_*`.
            host.bind_simulated(bounds);
            host.set_scale_factor(scale);
            // Without it, a copy in a popup goes to the clipboard of the computer.
            host.use_memory_clipboard(&clipboard);
            host.set_a11y_factory_for_test(move |id, _| Some(Box::new(Reader { id, seen: seen.clone() })));
        });
        new
    }
}

/// The elements of the window and of its popups, in the window's points.
pub(crate) fn elements<S: 'static>(rt: &Runtime<S>) -> Vec<ElementInfo> {
    let mut all = rt.elements();
    for popup in open(rt) {
        let first = all.len();
        let Some(host) = shared_popup::host_in(&rt.state) else { continue };
        all.extend(host.popup_elements(popup.id).into_iter().map(|e| ElementInfo { parent: e.parent.map(|at| first + at), ..in_window(e, &popup) }));
    }
    all
}

fn in_window(mut e: ElementInfo, popup: &Open) -> ElementInfo {
    for rect in [&mut e.rect, &mut e.target, &mut e.visible].into_iter().chain(&mut e.caret) {
        rect[0] += popup.rect[0];
        rect[1] += popup.rect[1];
    }
    e.path.insert_str(0, &popup.prefix());
    e
}

pub(crate) fn all_by_role<S: 'static>(rt: &Runtime<S>, role: &str, name: &str) -> Vec<ElementInfo> {
    let mut all = rt.find_all_by_role(role, name);
    for popup in open(rt) {
        let Some(host) = shared_popup::host_in(&rt.state) else { continue };
        match host.popup_find_by_role(popup.id, role, name) {
            Ok(e) => all.push(in_window(e, &popup)),
            // Rune describes each one by its path and then its key or its role.
            Err(rune_host::runtime::RoleQueryError::Ambiguous { candidates, .. }) => all.extend(host.popup_elements(popup.id).into_iter()
                .filter(|e| candidates.iter().any(|c| c.strip_prefix(e.path.as_str()).is_some_and(|c| c.starts_with(" (key=") || c.starts_with(" (role="))))
                .map(|e| in_window(e, &popup))),
            Err(_) => {}
        }
    }
    all
}

pub(crate) fn any<S: 'static>(rt: &Runtime<S>) -> bool { !open(rt).is_empty() }

/// Whether a popup is at this place.
pub(crate) fn at<S: 'static>(rt: &Runtime<S>, place: (f32, f32)) -> bool { open(rt).iter().any(|popup| popup.has(place)) }

impl<S: 'static> Ui<S> {
    /// The accessibility tree of the window, with each popup where the patches have it.
    pub(crate) fn accessibility(&self) -> Value {
        let mut window = self.rt.accessibility_value();
        let popups = open(&self.rt).into_iter().map(|popup| {
            let mut tree = self.popups.seen.trees.borrow().get(&popup.id).cloned().unwrap_or_default();
            shift(&mut tree, popup.rect);
            // Ruwel's own name for the frame around a dialog. With the patches it has none.
            let frame = format!("{}__dialog", popup.key);
            for child in tree["children"].as_array_mut().into_iter().flatten() {
                if child["key"] == frame.as_str() && let Some(child) = child.as_object_mut() { child.remove("key"); }
            }
            json!({"role": "group", "key": format!("rune.native_popup/{}", popup.key), "children": tree["children"].take()})
        }).collect::<Vec<_>>();
        if !popups.is_empty() {
            match window["children"].as_array_mut() { Some(children) => children.extend(popups), None => window["children"] = popups.into() }
        }
        window
    }

    /// The part of [`Ui::accessibility`] with the element at this path.
    pub(crate) fn accessibility_around(&self, path: &str) -> Value {
        let Some(popup) = open(&self.rt).into_iter().find(|popup| path.starts_with(&popup.prefix())) else { return self.rt.accessibility_value() };
        let mut tree = self.popups.seen.trees.borrow().get(&popup.id).cloned().unwrap_or_default();
        shift(&mut tree, popup.rect);
        tree
    }

    /// The layout problems of the popups.
    pub(crate) fn popup_problems(&mut self) -> Vec<Violation> {
        if open(&self.rt).is_empty() { return Vec::new() }
        *self.popups.seen.problems.borrow_mut() = Some(Vec::new());
        self.frame(0.0);
        self.popups.seen.problems.take().unwrap_or_default()
    }

    /// Draws the window and its popups, this much later.
    pub(crate) fn frame(&mut self, seconds: f64) {
        self.popups.clock.set(self.popups.start + Duration::from_secs_f64(self.rt.clock() + seconds));
        self.rt.frame(seconds);
    }

    /// How long the popups have nothing to do.
    pub(crate) fn popups_wait(&self) -> Option<Duration> {
        let host = shared_popup::host_in(&self.rt.state)?;
        if host.has_pending_frames() { return Some(Duration::ZERO) }
        host.next_motion_delay().map(Duration::from_secs_f64)
    }

    // ----- The pointer, as the system gives it: each window gets what is over it -----

    /// The popup at this place of the window, and the place in it.
    fn surface(&self, (x, y): (f32, f32)) -> (Option<PopupId>, f32, f32) {
        let open = open(&self.rt);
        let popup = match self.popups.held {
            Some(held) => open.iter().find(|popup| Some(popup.id) == held),
            None => open.iter().rev().find(|popup| popup.has((x, y))),
        };
        popup.map_or((None, x, y), |popup| (Some(popup.id), x - popup.rect[0], y - popup.rect[1]))
    }

    fn host(&mut self) -> Option<&mut PopupHost> { shared_popup::host_in_mut(&mut self.rt.state) }

    pub(crate) fn pointer_to(&mut self, at: (f32, f32)) {
        let (popup, x, y) = self.surface(at);
        let over = std::mem::replace(&mut self.popups.over, popup);
        if over != popup {
            match over { Some(id) => if let Some(host) = self.host() { host.simulate_pointer_leave(id); }, None => self.rt.pointer_leave() }
        }
        match (popup, self.host()) { (Some(id), Some(host)) => { host.simulate_pointer_move(id, x, y); } _ => self.rt.pointer_move(x, y) }
    }

    pub(crate) fn pointer_button(&mut self, at: (f32, f32), button: PointerButton, down: bool) {
        let (popup, x, y) = self.surface(at);
        self.popups.held = down.then_some(popup);
        match (popup, self.host()) {
            (Some(id), Some(host)) => { host.simulate_pointer_button(id, x, y, button, down); }
            _ if down => self.rt.button_down(x, y, button),
            _ => {
                self.rt.button_up(x, y, button);
                // `App::on_window_event` tells an app of it, and a test has none.
                if shared_popup::connected::<S>() { shared_popup::note_release(button); self.rt.invalidate() }
            }
        }
    }

    pub(crate) fn pointer_wheel(&mut self, at: (f32, f32), dx: f32, dy: f32) {
        let (popup, x, y) = self.surface(at);
        match (popup, self.host()) { (Some(id), Some(host)) => { host.simulate_wheel(id, x, y, dx, dy); } _ => self.rt.wheel_xy(x, y, dx, dy) }
    }
}

/// Moves the places in a popup's tree to the window's points.
fn shift(node: &mut Value, by: [f32; 4]) {
    if let Some([x, y, ..]) = node.get_mut("bounds").and_then(Value::as_array_mut).map(Vec::as_mut_slice) {
        for (at, by) in [(x, by[0]), (y, by[1])] { if let Some(v) = at.as_f64() { *at = (v + f64::from(by)).into() } }
    }
    for child in node.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() { shift(child, by) }
}
