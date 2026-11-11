//! Scrollable containers: Ruwel's scrollable containers in a light block and a dark block, each
//! with a vertical container with an always visible scrollbar over ten rows, one with a
//! when-scrolling scrollbar over the same rows, an always visible one over three rows that fit, and
//! a horizontal one with an always visible scrollbar over eight columns. The same layout and keys
//! as the Jewel oracle's `ScrollContainersFixture.kt`, with macOS scrollbar styles whatever the host:
//! a press on the track jumps there in the light block, and pages in the dark one. Every row and
//! column is keyed, those the viewports hide wholly or in part too, so the parity check compares
//! both trees' clipped bounds (#181). Scenarios: `scenarios/scroll_containers/`.

use super::Spec;
use rune::{Cx, El, col, row, text};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, ScrollKeys, Scrolls, Theme, horizontally_scrollable_container, vertically_scrollable_container};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub scrolls: Scrolls }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}

/// A container's keys: the container, its content and its scrollbar.
macro_rules! keys {
    ($k:literal) => { ScrollKeys { container: $k, content: concat!($k, "_content"), scrollbar: concat!($k, "_scrollbar") } };
}
/// Each block's containers, light then dark: always visible, when scrolling, short, horizontal.
const KEYS: [[ScrollKeys; 4]; 2] = [
    [keys!("v_always"), keys!("v_when"), keys!("v_short"), keys!("h_always")],
    [keys!("dark_v_always"), keys!("dark_v_when"), keys!("dark_v_short"), keys!("dark_h_always")],
];

/// `Text("Row n", Modifier.fillMaxWidth().height(24.dp).padding(start = 8.dp))`.
fn rows(t: &Theme, key: &str, count: usize) -> El {
    let mut c = col().w_full();
    for n in 1..=count {
        // A keyed row named by its text, as the oracle tags the text's own node, which has no role.
        let label = format!("Row {n}");
        c = c.child(row().key(format!("{key}_row_{n}")).label(label.clone()).w_full().h(24.0).pl(8.0).items_start()
            .child(text(label).font(t.body()).rounded_lines().color(t.content_color)));
    }
    c
}

fn block(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let [always, when, short, horizontal] = KEYS[dark as usize];
    // A press on the track jumps there in the light block, and pages in the dark one.
    let click = if dark { TrackClickBehavior::NextPage } else { TrackClickBehavior::JumpToSpot };
    let style = |v| t.scrollbar.style(ScrollbarPlatform::MacOs, v, click);
    let vertical = |keys: ScrollKeys, v, n| vertically_scrollable_container(s, cx, t, scale, keys, &style(v), rows(t, keys.container, n)).w(120.0).h(120.0);
    let mut columns = row().h_full();
    for n in 1..=8 {
        let label = format!("Column {n}");
        columns = columns.child(col().key(format!("{}_col_{n}", horizontal.container)).label(label.clone()).w(80.0).h_full().pl(8.0).pt(8.0).items_start()
            .child(text(label).font(t.body()).rounded_lines().color(t.content_color)));
    }
    col().w_full().h(240.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
        .child(row().gap(12.0)
            .child(vertical(always, VisibilityKind::AlwaysVisible, 10))
            .child(vertical(when, VisibilityKind::WhenScrolling, 10))
            .child(vertical(short, VisibilityKind::AlwaysVisible, 3)))
        .child(horizontally_scrollable_container(s, cx, t, scale, horizontal, &style(VisibilityKind::AlwaysVisible), columns).w_full().h(60.0))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(s, cx, false, scale)).child(block(s, cx, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "scroll_containers";
    const SIZE: (f32, f32) = (440.0, 480.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for keys in KEYS.iter().flatten() {
            let offset = self.scrolls.offset(keys.container);
            into.insert(format!("{}_offset", keys.container), offset.into());
        }
    }
}
