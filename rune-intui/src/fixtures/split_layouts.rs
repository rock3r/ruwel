//! Split layouts: Ruwel's split layouts in a light block and a dark block, each with a horizontal
//! split whose first pane is at least 80 points wide and second at least 120 points, and a vertical
//! split whose panes are at least 40 points tall. The same layout and keys as the Jewel oracle's
//! `SplitLayoutsFixture.kt`, which gives every split minimums because Jewel's divider does not move
//! without them (docs/JEWEL_FINDINGS.md). The dark horizontal split starts at 0.1, below its first
//! minimum, so the observations show the fraction the layout writes back.
//! Scenarios: `scenarios/split_layouts/`.

use super::Spec;
use rune::{Cx, El, col, text};
use ruwel::{HasIx, Ix, Panes, SplitKeys, Theme, horizontal_split_layout, vertical_split_layout};
use serde_json::{Map, Value};
use std::cell::Cell;

/// Each split's fraction, light then dark, across then down, as the layout last wrote it.
pub struct State {
    pub ix: Ix,
    pub fractions: [f32; 4],
    /// Each split's length along its axis in device pixels, from the last view, for `observe`.
    sizes: [Cell<i32>; 4],
    scale: Cell<f32>,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), fractions: [0.5, 0.5, 0.1, 0.5], sizes: Default::default(), scale: Cell::new(2.0) } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Each split's key, handle key, and minimums in points.
const SPLITS: [(&str, &str, Option<f32>, Option<f32>); 4] = [
    ("h_split", "h_split_handle", Some(80.0), Some(120.0)),
    ("v_split", "v_split_handle", Some(40.0), Some(40.0)),
    ("dark_h_split", "dark_h_split_handle", Some(80.0), Some(120.0)),
    ("dark_v_split", "dark_v_split_handle", Some(40.0), Some(40.0)),
];

fn pane(t: &Theme, key: String, label: &str) -> El {
    // `Box(Modifier.fillMaxSize()) { Text(label, Modifier.padding(8.dp)) }`.
    col().key(key).w_full().h_full().padding(8.0).items_start()
        .child(text(label.to_string()).font(t.body()).rounded_lines().color(t.content_color))
}

fn block(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let i = if dark { 2 } else { 0 };
    let p = if dark { "dark_" } else { "" };
    // Each split's length, for `observe`.
    for j in [i, i + 1] {
        if let Some(sz) = cx.layout_size(SPLITS[j].0) {
            s.sizes[j].set(((if j % 2 == 0 { sz[0] } else { sz[1] }) * scale).round() as i32);
        }
    }
    let on_change: [fn(&mut State, f32); 4] = [|s, f| s.fractions[0] = f, |s, f| s.fractions[1] = f, |s, f| s.fractions[2] = f, |s, f| s.fractions[3] = f];
    let (h, v) = (SPLITS[i], SPLITS[i + 1]);
    col().w_full().h(250.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
        .child(horizontal_split_layout(cx, t, scale, SplitKeys { container: h.0, handle: h.1 }, s.fractions[i], on_change[i],
            Panes { first: pane(t, format!("{p}h_first"), "First"), second: pane(t, format!("{p}h_second"), "Second"), first_min: h.2, second_min: h.3 })
            .w_full().h(100.0))
        .child(vertical_split_layout(cx, t, scale, SplitKeys { container: v.0, handle: v.1 }, s.fractions[i + 1], on_change[i + 1],
            Panes { first: pane(t, format!("{p}v_first"), "Top"), second: pane(t, format!("{p}v_second"), "Bottom"), first_min: v.2, second_min: v.3 })
            .w_full().h(110.0))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    s.scale.set(scale);
    col().w_full().h_full().child(block(s, cx, false, scale)).child(block(s, cx, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "split_layouts";
    const SIZE: (f32, f32) = (440.0, 500.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    /// Each split's first pane size in device pixels, as the oracle writes it: the stored fraction
    /// times the space the panes share, so a fraction the layout did not write back shows.
    fn observe(&self, into: &mut Map<String, Value>) {
        let divider = self.scale.get().round() as i32;
        for (j, (key, ..)) in SPLITS.iter().enumerate() {
            let size = self.sizes[j].get();
            if size == 0 { continue; }
            let avail = (size - divider).max(1);
            into.insert(format!("{key}_first_px"), ((avail as f32 * self.fractions[j]).round() as i32).into());
        }
    }
}
