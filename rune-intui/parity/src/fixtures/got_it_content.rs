//! Got It content: the harness fixture for the content of Jewel's `GotItTooltip`
//! (`ruwel::got_it::got_it_content`), the same layout and keys as the Jewel oracle's
//! `GotItContentFixture.kt`. Six buttons each open a tooltip below them: the body and the Got It
//! button; a bold header with the step 01; a secondary Skip action; a Learn more link; a body of five
//! lines, which widens the tooltip; and a set maximum width. Scenarios: `scenarios/got_it_content/`.
use std::rc::Rc;
use super::Spec;
use rune::{Cx, El, col};
use ruwel::got_it::{GotItBalloonPosition, GotItButton, GotItContent, GotItIconOrStep, GotItLink, got_it_balloon, got_it_content};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each tooltip is open, in `TIPS` order.
    pub shown: [bool; 6],
    /// What ran, in order: each action by key, and each dismissal as `<name>_dismissed`.
    pub log: Vec<&'static str>,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), shown: [false; 6], log: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const BODY: &str = "Press Tab to move to the next field.";
const LONG: &str = "Press Tab to move to the next field, and Shift+Tab to go back. Fields that are disabled are skipped, \
and a field with an error keeps the focus until the error is fixed or the change is undone. Press Escape to leave the form.";
const NARROW: &str = "Press Tab to move to the next field, and Shift+Tab to go back.";

/// Each tooltip: its name and label, where its button sits, and its keys.
struct Tip { name: &'static str, label: &'static str, at: (f32, f32) }
const TIPS: [Tip; 6] = [
    Tip { name: "plain", label: "Plain", at: (20.0, 20.0) },
    Tip { name: "header", label: "Header", at: (400.0, 20.0) },
    Tip { name: "secondary", label: "Secondary", at: (20.0, 220.0) },
    Tip { name: "link", label: "Link", at: (400.0, 220.0) },
    Tip { name: "long", label: "Long", at: (20.0, 400.0) },
    Tip { name: "narrow", label: "Narrow", at: (400.0, 400.0) },
];

/// A key built from a tooltip's name, kept for the program's life, as keys are `&'static str`.
fn k(name: &str, part: &str) -> &'static str {
    thread_local! { static KEYS: std::cell::RefCell<std::collections::HashMap<String, &'static str>> = Default::default(); }
    let full = if part.is_empty() { format!("gic_{name}") } else { format!("gic_{name}_{part}") };
    KEYS.with(|m| *m.borrow_mut().entry(full.clone()).or_insert_with(|| Box::leak(full.into_boxed_str())))
}

/// What each button's click does: open or close its tooltip.
const TOGGLES: [fn(&mut State); 6] = [|s| s.shown[0] = !s.shown[0], |s| s.shown[1] = !s.shown[1], |s| s.shown[2] = !s.shown[2],
                                      |s| s.shown[3] = !s.shown[3], |s| s.shown[4] = !s.shown[4], |s| s.shown[5] = !s.shown[5]];
/// Each tooltip's dismissal, as the oracle's `onDismiss`.
const DISMISS: [fn(&mut State); 6] = [|s| { s.log.push("plain_dismissed"); s.shown[0] = false }, |s| { s.log.push("header_dismissed"); s.shown[1] = false },
    |s| { s.log.push("secondary_dismissed"); s.shown[2] = false }, |s| { s.log.push("link_dismissed"); s.shown[3] = false },
    |s| { s.log.push("long_dismissed"); s.shown[4] = false }, |s| { s.log.push("narrow_dismissed"); s.shown[5] = false }];
/// Each tooltip's Got It action.
const PRIMARY: [fn(&mut State); 6] = [|s| s.log.push("gic_plain_primary"), |s| s.log.push("gic_header_primary"), |s| s.log.push("gic_secondary_primary"),
    |s| s.log.push("gic_link_primary"), |s| s.log.push("gic_long_primary"), |s| s.log.push("gic_narrow_primary")];

