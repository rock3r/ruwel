//! Selectable lists: Jewel's `SelectableLazyColumn` (jewel-foundation, `lazy/`) with its rows drawn
//! as Jewel's `SimpleListItem` (jewel-ui), styled by `theme.simple_list_item`.
//!
//! As Jewel's:
//!
//! - The list takes focus, with no outline, and its rows are not Tab stops. When Tab brings focus, the
//!   first selectable row becomes the anchor and nothing is selected, as Jewel does on screen; when
//!   focus comes another way with nothing selected and no anchor, the list selects that row.
//! - A press on a row acts when the pointer goes down, by the modifier keys held: alone it selects
//!   only that row, with ⌘ (Ctrl off macOS) it toggles the row, with Shift it adds the rows from the
//!   anchor, and with Shift and Ctrl it does nothing. See [`super::list_selection`] for every rule.
//! - Keys act when they go down. After a key, the list scrolls only as far as Jewel's
//!   `scrollToItem` does: it keeps 2 rows above the anchor and 4 below it (see
//!   [`list_selection::scroll_to`]).
//! - A row is `globalMetrics.rowHeight` tall and draws one line of text, ellipsized. A selected row
//!   fills a rounded rectangle inside its outer padding: gray while the list doesn't have focus,
//!   blue while it does.
//!
//! The rows are built by index with Rune's `El::virtual_rows`, so only those around the viewport
//! exist, however long the list is.
use super::list_selection::{self, Bindings, ListKey, ListRow, ListSelection, Mods, SelectionMode};
use super::Theme;
use rune::{El, GrowthSpec, Key, ScrollSpec, col, el, row, text};
use std::ops::Range;

/// One row of a selectable list: its key, its text, and whether it can be selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem { pub key: String, pub label: String, pub selectable: bool }
impl ListItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> ListItem { ListItem { key: key.into(), label: label.into(), selectable: true } }
    /// A row that can't be selected (Jewel's `SelectableLazyListKey.NotSelectable`).
    pub fn fixed(mut self) -> ListItem { self.selectable = false; self }
}

/// What the app keeps for one selectable list: its rows, its selection mode and selection, and
/// what the list last reported about itself (the rows that show, and whether it has focus).
#[derive(Clone, Debug, Default)]
pub struct SelectableList {
    pub items: Vec<ListItem>,
    pub mode: SelectionMode,
    pub selection: ListSelection,
    /// The rows that show, partly shown ones included, as `on_visible_rows` reports them.
    pub visible: Range<usize>,
    /// Whether the list has focus: its selected rows draw active.
    pub focused: bool,
    /// The rows (as a hash of their keys) and the selection the list last acted on. Jewel's effect
    /// on the key-to-index map and the selection runs only when one of them changes, so the list
    /// reconciles its anchor only then (`list_selection::reconcile_anchor`).
    seen: Option<(u64, list_selection::KeySet)>,
}
impl SelectableList {
    pub fn new(items: Vec<ListItem>, mode: SelectionMode) -> SelectableList { SelectableList { items, mode, ..Default::default() } }
    fn rows(&self) -> Vec<ListRow<'_>> { self.items.iter().map(|i| ListRow { key: &i.key, selectable: i.selectable }).collect() }
    fn rows_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for i in &self.items { i.key.hash(&mut h); }
        h.finish()
    }
    /// Before an action: reconciles the anchor when the rows or the selection changed since the list
    /// last acted, as Jewel's effect does.
    fn reconcile(&self, rows: &[ListRow], sel: &mut ListSelection) {
        let changed = match &self.seen { Some((h, k)) => *h != self.rows_hash() || *k != sel.selected, None => true };
        if changed { list_selection::reconcile_anchor(rows, sel) }
    }
    /// After an action: remembers the rows and the selection it left.
    fn saw(&mut self) { self.seen = Some((self.rows_hash(), self.selection.selected.clone())); }
    /// The keys of the selected rows, in list order.
    pub fn selected_keys(&self) -> Vec<&str> {
        self.items.iter().filter(|i| self.selection.is_selected(&i.key)).map(|i| i.key.as_str()).collect()
    }
}

/// Where a list's state lives in the app's state: one function to read it, one to change it.
pub struct ListAccess<S> { pub get: fn(&S) -> &SelectableList, pub get_mut: fn(&mut S) -> &mut SelectableList }
impl<S> Clone for ListAccess<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for ListAccess<S> {}

