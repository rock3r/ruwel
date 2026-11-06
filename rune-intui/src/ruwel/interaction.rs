//! Jewel-style interaction state (hovered, pressed, focused) for Rune elements.
//!
//! Rune keeps hover and press as paint overlays and draws a keyboard-only focus ring; Jewel
//! resolves every colour from a state struct. So Ruwel components keep the flags in app state
//! (`Ix`, reached through `HasIx`) and re-run the view when they change. Focus needs
//! `El::on_focus_change`, from the Rune patch in this repository.
//!
//! Int UI does not animate state changes, so every Ruwel handler commits with `Tx::instant()`:
//! Rune would otherwise move layout on springs and cross-fade content that mounts or unmounts.
use rune::El;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Flags { pub enabled: bool, pub focused: bool, pub pressed: bool, pub hovered: bool }

#[derive(Default, Debug)]
pub struct Ix {
    pub hovered: Option<&'static str>,
    pub pressed: Option<&'static str>,
    pub focused: Option<&'static str>,
    /// A held press whose pointer has left the element. Rune keeps hover until release;
    /// Compose drops it when the pointer leaves, so hover is masked while this is set.
    pub press_left: Option<&'static str>,
    /// Forces one element's flags, for fixtures that check colour resolution alone.
    pub forced: Option<(&'static str, Flags)>,
}

impl Ix {
    pub fn flags(&self, key: &'static str, enabled: bool) -> Flags {
        match self.forced {
            Some((k, f)) if k == key => Flags { enabled, ..f },
            _ => Flags {
                enabled,
                hovered: self.hovered == Some(key) && self.press_left != Some(key),
                pressed: self.pressed == Some(key),
                focused: self.focused == Some(key),
            },
        }
    }
}

pub trait HasIx: 'static { fn ix(&self) -> &Ix; fn ix_mut(&mut self) -> &mut Ix; }

/// Wires hover, press (pointer down inside; leaving cancels) and focus into `Ix` for `key`.
pub fn interactive<S: HasIx>(el: El, key: &'static str, enabled: bool) -> El {
    let el = el.on_hover_change(move |s: &mut S, inside, tx| {
        tx.instant();
        let ix = s.ix_mut();
        if inside { ix.hovered = Some(key) } else if ix.hovered == Some(key) { ix.hovered = None }
    });
    if !enabled { return el; }
    el.on_drag(move |s: &mut S, d, tx| {
            tx.instant();
            let inside = d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h;
            let ix = s.ix_mut();
            ix.pressed = match d.phase { rune::Phase::Up => None, _ if inside => Some(key), _ => None };
            ix.press_left = (d.phase != rune::Phase::Up && !inside).then_some(key);
        })
        .on_focus_change(move |s: &mut S, focused, tx| {
            tx.instant();
            let ix = s.ix_mut();
            if focused { ix.focused = Some(key) } else if ix.focused == Some(key) { ix.focused = None }
        })
}
