//! The keys of text fields in an accessibility tree (#980).
//!
//! A field is one node there, the input, and the field's key is on the box around it, which the tree leaves out. So a dump
//! of the tree has no key for the field. This puts it on the input again, for what finds a node by its key.
//!
//! It uses nothing but `serde_json`: `ruwel-drive`, which doesn't build Ruwel, takes this file too.
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// What the rule needs of an element (`rune::ElementInfo`).
pub struct Part<'a> { pub path: &'a str, pub key: Option<&'a str>, pub role: &'a str, pub rect: [f64; 4] }

impl<'a> Part<'a> {
    /// An element of a dump (`elements`).
    pub fn of(element: &'a Value) -> Option<Self> {
        Some(Self { path: element["path"].as_str()?, key: element["key"].as_str(), role: element["role"].as_str()?, rect: rect(&element["rect"])? })
    }
}

/// Whether a node of the tree is an input, of one line or of several.
pub fn is_input(role: &str) -> bool { matches!(role, "text-input" | "multiline-text-input") }

/// Gives each input in `tree` the key of its field. That is the closest key around the input, when its element has no role
/// (`none`), the tree has no node with it, and it is the closest key of no other input. So a panel around two inputs keeps its key
/// to itself. The content of a scrollable container (`presentation`), as in a text area, is passed over.
/// It returns each key that it gave, with the place of the box that has it.
pub fn give_fields_their_keys(tree: &mut Value, elements: &[Part]) -> Vec<(String, [f64; 4])> {
    let keyed: HashMap<&str, &Part> = elements.iter().filter(|e| e.key.is_some()).map(|e| (e.path, e)).collect();
    let mut inputs: HashMap<&str, Vec<(&Part, &Part)>> = HashMap::new();
    for input in elements.iter().filter(|e| e.role == "textbox" && e.key.is_none()) {
        let around = input.path.rmatch_indices('/').filter_map(|(end, _)| keyed.get(&input.path[..end]))
            .find(|e| e.role != "presentation").filter(|e| e.role == "none");
        if let Some(field) = around { inputs.entry(field.key.unwrap_or_default()).or_default().push((field, input)) }
    }
    let mut there = HashSet::new();
    walk(tree, &mut |node| { if let Some(key) = node["key"].as_str() { there.insert(key.to_owned()); } });
    let mut given = Vec::new();
    for (key, found) in inputs {
        let [(field, input)] = found[..] else { continue };
        if there.contains(key) { continue }
        // The tree has no paths, so the input's node is the one at its place.
        let is_it = |node: &Value| node["role"].as_str().is_some_and(is_input) && node["key"].is_null()
            && rect(&node["bounds"]).is_some_and(|at| at.iter().zip(input.rect).all(|(a, b)| (a - b).abs() < 0.11));
        let mut nodes = 0;
        walk(tree, &mut |node| nodes += usize::from(is_it(node)));
        if nodes != 1 { continue }
        walk(tree, &mut |node| if is_it(node) { node["key"] = key.into() });
        given.push((key.to_owned(), field.rect));
    }
    given
}

fn walk(node: &mut Value, see: &mut impl FnMut(&mut Value)) {
    see(node);
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) { for child in children { walk(child, see) } }
}

fn rect(value: &Value) -> Option<[f64; 4]> {
    let all: Vec<f64> = value.as_array()?.iter().filter_map(Value::as_f64).collect();
    all.try_into().ok()
}
