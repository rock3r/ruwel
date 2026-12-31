//! Lazy trees: Jewel's `LazyTree` (jewel-ui) on `BasicLazyTree` (jewel-foundation, `lazy/tree/`),
//! styled by `theme.lazy_tree`. The rows that show are a selectable list (see
//! [`super::selectable_list`]); the model, its rules and its quirks are in [`super::tree`].
//!
//! As Jewel's:
//!
//! - The tree selects in multiple mode, always: `LazyTree` passes no mode to `BasicLazyTree`.
//! - Left and Right open, close and move ([`tree::key_down`]); the other keys are the list's.
//! - A press selects as the list's does, wherever it lands on the row. A click on the row's content
//!   (the chevron and the text, inside the paddings) reports a click, and a second one on the same
//!   row within 500 ms a double click, which also opens or closes a node. A click on the chevron
//!   opens or closes the node and reports a double click.
//! - A row is only as wide as its content, so a press to the right of it lands on no row.
//! - A row is at least 24 points tall. Its background, inside 12 points of padding at its sides,
//!   holds 4 points of padding and the indent of 23 points per level; a node then has its chevron
//!   and a 2-point gap, and a leaf has neither. The background's corners are square where the row
//!   next to them is selected too.
//!
//! The rows are built by index with Rune's `El::virtual_rows`, so only those around the viewport
//! exist, however large the tree is.
use std::marker::PhantomData;
use super::icons::{IconHints, Icons};
use super::derived_keys::press_layer as press_layer_key;
use super::list_selection::{self, Bindings, KeySet, ListKey, ListRow, ListSelection, Mods, SelectionMode};
use super::tree::{self, Click, ClickHolder, TreeItem, TreeKey, TreeKeyName, TreeRow};
use super::speed_search::{self, SearchAccess, Searched, SearchAccessor};
use super::Theme;
use rune::{El, GrowthSpec, Key, ScrollSpec, col, el, row, text};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// What the app keeps for one lazy tree: its elements, which nodes are open, the selection, and
/// what the tree last reported about itself. The open set changes only through [`LazyTree::toggle`]
/// and the other methods, which drop the open nodes that don't show, as Jewel's flatten does.
#[derive(Clone, Debug, Default)]
pub struct LazyTree {
    roots: Vec<TreeItem>,
    open: HashSet<String>,
    pub selection: ListSelection,
    /// The rows that show, partly shown ones included, as `on_visible_rows` reports them.
    pub visible: Range<usize>,
    /// Whether the tree has focus: its selected rows draw active.
    pub focused: bool,
    holder: ClickHolder,
    /// The rows (as a hash of their keys) and the selection the tree last acted on, as the list's.
    seen: Option<(u64, KeySet)>,
}

impl LazyTree {
    /// A tree of `roots` with the nodes keyed `open` open.
    pub fn new(roots: Vec<TreeItem>, open: &[&str]) -> LazyTree {
        let mut t = LazyTree { roots, open: open.iter().map(|k| k.to_string()).collect(), ..Default::default() };
        t.purge();
        t
    }
    pub fn roots(&self) -> &[TreeItem] { &self.roots }
    /// A new tree: the open nodes that are gone or don't show close, and the selection stays.
    pub fn set_roots(&mut self, roots: Vec<TreeItem>) { self.roots = roots; self.purge(); }
    pub fn is_open(&self, key: &str) -> bool { self.open.contains(key) }
    /// The open nodes' keys, sorted.
    pub fn open_keys(&self) -> Vec<&str> { let mut v: Vec<&str> = self.open.iter().map(String::as_str).collect(); v.sort(); v }
    /// `TreeState.toggleNode`: opens a closed node or closes an open one, not recursively.
    pub fn toggle(&mut self, key: &str) { tree::toggle(&mut self.open, key); self.purge(); self.rows_changed(); }
    /// The rows that show.
    pub fn rows(&self) -> Vec<TreeRow<'_>> { tree::visible_rows(&self.roots, &self.open) }
    /// The keys of the selected rows that show, in row order.
    pub fn selected_keys(&self) -> Vec<&str> {
        self.rows().into_iter().filter(|r| self.selection.is_selected(r.key)).map(|r| r.key).collect()
    }
    fn purge(&mut self) { tree::flatten(&self.roots, &mut self.open); }
    fn rows_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for r in self.rows() { r.key.hash(&mut h); }
        h.finish()
    }
    fn reconcile(&self, rows: &[ListRow], sel: &mut ListSelection) {
        let changed = match &self.seen { Some((h, k)) => *h != self.rows_hash() || *k != sel.selected, None => true };
        if changed { list_selection::reconcile_anchor(rows, sel) }
    }
    fn saw(&mut self) { self.seen = Some((self.rows_hash(), self.selection.selected.clone())); }
    /// Jewel's effect on the key-to-index map runs as soon as the rows that show change, a toggle
    /// included, not at the next action: it moves an anchor that isn't selected to the first
    /// selected row that shows (`list_selection::reconcile_anchor`).
    fn rows_changed(&mut self) {
        if self.seen.as_ref().is_some_and(|(h, _)| *h == self.rows_hash()) { return }
        let rows = self.rows();
        let mut sel = self.selection.clone();
        list_selection::reconcile_anchor(&tree::list_rows(&rows), &mut sel);
        self.selection = sel;
        self.saw();
    }
    /// A press on the row keyed `key`, as the list's.
    fn press(&mut self, key: &str, mods: Mods) {
        self.select_with(|lrows, sel| list_selection::press(lrows, sel, SelectionMode::Multiple, Bindings::host(), mods, key));
    }
    /// A secondary press on the row keyed `key`, as the list's (`list_selection::secondary_press`).
    fn secondary_press(&mut self, key: &str) {
        self.select_with(|lrows, sel| list_selection::secondary_press(lrows, sel, SelectionMode::Multiple, key));
    }
    fn select_with(&mut self, f: impl FnOnce(&[list_selection::ListRow], &mut list_selection::ListSelection)) {
        let rows = self.rows();
        let lrows = tree::list_rows(&rows);
        let mut sel = self.selection.clone();
        self.reconcile(&lrows, &mut sel);
        f(&lrows, &mut sel);
        list_selection::sync_anchor(&lrows, &self.selection.selected, &mut sel);
        self.selection = sel;
        self.saw();
    }
}

