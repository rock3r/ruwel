//! Remount: a focused button that unmounts and mounts again (#555), the same layout and keys as the
//! Jewel oracle's `RemountFixture.kt`. A press on the text "Toggle", which takes no focus, removes
//! the button and adds it back; the button comes back unfocused, with no focus outline, and Enter
//! doesn't click it. Scenarios: `scenarios/remount/`.
use super::Spec;
use rune::{Cx, El, col, el, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use serde_json::{Map, Value};

pub struct State { pub ix: Ix, pub shown: bool, pub clicks: u32 }
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), shown: true, clicks: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    // The toggle takes no focus, as the oracle's tap-only text: a press on it keeps the focus where it is.
    // It lands at once, as Compose does: Rune would fade the button in over an animated commit.
    let toggle = el().key("rm_toggle").child(text("Toggle").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .on_press(|s: &mut State, tx: &mut rune::Tx| { tx.instant(); s.shown = !s.shown }).preserve_focus_on_press(true);
    let mut c = col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(toggle);
    if s.shown { c = c.child(button(s, t, "rm_target", "Target", ButtonKind::Default, true, |s: &mut State| s.clicks += 1)) }
    c
}

impl Spec for State {
    const NAME: &'static str = "remount";
    const SIZE: (f32, f32) = (200.0, 88.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("shown".into(), self.shown.into());
        into.insert("clicks".into(), self.clicks.into());
    }
}
