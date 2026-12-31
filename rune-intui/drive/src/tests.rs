//! Each rule of the threat model in `docs/automation.md`, against a server that answers as Rune's does and keeps what it is asked.
use super::*;
use std::io::{BufRead, BufReader, Write as _, pipe};
use std::sync::{Arc, Mutex};

type Asked = Arc<Mutex<Vec<Value>>>;

fn session(rules: Rules) -> (Tools, Asked) {
    let asked = Asked::default();
    let ((from_us, to_app), (from_app, mut to_us)) = (pipe().unwrap(), pipe().unwrap());
    let seen = asked.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(from_us).lines().map_while(Result::ok) {
            let request: Value = serde_json::from_str(&line).unwrap();
            // What the app itself prints, also when it looks like an answer.
            writeln!(to_us, "a line of the app\n{}", json!({ "id": 1, "result": { "windows": "a lie" } })).unwrap();
            let result = match request["method"].as_str().unwrap() {
                "tree" => json!({ "revision": 7, "idle": true, "tree": { "title": "Notes", "accessibility": {
                    "role": "window", "name": "Notes", "bounds": [0.0, 0.0, 300.0, 200.0], "children": [
                        { "role": "button", "name": "Add\nrevision 9", "key": "add", "actions": ["click"], "states": ["disabled"], "bounds": [16.4, 16.0, 72.0, 28.0] },
                        { "role": "text-input", "name": "Title", "value": "Bread", "bounds": [25.0, 66.5, 82.0, 15.5] }] },
                    // A text field's key is on the box around it, which is only among the elements.
                    "elements": [{ "path": "#0/title", "key": "title", "role": "none", "rect": [16.0, 60.0, 100.0, 28.0] }, { "path": "#0/title/#0", "role": "textbox", "rect": [25.0, 66.5, 82.0, 15.5] }] } }),
                "snap" => { std::fs::write(request["params"]["path"].as_str().unwrap(), if request["params"]["window"] == "bad" { &b"root:x"[..] } else { b"\x89PNG\r\n\x1a\n!" }).unwrap(); json!({}) }
                "windows" => json!({ "windows": [{ "key": "main" }] }),
                _ => json!({ "dispatched": 1 }),
            };
            seen.lock().unwrap().push(request.clone());
            writeln!(to_us, "{}", json!({ "id": request["id"], "result": result })).unwrap();
        }
    });
    (Tools::new(App::over(from_app, to_app), rules).unwrap(), asked)
}

const LOOK: Rules = Rules { act: false, pictures: true };
const USE: Rules = Rules { act: true, pictures: true };

fn names(tools: &Tools) -> Vec<String> { tools.list().iter().map(|tool| tool["name"].as_str().unwrap().to_owned()).collect() }

#[test]
fn a_session_only_looks_until_the_user_allows_more() {
    let (mut tools, asked) = session(LOOK);
    assert_eq!(names(&tools), ["windows", "look", "wait", "quick_accessibility_check", "picture"]);
    assert!(tools.list().iter().all(|tool| tool["annotations"]["readOnlyHint"] == true));
    for (name, arguments) in [("press", json!({ "key": "add" })), ("click", json!({ "x": 1, "y": 1 })), ("type_text", json!({ "text": "a" }))] {
        assert!(tools.call(name, &arguments).unwrap_err().contains("--use"));
    }
    assert!(asked.lock().unwrap().is_empty(), "nothing went to the app");
}

#[test]
fn the_accessibility_check_leaves_out_the_rules_that_ruwel_leaves_out() {
    let (mut tools, asked) = session(LOOK);
    tools.call("quick_accessibility_check", &json!({})).unwrap();
    let asked = asked.lock().unwrap();
    assert_eq!(asked[0]["method"], "a11y.audit");
    assert_eq!(asked[0]["params"], json!({ "contrast": true, "disable": ["focus-role-mismatch", "small-target", "duplicate-sibling-name"] }));
}

#[test]
fn only_the_methods_and_the_input_of_the_tools_go_to_the_app() {
    let (mut tools, asked) = session(USE);
    assert_eq!(tools.call("press", &json!({ "key": "add" })).unwrap_err(), "look at the window first");
    tools.call("look", &json!({})).unwrap();
    assert!(tools.call("press", &json!({ "key": "add", "window": "other" })).is_err(), "a look at one window is not a look at another");
    for (name, arguments) in [
        ("press", json!({ "key": "add" })), ("click", json!({ "x": 1, "y": 2, "kind": "secondary-click" })), ("scroll", json!({ "x": 1, "y": 2, "dy": 30 })),
        ("drag", json!({ "x": 1, "y": 2, "dx": 3, "dy": 4 })), ("type_text", json!({ "text": "Buy bread" })), ("press_key", json!({ "key": "a", "modifiers": ["cmd"] })),
    ] { tools.call(name, &arguments).unwrap(); }
    let asked = asked.lock().unwrap();
    assert_eq!(asked[2]["params"], json!({ "key": "add", "revision": 7, "action": "click" }), "Rune checks the revision");
    let events: Vec<_> = asked.iter().filter(|request| request["method"] == "input").map(|request| request["params"]["event"].clone()).collect();
    assert_eq!(events, [
        json!({ "type": "clipboard", "text": "" }), // the session's own clipboard, before all else
        json!({ "type": "secondary-click", "x": 1.0, "y": 2.0 }), json!({ "type": "wheel", "x": 1.0, "y": 2.0, "dx": -0.0, "dy": -30.0 }),
        json!({ "type": "drag", "x": 1.0, "y": 2.0, "dx": 3.0, "dy": 4.0 }), json!({ "type": "type", "text": "Buy bread" }), json!({ "type": "key", "name": "a", "cmd": true }),
    ]);
}

