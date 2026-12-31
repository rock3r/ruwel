//! Overlay scrollbars: Ruwel's vertically scrollable container with a scrollbar that shows while its
//! container scrolls, in a light half and a dark half. Each half has a container in macOS's style
//! and one in the style of Windows and Linux, over the same ten rows. The same layout and keys as
//! the Jewel oracle's `OverlayScrollbarsFixture.kt`. The fixture is timed (#282), for how long a
//! scrollbar stays after the pointer leaves it (#825). A wheel takes time of its own there, so the
//! `scroll_containers` fixture scrolls one instead. Scenarios: `scenarios/overlay_scrollbars/`.
use super::Spec;
use rune::{Cx, El, col, row, text};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, ScrollKeys, Scrolls, Theme, UiKey, vertically_scrollable_container};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub scrolls: Scrolls }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn rows(s: &State, cx: &Cx<State>, t: &Theme, key: String, platform: ScrollbarPlatform) -> El {
    let mut content = col().w_full();
    for n in 1..=10 {
        // A keyed row named by its text, as the oracle tags the text's own node, which has no role.
        let label = format!("Row {n}");
        content = content.child(row().key(format!("{key}_row_{n}")).label(label.clone()).w_full().h(24.0).pl(8.0).items_start()
            .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    }
    let keys = ScrollKeys { content: UiKey::from(format!("{key}_content")), scrollbar: UiKey::from(format!("{key}_scrollbar")), container: UiKey::from(key) };
    let style = t.scrollbar.style(platform, VisibilityKind::WhenScrolling, TrackClickBehavior::JumpToSpot);
    vertically_scrollable_container(s, cx, t, cx.env().scale, keys, &style, content).w(120.0).h(120.0)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut root = col().w_full().h_full();
    for (t, p) in [(Theme::light(), ""), (Theme::dark(), "dark_")] {
        root = root.child(row().w_full().h(144.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
            .child(rows(s, cx, &t, format!("{p}ov_mac"), ScrollbarPlatform::MacOs))
            .child(rows(s, cx, &t, format!("{p}ov_win"), ScrollbarPlatform::WindowsAndLinux)));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "overlay_scrollbars";
    const SIZE: (f32, f32) = (276.0, 288.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}
