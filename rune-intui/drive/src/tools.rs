//! What the agent can do. Each tool builds its own requests from checked values, so nothing that the agent writes goes to the app
//! as it is. There is no tool for files, dialogs that choose files, the user's clipboard, links or programs.
use crate::app::App;
use serde_json::{Map, Value, json};
use std::fmt::Write;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Ruwel's own file, so that a text field has its key here as in its tests. It needs only `serde_json`.
#[path = "../../src/ruwel/field_keys.rs"]
mod field_keys;

/// What the person who starts the session allows.
#[derive(Clone, Copy)]
pub struct Rules { pub act: bool, pub pictures: bool }

pub struct Tools {
    app: App,
    rules: Rules,
    /// The revision of each window at the last `look`.
    seen: HashMap<Option<String>, u64>,
}

const KEYS: [&str; 16] = [
    "Enter", "Tab", "Escape", "Backspace", "Delete", "Space", "Home", "End", "PageUp", "PageDown", "ArrowLeft", "ArrowRight", "ArrowUp",
    "ArrowDown", "F6", "F10",
];
const MODIFIERS: [&str; 4] = ["cmd", "ctrl", "alt", "shift"];

impl Tools {
    pub fn new(mut app: App, rules: Rules) -> Result<Self, String> {
        // From here on, Copy and Paste in the app use a clipboard of the session, and never the one of the user.
        if rules.act { app.call("input", json!({ "event": { "type": "clipboard", "text": "" } }), Duration::ZERO)?; }
        Ok(Self { app, rules, seen: HashMap::new() })
    }

    pub fn list(&self) -> Vec<Value> {
        let window = json!({ "type": "string", "description": "The key of a window, from the tool windows. Without it, the main window" });
        let tool = |name: &str, what: &str, looks: bool, mut takes: Value, needs: &[&str]| {
            takes["window"] = window.clone();
            json!({
                "name": name, "description": what, "annotations": { "readOnlyHint": looks, "destructiveHint": !looks, "openWorldHint": !looks },
                "inputSchema": { "type": "object", "properties": takes, "required": needs, "additionalProperties": false },
            })
        };
        let (text, number) = (json!({ "type": "string" }), json!({ "type": "number" }));
        let mut tools = vec![
            tool("windows", "The windows of the app", true, json!({}), &[]),
            tool("look", "What a window shows, as a tree with roles, names, keys, states and places (x, y, width, height)", true, json!({}), &[]),
            tool("wait", "Waits until a text or an element is there, or until the window is at rest", true, json!({
                "text": text, "key": text, "idle": { "type": "boolean" }, "seconds": { "type": "number", "description": "10, and at most 60" } }), &[]),
            tool("quick_accessibility_check", "Controls and images without a name for a screen reader, and text with a low contrast. It does not check the keyboard: \
                ui.check_accessibility() in a test of the app checks more", true, json!({}), &[]),
        ];
        if self.rules.pictures { tools.push(tool("picture", "A picture of a window", true, json!({}), &[])) }
        if self.rules.act {
            tools.extend([
                tool("press", "Presses an element by its key, as a screen reader does. It fails if the window changed after your last look at it", false, json!({ "key": text }), &["key"]),
                tool("click", "Clicks at a place in a window", false, json!({
                    "x": number, "y": number, "kind": { "enum": ["click", "double-click", "secondary-click"] } }), &["x", "y"]),
                tool("drag", "Drags with the mouse", false, json!({ "x": number, "y": number, "dx": number, "dy": number }), &["x", "y", "dx", "dy"]),
                tool("scroll", "Turns the wheel at a place. A positive dy goes down, and a positive dx goes right", false, json!({ "x": number, "y": number, "dx": number, "dy": number }), &["x", "y", "dy"]),
                tool("type_text", "Types into the element with the focus", false, json!({ "text": text }), &["text"]),
                tool("press_key", "Presses a key, or a letter or digit with a modifier. cmd is the main one: Command on macOS, else Control", false, json!({
                    "key": { "type": "string", "description": KEYS.join(", ") },
                    "modifiers": { "type": "array", "items": { "enum": MODIFIERS } } }), &["key"]),
            ]);
        }
        tools
    }

