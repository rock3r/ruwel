//! Embeds the icons listed in icons.txt from the official IntelliJ Platform icons JAR
//! (fetched by setup.sh), so Ruwel has them on every target, the web included.
use std::{env, fs, io::Read, path::PathBuf};

const JAR: &str = "../vendor/icons/icons-263.7307.200.jar";

fn main() {
    let jar = env::var("RUWEL_ICONS_JAR").unwrap_or_else(|_| JAR.into());
    println!("cargo:rerun-if-changed=icons.txt");
    println!("cargo:rerun-if-changed={jar}");
    println!("cargo:rerun-if-env-changed=RUWEL_ICONS_JAR");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut code = String::from("pub static EMBEDDED: &[(&str, &[u8])] = &[\n");
    let file = fs::File::open(&jar).unwrap_or_else(|e| panic!("{jar}: {e}. Run ./setup.sh first."));
    let mut archive = zip::ZipArchive::new(file).expect("icons JAR is a zip");
    let list = fs::read_to_string("icons.txt").expect("icons.txt");
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let dark = path.strip_suffix(".svg").map(|p| format!("{p}_dark.svg")).expect("an .svg path");
        for (i, p) in [path.to_string(), dark].into_iter().enumerate() {
            let Ok(mut entry) = archive.by_name(&p) else {
                if i == 0 { panic!("{p} is not in {jar}") } else { continue };
            };
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let name = p.replace('/', "__");
            fs::write(out.join(&name), &bytes).unwrap();
            code += &format!("    ({p:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}\"))),\n");
        }
    }
    code += "];\n";
    fs::write(out.join("icons_gen.rs"), code).unwrap();
}
