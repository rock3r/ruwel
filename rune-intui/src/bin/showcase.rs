//! Ruwel showcase, native window. `cargo run --bin showcase`;
//! `-- --snap out.png --scene checkboxes-dark --scale 2` renders one section headless.
//!
//! With the `hot` feature (../hot.sh), this binary compiles `src/ruwel` itself instead of linking
//! the `ruwel` library. Rune's hot reload patches only the crate that holds `main`, so this is
//! what lets edits under `src/ruwel` patch the running showcase. The modules there name each
//! other with `crate::ruwel::…` paths, which resolve in both crates.
#[cfg(feature = "hot")]
#[path = "../ruwel/mod.rs"]
#[allow(dead_code, unused_imports)]
mod ruwel;

fn main() { ruwel::showcase::run(); }
