//! Tab between the window and a popup of Rune's own host that isn't focusable, such as a Got It tooltip.
//!
//! Rune moves the focus with Tab inside one tree, and the popup is a tree of its own. So there is an element that nobody sees where the
//! popup's controls come in the order of Tab: in the window after its own controls, and in the popup before and after its controls.
//! When Tab gets to one, the focus goes on at once to the next control, in the same direction. A screen reader doesn't find them.
//!
//! Rune says nothing when there is no control to go to. So a turn later the focus can still be on the element in the window, and
//! then it goes on in the window.
use super::{Shared, of};
use crate::ruwel::{HasIx, UiKey};
use rune::{El, Key, KeyEvent, PopupHost, Tx, el};

/// How many turns Rune gets to move the focus.
const TURNS: u8 = 2;

/// A Tab on its way from one tree to another.
pub(super) struct Pass {
    /// The element that the focus goes on from.
    from: String,
    /// The dialog of that element, if it isn't in the window. The focus stays in it.
    dialog: Option<UiKey>,
    /// The popup of that element, if it is one of these.
    popup: Option<UiKey>,
    /// Whether the focus goes back (Shift+Tab).
    back: bool,
    /// Whether the focus goes on in the window, and not into the popup.
    out: bool,
    /// Whether `from` still has to get the focus.
    arrives: bool,
    /// How many turns Rune still gets to move the focus. `None` until it was asked to.
    turns: Option<u8>,
    /// Whether it began again at the first control of the window or the dialog. It does that once: then nothing takes the focus.
    round: bool,
    /// Whether it waits for the focus to go before it begins again: a step in the same turn would win over the blur.
    blurred: bool,
}

/// Rune leaves an element without a size out of the order, so this one has the smallest that counts. A press never focuses it.
fn stop(key: String) -> El { el().key(key).absolute(0.0, 0.0).size(0.01, 0.01).focusable(true).keyboard_focus_only().a11y_hidden() }

/// Whether the element keyed `key` only passes Tab on between the window and a popup, or is the window's root, which got a key for that.
/// A test that lists the elements leaves it out.
pub fn passes_tab(key: &str) -> bool { key == ROOT || ["__tab", "__tab_first", "__tab_last"].iter().any(|end| key.ends_with(end)) }

/// Whether a Tab is on its way between the window of `state` and a popup. A test waits for its end.
pub fn tab_passes<S: 'static>(state: &S) -> bool { super::of_state(state).is_some_and(|shared| shared.borrow().tab.is_some()) }

fn stop_key(popup: &UiKey) -> String { format!("{popup}__tab") }

fn go(scope: &str, back: bool, tx: &mut Tx) { if back { tx.focus_previous_in(scope, true) } else { tx.focus_next_in(scope, true) } }

/// The element in the window for the popup keyed `popup`.
pub(in crate::ruwel) fn in_window<S: HasIx>(popup: &UiKey) -> El {
    let popup = popup.clone();
    stop(stop_key(&popup)).on_focus_change(move |s: &mut S, has, tx| {
        tx.live_only();
        let (true, Some(shared)) = (has, &s.ix().popups.shared) else { return };
        let mut shared = shared.borrow_mut();
        let (back, round) = match &shared.tab {
            Some(p) if p.arrives && p.popup.as_ref() == Some(&popup) => return,
            Some(p) => (p.back, p.round),
            None => (tx.mods().shift, false),
        };
        shared.tab = Some(Pass { from: stop_key(&popup), dialog: None, popup: Some(popup.clone()), back, out: false, arrives: false, turns: None, round, blurred: false });
        tx.request_poll();
    })
}

/// Gives the focus to the element keyed `from`, which the popup hangs from, and then moves it on from there. For Tab in a popup that closes when it
/// loses the focus, so that no element of its own can pass it on.
pub(in crate::ruwel) fn tab_from<S: HasIx>(s: &S, from: &str, back: bool, tx: &mut Tx) {
    let Some(shared) = &s.ix().popups.shared else { return };
    super::focus_anchor(s, from, true, tx);
    let mut shared = shared.borrow_mut();
    let dialog = shared.popup_of(from);
    shared.tab = Some(Pass { from: from.to_owned(), dialog, popup: None, back, out: true, arrives: true, turns: Some(TURNS), round: false, blurred: false });
}

