//! Tab strips: Ruwel's tab strips in a light block and a dark block, each with a default tab strip
//! 300 points wide with six closable tabs, which overflow it, and an editor tab strip with three
//! tabs, the last not closable. Tab 2, File 1 and File 2 have icons. The same layout and keys as the Jewel oracle's
//! `TabStripsFixture.kt`, with macOS's always visible tab strip scrollbar whatever the host.
//! Scenarios: `scenarios/tab_strips/`.

use super::Spec;
use rune::{Cx, El, col};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::icons::AllIconsKeys;
use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, TabActions, TabItem, TabKind, TabStripKeys, Theme, tab_strip};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub scrolls: Scrolls,
    /// The selected tab of each strip, light default, light editor, dark default, dark editor.
    pub selected: [usize; 4],
    /// How many times each strip's tabs asked to close.
    pub closed: [u32; 4],
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), selected: [0; 4], closed: [0; 4] }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}

const NAMES: [&str; 4] = ["default", "editor", "dark_default", "dark_editor"];

macro_rules! strip_keys {
    ($p:literal) => { TabStripKeys { strip: ruwel::UiKey::lit(concat!($p, "_strip")), area: ruwel::UiKey::lit(concat!($p, "_strip_area")), content: ruwel::UiKey::lit(concat!($p, "_strip_content")), scrollbar: ruwel::UiKey::lit(concat!($p, "_strip_scrollbar")) } };
}
const KEYS: [TabStripKeys; 4] = [strip_keys!("default"), strip_keys!("editor"), strip_keys!("dark_default"), strip_keys!("dark_editor")];

macro_rules! tab {
    ($key:literal, $label:literal, $closable:expr) => { tab!($key, $label, $closable, None) };
    ($key:literal, $label:literal, $closable:expr, $icon:expr) => {
        TabItem { key: ruwel::UiKey::lit($key), close_key: ruwel::UiKey::lit(concat!($key, "_close")), label: std::borrow::Cow::Borrowed($label), icon: $icon, closable: $closable }
    };
}
const SETTINGS: Option<ruwel::icons::IconKey> = Some(AllIconsKeys::General::Settings);
const TEXT: Option<ruwel::icons::IconKey> = Some(AllIconsKeys::FileTypes::Text);
const JSON: Option<ruwel::icons::IconKey> = Some(AllIconsKeys::FileTypes::Json);
const TABS: [&[TabItem]; 4] = [
    &[tab!("default_tab_1", "Tab 1", true), tab!("default_tab_2", "Tab 2", true, SETTINGS), tab!("default_tab_3", "Tab 3", true),
      tab!("default_tab_4", "Tab 4", true), tab!("default_tab_5", "Tab 5", true), tab!("default_tab_6", "Tab 6", true)],
    &[tab!("editor_tab_1", "File 1", true, TEXT), tab!("editor_tab_2", "File 2", true, JSON), tab!("editor_tab_3", "File 3", false)],
    &[tab!("dark_default_tab_1", "Tab 1", true), tab!("dark_default_tab_2", "Tab 2", true, SETTINGS), tab!("dark_default_tab_3", "Tab 3", true),
      tab!("dark_default_tab_4", "Tab 4", true), tab!("dark_default_tab_5", "Tab 5", true), tab!("dark_default_tab_6", "Tab 6", true)],
    &[tab!("dark_editor_tab_1", "File 1", true, TEXT), tab!("dark_editor_tab_2", "File 2", true, JSON), tab!("dark_editor_tab_3", "File 3", false)],
];

/// Each strip's actions: select and close tab `i` of strip `N`.
const ACTIONS: [TabActions<State>; 4] = [
    TabActions::new(|s, i| s.selected[0] = i, |s, _| s.closed[0] += 1),
    TabActions::new(|s, i| s.selected[1] = i, |s, _| s.closed[1] += 1),
    TabActions::new(|s, i| s.selected[2] = i, |s, _| s.closed[2] += 1),
    TabActions::new(|s, i| s.selected[3] = i, |s, _| s.closed[3] += 1),
];

fn block(s: &State, cx: &Cx<State>, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let scrollbar = t.scrollbar.tab_strip_style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
    let first = if dark { 2 } else { 0 };
    let strip = |j: usize, kind: TabKind| {
        let style = if kind == TabKind::Editor { &t.tab.editor } else { &t.tab.default };
        tab_strip(s, cx, t, &s.icons, scale, KEYS[j].clone(), kind, style, &scrollbar, TABS[j], s.selected[j], ACTIONS[j]).w(300.0)
    };
    col().w_full().h(120.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0).items_start()
        .child(strip(first, TabKind::Default))
        .child(strip(first + 1, TabKind::Editor))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(s, cx, false, scale)).child(block(s, cx, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "tab_strips";
    const SIZE: (f32, f32) = (440.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (i, n) in NAMES.iter().enumerate() {
            into.insert(format!("{n}_selected"), self.selected[i].into());
            into.insert(format!("{n}_closed"), self.closed[i].into());
        }
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};

    /// The scenario's second step clicks Tab 2's close icon by its key (#196): Jewel's side names it
    /// with a derived key under Tab 2's, Ruwel's close icon carries the same key, and a click on it
    /// asks Tab 2 to close.
    #[test]
    fn the_scenarios_close_click_names_tab_2s_close_icon() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/tab_strips/select_and_keys.json");
        let scenario: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("scenario")).expect("json");
        assert_eq!(scenario["steps"][1]["key"], "default_tab_2_close", "the second step clicks Tab 2's close icon by key");
        let mut rt = runtime::<State>();
        settle(&mut rt);
        let (x, y) = rt.find("default_tab_2_close").expect("Ruwel's close icon has the key");
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!(rt.state.closed[0], 1, "the click asks Tab 2 to close");
    }

    /// What a screen reader gets of the strips (#255): the platform adapters filter Rune's tree with
    /// AccessKit's common filter, which drops the children of a clipping scroll viewport that lie
    /// outside it, all but the first. Tab 6 lies outside the default strip, and Jewel's tree has it,
    /// so the strip's viewport keeps it with `El::a11y_clip`: without that, this fails.
    #[test]
    fn a_screen_reader_reaches_the_tab_scrolled_out_of_the_strip() {
        use rune::rune_a11y::{A11yTree, FilterResult, NodeRef, common_filter};
        let mut rt = runtime::<State>();
        settle(&mut rt);
        let tree = A11yTree::new(rt.accessibility_tree(), true);
        fn names(n: &NodeRef, out: &mut Vec<String>) {
            if common_filter(n) == FilterResult::Include && let Some(l) = n.label() { out.push(l) }
            for c in n.filtered_children(&common_filter) { names(&c, out); }
        }
        let mut seen = vec![];
        names(&tree.root(), &mut seen);
        assert_eq!(seen.iter().filter(|n| *n == "Tab 6").count(), 2, "Tab 6 in the light and the dark strip: {seen:?}");
    }
}
