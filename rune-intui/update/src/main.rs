//! `ruwel-update`: makes the keys of an app and signs its feed. See `docs/updates.md`.
#[cfg(not(target_family = "wasm"))]
mod program;
#[cfg(not(target_family = "wasm"))]
fn main() -> std::process::ExitCode { program::main() }

/// A plain build for the browser also builds this program.
#[cfg(target_family = "wasm")]
fn main() {}
