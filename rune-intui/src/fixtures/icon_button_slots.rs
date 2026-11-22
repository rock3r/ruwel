//! Icon button slots: Ruwel's `IconButton` builder (#516, #440) with an icon beside a label in its
//! content, a 20-point icon, the text field's icon button style, and a disabled one with an icon and
//! a label, the same layout and keys as the Jewel oracle's `IconButtonSlotsFixture.kt`, in a light
//! block and a dark block. Scenarios: `scenarios/icon_button_slots/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::AllIconsKeys;
use ruwel::{ComponentState, Content, HasIx, IconButton, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub clicks: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// An icon beside a label, 4 points apart and centred, as the oracle's `IconAndLabel` row. The icon
/// greys with a disabled button, as Jewel greys its whole content (`IconButton::slot_icon`).
fn icon_and_label<'i>(icons: &'i Icons, scale: f32, label: &'static str) -> impl FnOnce(&Content) -> El + 'i {
    move |c: &Content| row().gap(4.0).center_y()
        .child(IconButton::<State>::slot_icon(c, icons, AllIconsKeys::General::Add, 16.0, scale)).child(c.text(label))
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let i = &s.icons;
    row().w_full().h(60.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).center_y()
        .child(IconButton::new(k("ibs_add", "dark_ibs_add"), "Add").content(icon_and_label(i, scale, "Add"))
            .on_click(|s: &mut State| s.clicks += 1).view(s, t, i, scale))
        .child(IconButton::new(k("ibs_big", "dark_ibs_big"), "Add more").icon(AllIconsKeys::General::Add).icon_size(20.0)
            .on_click(|s: &mut State| s.clicks += 1).view(s, t, i, scale))
        .child(IconButton::new(k("ibs_field", "dark_ibs_field"), "Clear").icon(AllIconsKeys::General::Close)
            .style(&t.text_field.icon_button_style).on_click(|s: &mut State| s.clicks += 1).view(s, t, i, scale))
        .child(IconButton::new(k("ibs_off", "dark_ibs_off"), "Off").content(icon_and_label(i, scale, "Off")).enabled(false)
            .view(s, t, i, scale))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }

impl Spec for State {
    const NAME: &'static str = "icon_button_slots";
    const SIZE: (f32, f32) = (320.0, 120.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("ibs_add_hovered", |s| force(s, "ibs_add", ComponentState { hovered: true, ..Default::default() })),
        ("ibs_field_hovered", |s| force(s, "ibs_field", ComponentState { hovered: true, ..Default::default() })),
        // A mouse press in Jewel also focuses the button, as in the buttons fixture.
        ("ibs_field_pressed", |s| force(s, "ibs_field", ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() })),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("clicks".into(), self.clicks.into()); }
}
