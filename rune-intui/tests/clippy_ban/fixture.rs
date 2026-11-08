// A crate that tests/clippy_ban.rs runs Clippy on, with Ruwel's clippy.toml. Each function says
// whether Clippy must reject it. The test finds the lines by the markers at their ends.
use rune::{El, el};

pub fn direct() -> El { rune::memo::memo("a", 1u32, el) } // REJECT direct

pub fn reexport() -> El { rune::memo("b", 1u32, el) } // REJECT reexport

pub fn renamed() -> El {
    use rune::memo::memo as m;
    m("c", 1u32, el) // REJECT renamed
}

pub fn cached() -> El { rune::memo::cached(rune::memo::digest(&1u32), el) } // REJECT cached

#[allow(clippy::disallowed_methods)]
pub fn allowed() -> El { rune::memo::memo("d", 1u32, el) } // ACCEPT allowed
