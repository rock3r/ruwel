//! Tooltip text field: a Ruwel text field in a tooltip area (#285), the same layout and keys as the
//! Jewel oracle's `TooltipTextFieldFixture.kt`. A press in the field hides its tooltip, as a press on
//! any other content of Jewel's tooltip area does. The field's text input takes its presses itself,
//! so the field asks Rune for them (`input_press_drags`, rune-input-requests.patch). The field
//! has a fixture of its own, apart from `tooltips`, because Ruwel's text field does not yet match
//! Jewel's (#6). The tooltip waits on the clock, so the fixture is timed (#282). Scenarios:
//! `scenarios/tooltip_text_field/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col};
use ruwel::{HasIx, Ix, Theme, TooltipState, text_field, tooltip_area, tooltip_popup, tooltip_text};
use serde_json::{Map, Value};

pub struct State {
    pub ix: Ix,
    pub tip: TooltipState,
    /// The field's text, empty as in the oracle.
    pub edit: TextEdit,
    /// The tooltip's next deadline, in ms, for the poll to wake at.
    next_ms: Option<f64>,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), tip: TooltipState::default(), edit: TextEdit::new(""), next_ms: None } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The tooltip's text, as in the oracle.
const TEXT: &str = "Type a name";
/// The field's width, as the oracle's `Modifier.width(120.dp)`.
const WIDTH: f32 = 120.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let t = Theme::light();
    // Jewel's minimum size is a default (`defaultMinSize`), which a set width overrides, so the
    // field takes the set width also below Ruwel's minimum.
    let field = text_field(s, &t, "ttf_field", &s.edit, "", true, |s: &mut State| &mut s.edit).w(WIDTH).min_w(WIDTH);
    let mut root = col().w_full().h_full().fill(t.global_colors.panel_background).padding(16.0)
        .child(tooltip_area(&t.tooltip, |s: &mut State| &mut s.tip, field));
    if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "ttf_field", "ttf_tip", &s.tip,
        || rune::row().shrink().key("ttf_text").label(TEXT).child(tooltip_text(&t, &t.tooltip, scale, TEXT))) {
        root = root.child(p);
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "tooltip_text_field";
    const SIZE: (f32, f32) = (240.0, 120.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        let (changed, next) = self.tip.poll(&Theme::light().tooltip, clock_ms / 1000.0, self.ix.presses);
        self.next_ms = next.map(|t| t * 1000.0);
        changed
    }
    fn next_tick_ms(&self) -> Option<f64> { self.next_ms }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("text".into(), self.edit.text.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// Whether the tooltip shows after each step of the scenario `name`.
    fn shown(name: &str) -> Vec<bool> {
        let path = format!("{}/../../scenarios/tooltip_text_field/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let steps = sc["steps"].as_array().unwrap().len();
        (1..=steps).map(|n| {
            let mut part = sc.clone();
            // A clock step of 0 ms keeps a prefix timed and moves nothing.
            let mut steps = sc["steps"].as_array().unwrap()[..n].to_vec();
            steps.push(serde_json::json!({"op": "clock", "ms": 0}));
            part["steps"] = Value::Array(steps);
            let (_, rt) = play::<State>(&part);
            rt.state.tip.visible(rt.state.ix.presses)
        }).collect()
    }

    /// The steps Jewel 0.42 takes, measured with the headless oracle (#285): the press hides the
    /// tooltip, no wait starts while it is held or after the release alone, and the next move starts
    /// one. Jewel 0.43 shows it again after the release, which Ruwel does not copy (#482,
    /// docs/JEWEL_FINDINGS.md). This fails without rune-input-requests.patch: the tooltip stays through the press.
    #[test]
    fn a_press_in_the_text_field_hides_its_tooltip_as_jewels_does() {
        assert_eq!(shown("field_press"), vec![false, true, false, false, false, false, false, true]);
    }

    /// Whether the field is focused after each step of the scenario `name`.
    fn focused(name: &str) -> Vec<bool> {
        let path = format!("{}/../../scenarios/tooltip_text_field/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        obs.iter().map(|o| o["focused"] == "ttf_field").collect()
    }

    /// When the empty field takes the focus, measured with the headless oracle (#292): on the
    /// release inside it, and never for a press that leaves it or starts outside it. This fails
    /// without `input_focus_empty_on_release`: Rune focuses the field when the press goes down.
    #[test]
    fn the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does() {
        let none = vec![false; 8];
        assert_eq!(focused("field_press"), vec![false, false, false, false, true, true, true, true]);
        assert_eq!(focused("field_drag_inside"), vec![false, false, false, false, false, false, true, true]);
        assert_eq!(focused("field_drag_out"), none);
        assert_eq!(focused("field_drag_in"), none);
    }
}
