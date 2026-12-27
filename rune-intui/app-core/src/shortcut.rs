//! The text of a shortcut, such as `mod+shift+s` or `ctrl+k ctrl+c`.
use std::fmt;

use crate::actions::Os;

/// In the order that a shortcut is written in.
const MODIFIERS: [&str; 5] = ["mod", "ctrl", "alt", "shift", "super"];

/// The keys that a character doesn't name. `f1` to `f24` are read apart.
const KEYS: [&str; 20] = [
    "enter", "tab", "escape", "backspace", "delete", "insert", "home", "end", "pageup", "pagedown", "left", "right", "up",
    "down", "space", "plus", "comma", "contextmenu", "printscreen", "pause",
];

/// A shortcut of one stroke or more, as text that `rune::Keymap` reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut(String);

impl Shortcut {
    /// Reads strokes with spaces between them. A stroke is a key after its modifiers, with `+` between them:
    ///
    /// - The modifiers are `mod` (⌘ on macOS, Ctrl elsewhere), `ctrl`, `alt` (Option on macOS), `shift` and
    ///   `super` (⌘, or the Windows key).
    /// - A key is a character, `f1` to `f24`, or a name such as `enter`, `pageup`, `left`, `space`, `plus` or
    ///   `comma`.
    ///
    /// Upper case and the order of the modifiers don't matter: the shortcut is kept in one spelling.
    pub fn parse(text: &str) -> Result<Self, ShortcutError> {
        let strokes: Result<Vec<_>, _> = text.split_whitespace().map(stroke).collect();
        match strokes {
            Ok(strokes) if strokes.is_empty() => Err("it is empty".to_owned()),
            strokes => strokes.map(|strokes| Self(strokes.join(" "))),
        }
        .map_err(|reason| ShortcutError { text: text.to_owned(), reason })
    }

    pub fn as_str(&self) -> &str { &self.0 }

    /// The keys of each stroke on `os`, to compare shortcuts: `mod+s` and `ctrl+s` are equal except on macOS.
    pub(crate) fn keys(&self, os: Os) -> Vec<Vec<&str>> {
        let primary = if os == Os::MacOs { "super" } else { "ctrl" };
        self.0.split(' ').map(|stroke| {
            let mut keys: Vec<_> = stroke.split('+').map(|key| if key == "mod" { primary } else { key }).collect();
            keys.sort_unstable();
            keys.dedup();
            keys
        }).collect()
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}

/// A text that is no shortcut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutError { text: String, reason: String }

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "can't read the shortcut `{}`: {}", self.text, self.reason)
    }
}

impl std::error::Error for ShortcutError {}

/// One stroke in its one spelling, or why it can't be read.
fn stroke(text: &str) -> Result<String, String> {
    let lower = text.to_ascii_lowercase();
    let mut held = [false; MODIFIERS.len()];
    let mut key = None;
    for part in lower.split('+') {
        if let Some(i) = MODIFIERS.iter().position(|m| *m == part) {
            if key.is_some() { return Err(format!("`{part}` comes after the key")); }
            if held[i] { return Err(format!("`{part}` is there twice")); }
            held[i] = true;
        } else if part.is_empty() {
            return Err("write the + key as `plus`".to_owned());
        } else if !is_key(part) {
            return Err(format!("there is no key `{part}`"));
        } else if key.replace(part).is_some() {
            return Err(format!("`{text}` has two keys"));
        }
    }
    let key = key.ok_or_else(|| format!("`{text}` has no key"))?;
    let held = MODIFIERS.iter().zip(held).filter(|(_, held)| *held).map(|(m, _)| *m);
    Ok(held.chain([key]).collect::<Vec<_>>().join("+"))
}

/// Rune reads `{` and `}` as Shift with `[` and `]`, and a comma can separate shortcuts there. So these
/// have one spelling here, without the character.
fn is_key(part: &str) -> bool {
    match part.as_bytes() {
        [c] => c.is_ascii_graphic() && !matches!(c, b',' | b'{' | b'}'),
        [b'f', digits @ ..] if digits[0].is_ascii_digit() => (1..=24).any(|n| part == format!("f{n}")),
        _ => KEYS.contains(&part),
    }
}
