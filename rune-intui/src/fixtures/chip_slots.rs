//! Chip slots: Ruwel's `chip_with`, `toggleable_chip_with`, `radio_button_chip_with` and
//! `segmented_control_with` with an icon beside a label in their slot (#514, #440), the same layout
//! and keys as the Jewel oracle's `ChipSlotsFixture.kt`: enabled and disabled, in a light block and a
//! dark block, which share their state as the oracle's do. Jewel puts a chip's and a segment's
//! content straight in a centred row, so the slot is a centred row too. Scenarios:
//! `scenarios/chip_slots/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::{AllIconsKeys, IconHints};
use ruwel::{Content, HasIx, Icons, Ix, Theme, chip_with, radio_button_chip_with, segmented_control_with, toggleable_chip_with};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub clicks: u32, pub on: bool, pub segment: usize }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: 0, on: true, segment: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// An icon beside a label, 4 points apart and centred, as the oracle's `IconAndLabel` in Jewel's row.
fn icon_and_label(icons: &Icons, t: &Theme, scale: f32, label: &str, c: &Content) -> El {
    let image = icons.icon_themed(AllIconsKeys::General::Add.new_ui_path(), &IconHints::int_ui(t.is_dark), 16.0, scale);
    row().gap(4.0).center_y().child(image).child(c.text(label))
}

const SEGMENTS: [(&str, &str); 2] = [("chs_list", "List"), ("chs_grid", "Grid")];
const DARK_SEGMENTS: [(&str, &str); 2] = [("dark_chs_list", "List"), ("dark_chs_grid", "Grid")];

fn block(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let i = &s.icons;
    let slot = |label: &'static str| move |c: &Content| icon_and_label(i, t, scale, label, c);
    let segments = if dark { &DARK_SEGMENTS } else { &SEGMENTS };
    col().w_full().h(100.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
        .child(row().gap(8.0)
            .child(chip_with(s, cx, t, k("chs_chip", "dark_chs_chip"), "Add", false, true, |s: &mut State| s.clicks += 1, slot("Add")))
            .child(toggleable_chip_with(s, cx, t, k("chs_toggle", "dark_chs_toggle"), "Bold", s.on, true, |s: &mut State| s.on = !s.on, slot("Bold")))
            .child(radio_button_chip_with(s, cx, t, k("chs_radio", "dark_chs_radio"), "Day", true, true, |_: &mut State| {}, slot("Day")))
            .child(chip_with(s, cx, t, k("chs_off", "dark_chs_off"), "Off", false, false, |_: &mut State| {}, slot("Off"))))
        .child(row().child(segmented_control_with(s, t, k("chs_seg", "dark_chs_seg"), segments, s.segment, true,
            |s: &mut State, n| s.segment = n, |n, c| icon_and_label(i, t, scale, segments[n].1, c))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, cx, false, scale)).child(block(s, cx, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "chip_slots";
    const SIZE: (f32, f32) = (440.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks".into(), self.clicks.into());
        into.insert("on".into(), self.on.into());
        into.insert("segment".into(), self.segment.into());
    }
}