/// Where a tree's state lives in the app's state, and what the tree reports to the app:
/// `on_click` and `on_double_click` get the key of the row (Jewel's `onElementClick` and
/// `onElementDoubleClick`).
///
/// Build it with [`TreeAccess::new`], in a `const` with `fn`s, or in the view with closures that
/// capture what they need, such as the row of a table the tree is in (#442). Closures that capture
/// only `Copy` values, such as an index, keep it `Copy`:
///
/// ```ignore
/// let access = TreeAccess::new(
///     move |s: &App| &s.rows[i].tree, move |s: &mut App| &mut s.rows[i].tree,
///     move |s: &mut App, key: &str| s.rows[i].open(key), move |s: &mut App, key: &str| s.rows[i].run(key),
/// );
/// ```
pub struct TreeAccess<S, G = fn(&S) -> &LazyTree, M = fn(&mut S) -> &mut LazyTree, C = fn(&mut S, &str), D = fn(&mut S, &str)> {
    pub get: G,
    pub get_mut: M,
    pub on_click: C,
    pub on_double_click: D,
    /// The app's state type, which only the callbacks name.
    _s: PhantomData<fn(&S)>,
}
impl<S, G: Copy, M: Copy, C: Copy, D: Copy> Clone for TreeAccess<S, G, M, C, D> { fn clone(&self) -> Self { *self } }
impl<S, G: Copy, M: Copy, C: Copy, D: Copy> Copy for TreeAccess<S, G, M, C, D> {}
impl<S, G, M, C, D> TreeAccess<S, G, M, C, D>
where G: Fn(&S) -> &LazyTree + Copy + 'static, M: Fn(&mut S) -> &mut LazyTree + Copy + 'static,
      C: Fn(&mut S, &str) + Copy + 'static, D: Fn(&mut S, &str) + Copy + 'static {
    pub const fn new(get: G, get_mut: M, on_click: C, on_double_click: D) -> Self {
        TreeAccess { get, get_mut, on_click, on_double_click, _s: PhantomData }
    }
}

/// Where a tree's state lives and what it reports, as the tree's functions reach them: a
/// [`TreeAccess`].
pub trait TreeAccessor<S>: Copy + 'static {
    fn get<'a>(&self, s: &'a S) -> &'a LazyTree;
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut LazyTree;
    fn on_click(&self, s: &mut S, key: &str);
    fn on_double_click(&self, s: &mut S, key: &str);
}
impl<S: 'static, G, M, C, D> TreeAccessor<S> for TreeAccess<S, G, M, C, D>
where G: Fn(&S) -> &LazyTree + Copy + 'static, M: Fn(&mut S) -> &mut LazyTree + Copy + 'static,
      C: Fn(&mut S, &str) + Copy + 'static, D: Fn(&mut S, &str) + Copy + 'static {
    fn get<'a>(&self, s: &'a S) -> &'a LazyTree { (self.get)(s) }
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut LazyTree { (self.get_mut)(s) }
    fn on_click(&self, s: &mut S, key: &str) { (self.on_click)(s, key) }
    fn on_double_click(&self, s: &mut S, key: &str) { (self.on_double_click)(s, key) }
}

/// One row as the view draws it, owned so the row builder can outlive the view's borrow, with the
/// byte ranges of its label that a speed search matches.
#[derive(Clone, Debug)]
struct Row { key: String, label: String, depth: usize, node: bool, open: bool, selected: bool, prev_selected: bool, next_selected: bool, matches: Vec<Range<usize>> }

/// Jewel's `LazyTree`: the tree keyed `key`, its state at `access`, its rows drawn from
/// `theme.lazy_tree` with the chevrons from `icons`. The caller sizes it; its rows scroll inside it.
pub fn lazy_tree<S: super::HasIx, T: TreeAccessor<S>>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, access: T) -> El {
    column(s, t, icons, scale, key, access, None::<SearchAccess<S>>, None)
}

