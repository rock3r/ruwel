//! Got It behaviour: the harness fixture for what Jewel's `GotItTooltip` does on Escape and when it
//! shows (`ruwel::got_it::got_it_tooltip`), the same layout and keys as the Jewel oracle's
//! `GotItBehaviourFixture.kt`. An Escape button opens a tooltip with a Got It button below it; a
//! list combo box is the anchor of a second tooltip, without buttons, which the Combo tip button
//! beside it shows. `on_show`, `on_escape` and `on_dismiss` go into the log.
//! Scenarios: `scenarios/got_it_behaviour/`.
use std::rc::Rc;
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, GotItButton, GotItContent, GotItTooltip, got_it_tooltip};
use ruwel::{ButtonKind, HasIx, Icons, Ix, ListComboBoxProps, ListComboState, Theme, button, list_combo_box, list_combo_box_popup, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub escape: bool,
    pub combo: bool,
    pub list: ListComboState,
    /// What ran, in order: each tooltip's `<name>_shown`, `<name>_escape` and `<name>_dismissed`.
    pub log: Vec<&'static str>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), escape: false, combo: false, list: ListComboState::default(), log: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const BODY: &str = "Press Tab to move to the next field.";
const ITEMS: &[&str] = &["Alpha", "Beta", "Gamma"];
const LIST: ListComboBoxProps<State> = ListComboBoxProps::new("gib_combo_field", "gib_list", true, ITEMS, |s| &s.list, |s| &mut s.list);

/// A tooltip below `anchor_key`, keyed `gib_<name>`, with a Got It button when `primary` has one.
fn tip(name: &'static str, anchor_key: &'static str, primary: Option<GotItButton<State>>, on_show: fn(&mut State), on_escape: fn(&mut State)) -> GotItTooltip<State> {
    let (key, body_key, container) = match name {
        "escape" => ("gib_escape", "gib_escape_body", "gib_escape_box"),
        _ => ("gib_combo", "gib_combo_body", "gib_combo_box"),
    };
    GotItTooltip {
        key: key.into(), anchor_key: anchor_key.into(), container_key: Some(container.into()),
        content: GotItContent { body_key: body_key.into(), body: BODY.into(), header: None, icon_or_step: None, link: None, primary, secondary: None, max_width: None, timeout: None, image: None },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0,
        on_escape: Some(Rc::new(on_escape)), on_show: Some(Rc::new(on_show)),
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    let escape_tip = tip("escape", "gib_escape_open", Some(GotItButton { key: "gib_escape_primary".into(), label: "Got It".into(), action: Rc::new(|s: &mut State| s.log.push("gib_escape_primary")) }),
        |s| s.log.push("escape_shown"), |s| s.log.push("escape_escape"));
    let combo_tip = tip("combo", "gib_combo_field", None, |s| s.log.push("combo_shown"), |s| s.log.push("combo_escape"));
    let escape_button = button(s, &t, "gib_escape_open", "Escape", ButtonKind::Outlined, true, |s: &mut State| s.escape = !s.escape);
    let (escape_anchor, escape_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.escape, &escape_tip,
        |s| { s.log.push("escape_dismissed"); s.escape = false }, escape_button);
    let field = list_combo_box(s, &t, Some(&s.icons), scale, LIST).w(120.0);
    let (combo_anchor, combo_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.combo, &combo_tip,
        |s| { s.log.push("combo_dismissed"); s.combo = false }, field);
    let combo_button = button(s, &t, "gib_combo_open", "Combo tip", ButtonKind::Outlined, true, |s: &mut State| s.combo = !s.combo);
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().absolute(20.0, 20.0).child(escape_anchor))
        .child(row().absolute(20.0, 160.0).child(combo_anchor))
        .child(row().absolute(280.0, 160.0).child(combo_button));
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    if s.list.open { root = root.child(list_combo_box_popup(s, cx, &t, LIST)) }
    for b in [escape_balloon, combo_balloon].into_iter().flatten() { root = root.child(b) }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_behaviour";
    const SIZE: (f32, f32) = (520.0, 300.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("gib_escape_shown".into(), self.escape.into());
        into.insert("gib_combo_shown".into(), self.combo.into());
        into.insert("gib_list_open".into(), self.list.open.into());
        into.insert("log".into(), self.log.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// After each step of `scenarios/got_it_behaviour/{name}.json`: the focus and the log.
    fn steps(name: &str) -> Vec<(Option<String>, Vec<String>)> {
        let path = format!("{}/../../scenarios/got_it_behaviour/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        obs.iter().map(|o| (o["focused"].as_str().map(str::to_owned), o["log"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())).collect()
    }

    fn t(focused: &str, log: &[&str]) -> (Option<String>, Vec<String>) { (Some(focused.to_owned()), log.iter().map(|c| c.to_string()).collect()) }

    /// As the headless oracle measures Jewel's: onShow when the tooltip opens, and Escape on the
    /// focused anchor runs onEscapePress and then onDismiss; opened again, onShow runs again.
    #[test]
    fn escape_and_on_show_are_jewels() {
        let o = "gib_escape_open";
        assert_eq!(steps("escape"), [t(o, &["escape_shown"]), t(o, &["escape_shown", "escape_escape", "escape_dismissed"])]);
        assert_eq!(steps("reshow"), [t(o, &["escape_shown"]), t(o, &["escape_shown", "escape_escape", "escape_dismissed"]),
            t(o, &["escape_shown", "escape_escape", "escape_dismissed", "escape_shown"])]);
    }

    /// With the anchor's combo box list open, the anchor sees Escape first, as Jewel's preview does
    /// (#336): the first Escape dismisses the tooltip and leaves the list open, the second closes it.
    #[test]
    fn escape_reaches_the_anchor_before_its_combo_box() {
        let (f, b) = ("gib_combo_field", "gib_combo_open");
        let done = ["combo_shown", "combo_escape", "combo_dismissed"];
        assert_eq!(steps("combo"), [t(b, &["combo_shown"]), t(f, &["combo_shown"]), t(f, &done), t(f, &done)]);
        let path = format!("{}/../../scenarios/got_it_behaviour/combo.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let open: Vec<bool> = play::<State>(&sc).0.iter().map(|o| o["gib_list_open"].as_bool().unwrap()).collect();
        assert_eq!(open, [false, true, true, false]);
    }

    /// The anchor keeps its own keys while its tooltip shows: Space clicks the focused button, which
    /// hides the tooltip without a dismissal, as in Jewel.
    #[test]
    fn the_anchor_keeps_its_own_keys() {
        let o = "gib_escape_open";
        assert_eq!(steps("space"), [t(o, &["escape_shown"]), t(o, &["escape_shown"])]);
        let path = format!("{}/../../scenarios/got_it_behaviour/space.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let shown: Vec<bool> = play::<State>(&sc).0.iter().map(|o| o["gib_escape_shown"].as_bool().unwrap()).collect();
        assert_eq!(shown, [true, false], "Space clicked the button");
    }
}
