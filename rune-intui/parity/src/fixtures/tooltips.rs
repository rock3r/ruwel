//! Tooltips: the harness fixture for Jewel's `Tooltip` (#280), the same layout and keys as the Jewel
//! oracle's `TooltipsFixture.kt`. A light half and a dark half each have an outlined Settings button
//! in a tooltip area, and the light half a plain label in one too; resting the pointer on one shows
//! its tooltip after the show delay, at the pointer. The tooltip waits on the clock, so the fixture is timed (#282): the poll hook steps the
//! tooltips' timers on the frame clock. Scenarios: `scenarios/tooltips/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ButtonKind, HasIx, Ix, Theme, TooltipState, button, tooltip_area, tooltip_popup, tooltip_text};
use serde_json::{Map, Value};

pub struct State {
    pub ix: Ix,
    pub light: TooltipState,
    pub dark: TooltipState,
    pub label: TooltipState,
    pub slider: TooltipState,
    /// The slider's value, as in the oracle.
    pub value: f32,
    pub clicks: u32,
    /// The tooltips' next deadline, in ms, for the poll to wake at.
    next_ms: Option<f64>,
}
impl Default for State {
    /// The slider starts at 0.5, as in the oracle.
    fn default() -> Self {
        State { ix: Ix::default(), light: TooltipState::default(), dark: TooltipState::default(), label: TooltipState::default(),
                slider: TooltipState::default(), value: 0.5, clicks: 0, next_ms: None }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The keys of one half: the button, the tooltip's popup and its text.
struct Keys { button: &'static str, tip: &'static str, text: &'static str }
const LIGHT: Keys = Keys { button: "tt_button", tip: "tt_tip", text: "tt_text" };
const DARK: Keys = Keys { button: "dark_tt_button", tip: "dark_tt_tip", text: "dark_tt_text" };
/// The tooltip's text, as in the oracle.
const TEXT: &str = "Opens the project settings";
/// The label with a tooltip in the light half, and its tooltip's text.
const LABEL: &str = "Label";
/// Long enough to wrap: a tooltip is at most as wide as the window, and its lines are the default
/// style's line height apart.
const LABEL_TEXT: &str = "Explains the label in a sentence that is long enough to wrap onto a second line of its tooltip";
/// The slider's tooltip's text.
const SLIDER_TEXT: &str = "Sets the value";

fn half(s: &State, dark: bool, scale: f32) -> El {
    let (t, k) = if dark { (&Theme::dark(), &DARK) } else { (&Theme::light(), &LIGHT) };
    let state_mut: fn(&mut State) -> &mut TooltipState = if dark { |s| &mut s.dark } else { |s| &mut s.light };
    let settings = button(s, t, k.button, "Settings", ButtonKind::Outlined, true, |s| s.clicks += 1);
    let mut items = row().gap(16.0).center_y().child(tooltip_area(&t.tooltip, state_mut, settings));
    if !dark {
        // Content that takes no press: a press on it hides its tooltip all the same.
        let label = row().key("tt_label").label(LABEL)
            .child(ruwel::wrapping::wrapping_text(&t.default_text_style, scale, LABEL).color(t.global_colors.text.normal));
        items = items.child(tooltip_area(&t.tooltip, |s: &mut State| &mut s.label, label));
    }
    let mut half = col().w_full().grow(1.0).fill(t.global_colors.panel_background).padding(16.0).gap(16.0).child(items);
    if !dark {
        // A control with a drag of its own: a press on it hides its tooltip too.
        let slider = ruwel::slider(s, t, "tt_slider", "Value", s.value, (0.0, 1.0), 0, true, |s: &mut State, v| s.value = v, |_| {}).w(160.0);
        half = half.child(tooltip_area(&t.tooltip, |s: &mut State| &mut s.slider, slider));
    }
    half
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let mut root = col().w_full().h_full().child(half(s, false, scale)).child(half(s, true, scale));
    for dark in [false, true] {
        let (t, k, st) = if dark { (Theme::dark(), &DARK, &s.dark) } else { (Theme::light(), &LIGHT, &s.light) };
        let text = k.text;
        // Keyed as the oracle's test tag on Jewel's Text, named by its text as Compose names it.
        if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, k.button, k.tip, st, || rune::row().shrink().key(text).label(TEXT).child(tooltip_text(&t, &t.tooltip, scale, TEXT))) {
            root = root.child(p);
        }
    }
    let t = Theme::light();
    if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "tt_label", "tt_label_tip", &s.label,
        || rune::row().shrink().key("tt_label_text").label(LABEL_TEXT).child(tooltip_text(&t, &t.tooltip, scale, LABEL_TEXT))) {
        root = root.child(p);
    }
    if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "tt_slider", "tt_slider_tip", &s.slider,
        || rune::row().shrink().key("tt_slider_text").label(SLIDER_TEXT).child(tooltip_text(&t, &t.tooltip, scale, SLIDER_TEXT))) {
        root = root.child(p);
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "tooltips";
    const SIZE: (f32, f32) = (360.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        let (clock, presses) = (clock_ms / 1000.0, self.ix.presses);
        let (light, l_next) = self.light.poll(&Theme::light().tooltip, clock, presses);
        let (dark, d_next) = self.dark.poll(&Theme::dark().tooltip, clock, presses);
        let (label, b_next) = self.label.poll(&Theme::light().tooltip, clock, presses);
        let (slider, s_next) = self.slider.poll(&Theme::light().tooltip, clock, presses);
        self.next_ms = [l_next, d_next, b_next, s_next].into_iter().flatten().reduce(f64::min).map(|t| t * 1000.0);
        light || dark || label || slider
    }
    fn next_tick_ms(&self) -> Option<f64> { self.next_ms }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks".into(), self.clicks.into());
        into.insert("value".into(), self.value.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    fn scenario(name: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{}/../../scenarios/tooltips/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
    }

    /// Whether the light tooltip shows after each step of the scenario `name`.
    fn shown(name: &str) -> Vec<bool> {
        let sc = scenario(name);
        let steps = sc["steps"].as_array().unwrap().len();
        (1..=steps).map(|n| {
            let mut part = sc.clone();
            // A clock step of 0 ms keeps a prefix timed and moves nothing.
            let mut steps = sc["steps"].as_array().unwrap()[..n].to_vec();
            steps.push(serde_json::json!({"op": "clock", "ms": 0}));
            part["steps"] = Value::Array(steps);
            let (_, rt) = play::<State>(&part);
            let p = rt.state.ix.presses;
            rt.state.light.visible(p) || rt.state.dark.visible(p) || rt.state.label.visible(p) || rt.state.slider.visible(p)
        }).collect()
    }

    #[test]
    fn the_tooltip_shows_and_hides_as_jewels_does() {
        assert_eq!(shown("show"), vec![false, false, true, true, false, true]);
        assert_eq!(shown("press_and_leave"), vec![false, true, false, false, true, false, false, false, true]);
        assert_eq!(shown("auto_hide"), vec![false, true, true, false, false, false]);
        assert_eq!(shown("label_press"), vec![false, true, false, false, false, false, false, true]);
        assert_eq!(shown("slider_press"), vec![false, true, false, false, false, false]);
    }
}
