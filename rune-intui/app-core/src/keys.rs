//! Makes the keys of a window follow a [`Keymap`], and lets an element claim a key. See `docs/actions.md`.
//!
//! Rune's own keymap runs the shortcuts of one stroke. [`Keys`] sees each key first and runs the sequences, because
//! Rune starts one also when none of its actions can run, and the strokes are lost. Which keys a text field keeps is
//! in [`field_key`].
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use rune::{BoolHandler, Chord, ChordKey, ChordMod, El, Key, KeyBinding, KeyContext, KeyEvent, KeyPlatform, KeyPredicate, KeySequence, Mods, Tx, el};

use crate::{actions::{self, Os}, keymap::Keymap};

/// The key context of a text field, for a field that isn't Ruwel's. Each one has `TEXT_FIELD`.
pub const TEXT_FIELD: &str = "text_field";
/// A field of several lines, which also uses Up, Down, Return and Tab.
pub const TEXT_AREA: &str = "text_area";
/// A field whose text can't be changed, which uses fewer keys.
pub const READ_ONLY: &str = "read_only";
/// A field where an input method is writing a text that isn't finished. It gets every key.
pub const COMPOSING: &str = "composing";

/// A field that records a shortcut. It gets every key, except where its own element lets one go.
pub const RECORDING: &str = "recording";

/// How long a sequence waits for its next stroke, in seconds.
const TIMEOUT: f64 = 2.0;

/// A [`Keymap`] for a window. Cloning it is cheap, and several windows can share one.
///
/// Give [`Keys::rune`] to `rune::App::keymap`, or to `ruwel::popup::set_keymap` when the user changes a shortcut, and
/// [`UseKeys::use_keys`] to the window's root element and to what is modal. It needs both.
#[derive(Clone)]
pub struct Keys(Rc<Inner>);

struct Inner {
    keymap: rune::Keymap,
    platform: KeyPlatform,
    /// Every shortcut, also those that are in `keymap`.
    shortcuts: Vec<Shortcut>,
    /// By window, as `Tx::window_key` names it.
    started: RefCell<HashMap<Option<String>, Started>>,
}

struct Shortcut { strokes: Vec<Chord>, when: Option<KeyPredicate>, action: String }

/// A sequence that waits for its next stroke.
#[derive(Clone)]
struct Started {
    /// The shortcuts that start with the strokes so far, by index.
    shortcuts: Vec<usize>,
    strokes: usize,
    last: KeyEvent,
    until: f64,
    focus: Option<String>,
}

impl Keys {
    pub fn new(keymap: &Keymap) -> Self {
        let platform = platform(keymap.os());
        let mut rune = rune::Keymap::new().platform(platform);
        let mut shortcuts = Vec::new();
        for binding in keymap.bindings() {
            let strokes = KeySequence::new(binding.shortcut.as_str());
            let when = field_key(&strokes.chords()[0], platform).map(|key| KeyPredicate::new(key.elsewhere()));
            shortcuts.push(Shortcut { strokes: strokes.chords().to_vec(), when: when.clone(), action: binding.action.clone() });
            if strokes.len() > 1 { continue; }
            let binding = KeyBinding::new(strokes, binding.action.as_str());
            rune.push(match when { Some(when) => binding.when(when), None => binding });
        }
        Self(Rc::new(Inner { keymap: rune, platform, shortcuts, started: RefCell::default() }))
    }

    pub fn rune(&self) -> rune::Keymap { self.0.keymap.clone() }

