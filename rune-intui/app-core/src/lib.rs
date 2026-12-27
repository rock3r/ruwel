//! The parts of an app that draw nothing, for any Rune app. The parts that draw with Ruwel are in
//! `ruwel-app`.
pub mod actions;
pub mod keymap;
#[cfg(feature = "scope")]
pub mod scope;
mod shortcut;
