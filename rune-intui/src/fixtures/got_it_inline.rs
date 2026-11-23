//! Got It inline: the harness fixture for the code, icons and browser links set in a Got It
//! tooltip's body (`ruwel::got_it::GotItBody::code`, `icon` and `browser_link`), the same layout
//! and keys as the Jewel oracle's `GotItInlineFixture.kt`. Three buttons each open a tooltip below
//! them, with no buttons: code, an icon and a browser link on one line; code that wraps onto the
//! second line of a body 200 pt wide; and the same two lines in plain text.
//! Scenarios: `scenarios/got_it_inline/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, GotItBody, GotItContent, GotItTooltip, got_it_tooltip};
use ruwel::{ButtonKind, HasIx, Icons, IconHints, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub mixed: bool,
    pub wrap: bool,
    pub plain: bool,
    /// What ran, in order: the browser link's action.
    pub log: Vec<&'static str>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), mixed: false, wrap: false, plain: false, log: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A tooltip keyed `gii_<name>` with `body`, below its button, with no buttons.
fn tip(name: &'static str, body: GotItBody<State>, max_width: Option<f32>) -> GotItTooltip<State> {
    let (key, anchor, body_key, container) = match name {
        "mixed" => ("gii_mixed", "gii_mixed_open", "gii_mixed_body", "gii_mixed_box"),
        "wrap" => ("gii_wrap", "gii_wrap_open", "gii_wrap_body", "gii_wrap_box"),
        _ => ("gii_plain", "gii_plain_open", "gii_plain_body", "gii_plain_box"),
    };
    GotItTooltip {
        key: key.into(), anchor_key: anchor.into(), container_key: Some(container.into()),
        content: GotItContent { body_key: body_key.into(), body, header: None, icon_or_step: None, link: None, primary: None, secondary: None, max_width, timeout: None, image: None },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    // Jewel's `AllIconsKeys.Actions.Execute`, drawn by `Icon` in its 1 em box.
    let run = |icons: &Icons, hints: &IconHints, scale: f32| icons.icon_themed("expui/run/run.svg", hints, 13.0, scale)
        .size(13.0, 13.0).role("image").label("Run");
    let mixed = tip("mixed", GotItBody::default().append("Run ").code("gradle build").append(" ").icon(Some("Run"), run).append(" or ")
        .browser_link("gii_mixed_link", "read the guide", |s: &mut State| s.log.push("mixed_link")), None);
    let wrap = tip("wrap", GotItBody::default().append("Settings are in the project's ").code("settings.gradle.kts").append(" file."), Some(200.0));
    let plain = tip("plain", GotItBody::default().append("Settings are in the project's settings.gradle.kts file."), Some(200.0));
    let (mixed_anchor, mixed_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.mixed, &mixed, |s| s.mixed = false,
        button(s, &t, "gii_mixed_open", "Mixed", ButtonKind::Outlined, true, |s: &mut State| s.mixed = !s.mixed));
    let (wrap_anchor, wrap_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.wrap, &wrap, |s| s.wrap = false,
        button(s, &t, "gii_wrap_open", "Wrap", ButtonKind::Outlined, true, |s: &mut State| s.wrap = !s.wrap));
    let (plain_anchor, plain_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.plain, &plain, |s| s.plain = false,
        button(s, &t, "gii_plain_open", "Plain", ButtonKind::Outlined, true, |s: &mut State| s.plain = !s.plain));
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().absolute(20.0, 20.0).child(mixed_anchor))
        .child(row().absolute(20.0, 140.0).child(wrap_anchor))
        .child(row().absolute(280.0, 140.0).child(plain_anchor));
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    for b in [mixed_balloon, wrap_balloon, plain_balloon].into_iter().flatten() { root = root.child(b) }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_inline";
    const SIZE: (f32, f32) = (520.0, 300.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("gii_mixed_shown".into(), self.mixed.into());
        into.insert("gii_wrap_shown".into(), self.wrap.into());
        into.insert("gii_plain_shown".into(), self.plain.into());
        into.insert("log".into(), self.log.clone().into());
    }
}
