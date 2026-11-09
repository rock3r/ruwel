//! Keyboard activation for Ruwel's clickable controls, as Compose's `clickable` and
//! `toggleable` handle it in Jewel's buttons and checkboxes.
//!
//! Space or Enter going down presses the control, and its repeats do nothing. Its release
//! activates the control if the control still holds that press and still has focus. Rune sends a
//! release to the element that took the press, so a press whose focus moved on ends here without
//! activating, as in Jewel; `interactive` clears the press itself when focus leaves.
//! Taking the key on the way down also keeps Rune from pressing the control then, and keeps
//! AppKit from sending Return to the window's default button.
use super::HasIx;
use rune::El;

/// Adds Space and Enter activation to `el`, the control keyed `key`: the press shows while the
/// key is down, and `on_click` runs on its release.
pub(crate) fn on_activation_keys<S: HasIx>(el: El, key: &'static str, on_click: fn(&mut S)) -> El {
    el.on_key(move |s: &mut S, k, tx| {
            if !activates(k) { return false }
            if !tx.key_repeat() { tx.instant(); s.ix_mut().pressed = Some(key) }
            true
        })
        .on_key_up(move |s: &mut S, k, tx| {
            if !activates(k) || s.ix().pressed != Some(key) { return false }
            tx.instant();
            s.ix_mut().pressed = None;
            if tx.focused() == Some(key) { on_click(s) }
            true
        })
}

/// Whether a key activates a control: Space or Enter, as Compose's clickable takes them.
fn activates(k: &rune::KeyEvent) -> bool {
    matches!(&k.key, rune::Key::Enter) || matches!(&k.key, rune::Key::Text(t) if t == " ")
}
