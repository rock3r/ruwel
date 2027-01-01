//! How a test says which element it means, and what it gets.
use crate::Ui;
use rune::ElementInfo;
use ruwel::{field_keys::is_input, layout_lint::glob};
use serde_json::Value;

/// Which element a test means. A string is a key, and `(x, y)` is a point of the window.
#[derive(Clone, Debug)]
pub struct Find { by: By, inside: Option<String> }

#[derive(Clone, Debug)]
enum By { Key(String), Role(String, String), Text(String), Point(f32, f32) }

/// The element with this key (`El::key`). `*` stands for any characters: `key("row_*")`.
pub fn key(key: impl Into<String>) -> Find { Find { by: By::Key(key.into()), inside: None } }

/// The element with this role and this name, as a screen reader gets them: `role("button", "Save")`. The role is an ARIA
/// role, such as `checkbox`, or a name that [`crate::Ui::tree`] shows, such as `check-box`.
pub fn role(role: impl Into<String>, name: impl Into<String>) -> Find { Find { by: By::Role(role.into(), name.into()), inside: None } }

/// The element that shows exactly this text.
pub fn text(text: impl Into<String>) -> Find { Find { by: By::Text(text.into()), inside: None } }

impl Find {
    /// Only inside the element with this key: `role("button", "OK").inside("settings")`.
    pub fn inside(mut self, key: impl Into<String>) -> Self { self.inside = Some(key.into()); self }
}

impl From<&str> for Find { fn from(k: &str) -> Self { key(k) } }
impl From<String> for Find { fn from(k: String) -> Self { key(k) } }
impl From<&String> for Find { fn from(k: &String) -> Self { key(k) } }
impl From<(f32, f32)> for Find { fn from((x, y): (f32, f32)) -> Self { Self { by: By::Point(x, y), inside: None } } }

impl std::fmt::Display for Find {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.by {
            By::Key(key) => write!(f, "key {key:?}")?,
            By::Role(role, name) => write!(f, "role {role:?} and name {name:?}")?,
            By::Text(text) => write!(f, "text {text:?}")?,
            By::Point(x, y) => write!(f, "point ({x}, {y})")?,
        }
        self.inside.as_ref().map_or(Ok(()), |key| write!(f, ", inside {key:?}"))
    }
}

/// An element as it was when the test asked for it. A string is empty when the element has no such thing.
#[derive(Clone, Debug)]
pub struct Element {
    pub key: String,
    /// The role that a screen reader gets, such as `button`, `check-box` or `menu-item`.
    pub role: String,
    /// The name that a screen reader says.
    pub name: String,
    /// The text that the element itself shows. A button has its text in an element of its own.
    pub text: String,
    /// The value that a screen reader says, such as the text in a text field, or `40` for a progress bar at 40%.
    pub value: String,
    /// `[x, y, width, height]` in points, from the top left corner of the window. A popup can reach out of it.
    pub bounds: [f32; 4],
    /// All that Rune knows of the element, such as its colours.
    pub info: ElementInfo,
    states: Vec<String>,
}

const STATES: [&str; 14] = ["enabled", "disabled", "focused", "checked", "unchecked", "mixed", "expanded", "collapsed", "selected", "unselected", "busy", "read-only", "invalid", "modal"];

impl Element {
    /// Whether the element is in this state: `enabled`, `disabled`, `focused`, `checked`, `unchecked`, `mixed`,
    /// `expanded`, `collapsed`, `selected`, `unselected`, `busy`, `read-only`, `invalid` or `modal`.
    #[track_caller]
    pub fn is(&self, state: &str) -> bool {
        assert!(STATES.contains(&state), "there is no state {state:?}, only {}", STATES.join(", "));
        match state {
            "enabled" => !self.is("disabled"),
            // A text field's input says it, and `info` is the box around it.
            "disabled" => self.info.disabled || self.states.iter().any(|s| s == state),
            "focused" => self.info.focused,
            _ => self.states.iter().any(|s| s == state),
        }
    }
}

pub(crate) fn all<S: 'static>(ui: &Ui<S>, find: &Find) -> Vec<ElementInfo> {
    let elements = crate::live(ui);
    let around: Option<Vec<String>> = find.inside.as_ref().map(|key| elements.iter().filter(|e| e.key.as_ref() == Some(key)).map(|e| format!("{}/", e.path)).collect());
    let found = match &find.by {
        By::Key(key) => elements.into_iter().filter(|e| e.key.as_ref().is_some_and(|k| glob(key, k))).collect(),
        By::Text(text) => elements.into_iter().filter(|e| e.text.as_ref() == Some(text)).collect(),
        By::Role(role, name) => crate::popups::all_by_role(&ui.rt, role, name),
        By::Point(..) => Vec::new(),
    };
    found.into_iter().filter(|e| around.as_ref().is_none_or(|around| around.iter().any(|path| e.path.starts_with(path)))).collect()
}