    /// Sees a key before Rune's keymap and the element with the focus. Returns whether it took the key.
    fn preview(&self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let Inner { platform, shortcuts, started, .. } = &*self.0;
        let pressed = |chord: &Chord, tx: &Tx| chord.matches_tx_on(ev, tx, *platform);
        let context = tx.active_key_context();
        let window = tx.window_key().map(str::to_owned);
        let before = started.borrow_mut().remove(&window).filter(|s| tx.clock() < s.until && s.focus.as_deref() == tx.focused_path());
        if context.has_tag(COMPOSING) || context.has_tag(RECORDING) { return false; }

        let claimed = |tag: &&str| {
            let chord = tag.strip_prefix(CLAIM).and_then(|chord| Chord::parse(chord).ok());
            chord.is_some_and(|chord| pressed(&chord, tx)) && tx.is_action_available(tag)
        };
        if let Some(claim) = context.tags().find(claimed) {
            tx.dispatch_action(claim);
            return true;
        }

        // The first stroke that is still held down.
        if let Some(before) = before.as_ref().filter(|s| tx.key_repeat() && s.last == *ev) {
            started.borrow_mut().insert(window, before.clone());
            return true;
        }

        let at = before.as_ref().map_or(0, |s| s.strokes);
        let goes_on = |i: &usize| {
            let shortcut = &shortcuts[*i];
            shortcut.strokes.get(at).is_some_and(|chord| pressed(chord, tx)) && tx.is_action_available(&shortcut.action)
        };
        let next: Vec<usize> = match &before {
            Some(s) => s.shortcuts.iter().copied().filter(goes_on).collect(),
            None => (0..shortcuts.len()).filter(|i| self.starts(&shortcuts[*i], ev, &context)).filter(goes_on).collect(),
        };
        // Of two shortcuts with the same keys, Rune's keymap prefers the last one too.
        if let Some(whole) = next.iter().rev().map(|i| &shortcuts[*i]).find(|s| s.strokes.len() == at + 1) {
            // Rune's keymap runs a shortcut of one stroke, after an open menu has seen the key.
            if at == 0 && whole.here(&context) { return false; }
            tx.dispatch_action(whole.action.as_str());
            return true;
        }
        if !next.is_empty() && !tx.key_repeat() {
            let focus = tx.focused_path().map(str::to_owned);
            started.borrow_mut().insert(window, Started { shortcuts: next, strokes: at + 1, last: ev.clone(), until: tx.clock() + TIMEOUT, focus });
            return true;
        }
        before.is_some()
    }

    fn end_sequence(&self, tx: &Tx) { self.0.started.borrow_mut().remove(&tx.window_key().map(str::to_owned)); }

    /// Whether a shortcut can start here, or the text field keeps its first key.
    fn starts(&self, shortcut: &Shortcut, ev: &KeyEvent, context: &KeyContext) -> bool {
        // With Ctrl+Alt, only the event says whether the key types a character, as AltGr does.
        let types_nothing = || shortcut.strokes.len() == 1 && may_be_alt_gr(&shortcut.strokes[0], self.0.platform) && matches!(ev.key, Key::Command(_));
        shortcut.here(context) || types_nothing()
    }
}

impl Shortcut {
    fn here(&self, context: &KeyContext) -> bool { self.when.as_ref().is_none_or(|when| context.matches(when)) }
}

impl Keymap {
    /// The first shortcut of an action as a menu shows it, such as `⌘K ⌘C` on macOS and `Ctrl+K Ctrl+C` elsewhere.
    pub fn label(&self, action: &str) -> Option<String> {
        Some(self.shortcuts(action).next()?.label(self.os()))
    }
}

impl actions::Shortcut {
    /// The shortcut as the user reads it, such as `⌘K ⌘C` on macOS and `Ctrl+K Ctrl+C` elsewhere.
    pub fn label(&self, os: Os) -> String { KeySequence::new(self.as_str()).label_on(platform(os)) }
}

