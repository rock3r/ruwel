//! Disable: a button disabled while the pointer is on it, focused or pressed, and enabled again
//! (#443), the same layout and keys as the Jewel oracle's `DisableFixture.kt`. "D" while a control in
//! the fixture has the focus disables the button, as an app's shortcut would, and a press on the text
//! "Enable", which takes no focus, enables it again. The button draws disabled at rest from the first
//! frame, Rune takes its focus, and the release of a press that began on it clicks nothing.
//! Scenarios: `scenarios/disable/`.
use super::Spec;
use rune::{Cx, El, col, el, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use serde_json::{Map, Value};

pub struct State { pub ix: Ix, pub enabled: bool, pub clicks: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), enabled: true, clicks: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // The toggle takes no focus, as the oracle's tap-only text, and lands at once, as Compose does.
    let enable = el().key("dis_enable").child(text("Enable").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .on_press(|s: &mut State, tx: &mut rune::Tx| { tx.instant(); s.enabled = true }).preserve_focus_on_press(true);
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        // Compose's `onPreviewKeyEvent` on the column: keys while a control inside has the focus.
        .on_key_preview(|s: &mut State, k, tx| {
            let d = matches!(&k.key, rune::Key::Text(c) if c.eq_ignore_ascii_case("d"));
            if d { tx.instant(); s.enabled = false }
            d
        })
        .child(enable)
        .child(button(s, t, "dis_target", "Target", ButtonKind::Default, s.enabled, |s: &mut State| s.clicks += 1))
}

impl Spec for State {
    const NAME: &'static str = "disable";
    const SIZE: (f32, f32) = (200.0, 88.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("enabled".into(), self.enabled.into());
        into.insert("clicks".into(), self.clicks.into());
    }
}
