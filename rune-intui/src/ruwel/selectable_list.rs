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
use std::marker::PhantomData;
use super::list_selection::{self, Bindings, ListKey, ListRow, ListSelection, Mods, SelectionMode};
use super::speed_search::{self, SearchAccess, Searched, SearchAccessor};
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
///
/// Build it with [`ListAccess::new`], in a `const` with `fn`s or in the view with closures that
/// capture what they need, such as the row of a table the list is in (#442).
pub struct ListAccess<S, G = fn(&S) -> &SelectableList, M = fn(&mut S) -> &mut SelectableList> {
    pub get: G,
    pub get_mut: M,
    /// The app's state type, which only the accessors name.
    _s: PhantomData<fn(&S)>,
}
impl<S, G: Copy, M: Copy> Clone for ListAccess<S, G, M> { fn clone(&self) -> Self { *self } }
impl<S, G: Copy, M: Copy> Copy for ListAccess<S, G, M> {}
impl<S, G: Fn(&S) -> &SelectableList + Copy + 'static, M: Fn(&mut S) -> &mut SelectableList + Copy + 'static> ListAccess<S, G, M> {
    pub const fn new(get: G, get_mut: M) -> Self { ListAccess { get, get_mut, _s: PhantomData } }
}

/// Where a list's state lives, as the list's functions reach it: a [`ListAccess`].
pub trait ListAccessor<S>: Copy + 'static {
    fn get<'a>(&self, s: &'a S) -> &'a SelectableList;
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut SelectableList;
}
impl<S: 'static, G: Fn(&S) -> &SelectableList + Copy + 'static, M: Fn(&mut S) -> &mut SelectableList + Copy + 'static> ListAccessor<S> for ListAccess<S, G, M> {
    fn get<'a>(&self, s: &'a S) -> &'a SelectableList { (self.get)(s) }
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut SelectableList { (self.get_mut)(s) }
}

/// Jewel's `SimpleListItem` with a text: a row `row_height` tall, its background drawn inside the
/// outer padding with rounded corners, and one line of text, ellipsized, inside the inner padding.
pub fn simple_list_item(t: &Theme, label: &str, selected: bool, active: bool) -> El { simple_list_item_matched(t, label, selected, active, &[]) }

/// [`simple_list_item`] with a speed search's `matches` (byte ranges of `label`) highlighted, as
/// Jewel's `highlightTextSearch` and `highlightSpeedSearchMatches` (`search/Highlight.kt`) do: each
/// range in the match's foreground, over a rounded rectangle as wide as the range's characters and
/// as tall as the line, grown by the style's top and bottom padding (not its start and end), filled
/// with a horizontal gradient from `start_background` to `end_background`.
pub fn simple_list_item_matched(t: &Theme, label: &str, selected: bool, active: bool, matches: &[Range<usize>]) -> El {
    let (c, m) = (&t.simple_list_item.colors, &t.simple_list_item.metrics);
    let content = c.content_for(selected, active).unwrap_or(t.content_color);
    let label = if matches.is_empty() {
        text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(content)
    } else { matched_label(t, label, content, matches, MatchLine::ListRow) };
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

/// Inter's ascent over its ascent and descent (`hhea`: 1984 and 494 units).
const INTER_ASCENT_SHARE: f32 = 1984.0 / (1984.0 + 494.0);

/// The highlight boxes of `matches` in `label`, as (start, end) points from the label's start.
/// Ranges side by side on the line merge into one box.
fn match_boxes(label: &str, style: rune::TextStyle, matches: &[Range<usize>]) -> Vec<(f32, f32)> {
    // Where the character at byte `i` starts in the whole label. A prefix measured alone ends
    // without the kerning pair it makes with the next character, as in "Set|tings", while Compose's
    // `getBoundingBox` takes its edges from the shaped line: so measure through that character and
    // take its own advance back off.
    let advance = |i: usize| match label[i..].chars().next() {
        Some(c) => {
            let through = i + c.len_utf8();
            super::caret::advance(&label[..through], style) - super::caret::advance(&label[i..through], style)
        }
        None => super::caret::advance(label, style),
    };
    let mut boxes: Vec<(f32, f32)> = vec![];
    let mut sorted = matches.to_vec();
    sorted.sort_by_key(|r| r.start);
    for r in sorted.iter().filter(|r| r.start < r.end && r.end <= label.len()) {
        let (x0, x1) = (advance(r.start), advance(r.end));
        match boxes.last_mut() {
            Some(last) if (last.1 - x0).abs() < 0.01 => last.1 = x1,
            _ => boxes.push((x0, x1)),
        }
    }
    boxes
}

/// Which line Compose's `getBoundingBox` gives a matched label (#552), which the highlight grows
/// from: the parity runs measure each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MatchLine {
    /// A row of a list or tree (`SimpleListItem`): the untrimmed line, `lineHeight` tall.
    ListRow,
    /// A label anywhere else, a plain `Text`: Inter's natural line, ascent and descent, ending
    /// where the trimmed text ends (`getBoundingBox` of a `Text` outside a list, as the
    /// `matched_text` fixture's oracle reads it: -0.4 to 31 px at 2x, for 31 px of text).
    Text,
}