/// What tooltip `i` holds.
fn content(i: usize) -> GotItContent<State> {
    let n = TIPS[i].name;
    let primary = Some(GotItButton { key: k(n, "primary").into(), label: "Got It".into(), action: Rc::new(PRIMARY[i]) });
    let body = match n { "long" => LONG, "narrow" => NARROW, _ => BODY };
    GotItContent {
        body_key: k(n, "body").into(), body: body.into(),
        header: (n == "header").then(|| (k(n, "header").into(), "Keyboard navigation".into())),
        icon_or_step: (n == "header").then(|| (k(n, "step").into(), GotItIconOrStep::Step(1))),
        link: (n == "link").then(|| GotItLink::Regular { key: k(n, "link").into(), label: "Learn more".into(), action: Rc::new(|s: &mut State| s.log.push("gic_link_link")) }),
        primary,
        secondary: (n == "secondary").then(|| GotItButton { key: k(n, "secondary").into(), label: "Skip".into(), action: Rc::new(|s: &mut State| s.log.push("gic_secondary_secondary")) }),
        max_width: (n == "narrow").then_some(200.0),
        timeout: None,
        image: None,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let mut area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    for (i, tip) in TIPS.iter().enumerate() {
        area = area.child(rune::row().absolute(tip.at.0, tip.at.1).child(button(s, &t, k(tip.name, "open"), tip.label, ButtonKind::Outlined, true, TOGGLES[i])));
    }
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    for (i, tip) in TIPS.iter().enumerate() {
        if !s.shown[i] { continue }
        let c = content(i);
        let theme = t.clone();
        let inner = move |s: &State, cx: &Cx<State>| got_it_content(s, cx, &theme, &s.icons, scale, &c, DISMISS[i]);
        root = root.child(got_it_balloon(s, cx, &t.got_it_tooltip, k(tip.name, ""), k(tip.name, "open"), Some(k(tip.name, "box").into()),
            GotItBalloonPosition::Below, (0.0, 1.0), 0.0, inner));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_content";
    const SIZE: (f32, f32) = (760.0, 620.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (i, tip) in TIPS.iter().enumerate() { into.insert(format!("gic_{}_shown", tip.name), self.shown[i].into()); }
        into.insert("log".into(), self.log.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// After each step of `scenarios/got_it_content/{name}.json`: what is focused and what ran.
    fn steps(name: &str) -> Vec<(Option<String>, Vec<String>)> {
        let path = format!("{}/../../scenarios/got_it_content/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        obs.iter().map(|o| (o["focused"].as_str().map(str::to_owned), o["log"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())).collect()
    }

    fn t(focused: Option<&str>, log: &[&str]) -> (Option<String>, Vec<String>) { (focused.map(str::to_owned), log.iter().map(|c| c.to_string()).collect()) }

    /// Each scenario as the headless oracle measures Jewel's: Got It and Skip run their action and
    /// then the dismissal, and the link only its action. A press on one of the tooltip's controls
    /// focuses it, and when the tooltip is dismissed the button that opened it has the focus again.
    #[test]
    fn the_tooltips_actions_and_focus_are_jewels() {
        let open = |n: &str| Some(k(n, "open"));
        assert_eq!(steps("plain"), [t(open("plain"), &[]), t(open("plain"), &["gic_plain_primary", "plain_dismissed"])]);
        assert_eq!(steps("link"), [t(open("link"), &[]), t(open("link"), &[]), t(Some("gic_link_link"), &["gic_link_link"])]);
        let (sec, primary) = (open("secondary"), Some("gic_secondary_primary"));
        assert_eq!(steps("secondary"), [t(sec, &[]), t(sec, &[]), t(primary, &[]), t(primary, &[]), t(primary, &[]),
            t(sec, &["gic_secondary_secondary", "secondary_dismissed"])]);
    }
}