/// The shortcut of one stroke that this key press is, or `None` for a key that no shortcut can have, such as a modifier.
/// For a field that records a shortcut: what it returns is what the keymap then runs for the same press.
pub fn stroke(ev: &KeyEvent, tx: &Tx) -> Option<actions::Shortcut> {
    let platform = tx.key_platform();
    let (mac, m) = (platform == KeyPlatform::Mac, ev.mods);
    // `cmd` repeats another of the keys, and not always the platform's primary one: in a browser it comes with both.
    let primary = if mac { m.logo } else { m.ctrl };
    let held = [
        (primary || (m.cmd && !m.ctrl && !m.logo), "mod+"),
        (mac && m.ctrl, "ctrl+"),
        (m.alt, "alt+"),
        (m.shift, "shift+"),
        (!mac && m.logo, "super+"),
    ];
    let held: String = held.into_iter().filter(|(on, _)| *on).map(|(_, name)| name).collect();
    key_names(ev, tx).into_iter().find_map(|key| {
        let shortcut = actions::Shortcut::parse(&format!("{held}{key}")).ok()?;
        // Rune knows the layouts and what each modifier changes, so a name counts only if Rune agrees.
        Chord::parse(shortcut.as_str()).is_ok_and(|chord| chord.matches_tx_on(ev, tx, platform)).then_some(shortcut)
    })
}

/// What a shortcut could call this key, the best name first.
fn key_names(ev: &KeyEvent, tx: &Tx) -> Vec<String> {
    let named = match &ev.key {
        Key::Enter => "enter",
        Key::Tab => "tab",
        Key::Escape => "escape",
        Key::Backspace => "backspace",
        Key::Delete => "delete",
        Key::Insert => "insert",
        Key::Home => "home",
        Key::End => "end",
        Key::PageUp => "pageup",
        Key::PageDown => "pagedown",
        Key::Left => "left",
        Key::Right => "right",
        Key::Up => "up",
        Key::Down => "down",
        Key::ContextMenu => "contextmenu",
        Key::PrintScreen => "printscreen",
        Key::Pause => "pause",
        Key::Function(n) => return vec![format!("f{n}")],
        Key::Text(_) | Key::Command(_) => "",
        _ => return Vec::new(),
    };
    if !named.is_empty() { return vec![named.to_owned()]; }
    let typed = match &ev.key { Key::Text(text) => text.chars().next(), Key::Command(c) => Some(*c), _ => None };
    // The key's character on a US layout, for the layouts that type no ASCII.
    let us = tx.physical_key().and_then(|key| rune::Shortcut::from_physical_key(key, Mods::default()).ok());
    let us = us.and_then(|key| if let ChordKey::Char(c) = key.to_chord().key() { Some(c) } else { None });
    // With AltGr, what the key types says more than the key: the modifiers don't have it.
    let names = if tx.key_modifier_state().alt_graph() { [typed, tx.key_base(), us] } else { [tx.key_base(), typed, us] };
    names.into_iter().flatten().map(|c| match c {
        ' ' => "space".to_owned(),
        ',' => "comma".to_owned(),
        '+' => "plus".to_owned(),
        c => c.to_string(),
    }).collect()
}

fn platform(os: Os) -> KeyPlatform {
    match os {
        Os::MacOs => KeyPlatform::Mac,
        Os::Windows => KeyPlatform::Windows,
        Os::Linux => KeyPlatform::Linux,
    }
}

pub trait UseKeys {
    /// Makes the keys in this element, the window's root, follow `keys`. A modal element gets no keys from the root, so it
    /// needs this too. For a Ruwel dialog, `DialogSpec::around` is the place for it.
    fn use_keys<S: 'static>(self, keys: &Keys) -> Self;
}

impl UseKeys for El {
    fn use_keys<S: 'static>(self, keys: &Keys) -> Self {
        let (keys, pressed) = (keys.clone(), keys.clone());
        // An element has room for one observer, so this one leaves the root's own free.
        let observer = el().pin(Some(0.0), Some(0.0), None, None).a11y_hidden().on_any_press(move |_: &mut S, _, _, tx| pressed.end_sequence(tx));
        let left = keys.clone();
        let end = BoolHandler::new(move |_: &mut S, focused, tx| if !focused { left.end_sequence(tx) });
        // The root may already follow the window's focus. Rune has no `chain_on_window_focus_handler`, but its focus handlers
        // have the same type, so an element that is only here for that chains the two.
        let end = match self.handlers.on_window_focus.clone() {
            Some(before) => {
                let both = el().on_focus_change_handler(BoolHandler(before)).chain_on_focus_change_handler(end).handlers.on_focus_change.clone();
                BoolHandler(both.expect("the element has the two handlers"))
            }
            None => end,
        };
        self.on_key_preview(move |_: &mut S, ev, tx| keys.preview(ev, tx)).on_window_focus_handler(end).child(observer)
    }
}

