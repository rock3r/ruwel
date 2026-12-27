//! Got It image: the harness fixture for a Got It tooltip with an image (`ruwel::got_it::GotItImage`),
//! the same layout and keys as the Jewel oracle's `GotItImageFixture.kt`. Two buttons each open a
//! tooltip below them, with no buttons: a bordered image above one line of text, with a maximum
//! width of 200 pt that the image overrides, and an image with no border above a body that would
//! widen the tooltip to 328 pt without it. The image is `assets/got_it_image.png`, 300 by 140 px.
//! Scenarios: `scenarios/got_it_image/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::got_it::{GotItBalloonPosition, GotItContent, GotItImage, GotItTooltip, got_it_tooltip};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

const IMAGE: &[u8] = include_bytes!("../../../../assets/got_it_image.png");
const BORDER_TEXT: &str = "An image goes above the text.";
const PLAIN_TEXT: &str = "Without its image, this tip would take five lines at 280 dp and widen to 328 dp. \
    With the image, its text is as wide as the image, whatever its length, and it wraps there instead.";

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub border: bool,
    pub plain: bool,
    /// The image, decoded once.
    pub image: GotItImage,
}
impl Default for State {
    fn default() -> Self {
        let image = GotItImage::png("gim_image", IMAGE, Some("A sample image"), true).expect("the fixture's PNG");
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), border: false, plain: false, image }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A tooltip keyed `gim_<name>` with `text` under `image`, below its button, with no buttons.
fn tip(name: &str, text: &'static str, image: GotItImage, max_width: Option<f32>) -> GotItTooltip<State> {
    let (key, anchor, body_key, container) = match name {
        "border" => ("gim_border", "gim_border_open", "gim_border_body", "gim_border_box"),
        _ => ("gim_plain", "gim_plain_open", "gim_plain_body", "gim_plain_box"),
    };
    GotItTooltip {
        key: key.into(), anchor_key: anchor.into(), container_key: Some(container.into()),
        content: GotItContent { body_key: body_key.into(), body: text.into(), header: None, icon_or_step: None, link: None, primary: None, secondary: None,
            max_width, timeout: None, image: Some(image) },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::light();
    let scale = cx.env().scale;
    let border = tip("border", BORDER_TEXT, GotItImage { key: "gim_border_image".into(), ..s.image.clone() }, Some(200.0));
    let plain = tip("plain", PLAIN_TEXT, GotItImage { key: "gim_plain_image".into(), show_border: false, ..s.image.clone() }, None);
    let (border_anchor, border_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.border, &border, |s| s.border = false,
        button(s, &t, "gim_border_open", "Border", ButtonKind::Outlined, true, |s: &mut State| s.border = !s.border));
    let (plain_anchor, plain_balloon) = got_it_tooltip(s, cx, &t, &s.icons, scale, s.plain, &plain, |s| s.plain = false,
        button(s, &t, "gim_plain_open", "Plain", ButtonKind::Outlined, true, |s: &mut State| s.plain = !s.plain));
    // As in the other popup fixtures: a press on empty space keeps the focus, as in Compose.
    let area = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().absolute(20.0, 20.0).child(border_anchor))
        .child(row().absolute(380.0, 20.0).child(plain_anchor));
    let mut root = track_window_activation::<State>(col().w_full().h_full()).child(area);
    for b in [border_balloon, plain_balloon].into_iter().flatten() { root = root.child(b) }
    root
}

impl Spec for State {
    const NAME: &'static str = "got_it_image";
    const SIZE: (f32, f32) = (720.0, 340.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("gim_border_shown".into(), self.border.into());
        into.insert("gim_plain_shown".into(), self.plain.into());
    }
}