/// The tree, with a speed search over it when `search` is given (`speed_search`), and its search
/// input. The input is the tree's first child, so that in Rune's Tab order it takes the tree's own
/// place, before the chevrons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn column<S: super::HasIx, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: &'static str, access: T,
                                 search: Option<Q>, input: Option<El>) -> El {
    let tr = access.get(s);
    let ss = search.map(|a| a.get(s)).filter(|ss| ss.visible);
    let flat = tr.rows();
    let rows: Rc<Vec<Row>> = Rc::new(flat.iter().enumerate().map(|(i, r)| {
        let sel = |j: Option<usize>| j.and_then(|j| flat.get(j)).is_some_and(|r| tr.selection.is_selected(r.key));
        Row {
            key: r.key.to_string(), label: r.label.to_string(), depth: r.depth, node: r.node, open: r.open,
            selected: tr.selection.is_selected(r.key), prev_selected: sel(i.checked_sub(1)), next_selected: sel(Some(i + 1)),
            matches: ss.and_then(|ss| ss.match_for(r.label)).map(<[_]>::to_vec).unwrap_or_default(),
        }
    }).collect());
    let row_h = t.lazy_tree.metrics.element_min_height;
    let theme = t.clone();
    // The chevrons are drawn once here and cloned into the rows that show.
    let hints = IconHints::int_ui(t.is_dark);
    let chevron = |k: &super::theme::IconKey| icons.icon_themed(k.new_ui_path, &hints, 16.0, scale).size(16.0, 16.0);
    let ti = &t.lazy_tree.icons;
    let chevrons = [[&ti.chevron_collapsed, &ti.chevron_selected_collapsed], [&ti.chevron_expanded, &ti.chevron_selected_expanded]].map(|keys| keys.map(chevron));
    // While the search's input has the focus, the tree still draws active, as it keeps the focus in
    // Jewel.
    let active = tr.focused || ss.is_some();
    let keys = rows.clone();
    let viewport_key = format!("{key}_viewport");
    let list = col().key(viewport_key.clone()).role("presentation").growth(GrowthSpec::default())
        .virtual_rows(rows.len(), row_h,
            // The slot around a row takes this key; the row keeps the item's.
            move |_: &S, i| format!("{}__slot", keys[i].key).into(),
            move |_: &S, i| tree_row(&theme, &chevrons, key, access, search, &rows[i], active))
        .on_visible_rows(move |s: &mut S, r| { access.get_mut(s).visible = r; false });
    // The viewport has no key and no role, so Rune exposes it as a scroll view that clips and the
    // rows' bounds in the accessibility tree follow the scroll; the rows inside carry the key that
    // `scroll_to_y` targets (#217, as the selectable list).
    let viewport = col().w_full().h_full()
        .scroll(ScrollSpec { stick_bottom: false }).a11y_clip().child(list);
    // Jewel's tree takes focus only from a press on a row (its item's pointer handler asks for it):
    // a press beside or below the rows leaves the focus where it is. A layer behind the rows takes
    // those presses and keeps the focus (`keeps_text_selection`: Rune would otherwise focus the
    // tree around it), and each row's press focuses the tree itself.
    let beside = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .keeps_text_selection().on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase));
    // While the search shows, its input has the focus and takes the tree's place in the Tab order,
    // as the list's does.
    col().key(key).role("group").w_full().h_full()
        .focusable(ss.is_none()).no_focus_ring()
        .chain_on_focus_change(move |s: &mut S, focused, tx| {
            tx.instant();
            // The focus goes to the search's input and back while the tree keeps it in Jewel: the
            // tree's own focus rules don't run for that.
            let searching = search.is_some_and(|a| a.get(s).visible || a.get(s).returning);
            if let Some(a) = search { a.get_mut(s).returning = false }
            let tr = access.get_mut(s);
            tr.focused = focused;
            if focused && !searching {
                let rows = tr.rows();
                let lrows = tree::list_rows(&rows);
                let mut sel = tr.selection.clone();
                // As the list's: a Tab anchors the first row, another focus selects it.
                tr.reconcile(&lrows, &mut sel);
                if tx.focus_visible() { list_selection::init_anchor(&lrows, &mut sel) }
                list_selection::focus_gained(&lrows, &mut sel, SelectionMode::Multiple);
                tr.selection = sel;
                tr.saw();
            }
        })
        .on_key(move |s: &mut S, k, tx| key_down(s, k, tx, key, access, search, row_h))
        // The input's slot stays when it hides: a chevron has no key, so Rune knows it by its place
        // among its parent's children, and the focus Tab gives one would be lost when the slot went.
        .child(input.unwrap_or_else(|| el().a11y_hidden()))
        .child(beside)
        .child(viewport)
        .children(search.and_then(|a| speed_search::entries_watch(s, key, Searched::<super::selectable_list::ListAccess<S>, _>::Tree(access), a, row_h)))
}