const CLAIM: &str = "claim:";

pub trait ClaimKey {
    /// Runs `run` for this key while the focus is in this element, whatever the keymap and a text field do with
    /// it. The nearest claim runs, and it ends a pending sequence. It needs [`UseKeys::use_keys`] on the root.
    fn claim_key<S: 'static>(self, key: Chord, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
}

impl ClaimKey for El {
    fn claim_key<S: 'static>(self, key: Chord, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let id = format!("{CLAIM}{key}");
        self.key_context(id.as_str()).on_action_id(id.as_str(), move |s: &mut S, tx| {
            run(s, tx);
            true
        })
    }
}

/// What a text field does with a key that it keeps, which says in which fields it does.
#[derive(Clone, Copy)]
enum FieldKey {
    /// Moves the caret, selects or copies.
    Moves,
    Edits,
    MovesInArea,
    EditsInArea,
}

impl FieldKey {
    /// Where the key is free, as a Rune predicate.
    fn elsewhere(self) -> &'static str {
        match self {
            Self::Moves => "!text_field",
            Self::Edits => "!text_field || read_only",
            Self::MovesInArea => "!text_area",
            Self::EditsInArea => "!text_area || read_only",
        }
    }
}

/// The table in `docs/actions.md`. A test in `ruwel-app` reads that table, and compares both with a real field.
fn field_key(chord: &Chord, platform: KeyPlatform) -> Option<FieldKey> {
    use ChordMod::{Alt, Ctrl, Primary, Shift};
    use FieldKey::*;
    let mac = platform == KeyPlatform::Mac;
    let mut held = chord.mods_on(platform);
    let shift = held.contains(&Shift);
    held.retain(|m| *m != Shift);
    let held = held.as_slice();
    // By character, by line or by word.
    let step = matches!(held, [] | [Primary]) || mac && held == [Alt];
    match chord.key() {
        ChordKey::Left | ChordKey::Right if step => Some(Moves),
        ChordKey::Home | ChordKey::End if matches!(held, [] | [Primary]) => Some(Moves),
        ChordKey::Up | ChordKey::Down if step => Some(MovesInArea),
        ChordKey::Backspace | ChordKey::Delete if step => Some(Edits),
        ChordKey::Enter if held.is_empty() => Some(EditsInArea),
        ChordKey::Tab if held.is_empty() && !shift => Some(EditsInArea),
        ChordKey::Insert if !mac && held == [Primary] && !shift => Some(Moves),
        ChordKey::Insert if !mac && held.is_empty() && shift => Some(Edits),
        ChordKey::Char(c) => match (held, c) {
            ([], _) => Some(Edits),
            ([Alt], _) if mac => Some(Edits),
            _ if may_be_alt_gr(chord, platform) => Some(Edits),
            ([Primary], 'a' | 'c') if !shift => Some(Moves),
            ([Primary], 'x' | 'v') if !shift => Some(Edits),
            ([Primary], 'y') if !shift && !mac => Some(Edits),
            ([Primary], 'z') => Some(Edits),
            ([Ctrl], 'a' | 'b' | 'e' | 'f' | 'n' | 'p') if mac => Some(Moves),
            ([Ctrl], 'd' | 'h' | 'k') if mac => Some(Edits),
            _ => None,
        },
        _ => None,
    }
}

/// AltGr can arrive as Ctrl+Alt except on macOS.
fn may_be_alt_gr(chord: &Chord, platform: KeyPlatform) -> bool {
    platform != KeyPlatform::Mac && matches!(chord.key(), ChordKey::Char(_)) && chord.mods_on(platform).starts_with(&[ChordMod::Primary, ChordMod::Alt])
        && !chord.has(ChordMod::Super)
}
