//! The selection model of Jewel's `SelectableLazyColumn` (jewel-foundation, `lazy/`): which rows are
//! selected, which row is the anchor (Jewel's `lastActiveItemIndex`), and what each press and key
//! does to them. Pure functions over a list of rows, ported one to one, quirks included, so that the
//! component and its tests share one source of truth.
//!
//! Paths are in jewel-foundation 0.42.0-263.7307.200 (intellij-community tag `idea/263.7307.200`),
//! under `platform/jewel/foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/`.
//!
//! Jewel's quirks that this keeps:
//! - Extending with Shift+Up or Shift+Down only adds rows: turning back never removes one (the TODO
//!   in `SelectableColumnOnKeyEvent.kt`).
//! - Page Up and Page Down act in multiple mode only, and a page is the number of rows that show,
//!   partly shown ones included. They land on the row a page away even when it can't be selected.
//! - Shift+Page Up adds the rows from the target up to the anchor, leaving the anchor out;
//!   Shift+Page Down adds the rows from the anchor up to the target, leaving the target out. The
//!   target becomes the anchor either way.
//! - A press with Shift and Ctrl does nothing, also on macOS, where Ctrl is not the multi-selection
//!   key.
//! - After the selection changes, an anchor that isn't selected moves to the first selected row, in
//!   the order the rows were selected (Kotlin's sets keep it): see [`sync_anchor`]. The list
//!   scrolls to the anchor before that.
//!
//! Jewel is Copyright 2000-2026 JetBrains s.r.o. and contributors, under the Apache License 2.0.

/// The selected keys, in the order they were selected, as Kotlin's `Set` keeps them. Two sets are
/// equal when they hold the same keys, whatever their order.
/// Membership is a hash lookup, so selecting every row of a long list stays linear.
#[derive(Clone, Debug, Default, Eq)]
pub struct KeySet { order: Vec<String>, members: std::collections::HashSet<String> }
impl KeySet {
    pub fn contains(&self, key: &str) -> bool { self.members.contains(key) }
    /// Adds `key` at the end, unless it is already there.
    pub fn insert(&mut self, key: String) -> bool {
        if !self.members.insert(key.clone()) { return false }
        self.order.push(key);
        true
    }
    pub fn remove(&mut self, key: &str) -> bool {
        if !self.members.remove(key) { return false }
        self.order.retain(|k| k != key);
        true
    }
    pub fn len(&self) -> usize { self.order.len() }
    pub fn is_empty(&self) -> bool { self.order.is_empty() }
    /// The keys in the order they were selected.
    pub fn iter(&self) -> impl Iterator<Item = &String> { self.order.iter() }
    fn only(key: String) -> KeySet { let mut s = KeySet::default(); s.insert(key); s }
}
impl PartialEq for KeySet {
    fn eq(&self, other: &KeySet) -> bool { self.members == other.members }
}
impl FromIterator<String> for KeySet {
    fn from_iter<I: IntoIterator<Item = String>>(it: I) -> KeySet { let mut s = KeySet::default(); for k in it { s.insert(k); } s }
}

/// One row of the list: its key, and whether it can be selected (Jewel's
/// `SelectableLazyListKey.Selectable` or `NotSelectable`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRow<'a> { pub key: &'a str, pub selectable: bool }

/// Jewel's `SelectionMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectionMode { None, Single, #[default] Multiple }

/// The selected rows, by key, and the anchor row, by index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSelection { pub selected: KeySet, pub anchor: Option<usize> }

/// The modifier keys held during a press or a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods { pub shift: bool, pub ctrl: bool, pub meta: bool }

/// The keys the list acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKey { Up, Down, Home, End, PageUp, PageDown, A }

/// Jewel's keybindings: Shift extends (`isContiguousSelectionKeyPressed`), and the multi-selection
/// key is ⌘ on macOS and Ctrl elsewhere (`Keybindings.kt:72-101`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings { pub mac: bool }
impl Bindings {
    /// The bindings of the platform Ruwel runs on.
    pub fn host() -> Bindings { Bindings { mac: cfg!(target_os = "macos") } }
    fn multi(self, m: Mods) -> bool { if self.mac { m.meta } else { m.ctrl } }
}

