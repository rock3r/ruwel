//! The model of Jewel's lazy tree (jewel-foundation `lazy/tree/`): which rows show, which nodes are
//! open, and what Left, Right, a click and a double click do. Pure functions over the app's tree,
//! ported from Jewel's rules, quirks included, so the component and its tests share them.
//!
//! Paths are in jewel-foundation 0.42.0-263.7307.200 (intellij-community tag `idea/263.7307.200`),
//! under `platform/jewel/foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/tree/`.
//!
//! Jewel's quirks that this keeps:
//! - Left on an open node closes it; on anything else it selects the previous row, not the parent.
//! - Right on a closed node opens it; on anything else it selects the next row.
//! - Shift+Left and Shift+Right do nothing: Jewel binds them but never dispatches them.
//! - Closing a node forgets which of its descendants were open, and a node opened while an
//!   ancestor is closed is forgotten too: after every flatten, only open nodes that show stay open.
//! - A double click is a second click on the same row within 500 ms, whatever the modifiers.
//!
//! Jewel flattens in O(N²) per change (`allNodes.none { … }` for every node,
//! `BasicLazyTree.kt:374`). Ruwel flattens in one walk of the rows that show, and keeps only the
//! open nodes among them, which gives the same rows and the same open set.
//!
//! Jewel is Copyright 2000-2026 JetBrains s.r.o. and contributors, under the Apache License 2.0.
use super::list_selection::{self, Bindings, ListKey, ListRow, ListSelection, Mods, SelectionMode};
use std::collections::HashSet;

/// One element of the app's tree: a leaf (`children: None`) or a node with its children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItem { pub key: String, pub label: String, pub children: Option<Vec<TreeItem>> }
impl TreeItem {
    pub fn leaf(key: impl Into<String>, label: impl Into<String>) -> TreeItem { TreeItem { key: key.into(), label: label.into(), children: None } }
    pub fn node(key: impl Into<String>, label: impl Into<String>, children: Vec<TreeItem>) -> TreeItem {
        TreeItem { key: key.into(), label: label.into(), children: Some(children) }
    }
}

/// A row that shows: the element's key and label, its depth, whether it is a node, and whether
/// that node is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow<'a> { pub key: &'a str, pub label: &'a str, pub depth: usize, pub node: bool, pub open: bool }

/// `flattenTree` and the purge after it (`BasicLazyTree.kt:104-118,370-391`): the rows that show,
/// depth first, the children of a node following it while it is open; and the open set, cut down
/// to the open nodes among those rows. One walk of the rows that show.
pub fn flatten<'a>(roots: &'a [TreeItem], open: &mut HashSet<String>) -> Vec<TreeRow<'a>> {
    let rows = visible_rows(roots, open);
    let shown: HashSet<&str> = rows.iter().filter(|r| r.open).map(|r| r.key).collect();
    open.retain(|k| shown.contains(k.as_str()));
    rows
}

/// The rows [`flatten`] gives, without cutting the open set down: the open nodes that don't show
/// change no row, so a view can draw the rows from an open set it can't change.
pub fn visible_rows<'a>(roots: &'a [TreeItem], open: &HashSet<String>) -> Vec<TreeRow<'a>> {
    let mut rows = Vec::new();
    let mut stack: Vec<(&'a TreeItem, usize)> = roots.iter().rev().map(|i| (i, 0)).collect();
    while let Some((item, depth)) = stack.pop() {
        let is_open = item.children.is_some() && open.contains(&item.key);
        rows.push(TreeRow { key: &item.key, label: &item.label, depth, node: item.children.is_some(), open: is_open });
        if let (true, Some(children)) = (is_open, &item.children) {
            stack.extend(children.iter().rev().map(|c| (c, depth + 1)));
        }
    }
    rows
}

/// The rows as the list's selection model sees them: every row can be selected.
pub fn list_rows<'a>(rows: &[TreeRow<'a>]) -> Vec<ListRow<'a>> { rows.iter().map(|r| ListRow { key: r.key, selectable: true }).collect() }

/// What a tree key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKey { Handled, Unhandled }

