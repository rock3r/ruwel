//! An app's list of actions, as an app uses it.
use ruwel_app_core::actions::{Action, ActionError, Actions, Os};

fn text(actions: &Actions, id: &str, os: Os) -> Vec<String> {
    let action = actions.get(id).unwrap_or_else(|| panic!("no action {id}"));
    action.shortcuts(os).iter().map(|s| s.as_str().to_owned()).collect()
}

#[test]
fn a_registered_action_is_found_by_its_id() {
    let mut actions = Actions::new();
    actions.register(Action::new("file.save", "Save").in_group("File")).unwrap();
    let save = actions.get("file.save").expect("the registered action");
    assert_eq!((save.id(), save.title(), save.group()), ("file.save", "Save", Some("File")));
    assert!(actions.get("file.open").is_none());
}

#[test]
fn a_second_action_with_the_same_id_is_refused_and_the_first_one_stays() {
    let mut actions = Actions::new();
    actions.register(Action::new("file.save", "Save")).unwrap();
    let refused = actions.register(Action::new("file.save", "Save As"));
    assert_eq!(refused, Err(ActionError::DuplicateId("file.save".into())));
    assert_eq!(actions.iter().map(|a| a.title()).collect::<Vec<_>>(), ["Save"]);
}

#[test]
fn groups_and_their_actions_keep_the_order_of_registration() {
    let mut actions = Actions::new();
    for (id, title, group) in [("open", "Open", "File"), ("copy", "Copy", "Edit"), ("save", "Save", "File")] {
        actions.register(Action::new(id, title).in_group(group)).unwrap();
    }
    actions.register(Action::new("about", "About")).unwrap();
    assert_eq!(actions.groups(), ["File", "Edit"], "an action without a group adds none");
    let file: Vec<_> = actions.iter().filter(|a| a.group() == Some("File")).map(|a| a.id()).collect();
    assert_eq!(file, ["open", "save"]);
}

#[test]
fn an_os_with_shortcuts_of_its_own_uses_them_instead_of_the_common_ones() {
    let mut actions = Actions::new();
    let redo = Action::new("redo", "Redo").with_shortcuts(&["mod+shift+z", "mod+y"]).with_shortcuts_on(Os::MacOs, &["mod+shift+z"]);
    actions.register(redo.with_shortcuts_on(Os::Linux, &[])).unwrap();
    assert_eq!(text(&actions, "redo", Os::Windows), ["mod+shift+z", "mod+y"], "the common ones");
    assert_eq!(text(&actions, "redo", Os::MacOs), ["mod+shift+z"], "its own");
    assert!(text(&actions, "redo", Os::Linux).is_empty(), "an empty list takes the common ones away");
}

#[test]
fn a_shortcut_that_cannot_be_read_refuses_its_action() {
    for action in [Action::new("save", "Save").with_shortcuts(&["mod+s", "mod+sv"]), Action::new("save", "Save").with_shortcuts_on(Os::Linux, &["mod+sv"])] {
        let mut actions = Actions::new();
        let error = actions.register(action).expect_err("`sv` is no key");
        assert_eq!(error.to_string(), "action `save`: can't read the shortcut `mod+sv`: there is no key `sv`");
        assert!(actions.get("save").is_none());
    }
}

/// The saved keymap of a user has one line for each change, with the id in it.
#[test]
fn an_id_that_a_saved_keymap_cant_hold_is_refused() {
    for id in ["", "file\nsave", "file.save\r"] {
        assert_eq!(Actions::new().register(Action::new(id, "Save")), Err(ActionError::InvalidId(id.into())));
    }
}
