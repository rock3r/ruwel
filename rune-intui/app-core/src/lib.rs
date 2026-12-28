//! The parts of an app that draw nothing, for any Rune app. The parts that draw with Ruwel are in
//! `ruwel-app`.
pub mod actions;
#[cfg(all(feature = "crash", not(target_family = "wasm")))]
pub mod crash;
pub mod keymap;
#[cfg(feature = "keys")]
pub mod keys;
#[cfg(all(feature = "logs", not(target_family = "wasm")))]
pub mod logs;
pub mod palette;
#[cfg(all(any(feature = "crash", feature = "logs"), not(target_family = "wasm")))]
mod place;
#[cfg(all(any(feature = "crash", feature = "logs", feature = "report", feature = "system"), not(target_family = "wasm")))]
pub mod redact;
#[cfg(all(feature = "report", not(target_family = "wasm")))]
pub mod report;
#[cfg(feature = "scope")]
pub mod scope;
mod shortcut;
#[cfg(all(feature = "system", not(target_family = "wasm")))]
pub mod system;
#[cfg(all(feature = "tasks", not(target_family = "wasm")))]
pub mod tasks;
