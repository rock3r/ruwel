//! The names of keys, as in an action's shortcuts, and the events that Rune's window makes of them.
use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Mods};

/// The event of a key with modifiers, such as `mod+shift+a`.
#[track_caller]
pub(crate) fn event(keys: &str) -> KeyEvent {
    let chord = Chord::parse(keys).unwrap_or_else(|e| panic!("{e}"));
    let mods = mods_of(chord);
    let key = match chord.key() {
        // With the primary modifier, a window sends a command.
        ChordKey::Char(c) if mods.cmd => Key::Command(c),
        ChordKey::Char(c) if mods.shift => Key::Text(c.to_uppercase().collect()),
        ChordKey::Char(c) => Key::Text(c.into()),
        ChordKey::Enter => Key::Enter,
        ChordKey::Tab => Key::Tab,
        ChordKey::Escape => Key::Escape,
        ChordKey::Backspace => Key::Backspace,
        ChordKey::Delete => Key::Delete,
        ChordKey::Insert => Key::Insert,
        ChordKey::Home => Key::Home,
        ChordKey::End => Key::End,
        ChordKey::PageUp => Key::PageUp,
        ChordKey::PageDown => Key::PageDown,
        ChordKey::Left => Key::Left,
        ChordKey::Right => Key::Right,
        ChordKey::Up => Key::Up,
        ChordKey::Down => Key::Down,
        ChordKey::Function(n) => Key::Function(n),
        ChordKey::ContextMenu => Key::ContextMenu,
        other => panic!("{keys:?}: the driver has no key {other:?}. Send it with ui.rt.key"),
    };
    KeyEvent { key, mods }
}

/// Modifiers alone, such as `shift` or `mod+alt`.
#[track_caller]
pub(crate) fn mods(names: &str) -> Mods {
    if names.is_empty() { return Mods::NONE }
    mods_of(Chord::parse(&format!("{names}+a")).unwrap_or_else(|e| panic!("{e}")))
}

/// What a window reports: ⌘ is the logo key and the primary modifier on macOS, and Ctrl is the primary one elsewhere.
fn mods_of(chord: Chord) -> Mods {
    let platform = KeyPlatform::current();
    let mac = platform == KeyPlatform::Mac;
    chord.mods_on(platform).into_iter().fold(Mods::NONE, |mods, held| mods.union(match held {
        ChordMod::Primary if mac => Mods::CMD.union(Mods::LOGO),
        ChordMod::Primary => Mods::CMD.union(Mods::CTRL),
        ChordMod::Ctrl => Mods::CTRL,
        ChordMod::Alt => Mods::ALT,
        ChordMod::Shift => Mods::SHIFT,
        ChordMod::Super => Mods::LOGO,
        ChordMod::Hyper => panic!("the driver has no Hyper key"),
    }))
}

/// The event of a character that the user types.
pub(crate) fn typed(c: char) -> KeyEvent {
    KeyEvent { key: if c == '\n' { Key::Enter } else { Key::Text(c.into()) }, mods: Mods::NONE }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Rune's window reports them (`Mods::cmd`, `Mods::logo` and `Key::Command`).
    #[test]
    fn the_primary_modifier_makes_a_command() {
        let primary = if cfg!(target_os = "macos") { Mods { cmd: true, logo: true, ..Mods::NONE } } else { Mods { cmd: true, ctrl: true, ..Mods::NONE } };
        assert_eq!(event("mod+shift+a"), KeyEvent { key: Key::Command('a'), mods: Mods { shift: true, ..primary } });
        assert_eq!(event("alt+pagedown"), KeyEvent { key: Key::PageDown, mods: Mods::ALT });
        assert_eq!((mods(""), mods("mod")), (Mods::NONE, primary));
    }
}
