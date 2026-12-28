//! The rows of the page where the user changes the keymap. See `docs/actions.md`.
use ruwel_app_core::actions::{Action, Actions, Os, Shortcut};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keymap_page::{Row, rows};

fn keys(text: &str) -> Shortcut { Shortcut::parse(text).unwrap() }

/// A group as `[File]`, and an action as its id, with a `*` when it is changed.
fn listed(user: &UserKeymap, text: &str, pressed: Option<&str>) -> Vec<String> {
    let mut actions = Actions::new();
    for action in [
        Action::new("open", "Open").in_group("File").with_shortcuts(&["mod+o"]),
        Action::new("undo", "Undo").in_group("Edit").with_shortcuts(&["mod+z"]),
        Action::new("quit", "Quit"),
        Action::new("save", "Save").in_group("File").with_shortcuts(&["mod+s"]),
        Action::new("save_all", "Save All").in_group("File").with_shortcuts(&["mod+k mod+s"]),
    ] { actions.register(action).unwrap(); }
    let keymap = Keymap::new(&actions, user, Os::Linux);
    let matches = |name: &str| name.to_lowercase().contains(text);
    rows(&actions, &keymap, matches, pressed.map(keys).as_ref()).into_iter().map(|row| match row {
        Row::Group(name) => format!("[{name}]"),
        Row::Action { id, changed } => if changed { format!("{id}*") } else { id },
    }).collect()
}

#[test]
fn the_page_lists_the_actions_by_group_and_finds_them_by_name_or_keys() {
    let none = UserKeymap::new();
    assert_eq!(listed(&none, "", None), ["quit", "[File]", "open", "save", "save_all", "[Edit]", "undo"], "those without a group first");
    assert_eq!(listed(&none, "save", None), ["[File]", "save", "save_all"]);
    assert_eq!(listed(&none, "edit", None), ["[Edit]", "undo"], "by the group");
    assert_eq!(listed(&none, "", Some("mod+k")), ["[File]", "save_all"], "a shortcut that goes on after the keys");
    assert_eq!(listed(&none, "", Some("ctrl+s")), ["[File]", "save"], "the same keys in other words");
    assert_eq!(listed(&none, "all", Some("mod+s")), [""; 0], "both have to match");
}

#[test]
fn an_action_is_changed_while_its_shortcuts_are_not_the_defaults() {
    let mut user = UserKeymap::new();
    user.hide("save", keys("mod+s"));
    user.add("quit", keys("mod+q"));
    user.add("undo", keys("ctrl+z"));
    assert_eq!(listed(&user, "", None), ["quit*", "[File]", "open", "save*", "save_all", "[Edit]", "undo"], "Undo has its default in other words");
    user.add("save", keys("mod+s"));
    assert_eq!(listed(&user, "save", None), ["[File]", "save", "save_all"], "hidden and added again");
}
