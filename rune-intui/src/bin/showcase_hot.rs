//! The showcase for Rune's hot reload (../hot.sh), built only with the `hot` feature.
//!
//! Rune's hot reload patches only the crate that holds `main`. So this program compiles `src/ruwel`
//! and the pages in `showcase/src` itself, instead of linking the two libraries, and an edit to
//! either patches the open window. The modules name each other with `crate::ruwel::…` paths, which
//! resolve in this crate and in the libraries.
#[path = "../ruwel/mod.rs"]
#[allow(dead_code, unused_imports)]
mod ruwel;
#[path = "../../showcase/src/showcase/mod.rs"]
#[allow(dead_code, unused_imports)]
mod showcase;

#[path = "../../showcase/src/about_missing.rs"]
mod about;
#[path = "../../showcase/src/actions_missing.rs"]
mod actions;
#[path = "../../showcase/src/background_tasks_missing.rs"]
mod background_tasks;
#[path = "../../showcase/src/bug_report_missing.rs"]
mod bug_report;
#[path = "../../showcase/src/log_viewer_missing.rs"]
mod log_viewer;
#[path = "../../showcase/src/notifications_missing.rs"]
mod notifications;
#[path = "../../showcase/src/profiler_missing.rs"]
mod profiler;
#[path = "../../showcase/src/registry_missing.rs"]
mod registry;
#[path = "../../showcase/src/tracing_missing.rs"]
mod tracing;
#[path = "../../showcase/src/updates_missing.rs"]
mod updates;
#[path = "../../showcase/src/usage_missing.rs"]
mod usage;
#[path = "../../showcase/src/settings_missing.rs"]
mod settings;

fn main() { showcase::run(); }
