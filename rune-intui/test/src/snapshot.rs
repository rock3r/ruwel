//! The accessibility tree as text, and its comparison with a file.
use crate::find::{children, states, string};
use rune::Runtime;
use ruwel::AccessibilityValue;
use serde_json::Value;
use std::path::Path;

pub(crate) fn tree<S: 'static>(rt: &Runtime<S>) -> String {
    let mut out = String::new();
    write(&rt.accessibility_value(), 0, &mut out);
    out
}

/// Without what changes when nothing that a user notices does: places and ids. Rune leaves out boxes that only hold others.
fn write(node: &Value, depth: usize, out: &mut String) {
    let (role, name) = (string(node, "role"), string(node, "name"));
    let mut line = format!("{}{role}", "  ".repeat(depth));
    if !name.is_empty() { line += &format!(" {name:?}") }
    for field in ["key", "value", "description", "placeholder"] {
        if !string(node, field).is_empty() { line += &format!(" {field}={:?}", string(node, field)) }
    }
    // The place for announcements is always there, and empty most of the time.
    if line.trim_start() == "status" { return }
    // Whether an element cuts what is in it is a matter of the layout.
    let states: Vec<_> = states(node).into_iter().filter(|state| *state != "clips").collect();
    if !states.is_empty() { line += &format!(" [{}]", states.join(", ")) }
    out.push_str(&line);
    out.push('\n');
    for child in children(node) { write(child, depth + 1, out) }
}

/// Compares `tree` with the file, or writes the file.
pub(crate) fn check(file: &Path, tree: &str, update: bool) -> Result<(), String> {
    let cannot = |e: std::io::Error| format!("{}: {e}", file.display());
    if update {
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(cannot)?;
        return std::fs::write(file, tree).map_err(cannot);
    }
    let how = "To write it, run the tests with RUWEL_UPDATE_SNAPSHOTS=1, and read the change before you commit it";
    let expected = match std::fs::read_to_string(file) {
        // Git on Windows can change the ends of the lines.
        Ok(text) => text.replace("\r\n", "\n"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("there is no snapshot {}. {how}. The window has:\n{tree}", file.display())),
        Err(e) => return Err(cannot(e)),
    };
    if expected == tree { return Ok(()) }
    Err(format!("the window differs from {} (- the file, + the window). {how}.\n{}", file.display(), diff(&expected, tree)))
}

/// The lines of both, each one with a mark when only one of them has it.
fn diff(old: &str, new: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    // The most lines in common from each place to the end.
    let mut common = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, String::new());
    while i < old.len() || j < new.len() {
        let (mark, line) = if i < old.len() && j < new.len() && old[i] == new[j] {
            (i, j) = (i + 1, j + 1);
            (' ', old[i - 1])
        } else if i < old.len() && (j == new.len() || common[i + 1][j] >= common[i][j + 1]) {
            i += 1;
            ('-', old[i - 1])
        } else {
            j += 1;
            ('+', new[j - 1])
        };
        out += &format!("{mark} {line}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_missing_or_differs_is_an_error_until_an_update_writes_it() {
        let folder = std::env::temp_dir().join(format!("ruwel-test-{}", std::process::id()));
        let file = folder.join("snapshots/window.txt");
        let why = check(&file, "window\n", false).unwrap_err();
        assert!(why.contains("there is no snapshot") && why.contains("RUWEL_UPDATE_SNAPSHOTS=1"), "{why}");
        assert!(!file.exists(), "only an update writes");
        check(&file, "window\n  button \"Add\"\n  button \"More\"\n", true).unwrap();
        check(&file, "window\n  button \"Add\"\n  button \"More\"\n", false).unwrap();
        let why = check(&file, "window\n  button \"Add\" [disabled]\n  button \"More\"\n", false).unwrap_err();
        assert!(why.ends_with("  window\n-   button \"Add\"\n+   button \"Add\" [disabled]\n    button \"More\"\n"), "{why}");
        std::fs::write(&file, "window\r\n").unwrap();
        check(&file, "window\n", false).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_diff_keeps_the_lines_in_common() {
        assert_eq!(diff("a\nb\nc\n", "b\nx\nc\nd\n"), "- a\n  b\n+ x\n  c\n+ d\n");
    }
}