/// A key down on the tree keyed `key`: the speed search's first, when there is one, then the
/// tree's. The search's input calls it too, as the tree takes the keys in Jewel while the input
/// shows. While a search shows text, Down and Up step through its matches, and Select All does
/// nothing (`SpeedSearchableLazyColumnKeyActions`, which `SpeedSearchableTree` wraps around the
/// tree's key actions); Left and Right stay the tree's.
pub(crate) fn key_down<S: super::HasIx, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &mut S, k: &rune::KeyEvent, tx: &mut rune::Tx, key: &'static str, access: T,
                                    search: Option<Q>, row_h: f32) -> bool {
    if let Some(a) = search && speed_search::list_key_preview(s, k, tx, key, Searched::<super::selectable_list::ListAccess<S>, _>::Tree(access), a, row_h) { return true }
    if k.key == Key::Tab { return false }
    let viewport_key = format!("{key}_viewport");
    let mods = Mods { shift: k.mods.shift, ctrl: k.mods.ctrl, meta: k.mods.cmd };
    let searching = search.map(|a| a.get(s)).filter(|ss| ss.visible);
    let matching = searching.filter(|ss| !ss.search_text().is_empty()).map(|ss| ss.matching_indexes().to_vec());
    let select_all_blocked = searching.is_some();
    let tr = access.get_mut(s);
    let tk = match &k.key {
        Key::Left => Some(TreeKeyName::Left),
        Key::Right => Some(TreeKeyName::Right),
        other => list_key(other).map(TreeKeyName::List),
    };
    let plain = !mods.shift && !mods.ctrl && !mods.meta;
    let mut open = tr.open.clone();
    let mut sel = tr.selection.clone();
    let handled = {
        let rows = tr.rows();
        let lrows = tree::list_rows(&rows);
        tr.reconcile(&lrows, &mut sel);
        match (tk, &matching) {
            (Some(TreeKeyName::List(ListKey::A)), _) if select_all_blocked && list_selection::is_select_all(Bindings::host(), mods) => true,
            (Some(TreeKeyName::List(lk @ (ListKey::Down | ListKey::Up))), Some(m)) if plain && sel.anchor.is_some() => {
                let a = sel.anchor.unwrap();
                let next: Vec<usize> = if lk == ListKey::Down { m.iter().copied().filter(|&i| i > a).collect() }
                    else { m.iter().copied().filter(|&i| i < a).rev().collect() };
                list_selection::select_among(&lrows, &mut sel, next);
                true
            }
            (Some(tk), _) => tree::key_down(&rows, &mut open, &mut sel, SelectionMode::Multiple, Bindings::host(), tk, mods, tr.visible.len()) == TreeKey::Handled,
            (None, _) => { if sel.anchor.is_none() { list_selection::init_anchor(&lrows, &mut sel) } false }
        }
    };
    let scrolling = matches!(k.key, Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Left | Key::Right);
    tr.open = open;
    tr.purge();
    let rows = tr.rows();
    let lrows = tree::list_rows(&rows);
    let to = sel.anchor.and_then(|a| list_selection::scroll_to(a, tr.visible.clone()));
    list_selection::sync_anchor(&lrows, &tr.selection.selected, &mut sel);
    let changed = tr.selection.selected != sel.selected;
    tr.selection = sel;
    tr.rows_changed();
    tr.saw();
    if handled {
        tx.instant();
        if let Some(first) = to { tx.scroll_to_y(viewport_key, first as f32 * row_h) }
    }
    if changed && let Some(a) = search { speed_search::follow_matches(s, tx, key, Searched::<super::selectable_list::ListAccess<S>, _>::Tree(access), a, row_h) }
    handled || scrolling
}

/// The list keys a key event names: the arrows up and down, Home and End, the page keys, and A.
fn list_key(k: &Key) -> Option<ListKey> {
    Some(match k {
        Key::Up => ListKey::Up, Key::Down => ListKey::Down, Key::Home => ListKey::Home, Key::End => ListKey::End,
        Key::PageUp => ListKey::PageUp, Key::PageDown => ListKey::PageDown,
        Key::Text(c) if c.eq_ignore_ascii_case("a") => ListKey::A,
        Key::Command(c) if c.eq_ignore_ascii_case(&'a') => ListKey::A,
        _ => return None,
    })
}

/// A layer over its parent that accessibility doesn't see, as the list's press layer: `down` runs
/// when the pointer goes down on it, after it focuses the tree keyed `tree`, and `up` when the
/// pointer comes up inside after going down there. A press while the tree's search shows takes the
/// focus off its input, which hides the search (`dismissOnLoseFocus`): it hides first, so the tree
/// is back in the Tab order and takes the focus. A secondary press on it, which Rune reports only on
/// its release, runs `secondary` when it goes down, as Jewel's row handles the press (0.43), then
/// focuses the tree, as a primary one does: `secondary` is the row's [`TreeState`] secondary press.
fn press_layer<S: super::HasIx, Q: SearchAccessor<S>, T: TreeAccessor<S>>(key: String, tree: &'static str, hide: Option<(T, Q)>, down: impl Fn(&mut S, &mut rune::Tx) + 'static,
                           up: impl Fn(&mut S, &mut rune::Tx) + 'static, secondary: impl Fn(&mut S) + 'static) -> El {
    let layer = el().key(key.as_str()).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden();
    super::landed_press::on_landed_press(layer, key, rune::PointerButton::Secondary, move |s: &mut S, _, tx| {
            if super::inspector::is_picking_active() { return }
            tx.instant();
            if let Some((t, a)) = hide { speed_search::hide_on_focus_loss(s, Searched::<super::selectable_list::ListAccess<S>, _>::Tree(t), a) }
            secondary(s);
            tx.focus(tree, false)
        })
        .on_drag(move |s: &mut S, d, tx| { super::interaction::note_press(s, d.phase); match d.phase {
            rune::Phase::Down => {
                tx.instant();
                if let Some((t, a)) = hide { speed_search::hide_on_focus_loss(s, Searched::<super::selectable_list::ListAccess<S>, _>::Tree(t), a) }
                down(s, tx);
                tx.focus(tree, false)
            }
            rune::Phase::Up if !d.cancelled() && d.x >= 0.0 && d.y >= 0.0 && d.x < d.w && d.y < d.h => { tx.instant(); up(s, tx) }
            _ => {}
        } })
}

