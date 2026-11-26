//! Keyboard activation for Ruwel's clickable controls, as Compose's `clickable` and
//! `toggleable` handle it in Jewel's buttons and checkboxes.
//!
//! Space or Enter going down presses the control, and its repeats do nothing. Its release
//! activates the control if the control still holds that press and still has focus. Rune sends a
//! release to the element that took the press, so a press whose focus moved on ends here without
//! activating, as in Jewel; `interactive` clears the press itself when focus leaves.
//! Taking the key on the way down also keeps Rune from pressing the control then, and keeps
//! AppKit from sending Return to the window's default button.
use super::{HasIx, UiKey};
use rune::El;

/// Adds Space and Enter activation to `el`, the control keyed `key`: the press shows while the
/// key is down, and `on_click` runs on its release.
pub(crate) fn on_activation_keys<S: HasIx>(el: El, key: impl Into<UiKey>, on_click: impl Fn(&mut S) + 'static) -> El {
    on_activation_keys_tx(el, key, move |s: &mut S, _: &mut rune::Tx| on_click(s))
}

/// [`on_activation_keys`] with an `on_click` that takes the transaction and may capture what it
/// needs, as the Got It tooltip's buttons run their action, dismiss it, and give the focus back.
pub(crate) fn on_activation_keys_tx<S: HasIx>(el: El, key: impl Into<UiKey>, on_click: impl Fn(&mut S, &mut rune::Tx) + 'static) -> El {
    let key = key.into();
    let up_key = key.clone();
    // Inside a popup, the popup's preview key handler sees each key first, as Compose's popup layer
    // calls its `onPreviewKeyEvent` before its content (`ruwel::popup`).
    let popup = super::interaction::current_popup_scope();
    el.on_key(move |s: &mut S, k, tx| {
            if let Some(p) = &popup && super::popup::preview_in_popup(p, s, k, tx) { return true }
            // A key this control doesn't take, as Tab, may move the focus on while the control
            // holds a key press. Rune 4918969f commits the press's end, which `focus_change`
            // makes, with this key's change, so the change snaps as `focus_change` asks.
            if s.ix().pressed.as_ref() == Some(&key) { tx.instant() }
            let took = activation_key_down(s, &key, k, tx);
            if took { super::popup::clear_previewed() }
            took
        })
        .on_key_up(move |s: &mut S, k, tx| {
            if !activates(k) || s.ix().pressed.as_ref() != Some(&up_key) { return false }
            tx.instant();
            s.ix_mut().pressed = None;
            if tx.focused() == Some(up_key.as_str()) { on_click(s, tx) }
            true
        })
}

/// The key-down half of [`on_activation_keys`], for a control whose `on_key` does more (a popup's
/// opener, which hands the keys to its popup while it is open): Space or Enter presses the control.
pub(crate) fn activation_key_down<S: HasIx>(s: &mut S, key: &UiKey, k: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if !activates(k) { return false }
    if !tx.key_repeat() { tx.instant(); s.ix_mut().pressed = Some(key.clone()) }
    true
}

/// Whether a key activates a control: Space or Enter, as Compose's clickable takes them.
fn activates(k: &rune::KeyEvent) -> bool {
    matches!(&k.key, rune::Key::Enter) || matches!(&k.key, rune::Key::Text(t) if t == " ")
}
