//! Embeds the icons listed in icons.txt from the official IntelliJ Platform icons JAR, and those
//! listed in jewel-icons.txt from Jewel's Int UI standalone JAR (both fetched by setup.sh), so
//! Ruwel has them on every target, the web included. Each icon from icons.txt brings its variant
//! files with it: `_dark`, `@2x` (with its dark spellings), size variants such as `@20x20` and the
//! hand-drawn stroke variant `_stroke`, and the `Selected` variant that Jewel's `Selected` hint reads
//! (with its dark and `@2x` spellings). Jewel's checkbox and radio
//! icons have no variant files; each listed path is embedded as it is. It also generates the
//! `AllIconsKeys` module from the `AllIconsKeys.java` in Jewel's jewel-ui sources JAR.
use std::{env, fs, io::Read, path::{Path, PathBuf}};

const JAR: &str = "../vendor/icons/icons-263.7307.200.jar";
const JEWEL_JAR: &str = "../vendor/jewel/jewel-int-ui-standalone.jar";

/// Drops a leading size variant such as `@20x20` from a file-name suffix.
fn without_size(rest: &str) -> &str {
    let Some(tail) = rest.strip_prefix('@') else { return rest };
    let end = tail.find(|c: char| !(c.is_ascii_digit() || c == 'x')).unwrap_or(tail.len());
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    match tail[..end].split_once('x') {
        Some((w, h)) if digits(w) && digits(h) => &tail[end..],
        _ => rest,
    }
}

/// Whether `name` is `stem.ext` or one of its variant files.
fn is_variant(name: &str, stem: &str, ext: &str) -> bool {
    let Some(rest) = name.strip_prefix(stem).and_then(|r| r.strip_suffix(ext)).and_then(|r| r.strip_suffix('.')) else {
        return false;
    };
    matches!(without_size(rest), "" | "_dark" | "@2x" | "@2x_dark" | "_dark@2x" | "_stroke"
        | "Selected" | "Selected_dark" | "Selected@2x" | "Selected@2x_dark" | "Selected_dark@2x")
}

/// Tells Cargo to run this script again when `path` changes, named by its absolute path. Cargo keeps
/// the paths it was told with the script's fingerprint and runs it again when they differ, so a
/// worktree that shares a `CARGO_TARGET_DIR` with another, whose script ran last with the same
/// relative paths and inputs older than that run, still gets its own icons and keys (#501).
fn watch(path: &str) {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", dir.join(path).display());
}

/// `default`, or the path in the environment variable `var` when it is set and not empty. hot.sh
/// sets RUWEL_ICONS_JAR, RUWEL_JEWEL_JAR and RUWEL_JEWEL_UI_SOURCES, because Rune's hot reload
/// builds a copy of this crate that has no ../vendor beside it.
fn input(var: &str, default: &str) -> String {
    println!("cargo:rerun-if-env-changed={var}");
    let path = env::var(var).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into());
    watch(&path);
    path
}

fn main() {
    let jar = input("RUWEL_ICONS_JAR", JAR);
    let jewel_jar = input("RUWEL_JEWEL_JAR", JEWEL_JAR);
    let jewel_ui_sources = input("RUWEL_JEWEL_UI_SOURCES", JEWEL_UI_SOURCES);
    watch("icons.txt");
    watch("jewel-icons.txt");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut code = String::from("pub static EMBEDDED: &[(&str, &[u8])] = &[\n");
    embed(&jar, "icons.txt", true, &out, &mut code);
    embed(&jewel_jar, "jewel-icons.txt", false, &out, &mut code);
    code += "];\n";
    fs::write(out.join("icons_gen.rs"), code).unwrap();
    fs::write(out.join("keys_gen.rs"), keys(&read_entry(&jewel_ui_sources, ALL_ICONS_KEYS))).unwrap();
    fs::write(out.join("fonts_gen.rs"), fonts(&jewel_jar, &out)).unwrap();
    // The showcase's Got It image, for src/bin/showcase_hot.rs, which compiles the showcase's pages.
    // hot.sh names it, because Rune's hot reload builds a copy of this crate that has no ../assets.
    if env::var_os("CARGO_FEATURE_HOT").is_some() {
        let got_it_image = input("RUWEL_GOT_IT_IMAGE", "../assets/got_it_image.png");
        fs::copy(&got_it_image, out.join("got_it_image.png")).unwrap_or_else(|e| panic!("{got_it_image}: {e}"));
    }
}