pub(crate) fn one<S: 'static>(ui: &Ui<S>, find: &Find) -> Result<ElementInfo, String> {
    let mut found = all(ui, find);
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!("no element has {find}. {}", there(ui, find))),
        n => Err(format!("{n} elements have {find}. Use a key, or `inside`:\n  {}", found.iter().map(describe).collect::<Vec<_>>().join("\n  "))),
    }
}

/// What the test could have meant.
fn there<S: 'static>(ui: &Ui<S>, find: &Find) -> String {
    const MOST: usize = 80;
    if let Some(key) = &find.inside && all(ui, &crate::key(key.clone())).is_empty() { return format!("There is no {key:?} to look inside") }
    let mut what: Vec<String> = match &find.by {
        By::Key(_) => crate::live(ui).into_iter().filter_map(|e| e.key).collect(),
        By::Text(_) => crate::live(ui).into_iter().filter_map(|e| e.text).map(|text| format!("{text:?}")).collect(),
        By::Role(..) => nodes(&ui.accessibility()).iter().filter(|n| !string(n, "name").is_empty()).map(|n| format!("{} {:?}", string(n, "role"), string(n, "name"))).collect(),
        By::Point(..) => return "A point is only for the pointer".to_owned(),
    };
    let left_out = what.len().saturating_sub(MOST);
    what.truncate(MOST);
    if left_out > 0 { what.push(format!("and {left_out} more")) }
    if what.is_empty() { "The window has none at all".to_owned() } else { format!("There are:\n  {}", what.join("\n  ")) }
}

/// Where a click on the element goes: the middle of the part that is in view.
pub(crate) fn point<S: 'static>(ui: &Ui<S>, find: &Find) -> Result<(f32, f32), String> {
    if let By::Point(x, y) = find.by { return Ok((x, y)) }
    let e = one(ui, find)?;
    let [x, y, w, h] = e.visible;
    let at = (x + w / 2.0, y + h / 2.0);
    if w <= 0.0 || h <= 0.0 || !crate::on_screen(&ui.rt, at) {
        return Err(format!("the pointer can't get to the element with {find}, because it is out of view: {}. Scroll to it first, or open a larger window", describe(&e)));
    }
    Ok(at)
}

pub(crate) fn describe(e: &ElementInfo) -> String {
    let [x, y, w, h] = e.rect;
    let named = |what: &str, value: &Option<String>| value.as_ref().map(|v| format!(" {what} {v:?}")).unwrap_or_default();
    format!("{}{}{}{} at [{x:.1}, {y:.1}, {w:.1}, {h:.1}], path {}", e.role, named("key", &e.key), named("name", &e.accessible_name), named("text", &e.text), e.path)
}

pub(crate) fn element<S: 'static>(ui: &Ui<S>, info: ElementInfo) -> Element {
    let tree = ui.accessibility_around(&info.path);
    // The tree has no paths, so an element's node is the one with its key and its place. A text field's node is its
    // input, which has the key there of the box around it: a test can ask for the box, by its key, or for the input, by its role.
    let node = nodes(&tree).into_iter().find(|n| {
        let place: Vec<f64> = n["bounds"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let at = |rect: [f32; 4]| place.len() == 4 && rect.iter().zip(&place).all(|(a, b)| (f64::from(*a) - b).abs() < 0.11);
        // A scroll viewport can cut a node's place to the part that is in view, and take it away when none is (`El::a11y_clip`).
        let same = at(info.rect) || info.key.is_some() && (place.is_empty() || at(info.visible));
        let (input, key) = (is_input(string(n, "role")), n["key"].as_str());
        // A text area's input is higher than its box when it scrolls, so the key alone says that it is the field's.
        same && (key == info.key.as_deref() || input && info.role == "textbox") || input && key.is_some() && key == info.key.as_deref()
    });
    let of = |field: &str| node.map(|n| string(n, field).to_owned()).unwrap_or_default();
    let or = |text: String, other: &str| if text.is_empty() { other.to_owned() } else { text };
    Element {
        key: info.key.clone().unwrap_or_default(),
        role: or(of("role"), info.role),
        name: or(of("name"), info.accessible_name.as_deref().unwrap_or_default()),
        text: info.text.clone().unwrap_or_default(),
        // A bar or a slider has a number, with the lowest and the highest one: `[now, from, to, step]`.
        value: or(of("value"), &node.and_then(|n| n["range"][0].as_f64()).map(|now| now.to_string()).unwrap_or_default()),
        bounds: info.rect,
        states: node.map(states).unwrap_or_default().into_iter().map(str::to_owned).collect(),
        info,
    }
}

pub(crate) fn string<'a>(node: &'a Value, field: &str) -> &'a str { node[field].as_str().unwrap_or_default() }
pub(crate) fn children(node: &Value) -> impl Iterator<Item = &Value> { node["children"].as_array().into_iter().flatten() }
pub(crate) fn states(node: &Value) -> Vec<&str> { node["states"].as_array().into_iter().flatten().filter_map(Value::as_str).collect() }

/// The nodes of the accessibility tree, from the top.
fn nodes(tree: &Value) -> Vec<&Value> {
    let mut all = vec![tree];
    for child in children(tree) { all.extend(nodes(child)) }
    all
}
