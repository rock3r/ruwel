//! Overlay scroll indicators: Ruwel's scroll indicator that shows while its content scrolls, in a light
//! half and a dark half. Each half has one in macOS's style, one there that stays once it shows
//! (`keep_visible`), and one in the style of Windows and Linux. The same layout and keys as the Jewel
//! oracle's `OverlayIndicatorsFixture.kt`. The fixture is timed (#282), for how long the pointer rests on a
//! track before it expands, how long it stays expanded and how long the thumb shows after. A wheel takes time
//! of its own, so the `scroll_indicators` fixture scrolls instead. Scenarios: `scenarios/overlay_indicators/`.
use super::Spec;
use super::scroll_indicators::{keys, rows};
use rune::{Cx, El, ScrollSpec, col, row};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, IndicatorOptions, Ix, Scrolls, Theme, scroll_indicator};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub scrolls: Scrolls }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let mut root = col().w_full().h_full();
    for (t, p) in [(Theme::light(), ""), (Theme::dark(), "dark_")] {
        let on = |name: &str, platform, keep_visible| {
            let key = format!("{p}{name}");
            let style = t.scrollbar.style(platform, VisibilityKind::WhenScrolling, TrackClickBehavior::JumpToSpot);
            scroll_indicator(s, cx, scale, keys(&key), &style, IndicatorOptions { keep_visible, ..Default::default() }, col().scroll(ScrollSpec::default()), rows(&t, &key, 10)).w(120.0).h(96.0)
        };
        root = root.child(row().w_full().h(120.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
            .child(on("oi_mac", ScrollbarPlatform::MacOs, false))
            .child(on("oi_keep", ScrollbarPlatform::MacOs, true))
            .child(on("oi_win", ScrollbarPlatform::WindowsAndLinux, false)));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "overlay_indicators";
    const SIZE: (f32, f32) = (408.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