/// How far the highlight reaches above and below the label's line box, before the style's
/// padding: the line `getBoundingBox` gives against Rune's trimmed line (see [`matched_label`]).
fn highlight_spread(t: &Theme, style: rune::TextStyle, line: MatchLine) -> (f32, f32) {
    let natural = style.size * super::theme::INTER_LINE_EM;
    // The trimmed line the label takes at 2x, where the parity run measures it: 15.5 points.
    let trimmed = t.default_text_style.compose_lines(2.0).map_or(natural, |c| c.single / 2.0);
    match line {
        MatchLine::ListRow => {
            let leading = (t.default_text_style.line_height - trimmed).max(0.0);
            let below = ((t.default_text_style.line_height - natural) * (1.0 - INTER_ASCENT_SHARE)).clamp(0.0, leading);
            (leading - below, below)
        }
        MatchLine::Text => ((natural - trimmed).max(0.0), 0.0),
    }
}

/// A label with its matches highlighted (see [`simple_list_item_matched`]). The rectangles lie
/// behind the text, placed by the advance of the text before each range, as Compose's
/// `getBoundingBox` places a character by its advance; ranges side by side on the line merge.
pub(crate) fn matched_label(t: &Theme, label: &str, content: rune::Color, matches: &[Range<usize>], line: MatchLine) -> El {
    let style = t.body();
    let (mc, mm) = (&t.search_match.colors, &t.search_match.metrics);
    let boxes = match_boxes(label, style, matches);
    let spans: Vec<rune::Span> = matches.iter().map(|r| rune::Span::new(r.start, r.end).color(mc.foreground)).collect();
    // Compose's `getBoundingBox` gives the line untrimmed, `lineHeight` (17 points) tall, while the
    // text takes the trimmed line, Inter's ascent and descent, rounded up to device pixels with the
    // baseline kept a descent above its bottom; Rune's trimmed line (`El::text_box_trim`) ends where
    // Compose's does. The untrimmed line spreads its leading over Inter's natural height in
    // proportion to the ascent and descent (`LineHeightStyle.Alignment.Proportional`), from that
    // baseline: the descent's share goes below the box, and the rest, with the rounding, above it.
    let (above, below) = highlight_spread(t, style, line);
    let mut stack = el();
    for (x0, x1) in boxes {
        let h = t.global_metrics.row_height;
        let radius = mm.corner_size.resolve(x1 - x0, h);
        // Compose draws the highlight at its exact sub-pixel edges (`drawRoundRect` behind the
        // text), so it doesn't snap to whole device pixels as a Rune box does by default.
        let fill = el().pixel_snap(false);
        // Int UI's two colours are the same.
        let fill = if mc.start_background == mc.end_background { fill.fill(mc.start_background) } else {
            fill.linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, mc.start_background), (1.0, mc.end_background)])
        };
        stack = stack.child(fill.pin(Some(x0), Some(-mm.padding.top - above), None, Some(-mm.padding.bottom - below)).w(x1 - x0).radius(radius));
    }
    stack.child(text(label.to_string()).spans(spans).font(style).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(content))
}