/// `content` of the popup keyed `popup`, with the elements before and after it.
pub(super) fn around<S: HasIx>(popup: &UiKey, content: El) -> [El; 3] {
    let end = |name: &str, back: bool| {
        let popup = popup.clone();
        stop(format!("{popup}__tab_{name}")).on_focus_change(move |s: &mut S, has, tx| {
            let (true, Some(shared)) = (has, &s.ix().popups.shared) else { return };
            shared.borrow_mut().tab = Some(Pass { from: stop_key(&popup), dialog: None, popup: Some(popup.clone()), back, out: true, arrives: true, turns: Some(TURNS), round: false, blurred: false });
            tx.focus(stop_key(&popup), true);
        })
    };
    [end("first", true), content, end("last", false)]
}

/// Takes Tab in a popup of the dialog keyed `dialog`. The dialog keeps the focus of Tab in itself, so it goes to the dialog's first control, or
/// with Shift to its last.
pub(super) fn to_dialog<S: HasIx>(dialog: UiKey) -> impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static {
    move |s, k, tx| {
        let (true, Some(shared)) = (k.key == Key::Tab && !(k.mods.cmd || k.mods.ctrl || k.mods.alt), &s.ix().popups.shared) else { return false };
        shared.borrow_mut().to_dialog = Some((dialog.clone(), k.mods.shift));
        tx.request_poll();
        true
    }
}

/// Whether the focus is on the element of a dialog that a Tab goes on from. `Tx::focused` knows only the window's own elements.
pub(super) fn in_dialog(shared: &Shared, host: &PopupHost) -> bool {
    let Some((from, dialog)) = shared.tab.as_ref().and_then(|p| Some((&p.from, p.dialog.as_ref()?))) else { return false };
    let id = shared.slots.iter().flatten().find(|p| p.key == *dialog).and_then(|p| p.id);
    id.is_some_and(|id| host.popup_elements(id).iter().any(|e| e.focused && e.key.as_deref() == Some(from)))
}

/// Moves the focus on if it is still on the element in the window or the dialog (`in_dialog`). Returns whether another turn has to come.
pub(super) fn turn(shared: &mut Shared, in_dialog: bool, tx: &mut Tx) -> bool {
    // A control of the dialog that waits for the focus gets it first.
    if (shared.to_dialog.is_some() || shared.tab.as_ref().is_some_and(|p| p.dialog.is_some())) && shared.focus_back.is_some() { return true }
    if let Some((dialog, back)) = shared.to_dialog.take() { go(dialog.as_str(), back, tx); return true }
    let gone = shared.tab.as_ref().and_then(|p| p.popup.as_ref().or(p.dialog.as_ref())).is_some_and(|key| !shared.slots.iter().flatten().any(|s| s.key == *key));
    let Some(p) = &mut shared.tab else { return false };
    // The popup closed meanwhile, and its element went with the focus. So the next Tab starts at the window's first control, as with the
    // patches.
    if gone { shared.tab = None; return true }
    let here = in_dialog || tx.focused().is_some_and(|key| *key == *p.from);
    if p.arrives && here || p.blurred && !here { (p.arrives, p.blurred, p.turns) = (false, false, None) }
    match &mut p.turns {
        Some(0) if !here => { shared.tab = None; return false }
        Some(turns) if *turns > 0 => { *turns -= 1; return true }
        // It is the only control, so it keeps the focus. The element that nobody sees doesn't.
        Some(_) if p.out && p.round && p.popup.is_none() => { shared.tab = None; return false }
        Some(_) if p.out && p.round => { tx.blur(); shared.tab = None; return true }
        // No control after it in the window or the dialog. Without a focus, the next one is the first.
        Some(_) if p.out => { tx.blur(); (p.turns, p.round, p.blurred) = (Some(TURNS), true, true); return true }
        // No control in the popup.
        Some(_) => p.out = true,
        None => {}
    }
    p.turns = Some(TURNS);
    let back = p.back;
    match p.popup.clone().filter(|_| !p.out).or_else(|| p.dialog.clone()) { Some(scope) => go(scope.as_str(), back, tx), None => go(shared.root.as_deref().unwrap_or(ROOT), back, tx) }
    true
}

/// The key that the window's root gets if the app gave it none: `Tx::focus_next_in` finds an element only by its key.
const ROOT: &str = "ruwel_window";

/// `root`, which the app's view shows in its window, with a key.
pub(in crate::ruwel) fn named_root<S: 'static>(root: El) -> El {
    let Some(shared) = of::<S>() else { return root };
    // A box that only holds others isn't in the accessibility tree, but one with a key is, unless it is presentational.
    let plain = !root.key.is_some() && root.role == el().role;
    let root = if root.key.is_some() { root } else { root.key(ROOT) };
    let root = if plain { root.role("presentation") } else { root };
    shared.borrow_mut().root = root.key.as_deref().map(str::to_owned);
    root
}
