//! Embeds the icons listed in icons.txt from the official IntelliJ Platform icons JAR, and those
//! listed in jewel-icons.txt from Jewel's Int UI standalone JAR (both fetched by setup.sh), so
//! Ruwel has them on every target, the web included. Each icon from icons.txt brings its variant
//! files with it: `_dark`, `@2x` (with its dark spellings) and size variants such as `@20x20`.
//! Stroke variants are left out until stroke rendering lands (#29). Jewel's checkbox and radio
//! icons have no variant files; each listed path is embedded as it is.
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
    matches!(without_size(rest), "" | "_dark" | "@2x" | "@2x_dark" | "_dark@2x")
}

fn main() {
    let jar = env::var("RUWEL_ICONS_JAR").unwrap_or_else(|_| JAR.into());
    println!("cargo:rerun-if-changed=icons.txt");
    println!("cargo:rerun-if-changed=jewel-icons.txt");
    println!("cargo:rerun-if-changed={jar}");
    println!("cargo:rerun-if-changed={JEWEL_JAR}");
    println!("cargo:rerun-if-env-changed=RUWEL_ICONS_JAR");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut code = String::from("pub static EMBEDDED: &[(&str, &[u8])] = &[\n");
    embed(&jar, "icons.txt", true, &out, &mut code);
    embed(JEWEL_JAR, "jewel-icons.txt", false, &out, &mut code);
    code += "];\n";
    fs::write(out.join("icons_gen.rs"), code).unwrap();
}

/// Embeds each path listed in `list` from `jar`, with its variant files when `variants` is set.
fn embed(jar: &str, list: &str, variants: bool, out: &Path, code: &mut String) {
    let file = fs::File::open(jar).unwrap_or_else(|e| panic!("{jar}: {e}. Run ./setup.sh first."));
    let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|_| panic!("{jar} is a zip"));
    let names: Vec<String> = archive.file_names().map(String::from).collect();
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
