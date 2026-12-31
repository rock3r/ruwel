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
///
/// The tree has no paths, so the input's node is the one at its place. A scroll viewport cuts the place of a node to the part in
/// view, and takes it away when none is (`El::a11y_clip`). Then the node is the one with the same number among the inputs.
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
    let mut inputs_there = 0;
    walk(tree, &mut |node| inputs_there += usize::from(node["role"].as_str().is_some_and(is_input)));
    let textboxes: Vec<&str> = elements.iter().filter(|e| e.role == "textbox").map(|e| e.path).collect();
    let same_order = textboxes.len() == inputs_there;
    let mut given = Vec::new();
    for (key, found) in inputs {
        let [(field, input)] = found[..] else { continue };
        if there.contains(key) { continue }
        let number = textboxes.iter().position(|path| *path == input.path).filter(|_| same_order);
        // The input's node: at its place, or, with `by_number`, the one with its number whose place is a part of it.
        let mut find = |by_number: bool, give: bool| {
            let (mut n, mut found) = (0, 0);
            walk(tree, &mut |node| {
                if !node["role"].as_str().is_some_and(is_input) { return }
                let (at, [x, y, w, h]) = (rect(&node["bounds"]), input.rect);
                let is_it = if by_number {
                    Some(n) == number && at.is_none_or(|[l, t, r, b]| l > x - 0.11 && t > y - 0.11 && l + r < x + w + 0.11 && t + b < y + h + 0.11)
                } else {
                    at.is_some_and(|at| at.iter().zip(input.rect).all(|(a, b)| (a - b).abs() < 0.11))
                };
                n += 1;
                if !is_it || !node["key"].is_null() { return }
                found += 1;
                if give { node["key"] = key.into() }
            });
            found
        };
        let Some(by_number) = [false, true].into_iter().find(|by_number| find(*by_number, false) == 1) else { continue };
        find(by_number, true);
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A field that a scroll viewport cuts, and one out of view, have their keys too, each on its own input.
    #[test]
    fn fields_that_are_not_all_in_view_have_their_keys() {
        let part = |path, key, role, y| Part { path, key, role, rect: [0.0, y, 80.0, 20.0] };
        let elements = [
            part("a", Some("a"), "none", 0.0), part("a/0", None, "textbox", 0.0),
            part("b", Some("b"), "none", 30.0), part("b/0", None, "textbox", 30.0),
            part("c", Some("c"), "none", 60.0), part("c/0", None, "textbox", 60.0),
        ];
        let input = |bounds: Value| json!({"role": "text-input", "bounds": bounds});
        let keys = |second: Value, elements: &[Part]| {
            let mut tree = json!({"role": "window", "children": [input(json!([0.0, 0.0, 80.0, 20.0])), input(second), input(Value::Null)]});
            give_fields_their_keys(&mut tree, elements);
            tree["children"].as_array().unwrap().iter().map(|n| n["key"].as_str().unwrap_or("").to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(keys(json!([0.0, 30.0, 80.0, 5.0]), &elements), ["a", "b", "c"]);
        assert_eq!(keys(json!([0.0, 90.0, 80.0, 5.0]), &elements), ["a", "", "c"], "an input that is not at its place gets no key");
        // The tree leaves an input out: only the place tells which one is there.
        assert_eq!(keys(json!([0.0, 30.0, 80.0, 5.0]), &elements[..4]), ["a", "", ""]);
    }
}
