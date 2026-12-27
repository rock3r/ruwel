//! The text of a shortcut.
use ruwel_app_core::actions::Shortcut;

#[test]
fn a_shortcut_is_kept_in_one_spelling() {
    for (text, kept) in [
        ("mod+s", "mod+s"),
        ("Shift+Mod+S", "mod+shift+s"),
        ("alt+super+ctrl+F12", "ctrl+alt+super+f12"),
        ("  ctrl+k   ctrl+C ", "ctrl+k ctrl+c"),
        ("mod+plus", "mod+plus"),
    ] {
        assert_eq!(Shortcut::parse(text).map(|s| s.as_str().to_owned()).as_deref(), Ok(kept), "{text:?}");
    }
}

#[test]
fn text_that_is_no_shortcut_is_refused_with_the_reason() {
    for (text, reason) in [
        ("", "it is empty"),
        ("ctrl+shift", "`ctrl+shift` has no key"),
        ("ctrl+", "write the + key as `plus`"),
        ("ctrl+ctrl+a", "`ctrl` is there twice"),
        ("a+ctrl", "`ctrl` comes after the key"),
        ("a+b", "`a+b` has two keys"),
        ("ctrl+f25", "there is no key `f25`"),
        ("cmd+s", "there is no key `cmd`"),
        ("shift+{", "there is no key `{`"),
        ("mod+a, mod+b", "there is no key `a,`"),
    ] {
        let error = Shortcut::parse(text).err().unwrap_or_else(|| panic!("{text:?} was read"));
        assert_eq!(error.to_string(), format!("can't read the shortcut `{text}`: {reason}"));
    }
}

/// The keymap gives Rune this text, so Rune has to read it, and as the same keys.
#[test]
fn rune_reads_every_key_and_modifier_in_the_same_spelling() {
    let characters = (' '..='~').map(String::from);
    let names = "enter tab escape backspace delete insert home end pageup pagedown left right up down space plus comma contextmenu printscreen pause";
    let keys: Vec<String> = characters.chain(names.split(' ').map(str::to_owned)).chain((1..=24).map(|n| format!("f{n}"))).collect();
    let mut read = 0;
    for key in keys {
        let Ok(shortcut) = Shortcut::parse(&format!("super+shift+alt+ctrl+mod+{key}")) else { continue };
        read += 1;
        let rune = shortcut.as_str().parse::<rune::KeySequence>().unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(rune.to_string(), shortcut.as_str());
    }
    // The characters from '!' to '~' without + , { and }, the 20 names, and F1 to F24.
    assert_eq!(read, 90 + 20 + 24);
}
