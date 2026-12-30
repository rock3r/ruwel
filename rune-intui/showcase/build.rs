//! Copies the Got It page's image to where `src/showcase/mod.rs` includes it from. That is the build
//! folder and not a path, because `../src/bin/showcase_hot.rs` includes the same file from its own.
//! On Windows it also gives showcase.exe its icon, version and manifest.
use std::{env, fs, path::Path};

fn main() {
    let image = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets/got_it_image.png");
    println!("cargo:rerun-if-changed={}", image.display());
    fs::copy(&image, Path::new(&env::var("OUT_DIR").unwrap()).join("got_it_image.png")).unwrap_or_else(|e| panic!("{}: {e}", image.display()));
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let name = "Ruwel Showcase";
        rune_update::win_install::resources::embed(&rune_update::win_install::resources::Resources::new(Path::new("icons/ruwel.ico"), Path::new("icons/showcase.manifest"), "showcase.exe", env!("CARGO_PKG_VERSION")).names(name, name, "Ruwel")).unwrap();
    }
}