/// Jewel's `SimpleListItem` with a text: a row `row_height` tall, its background drawn inside the
/// outer padding with rounded corners, and one line of text, ellipsized, inside the inner padding.
pub fn simple_list_item(t: &Theme, label: &str, selected: bool, active: bool) -> El {
    let (c, m) = (&t.simple_list_item.colors, &t.simple_list_item.metrics);
    let content = c.content_for(selected, active).unwrap_or(t.content_color);
    let label = text(label.to_string()).font(t.body()).rounded_lines().single_line().truncate().color(content);
    let mut inner = row().w_full().h_full().center_y().gap(m.icon_text_gap)
        .pl(m.inner_padding.start).pr(m.inner_padding.end).pt(m.inner_padding.top).pb(m.inner_padding.bottom)
        .child(label);
    if let Some(bg) = c.background_for(selected, active) {
        let h = t.global_metrics.row_height - m.outer_padding.top - m.outer_padding.bottom;
        inner = inner.fill(bg).radius(m.selection_background_corner_size.resolve(h, h));
    }
    row().w_full().h(t.global_metrics.row_height)
        .pl(m.outer_padding.start).pr(m.outer_padding.end).pt(m.outer_padding.top).pb(m.outer_padding.bottom)
        .child(inner)
}

/// Jewel's `SelectableLazyColumn`: the list keyed `key`, its state at `access`, its rows drawn as
/// [`simple_list_item`]. The caller sizes it; its rows scroll inside it.
pub fn selectable_lazy_column<S: 'static>(s: &S, t: &Theme, key: &'static str, access: ListAccess<S>) -> El {
    let l = (access.get)(s);
    let row_h = t.global_metrics.row_height;
    let theme = t.clone();
    let viewport_key = format!("{key}_viewport");
    let rows = col().key(viewport_key.clone()).role("presentation").w_full().growth(GrowthSpec::default())
        .virtual_rows(l.items.len(), row_h,
            move |s: &S, i| (access.get)(s).items[i].key.as_str().into(),
            move |s: &S, i| list_row(s, &theme, key, access, i))
        .on_visible_rows(move |s: &mut S, r| { (access.get_mut)(s).visible = r; false });
    // The rows scroll in a viewport of their own, with no key and no role, as in
    // `scrollable_container`: Rune exposes it as a scroll view that clips, so the rows' bounds in the
    // accessibility tree follow the scroll (#217). Left out of the tree ("presentation"), it took the
    // scroll and the clip with it. The rows inside carry the key that `scroll_to_y` targets, and the
    // list itself is the keyed, focusable element around it, with no role, as Jewel's `LazyColumn`.
    let viewport = col().w_full().h_full().scroll(ScrollSpec { stick_bottom: false }).child(rows);
    // Jewel's list takes focus only from a row's pointer handler (it asks for focus): a press below
    // the rows, or on a row that can't be selected, which has no handler, leaves the focus where it
    // is (#213). A layer behind the rows takes those presses and keeps the focus
    // (`keeps_text_selection`: Rune would otherwise focus the list around it), and each row's press
    // focuses the list itself.
    let beside = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .keeps_text_selection().on_drag(|_: &mut S, _, _| {});
    col().key(key).role("group").w_full().h_full()
        .focusable(true).no_focus_ring()
        .on_focus_change(move |s: &mut S, focused, tx| {
            tx.instant();
            let l = (access.get_mut)(s);
            l.focused = focused;
            if focused {
                let rows: Vec<ListRow> = l.rows();
                let mut sel = l.selection.clone();
                // A Tab on macOS sends a typed '\t' after the press that moved focus, and Jewel's
                // preview key handler lets only Key.Tab through, so the typed character sets the
                // anchor (`init_anchor`) and the focus effect then selects nothing. Deduced from the
                // event path and seen in the on-screen oracle; a focus that the keyboard didn't
                // bring selects the first row.
                // The app may have changed the rows or the selection while the list didn't have
                // focus: reconcile first, as Jewel's effect would have, then take the focus.
                l.reconcile(&rows, &mut sel);
                if tx.focus_visible() { list_selection::init_anchor(&rows, &mut sel) }
                list_selection::focus_gained(&rows, &mut sel, l.mode);
                l.selection = sel;
                l.saw();
            }
        })
        .on_key(move |s: &mut S, k, tx| {
            if k.key == Key::Tab { return false }
            let mods = Mods { shift: k.mods.shift, ctrl: k.mods.ctrl, meta: k.mods.cmd };
            let l = (access.get_mut)(s);
            let rows: Vec<ListRow> = l.rows();
            let mut sel = l.selection.clone();
            l.reconcile(&rows, &mut sel);
            let lk = list_key(&k.key);
            let handled = match lk {
                Some(lk) => list_selection::key_down(&rows, &mut sel, l.mode, Bindings::host(), lk, mods, l.visible.len()),
                None => { if sel.anchor.is_none() { list_selection::key_down(&rows, &mut sel, SelectionMode::None, Bindings::host(), ListKey::Down, mods, 0); } false }
            };
            // Jewel's `LazyColumn` doesn't scroll by key, so a scrolling key the list's rules leave
            // (Page Down in single mode) still stays here: Rune's viewport would scroll on it.
            let scrolling = matches!(k.key, Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown);
            // Jewel scrolls to the anchor the key left, then its selection effect moves an anchor
            // that isn't selected (`sync_anchor`).
            let to = sel.anchor.and_then(|a| list_selection::scroll_to(a, l.visible.clone()));
            list_selection::sync_anchor(&rows, &l.selection.selected, &mut sel);
            l.selection = sel;
            l.saw();
            if handled {
                tx.instant();
                if let Some(first) = to { tx.scroll_to_y(viewport_key.clone(), first as f32 * row_h) }
            }
            handled || scrolling
        })
        .child(beside)
        .child(viewport)
}