/// The Inter faces Jewel's Int UI standalone ships (`fonts/inter/`), which Ruwel draws with so its
/// text has the same advances and kerning as Jewel's (#172). Rune bundles a later Inter that lacks
/// some kerning pairs.
const JEWEL_INTER: &[&str] = &["Regular", "Italic", "Medium", "SemiBold", "SemiBoldItalic", "Bold", "BoldItalic"];
/// The JetBrains Mono faces it ships (`fonts/jetbrains-mono/`), its editor text style's family.
const JEWEL_MONO: &[&str] = &["Regular", "Italic", "SemiBold", "Bold"];

/// Extracts [`JEWEL_INTER`] and [`JEWEL_MONO`] from `jar` into `out` and returns the code that
/// includes them: `JEWEL_INTER`, `JEWEL_MONO`, and `JEWEL_FONTS` with both.
fn fonts(jar: &str, out: &Path) -> String {
    let file = fs::File::open(jar).unwrap_or_else(|e| panic!("{jar}: {e}. Run ./setup.sh first."));
    let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|_| panic!("{jar} is a zip"));
    let mut extract = |dir: &str, prefix: &str, faces: &[&str]| -> Vec<String> {
        faces.iter().map(|face| {
            let path = format!("fonts/{dir}/{prefix}-{face}.ttf");
            let mut bytes = Vec::new();
            archive.by_name(&path).unwrap_or_else(|_| panic!("{path} is not in {jar}")).read_to_end(&mut bytes).unwrap();
            let name = format!("{prefix}-{face}.ttf");
            fs::write(out.join(&name), &bytes).unwrap();
            format!("    include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}\")),\n")
        }).collect()
    };
    let inter = extract("inter", "Inter", JEWEL_INTER);
    let mono = extract("jetbrains-mono", "JetBrainsMono", JEWEL_MONO);
    let list = |name: &str, doc: &str, lines: &[String]| format!("/// {doc}\npub static {name}: &[&[u8]] = &[\n{}];\n", lines.concat());
    list("JEWEL_INTER", "Jewel's Inter faces, extracted from its Int UI standalone JAR at build time.", &inter)
        + &list("JEWEL_MONO", "Jewel's JetBrains Mono faces, extracted from the same JAR.", &mono)
        + &list("JEWEL_FONTS", "Every face Ruwel draws with: Jewel's Inter, then its JetBrains Mono.", &[inter, mono].concat())
}

const JEWEL_UI_SOURCES: &str = "../vendor/jewel/jewel-ui-sources.jar";
const ALL_ICONS_KEYS: &str = "org/jetbrains/jewel/ui/icons/AllIconsKeys.java";

fn read_entry(jar: &str, entry: &str) -> String {
    let file = fs::File::open(jar).unwrap_or_else(|e| panic!("{jar}: {e}. Run ./setup.sh first."));
    let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|_| panic!("{jar} is a zip"));
    let mut s = String::new();
    archive.by_name(entry).unwrap_or_else(|_| panic!("{entry} is not in {jar}")).read_to_string(&mut s).unwrap();
    s
}

