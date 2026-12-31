//! Scrollable containers: Ruwel's scrollable containers in a light block and a dark block, each
//! with a vertical container with an always visible scrollbar over ten rows, one with a
//! when-scrolling scrollbar over the same rows, an always visible one over three rows that fit, and
//! a horizontal one with an always visible scrollbar over eight columns. The same layout and keys
//! as the Jewel oracle's `ScrollContainersFixture.kt`, with macOS scrollbar styles whatever the host:
//! a press on the track jumps there in the light block, and pages in the dark one. Below both
//! blocks, so the scenarios' places stay where they were, a light and a dark band each hold a
//! vertical container over ten rows with the style the host's preferences ask for. The oracle's take
//! Jewel's default style, so the two match only when Ruwel reads and maps the preferences as Jewel
//! does (#193). Last, a light and a dark band with a horizontal and a vertical container in a
//! right-to-left layout, and one so low that the shortest thumb fills its track (#802). Every row and
//! column is keyed, those the viewports hide wholly or in part too, so the parity check compares
//! both trees' clipped bounds (#181). Scenarios: `scenarios/scroll_containers/`.

use super::Spec;
use rune::{Cx, Direction, El, col, row, text};
use ruwel::theme::{ScrollbarPlatform, ScrollbarStyle, SystemScrollbars, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, ScrollKeys, Scrolls, Theme, horizontally_scrollable_container, vertically_scrollable_container};
use serde_json::{Map, Value};

pub struct State {
    pub ix: Ix,
    pub scrolls: Scrolls,
    /// The host's scrollbar preferences, read when the fixture starts: Rune gives a headless run
    /// fixed preferences, and the oracle reads the host's.
    pub system: SystemScrollbars,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), scrolls: Scrolls::default(), system: SystemScrollbars::from_host() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}

/// A container's keys: the container, its content and its scrollbar.
macro_rules! keys {
    ($k:literal) => { ScrollKeys { container: ruwel::UiKey::lit($k), content: ruwel::UiKey::lit(concat!($k, "_content")), scrollbar: ruwel::UiKey::lit(concat!($k, "_scrollbar")) } };
}
/// Each block's containers, light then dark: always visible, when scrolling, short, horizontal,
/// the system's, the two in a right-to-left layout, and the low one.
const KEYS: [[ScrollKeys; 8]; 2] = [
    [keys!("v_always"), keys!("v_when"), keys!("v_short"), keys!("h_always"), keys!("v_system"), keys!("h_rtl"), keys!("v_rtl"), keys!("v_low")],
    [keys!("dark_v_always"), keys!("dark_v_when"), keys!("dark_v_short"), keys!("dark_h_always"), keys!("dark_v_system"), keys!("dark_h_rtl"), keys!("dark_v_rtl"), keys!("dark_v_low")],
];

/// `Text("Row n", Modifier.fillMaxWidth().height(24.dp).padding(start = 8.dp))`.
fn rows(t: &Theme, key: &str, count: usize) -> El {
    let mut c = col().w_full();
    for n in 1..=count {
        // A keyed row named by its text, as the oracle tags the text's own node, which has no role.
        let label = format!("Row {n}");
        c = c.child(row().key(format!("{key}_row_{n}")).label(label.clone()).w_full().h(24.0).pl(8.0).items_start()
            .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    }
    c
}

fn columns(t: &Theme, key: &str) -> El {
    let mut r = row().h_full();
    for n in 1..=8 {
        let label = format!("Column {n}");
        r = r.child(col().key(format!("{key}_col_{n}")).label(label.clone()).w(80.0).h_full().pl(8.0).pt(8.0).items_start()
            .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    }
    r
}

/// macOS's style. A press on the track jumps there in the light theme, and pages in the dark one.
fn style(t: &Theme, dark: bool, v: VisibilityKind) -> ScrollbarStyle {
    t.scrollbar.style(ScrollbarPlatform::MacOs, v, if dark { TrackClickBehavior::NextPage } else { TrackClickBehavior::JumpToSpot })
}

fn block(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let [always, when, short, horizontal, ..] = KEYS[dark as usize].clone();
    let style = |v| style(t, dark, v);
    let vertical = |keys: ScrollKeys, v, n| { let content = rows(t, &keys.container, n); vertically_scrollable_container(s, cx, t, scale, keys, &style(v), content).w(120.0).h(120.0) };
    let columns = columns(t, &horizontal.container);
    col().w_full().h(240.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
        .child(row().gap(12.0)
            .child(vertical(always, VisibilityKind::AlwaysVisible, 10))
            .child(vertical(when, VisibilityKind::WhenScrolling, 10))
            .child(vertical(short, VisibilityKind::AlwaysVisible, 3)))
        .child(horizontally_scrollable_container(s, cx, t, scale, horizontal, &style(VisibilityKind::AlwaysVisible), columns).w_full().h(60.0))
}

/// A band with a vertical container over ten rows in the style the host's preferences ask for.
fn system_band(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let keys = KEYS[dark as usize][4].clone();
    col().w_full().h(144.0).fill(t.global_colors.panel_background).padding(12.0)
        .child({ let content = rows(t, &keys.container, 10); vertically_scrollable_container(s, cx, t, scale, keys, &t.scrollbar.style_for(s.system), content).w(120.0).h(120.0) })
}

/// A band with containers in a right-to-left layout, whose own contents run left to right, and a low one.
fn edge_band(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let [.., across, down, low] = KEYS[dark as usize].clone();
    let (always, when) = (style(t, dark, VisibilityKind::AlwaysVisible), style(t, dark, VisibilityKind::WhenScrolling));
    let content = columns(t, &across.container).dir(Direction::Ltr);
    let across = horizontally_scrollable_container(s, cx, t, scale, across, &always, content).w(160.0).h(60.0).dir(Direction::Rtl);
    let content = rows(t, &down.container, 10).dir(Direction::Ltr);
    let down = vertically_scrollable_container(s, cx, t, scale, down, &always, content).w(120.0).h(72.0).dir(Direction::Rtl);
    let content = rows(t, &low.container, 10);
    row().w_full().h(96.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0).items_start().child(across).child(down)
        .child(vertically_scrollable_container(s, cx, t, scale, low, &when, content).w(112.0).h(28.0))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(s, cx, false, scale)).child(block(s, cx, true, scale))
        .child(system_band(s, cx, false, scale)).child(system_band(s, cx, true, scale))
        .child(edge_band(s, cx, false, scale)).child(edge_band(s, cx, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "scroll_containers";
    const SIZE: (f32, f32) = (440.0, 960.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for keys in KEYS.iter().flatten() {
            let offset = self.scrolls.offset(keys.container.clone());
            into.insert(format!("{}_offset", keys.container), offset.into());
        }
    }
}

#[cfg(test)]
mod system_band_tests {
    use super::*;

    /// The system bands come after both blocks, so that the scenarios' places, written for the
    /// blocks, stay on the containers they were written for. A step that landed in a band would
    /// hover or press the system container instead, and could pass without checking anything.
    #[test]
    fn no_scenario_step_lands_in_the_system_bands() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/scroll_containers");
        let system = 2.0 * 240.0..2.0 * (240.0 + 144.0);
        for entry in std::fs::read_dir(dir).expect("scenarios") {
            let path = entry.expect("entry").path();
            let scenario: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
            for step in scenario["steps"].as_array().expect("steps") {
                let Some(at) = step["at"].as_array() else { continue };
                let y = at[1].as_f64().expect("y") as f32;
                assert!(!system.contains(&y), "{}: {step} lands at y {y}, in the system bands", path.display());
            }
        }
    }
}