/// The list keys a key event names: the arrows, Home and End, the page keys, and A.
fn list_key(k: &Key) -> Option<ListKey> {
    Some(match k {
        Key::Up => ListKey::Up, Key::Down => ListKey::Down, Key::Home => ListKey::Home, Key::End => ListKey::End,
        Key::PageUp => ListKey::PageUp, Key::PageDown => ListKey::PageDown,
        Key::Text(c) if c.eq_ignore_ascii_case("a") => ListKey::A,
        Key::Command(c) if c.eq_ignore_ascii_case(&'a') => ListKey::A,
        _ => return None,
    })
}

/// Row `i`: keyed by its item's key, with the selected look while selected, and a press that acts
/// when the pointer goes down.
fn list_row<S: 'static>(s: &S, t: &Theme, list_key: &'static str, access: ListAccess<S>, i: usize) -> El {
    let l = (access.get)(s);
    let item = &l.items[i];
    let selected = l.selection.is_selected(&item.key);
    let row_key = item.key.clone();
    // A row has no role, as Jewel's has none, and accessibility can't press it, as Jewel's
    // `pointerInput` exposes no click: the press lies on a layer over the row that accessibility
    // doesn't see, since a pressable element reads as a button.
    let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .on_drag(move |s: &mut S, d, tx| {
            if d.phase != rune::Phase::Down { return }
            tx.instant();
            tx.focus(list_key, false);
            let m = tx.mods();
            let mods = Mods { shift: m.shift, ctrl: m.ctrl, meta: m.cmd };
            let l = (access.get_mut)(s);
            let rows: Vec<ListRow> = l.rows();
            let mut sel = l.selection.clone();
            l.reconcile(&rows, &mut sel);
            list_selection::press(&rows, &mut sel, l.mode, Bindings::host(), mods, &row_key);
            list_selection::sync_anchor(&rows, &l.selection.selected, &mut sel);
            l.selection = sel;
            l.saw();
        });
    let row = el().key(item.key.clone()).label(item.label.clone()).role("group").w_full()
        .child(simple_list_item(t, &item.label, selected, l.focused));
    // Jewel gives a row that can't be selected no pointer handler (`appendEntry`,
    // SelectableLazyColumn.kt:496-512), so a press on it changes nothing.
    if item.selectable { row.child(press) } else { row }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::list_selection::ListSelection;
    use rune::{Cx, Env, KeyEvent, Runtime};

    struct St { list: SelectableList, height: f32 }
    const ACCESS: ListAccess<St> = ListAccess { get: |s| &s.list, get_mut: |s| &mut s.list };
    fn view(s: &St, _: &mut Cx<St>) -> El {
        let t = Theme::light();
        col().child(col().w(200.0).h(s.height).child(selectable_lazy_column(s, &t, "list", ACCESS)))
    }
    fn runtime(n: usize, mode: SelectionMode) -> Runtime<St> { runtime_with(n, mode, 120.0) }
    fn runtime_sized(n: usize, height: f32) -> Runtime<St> { runtime_with(n, SelectionMode::Multiple, height) }
    fn runtime_with(n: usize, mode: SelectionMode, height: f32) -> Runtime<St> {
        let items = (0..n).map(|i| ListItem::new(format!("row{i}"), format!("Row {i}"))).collect();
        let st = St { list: SelectableList::new(items, mode), height };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn key(rt: &mut Runtime<St>, k: Key, mods: rune::Mods) {
        rt.key(KeyEvent { key: k.clone(), mods }); rt.key_up(KeyEvent { key: k, mods }); settle(rt);
    }
    fn plain() -> rune::Mods { rune::Mods::default() }
    fn press_row(rt: &mut Runtime<St>, row: &str, mods: rune::Mods) {
        rt.physical_input(rune::PhysicalInput::Modifiers(mods));
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(row)).map(|e| e.rect).expect(row);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(rt); rt.pointer_up(x, y); settle(rt);
        rt.physical_input(rune::PhysicalInput::Modifiers(rune::Mods::default()));
        settle(rt);
    }
    fn selected(rt: &Runtime<St>) -> Vec<String> { rt.state.list.selected_keys().into_iter().map(String::from).collect() }

    /// Tab focuses the list and anchors its first row without selecting it, as Jewel does on screen;
    /// the arrows then move from the anchor.
    #[test]
    fn tab_anchors_the_first_row_without_selecting_it_then_the_arrows_move() {
        let mut rt = runtime(20, SelectionMode::Multiple);
        key(&mut rt, Key::Tab, plain());
        assert!(rt.state.list.focused);
        assert_eq!((selected(&rt), rt.state.list.selection.anchor), (Vec::<String>::new(), Some(0)));
        key(&mut rt, Key::Down, plain());
        key(&mut rt, Key::Down, plain());
        assert_eq!((selected(&rt), rt.state.list.selection.anchor), (vec!["row2".to_string()], Some(2)));
        key(&mut rt, Key::Down, rune::Mods { shift: true, ..plain() });
        assert_eq!(selected(&rt), ["row2", "row3"]);
    }

    #[test]
    fn presses_read_the_modifier_keys_held() {
        let mut rt = runtime(20, SelectionMode::Multiple);
        press_row(&mut rt, "row1", plain());
        assert_eq!(selected(&rt), ["row1"]);
        assert!(rt.state.list.focused, "a press focuses the list");
        press_row(&mut rt, "row3", rune::Mods { shift: true, ..plain() });
        assert_eq!(selected(&rt), ["row1", "row2", "row3"]);
        let multi = if cfg!(target_os = "macos") { rune::Mods { cmd: true, ..plain() } } else { rune::Mods { ctrl: true, ..plain() } };
        press_row(&mut rt, "row2", multi);
        assert_eq!(selected(&rt), ["row1", "row3"]);
    }

    /// Jewel's `scrollToItem`: a key scrolls only when the anchor leaves the rows that show minus
    /// 2 at the top and 4 at the bottom. In a list 168 points tall, 7 rows show (0..7), so only
    /// row 2 counts: Down to row 3 stays, Down to row 4 scrolls to row 1 at the top.
    /// As in Jewel, a press on a row that can't be selected changes nothing.
    #[test]
    fn a_press_on_a_row_that_cannot_be_selected_does_nothing() {
        let items = (0..6).map(|i| { let it = ListItem::new(format!("row{i}"), format!("Row {i}")); if i == 2 { it.fixed() } else { it } }).collect();
        let st = St { list: SelectableList::new(items, SelectionMode::Multiple), height: 120.0 };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        press_row(&mut rt, "row1", plain());
        press_row(&mut rt, "row2", plain());
        assert_eq!((selected(&rt), rt.state.list.selection.anchor), (vec!["row1".to_string()], Some(1)));
    }

    /// Jewel reconciles the anchor only when the rows or the selection change: an anchor the app set
    /// on a row that isn't selected, with the selection unchanged, stays, and the next key moves from
    /// it. A selection the app changed is reconciled.
    #[test]
    fn the_anchor_is_reconciled_only_when_the_rows_or_the_selection_change() {
        let mut rt = runtime(20, SelectionMode::Multiple);
        press_row(&mut rt, "row1", plain());
        rt.update(|s, _| s.list.selection.anchor = Some(4));
        settle(&mut rt);
        key(&mut rt, Key::Down, plain());
        assert_eq!(selected(&rt), ["row5"], "the app's anchor stays: Down moves from row 4");
        rt.update(|s, _| { s.list.selection = ListSelection::of(&["row7"], Some(2)); });
        settle(&mut rt);
        key(&mut rt, Key::Down, rune::Mods { shift: true, ..plain() });
        assert_eq!(selected(&rt), ["row7", "row8"], "a changed selection moves the anchor to row 7 first");
    }

    /// Rows removed under the anchor: the next key starts from a row that is still there.
    #[test]
    fn a_key_after_the_rows_shrink_starts_from_a_row_still_there() {
        let mut rt = runtime(20, SelectionMode::Multiple);
        key(&mut rt, Key::Tab, plain());
        key(&mut rt, Key::End, plain());
        assert_eq!(rt.state.list.selection.anchor, Some(19));
        rt.update(|s, _| s.list.items.truncate(5));
        settle(&mut rt);
        // row19 is gone and none of the selection is left: the anchor goes, the key sets it on the
        // first row as Jewel's preview handler does, and Down moves from there.
        key(&mut rt, Key::Down, plain());
        assert_eq!((selected(&rt), rt.state.list.selection.anchor), (vec!["row1".to_string()], Some(1)));
    }

    #[test]
    fn a_key_scrolls_only_past_jewels_margins() {
        let mut rt = runtime_sized(40, 168.0);
        key(&mut rt, Key::Tab, plain());
        let mut firsts = vec![];
        for _ in 0..6 { key(&mut rt, Key::Down, plain()); firsts.push(rt.state.list.visible.start); }
        assert_eq!(rt.state.list.selection.anchor, Some(6));
        assert_eq!(firsts, [0, 0, 0, 1, 2, 3]);
    }

    /// With 5 rows or fewer showing, Jewel's range is empty and a key never scrolls: the anchor
    /// goes out of view. Ruwel keeps that.
    #[test]
    fn a_short_list_never_scrolls_by_key_as_in_jewel() {
        let mut rt = runtime_sized(40, 120.0);
        key(&mut rt, Key::Tab, plain());
        for _ in 0..8 { key(&mut rt, Key::Down, plain()); }
        assert_eq!((rt.state.list.selection.anchor, rt.state.list.visible.start), (Some(8), 0));
    }

    /// The node keyed `key` in Rune's accessibility tree, with whether an ancestor of it clips.
    fn a11y_node(v: &serde_json::Value, key: &str, clipped: bool) -> Option<(serde_json::Value, bool)> {
        if v["key"] == key { return Some((v.clone(), clipped)) }
        let clips = clipped || v["states"].as_array().is_some_and(|s| s.iter().any(|x| x == "clips"));
        v["children"].as_array()?.iter().find_map(|c| a11y_node(c, key, clips))
    }

    /// After a scroll, a row's bounds in the accessibility tree follow the scroll, and the rows sit
    /// under a node that clips, as Jewel's do (the parity check clips Rune's bounds by it). A viewport
    /// left out of the tree took both away: row 39 kept the bounds of an unscrolled list (#217).
    #[test]
    fn rows_in_the_accessibility_tree_follow_the_scroll() {
        let mut rt = runtime_sized(40, 168.0);
        key(&mut rt, Key::Tab, plain());
        key(&mut rt, Key::End, plain());
        assert!(rt.state.list.visible.start > 0, "the list scrolled");
        let tree = rt.accessibility_json();
        let list = rect(&rt, "list");
        let (row, clipped) = a11y_node(&tree, "row39", false).expect("row39 is in the tree");
        let b: Vec<f64> = row["bounds"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(b[1] >= list[1] as f64 && b[1] + b[3] <= (list[1] + list[3]) as f64 + 0.5, "row39 {b:?} inside the list {list:?}");
        assert!(clipped, "the rows sit under a node that clips");
    }
    fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.rect).expect(k) }

    /// A press below the rows, or on a row that can't be selected, lands on no row: as in Jewel,
    /// whose list takes focus only from a row's pointer handler, it neither focuses the list nor
    /// selects anything (#213). A press on a row still does both.
    #[test]
    fn a_press_beside_the_rows_does_not_focus_the_list() {
        let mut rt = runtime_with(2, SelectionMode::Multiple, 120.0);
        rt.pointer_move(100.0, 100.0); rt.pointer_down(100.0, 100.0); rt.pointer_up(100.0, 100.0); settle(&mut rt);
        assert_eq!((rt.state.list.focused, selected(&rt), rt.state.list.selection.anchor), (false, vec![], None), "below the rows");
        let items = (0..4).map(|i| { let it = ListItem::new(format!("row{i}"), format!("Row {i}")); if i == 1 { it.fixed() } else { it } }).collect();
        let st = St { list: SelectableList::new(items, SelectionMode::Multiple), height: 120.0 };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        press_row(&mut rt, "row1", plain());
        assert_eq!((rt.state.list.focused, selected(&rt)), (false, vec![]), "on a row that can't be selected");
        press_row(&mut rt, "row2", plain());
        assert_eq!((rt.state.list.focused, selected(&rt)), (true, vec!["row2".to_string()]), "on a row");
    }

    #[test]
    fn only_rows_around_the_viewport_are_built() {
        let rt = runtime(10_000, SelectionMode::Multiple);
        let built = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("row"))).count();
        assert!(built > 0 && built < 60, "{built} rows built of 10,000");
    }
}


