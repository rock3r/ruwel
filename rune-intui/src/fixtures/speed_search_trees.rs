//! Speed search trees (#240): Ruwel's `speed_searchable_tree`, the same elements, layout and keys as
//! the Jewel oracle's `SpeedSearchTreesFixture.kt`. A tree 220 x 240 points, so 10 rows show,
//! starting with src, main and res open and 40 points down so the search input fits above it, and
//! an outlined button after it. Scenarios: `scenarios/speed_search_trees/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::lazy_tree::{LazyTree, TreeAccess};
use ruwel::speed_search::{SearchAccess, SpeedSearch, speed_searchable_tree};
use ruwel::tree::TreeItem;
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

/// The elements, keyed `sst_{id}`, as the oracle builds them.
fn roots() -> Vec<TreeItem> {
    let k = |id: &str| format!("sst_{id}");
    vec![
        TreeItem::node(k("src"), "src", vec![
            TreeItem::node(k("main"), "main", vec![
                TreeItem::leaf(k("app"), "App.kt"), TreeItem::leaf(k("mainkt"), "Main.kt"),
                TreeItem::leaf(k("settings"), "Settings.kt"), TreeItem::leaf(k("screen"), "SettingsScreen.kt"),
            ]),
            TreeItem::node(k("test"), "test", vec![TreeItem::leaf(k("settingstest"), "SettingsTest.kt")]),
        ]),
        TreeItem::node(k("res"), "res", (0..10).map(|i| TreeItem::leaf(k(&format!("icon{i}")), format!("icon{i}.svg"))).collect()),
        TreeItem::node(k("docs"), "docs", vec![TreeItem::leaf(k("settingsmd"), "settings.md")]),
        TreeItem::leaf(k("gradle"), "settings.gradle.kts"),
        TreeItem::leaf(k("build"), "build.gradle.kts"),
    ]
}

/// Every element's key, depth first: the order the observations list them in.
fn all(items: &[TreeItem], into: &mut Vec<String>) {
    for i in items { into.push(i.key.clone()); if let Some(c) = &i.children { all(c, into) } }
}

pub struct State { pub ix: Ix, pub icons: Icons, pub tree: LazyTree, pub search: SpeedSearch }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(),
            tree: LazyTree::new(roots(), &["sst_src", "sst_main", "sst_res"]), search: SpeedSearch::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const TREE: TreeAccess<State> = TreeAccess { get: |s| &s.tree, get_mut: |s| &mut s.tree, on_click: |_, _| {}, on_double_click: |_, _| {} };
const SEARCH: SearchAccess<State> = SearchAccess { get: |s| &s.search, get_mut: |s| &mut s.search };

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    let area = col().key("sst_area").w(220.0).h(240.0)
        .child(speed_searchable_tree(s, cx, t, &s.icons, scale, "sst", "sst_input", TREE, SEARCH));
    let after = ruwel::button(s, t, "sst_after", "After", ruwel::ButtonKind::Outlined, true, |_| {});
    col().w_full().h_full().fill(t.global_colors.panel_background).pl(16.0).pt(40.0).pr(16.0).pb(16.0).gap(8.0)
        .child(area).child(row().child(after))
}

impl Spec for State {
    const NAME: &'static str = "speed_search_trees";
    const SIZE: (f32, f32) = (260.0, 332.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        let mut keys = vec![];
        all(self.tree.roots(), &mut keys);
        let t = &self.tree;
        into.insert("sst_selected".into(), keys.iter().filter(|k| t.selection.is_selected(k)).cloned().collect::<Vec<_>>().into());
        into.insert("sst_open".into(), keys.iter().filter(|k| t.is_open(k)).cloned().collect::<Vec<_>>().into());
        into.insert("sst_anchor".into(), t.selection.anchor.map_or(-1, |a| a as i64).into());
        into.insert("sst_first".into(), t.visible.start.into());
        into.insert("sst_search_visible".into(), self.search.visible.into());
        into.insert("sst_search_text".into(), self.search.search_text().into());
        into.insert("sst_search_matches".into(), self.search.has_matches().into());
    }
}
