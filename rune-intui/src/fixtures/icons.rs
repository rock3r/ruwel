//! Icons: which file an icon request draws, the same layout as the Jewel oracle's
//! `IconsFixture.kt`. A light row and a dark row, each with five cells:
//!
//! | key suffix   | request                                       | file it should draw (2x / 1x)                |
//! | ------------ | --------------------------------------------- | -------------------------------------------- |
//! | `settings16` | `settings.svg` at 16 pt                       | `settings.svg` (`_dark` in the dark row)     |
//! | `settings20` | `settings.svg` at 20 pt                       | `settings.svg`, scaled                       |
//! | `sized20`    | `settings.svg` at 20 pt, size variant         | `settings@20x20.svg`                         |
//! | `add20`      | `add.svg` at 20 pt, size variant              | `add@20x20.svg`                              |
//! | `bitmap`     | `resumeScaled.png` at 16 pt                   | `resumeScaled@2x.png` / `resumeScaled.png`   |
//!
//! The `reference` scene draws the expected file of every cell directly, without resolution
//! (the explicit expected result #11 asks for where Jewel's renderer cannot be the oracle).
//! `tests/icons_render.rs` compares the two scenes at 1x and 2x.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Draw the expected files directly instead of resolving the requests.
    pub reference: bool,
}

impl Default for State {
    fn default() -> Self {
        // Headless frames have no waker to repaint after decoding, so each draw waits instead.
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), reference: false }
    }
}

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const SETTINGS: &str = "expui/general/settings.svg";
const ADD: &str = "expui/general/add.svg";
const BITMAP: &str = "expui/remoteServers/resumeScaled.png";

/// One cell: (key suffix, path, size, size variant).
pub const CELLS: [(&str, &str, f32, bool); 5] = [
    ("settings16", SETTINGS, 16.0, false),
    ("settings20", SETTINGS, 20.0, false),
    ("sized20", SETTINGS, 20.0, true),
    ("add20", ADD, 20.0, true),
    ("bitmap", BITMAP, 16.0, false),
];

/// The file a cell should draw, written out by hand from IntelliJ's resolution rules.
pub fn expected(suffix: &str, dark: bool, scale: f32) -> &'static str {
    let hidpi = scale != 1.0;
    match (suffix, dark, hidpi) {
        ("settings16" | "settings20", false, _) => "expui/general/settings.svg",
        ("settings16" | "settings20", true, _) => "expui/general/settings_dark.svg",
        ("sized20", false, _) => "expui/general/settings@20x20.svg",
        ("sized20", true, _) => "expui/general/settings@20x20_dark.svg",
        ("add20", false, _) => "expui/general/add@20x20.svg",
        ("add20", true, _) => "expui/general/add@20x20_dark.svg",
        ("bitmap", false, true) => "expui/remoteServers/resumeScaled@2x.png",
        ("bitmap", false, false) => "expui/remoteServers/resumeScaled.png",
        ("bitmap", true, true) => "expui/remoteServers/resumeScaled@2x_dark.png",
        ("bitmap", true, false) => "expui/remoteServers/resumeScaled_dark.png",
        _ => unreachable!("unknown cell {suffix}"),
    }
}

fn cells(s: &State, dark: bool, scale: f32) -> El {
    let theme = if dark { "dark" } else { "light" };
    let t = if dark { Theme::dark() } else { Theme::light() };
    row().h(48.0).w_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).children(CELLS.iter().map(|&(suffix, path, size, sized)| {
        // Keys are 'static: leak the handful of names once per process.
        let key: &'static str = Box::leak(format!("{theme}_{suffix}").into_boxed_str());
        let icon = if s.reference {
            // The expected file itself, at the cell's size, as a plain light request: its name
            // already carries `_dark`, `@2x` or `@20x20`, and those files have no further variant.
            s.icons.icon(expected(suffix, dark, scale), false, size, scale)
        } else if sized {
            s.icons.icon_sized(path, dark, size, scale)
        } else {
            s.icons.icon(path, dark, size, scale)
        };
        row().size(24.0, 24.0).center().child(icon.key(key).role("image").label(key))
    }))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(cells(s, false, scale)).child(cells(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "icons";
    const SIZE: (f32, f32) = (200.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("reference", |s| s.reference = true),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
