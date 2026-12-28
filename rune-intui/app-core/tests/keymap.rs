//! The defaults of the actions with the user's changes on top.
use ruwel_app_core::actions::{Action, Actions, Os, Shortcut};
use ruwel_app_core::keymap::{Binding, Conflict, Keymap, UserKeymap};

fn keys(text: &str) -> Shortcut { Shortcut::parse(text).unwrap() }

fn actions(list: &[(&str, &[&str])]) -> Actions {
    let mut actions = Actions::new();
    for (id, shortcuts) in list { actions.register(Action::new(*id, *id).with_shortcuts(shortcuts)).unwrap(); }
    actions
}

fn shortcuts(keymap: &Keymap, id: &str) -> Vec<String> { keymap.shortcuts(id).map(|s| s.to_string()).collect() }

#[test]
fn a_user_adds_replaces_and_hides_shortcuts() {
    let actions = actions(&[("save", &["mod+s"]), ("redo", &["mod+shift+z", "mod+y"]), ("find", &["mod+f"]), ("open", &["mod+o"])]);
    let mut user = UserKeymap::new();
    user.add("save", keys("f2"));
    user.hide("redo", keys("mod+y"));
    user.hide("find", keys("mod+f"));
    user.add("find", keys("ctrl+k ctrl+f"));
    let keymap = Keymap::new(&actions, &user, Os::Linux);
    assert_eq!(shortcuts(&keymap, "save"), ["mod+s", "f2"], "added after the default");
    assert_eq!(shortcuts(&keymap, "redo"), ["mod+shift+z"], "one of two hidden");
    assert_eq!(shortcuts(&keymap, "find"), ["ctrl+k ctrl+f"], "replaced");
    assert_eq!(shortcuts(&keymap, "open"), ["mod+o"], "not changed");

    user.add("redo", keys("mod+y"));
    user.reset("find");
    let keymap = Keymap::new(&actions, &user, Os::Linux);
    assert_eq!(shortcuts(&keymap, "redo"), ["mod+shift+z", "mod+y"], "adding a hidden one shows it again, once");
    assert_eq!(shortcuts(&keymap, "find"), ["mod+f"], "back to the default");
}

/// `mod` is Ctrl on Linux and ⌘ on macOS, so a change can name the default's keys in other words.
#[test]
fn a_change_finds_the_default_by_its_keys() {
    let actions = actions(&[("save", &["mod+s"])]);
    let mut user = UserKeymap::new();
    user.hide("save", keys("ctrl+s"));
    assert!(shortcuts(&Keymap::new(&actions, &user, Os::Linux), "save").is_empty());
    assert_eq!(shortcuts(&Keymap::new(&actions, &user, Os::MacOs), "save"), ["mod+s"]);
    let mut user = UserKeymap::new();
    user.hide("save", keys("super+s"));
    assert_eq!(shortcuts(&Keymap::new(&actions, &user, Os::Linux), "save"), ["mod+s"]);
    assert!(shortcuts(&Keymap::new(&actions, &user, Os::MacOs), "save").is_empty());
}

#[test]
fn a_saved_user_keymap_reads_back_the_same() {
    let mut user = UserKeymap::new();
    user.add("save", keys("mod+shift+s"));
    user.hide("save", keys("mod+s"));
    user.add("an action -> of an old version", keys("ctrl+k -"));
    let saved = user.to_string();
    let (read, errors) = UserKeymap::read(&saved);
    assert_eq!((&read, errors.len()), (&user, 0), "{saved}");

    let keymap = Keymap::new(&actions(&[("save", &["mod+s"])]), &read, Os::Windows);
    assert_eq!(shortcuts(&keymap, "save"), ["mod+shift+s"]);
    assert!(shortcuts(&keymap, "an action -> of an old version").is_empty(), "an action that isn't there has no shortcut");
}

/// Such as a key that only a newer version of the app knows.
#[test]
fn a_line_that_cant_be_read_is_reported_and_kept() {
    for (line, error) in [
        ("add mod+bogus -> save", "line 2: can't read the shortcut `mod+bogus`: there is no key `bogus`"),
        ("remove f2 -> save", "line 2: it doesn't start with `add` or `hide`"),
        ("add f2 save", "line 2: there is no ` -> ` before the action"),
    ] {
        let saved = format!("hide mod+s -> save\n{line}\nadd f3 -> save\n");
        let (mut user, errors) = UserKeymap::read(&saved);
        assert_eq!(errors.iter().map(|e| e.to_string()).collect::<Vec<_>>(), [error]);
        assert_eq!(shortcuts(&Keymap::new(&actions(&[("save", &["mod+s"])]), &user, Os::Linux), "save"), ["f3"]);
        assert_eq!(user.to_string(), saved);
        user.reset("save");
        assert_eq!(user.to_string(), format!("{line}\n"), "a later change keeps it too");
    }
}

#[test]
fn a_keymap_reports_shortcuts_that_get_in_each_others_way() {
    let conflicts = |list: &[(&str, &[&str])], os| Keymap::new(&actions(list), &UserKeymap::new(), os).conflicts();
    let binding = |action: &str, shortcut| Binding { action: action.into(), shortcut: keys(shortcut) };

    let same: &[(&str, &[&str])] = &[("save", &["mod+s"]), ("sort", &["ctrl+s"]), ("open", &["mod+o"])];
    assert_eq!(conflicts(same, Os::Windows), [Conflict::SameKeys(binding("save", "mod+s"), binding("sort", "ctrl+s"))]);
    assert_eq!(conflicts(same, Os::MacOs), []);

    let starts: &[(&str, &[&str])] = &[("comment", &["ctrl+k ctrl+c"]), ("cut", &["ctrl+k"]), ("copy", &["ctrl+c"])];
    let hides = Conflict::Hides { short: binding("cut", "ctrl+k"), long: binding("comment", "ctrl+k ctrl+c") };
    assert_eq!(conflicts(starts, Os::Linux), [hides]);

    // Its text starts with the other's, but not its keys.
    assert_eq!(conflicts(&[("a", &["f1"]), ("b", &["f12"])], Os::Linux), []);
}

#[test]
fn a_reset_of_everything_keeps_the_lines_that_cant_be_read() {
    let (mut user, _) = UserKeymap::read("hide mod+s -> save\nmove mod+s -> save\nadd f3 -> old\n");
    user.reset_all();
    assert_eq!(user.to_string(), "move mod+s -> save\n");
}

/// For a search by keys: what the user has pressed so far can be the start of a longer shortcut.
#[test]
fn a_keymap_finds_the_shortcuts_that_start_with_some_keys() {
    let actions = actions(&[("save", &["mod+s"]), ("comment", &["ctrl+k ctrl+c"]), ("kill", &["mod+k"]), ("format", &["ctrl+k mod+f"])]);
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::Linux);
    let found = |text: &str| keymap.starting_with(&keys(text)).map(|b| b.action.as_str()).collect::<Vec<_>>();
    assert_eq!(found("ctrl+k"), ["comment", "kill", "format"]);
    assert_eq!(found("mod+k ctrl+f"), ["format"]);
    assert_eq!(found("ctrl+c"), [""; 0], "a second stroke isn't a start");
}