impl ListSelection {
    /// A selection of `keys`, with `anchor`.
    pub fn of(keys: &[&str], anchor: Option<usize>) -> ListSelection {
        ListSelection { selected: keys.iter().map(|k| k.to_string()).collect(), anchor }
    }
    pub fn is_selected(&self, key: &str) -> bool { self.selected.contains(key) }
    fn only(&mut self, rows: &[ListRow], i: usize) {
        self.selected = KeySet::only(rows[i].key.to_string());
        self.anchor = Some(i);
    }
}

fn index_of(rows: &[ListRow], key: &str) -> Option<usize> { rows.iter().position(|r| r.key == key) }

// The actions of `SelectableColumnOnKeyEvent` and `DefaultSelectableLazyColumnEventAction`.

/// `onSelectFirstItem`: only the first selectable row.
pub fn select_first(rows: &[ListRow], s: &mut ListSelection) {
    if let Some(i) = rows.iter().position(|r| r.selectable) { s.only(rows, i) }
}
/// `onSelectLastItem`: only the last selectable row.
pub fn select_last(rows: &[ListRow], s: &mut ListSelection) {
    if let Some(i) = rows.iter().rposition(|r| r.selectable) { s.only(rows, i) }
}
/// `onSelectPreviousItem`: only the nearest selectable row before the anchor.
pub fn select_previous(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    if let Some(i) = (0..a).rev().find(|&i| rows.get(i).is_some_and(|r| r.selectable)) { s.only(rows, i) }
}
/// `onSelectNextItem`: only the nearest selectable row after the anchor.
pub fn select_next(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    if let Some(i) = (a + 1..rows.len()).find(|&i| rows[i].selectable) { s.only(rows, i) }
}
/// `onSelectNextItem` and `onSelectPreviousItem` with `possibleIndexes`: only the first selectable
/// row among `candidates`, in their order; nothing when none is. A speed search passes its matches
/// after or before the anchor.
pub fn select_among(rows: &[ListRow], s: &mut ListSelection, candidates: impl IntoIterator<Item = usize>) {
    if let Some(i) = candidates.into_iter().find(|&i| rows.get(i).is_some_and(|r| r.selectable)) { s.only(rows, i) }
}
/// Whether `mods` with A is Select All for the host's bindings (`isSelectAll`).
pub fn is_select_all(b: Bindings, mods: Mods) -> bool { b.multi(mods) }
/// `onExtendSelectionToFirst`: add every selectable row before the anchor; the first becomes it.
pub fn extend_to_first(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    let mut anchor = a;
    for i in (0..a).rev().filter(|&i| rows[i].selectable) {
        s.selected.insert(rows[i].key.to_string());
        anchor = i;
    }
    s.anchor = Some(anchor);
}
/// `onExtendSelectionToLastItem`: add every selectable row after the anchor; the last becomes it.
pub fn extend_to_last(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    let mut anchor = a;
    for i in (a + 1..rows.len()).filter(|&i| rows[i].selectable) {
        s.selected.insert(rows[i].key.to_string());
        anchor = i;
    }
    s.anchor = Some(anchor);
}
/// `onExtendSelectionWithPreviousItem`: add the nearest selectable row before the anchor.
pub fn extend_previous(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    if let Some(i) = (0..a).rev().find(|&i| rows[i].selectable) {
        s.selected.insert(rows[i].key.to_string());
        s.anchor = Some(i);
    }
}
/// `onExtendSelectionWithNextItem`: add the nearest selectable row after the anchor.
pub fn extend_next(rows: &[ListRow], s: &mut ListSelection) {
    let Some(a) = s.anchor else { return };
    if let Some(i) = (a + 1..rows.len()).find(|&i| rows[i].selectable) {
        s.selected.insert(rows[i].key.to_string());
        s.anchor = Some(i);
    }
}
/// `onScrollPageUpAndSelectItem`: only the row `page` rows before the anchor (or the first),
/// selectable or not.
pub fn page_up(rows: &[ListRow], s: &mut ListSelection, page: usize) {
    if rows.is_empty() { return }
    let target = s.anchor.unwrap_or(0).saturating_sub(page);
    s.only(rows, target);
}
/// `onScrollPageDownAndSelectItem`: only the row `page` rows after the anchor (or the last).
pub fn page_down(rows: &[ListRow], s: &mut ListSelection, page: usize) {
    if rows.is_empty() { return }
    let target = (s.anchor.unwrap_or(0) + page).min(rows.len() - 1);
    s.only(rows, target);
}
/// `onScrollPageUpAndExtendSelection`: add the selectable rows from the target up to the anchor,
/// the anchor left out; the target becomes the anchor.
pub fn page_up_extend(rows: &[ListRow], s: &mut ListSelection, page: usize) {
    if rows.is_empty() { return }
    let a = s.anchor.unwrap_or(0);
    let target = a.saturating_sub(page);
    for r in rows[target..a].iter().filter(|r| r.selectable) { s.selected.insert(r.key.to_string()); }
    s.anchor = Some(target);
}
/// `onScrollPageDownAndExtendSelection`: add the selectable rows from the anchor up to the target,
/// the target left out; the target becomes the anchor.
pub fn page_down_extend(rows: &[ListRow], s: &mut ListSelection, page: usize) {
    if rows.is_empty() { return }
    let a = s.anchor.unwrap_or(0);
    let target = (a + page).min(rows.len() - 1);
    for r in rows[a.min(target)..target].iter().filter(|r| r.selectable) { s.selected.insert(r.key.to_string()); }
    s.anchor = Some(target);
}
/// `onSelectAll`: every selectable row; the anchor stays.
pub fn select_all(rows: &[ListRow], s: &mut ListSelection) {
    s.selected = rows.iter().filter(|r| r.selectable).map(|r| r.key.to_string()).collect();
}
/// `toggleKeySelection`: in multiple mode, toggle `key`; in single mode, select only it. It becomes
/// the anchor.
pub fn toggle(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode, key: &str) {
    match mode {
        SelectionMode::None => return,
        SelectionMode::Single => s.selected = KeySet::only(key.to_string()),
        SelectionMode::Multiple => if !s.selected.remove(key) { s.selected.insert(key.to_string()); },
    }
    s.anchor = index_of(rows, key);
}
/// `onExtendSelectionToKey`: in multiple mode, add the selectable rows from the anchor to `key`,
/// both included; in single mode, select only `key`. In multiple mode `key` becomes the anchor.
pub fn extend_to(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode, key: &str) {
    match mode {
        SelectionMode::None => {}
        SelectionMode::Single => s.selected = KeySet::only(key.to_string()),
        SelectionMode::Multiple => {
            // From the anchor toward the pressed row, in that order (`lastFocussed downTo current`).
            let current = index_of(rows, key).unwrap_or(0);
            let last = s.anchor.unwrap_or(current);
            let order: Vec<usize> = if current > last { (last..=current).collect() } else { (current..=last).rev().collect() };
            for i in order.into_iter().filter(|&i| rows[i].selectable) { s.selected.insert(rows[i].key.to_string()); }
            s.anchor = index_of(rows, key);
        }
    }
}

