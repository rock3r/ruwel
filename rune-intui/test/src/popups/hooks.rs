//! What needs the hooks of Rune's own tests (the feature `test-hooks` of `rune-shell`).
use super::{Popups, Seen};
use ruwel::popup::HEADLESS_SCREEN_MARGIN;
use ruwel::{AccessibilityValue, shared_popup};
use rune::clipboard::MemoryClipboard;
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use rune::{PopupAnchorRect, PopupHost, PopupId, Runtime};
use rune_host::runtime::RuntimeCore;
use rune_shell::popup::host::{a11y::MockPopupA11y, simulated::SimulatedBackend};
use std::rc::Rc;

/// Reads a popup's tree in the place of a screen reader: Rune has no other way to get it. It is a hook of Rune's own tests, so
/// a public call takes its place when Rune has one.
struct Reader { id: PopupId, seen: Rc<Seen> }

impl MockPopupA11y for Reader {
    fn focus(&mut self, _: bool) {}
    fn bounds(&mut self, _: [f64; 4], _: [f64; 4]) {}
    fn receive_core(&mut self, _: &mut RuntimeCore, _: &str) -> bool { false }
    fn sync_core(&mut self, tree: &mut RuntimeCore) {
        // The caret shows all the time, as in the window.
        tree.set_system_caret_blink(None);
        self.seen.trees.borrow_mut().insert(self.id, tree.accessibility_value());
        if let Some((check, problems)) = &mut *self.seen.problems.borrow_mut() { problems.insert(self.id, check(tree)); }
    }
}

/// For an app that `ruwel::shared_popup::connect` got: the same screen as `ruwel::popup::headless_host`.
pub(super) fn set_up<S: 'static>(new: &Popups, rt: &Runtime<S>, clipboard: &MemoryClipboard) {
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
}

/// A popup's tree, to drop files on it: `PopupHost` simulates the pointer and the keys, but no drop. It is a hook of Rune's own
/// tests, so a public call takes its place when Rune has one (#915).
pub(super) fn tree(host: &mut PopupHost, popup: PopupId) -> Option<&mut RuntimeCore> { host.content_core_mut(popup) }
