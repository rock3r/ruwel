//! The showcase's menu bar (`ruwel::menu_bar`, #540), picked by a headless script: Rune looks the
//! items up and runs them as the system's menu bar does, on every platform.

use std::path::PathBuf;
use std::process::Command;

/// Runs the showcase, picking `items` one after the other. Gives the name of the page it ends
/// on, or what the run says when it fails.
fn pick(name: &str, items: &[&str]) -> Result<String, String> { run(name, items).map(|tree| selected_page(&tree).expect("a selected page")) }

/// Runs the showcase, picking `items` one after the other. Gives its accessibility tree, or what
/// the run says when it fails.
fn run(name: &str, items: &[&str]) -> Result<serde_json::Value, String> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("menu_bar_{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let (script, tree) = (dir.join("script.json"), dir.join("tree.json"));
    let events: Vec<_> = items.iter().enumerate().map(|(i, item)| serde_json::json!({ "t": 0.2 * (i + 1) as f64, "menu": item })).collect();
    std::fs::write(&script, serde_json::json!({ "events": events }).to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_showcase"))
        .args(["--script", script.to_str().unwrap(), "--tree", tree.to_str().unwrap()]).output().unwrap();
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
    let tree: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&tree).unwrap()).unwrap();
    Ok(tree["accessibility"].clone())
}

/// The number of pages: the navigation's entries, `nav0`, `nav1` and on.
fn pages(node: &serde_json::Value) -> usize {
    let own = usize::from(node["key"].as_str().and_then(|k| k.strip_prefix("nav")).is_some_and(|i| i.parse::<usize>().is_ok()));
    own + node["children"].as_array().into_iter().flatten().map(pages).sum::<usize>()
}

fn selected_page(node: &serde_json::Value) -> Option<String> {
    // A selected tab: Rune reports it as `selected` (and as `checked` before 3c430c61).
    let checked = node["states"].as_array().is_some_and(|s| s.iter().any(|s| s == "selected" || s == "checked"));
    if checked && node["key"].as_str().is_some_and(|k| k.starts_with("nav")) { return node["name"].as_str().map(str::to_owned) }
    node["children"].as_array().into_iter().flatten().find_map(selected_page)
}

#[test]
fn an_item_of_a_menu_and_of_a_submenu_runs() {
    assert_eq!(pick("runs", &["menu_bar_page_3"]).as_deref(), Ok("Links"));
    // The item's action sees the state of its pick, not of the app's start.
    assert_eq!(pick("next", &["menu_bar_page_3", "menu_bar_next", "menu_bar_next"]).as_deref(), Ok("Text fields"));
}

#[test]
fn an_item_follows_the_state() {
    // The last page has no next one, so the item is disabled there.
    let last = format!("menu_bar_page_{}", pages(&run("pages", &[]).unwrap()) - 1);
    let error = pick("disabled", &[&last, "menu_bar_next"]).unwrap_err();
    assert!(error.contains("menu item is disabled: menu_bar_next"), "{error}");
    assert_eq!(pick("enabled", &[&last, "menu_bar_page_0", "menu_bar_next"]).as_deref(), Ok("Checkboxes"));
}
