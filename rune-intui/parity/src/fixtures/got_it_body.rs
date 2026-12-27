//! Got It body: the harness fixture for a Got It tooltip's rich body (`ruwel::got_it::GotItBody`),
//! the same layout and keys as the Jewel oracle's `GotItBodyFixture.kt`. Two buttons each open a
//! tooltip below them, with no buttons: one line with a bold word and a link, and a body that
//! wraps, with a bold phrase and a link. Each link's action goes into the log.
//! Scenarios: `scenarios/got_it_body/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, GotItBody, GotItContent, GotItTooltip, got_it_tooltip};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub rich: bool,
    pub long: bool,
    /// What ran, in order: each link's action.
    pub log: Vec<&'static str>,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), rich: false, long: false, log: Vec::new() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A tooltip keyed `gib2_<name>` with `body`, below its button, with no buttons.
fn tip(name: &str, body: GotItBody<State>) -> GotItTooltip<State> {
    let (key, anchor, body_key, container) = match name {
        "rich" => ("gib2_rich", "gib2_rich_open", "gib2_rich_body", "gib2_rich_box"),
        _ => ("gib2_long", "gib2_long_open", "gib2_long_body", "gib2_long_box"),
    };
    GotItTooltip {
        key: key.into(), anchor_key: anchor.into(), container_key: Some(container.into()),
        content: GotItContent { body_key: body_key.into(), body, header: None, icon_or_step: None, link: None, primary: None, secondary: None, max_width: None, timeout: None, image: None },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    let rich = tip("rich", GotItBody::default().append("Press ").bold("Tab").append(" to move on, or ")
        .link("gib2_rich_link", "see the shortcuts", |s: &mut State| s.log.push("rich_link")).append("."));
    let long = tip("long", GotItBody::default().append("Fields that are disabled are skipped, and ")
        .bold("a field with an error keeps the focus").append(" until the error is fixed. ")
        .link("gib2_long_link", "Learn about validation", |s: &mut State| s.log.push("long_link")).append(" before you start."));
    let (rich_anchor, rich_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.rich, &rich, |s| s.rich = false,
        button(s, &t, "gib2_rich_open", "Rich", ButtonKind::Outlined, true, |s: &mut State| s.rich = !s.rich));
    let (long_anchor, long_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.long, &long, |s| s.long = false,
        button(s, &t, "gib2_long_open", "Long", ButtonKind::Outlined, true, |s: &mut State| s.long = !s.long));
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().absolute(20.0, 20.0).child(rich_anchor))
        .child(row().absolute(20.0, 140.0).child(long_anchor));
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    for b in [rich_balloon, long_balloon].into_iter().flatten() { root = root.child(b) }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_body";
    const SIZE: (f32, f32) = (520.0, 300.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("gib2_rich_shown".into(), self.rich.into());
        into.insert("gib2_long_shown".into(), self.long.into());
        into.insert("log".into(), self.log.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// After each step of `scenarios/got_it_body/{name}.json`: the focus and the log.
    fn steps(name: &str) -> Vec<(Option<String>, Vec<String>)> {
        let path = format!("{}/../../scenarios/got_it_body/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        obs.iter().map(|o| (o["focused"].as_str().map(str::to_owned), o["log"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())).collect()
    }

    fn t(focused: &str, log: &[&str]) -> (Option<String>, Vec<String>) { (Some(focused.to_owned()), log.iter().map(|c| c.to_string()).collect()) }

    /// As the headless oracle measures Jewel's: a click on a link in the body runs its action, on
    /// one line and on the third line of a wrapped body, and the focus stays on the button that
    /// opened the tooltip.
    #[test]
    fn the_bodys_links_are_jewels() {
        let (r, l) = ("gib2_rich_open", "gib2_long_open");
        assert_eq!(steps("rich_link"), [t(r, &[]), t(r, &[]), t(r, &["rich_link"]), t(r, &["rich_link"])]);
        assert_eq!(steps("long_link"), [t(l, &[]), t(l, &["long_link"])]);
    }
}
