//! Tab between the window and a popup of Rune's own host that isn't focusable, such as a Got It tooltip.
//!
//! Rune moves the focus with Tab inside one tree, and the popup is a tree of its own. So there is an element that nobody sees where the
//! popup's controls come in the order of Tab: in the window after its own controls, and in the popup before and after its controls.
//! When Tab gets to one, the focus goes on at once to the next control, in the same direction. A screen reader doesn't find them.
//!
//! Rune says nothing when there is no control to go to. So a turn later the focus can still be on the element in the window, and
//! then it goes on in the window.
use super::{Shared, of};
use crate::ruwel::UiKey;
use rune::{El, Key, KeyEvent, Tx, el};

/// How many turns Rune gets to move the focus.
const TURNS: u8 = 2;

/// Where a Tab is that came to one of these elements.
pub(super) struct Pass {
    /// The popup, and whether the focus goes back (Shift+Tab).
    popup: UiKey,
    back: bool,
    /// Whether the focus left the popup, and goes on in the window.
    out: bool,
    /// Whether the element in the window has the focus now.
    here: bool,
    /// How many turns Rune still gets to move the focus. `None` until it was asked to.
    turns: Option<u8>,
    /// Whether it began again at the first control of the window. It does that once: then nothing takes the focus.
    round: bool,
    /// Whether it waits for the focus to go before it begins again: a step in the same turn would win over the blur.
    blurred: bool,
}

/// Rune leaves an element without a size out of the order, so this one has the smallest that counts. A press never focuses it.
fn stop(key: String) -> El { el().key(key).absolute(0.0, 0.0).size(0.01, 0.01).focusable(true).keyboard_focus_only().a11y_hidden() }

/// Whether the element keyed `key` only passes Tab on between the window and a popup, or is the window's root, which got a key for that.
/// A test that lists the elements leaves it out.
pub fn passes_tab(key: &str) -> bool { key == ROOT || ["__tab", "__tab_first", "__tab_last"].iter().any(|end| key.ends_with(end)) }

/// Whether a Tab is on its way between the window and a popup of the app whose state is an `S`. A test waits for its end.
pub fn tab_passes<S: 'static>() -> bool { of::<S>().is_some_and(|shared| shared.borrow().tab.is_some()) }

fn stop_key(popup: &UiKey) -> String { format!("{popup}__tab") }

fn go(scope: &str, back: bool, tx: &mut Tx) { if back { tx.focus_previous_in(scope, true) } else { tx.focus_next_in(scope, true) } }

/// The element in the window for the popup keyed `popup`.
pub(in crate::ruwel) fn in_window<S: 'static>(popup: &UiKey) -> El {
    let popup = popup.clone();
    stop(stop_key(&popup)).on_focus_change(move |_: &mut S, has, tx| {
        tx.live_only();
        let Some(shared) = of::<S>() else { return };
        let mut shared = shared.borrow_mut();
        if !has {
            if let Some(p) = shared.tab.as_mut().filter(|p| p.popup == popup) {
                p.here = false;
                if std::mem::take(&mut p.blurred) { p.turns = None }
            }
            return;
        }
        let (back, out, round) = match &shared.tab { Some(p) => (p.back, p.out && !p.round && p.popup == popup, p.round), None => (tx.mods().shift, false, false) };
        shared.tab = Some(Pass { popup: popup.clone(), back, out, here: true, turns: None, round, blurred: false });
        tx.request_poll();
    })
}

/// `content` of the popup keyed `popup`, with the elements before and after it.
pub(super) fn around<S: 'static>(popup: &UiKey, content: El) -> [El; 3] {
    let end = |name: &str, back: bool| {
        let popup = popup.clone();
        stop(format!("{popup}__tab_{name}")).on_focus_change(move |_: &mut S, has, tx| {
            let (true, Some(shared)) = (has, of::<S>()) else { return };
            shared.borrow_mut().tab = Some(Pass { popup: popup.clone(), back, out: true, here: false, turns: Some(TURNS), round: false, blurred: false });
            tx.focus(stop_key(&popup), true);
        })
    };
    [end("first", true), content, end("last", false)]
}

/// Takes Tab in a popup of the dialog keyed `dialog`. The dialog keeps the focus of Tab in itself, so it goes to the dialog's first control, or
/// with Shift to its last.
pub(super) fn to_dialog<S: 'static>(dialog: UiKey) -> impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static {
    move |_, k, tx| {
        let (true, Some(shared)) = (k.key == Key::Tab && !(k.mods.cmd || k.mods.ctrl || k.mods.alt), of::<S>()) else { return false };
        shared.borrow_mut().to_dialog = Some((dialog.clone(), k.mods.shift));
        tx.request_poll();
        true
    }
}

/// Moves the focus on if it is still on the element in the window. Returns whether another turn has to come.
pub(super) fn turn(shared: &mut Shared, tx: &mut Tx) -> bool {
    if let Some((dialog, back)) = shared.to_dialog.take() { go(dialog.as_str(), back, tx); return true }
    let gone = shared.tab.as_ref().is_some_and(|p| !shared.slots.iter().flatten().any(|s| s.key == p.popup));
    let Some(p) = &mut shared.tab else { return false };
    // The popup closed meanwhile, and its element went with the focus. So the next Tab starts at the window's first control, as with the
    // patches.
    if gone { shared.tab = None; return true }
    match &mut p.turns {
        Some(0) if !p.here => { shared.tab = None; return false }
        Some(turns) if *turns > 0 => { *turns -= 1; return true }
        // No control after the popup in the window. Without a focus, the next one is the first of the window.
        Some(_) if p.out && p.round => { tx.blur(); shared.tab = None; return true }
        Some(_) if p.out => { tx.blur(); (p.turns, p.round, p.blurred) = (Some(TURNS), true, true); return true }
        // No control in the popup.
        Some(_) => p.out = true,
        None => {}
    }
    p.turns = Some(TURNS);
    let (out, back, popup) = (p.out, p.back, p.popup.clone());
    if out { shared.go_on(back, tx) } else { go(popup.as_str(), back, tx) }
    true
}

/// The key that the window's root gets if the app gave it none: `Tx::focus_next_in` finds an element only by its key.
const ROOT: &str = "ruwel_window";

impl Shared {
    /// Moves the focus to the next control of the window, or to the first one if none has it.
    fn go_on(&self, back: bool, tx: &mut Tx) { go(self.root.as_deref().unwrap_or(ROOT), back, tx) }
}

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
