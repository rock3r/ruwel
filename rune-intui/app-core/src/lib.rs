//! The parts of an app that draw nothing, for any Rune app. The parts that draw with Ruwel are in
//! `ruwel-app`.
pub mod actions;
#[cfg(all(feature = "crash", not(target_family = "wasm")))]
pub mod crash;
#[cfg(all(any(feature = "flags", feature = "report", feature = "safe-mode"), not(target_family = "wasm")))]
mod file;
#[cfg(all(feature = "flags", not(target_family = "wasm")))]
pub mod flags;
#[cfg(all(feature = "freeze", not(target_family = "wasm")))]
pub mod freeze;
pub mod keymap;
#[cfg(feature = "keys")]
pub mod keys;
#[cfg(all(feature = "logs", not(target_family = "wasm")))]
pub mod logs;
pub mod keymap_page;
#[cfg(feature = "markup")]
pub mod markup;
#[cfg(feature = "notifications")]
pub mod notifications;
#[cfg(all(feature = "upload", not(target_family = "wasm")))]
pub mod outbox;
pub mod palette;
#[cfg(all(any(feature = "crash", feature = "logs"), not(target_family = "wasm")))]
mod place;
#[cfg(all(feature = "profiler", not(target_family = "wasm")))]
pub mod profiler;
#[cfg(all(any(feature = "crash", feature = "logs", feature = "report", feature = "system"), not(target_family = "wasm")))]
pub mod redact;
#[cfg(all(feature = "report", not(target_family = "wasm")))]
pub mod report;
#[cfg(all(feature = "safe-mode", not(target_family = "wasm")))]
pub mod safe_mode;
#[cfg(feature = "scope")]
pub mod scope;
#[cfg(all(feature = "settings", not(target_family = "wasm")))]
pub mod settings;
mod shortcut;
#[cfg(all(feature = "system", not(target_family = "wasm")))]
pub mod system;
#[cfg(all(feature = "tasks", not(target_family = "wasm")))]
pub mod tasks;
#[cfg(feature = "trace")]
pub mod trace;
#[cfg(all(feature = "upload", not(target_family = "wasm")))]
pub mod upload;
#[cfg(feature = "usage")]
pub mod usage;
