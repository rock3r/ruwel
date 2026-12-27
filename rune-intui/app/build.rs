//! Gives `src/about.rs` the revision of Rune that `setup.sh` names. Rune itself does not say its version.
use std::{env, fs, path::Path};

fn main() {
    let setup = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../setup.sh");
    println!("cargo:rerun-if-changed={}", setup.display());
    let text = fs::read_to_string(&setup).unwrap_or_else(|e| panic!("{}: {e}", setup.display()));
    let revision = text.lines().find_map(|line| line.strip_prefix("REV=")).expect("setup.sh has a line that starts with REV=");
    println!("cargo:rustc-env=RUNE_REVISION={revision}");
}
