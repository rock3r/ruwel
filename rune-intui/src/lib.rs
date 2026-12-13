//! Ruwel: Jewel's Int UI components on Rune. Values come from Jewel's Int UI standalone styling
//! (`IntUi*Styling.kt`) and `DefaultColorPalette`, light and dark.

pub mod ruwel;
pub use ruwel::*;

/// Browser entry point: the showcase, mounted on a canvas Rune creates (WebGPU), or the image
/// loader's browser checks when the URL asks for them (#637).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    if image::web_check::wanted() {
        image::web_check::run();
    } else {
        showcase::run();
    }
}