fn mods(tx: &rune::Tx) -> Mods { let m = tx.mods(); Mods { shift: m.shift, ctrl: m.ctrl, meta: m.cmd } }

/// Row `i` (`BasicLazyTree.kt:153-257`): the outer padding, the background with its corners, the
/// inner padding and the indent, then the chevron of a node and the label. `chevrons` has the closed and the open one, each
/// without and with the selection.
#[allow(clippy::too_many_arguments)]
fn tree_row<S: super::HasIx, Q: SearchAccessor<S>, T: TreeAccessor<S>>(t: &Theme, chevrons: &[[El; 2]; 2], tree_key: &'static str, access: T, search: Option<Q>,
                        r: &Row, active: bool) -> El {
    let hide = search.map(|a| (access, a));
    let (c, m) = (&t.lazy_tree.colors, &t.lazy_tree.metrics);
    let lm = &m.simple_list_item_metrics;
    let content_color = c.content_for(r.selected, active).unwrap_or(t.content_color);
    let label = if r.matches.is_empty() { text(r.label.clone()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(content_color) }
        else { super::selectable_list::matched_label(t, &r.label, content_color, &r.matches, super::selectable_list::MatchLine::ListRow) };
    let key = r.key.clone();
    // The row's own click (`clickable` on the content, BasicLazyTree.kt:205-214): a click or, the
    // second time within 500 ms on this row, a double click, which opens or closes a node. Either
    // way the row becomes the anchor (`lastActiveItemIndex = index`).
    let (k1, k2, k3) = (key.clone(), key.clone(), key.clone());
    let node = r.node;
    let content_press = press_layer(press_layer_key(&key), tree_key, hide,
        move |s: &mut S, tx| access.get_mut(s).press(&k1, mods(tx)),
        move |s: &mut S, tx| {
            let tr = access.get_mut(s);
            let click = tr.holder.click(&k2, tx.clock());
            if click == Click::Double && node { tr.toggle(&k2) }
            let tr = access.get_mut(s);
            tr.selection.anchor = tr.rows().iter().position(|r| r.key == k2);
            tr.saw();
            match click { Click::Single => access.on_click(s, &k2), Click::Double => access.on_double_click(s, &k2) }
        },
        move |s: &mut S| access.get_mut(s).secondary_press(&k3));
    // The content (the chevron, the gap and the label) is the node Jewel's tree dump keys: the row
    // merges its text into it, with "expanded" or "collapsed" for a node. The item around it, the
    // whole row with its paddings, has no key and no role.
    let mut content = row().key(key.clone()).label(r.label.clone()).role("group").center_y().child(content_press);
    if r.node {
        content = content.description(if r.open { "expanded" } else { "collapsed" });
        let (k1, k2, k3, k4) = (key.clone(), key.clone(), key.clone(), key.clone());
        // The chevron's own `clickable` (BasicLazyTree.kt:218-227): it opens or closes the node and
        // reports a double click; the press under it still selects the row and focuses the tree,
        // not the chevron (`keeps_text_selection`), as a click focuses no `clickable` in Compose.
        let chevron_press = press_layer(press_layer_key(&format!("{key}.chevron")), tree_key, hide,
            move |s: &mut S, tx| access.get_mut(s).press(&k1, mods(tx)),
            move |s: &mut S, _| { access.get_mut(s).toggle(&k2); access.on_double_click(s, &k2) },
            move |s: &mut S| access.get_mut(s).secondary_press(&k4))
            .keeps_text_selection();
        // A `clickable` takes focus from the keyboard on the desktop, so Tab goes from the tree to
        // each node's chevron in turn, with no ring (`indication = null`), and Space or Enter does
        // what a click does. The other keys go on to the tree. See docs/JEWEL_FINDINGS.md.
        // An image, as Ruwel's icon buttons keep their icon: Jewel's chevron is an unnamed node with
        // no role, and its pixels are judged as a glyph. It has a name because Tab gets to it.
        let chevron = el().role("image").label(if r.open { t.texts.collapse.clone() } else { t.texts.expand.clone() }).size(16.0, 16.0).focusable(true).no_focus_ring()
            .on_key(move |s: &mut S, k, tx| {
                let activates = match &k.key { Key::Enter => true, Key::Text(t) => t == " ", _ => false };
                if !activates { return false }
                tx.instant();
                access.get_mut(s).toggle(&k3);
                access.on_double_click(s, &k3);
                true
            })
            .child(chevrons[usize::from(r.open)][usize::from(r.selected)].clone())
            .child(chevron_press);
        content = content.child(chevron).child(el().w(m.chevron_content_gap));
    }
    content = content.child(label);
    let mut background = row().center_y()
        .pl(lm.inner_padding.start + r.depth as f32 * m.indent_size).pr(lm.inner_padding.end)
        .pt(lm.inner_padding.top).pb(lm.inner_padding.bottom)
        .child(content);
    if let Some(bg) = c.background_for(r.selected, active) {
        let h = m.element_min_height - lm.outer_padding.top - lm.outer_padding.bottom;
        let rad = lm.selection_background_corner_size.resolve(h, h);
        let (top, bottom) = (if r.prev_selected { 0.0 } else { rad }, if r.next_selected { 0.0 } else { rad });
        background = background.fill(bg).corners([top, top, bottom, bottom]);
    }
    let (k1, k2) = (key.clone(), key);
    let row_press = press_layer(press_layer_key(&format!("{k1}.row")), tree_key, hide, move |s: &mut S, tx| access.get_mut(s).press(&k1, mods(tx)), |_: &mut S, _| {},
        move |s: &mut S| access.get_mut(s).secondary_press(&k2));
    let item = el().role("group").min_h(m.element_min_height)
        .pl(lm.outer_padding.start).pr(lm.outer_padding.end).pt(lm.outer_padding.top).pb(lm.outer_padding.bottom)
        .child(row_press).child(background);
    // The list's row is the width of the tree; Jewel's item is only as wide as its content.
    row().w_full().role("presentation").child(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use rune::{Cx, Env, KeyEvent, Runtime};

    struct St { ix: crate::ruwel::Ix, tree: LazyTree, icons: Icons, clicks: Vec<String>, doubles: Vec<String> }
    impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
    const ACCESS: TreeAccess<St> = TreeAccess::new(|s| &s.tree, |s| &mut s.tree, |s, k| s.clicks.push(k.to_string()), |s, k| s.doubles.push(k.to_string()));
    fn view(s: &St, _: &mut Cx<St>) -> El {
        col().child(col().w(200.0).h(240.0).child(lazy_tree(s, &Theme::light(), &s.icons, 2.0, "tree", ACCESS)))
    }
    /// a (b (c, d), e), f, with a open.
    fn roots() -> Vec<TreeItem> {
        vec![
            TreeItem::node("a", "Alpha", vec![
                TreeItem::node("b", "Bravo", vec![TreeItem::leaf("c", "Charlie"), TreeItem::leaf("d", "Delta")]),
                TreeItem::leaf("e", "Echo"),
            ]),
            TreeItem::leaf("f", "Foxtrot"),
        ]
    }
    fn runtime() -> Runtime<St> {
        let st = St { ix: Default::default(), tree: LazyTree::new(roots(), &["a"]), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), clicks: vec![], doubles: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }

    /// Trees built from rows, each reaching its state and reporting its clicks through closures that
    /// capture the row's index (#442): a click on a tree's row selects it, and reports it, in its own
    /// row only.
    #[test]
    fn accessors_capture_their_row() {
        struct Rows { ix: crate::ruwel::Ix, icons: Icons, trees: [LazyTree; 2], clicks: [Vec<String>; 2] }
        impl crate::ruwel::HasIx for Rows {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let mut root = col().gap(8.0);
            for (r, key) in ["tree_0", "tree_1"].into_iter().enumerate() {
                let access = TreeAccess::new(move |s: &Rows| &s.trees[r], move |s: &mut Rows| &mut s.trees[r],
                    move |s: &mut Rows, k: &str| s.clicks[r].push(k.to_string()), |_: &mut Rows, _: &str| {});
                root = root.child(col().w(200.0).h(80.0).child(lazy_tree(s, &Theme::light(), &s.icons, 2.0, key, access)));
            }
            root
        }
        let tree = |p: &str| LazyTree::new(vec![TreeItem::leaf(format!("{p}a"), "Alpha"), TreeItem::leaf(format!("{p}b"), "Bravo")], &[]);
        let st = Rows { ix: Default::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), trees: [tree("r0_"), tree("r1_")], clicks: Default::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, rows_view, (240.0, 220.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("r1_b").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.3); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.clicks, [vec![], vec!["r1_b".to_string()]]);
        assert!(rt.state.trees[0].selection.anchor.is_none(), "row zero's tree keeps no selection");
    }
    /// A selected row of the focused tree takes the active content colour, and a selected node the chevron for a selection, as
    /// Jewel's `contentFor` and `chevron(isExpanded, isSelected)` give them. The built-in themes give both the same values.
    #[test]
    fn a_selected_row_has_the_themes_active_colour_and_chevron() {
        let active = rune::Color::srgb(0xFF0000);
        // The colour of a's label, and the pixels of the chevrons of a and b, before and after a click on a.
        let draw = || {
            let mut rt = runtime();
            let look = |rt: &mut Runtime<St>| {
                let color = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Alpha")).unwrap().text_color;
                let mut chevron = |k: &str| {
                    let (w, _, pixels) = rt.capture_subtree_pixels(k).unwrap().to_rgba().unwrap();
                    pixels.chunks_exact(w as usize * 4).flat_map(|line| line[..32 * 4].to_vec()).collect::<Vec<u8>>()
                };
                (color, chevron("a"), chevron("b"))
            };
            let before = look(&mut rt);
            click_label(&mut rt, "a");
            assert!(rt.state.tree.focused);
            (before, look(&mut rt))
        };
        let (before, after) = draw();
        let (changed_before, changed_after) = crate::ruwel::theme::with_changed_themes(move |t| {
            t.lazy_tree.colors.content_selected_active = Some(active);
            t.lazy_tree.icons.chevron_selected_expanded = t.lazy_tree.icons.chevron_collapsed.clone();
        }, draw);
        assert_eq!(before, changed_before, "nothing is selected");
        assert_ne!(after.0, Some(active));
        assert_eq!(changed_after.0, Some(active));
        assert_ne!(after.1, changed_after.1, "a's chevron");
        assert_eq!(after.2, changed_after.2, "b's chevron, which is not selected");
    }
    /// Long enough that the next click is a click of its own.
    fn wait(rt: &mut Runtime<St>) { for _ in 0..40 { rt.frame(1.0 / 60.0); } }
    fn key(rt: &mut Runtime<St>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: rune::Mods::default() }); rt.key_up(KeyEvent { key: k, mods: rune::Mods::default() }); settle(rt);
    }
    fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.rect).expect(k) }
    fn click_at(rt: &mut Runtime<St>, x: f32, y: f32) { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt); }
    /// A click on the row's label: past a node's chevron and gap, inside the keyed content.
    fn click_label(rt: &mut Runtime<St>, k: &str) {
        let r = rect(rt, k);
        let node = rt.state.tree.rows().iter().any(|row| row.key == k && row.node);
        click_at(rt, r[0] + if node { 18.0 } else { 0.0 } + 4.0, r[1] + r[3] / 2.0);
    }
    fn keys(rt: &Runtime<St>) -> Vec<String> { rt.state.tree.rows().iter().map(|r| r.key.to_string()).collect() }
    fn selected(rt: &Runtime<St>) -> Vec<String> { rt.state.tree.selected_keys().into_iter().map(String::from).collect() }

    /// A secondary press on a row, as the list's (#483): it selects only an unselected row and
    /// focuses the tree, and leaves a selection that holds the row as it is. It doesn't open or
    /// close a node and reports no click.
    #[test]
    fn a_secondary_press_selects_only_an_unselected_row() {
        let mut rt = runtime();
        click_label(&mut rt, "e");
        let r = rect(&rt, "f");
        let (x, y) = (r[0] + 4.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y); rt.secondary_down(x, y); rt.secondary_up(x, y); settle(&mut rt);
        assert_eq!(selected(&rt), ["f"]);
        assert!(rt.state.tree.focused);
        rt.pointer_move(x, y); rt.secondary_down(x, y); rt.secondary_up(x, y); settle(&mut rt);
        assert_eq!(selected(&rt), ["f"], "a second one on the selected row changes nothing");
        let r = rect(&rt, "a");
        let (x, y) = (r[0] + 22.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y); rt.secondary_down(x, y); rt.secondary_up(x, y); settle(&mut rt);
        assert_eq!(selected(&rt), ["a"]);
        assert!(keys(&rt).contains(&"b".to_string()), "the node stays open");
        assert_eq!(rt.state.clicks, ["e"], "only the primary click reported a click");
    }

    #[test]
    fn right_opens_left_closes_and_otherwise_they_move() {
        let mut rt = runtime();
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Down);
        assert_eq!(selected(&rt), ["b"]);
        key(&mut rt, Key::Right);
        assert_eq!((keys(&rt), selected(&rt)), (vec!["a", "b", "c", "d", "e", "f"].into_iter().map(String::from).collect(), vec!["b".to_string()]));
        key(&mut rt, Key::Right);
        assert_eq!(selected(&rt), ["c"], "on the open node: its first child");
        key(&mut rt, Key::Left);
        assert_eq!(selected(&rt), ["b"], "on a leaf: the previous row");
        key(&mut rt, Key::Left);
        assert_eq!(keys(&rt), ["a", "b", "e", "f"], "on the open node: it closes");
        assert_eq!(rt.state.tree.open_keys(), ["a"]);
    }

    #[test]
    fn a_press_selects_and_a_second_click_within_half_a_second_toggles_a_node() {
        let mut rt = runtime();
        click_label(&mut rt, "b");
        assert_eq!((selected(&rt), rt.state.clicks.clone()), (vec!["b".to_string()], vec!["b".to_string()]));
        assert!(rt.state.tree.focused, "a press focuses the tree");
        click_label(&mut rt, "b");
        assert_eq!(rt.state.doubles, ["b"]);
        assert!(rt.state.tree.is_open("b"), "a double click opens the node");
        wait(&mut rt);
        click_label(&mut rt, "b");
        wait(&mut rt);
        click_label(&mut rt, "b");
        assert_eq!((rt.state.clicks.len(), rt.state.doubles.len()), (3, 1), "clicks 0.6 s apart are single clicks");
        assert!(rt.state.tree.is_open("b"));
    }

    #[test]
    fn the_chevron_toggles_reports_a_double_click_and_its_press_selects() {
        let mut rt = runtime();
        let r = rect(&rt, "b");
        // b's chevron starts its content, after 12 points of padding, 4 of inner padding and one
        // level of indent.
        assert_eq!(r[0], 12.0 + 4.0 + 23.0);
        click_at(&mut rt, r[0] + 8.0, r[1] + r[3] / 2.0);
        assert!(rt.state.tree.is_open("b"));
        assert_eq!((rt.state.doubles.clone(), rt.state.clicks.clone(), selected(&rt)), (vec!["b".to_string()], vec![], vec!["b".to_string()]));
    }

    /// A row is only as wide as its content: a press to its right, or below the rows, lands on
    /// nothing and doesn't focus the tree, as Jewel's (seen headless).
    #[test]
    fn a_row_is_as_wide_as_its_content() {
        let mut rt = runtime();
        let (f, a) = (rect(&rt, "f"), rect(&rt, "a"));
        assert!(f[0] + f[2] < 120.0 && a[0] + a[2] < 120.0, "{f:?} {a:?}");
        click_at(&mut rt, 190.0, f[1] + 8.0);
        click_at(&mut rt, 100.0, 220.0);
        assert_eq!((selected(&rt), rt.state.tree.focused), (Vec::<String>::new(), false), "nor below the rows, as Jewel's");
        // Its padding still selects, but only the content reports a click.
        click_at(&mut rt, 6.0, f[1] + 8.0);
        assert_eq!((selected(&rt), rt.state.clicks.clone()), (vec!["f".to_string()], vec![]));
    }

    /// Tab goes from the tree to each node's chevron, and Space on one opens or closes its node
    /// and reports a double click; the arrows still move the selection. A screen reader says what
    /// Space does.
    #[test]
    fn tab_reaches_the_chevrons_and_space_toggles() {
        let mut rt = runtime();
        key(&mut rt, Key::Tab);
        assert!(rt.state.tree.focused);
        key(&mut rt, Key::Tab);
        let focused = |rt: &Runtime<St>| rt.elements().into_iter().find(|e| e.focused).unwrap();
        assert_eq!(focused(&rt).accessible_name.as_deref(), Some("Collapse"));
        assert_eq!(focused(&rt).rect, [12.0 + 4.0, rect(&rt, "a")[1], 16.0, 16.0], "a's chevron");
        assert!(!rt.state.tree.focused, "the tree draws inactive while a chevron has focus");
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!((rt.state.tree.is_open("a"), rt.state.doubles.clone()), (false, vec!["a".to_string()]));
        assert_eq!(focused(&rt).accessible_name.as_deref(), Some("Expand"));
        key(&mut rt, Key::Down);
        assert_eq!(selected(&rt), ["f"], "Down goes on to the tree: from the anchor, a, to the next row that shows");
    }

    /// After a scroll, a row's bounds in the accessibility tree follow the scroll, under a node that
    /// clips (#217).
    #[test]
    fn rows_in_the_accessibility_tree_follow_the_scroll() {
        fn find(v: &serde_json::Value, key: &str, clipped: bool) -> Option<(serde_json::Value, bool)> {
            if v["key"] == key { return Some((v.clone(), clipped)) }
            let clips = clipped || v["states"].as_array().is_some_and(|s| s.iter().any(|x| x == "clips"));
            v["children"].as_array()?.iter().find_map(|c| find(c, key, clips))
        }
        let roots: Vec<TreeItem> = (0..40).map(|i| TreeItem::leaf(format!("l{i}"), format!("Leaf {i}"))).collect();
        let st = St { ix: Default::default(), tree: LazyTree::new(roots, &[]), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), clicks: vec![], doubles: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::End);
        assert!(rt.state.tree.visible.start > 0, "the tree scrolled");
        let (row, clipped) = find(&rt.accessibility_value(), "l39", false).expect("l39 is in the tree");
        let (y, h) = (row["bounds"][1].as_f64().unwrap(), row["bounds"][3].as_f64().unwrap());
        assert!(y >= 0.0 && y + h <= 240.0 + 0.5, "l39 at y {y}, height {h}, inside the tree");
        assert!(clipped, "the rows sit under a node that clips");
    }

    /// A tree of 100,000 rows builds only the rows around the viewport, after Tab and End too. The
    /// test counts the rows built rather than timing the run, which a loaded machine slows (#277):
    /// building every row would build 100,000, far over the limit.
    #[test]
    fn only_rows_around_the_viewport_are_built() {
        let big: Vec<TreeItem> = (0..1_000).map(|i| TreeItem::node(format!("n{i}"), format!("N{i}"),
            (0..99).map(|j| TreeItem::leaf(format!("n{i}.{j}"), format!("L{j}"))).collect())).collect();
        let open: Vec<String> = (0..1_000).map(|i| format!("n{i}")).collect();
        let open: Vec<&str> = open.iter().map(String::as_str).collect();
        let st = St { ix: Default::default(), tree: LazyTree::new(big, &open), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), clicks: vec![], doubles: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, 2.0));
        settle(&mut rt);
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::End);
        assert_eq!(rt.state.tree.selection.anchor, Some(99_999));
        let built = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with('n') && !k.ends_with("__slot"))).count();
        assert!(built > 0 && built < 60, "{built} rows built of 100,000");
    }
}