/// Rust for Jewel's generated `AllIconsKeys.java`: one module per nested class and one constant per
/// key, with Jewel's names, so `AllIconsKeys.General.Settings` is `AllIconsKeys::General::Settings`.
/// A key's size comment becomes its doc and `@Deprecated` becomes `#[deprecated]`. `ALL` lists every
/// key by its dotted Java name. The file has one declaration per line, which is all this reads; any
/// other line is a format change and fails the build.
fn keys(java: &str) -> String {
    let mut out = String::new();
    let mut all = String::from("/// Every key, by its name in Jewel (`General.Settings`), in the order of `AllIconsKeys.java`.\npub static ALL: &[(&str, super::IconKey)] = &[\n");
    let mut path: Vec<String> = Vec::new();
    let (mut doc, mut deprecated): (Option<String>, Option<String>) = (None, None);
    let mut in_comment = false;
    for line in java.lines().map(str::trim) {
        if in_comment { in_comment = !line.ends_with("*/"); continue }
        if line.starts_with("/*") && !line.ends_with("*/") { in_comment = true; continue }
        if let Some(c) = line.strip_prefix("/**").and_then(|l| l.strip_suffix("*/")).map(str::trim) {
            match c.strip_prefix("@deprecated") { Some(d) => deprecated = Some(d.trim().to_string()), None => doc = Some(c.to_string()) }
            continue
        }
        if line.is_empty() || line.starts_with("//") || line.starts_with("package ") || line.starts_with("import ")
            || line.starts_with("@GeneratedFromIntelliJSources") || line.starts_with("@SuppressWarnings") || line.starts_with("@ScheduledForRemoval") { continue }
        if line == "@Deprecated" { deprecated.get_or_insert_with(String::new); continue }
        let depth = path.len();
        let indent = "    ".repeat(depth.saturating_sub(1));
        if let Some(name) = line.strip_prefix("public static final class ").or_else(|| line.strip_prefix("public final class ")).and_then(|l| l.strip_suffix(" {")) {
            if depth > 0 { out += &format!("{indent}#[allow(non_snake_case)]\n{indent}pub mod {name} {{\n") }
            path.push(name.to_string());
            (doc, deprecated) = (None, None);
            continue
        }
        if line == "}" {
            path.pop().unwrap_or_else(|| panic!("unbalanced brace in {ALL_ICONS_KEYS}"));
            if depth > 1 { out += &format!("{}}}\n", "    ".repeat(depth - 2)) }
            continue
        }
        let key = line.strip_prefix("public static final @NotNull IntelliJIconKey ").and_then(|l| l.strip_suffix(", AllIconsKeys.class);"))
            .and_then(|l| l.split_once(" = new IntelliJIconKey("))
            .and_then(|(name, args)| { let (old, new) = args.split_once(", ")?; Some((name, old, new)) });
        let Some((name, old, new)) = key else { panic!("{ALL_ICONS_KEYS}: unexpected line {line:?}") };
        let up = "super::".repeat(depth);
        let inner = if depth > 1 { format!("    {indent}") } else { String::new() };
        if let Some(d) = &doc { out += &format!("{inner}/// {d}\n") }
        if let Some(d) = &deprecated { out += &format!("{inner}#[deprecated(note = {:?})]\n", if d.is_empty() { "deprecated in Jewel" } else { d }) }
        out += &format!("{inner}#[allow(non_upper_case_globals)]\n{inner}pub const {name}: {up}IconKey = {up}IconKey::intellij({old}, {new});\n");
        let dotted: Vec<&str> = path.iter().skip(1).map(String::as_str).chain([name]).collect();
        all += &format!("    ({:?}, super::IconKey::intellij({old}, {new})),\n", dotted.join("."));
        (doc, deprecated) = (None, None);
    }
    assert!(path.is_empty(), "unbalanced braces in {ALL_ICONS_KEYS}");
    out + &all + "];\n"
}

/// Embeds each path listed in `list` from `jar`, with its variant files when `variants` is set.
fn embed(jar: &str, list: &str, variants: bool, out: &Path, code: &mut String) {
    let file = fs::File::open(jar).unwrap_or_else(|e| panic!("{jar}: {e}. Run ./setup.sh first."));
    let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|_| panic!("{jar} is a zip"));
    let names: Vec<String> = archive.file_names().filter_map(Result::ok).map(std::borrow::Cow::into_owned).collect();
    let list = fs::read_to_string(list).unwrap_or_else(|_| panic!("{list}"));
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (stem, ext) = path.rsplit_once('.').unwrap_or_else(|| panic!("{path} has no extension"));
        if !names.iter().any(|n| n == path) { panic!("{path} is not in {jar}") }
        let mut files: Vec<&String> = names.iter().filter(|n| if variants { is_variant(n, stem, ext) } else { *n == path }).collect();
        files.sort();
        for p in files {
            let mut bytes = Vec::new();
            archive.by_name(p).unwrap().read_to_end(&mut bytes).unwrap();
            let name = p.replace('/', "__");
            fs::write(out.join(&name), &bytes).unwrap();
            *code += &format!("    ({p:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}\"))),\n");
        }
    }
}
