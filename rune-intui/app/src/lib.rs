//! The parts of an app that draw with Ruwel's components, on top of `ruwel-app-core`.
#[cfg(not(target_family = "wasm"))]
pub mod about;
#[cfg(not(target_family = "wasm"))]
pub mod bug_report;
#[cfg(not(target_family = "wasm"))]
pub mod log_viewer;
pub mod command_palette;
pub mod keymap_page;
pub mod menu;
pub mod notifications;
mod pane;
#[cfg(not(target_family = "wasm"))]
pub mod profiler;
pub mod shortcut_field;
#[cfg(not(target_family = "wasm"))]
pub mod registry;
#[cfg(not(target_family = "wasm"))]
pub mod safe_mode;
#[cfg(not(target_family = "wasm"))]
pub mod settings;
#[cfg(not(target_family = "wasm"))]
pub mod tasks;
#[cfg(not(target_family = "wasm"))]
mod texts;
pub mod toolbar;
#[cfg(not(target_family = "wasm"))]
pub mod updates;
pub mod usage;