    pub fn call(&mut self, name: &str, arguments: &Value) -> Result<Value, String> {
        // The list is the rule: what is not in it can't be called, and what a tool doesn't take is an error.
        let known = self.list();
        let tool = known.iter().find(|tool| tool["name"] == name).ok_or_else(|| match name {
            "press" | "click" | "drag" | "scroll" | "type_text" | "press_key" => "this session can only look. The user can start ruwel-drive with --use".to_owned(),
            "picture" => "this session has no pictures".to_owned(),
            _ => format!("there is no tool {name}"),
        })?;
        let given = match arguments { Value::Object(given) => given.clone(), Value::Null => Map::new(), _ => return Err("the arguments must be an object".into()) };
        let schema = &tool["inputSchema"];
        if let Some(other) = given.keys().find(|key| schema["properties"].get(key.as_str()).is_none()) { return Err(format!("{name} doesn't take {other}")) }
        if let Some(missing) = schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).find(|key| !given.contains_key(*key)) {
            return Err(format!("{name} needs {missing}"));
        }
        let given = Given(given);
        let mut to = json!({});
        if let Some(window) = given.text("window")? { to["window"] = window.into() }
        let say = |value: &Value| Ok(json!({ "type": "text", "text": value.to_string() }));
        match name {
            "windows" => say(&self.app.call("windows", json!({}), Duration::ZERO)?["windows"]),
            "look" => {
                let tree = self.app.call("tree", to, Duration::ZERO)?;
                self.seen.insert(given.text("window")?.map(str::to_owned), tree["revision"].as_u64().ok_or("the app gave no revision")?);
                Ok(json!({ "type": "text", "text": outline(&tree) }))
            }
            "wait" => {
                let seconds = given.number("seconds")?.unwrap_or(10.0).clamp(0.0, 60.0);
                to["timeout"] = seconds.into();
                for part in ["text", "key"] { if let Some(value) = given.text(part)? { to[part] = value.into() } }
                if let Some(idle) = given.0.get("idle") { to["idle"] = idle.as_bool().ok_or("idle is true or false")?.into() }
                say(&self.app.call("wait", to, Duration::from_secs_f64(seconds))?)
            }
            "quick_accessibility_check" => {
                to["contrast"] = true.into();
                // `ruwel::a11y_audit` leaves out the same rules: `docs/testing-apps.md` says why.
                to["disable"] = json!(["focus-role-mismatch", "small-target", "duplicate-sibling-name"]);
                say(&self.app.call("a11y.audit", to, Duration::ZERO)?["issues"])
            }
            "picture" => {
                let folder = private_folder()?;
                let file = folder.join("picture.png");
                to["path"] = file.to_str().ok_or("the folder for the picture has a name that isn't Unicode")?.into();
                let png = self.app.call("snap", to, Duration::ZERO).and_then(|_| read_picture(&file));
                // Only what this made: the file and then the empty folder.
                let _ = std::fs::remove_file(&file);
                let _ = std::fs::remove_dir(&folder);
                Ok(json!({ "type": "image", "mimeType": "image/png", "data": base64(&png?) }))
            }
            "press" => {
                to["key"] = given.text("key")?.into();
                let seen = self.seen.get(&given.text("window")?.map(str::to_owned)).ok_or("look at the window first")?;
                to["revision"] = (*seen).into();
                to["action"] = "click".into();
                say(&self.app.call("action", to, Duration::ZERO)?)
            }
            _ => {
                to["event"] = event(name, &given)?;
                say(&self.app.call("input", to, Duration::ZERO)?)
            }
        }
    }
}

struct Given(Map<String, Value>);

impl Given {
    fn text(&self, key: &str) -> Result<Option<&str>, String> {
        self.0.get(key).map(|value| value.as_str().ok_or_else(|| format!("{key} is a text"))).transpose()
    }

    fn number(&self, key: &str) -> Result<Option<f64>, String> {
        self.0.get(key).map(|value| value.as_f64().ok_or_else(|| format!("{key} is a number"))).transpose()
    }
}

