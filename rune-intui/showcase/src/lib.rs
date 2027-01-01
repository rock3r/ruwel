//! The Ruwel showcase: the pages of `cargo run --bin showcase`, which the web build shows too.

// The pages name the library `crate::ruwel`, because `../../src/bin/showcase_hot.rs` compiles them
// next to the library's own sources.
extern crate ruwel;

#[cfg_attr(target_arch = "wasm32", path = "about_missing.rs")]
mod about;
mod actions;
#[cfg_attr(target_arch = "wasm32", path = "background_tasks_missing.rs")]
mod background_tasks;
#[cfg_attr(target_arch = "wasm32", path = "bug_report_missing.rs")]
mod bug_report;
#[cfg_attr(target_arch = "wasm32", path = "log_viewer_missing.rs")]
mod log_viewer;
mod notifications;
#[cfg_attr(target_arch = "wasm32", path = "profiler_missing.rs")]
mod profiler;
#[cfg_attr(target_arch = "wasm32", path = "registry_missing.rs")]
mod registry;
#[cfg_attr(target_arch = "wasm32", path = "settings_missing.rs")]
mod settings;
mod showcase;
#[cfg_attr(target_arch = "wasm32", path = "tracing_missing.rs")]
mod tracing;
#[cfg_attr(target_arch = "wasm32", path = "updates_missing.rs")]
mod updates;
mod usage;
pub use showcase::*;

/// Browser entry point: the showcase, mounted on a canvas Rune creates (WebGPU), or the image
/// loader's browser checks when the URL asks for them (#637).
///
/// The app runs from a JSPI export, so that Rune's task runners can suspend a task on a promise:
/// the image loader's network requests wait for their `fetch` so (`ruwel::image::WebFetcher`). A `start`
/// function cannot be one, since `init()` calls it without `WebAssembly.promising`; so `start`
/// has the page call `ruwel_run` through it once `init()` is done, as the generated glue calls a
/// JSPI export. wasm-bindgen marks JSPI experimental with a deprecation on an item of its own,
/// which only a module-wide `allow` reaches.
#[cfg(target_arch = "wasm32")]
mod web_entry {
    #![allow(deprecated)]
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen(inline_js = "export function ruwelRunPromising(exports) { queueMicrotask(() => WebAssembly.promising(exports.ruwel_run)()); }")]
    extern "C" {
        #[wasm_bindgen(js_name = ruwelRunPromising)]
        fn run_promising(exports: wasm_bindgen::JsValue);
    }

    #[wasm_bindgen(start)]
    pub fn start() { run_promising(wasm_bindgen::exports()); }

    #[wasm_bindgen(jspi)]
    pub fn ruwel_run() {
        #[cfg(feature = "web-checks")]
        {
            if ruwel::image::web_check::starts_runners() { rune::task::start_runners() }
            if ruwel::image::web_check::wanted() { return ruwel::image::web_check::run() }
        }
        #[cfg(not(feature = "web-checks"))]
        rune::task::start_runners();
        if crate::media_web_check::wanted() {
            crate::media_web_check::run();
        } else {
            crate::run();
        }
    }
}