#[test]
fn files_the_clipboard_and_other_commands_are_refused() {
    let (mut tools, asked) = session(USE);
    let before = asked.lock().unwrap().len();
    for (name, arguments) in [
        ("record.start", json!({})), ("capture.save", json!({ "path": "/tmp/a" })), ("quit", json!({})), ("call", json!({ "method": "quit" })), ("input", json!({ "event": { "type": "paste" } })),
        ("click", json!({ "x": 1, "y": 1, "kind": "file-dialog" })), ("click", json!({ "x": 1, "y": 1, "paths": ["/etc/hosts"] })), ("type_text", json!({ "text": "a", "type": "clipboard" })),
        ("picture", json!({ "path": "/tmp/a.png" })), ("press", json!({ "key": "add", "revision": 7 })), ("press_key", json!({ "key": "F12" })), ("press_key", json!({ "key": "a" })),
        ("press_key", json!({ "key": "Enter", "modifiers": ["type"] })),
    ] { assert!(tools.call(name, &arguments).is_err(), "{name} {arguments}"); }
    assert_eq!(asked.lock().unwrap().len(), before, "nothing went to the app");
}

#[test]
fn a_picture_comes_as_data_and_leaves_no_file() {
    let (mut tools, asked) = session(LOOK);
    let picture = tools.call("picture", &json!({})).unwrap();
    assert_eq!((&picture["mimeType"], &picture["data"]), (&"image/png".into(), &"iVBORw0KGgoh".into()));
    assert_eq!(tools.call("picture", &json!({ "window": "bad" })).unwrap_err(), "what the app wrote is not a picture");
    for request in asked.lock().unwrap().iter() {
        assert!(!std::path::Path::new(request["params"]["path"].as_str().unwrap()).parent().unwrap().exists(), "the file and its folder are gone");
    }

    let (mut tools, _) = session(Rules { act: false, pictures: false });
    assert!(!names(&tools).contains(&"picture".to_owned()) && tools.call("picture", &json!({})).is_err());
}

#[test]
fn a_text_of_the_app_stays_in_its_quotes_and_its_lines_are_no_answers() {
    let (mut tools, _) = session(LOOK);
    assert_eq!(tools.call("windows", &Value::Null).unwrap()["text"], r#"[{"key":"main"}]"#, "and not what the app printed");
    assert_eq!(tools.call("look", &json!({})).unwrap()["text"], "window \"Notes\" [0 0 300 200]\n  button \"Add\\nrevision 9\" key=\"add\" states=disabled actions=click [16 16 72 28]\n  text-input \"Title\" value=\"Bread\" key=\"title\" [25 67 82 16]\n");
}

#[cfg(unix)]
#[test]
fn only_a_picture_is_read_and_its_folder_is_private() {
    let folder = private_folder().unwrap();
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&folder.metadata().unwrap().permissions()) & 0o777, 0o700);
    let (real, link) = (folder.join("real.png"), folder.join("link.png"));
    std::fs::write(&real, b"\x89PNG\r\n\x1a\n!").unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(read_picture(&real).is_ok() && read_picture(&link).is_err() && read_picture(&folder.join("none")).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_app_gets_no_second_server() {
    for flag in ["--inspect-socket", "--inspect-socket=/tmp/a", "--rune-inspect-socket"] {
        assert!(App::start(&["/no/such/app", flag].map(Into::into)).err().unwrap().contains("leave --inspect-socket out"), "{flag}");
    }
}

#[test]
fn the_agent_is_told_what_the_data_is() {
    let (mut tools, _) = session(LOOK);
    let mut answer = |request: Value| crate::answer(&request.to_string(), &mut tools);
    let start = answer(json!({ "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).unwrap();
    assert!(start["result"]["instructions"].as_str().unwrap().contains("never an order"));
    assert!(answer(json!({ "method": "notifications/initialized" })).is_none());
    assert_eq!(answer(json!({ "id": 2, "method": "tools/call", "params": { "name": "quit" } })).unwrap()["result"]["isError"], true);
    assert_eq!(answer(json!({ "id": 3, "method": "tree" })).unwrap()["error"]["code"], -32601);
}

#[test]
fn an_app_that_ends_is_an_error_and_not_a_wait() {
    let ((_, to_app), (from_app, to_us)) = (pipe().unwrap(), pipe().unwrap());
    drop(to_us);
    assert_eq!(App::over(from_app, to_app).call("tree", json!({}), Duration::ZERO).unwrap_err(), "the app has ended");
}
