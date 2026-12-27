//! Button slots: Ruwel's `button_with` with an icon beside a label in its content slot (#512, #440),
//! the same layout and keys as the Jewel oracle's `ButtonSlotsFixture.kt`: a default and an outlined
//! button, enabled and disabled, in a light block and a dark block. The parity run compares the
//! slot's size, alignment and content colour with Jewel's. Scenarios: `scenarios/button_slots/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::{AllIconsKeys, IconHints, IconKey};
use ruwel::{ButtonKind, ComponentState, Content, HasIx, Icons, Ix, Theme, button_with, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub run: u32, pub settings: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), run: 0, settings: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// An icon beside a label, 6 points apart, centred on each other, as the oracle's `IconAndLabel`.
fn icon_and_label(icons: &Icons, t: &Theme, scale: f32, icon: IconKey, label: &'static str) -> impl FnOnce(&Content) -> El {
    let image = icons.icon_themed(icon.new_ui_path(), &IconHints::int_ui(t.is_dark), 16.0, scale);
    move |c: &Content| row().gap(6.0).center_y().child(image).child(c.text(label))
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let (run, settings) = (AllIconsKeys::Actions::Execute, AllIconsKeys::General::Settings);
    col().w_full().h(120.0).fill(t.global_colors.panel_background).padding(16.0).gap(12.0)
        .child(row().gap(8.0)
            .child(button_with(s, t, k("bs_run", "dark_bs_run"), "Run", ButtonKind::Default, true,
                move |s: &mut State| if !dark { s.run += 1 }, icon_and_label(&s.icons, t, scale, run, "Run")))
            .child(button_with(s, t, k("bs_settings", "dark_bs_settings"), "Settings", ButtonKind::Outlined, true,
                move |s: &mut State| if !dark { s.settings += 1 }, icon_and_label(&s.icons, t, scale, settings, "Settings"))))
        .child(row().gap(8.0)
            .child(button_with(s, t, k("bs_run_disabled", "dark_bs_run_disabled"), "Run", ButtonKind::Default, false, |_: &mut State| {},
                icon_and_label(&s.icons, t, scale, run, "Run")))
            .child(button_with(s, t, k("bs_settings_disabled", "dark_bs_settings_disabled"), "Settings", ButtonKind::Outlined, false, |_: &mut State| {},
                icon_and_label(&s.icons, t, scale, settings, "Settings"))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale));
    track_window_activation::<State>(root)
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }

impl Spec for State {
    const NAME: &'static str = "button_slots";
    const SIZE: (f32, f32) = (360.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("bs_run_hovered", |s| force(s, "bs_run", ComponentState { hovered: true, ..Default::default() })),
        // A mouse press in Jewel also focuses the button, as in the buttons fixture.
        ("bs_run_pressed", |s| force(s, "bs_run", ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() })),
        ("bs_settings_hovered", |s| force(s, "bs_settings", ComponentState { hovered: true, ..Default::default() })),
        ("bs_settings_pressed", |s| force(s, "bs_settings", ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() })),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("run".into(), self.run.into());
        into.insert("settings".into(), self.settings.into());
    }
}
