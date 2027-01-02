//! The part of the window that the user works in, while the focus is in a toolbar or a palette that acts on it.
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use ruwel::ruwel::{HasIx, popup, text_field};
use ruwel_app_core::{actions::Actions, scope::{CanRun, run_only}};
use rune::{ElementInfo, Tx};

/// The place that the focus came from, and what could run there.
#[derive(Default)]
pub(crate) struct Pane {
    pub focus: Option<String>,
    /// The binding that would run for each action, if any.
    bindings: HashMap<String, Option<String>>,
    /// How many elements around the focus were disabled, for [`run_noted`].
    disabled: usize,
    /// The action to run once the pane has the focus back, and the commit that asked for the focus. The focus moves in the
    /// next one, or not at all: the action must not run when the user moves it later.
    next: Option<Next>,
}

struct Next {
    action: String,
    at: u64,
    only: Option<Only>,
}

/// The one place where the action may run. Two panes made by the same code have equal bindings, so it has the focus too.
struct Only {
    binding: String,
    focus: Option<String>,
    disabled: usize,
}

/// How many of the elements from the one at `path` to the root are disabled. Rune skips the bindings of those, but what
/// `CanRun` reads of them stays. What is inside a disabled element is disabled too, so the number says which one is the outermost.
fn disabled_around(elements: &[ElementInfo], path: Option<&str>) -> usize {
    let Some(path) = path else { return 0 };
    elements.iter().filter(|e| e.disabled && path.strip_prefix(e.path.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))).count()
}

/// Takes note of what is disabled around the focus, for a pane whose action [`run_noted`] runs.
pub(crate) fn note_disabled<S: 'static>(pane: &Rc<RefCell<Pane>>, tx: &mut Tx) {
    let (pane, path) = (pane.clone(), tx.focused_path().map(str::to_owned));
    tx.read_elements(move |_: &mut S, elements, _| pane.borrow_mut().disabled = disabled_around(elements, path.as_deref()));
}

impl Pane {
    /// Takes note of the pane while it has the focus.
    pub fn note(&mut self, focus: Option<String>, actions: &Actions, now: &impl CanRun) {
        self.focus = focus;
        self.bindings = actions.iter().map(|a| (a.id().to_owned(), now.running_binding(a.id()))).collect();
    }

    pub fn can_run(&self, id: &str) -> bool { self.binding(id).is_some() }

    fn binding(&self, id: &str) -> Option<&String> { self.bindings.get(id)?.as_ref() }
}

/// Gives the focus back to `from` in `pane`, and leaves `action` for [`run_next`]. The pane may be gone, or disabled, since
/// the focus left it. Then the action runs from where the focus is.
pub(crate) fn run_in<S: 'static>(pane: Rc<RefCell<Pane>>, from: String, action: String, tx: &mut Tx) {
    tx.read_elements(move |_: &mut S, elements, tx| {
        // In a text field, an element inside takes it.
        let is_pane = |e: &ElementInfo| e.key.as_deref() == Some(from.as_str()) || e.path.split('/').any(|part| part == from);
        if elements.iter().any(|e| e.focusable && !e.disabled && is_pane(e)) {
            pane.borrow_mut().next = Some(Next { action, at: rune::commit_generation(), only: None });
            tx.focus(from, false);
        } else { tx.dispatch_action(action) }
    });
}

/// As [`run_in`] once the popup that has the focus is closed, and only if `action` still does what it did as the pane was
/// noted, with the focus back in the pane.
pub(crate) fn run_noted(pane: &RefCell<Pane>, action: String, tx: &mut Tx) {
    let mut pane = pane.borrow_mut();
    let only = pane.binding(&action).cloned().map(|binding| Only { binding, focus: pane.focus.clone(), disabled: pane.disabled });
    pane.next = Some(Next { action, at: rune::commit_generation(), only });
    if let Some(focus) = pane.focus.clone() { tx.focus(focus, false) }
}

/// [`run_next`] as the focus moves, if it goes back to the pane and did so at once. While a menu closes, its own commits count too.
pub(crate) fn run_if_back<S: HasIx>(s: &S, pane: &RefCell<Pane>, back: bool, tx: &mut Tx) {
    let at_once = pane.borrow().next.as_ref().is_some_and(|next| rune::commit_generation() <= next.at + 1) || popup::menu_has_focus(s);
    if back && at_once { run_next::<S>(pane, tx) } else { pane.borrow_mut().next = None }
}

/// Runs the action that waits for the focus to go back to the pane.
pub(crate) fn run_next<S: 'static>(pane: &RefCell<Pane>, tx: &mut Tx) {
    let Some(Next { action, only, .. }) = pane.borrow_mut().next.take() else { return };
    let Some(Only { binding, focus, disabled }) = only else { return tx.dispatch_action(action) };
    if focus.is_some_and(|focus| !tx.focus_within(&focus)) { return }
    // The `Tx` of `read_elements` doesn't know the focus.
    let path = tx.focused_path().map(str::to_owned);
    tx.read_elements(move |s: &mut S, elements, tx| if disabled_around(elements, path.as_deref()) == disabled { run_only(s, &action, binding, tx) });
}

/// Closes the popup that acts on the pane. A text field other than `own` that has the focus by now, which `Ix` doesn't
/// know, took it with the press that closes the popup, and keeps it.
pub(crate) fn close_popup<S: HasIx>(s: &mut S, own: Option<&str>, tx: &mut Tx) {
    let pressed = text_field::focused(tx).is_some_and(|field| Some(field.as_str()) != own && s.ix().focused_behind.as_deref() != Some(field.as_str()));
    if pressed { s.ix_mut().focused_behind = None }
    // Also when another control took it, which `Ix` knows.
    let moved = s.ix().focused_behind.is_none();
    popup::closed(s, tx);
    if moved { text_field::leave_toolbar(s, tx) }
}