#[cfg(test)]
mod shadow_tests {
    use super::*;
    use rune::{Cx, Env, KeyEvent};
    struct St { list: SelectableList }
    const A: ListAccess<St> = ListAccess { get: |s| &s.list, get_mut: |s| &mut s.list };
    fn view(s: &St, _: &mut Cx<St>) -> El {
        crate::ruwel::view_pass(|| col().child(col().w(200.0).h(168.0).child(selectable_lazy_column(s, &Theme::light(), "list", A))))
    }

    /// After a scroll, `virtual_rows` mounts its last row beyond the viewport only at the next
    /// commit. The memo check's priming commit lets both of its passes see the same rows, so a list
    /// that scrolled passes it.
    #[test]
    fn a_list_that_scrolled_passes_the_memo_check() {
        let items = (0..40).map(|i| ListItem::new(format!("r{i}"), format!("Row {i}"))).collect();
        let mut rt = crate::ruwel::fonts::runtime(St { list: SelectableList::new(items, SelectionMode::Multiple) }, view, (240.0, 400.0), Env::new(false, 2.0));
        let settle = |rt: &mut rune::Runtime<St>| for _ in 0..30 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        for key in [rune::Key::Tab, rune::Key::Down, rune::Key::Down, rune::Key::Down, rune::Key::Down, rune::Key::Down] {
            rt.key(KeyEvent { key: key.clone(), mods: rune::Mods::default() });
            rt.key_up(KeyEvent { key, mods: rune::Mods::default() });
            settle(&mut rt);
        }
        assert!(rt.state.list.visible.start > 0, "the list scrolled");
        crate::ruwel::memo::Shadow::new().check(&mut rt).expect("no stale memo");
    }
}