/// Jewel's `SelectableLazyColumn`: the list keyed `key`, its state at `access`, its rows drawn as
/// [`simple_list_item`]. The caller sizes it; its rows scroll inside it.
pub fn selectable_lazy_column<S: super::HasIx, L: ListAccessor<S>>(s: &S, t: &Theme, key: &'static str, access: L) -> El { column(s, t, key, access, None::<SearchAccess<S>>) }

/// The list, with a speed search over it when `search` is given (`speed_search`).
pub(crate) fn column<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>>(s: &S, t: &Theme, key: &'static str, access: L, search: Option<Q>) -> El {
    let l = access.get(s);
    let row_h = t.global_metrics.row_height;
    let theme = t.clone();
    let viewport_key = format!("{key}_viewport");
    let rows = col().key(viewport_key.clone()).role("presentation").w_full().growth(GrowthSpec::default())
        .virtual_rows(l.items.len(), row_h,
            move |s: &S, i| access.get(s).items[i].key.as_str().into(),
            move |s: &S, i| list_row(s, &theme, key, access, search, i))
        .on_visible_rows(move |s: &mut S, r| { access.get_mut(s).visible = r; false });
    // The rows scroll in a viewport of their own, with no key and no role, as in
    // `scrollable_container`: Rune exposes it as a scroll view that clips, so the rows' bounds in the
    // accessibility tree follow the scroll (#217). Left out of the tree ("presentation"), it took the
    // scroll and the clip with it. The rows inside carry the key that `scroll_to_y` targets, and the
    // list itself is the keyed, focusable element around it, with no role, as Jewel's `LazyColumn`.
    let viewport = col().w_full().h_full().scroll(ScrollSpec { stick_bottom: false }).a11y_clip().child(rows);
    // Jewel's list takes focus only from a row's pointer handler (it asks for focus): a press below
    // the rows, or on a row that can't be selected, which has no handler, leaves the focus where it
    // is (#213). A layer behind the rows takes those presses and keeps the focus
    // (`keeps_text_selection`: Rune would otherwise focus the list around it), and each row's press
    // focuses the list itself.
    let beside = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .keeps_text_selection().on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase));
    // While the search shows, its input has the focus and comes next in the Tab order: the list
    // leaves the order, so Shift+Tab from the input goes to what comes before the list.
    let searching = search.is_some_and(|a| a.get(s).visible);
    col().key(key).role("group").w_full().h_full()
        .focusable(!searching).no_focus_ring()
        .chain_on_focus_change(move |s: &mut S, focused, tx| {
            tx.instant();
            // The focus goes to the search's input and back while the list keeps it in Jewel
            // (`speed_search`): the list's own focus rules don't run for that.
            let searching = search.is_some_and(|a| a.get(s).visible || a.get(s).returning);
            if let Some(a) = search { a.get_mut(s).returning = false }
            let l = access.get_mut(s);
            l.focused = focused;
            if focused && !searching {
                let rows: Vec<ListRow> = l.rows();
                let mut sel = l.selection.clone();
                // A Tab on macOS sends a typed '\t' after the press that moved focus, and Jewel's
                // preview key handler lets only Key.Tab through, so the typed character sets the
                // anchor (`init_anchor`) and the focus effect then selects nothing. Both oracles send
                // that typed character, as a desktop window does; a focus that the keyboard didn't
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
        .on_key(move |s: &mut S, k, tx| key_down(s, k, tx, key, access, search, row_h))
        .child(beside)
        .child(viewport)
        .children(search.and_then(|a| super::speed_search::entries_watch(s, key, Searched::<_, super::lazy_tree::TreeAccess<S>>::List(access), a, row_h)))
}

/// A key down on the list keyed `key`: the speed search's first, when there is one, then the list's.
/// The search's input calls it too, as the list takes the keys in Jewel while the input shows.
pub(crate) fn key_down<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>>(s: &mut S, k: &rune::KeyEvent, tx: &mut rune::Tx, key: &'static str, access: L,
                                    search: Option<Q>, row_h: f32) -> bool {
    let viewport_key = format!("{key}_viewport");
    if let Some(a) = search && speed_search::list_key_preview(s, k, tx, key, Searched::<_, super::lazy_tree::TreeAccess<S>>::List(access), a, row_h) { return true }
    if k.key == Key::Tab { return false }
    let mods = Mods { shift: k.mods.shift, ctrl: k.mods.ctrl, meta: k.mods.cmd };
    // While a search shows text, Down and Up step through its matches, and Select All does nothing
    // (`SpeedSearchableLazyColumnKeyActions`).
    let searching = search.map(|a| a.get(s)).filter(|ss| ss.visible);
    let matching = searching.filter(|ss| !ss.search_text().is_empty()).map(|ss| ss.matching_indexes().to_vec());
    let select_all_blocked = searching.is_some();
    let l = access.get_mut(s);
    let rows: Vec<ListRow> = l.rows();
    let mut sel = l.selection.clone();
    l.reconcile(&rows, &mut sel);
    let lk = list_key(&k.key);
    let plain = !mods.shift && !mods.ctrl && !mods.meta;
    let handled = match (lk, &matching) {
        (Some(ListKey::A), _) if select_all_blocked && l.mode == SelectionMode::Multiple && list_selection::is_select_all(Bindings::host(), mods) => true,
        (Some(lk @ (ListKey::Down | ListKey::Up)), Some(m)) if plain && sel.anchor.is_some() => {
            let a = sel.anchor.unwrap();
            let next: Vec<usize> = if lk == ListKey::Down { m.iter().copied().filter(|&i| i > a).collect() }
                else { m.iter().copied().filter(|&i| i < a).rev().collect() };
            list_selection::select_among(&rows, &mut sel, next);
            true
        }
        (Some(lk), _) => list_selection::key_down(&rows, &mut sel, l.mode, Bindings::host(), lk, mods, l.visible.len()),
        (None, _) => { if sel.anchor.is_none() { list_selection::key_down(&rows, &mut sel, SelectionMode::None, Bindings::host(), ListKey::Down, mods, 0); } false }
    };
    // Jewel's `LazyColumn` doesn't scroll by key, so a scrolling key the list's rules leave (Page
    // Down in single mode) still stays here: Rune's viewport would scroll on it.
    let scrolling = matches!(k.key, Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown);
    // Jewel scrolls to the anchor the key left, then its selection effect moves an anchor that
    // isn't selected (`sync_anchor`).
    let to = sel.anchor.and_then(|a| list_selection::scroll_to(a, l.visible.clone()));
    list_selection::sync_anchor(&rows, &l.selection.selected, &mut sel);
    let changed = l.selection.selected != sel.selected;
    l.selection = sel;
    l.saw();
    if handled {
        tx.instant();
        if let Some(first) = to { tx.scroll_to_y(viewport_key.clone(), first as f32 * row_h) }
    }
    if changed && let Some(a) = search { speed_search::follow_matches(s, tx, key, Searched::<_, super::lazy_tree::TreeAccess<S>>::List(access), a, row_h) }
    handled || scrolling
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
fn list_row<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>>(s: &S, t: &Theme, list_key: &'static str, access: L, search: Option<Q>, i: usize) -> El {
    let l = access.get(s);
    let ss = search.map(|a| a.get(s));
    let item = &l.items[i];
    let selected = l.selection.is_selected(&item.key);
    let row_key = item.key.clone();
    // A row has no role, as Jewel's has none, and accessibility can't press it, as Jewel's
    // `pointerInput` exposes no click: the press lies on a layer over the row that accessibility
    // doesn't see, since a pressable element reads as a button.
    // A secondary press, which Rune reports only on its release, acts as it goes down, as Jewel's
    // row handles the press (0.43, `list_selection::secondary_press`), and focuses the list too.
    let secondary_key = row_key.clone();
    let press_key = super::derived_keys::press_layer(&item.key);
    let press = el().key(press_key.as_str()).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden();
    let press = super::landed_press::on_landed_press(press, press_key, rune::PointerButton::Secondary, move |s: &mut S, _, tx| {
            if super::inspector::is_picking_active() { return }
            tx.instant();
            if let Some(a) = search { super::speed_search::hide_on_focus_loss(s, Searched::<_, super::lazy_tree::TreeAccess<S>>::List(access), a) }
            tx.focus(list_key, false);
            let l = access.get_mut(s);
            let rows: Vec<ListRow> = l.rows();
            let mut sel = l.selection.clone();
            l.reconcile(&rows, &mut sel);
            list_selection::secondary_press(&rows, &mut sel, l.mode, &secondary_key);
            list_selection::sync_anchor(&rows, &l.selection.selected, &mut sel);
            l.selection = sel;
            l.saw();
        })
        .on_drag(move |s: &mut S, d, tx| {
            super::interaction::note_press(s, d.phase);
            if d.phase != rune::Phase::Down { return }
            tx.instant();
            // A press while the search shows takes the focus off its input, which hides the search
            // (`dismissOnLoseFocus`). It hides here, so the list is back in the Tab order and takes
            // the focus this asks for.
            if let Some(a) = search { super::speed_search::hide_on_focus_loss(s, Searched::<_, super::lazy_tree::TreeAccess<S>>::List(access), a) }
            tx.focus(list_key, false);
            let m = tx.mods();
            let mods = Mods { shift: m.shift, ctrl: m.ctrl, meta: m.cmd };
            let l = access.get_mut(s);
            let rows: Vec<ListRow> = l.rows();
            let mut sel = l.selection.clone();
            l.reconcile(&rows, &mut sel);
            list_selection::press(&rows, &mut sel, l.mode, Bindings::host(), mods, &row_key);
            list_selection::sync_anchor(&rows, &l.selection.selected, &mut sel);
            l.selection = sel;
            l.saw();
        });
    // While the search's input has the focus, the list still draws active, as it keeps the focus in
    // Jewel. Each row shows its match.
    let active = l.focused || ss.is_some_and(|ss| ss.visible);
    let matches = ss.and_then(|ss| ss.match_for(&item.label)).unwrap_or(&[]);
    let row = el().key(item.key.clone()).label(item.label.clone()).role("group").w_full()
        .child(simple_list_item_matched(t, &item.label, selected, active, matches));
    // Jewel gives a row that can't be selected no pointer handler (`appendEntry`,
    // SelectableLazyColumn.kt:496-512), so a press on it changes nothing.
    if item.selectable { row.child(press) } else { row }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::list_selection::ListSelection;
    use rune::{Cx, Env, KeyEvent, Runtime};

    /// Lists built from rows, each reaching its state through closures that capture the row's index
    /// (#442): a click on an item selects it in its own row's list only.
    #[test]
    fn accessors_capture_their_row() {
        struct Rows { ix: crate::ruwel::Ix, lists: [SelectableList; 2] }
        impl crate::ruwel::HasIx for Rows {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut root = col().gap(8.0);
            for (r, key) in ["list_0", "list_1"].into_iter().enumerate() {
                let access = ListAccess::new(move |s: &Rows| &s.lists[r], move |s: &mut Rows| &mut s.lists[r]);
                root = root.child(col().w(200.0).h(80.0).child(selectable_lazy_column(s, &t, key, access)));
            }
            root
        }
        let list = |p: &str| SelectableList::new(vec![ListItem::new(format!("{p}a"), "A"), ListItem::new(format!("{p}b"), "B")], SelectionMode::Single);
        let st = Rows { ix: crate::ruwel::Ix::default(), lists: [list("r0_"), list("r1_")] };
        let mut rt = crate::ruwel::fonts::runtime(st, rows_view, (240.0, 200.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("r1_b").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.3); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        assert!(rt.state.lists[0].selected_keys().is_empty(), "row zero's list keeps no selection");
        assert_eq!(rt.state.lists[1].selected_keys(), ["r1_b"]);
    }

    /// A match runs from the theme's start background to its end background (#21).
    #[test]
    fn a_match_with_two_backgrounds_draws_a_gradient() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let mut t = Theme::light();
            let color = |hex| rune::color::hex(hex).unwrap();
            (t.search_match.colors.start_background, t.search_match.colors.end_background) = (color("#FF0000"), color("#0000FF"));
            #[allow(clippy::single_range_in_vec_init)]
            col().child(el().key("row").w(200.0).child(simple_list_item_matched(&t, "settings", false, true, &[0..8])))
        }
        let mut rt = crate::ruwel::fonts::runtime((), view, (240.0, 60.0), Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (w, _, px) = rt.capture_subtree_pixels("row").unwrap().to_rgba().unwrap();
        // A line of pixels in the padding above the text.
        let line: Vec<[u8; 3]> = px.as_chunks::<4>().0.iter().skip(5 * w as usize).take(w as usize).filter(|p| p[3] == 255 && p[1] == 0).map(|p| [p[0], p[1], p[2]]).collect();
        assert!(line.len() > 60, "the match is there: {}", line.len());
        let (first, last) = (line[0], line[line.len() - 1]);
        assert!(first[0] > 200 && first[2] < 90 && last[2] > 200 && last[0] < 90, "from red to blue: {first:?} {last:?}");
        assert!(line.windows(2).all(|p| p[1][0] <= p[0][0].saturating_add(1)), "the red only goes down");
    }

    /// Inter 13 in a 17-point line: Rune's line box is 15.5 points, Inter's natural height 15.73.
    /// Compose's box reaches a descent's share of 17 - 15.73 below the line box, 0.253 points, and
    /// the rest of the 1.5 points above it: measured on screen at 2x, the highlight's edges fall at
    /// 274.51 and 316.51 device px in Jewel (#245).
    #[test]
    fn the_highlight_spreads_the_leading_as_composes_bounding_box() {
        let t = Theme::light();
        let (above, below) = highlight_spread(&t, t.body(), MatchLine::ListRow);
        assert!((below - 0.2534).abs() < 1e-3, "{below}");
        assert!((above - 1.2466).abs() < 1e-3, "{above}");
    }

    /// A label outside a list (#552): Compose's box is Inter's natural line, 15.73 points, ending
    /// where Rune's 15.5-point line ends, so the highlight reaches 0.23 points above the line box and
    /// none below it, as the `matched_text` fixture's oracle reads `getBoundingBox` (-0.4 to 31 px at 2x).
    #[test]
    fn a_label_outside_a_list_spreads_to_inters_natural_line() {
        let t = Theme::light();
        let (above, below) = highlight_spread(&t, t.body(), MatchLine::Text);
        assert_eq!(below, 0.0);
        assert!((above - 0.2290).abs() < 2e-3, "{above}");
    }

    /// A match ends where its last character ends in the whole shaped label, so the kerning pair it
    /// makes with the next character counts, as Compose's `getBoundingBox` does: "Set" in
    /// "Settings.kt" ends before "Set" measured alone, since Inter kerns "tt".
    #[test]
    fn a_match_ends_where_the_shaped_label_puts_its_last_character() {
        let _fonts = crate::ruwel::fonts::text_system();
        let style = Theme::light().body();
        let w = |s: &str| super::super::caret::advance(s, style);
        let set = 0..3;
        let boxes = match_boxes("Settings.kt", style, std::slice::from_ref(&set));
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].0, 0.0);
        assert!((boxes[0].1 - (w("Sett") - w("t"))).abs() < 1e-4, "{boxes:?}");
        assert!(boxes[0].1 < w("Set") - 0.05, "Inter kerns tt, so the match ends before Set alone: {} vs {}", boxes[0].1, w("Set"));
    }

    struct St { ix: crate::ruwel::Ix, list: SelectableList, height: f32 }
    impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
    const ACCESS: ListAccess<St> = ListAccess::new(|s| &s.list, |s| &mut s.list);
    fn view(s: &St, _: &mut Cx<St>) -> El {
        let t = Theme::light();
        col().child(col().w(200.0).h(s.height).child(selectable_lazy_column(s, &t, "list", ACCESS)))
    }
    fn runtime(n: usize, mode: SelectionMode) -> Runtime<St> { runtime_with(n, mode, 120.0) }
    fn runtime_sized(n: usize, height: f32) -> Runtime<St> { runtime_with(n, SelectionMode::Multiple, height) }
    fn runtime_with(n: usize, mode: SelectionMode, height: f32) -> Runtime<St> {
        let items = (0..n).map(|i| ListItem::new(format!("row{i}"), format!("Row {i}"))).collect();
        let st = St { ix: Default::default(), list: SelectableList::new(items, mode), height };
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

    /// A secondary press (a right press, or a Ctrl-press on macOS) acts as it goes down, as Jewel
    /// 0.43's row does: on a row the selection holds it changes nothing, whatever the modifiers,
    /// and on another it selects only that row; either way it focuses the list (#483).
    #[test]
    fn a_secondary_press_selects_only_an_unselected_row() {
        let mut rt = runtime(20, SelectionMode::Multiple);
        press_row(&mut rt, "row1", plain());
        press_row(&mut rt, "row3", rune::Mods { shift: true, ..plain() });
        let at = |rt: &Runtime<St>, k: &str| { let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.rect).expect(k); (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0) };
        let (x, y) = at(&rt, "row2");
        rt.pointer_move(x, y); rt.secondary_down(x, y);
        assert_eq!(selected(&rt), ["row1", "row2", "row3"], "a selected row keeps the selection, on the press already");
        rt.secondary_up(x, y); settle(&mut rt);
        rt.physical_input(rune::PhysicalInput::Modifiers(rune::Mods { shift: true, ctrl: true, ..plain() }));
        let (x, y) = at(&rt, "row4");
        rt.pointer_move(x, y); rt.secondary_down(x, y); settle(&mut rt);
        assert_eq!((selected(&rt), rt.state.list.selection.anchor), (vec!["row4".to_string()], Some(4)), "Shift and Ctrl change nothing");
        rt.secondary_up(x, y); settle(&mut rt);
        rt.physical_input(rune::PhysicalInput::Modifiers(plain()));
        assert!(rt.state.list.focused);
    }

    /// Jewel's `scrollToItem`: a key scrolls only when the anchor leaves the rows that show minus
    /// 2 at the top and 4 at the bottom. In a list 168 points tall, 7 rows show (0..7), so only
    /// row 2 counts: Down to row 3 stays, Down to row 4 scrolls to row 1 at the top.
    /// As in Jewel, a press on a row that can't be selected changes nothing.
    #[test]
    fn a_press_on_a_row_that_cannot_be_selected_does_nothing() {
        let items = (0..6).map(|i| { let it = ListItem::new(format!("row{i}"), format!("Row {i}")); if i == 2 { it.fixed() } else { it } }).collect();
        let st = St { ix: Default::default(), list: SelectableList::new(items, SelectionMode::Multiple), height: 120.0 };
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
        let tree = rt.accessibility_value();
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
        let st = St { ix: Default::default(), list: SelectableList::new(items, SelectionMode::Multiple), height: 120.0 };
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
    struct St { ix: crate::ruwel::Ix, list: SelectableList }
    impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
    const A: ListAccess<St> = ListAccess::new(|s| &s.list, |s| &mut s.list);
    fn view(s: &St, _: &mut Cx<St>) -> El {
        crate::ruwel::view_pass(|| col().child(col().w(200.0).h(168.0).child(selectable_lazy_column(s, &Theme::light(), "list", A))))
    }

    /// After a scroll, `virtual_rows` mounts its last row beyond the viewport only at the next
    /// commit. The memo check's priming commit lets both of its passes see the same rows, so a list
    /// that scrolled passes it.
    #[test]
    fn a_list_that_scrolled_passes_the_memo_check() {
        let items = (0..40).map(|i| ListItem::new(format!("r{i}"), format!("Row {i}"))).collect();
        let mut rt = crate::ruwel::fonts::runtime(St { ix: Default::default(), list: SelectableList::new(items, SelectionMode::Multiple) }, view, (240.0, 400.0), Env::new(false, 2.0));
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
    struct St { ix: crate::ruwel::Ix, list: SelectableList }
    impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
    const A: ListAccess<St> = ListAccess::new(|s| &s.list, |s| &mut s.list);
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
        let mut rt = crate::ruwel::fonts::runtime(St { ix: Default::default(), list: SelectableList::new(items, SelectionMode::Multiple) }, view, (240.0, 400.0), Env::new(false, 2.0));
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