/// `DefaultSelectableLazyColumnEventAction.handlePointerEventPress`: a press on the row keyed `key`.
pub fn press(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode, b: Bindings, mods: Mods, key: &str) {
    if mods.shift && mods.ctrl { return }
    if mods.shift { return extend_to(rows, s, mode, key) }
    if b.multi(mods) { return toggle(rows, s, mode, key) }
    if mode == SelectionMode::None { return }
    s.selected = KeySet::only(key.to_string());
    s.anchor = index_of(rows, key);
}

/// A secondary press on the row keyed `key` (Jewel 0.43, JEWEL-1295, `handlePointerEventPress`'s
/// first branches): on a selected row it changes nothing, and on another it selects only that row,
/// whatever modifiers are held. On macOS a Ctrl-press is a secondary press, as Compose's window and
/// Rune's both make it.
pub fn secondary_press(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode, key: &str) {
    if mode == SelectionMode::None || s.selected.contains(key) { return }
    s.selected = KeySet::only(key.to_string());
    s.anchor = index_of(rows, key);
}

/// The list's preview key handler (`SelectableLazyColumn.kt:434-454`) and
/// `DefaultSelectableLazyColumnKeyActions.handleOnKeyEvent`: a key going down, `page` rows showing.
/// Returns whether the key was handled, after which the list shows the anchor.
pub fn key_down(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode, b: Bindings, key: ListKey, mods: Mods, page: usize) -> bool {
    init_anchor(rows, s);
    if mode == SelectionMode::None { return false }
    let shift = mods.shift;
    // `handleSingleSelectionEvents`, in both modes.
    match (key, shift) {
        (ListKey::Down, false) => { select_next(rows, s); return true }
        (ListKey::Up, false) => { select_previous(rows, s); return true }
        (ListKey::Home, false) => { select_first(rows, s); return true }
        (ListKey::End, false) => { select_last(rows, s); return true }
        _ => {}
    }
    if mode != SelectionMode::Multiple { return false }
    // `handleMultipleSelectionEvents`.
    match (key, shift) {
        (ListKey::Home, true) => extend_to_first(rows, s),
        (ListKey::End, true) => extend_to_last(rows, s),
        (ListKey::Down, true) => extend_next(rows, s),
        (ListKey::Up, true) => extend_previous(rows, s),
        (ListKey::PageDown, true) => page_down_extend(rows, s, page),
        (ListKey::PageDown, false) => page_down(rows, s, page),
        (ListKey::PageUp, true) => page_up_extend(rows, s, page),
        (ListKey::PageUp, false) => page_up(rows, s, page),
        (ListKey::A, _) if b.multi(mods) => select_all(rows, s),
        _ => return false,
    }
    true
}

