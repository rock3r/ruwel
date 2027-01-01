//! Parity fixtures in a browser (#1079): `#<fixture>` in the address picks one. Build it with
//! `./web.sh --fixtures`; rune-intui/tests/web/fixtures.mjs opens it. On the desktop it does nothing.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../src/fixtures/mod.rs"]
mod fixtures;

#[cfg(target_arch = "wasm32")]
mod web_entry {
    // JSPI, as in the showcase's `web_entry`: a load waits without blocking the page.
    #![allow(deprecated)]
    use super::fixtures::{self, Spec};
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen(inline_js = "
export function ruwelFixtureRun(exports) { queueMicrotask(() => WebAssembly.promising(exports.ruwel_fixture_run)()); }
export function ruwelFixtureHash() { return location.hash.slice(1); }
")]
    extern "C" {
        #[wasm_bindgen(js_name = ruwelFixtureRun)]
        fn run_promising(exports: wasm_bindgen::JsValue);
        #[wasm_bindgen(js_name = ruwelFixtureHash)]
        fn hash() -> String;
    }

    pub fn start() { run_promising(wasm_bindgen::exports()); }

    #[wasm_bindgen(jspi)]
    pub fn ruwel_fixture_run() {
        rune::task::start_runners();
        ruwel::caret::set_blink(false);
        match hash().as_str() {
            "async_image" => run::<fixtures::async_image::State>(),
            "async_image_scale" => run::<fixtures::async_image_scale::State>(),
            name => panic!("no web fixture {name:?}"),
        }
    }

    fn run<S: Spec>() { ruwel::fonts::app(fixtures::spec::<S>()).run() }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    web_entry::start();
}
