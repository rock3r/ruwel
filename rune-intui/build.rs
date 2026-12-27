//! Copies the showcase's Got It image for `src/bin/showcase_hot.rs`, which compiles the showcase's pages.
//! The library itself needs no build script: `embedded/` holds its icons, fonts and icon keys, which
//! `tools/embed_assets.py` writes.
use std::{env, fs, path::Path};

fn main() {
    // Without a line of this kind, Cargo runs the script after every change in the package.
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_HOT").is_none() { return }
    // hot.sh names the image, because Rune's hot reload builds a copy of this crate that has no ../assets.
    println!("cargo:rerun-if-env-changed=RUWEL_GOT_IT_IMAGE");
    let image = env::var("RUWEL_GOT_IT_IMAGE").ok().filter(|v| !v.is_empty())
        .map_or_else(|| Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../assets/got_it_image.png"), Into::into);
    println!("cargo:rerun-if-changed={}", image.display());
    fs::copy(&image, Path::new(&env::var("OUT_DIR").unwrap()).join("got_it_image.png")).unwrap_or_else(|e| panic!("{}: {e}", image.display()));
}