/// `SelectableLazyColumn.kt:439-448`, in the list's preview key handler before any action: with no
/// anchor, the first selected row becomes it, or else the first selectable row. Any key but Tab runs
/// it, an unknown one too.
pub fn init_anchor(rows: &[ListRow], s: &mut ListSelection) {
    if s.anchor.is_none() {
        let from_selection = rows.iter().position(|r| s.selected.contains(r.key));
        s.anchor = from_selection.or_else(|| rows.iter().position(|r| r.selectable));
    }
}

/// `SelectableLazyColumn.kt:314-321`: the list took focus. With no anchor and nothing selected, it
/// selects the first selectable row.
pub fn focus_gained(rows: &[ListRow], s: &mut ListSelection, mode: SelectionMode) {
    if mode != SelectionMode::None && s.anchor.is_none() && s.selected.is_empty() { select_first(rows, s) }
}

/// `SelectableLazyColumn.kt:288-311`, the effect that runs when the selection changes: an anchor
/// that isn't a selected row moves to the first selected row, in the order the rows were selected.
/// `before` is the selection before the change; nothing moves when the selection didn't change or
/// is empty, or when there is no anchor.
pub fn sync_anchor(rows: &[ListRow], before: &KeySet, s: &mut ListSelection) {
    if s.selected == *before || s.selected.is_empty() { return }
    let Some(a) = s.anchor else { return };
    if rows.get(a).is_some_and(|r| s.selected.contains(r.key)) { return }
    s.anchor = first_selected_index(rows, s);
}

/// The index of the first selected row still in `rows`, in selection order. One key-to-index map,
/// so it is linear in the rows and the selection, however many selected keys are gone.
fn first_selected_index(rows: &[ListRow], s: &ListSelection) -> Option<usize> {
    let index: std::collections::HashMap<&str, usize> = rows.iter().enumerate().map(|(i, r)| (r.key, i)).collect();
    s.selected.iter().find_map(|k| index.get(k.as_str()).copied())
}

/// `SelectableLazyColumn.kt:288-311` when the rows change (the effect keyed on the key-to-index
/// map): an anchor that isn't a selected row moves to the first selected row that is still in the
/// list, in selection order. With nothing selected Jewel leaves the anchor where it was, even past the
/// end of a list that got shorter, where its key actions would then index out of bounds; Ruwel drops
/// such an anchor instead. Run it only when the rows or the selection changed since the list last
/// saw them, as Jewel's effect runs (see `SelectableList` in `selectable_list.rs`). It builds the
/// key-to-index map once, so it takes time linear in the rows and the selection.
pub fn reconcile_anchor(rows: &[ListRow], s: &mut ListSelection) {
    let first_selected = first_selected_index(rows, s);
    if let Some(first) = first_selected && !s.anchor.is_some_and(|a| rows.get(a).is_some_and(|r| s.selected.contains(r.key))) {
        s.anchor = Some(first);
    }
    if s.anchor.is_some_and(|a| a >= rows.len()) { s.anchor = None }
}

