//! Trees: Ruwel's lazy trees in a light block and a dark block (#212), each 200 x 168 points, so
//! 7 rows show, starting with src, main and res open. The same elements, layout and keys as the
//! Jewel oracle's `TreesFixture.kt`. Scenarios: `scenarios/trees/`.

use super::Spec;
use rune::{Cx, El, col};
use ruwel::lazy_tree::{LazyTree, TreeAccess, lazy_tree};
use ruwel::tree::TreeItem;
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

/// The trees, light then dark, in the order of `State::trees`.
const TAGS: [&str; 2] = ["tree", "dark_tree"];

/// The elements, keyed `{tag}_{id}`, as the oracle builds them.
fn roots(tag: &str) -> Vec<TreeItem> {
    let k = |id: &str| format!("{tag}_{id}");
    vec![
        TreeItem::node(k("src"), "src", vec![
            TreeItem::node(k("main"), "main", vec![TreeItem::leaf(k("app"), "App.kt"), TreeItem::leaf(k("mainkt"), "Main.kt")]),
            TreeItem::node(k("test"), "test", vec![TreeItem::leaf(k("apptest"), "AppTest.kt")]),
        ]),
        TreeItem::node(k("res"), "res", (0..10).map(|i| TreeItem::leaf(k(&format!("icon{i}")), format!("icon{i}.svg"))).collect()),
        TreeItem::node(k("docs"), "docs", vec![TreeItem::leaf(k("readme"), "README.md")]),
        TreeItem::leaf(k("gradle"), "build.gradle"),
    ]
}

/// Every element's key, depth first: the order the observations list them in.
fn all(items: &[TreeItem], into: &mut Vec<String>) {
    for i in items { into.push(i.key.clone()); if let Some(c) = &i.children { all(c, into) } }
}

pub struct Seen { pub tree: LazyTree, pub clicks: u32, pub doubles: u32 }

pub struct State { pub ix: Ix, pub icons: Icons, pub trees: [Seen; 2] }
impl Default for State {
    fn default() -> Self {
        let seen = |tag: &str| {
            let open = ["src", "main", "res"].map(|id| format!("{tag}_{id}"));
            Seen { tree: LazyTree::new(roots(tag), &open.each_ref().map(String::as_str)), clicks: 0, doubles: 0 }
        };
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), trees: [seen(TAGS[0]), seen(TAGS[1])] }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const ACCESS: [TreeAccess<State>; 2] = [
    TreeAccess { get: |s| &s.trees[0].tree, get_mut: |s| &mut s.trees[0].tree,
        on_click: |s, _| s.trees[0].clicks += 1, on_double_click: |s, _| s.trees[0].doubles += 1 },
    TreeAccess { get: |s| &s.trees[1].tree, get_mut: |s| &mut s.trees[1].tree,
        on_click: |s, _| s.trees[1].clicks += 1, on_double_click: |s, _| s.trees[1].doubles += 1 },
];

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let j = usize::from(dark);
    col().w_full().h(192.0).fill(t.global_colors.panel_background).padding(12.0)
        .child(col().w(200.0).h(168.0).child(lazy_tree(s, t, &s.icons, scale, TAGS[j], ACCESS[j])))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    col().w_full().h_full().child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "trees";
    const SIZE: (f32, f32) = (224.0, 384.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (tag, seen) in TAGS.iter().zip(&self.trees) {
            let mut keys = vec![];
            all(seen.tree.roots(), &mut keys);
            let t = &seen.tree;
            into.insert(format!("{tag}_selected"), keys.iter().filter(|k| t.selection.is_selected(k)).cloned().collect::<Vec<_>>().into());
            into.insert(format!("{tag}_open"), keys.iter().filter(|k| t.is_open(k)).cloned().collect::<Vec<_>>().into());
            into.insert(format!("{tag}_anchor"), t.selection.anchor.map_or(-1, |a| a as i64).into());
            into.insert(format!("{tag}_first"), t.visible.start.into());
            into.insert(format!("{tag}_clicks"), seen.clicks.into());
            into.insert(format!("{tag}_double_clicks"), seen.doubles.into());
        }
    }
}
