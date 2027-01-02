//! The popups that Rune's own host shows (`ruwel::shared_popup`): each is a tree of its own, with its own points. Here they are
//! part of the window, in the window's points, as the popups of Rune's patches are.
use crate::Ui;
use ruwel::layout_lint::{Tree, Violation};
use ruwel::{AccessibilityValue, a11y_audit, popup::HEADLESS_SCREEN_MARGIN, shared_popup};
use rune::clipboard::MemoryClipboard;
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use rune::{ElementInfo, PointerButton, PopupAnchorRect, PopupHost, PopupId, Runtime};
use serde_json::{Value, json};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What the driver keeps of the popups.
pub(crate) struct Popups {
    /// The popups' clock. It goes with the window's.
    clock: Rc<Cell<Instant>>,
    start: Instant,
    /// Where the pointer is, and where it was pressed: a drag goes to the popup where it began. The window is `None`.
    over: Option<PopupId>,
    held: Option<Option<PopupId>>,
}

/// An open popup, and its place in the window's points.
struct Open { key: String, id: PopupId, rect: [f32; 4] }

impl Open {
    fn has(&self, (x, y): (f32, f32)) -> bool {
        let [left, top, width, height] = self.rect;
        x >= left && y >= top && x < left + width && y < top + height
    }
    /// What the paths of its elements begin with.
    fn prefix(&self) -> String { shared_popup::path_prefix(&self.key) }
}

/// The [`Open::prefix`] of an element's path.
fn prefix(path: &str) -> Option<&str> { path.starts_with("popup ").then(|| path.split_inclusive('/').next()).flatten() }

/// The open popups, the lowest first.
fn open<S: 'static>(rt: &Runtime<S>) -> Vec<Open> {
    let Some(host) = shared_popup::host_in(&rt.state) else { return Vec::new() };
    shared_popup::open(&rt.state).into_iter().filter_map(|(key, id)| {
        let r = host.root_relative_rect(id)?;
        Some(Open { key: key.as_str().to_owned(), id, rect: [r.x(), r.y(), r.width(), r.height()] })
    }).collect()
}

impl Popups {
    /// Gives the host of a headless run the driver's clock and clipboard, and the same screen as `ruwel::popup::headless_host`.
    pub(crate) fn new<S: 'static>(rt: &Runtime<S>, clipboard: &MemoryClipboard) -> Self {
        let ((w, h), m, scale) = (rt.viewport, HEADLESS_SCREEN_MARGIN, rt.env.scale);
        let (w, h) = (w + 2.0 * m, h + 2.0 * m);
        shared_popup::headless_screen(rt, ScreenGeometry { origin: [m, m], monitors: vec![Monitor::new([0.0, 0.0, w, h], scale)] });
        let start = Instant::now();
        let clock = Rc::new(Cell::new(start));
        let (own, clipboard) = (clock.clone(), clipboard.clone());
        shared_popup::on_headless_host(rt, move |host| {
            host.bind_simulated(PopupAnchorRect::new(-m, -m, w, h));
            host.set_clock(own);
            host.set_scale_factor(scale);
            // Without it, a copy in a popup goes to the clipboard of the computer.
            host.use_memory_clipboard(&clipboard);
        });
        Self { clock, start, over: None, held: None }
    }
}

/// The elements of the window and of its popups, in the window's points.
pub(crate) fn elements<S: 'static>(rt: &Runtime<S>) -> Vec<ElementInfo> {
    let mut all = rt.elements();
    for (key, rect, tree) in shared_popup::trees(&rt.state) { shared_popup::add_to_window(&mut all, key.as_str(), rect, tree) }
    all
}

fn in_window(e: ElementInfo, popup: &Open) -> ElementInfo { shared_popup::element_in_window(e, &popup.key, [popup.rect[0], popup.rect[1]]) }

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

/// Whether a popup is at this place.
pub(crate) fn at<S: 'static>(rt: &Runtime<S>, place: (f32, f32)) -> bool { open(rt).iter().any(|popup| popup.has(place)) }

