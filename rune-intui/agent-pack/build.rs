//! Writes the Rust examples of the agent pack's Markdown files as one Rust file, which the tests compile and run.
//!
//! Each file becomes a module. Its first word tells what a block is:
//! - `use`, with a `fn main` further down: a whole program, in a module of its own, with its tests;
//! - `use`: what the later examples of the file import;
//! - `fn`, `const` or `impl`, without a line `// State:` above: items next to the examples;
//! - anything else: an example, which becomes a function. Each `// State: name: Type = value` line in it becomes a field
//!   of the state that all examples of the file share.
use std::{collections::BTreeMap, env, fs, path::Path};

/// What the state has besides the fields of the examples.
const STATE: &str = "
#[derive(Default)] pub struct Wiring { scrolls: Scrolls, text_menu: TextMenuState<App> }
impl HasIx for App { fn ix(&self) -> &Ix { &self.ix } fn ix_mut(&mut self) -> &mut Ix { &mut self.ix } }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.wiring.scrolls } }
impl HasTextMenu for App {
    fn text_menu(&self) -> &TextMenuState<App> { &self.wiring.text_menu }
    fn text_menu_mut(&mut self) -> &mut TextMenuState<App> { &mut self.wiring.text_menu }
}
";

fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../plugins/ruwel/skills/ruwel/references");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.extension().is_some_and(|e| e == "md")).collect();
    files.sort();
    let out: String = files.iter().map(|file| module(&file.file_stem().unwrap().to_string_lossy().replace('-', "_"), &fs::read_to_string(file).unwrap())).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("examples.rs"), out).unwrap();
}

fn module(name: &str, markdown: &str) -> String {
    let (mut programs, mut items, mut table) = (String::new(), String::new(), String::new());
    let mut state = BTreeMap::new();
    for (line, code) in blocks(markdown) {
        let first = code.lines().find(|line| !line.starts_with("//")).unwrap_or_default().split(' ').next().unwrap_or_default();
        match first {
            "use" if code.contains("\nfn main") => programs += &format!("#[allow(dead_code)] mod {name}_line_{line} {{\n{code}}}\n"),
            "use" => items += &code,
            "fn" | "const" | "impl" if !code.starts_with("// State: ") => items += &code,
            _ => {
                for field in code.lines().filter_map(|line| line.strip_prefix("// State: ")) {
                    let (field, value) = field.split_once(" = ").unwrap_or_else(|| panic!("{name}.md, line {line}: a state has no value"));
                    let (field, kind) = field.split_once(": ").unwrap_or_else(|| panic!("{name}.md, line {line}: a state has no type"));
                    let old = state.insert(field.to_owned(), (kind.to_owned(), value.to_owned()));
                    assert!(old.is_none(), "{name}.md, line {line}: another example has the state `{field}` too");
                }
                items += &format!("fn line_{line}(s: &App, cx: &mut Cx<App>, t: &Theme, icons: &Icons, scale: f32) -> Vec<El> {{ let _ = (&s, &cx, t, icons, scale); Els::els({{\n{code}}}) }}\n");
                table += &format!("(\"{name}.md, line {line}\", line_{line}), ");
            }
        }
    }
    if items.is_empty() { return programs }
    let fields: String = state.iter().map(|(field, (kind, _))| format!("{field}: {kind}, ")).collect();
    let values: String = state.iter().map(|(field, (_, value))| format!("{field}: {value}, ")).collect();
    format!("{programs}#[allow(unused_imports, dead_code)] mod {name} {{\nuse super::prelude::*;\n{items}{STATE}
pub struct App {{ ix: Ix, wiring: Wiring, {fields} }}
impl Default for App {{ fn default() -> Self {{ App {{ ix: Ix::tracking_activation(), wiring: Wiring::default(), {values} }} }} }}
type Example = fn(&App, &mut Cx<App>, &Theme, &Icons, f32) -> Vec<El>;
const EXAMPLES: &[(&str, Example)] = &[{table}];
super::open_each!(App, EXAMPLES);
}}\n")
}

/// The `rust` blocks, each with the line of its first line.
fn blocks(markdown: &str) -> Vec<(usize, String)> {
    let mut lines = markdown.lines().enumerate();
    let mut blocks = Vec::new();
    while let Some((i, line)) = lines.next() {
        if line == "```rust" { blocks.push((i + 2, lines.by_ref().map(|(_, line)| line).take_while(|line| *line != "```").map(|line| format!("{line}\n")).collect())) }
    }
    blocks
}
