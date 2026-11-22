//! Checkbox slots: Ruwel's `checkbox_with`, `tri_state_checkbox_with` and `radio_with` with an icon
//! beside a label in their slot (#513, #440), the same layout and keys as the Jewel oracle's
//! `CheckboxSlotsFixture.kt`: enabled and disabled, in a light block and a dark block, which share
//! their state as the oracle's do. Scenarios: `scenarios/checkbox_slots/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::{AllIconsKeys, IconHints};
use ruwel::{Content, HasIx, Icons, Ix, Theme, ToggleableState, checkbox_with, radio_with, tri_state_checkbox_with};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub notify: bool, pub choice: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), notify: true, choice: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// An icon beside a label, as the oracle's `IconAndLabel`: 4 points apart in a checkbox, whose slot
/// Jewel wraps in a row of its own, and 4 more in a radio button (`radio`), whose slot's children
/// Jewel lays out in its own row, `iconContentGap` apart (`RadioButtonImpl`). The slot returns one
/// element in Ruwel, so its row holds both gaps, and the alignment of the row Jewel puts it in.
fn icon_and_label(icons: &Icons, t: &Theme, scale: f32, label: &'static str, radio: bool) -> impl FnOnce(&Content) -> El {
    let image = icons.icon_themed(AllIconsKeys::General::Add.new_ui_path(), &IconHints::int_ui(t.is_dark), 16.0, scale);
    let gap = 4.0 + if radio { t.radio_button.metrics.icon_content_gap } else { 0.0 };
    // Jewel's checkbox wraps the slot in a `Row` of the default top alignment; the radio button's own
    // row centres its slot's children.
    move |c: &Content| { let r = row().gap(gap); if radio { r.center_y() } else { r.items_start() }.child(image).child(c.text(label)) }
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let i = &s.icons;
    col().w_full().h(200.0).fill(t.global_colors.panel_background).padding(12.0).gap(4.0)
        .child(row().child(checkbox_with(s, t, i, scale, k("cs_notify", "dark_cs_notify"), "Notify me", s.notify, true,
            |s: &mut State| s.notify = !s.notify, icon_and_label(i, t, scale, "Notify me", false))))
        .child(row().child(checkbox_with(s, t, i, scale, k("cs_off", "dark_cs_off"), "Send", false, false, |_: &mut State| {},
            icon_and_label(i, t, scale, "Send", false))))
        .child(row().child(tri_state_checkbox_with(s, t, i, scale, k("cs_some", "dark_cs_some"), "Some", ToggleableState::Indeterminate, true,
            |_: &mut State| {}, icon_and_label(i, t, scale, "Some", false))))
        .child(row().child(radio_with(s, t, i, scale, k("cs_small", "dark_cs_small"), "Small", s.choice == 0, true, |s: &mut State| s.choice = 0,
            icon_and_label(i, t, scale, "Small", true))))
        .child(row().child(radio_with(s, t, i, scale, k("cs_large", "dark_cs_large"), "Large", s.choice == 1, true, |s: &mut State| s.choice = 1,
            icon_and_label(i, t, scale, "Large", true))))
        .child(row().child(radio_with(s, t, i, scale, k("cs_none", "dark_cs_none"), "No", false, false, |_: &mut State| {},
            icon_and_label(i, t, scale, "No", true))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "checkbox_slots";
    const SIZE: (f32, f32) = (280.0, 400.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("notify".into(), self.notify.into());
        into.insert("choice".into(), self.choice.into());
    }
}
