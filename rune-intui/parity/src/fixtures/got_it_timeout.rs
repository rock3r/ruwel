//! Got It timeout: the harness fixture for a Got It tooltip with a timeout
//! (`ruwel::got_it::GotItState`), the same layout and keys as the Jewel oracle's
//! `GotItTimeoutFixture.kt`. A Timed button opens a tooltip with a 2 s timeout below it, which shows
//! no button and is dismissed 2 s after it appears; `on_show` and `on_dismiss` go into the log. The
//! timeout waits on the clock, so the fixture is timed (#282). Scenarios: `scenarios/got_it_timeout/`.
use std::rc::Rc;
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, GotItButton, GotItContent, GotItState, GotItTooltip, got_it_tooltip};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub shown: bool,
    pub tip: GotItState,
    /// What ran, in order: `shown` and `dismissed`, and the Got It button's action if it ever showed.
    pub log: Vec<&'static str>,
    /// The timeout's deadline, in ms, for the poll to wake at.
    next_ms: Option<f64>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), shown: false, tip: GotItState::default(), log: Vec::new(), next_ms: None }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const TIMEOUT: f64 = 2.0;

fn dismiss(s: &mut State) {
    s.log.push("dismissed");
    s.shown = false;
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    let tip = GotItTooltip {
        key: "git_tip".into(), anchor_key: "git_open".into(), container_key: Some("git_box".into()),
        content: GotItContent {
            body_key: "git_body".into(), body: "Press Tab to move to the next field.".into(), header: None, icon_or_step: None, link: None,
            // Jewel hides the buttons when a timeout is set: this one never shows.
            primary: Some(GotItButton { key: "git_primary".into(), label: "Got It".into(), action: Rc::new(|s: &mut State| s.log.push("primary")) }),
            secondary: None, max_width: None, timeout: Some(TIMEOUT), image: None,
        },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0,
        on_escape: None, on_show: Some(Rc::new(|s: &mut State| s.log.push("shown"))),
    };
    let open = button(s, &t, "git_open", "Timed", ButtonKind::Outlined, true, |s: &mut State| s.shown = !s.shown);
    let (anchor, balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.shown, &tip, dismiss, open);
    let area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().absolute(20.0, 20.0).child(anchor));
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    if let Some(b) = balloon { root = root.child(b) }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_timeout";
    const SIZE: (f32, f32) = (360.0, 160.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        let p = self.tip.poll(self.shown, Some(TIMEOUT), clock_ms / 1000.0);
        self.next_ms = p.wake_at.map(|t| t * 1000.0);
        if p.timed_out { dismiss(self) }
        p.timed_out
    }
    fn next_tick_ms(&self) -> Option<f64> { self.next_ms }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("git_shown".into(), self.shown.into());
        into.insert("log".into(), self.log.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// As the headless oracle measures Jewel's: shown when the button opens it, shown one frame
    /// later (the first snap, #472), still shown 1.5 s later, and dismissed 2 s after it appeared,
    /// with no Got It button; `on_show` runs in the click's step, as Jewel's `onShow` (#337).
    #[test]
    fn the_timeout_dismisses_as_jewels_does() {
        let path = format!("{}/../../scenarios/got_it_timeout/timeout.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        let seen: Vec<(bool, Vec<String>)> = obs.iter()
            .map(|o| (o["git_shown"].as_bool().unwrap(), o["log"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect()))
            .collect();
        let log = |l: &[&str]| l.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(seen, [(true, log(&["shown"])), (true, log(&["shown"])), (true, log(&["shown"])), (false, log(&["shown", "dismissed"]))]);
    }
}