/// `SelectableLazyListState.scrollToItem` (`SelectableLazyListState.kt:81-97`): the first row to
/// scroll to so that row `i` shows, given the rows that show now (`visible`, partly shown ones
/// included), or `None` to stay. The range that counts as showing leaves out 2 rows at the top and
/// 4 at the bottom.
pub fn scroll_to(i: usize, visible: std::ops::Range<usize>) -> Option<usize> {
    let inner = (visible.start + 2)..visible.end.saturating_sub(4);
    if inner.is_empty() || inner.contains(&i) { return None }
    if i < inner.start { Some(i.saturating_sub(2)) } else { Some(i.saturating_sub(inner.len() + 2)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use SelectionMode::{Multiple, Single};
    const NO_MODE: SelectionMode = SelectionMode::None;

    const PC: Bindings = Bindings { mac: false };
    const MAC: Bindings = Bindings { mac: true };
    fn rows(n: usize, not: &[usize]) -> Vec<ListRow<'static>> {
        let keys: &'static [&'static str] = &["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11"];
        (0..n).map(|i| ListRow { key: keys[i], selectable: !not.contains(&i) }).collect()
    }
    fn sel(keys: &[&str], anchor: usize) -> ListSelection { ListSelection::of(keys, Some(anchor)) }
    const SHIFT: Mods = Mods { shift: true, ctrl: false, meta: false };
    const CTRL: Mods = Mods { shift: false, ctrl: true, meta: false };
    const META: Mods = Mods { shift: false, ctrl: false, meta: true };
    const NONE: Mods = Mods { shift: false, ctrl: false, meta: false };

    #[test]
    fn a_plain_press_selects_only_that_row_and_anchors_it() {
        let r = rows(5, &[]);
        let mut s = sel(&["r0", "r1"], 1);
        press(&r, &mut s, Multiple, PC, NONE, "r3");
        assert_eq!(s, sel(&["r3"], 3));
        press(&r, &mut s, NO_MODE, PC, NONE, "r4");
        assert_eq!(s, sel(&["r3"], 3), "no selection in None mode");
    }

    #[test]
    fn the_multi_selection_key_toggles_ctrl_elsewhere_and_cmd_on_macos() {
        let r = rows(5, &[]);
        let mut s = sel(&["r1"], 1);
        press(&r, &mut s, Multiple, PC, CTRL, "r3");
        assert_eq!(s, sel(&["r1", "r3"], 3));
        press(&r, &mut s, Multiple, PC, CTRL, "r1");
        assert_eq!(s, sel(&["r3"], 1), "toggling off keeps the row as the anchor");
        press(&r, &mut s, Multiple, MAC, META, "r4");
        assert_eq!(s, sel(&["r3", "r4"], 4));
        press(&r, &mut s, Multiple, MAC, CTRL, "r0");
        assert_eq!(s, sel(&["r0"], 0), "Ctrl is a plain press on macOS");
        press(&r, &mut s, Single, PC, CTRL, "r2");
        assert_eq!(s, sel(&["r2"], 2), "single mode selects only the row");
    }

    #[test]
    fn shift_press_adds_from_the_anchor_and_never_removes() {
        let r = rows(8, &[3]);
        let mut s = sel(&["r1", "r7"], 1);
        press(&r, &mut s, Multiple, PC, SHIFT, "r5");
        assert_eq!(s, sel(&["r1", "r2", "r4", "r5", "r7"], 5), "r3 can't be selected; r7 stays");
        press(&r, &mut s, Multiple, PC, SHIFT, "r4");
        assert_eq!(s, sel(&["r1", "r2", "r4", "r5", "r7"], 4), "going back removes nothing");
        let mut s = sel(&["r1"], 1);
        press(&r, &mut s, Single, PC, SHIFT, "r5");
        assert_eq!(s, sel(&["r5"], 1), "single mode selects only the row and keeps the anchor");
        let mut s = sel(&["r1"], 1);
        press(&r, &mut s, Multiple, MAC, Mods { shift: true, ctrl: true, meta: false }, "r5");
        assert_eq!(s, sel(&["r1"], 1), "Shift+Ctrl does nothing, on macOS too");
    }

    /// Jewel 0.43's secondary press: a selected row keeps the selection; another becomes the only
    /// one, and the anchor, in single and multiple mode alike.
    #[test]
    fn a_secondary_press_selects_only_a_row_the_selection_lacks() {
        let r = rows(6, &[]);
        let mut s = sel(&["r1", "r2", "r3"], 1);
        secondary_press(&r, &mut s, Multiple, "r2");
        assert_eq!((s.selected.iter().cloned().collect::<Vec<_>>(), s.anchor), (vec!["r1".to_string(), "r2".into(), "r3".into()], Some(1)));
        secondary_press(&r, &mut s, Multiple, "r5");
        assert_eq!((s.selected.iter().cloned().collect::<Vec<_>>(), s.anchor), (vec!["r5".to_string()], Some(5)));
    }

    #[test]
    fn arrows_home_and_end_select_one_row_skipping_rows_that_cannot_be() {
        let r = rows(6, &[0, 3, 5]);
        let mut s = sel(&["r2"], 2);
        assert!(key_down(&r, &mut s, Single, PC, ListKey::Down, NONE, 3));
        assert_eq!(s, sel(&["r4"], 4));
        assert!(key_down(&r, &mut s, Single, PC, ListKey::Down, NONE, 3));
        assert_eq!(s, sel(&["r4"], 4), "nothing selectable after: unchanged, still handled");
        key_down(&r, &mut s, Single, PC, ListKey::Home, NONE, 3);
        assert_eq!(s, sel(&["r1"], 1));
        key_down(&r, &mut s, Single, PC, ListKey::End, NONE, 3);
        assert_eq!(s, sel(&["r4"], 4));
        key_down(&r, &mut s, Single, PC, ListKey::Up, NONE, 3);
        assert_eq!(s, sel(&["r2"], 2));
    }

    #[test]
    fn shift_arrows_add_rows_and_turning_back_removes_none() {
        let r = rows(6, &[]);
        let mut s = sel(&["r2"], 2);
        key_down(&r, &mut s, Multiple, PC, ListKey::Down, SHIFT, 3);
        key_down(&r, &mut s, Multiple, PC, ListKey::Down, SHIFT, 3);
        assert_eq!(s, sel(&["r2", "r3", "r4"], 4));
        key_down(&r, &mut s, Multiple, PC, ListKey::Up, SHIFT, 3);
        assert_eq!(s, sel(&["r2", "r3", "r4"], 3), "Jewel's TODO: turning back removes nothing");
        assert!(!key_down(&r, &mut s, Single, PC, ListKey::Down, SHIFT, 3), "single mode ignores Shift+arrows");
        key_down(&r, &mut s, Multiple, PC, ListKey::Home, SHIFT, 3);
        assert_eq!(s, sel(&["r0", "r1", "r2", "r3", "r4"], 0));
        let mut s = sel(&["r1"], 1);
        key_down(&r, &mut s, Multiple, PC, ListKey::End, SHIFT, 3);
        assert_eq!(s, sel(&["r1", "r2", "r3", "r4", "r5"], 5));
    }

    #[test]
    fn pages_move_by_the_rows_that_show_in_multiple_mode_only() {
        let r = rows(12, &[6]);
        let mut s = sel(&["r2"], 2);
        assert!(!key_down(&r, &mut s, Single, PC, ListKey::PageDown, NONE, 4), "single mode ignores pages");
        key_down(&r, &mut s, Multiple, PC, ListKey::PageDown, NONE, 4);
        assert_eq!(s, sel(&["r6"], 6), "lands on a row that can't be selected, as Jewel does");
        key_down(&r, &mut s, Multiple, PC, ListKey::PageDown, NONE, 40);
        assert_eq!(s, sel(&["r11"], 11), "clamped to the last row");
        key_down(&r, &mut s, Multiple, PC, ListKey::PageUp, NONE, 40);
        assert_eq!(s, sel(&["r0"], 0), "clamped to the first row");
    }

    #[test]
    fn shift_pages_leave_out_the_anchor_going_up_and_the_target_going_down() {
        let r = rows(12, &[4]);
        let mut s = sel(&["r2"], 2);
        key_down(&r, &mut s, Multiple, PC, ListKey::PageDown, SHIFT, 4);
        assert_eq!(s, sel(&["r2", "r3", "r5"], 6), "r2..r6 without r6, and r4 can't be selected");
        let mut s = sel(&["r8"], 8);
        key_down(&r, &mut s, Multiple, PC, ListKey::PageUp, SHIFT, 4);
        assert_eq!(s, sel(&["r5", "r6", "r7", "r8"], 4), "r4..r8 without r8 (already selected), r4 skipped");
    }

    #[test]
    fn select_all_takes_the_multi_selection_key_and_keeps_the_anchor() {
        let r = rows(4, &[2]);
        let mut s = sel(&["r1"], 1);
        assert!(!key_down(&r, &mut s, Multiple, MAC, ListKey::A, CTRL, 3), "Ctrl+A on macOS does nothing");
        assert!(key_down(&r, &mut s, Multiple, MAC, ListKey::A, META, 3));
        assert_eq!(s, sel(&["r0", "r1", "r3"], 1));
        let mut s = sel(&["r1"], 1);
        assert!(key_down(&r, &mut s, Multiple, PC, ListKey::A, CTRL, 3));
        assert_eq!(s.selected.len(), 3);
        assert!(!key_down(&r, &mut s, Single, PC, ListKey::A, CTRL, 3), "single mode has no select all");
    }

    #[test]
    fn a_key_without_an_anchor_starts_from_the_selection_or_the_first_selectable_row() {
        let r = rows(5, &[0]);
        let mut s = ListSelection::of(&["r3"], None);
        key_down(&r, &mut s, Multiple, PC, ListKey::Down, NONE, 3);
        assert_eq!(s, sel(&["r4"], 4), "from the selected r3");
        let mut s = ListSelection::default();
        key_down(&r, &mut s, Multiple, PC, ListKey::Down, NONE, 3);
        assert_eq!(s, sel(&["r2"], 2), "from r1, the first selectable row");
        let mut s = ListSelection::default();
        assert!(!key_down(&r, &mut s, NO_MODE, PC, ListKey::Down, NONE, 3));
        assert_eq!(s, ListSelection { selected: KeySet::default(), anchor: Some(1) }, "the anchor is set even in None mode");
    }

    /// Jewel's effect on a selection change: an anchor that isn't selected moves to the first
    /// row selected, in selection order.
    #[test]
    fn an_anchor_left_unselected_moves_to_the_first_row_selected() {
        let r = rows(12, &[9]);
        // Shift+Page Down from row 7 leaves the target, row 14 (here 11), out, and the anchor there.
        let mut s = sel(&["r7"], 7);
        let before = s.selected.clone();
        page_down_extend(&r, &mut s, 4);
        assert_eq!(s.anchor, Some(11));
        sync_anchor(&r, &before, &mut s);
        assert_eq!(s, sel(&["r7", "r8", "r10"], 7));
        // A ⌘-press that takes the anchor off moves it to the first row selected, r10 before r2.
        let mut s = sel(&["r10"], 10);
        press(&r, &mut s, Multiple, MAC, META, "r2");
        press(&r, &mut s, Multiple, MAC, META, "r4");
        let before = s.selected.clone();
        press(&r, &mut s, Multiple, MAC, META, "r4");
        sync_anchor(&r, &before, &mut s);
        assert_eq!(s, sel(&["r2", "r10"], 10), "selection order, not list order");
        // No change, or nothing selected: the anchor stays.
        let mut s = sel(&["r1"], 3);
        let before = s.selected.clone();
        sync_anchor(&r, &before, &mut s);
        assert_eq!(s.anchor, Some(3));
    }

    /// A Shift-press adds the rows from the anchor toward the pressed row, in that order.
    #[test]
    fn a_shift_press_selects_from_the_anchor_toward_the_row() {
        let r = rows(6, &[]);
        let mut s = sel(&["r4"], 4);
        press(&r, &mut s, Multiple, PC, SHIFT, "r1");
        assert_eq!(s.selected.iter().cloned().collect::<Vec<_>>(), ["r4", "r3", "r2", "r1"]);
    }

    /// After the rows change, as Jewel's effect on the key-to-index map: an anchor that isn't
    /// selected moves to the first selected row still there; one past the end goes.
    #[test]
    fn the_anchor_follows_the_rows_when_they_change() {
        let long = rows(10, &[]);
        let short = rows(4, &[]);
        let mut s = sel(&["r8", "r2"], 8);
        reconcile_anchor(&short, &mut s);
        assert_eq!(s.anchor, Some(2), "r8 is gone: the anchor moves to r2, the first selected row still there");
        let mut s = sel(&[], 8);
        reconcile_anchor(&short, &mut s);
        assert_eq!(s.anchor, None, "nothing selected and the anchor past the end: it goes");
        let mut s = sel(&["r3"], 3);
        reconcile_anchor(&long, &mut s);
        assert_eq!(s.anchor, Some(3), "unchanged rows: nothing moves");
        // A key after the change starts from a valid anchor, and doesn't index past the end.
        let mut s = sel(&[], 8);
        reconcile_anchor(&short, &mut s);
        assert!(key_down(&short, &mut s, Multiple, PC, ListKey::PageDown, SHIFT, 3));
        assert_eq!(s, sel(&["r0", "r1", "r2"], 3));
    }

    /// Reconciling after a long prefix of rows went takes linear time: one key-to-index map.
    #[test]
    fn reconciling_a_long_list_is_fast() {
        let keys: Vec<String> = (0..200_000).map(|i| format!("k{i}")).collect();
        let all: Vec<ListRow> = keys.iter().map(|k| ListRow { key: k, selectable: true }).collect();
        let mut s = ListSelection::default();
        select_all(&all, &mut s);
        s.anchor = Some(150_000);
        // The first 100,000 rows go: index 150,000 is past the end, so the anchor moves to k100000,
        // the first selected row left.
        let rest = &all[100_000..];
        assert_fast(|| {
            let mut s = s.clone();
            let start = Instant::now();
            reconcile_anchor(rest, &mut s);
            let took = start.elapsed();
            assert_eq!(s.anchor, Some(0));
            took
        });
    }

    /// A ⌘-press that takes off the anchor after half of a long selection's rows went: the anchor
    /// moves to the first selected row left, in linear time (it took 7.3 s with a scan per key).
    #[test]
    fn syncing_the_anchor_after_rows_went_is_fast() {
        let keys: Vec<String> = (0..100_000).map(|i| format!("k{i}")).collect();
        let all: Vec<ListRow> = keys.iter().map(|k| ListRow { key: k, selectable: true }).collect();
        let mut s = ListSelection::default();
        select_all(&all, &mut s);
        let rest = &all[50_000..];
        s.anchor = Some(0);
        assert_fast(|| {
            let mut s = s.clone();
            let start = Instant::now();
            let before = s.selected.clone();
            press(rest, &mut s, Multiple, MAC, META, "k50000");
            sync_anchor(rest, &before, &mut s);
            let took = start.elapsed();
            assert_eq!(s.anchor, Some(1), "k50000 is off: the anchor moves to k50001, the first selected row left");
            took
        });
    }

    /// Selecting every row of a long list takes linear time.
    #[test]
    fn select_all_of_a_long_list_is_fast() {
        let keys: Vec<String> = (0..200_000).map(|i| format!("k{i}")).collect();
        let r: Vec<ListRow> = keys.iter().map(|k| ListRow { key: k, selectable: true }).collect();
        assert_fast(|| {
            let mut s = ListSelection::default();
            let start = Instant::now();
            select_all(&r, &mut s);
            let took = start.elapsed();
            assert_eq!(s.selected.len(), 200_000);
            took
        });
    }

    /// One of up to five runs takes less than 2 s. A busy machine makes some runs slow, and work that is not linear makes
    /// all of them slow.
    #[track_caller]
    fn assert_fast(run: impl Fn() -> Duration) {
        let mut took = Vec::new();
        while took.len() < 5 {
            took.push(run());
            if took.last().unwrap().as_secs() < 2 { return }
        }
        panic!("{took:?}");
    }

    #[test]
    fn focus_selects_the_first_row_only_when_nothing_is_selected() {
        let r = rows(4, &[0]);
        let mut s = ListSelection::default();
        focus_gained(&r, &mut s, Multiple);
        assert_eq!(s, sel(&["r1"], 1));
        let mut s = ListSelection::of(&["r3"], None);
        focus_gained(&r, &mut s, Multiple);
        assert_eq!(s, ListSelection::of(&["r3"], None));
        let mut s = ListSelection::default();
        focus_gained(&r, &mut s, NO_MODE);
        assert_eq!(s, ListSelection::default());
    }

    #[test]
    fn scrolling_keeps_two_rows_above_and_four_below() {
        // Rows 10..20 show: 12..16 count as showing.
        assert_eq!(scroll_to(13, 10..20), None);
        assert_eq!(scroll_to(11, 10..20), Some(9), "above: two rows above it");
        assert_eq!(scroll_to(0, 10..20), Some(0));
        assert_eq!(scroll_to(16, 10..20), Some(10), "below: the range's size (4) plus 2 above it");
        assert_eq!(scroll_to(30, 10..20), Some(24));
        assert_eq!(scroll_to(3, 0..5), None, "too few rows show to count any: stay");
    }
}