/// `DefaultTreeViewKeyActions.handleOnKeyEvent` (`KeyActions.kt:301-328`) and the tree's actions
/// (`DefaultTreeViewOnKeyEvent.kt:11-32`): a key going down on the tree. Left and Right (without
/// Shift) open, close or move; every other key is the list's. `open` changes when a node toggles;
/// the caller flattens again then.
#[allow(clippy::too_many_arguments)]
pub fn key_down(rows: &[TreeRow], open: &mut HashSet<String>, s: &mut ListSelection, mode: SelectionMode, b: Bindings,
                key: TreeKeyName, mods: Mods, page: usize) -> TreeKey {
    let lrows = list_rows(rows);
    list_selection::init_anchor(&lrows, s);
    if mode == SelectionMode::None { return TreeKey::Unhandled }
    let current = s.anchor.and_then(|a| rows.get(a)).or(rows.first());
    match (key, mods.shift) {
        (TreeKeyName::Left, false) => {
            match current {
                Some(r) if r.node && r.open => { open.remove(r.key); }
                _ => list_selection::select_previous(&lrows, s),
            }
            TreeKey::Handled
        }
        (TreeKeyName::Right, false) => {
            match current {
                Some(r) if r.node && !r.open => { open.insert(r.key.to_string()); }
                _ => list_selection::select_next(&lrows, s),
            }
            TreeKey::Handled
        }
        // Bound, never dispatched (`DefaultTreeViewKeybindings.kt:22-29`).
        (TreeKeyName::Left | TreeKeyName::Right, true) => TreeKey::Unhandled,
        (TreeKeyName::List(k), _) => {
            if list_selection::key_down(&lrows, s, mode, b, k, mods, page) { TreeKey::Handled } else { TreeKey::Unhandled }
        }
    }
}

/// The keys the tree acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKeyName { Left, Right, List(ListKey) }

/// `notifyItemClicked` (`KeyActions.kt:252-275`): the last row clicked and when, seconds on the
/// app's clock. A second click on the same row less than `DOUBLE_CLICK` after it is a double click.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClickHolder { last: Option<(String, f64)> }

/// `platformDoubleClickDelay`'s default (`BasicLazyTree.kt:97`), in seconds.
pub const DOUBLE_CLICK: f64 = 0.5;

/// What a click (the pointer coming up on a row) was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click { Single, Double }

impl ClickHolder {
    /// A click on the row keyed `key` at `now`. A double click toggles a node (the caller does it,
    /// as for the chevron) and clears the holder; a single click takes the holder.
    pub fn click(&mut self, key: &str, now: f64) -> Click {
        if let Some((k, at)) = &self.last && k == key && now - at < DOUBLE_CLICK {
            self.last = None;
            return Click::Double;
        }
        self.last = Some((key.to_string(), now));
        Click::Single
    }
}