#[cfg(test)]
mod focus_return_tests {
    use super::*;
    use crate::ruwel::list_selection::ListSelection;
    use rune::{Cx, Env, KeyEvent};
    struct St { list: SelectableList }
    const A: ListAccess<St> = ListAccess { get: |s| &s.list, get_mut: |s| &mut s.list };
    fn view(s: &St, _: &mut Cx<St>) -> El {
        col().child(col().w(200.0).h(240.0).child(selectable_lazy_column(s, &Theme::light(), "list", A)))
            .child(el().key("other").size(20.0, 20.0).focusable(true))
    }
    fn tab(rt: &mut rune::Runtime<St>, shift: bool) {
        let ev = KeyEvent { key: Key::Tab, mods: rune::Mods { shift, ..Default::default() } };
        rt.key(ev.clone()); rt.key_up(ev);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
    }

    /// The app changes the selection while the list doesn't have focus; when focus comes back, the
    /// anchor follows it, so Down moves from the new selection.
    #[test]
    fn a_selection_changed_while_the_list_was_away_moves_the_anchor_when_focus_returns() {
        let items = (0..20).map(|i| ListItem::new(format!("r{i}"), format!("Row {i}"))).collect();
        let mut rt = crate::ruwel::fonts::runtime(St { list: SelectableList::new(items, SelectionMode::Multiple) }, view, (240.0, 400.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        tab(&mut rt, false);
        rt.key(KeyEvent { key: Key::Down, mods: rune::Mods::default() }); rt.key_up(KeyEvent { key: Key::Down, mods: rune::Mods::default() });
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.list.selected_keys(), ["r1"]);
        tab(&mut rt, false);
        assert!(!rt.state.list.focused, "focus went to the other element");
        rt.update(|s, _| s.list.selection = ListSelection::of(&["r7"], s.list.selection.anchor));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        tab(&mut rt, true);
        assert!(rt.state.list.focused);
        rt.key(KeyEvent { key: Key::Down, mods: rune::Mods::default() }); rt.key_up(KeyEvent { key: Key::Down, mods: rune::Mods::default() });
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.list.selected_keys(), ["r8"]);
    }
}