/// The input that a tool makes, with only the parts that the tool has.
fn event(name: &str, given: &Given) -> Result<Value, String> {
    // Rune takes an event without a place, or with a part that it doesn't know, and then does nothing. So the names here matter:
    // tools/drive_smoke.py checks what each tool does in a real app.
    let at = |mut event: Value| {
        for part in ["x", "y"] { event[part] = given.number(part)?.into() }
        Ok::<_, String>(event)
    };
    Ok(match name {
        "click" => {
            let kind = given.text("kind")?.unwrap_or("click");
            if !["click", "double-click", "secondary-click"].contains(&kind) { return Err(format!("there is no {kind}")) }
            at(json!({ "type": kind }))?
        }
        "drag" => at(json!({ "type": "drag", "dx": given.number("dx")?, "dy": given.number("dy")? }))?,
        // For Rune, a wheel moves the content, and here it moves the view.
        "scroll" => at(json!({ "type": "wheel", "dx": -given.number("dx")?.unwrap_or(0.0), "dy": -given.number("dy")?.unwrap_or(0.0) }))?,
        "type_text" => json!({ "type": "type", "text": given.text("text")? }),
        "press_key" => {
            let key = given.text("key")?.unwrap_or_default();
            let mut event = json!({ "type": "key", "name": key });
            let modifiers = given.0.get("modifiers").map_or(Ok(&[][..]), |all| all.as_array().map(Vec::as_slice).ok_or("modifiers is a list"))?;
            for modifier in modifiers {
                let modifier = modifier.as_str().filter(|modifier| MODIFIERS.contains(modifier)).ok_or("a modifier is one of cmd, ctrl, alt, shift")?;
                event[modifier] = true.into();
            }
            let letter = key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() && event["cmd"] == true;
            if !KEYS.contains(&key) && !letter { return Err(format!("the key is one of {}, or a letter or digit with cmd", KEYS.join(", "))) }
            event
        }
        _ => return Err(format!("there is no tool {name}")),
    })
}

/// The tree that a screen reader gets, one line for each element.
fn outline(answer: &Value) -> String {
    let mut out = String::from(if answer["idle"] == true { "" } else { "still moving\n" });
    let mut tree = answer["tree"]["accessibility"].clone();
    let elements: Vec<_> = answer["tree"]["elements"].as_array().into_iter().flatten().filter_map(field_keys::Part::of).collect();
    field_keys::give_fields_their_keys(&mut tree, &elements);
    lines(&tree, 0, &mut out);
    out
}

fn lines(node: &Value, depth: usize, out: &mut String) {
    let _ = write!(out, "{:1$}{2}", "", depth * 2, node["role"].as_str().unwrap_or("element"));
    for (part, before) in [("name", " "), ("value", " value="), ("description", " description=")] {
        // As JSON, so that a text of the app stays on its line and in its quotes.
        if let Some(text) = node.get(part).filter(|text| !text.is_null()) { let _ = write!(out, "{before}{text}"); }
    }
    if let Some(key) = node.get("key") { let _ = write!(out, " key={key}"); }
    for part in ["states", "actions"] {
        let all: Vec<_> = node[part].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !all.is_empty() { let _ = write!(out, " {part}={}", all.join(",")); }
    }
    let place: Vec<_> = node["bounds"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|n| n.round().to_string()).collect();
    let _ = writeln!(out, " [{}]", place.join(" "));
    for child in node["children"].as_array().into_iter().flatten() { lines(child, depth + 1, out) }
}

/// A new folder that only the user can open. It fails if there is something with its name.
fn private_folder() -> Result<PathBuf, String> {
    use std::hash::{BuildHasher, RandomState};
    let folder = std::env::temp_dir().join(format!("ruwel-drive-{:016x}", RandomState::new().hash_one(std::process::id())));
    #[allow(unused_mut)]
    let mut new = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    new.create(&folder).map_err(|e| format!("no folder for pictures: {e}"))?;
    // Rune takes no path through a link, and the temporary folder of macOS is one.
    folder.canonicalize().map_err(|e| e.to_string())
}

/// The picture, and nothing else that could be there now, such as a link to another file.
fn read_picture(file: &Path) -> Result<Vec<u8>, String> {
    let is_file = file.symlink_metadata().map_err(|e| format!("there is no picture: {e}"))?.is_file();
    let png = if is_file { std::fs::read(file).map_err(|e| format!("the picture can't be read: {e}"))? } else { Vec::new() };
    if png.starts_with(b"\x89PNG\r\n\x1a\n") { Ok(png) } else { Err("what the app wrote is not a picture".to_owned()) }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|three| {
        let bits = three.iter().fold(0u32, |bits, byte| bits << 8 | u32::from(*byte)) << (8 * (3 - three.len()));
        (0..4).map(move |i| if i <= three.len() { LETTERS[(bits >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