/// Opens a closed node or closes an open one: `TreeState.toggleNode`, not recursive.
pub fn toggle(open: &mut HashSet<String>, key: &str) {
    if !open.remove(key) { open.insert(key.to_string()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SelectionMode::{Multiple, Single};

    const PC: Bindings = Bindings { mac: false };
    const NONE: Mods = Mods { shift: false, ctrl: false, meta: false };
    const SHIFT: Mods = Mods { shift: true, ctrl: false, meta: false };

    /// a (b (c, d), e), f
    fn tree() -> Vec<TreeItem> {
        vec![
            TreeItem::node("a", "A", vec![
                TreeItem::node("b", "B", vec![TreeItem::leaf("c", "C"), TreeItem::leaf("d", "D")]),
                TreeItem::leaf("e", "E"),
            ]),
            TreeItem::leaf("f", "F"),
        ]
    }
    fn open(keys: &[&str]) -> HashSet<String> { keys.iter().map(|k| k.to_string()).collect() }
    fn keys<'a>(rows: &[TreeRow<'a>]) -> Vec<&'a str> { rows.iter().map(|r| r.key).collect() }
    fn sel(keys: &[&str], anchor: usize) -> ListSelection { ListSelection::of(keys, Some(anchor)) }

    #[test]
    fn the_rows_follow_the_open_nodes_depth_first() {
        let t = tree();
        let mut o = open(&[]);
        assert_eq!(keys(&flatten(&t, &mut o)), ["a", "f"]);
        let mut o = open(&["a"]);
        let rows = flatten(&t, &mut o);
        assert_eq!(keys(&rows), ["a", "b", "e", "f"]);
        assert_eq!(rows.iter().map(|r| r.depth).collect::<Vec<_>>(), [0, 1, 1, 0]);
        let mut o = open(&["a", "b"]);
        assert_eq!(keys(&flatten(&t, &mut o)), ["a", "b", "c", "d", "e", "f"]);
    }

    /// Closing a node forgets its open descendants, and a node opened under a closed one is
    /// forgotten: after a flatten, only the open nodes that show stay open.
    #[test]
    fn only_open_nodes_that_show_stay_open() {
        let t = tree();
        let mut o = open(&["b"]);
        assert_eq!(keys(&flatten(&t, &mut o)), ["a", "f"]);
        assert!(o.is_empty(), "b's ancestor is closed: b is forgotten");
        let mut o = open(&["a", "b"]);
        flatten(&t, &mut o);
        toggle(&mut o, "a");
        flatten(&t, &mut o);
        toggle(&mut o, "a");
        assert_eq!(keys(&flatten(&t, &mut o)), ["a", "b", "e", "f"], "b comes back closed");
        let mut o = open(&["a", "gone"]);
        flatten(&t, &mut o);
        assert_eq!(o, open(&["a"]), "a key that isn't in the tree goes");
    }

    #[test]
    fn left_closes_an_open_node_and_otherwise_goes_to_the_previous_row() {
        let t = tree();
        let mut o = open(&["a", "b"]);
        let rows = flatten(&t, &mut o);
        // On the open node b: it closes, the selection stays.
        let mut s = sel(&["b"], 1);
        assert_eq!(key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Left, NONE, 5), TreeKey::Handled);
        assert_eq!((o.clone(), s.clone()), (open(&["a"]), sel(&["b"], 1)));
        // On the leaf d: the previous row, c, not the parent b.
        let mut o = open(&["a", "b"]);
        let rows = flatten(&t, &mut o);
        let mut s = sel(&["d"], 3);
        key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Left, NONE, 5);
        assert_eq!(s, sel(&["c"], 2));
        // On the closed node a at the top: no previous row, nothing moves.
        let mut o = open(&[]);
        let rows = flatten(&t, &mut o);
        let mut s = sel(&["a"], 0);
        key_down(&rows, &mut o, &mut s, Single, PC, TreeKeyName::Left, NONE, 5);
        assert_eq!(s, sel(&["a"], 0));
    }

    #[test]
    fn right_opens_a_closed_node_and_otherwise_goes_to_the_next_row() {
        let t = tree();
        let mut o = open(&[]);
        let rows = flatten(&t, &mut o);
        let mut s = sel(&["a"], 0);
        key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Right, NONE, 5);
        assert_eq!((o.clone(), s.clone()), (open(&["a"]), sel(&["a"], 0)), "a opens; the selection stays");
        let rows = flatten(&t, &mut o);
        key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Right, NONE, 5);
        assert_eq!(s, sel(&["b"], 1), "on the open node a: its first child");
        let mut s = sel(&["e"], 2);
        key_down(&rows, &mut o, &mut s, Single, PC, TreeKeyName::Right, NONE, 5);
        assert_eq!(s, sel(&["f"], 3), "on a leaf: the next row");
    }

    #[test]
    fn shift_left_and_shift_right_do_nothing() {
        let t = tree();
        let mut o = open(&["a"]);
        let rows = flatten(&t, &mut o);
        let mut s = sel(&["a"], 0);
        assert_eq!(key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Left, SHIFT, 5), TreeKey::Unhandled);
        assert_eq!(key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::Right, SHIFT, 5), TreeKey::Unhandled);
        assert_eq!((o, s), (open(&["a"]), sel(&["a"], 0)));
    }

    #[test]
    fn the_list_keys_act_on_the_rows_that_show() {
        let t = tree();
        let mut o = open(&["a", "b"]);
        let rows = flatten(&t, &mut o);
        let mut s = sel(&["a"], 0);
        key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::List(ListKey::End), NONE, 5);
        assert_eq!(s, sel(&["f"], 5));
        key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::List(ListKey::Up), SHIFT, 5);
        assert_eq!(s, sel(&["f", "e"], 4));
        // No selection mode: nothing acts, but the anchor is set, as the list's.
        let mut s = ListSelection::default();
        assert_eq!(key_down(&rows, &mut o, &mut s, SelectionMode::None, PC, TreeKeyName::Right, NONE, 5), TreeKey::Unhandled);
        assert_eq!(s.anchor, Some(0));
    }

    #[test]
    fn a_second_click_on_the_same_row_within_half_a_second_is_a_double_click() {
        let mut h = ClickHolder::default();
        assert_eq!(h.click("a", 0.0), Click::Single);
        assert_eq!(h.click("a", 0.3), Click::Double);
        assert_eq!(h.click("a", 0.4), Click::Single, "a double click clears the holder");
        assert_eq!(h.click("a", 1.0), Click::Single, "0.6 s later: too slow");
        assert_eq!(h.click("b", 1.1), Click::Single, "another row");
        assert_eq!(h.click("a", 1.2), Click::Single, "b took the holder");
    }

    /// Opening every node of a tree of 100,000 elements and walking its rows takes linear time.
    #[test]
    fn a_large_tree_flattens_in_linear_time() {
        let roots: Vec<TreeItem> = (0..1_000).map(|i| TreeItem::node(format!("n{i}"), format!("N{i}"),
            (0..99).map(|j| TreeItem::leaf(format!("n{i}.{j}"), format!("L{j}"))).collect())).collect();
        let mut o: HashSet<String> = (0..1_000).map(|i| format!("n{i}")).collect();
        let start = std::time::Instant::now();
        let rows = flatten(&roots, &mut o);
        assert_eq!(rows.len(), 100_000);
        let mut s = ListSelection::default();
        for _ in 0..50 { key_down(&rows, &mut o, &mut s, Multiple, PC, TreeKeyName::List(ListKey::End), NONE, 20); }
        assert!(start.elapsed().as_secs_f32() < 2.0, "{:?}", start.elapsed());
    }
}
