//! Got It balloon: the harness fixture for the balloon of Jewel's `GotItTooltip`
//! (`ruwel::got_it`), the same layout and keys as the Jewel oracle's `GotItBalloonFixture.kt`. Five
//! outlined buttons each open a balloon of plain text: below, above, at the start and at the end of
//! its button, and one below a button near the window's right edge, kept inside the window.
//! Scenarios: `scenarios/got_it_balloon/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, got_it_balloon};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    /// Whether each balloon is open, in `OPENERS` order.
    pub shown: [bool; 5],
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Each opener: its keys, its label, where its button sits, the balloon's side, and the point of
/// the button the arrow points at, as `BiasAlignment` biases.
struct Opener { open: &'static str, balloon: &'static str, container: &'static str, label: &'static str, at: (f32, f32),
                position: GotItBalloonPosition, alignment: (f32, f32) }
const OPENERS: [Opener; 5] = [
    Opener { open: "gi_below_open", balloon: "gi_below", container: "gi_below_box", label: "Below", at: (40.0, 24.0),
             position: GotItBalloonPosition::Below, alignment: (0.0, 1.0) },
    Opener { open: "gi_above_open", balloon: "gi_above", container: "gi_above_box", label: "Above", at: (40.0, 300.0),
             position: GotItBalloonPosition::Above, alignment: (0.0, -1.0) },
    Opener { open: "gi_start_open", balloon: "gi_start", container: "gi_start_box", label: "Start", at: (360.0, 150.0),
             position: GotItBalloonPosition::Start, alignment: (-1.0, 0.0) },
    Opener { open: "gi_end_open", balloon: "gi_end", container: "gi_end_box", label: "End", at: (40.0, 150.0),
             position: GotItBalloonPosition::End, alignment: (1.0, 0.0) },
    Opener { open: "gi_edge_open", balloon: "gi_edge", container: "gi_edge_box", label: "Edge", at: (430.0, 24.0),
             position: GotItBalloonPosition::Below, alignment: (0.0, 1.0) },
];

/// What each button's click does: open or close its balloon.
const TOGGLES: [fn(&mut State); 5] = [|s| s.shown[0] = !s.shown[0], |s| s.shown[1] = !s.shown[1], |s| s.shown[2] = !s.shown[2],
                                      |s| s.shown[3] = !s.shown[3], |s| s.shown[4] = !s.shown[4]];

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let t = Theme::light();
    let style = &t.got_it_tooltip;
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let mut area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    for (i, o) in OPENERS.iter().enumerate() {
        area = area.child(row().absolute(o.at.0, o.at.1).child(button(s, &t, o.open, o.label, ButtonKind::Outlined, true, TOGGLES[i])));
    }
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    for (i, o) in OPENERS.iter().enumerate() {
        if !s.shown[i] { continue }
        // Jewel's `Text` in the balloon's foreground, at most 280 pt wide.
        let (font, color) = (t.default_text_style.clone(), style.colors.foreground);
        let text = move |_: &State, _: &Cx<State>| ruwel::wrapping::wrapping_text(&font, scale, "Press Tab to move on").color(color).shrink().max_w(280.0);
        root = root.child(got_it_balloon(s, cx, style, o.balloon, o.open, Some(o.container.into()), o.position, o.alignment, 0.0, text));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_balloon";
    const SIZE: (f32, f32) = (520.0, 360.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (i, o) in OPENERS.iter().enumerate() {
            into.insert(format!("{}_shown", o.balloon), self.shown[i].into());
            // Nothing in the balloon dismisses it: the oracle counts Jewel's `onDismiss` calls.
            into.insert(format!("{}_dismissals", o.balloon), 0.into());
        }
    }
}