impl<S: 'static> Ui<S> {
    /// The accessibility tree of the window, with each popup where the patches have it.
    pub(crate) fn accessibility(&self) -> Value {
        let mut window = self.rt.accessibility_value();
        let popups = open(&self.rt).into_iter().map(|popup| {
            let mut tree = self.popup_tree(&popup);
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
        self.popup_tree(&popup)
    }

    /// What a screen reader gets of this popup, in the window's points.
    fn popup_tree(&self, popup: &Open) -> Value {
        let mut tree = shared_popup::accessibility(&self.rt.state, &popup.key).unwrap_or_default();
        shift(&mut tree, popup.rect);
        tree
    }

    /// What `check` finds in the popups. It gets the tree and the size of each.
    pub(crate) fn popup_problems(&self, check: impl Fn(Tree<'_>, (f32, f32)) -> Vec<Violation>) -> Vec<Violation> {
        let Some(host) = shared_popup::host_in(&self.rt.state) else { return Vec::new() };
        open(&self.rt).iter().flat_map(|popup| check(Tree::Popup(host, popup.id), (popup.rect[2], popup.rect[3]))).collect()
    }

    /// The accessibility problems of the window and of its popups.
    pub(crate) fn accessibility_problems(&mut self) -> Vec<Violation> {
        if open(&self.rt).is_empty() { return a11y_audit::audit(&mut self.rt) }
        let mut problems = a11y_audit::audit_tree(Tree::Window(self.rt.core()));
        problems.extend(self.popup_problems(|tree, _| a11y_audit::audit_tree(tree)));
        let has_dialog = a11y_audit::has_dialog(Tree::Window(self.rt.core()));
        // As `a11y_audit::audit` does for the window.
        self.rt.core_mut().set_preserve_host_focus(true);
        fn passes(e: &ElementInfo) -> bool { e.key.as_deref().is_some_and(shared_popup::passes_tab) }
        // Between the window and a popup, the focus takes some frames.
        let press = |ui: &mut Self, key| {
            ui.rt.key(key);
            ui.frame(1.0 / 60.0);
            while shared_popup::tab_passes(&ui.rt.state) { ui.frame(1.0 / 60.0) }
        };
        problems.extend(a11y_audit::tab_order(self, has_dialog, |ui| elements(&ui.rt).into_iter().filter(|e| !passes(e)).collect(), press, prefix));
        self.rt.core_mut().set_preserve_host_focus(false);
        problems
    }

    /// Draws the window and its popups, this much later.
    pub(crate) fn frame(&mut self, seconds: f64) {
        self.popups.clock.set(self.popups.start + Duration::from_secs_f64(self.rt.clock() + seconds));
        self.rt.frame(seconds);
    }

    /// Whether each popup has the size of its content. A popup gets a new size some frames after its content.
    pub(crate) fn popups_fit(&self) -> bool {
        let Some(host) = shared_popup::host_in(&self.rt.state) else { return true };
        open(&self.rt).iter().all(|popup| {
            let content = host.popup_elements(popup.id).into_iter().find(|e| e.key.as_deref() == Some(popup.key.as_str()));
            content.is_none_or(|e| (e.rect[2] - popup.rect[2]).abs() <= 1.0 && (e.rect[3] - popup.rect[3]).abs() <= 1.0)
        })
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
            _ => self.rt.button_up(x, y, button),
        }
    }

    /// Files of another app are over this place.
    pub(crate) fn files_over(&mut self, at: (f32, f32), files: Vec<PathBuf>) {
        let (popup, x, y) = self.surface(at);
        match (popup, self.host()) { (Some(id), Some(host)) => { host.simulate_drag_files(id, files, Some((x, y))); } _ => self.rt.drag_files(files, Some((x, y))) }
    }

    /// Files of another app are dropped at this place.
    pub(crate) fn files_dropped(&mut self, at: (f32, f32), files: Vec<PathBuf>) {
        let (popup, x, y) = self.surface(at);
        match (popup, self.host()) { (Some(id), Some(host)) => { host.simulate_drop_files(id, files, Some((x, y))); } _ => self.rt.drop_files(files, Some((x, y))) }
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
