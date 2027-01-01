//! Speed search's state and keys: Jewel's `SpeedSearchState` and the key rules of `SpeedSearchArea`
//! (jewel-ui 0.42.0, `ui/component/SpeedSearchArea.kt`, and `ui/util/TextFieldStateExtension.kt`
//! for the text edits), at intellij-community tag `idea/263.7307.200`.
//!
//! The text a user types into a speed search isn't a text field's: the list's key handler edits it
//! with Jewel's own rules, which differ from a text field's in places (marked **Q**):
//! - A typed character is appended at the end, wherever the caret is, unless text is selected
//!   (`handleValidKeyInput`). Only letters, digits and Swing's `PUNCTUATION_MARKS` are typed.
//! - Delete removes nothing while the caret is before the end, and nothing at the end either, but
//!   still takes the key (`handleDeleteKeyInput`).
//! - Alt with Backspace or Delete clears the whole text.
//! - Matches are kept by text (`allMatches`), so two rows with the same text share one result.
//!
//! Jewel is Copyright 2000-2026 JetBrains s.r.o. and contributors, under the Apache License 2.0.
use std::marker::PhantomData;
use super::popup::{PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties, view_layer};
use rune::runtime::popup_api::{self, Anchor, PopupRequest};
use super::search::{self, MatchResult, MatchingCaseSensitivity, SpeedSearchMatcher};
use super::lazy_tree::{self, TreeAccess, TreeAccessor};
use super::list_selection::{ListRow, ListSelection};
use super::selectable_list::{self, ListAccess, ListAccessor};
use super::{Icons, Theme, list_selection};
use rune::{Cx, El, Key, KeyEvent, Tx, col, el, row, text};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Swing's `SpeedSearch.PUNCTUATION_MARKS`, the characters besides letters and digits that a speed
/// search takes (`SpeedSearchArea.kt` 641).
pub const PUNCTUATION_MARKS: &str = "*_-+\"'/.#$>: ,;?!@%^&";

/// Where the search input shows: at the top edge of the area, Jewel's default, or at its bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchPosition { #[default] Top, Bottom }

/// Builds the matcher for a typed text: Jewel's `matcherBuilder`.
pub type MatcherBuilder = Rc<dyn Fn(&str) -> SpeedSearchMatcher>;

/// Jewel's `SpeedSearchState`: the typed text, whether the input shows, and the matches of the
/// last entries it was given ([`SpeedSearch::refresh`]).
#[derive(Clone)]
pub struct SpeedSearch {
    text: String,
    /// The caret, as a byte offset into `text`.
    caret: usize,
    /// Whether the input shows (`isVisible`).
    pub visible: bool,
    pub position: SearchPosition,
    /// The match of each matching text (`allMatches`).
    matches: HashMap<String, Vec<Range<usize>>>,
    /// The indexes of the matching entries, in order (`matchingIndexes`).
    matching: Vec<usize>,
    has_matches: bool,
    /// The text the matches were found for (`searchText`).
    matched_text: String,
    builder: MatcherBuilder,
    /// Set while the focus goes back from the input to the list, which kept it in Jewel.
    pub(crate) returning: bool,
    /// When the input's caret last started to blink, on the window's clock: when the input showed,
    /// or its text or caret last changed ([`super::caret`]).
    pub(crate) caret_epoch: f64,
    /// A hash of the entries the matches were last found among ([`entries_hash`]).
    entries: u64,
}

impl std::fmt::Debug for SpeedSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpeedSearch").field("text", &self.text).field("visible", &self.visible)
            .field("matching", &self.matching).field("has_matches", &self.has_matches).finish()
    }
}

impl Default for SpeedSearch {
    /// `rememberSpeedSearchState()`: matched with `SpeedSearchMatcher.patternMatcher(text)`.
    fn default() -> Self { SpeedSearch::new(Rc::new(|t: &str| SpeedSearchMatcher::pattern(t, false, MatchingCaseSensitivity::None, ""))) }
}

/// What a key did to the search: whether it took the key, and whether the text changed, so the
/// caller finds the matches again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyOutcome { pub took: bool, pub changed: bool }

impl SpeedSearch {
    /// A speed search whose matcher `builder` makes from the typed text.
    pub fn new(builder: MatcherBuilder) -> SpeedSearch {
        SpeedSearch { text: String::new(), caret: 0, visible: false, position: SearchPosition::Top, matches: HashMap::new(),
            matching: vec![], has_matches: true, matched_text: String::new(), builder, returning: false, caret_epoch: 0.0,
            entries: 0 }
    }

    /// The typed text, as the input shows it.
    pub fn input_text(&self) -> &str { &self.text }
    /// The input's caret, as a byte offset into [`SpeedSearch::input_text`].
    pub fn caret(&self) -> usize { self.caret }
    /// The text the matches are for (`searchText`): empty while the search is blank.
    pub fn search_text(&self) -> &str { &self.matched_text }
    /// Whether anything matches (`hasMatches`): true while the search is blank.
    pub fn has_matches(&self) -> bool { self.has_matches }
    /// The indexes of the matching entries, in order (`matchingIndexes`).
    pub fn matching_indexes(&self) -> &[usize] { &self.matching }
    /// The match of `text`, as byte ranges into it (`matchResultForText`); `None` for no match.
    pub fn match_for(&self, text: &str) -> Option<&[Range<usize>]> { self.matches.get(text).map(|r| r.as_slice()) }

    /// `clearSearch`: empties the text but leaves the input shown. False when it isn't shown.
    pub fn clear(&mut self) -> bool {
        if !self.visible { return false }
        self.text.clear();
        self.caret = 0;
        true
    }

    /// `hideSearch`: hides the input and empties the text. False when it was hidden already.
    pub fn hide(&mut self) -> bool {
        if !self.clear() { return false }
        self.visible = false;
        true
    }

    /// Finds the matches of the typed text among `entries`, as Jewel's `attach` does whenever the
    /// text or the entries change. An entry that can't be matched is `None`.
    pub fn refresh<'a>(&mut self, entries: impl IntoIterator<Item = Option<&'a str>>) {
        let entries: Vec<Option<&str>> = entries.into_iter().collect();
        self.entries = entries_hash(entries.iter().copied());
        let text = self.text.clone();
        if is_blank(&text) {
            self.matches.clear();
            self.matching.clear();
            self.matched_text.clear();
            self.has_matches = true;
            return;
        }
        let matcher = (self.builder)(&text).cached();
        let (mut matching, mut matches) = (vec![], HashMap::new());
        for (i, e) in entries.into_iter().enumerate() {
            let Some(e) = e else { continue };
            if let MatchResult::Match(r) = matcher.matches(e) {
                matching.push(i);
                matches.insert(e.to_string(), r);
            }
        }
        // With no entries at all, Jewel keeps the text and reports no match (`items.isEmpty()`).
        self.has_matches = !matching.is_empty();
        self.matching = matching;
        self.matches = matches;
        self.matched_text = text;
    }

    /// `SpeedSearchScope.processKeyEvent` on a key down, with `mac` for Jewel's macOS rules. The
    /// caller finds the matches again when the text changed, and passes on a key not taken.
    pub fn key(&mut self, k: &KeyEvent, mac: bool) -> KeyOutcome {
        let m = &k.mods;
        // `isMetaPressed`: ⌘ on macOS. Off macOS Rune has no Windows key.
        let meta = mac && m.cmd;
        let nav = matches!(k.key, Key::Home | Key::End | Key::Up | Key::Down | Key::PageUp | Key::PageDown);
        let not_taken = KeyOutcome::default();
        match &k.key {
            _ if meta => not_taken,
            _ if (m.shift || m.alt) && nav => not_taken,
            Key::Left | Key::Right if !self.text.is_empty() => {
                if m.alt {
                    self.caret = if k.key == Key::Left { 0 } else { self.text.len() };
                    KeyOutcome { took: true, changed: false }
                } else {
                    let changed = self.hide();
                    KeyOutcome { took: false, changed }
                }
            }
            Key::Escape => { let took = self.hide(); KeyOutcome { took, changed: took } }
            Key::Delete => self.delete(m.alt),
            Key::Backspace => self.backspace(m.alt),
            Key::Text(t) if t == " " && is_blank(&self.text) => not_taken,
            Key::Text(t) => self.typed(t, mac, m),
            _ => not_taken,
        }
    }

    /// `onTextChange`: a text that isn't empty shows the input.
    fn edited(&mut self) -> KeyOutcome {
        if !self.visible && !self.text.is_empty() { self.visible = true }
        KeyOutcome { took: true, changed: true }
    }

    fn clear_text(&mut self) -> KeyOutcome { self.text.clear(); self.caret = 0; self.edited() }

    /// `handleDeleteKeyInput` (**Q**): with the caret before the end it doesn't take the key, and at
    /// the end there is nothing after it to remove.
    fn delete(&mut self, alt: bool) -> KeyOutcome {
        match () {
            _ if self.text.is_empty() => KeyOutcome::default(),
            _ if alt => self.clear_text(),
            _ if self.caret < self.text.len() => KeyOutcome::default(),
            _ => self.edited(),
        }
    }

    /// `handleBackspaceKeyInput`: removes the character before the caret.
    fn backspace(&mut self, alt: bool) -> KeyOutcome {
        match () {
            _ if self.text.is_empty() => KeyOutcome::default(),
            _ if alt => self.clear_text(),
            _ if self.caret == 0 => KeyOutcome::default(),
            _ => {
                let start = self.text[..self.caret].char_indices().next_back().map_or(0, |(i, _)| i);
                self.text.replace_range(start..self.caret, "");
                self.caret = start;
                self.edited()
            }
        }
    }

    /// `isReallyTypedEvent` and `handleValidKeyInput` (**Q**): a typed character goes at the end.
    fn typed(&mut self, t: &str, mac: bool, m: &rune::Mods) -> KeyOutcome {
        let really = if mac { !m.cmd && !m.ctrl } else { !m.alt && !m.ctrl };
        let mut chars = t.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return KeyOutcome::default() };
        if !really || (c as u32) < 0x20 || c as u32 == 0x7F { return KeyOutcome::default() }
        let mut units = [0u16; 2];
        let letter_or_digit = c.encode_utf16(&mut units).len() == 1 && search::char_is_letter_or_digit(units[0]);
        if !letter_or_digit && !PUNCTUATION_MARKS.contains(c) { return KeyOutcome::default() }
        let at_end = self.caret == self.text.len();
        self.text.push(c);
        if at_end { self.caret = self.text.len() }
        self.edited()
    }
}

/// The key of the search field over the list or tree keyed `list_key`. Jewel tags every speed
/// search's field the same (`SpeedSearchArea.kt` 442); Ruwel keys it from the list's key, as a Rune
/// key must be unique in a frame (#494).
pub fn search_input_key(list_key: &str) -> String { super::derived_keys::speed_search_input(list_key) }

/// Where a speed search's state lives in the app's state.
/// Build it with [`SearchAccess::new`], in a `const` with `fn`s or in the view with closures that
/// capture what they need, such as the row of a table the search is in (#442).
pub struct SearchAccess<S, G = fn(&S) -> &SpeedSearch, M = fn(&mut S) -> &mut SpeedSearch> {
    pub get: G,
    pub get_mut: M,
    /// The app's state type, which only the accessors name.
    _s: PhantomData<fn(&S)>,
}
impl<S, G: Copy, M: Copy> Clone for SearchAccess<S, G, M> { fn clone(&self) -> Self { *self } }
impl<S, G: Copy, M: Copy> Copy for SearchAccess<S, G, M> {}
impl<S, G: Fn(&S) -> &SpeedSearch + Copy + 'static, M: Fn(&mut S) -> &mut SpeedSearch + Copy + 'static> SearchAccess<S, G, M> {
    pub const fn new(get: G, get_mut: M) -> Self { SearchAccess { get, get_mut, _s: PhantomData } }
}

/// Where a speed search's state lives, as its functions reach it: a [`SearchAccess`].
pub trait SearchAccessor<S>: Copy + 'static {
    fn get<'a>(&self, s: &'a S) -> &'a SpeedSearch;
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut SpeedSearch;
}
impl<S: 'static, G: Fn(&S) -> &SpeedSearch + Copy + 'static, M: Fn(&mut S) -> &mut SpeedSearch + Copy + 'static> SearchAccessor<S> for SearchAccess<S, G, M> {
    fn get<'a>(&self, s: &'a S) -> &'a SpeedSearch { (self.get)(s) }
    fn get_mut<'a>(&self, s: &'a mut S) -> &'a mut SpeedSearch { (self.get_mut)(s) }
}

/// What a speed search searches: a selectable list (Jewel's `SpeedSearchableLazyColumn`) or a lazy
/// tree (`SpeedSearchableTree`). Both take the same keys, step through their matches the same way
/// and follow them with the same scroll effect, over their rows in order.
pub(crate) enum Searched<L, T> { List(L), Tree(T) }
impl<L: Copy, T: Copy> Clone for Searched<L, T> { fn clone(&self) -> Self { *self } }
impl<L: Copy, T: Copy> Copy for Searched<L, T> {}

impl<L, T> Searched<L, T> {
    /// The entries the search matches. A list's are its rows' texts, none for a row that can't be
    /// selected (`textContent(item)?.takeIf { selectable(item) }`). A tree's are the texts of the
    /// rows it shows, depth first: Jewel's `toList` takes the nodes whose parent is open
    /// (`SpeedSearchableTree.kt` 139-153), and its open set holds only nodes that show
    /// (`BasicLazyTree.kt` 106-115), so those are the rows that show.
    fn entries<S: super::HasIx>(self, s: &S) -> Vec<Option<String>> where L: ListAccessor<S>, T: TreeAccessor<S> {
        match self {
            Searched::List(a) => a.get(s).items.iter().map(|i| i.selectable.then(|| i.label.clone())).collect(),
            Searched::Tree(a) => a.get(s).rows().iter().map(|r| Some(r.label.to_string())).collect(),
        }
    }

    /// Runs `f` on the rows in order, a copy of the selection and the rows that show, and keeps
    /// the selection `f` leaves.
    fn with_selection<S: super::HasIx, R>(self, s: &mut S, f: impl FnOnce(&[ListRow], &mut ListSelection, Range<usize>) -> R) -> R
    where L: ListAccessor<S>, T: TreeAccessor<S> {
        match self {
            Searched::List(a) => {
                let l = a.get_mut(s);
                let mut sel = l.selection.clone();
                let rows: Vec<ListRow> = l.items.iter().map(|i| ListRow { key: &i.key, selectable: i.selectable }).collect();
                let r = f(&rows, &mut sel, l.visible.clone());
                l.selection = sel;
                r
            }
            Searched::Tree(a) => {
                let tr = a.get_mut(s);
                let keys: Vec<String> = tr.rows().iter().map(|r| r.key.to_string()).collect();
                let rows: Vec<ListRow> = keys.iter().map(|k| ListRow { key: k, selectable: true }).collect();
                let mut sel = tr.selection.clone();
                let r = f(&rows, &mut sel, tr.visible.clone());
                tr.selection = sel;
                r
            }
        }
    }

    /// The height of a row, which the scroll to a row goes by.
    fn row_h(self, t: &Theme) -> f32 {
        match self { Searched::List(_) => t.global_metrics.row_height, Searched::Tree(_) => t.lazy_tree.metrics.element_min_height }
    }

    /// A key down on the list or tree keyed `key`, with this search over it.
    fn key_down<S: super::HasIx>(self, s: &mut S, k: &KeyEvent, tx: &mut Tx, key: &'static str, search: impl SearchAccessor<S>, row_h: f32) -> bool where L: ListAccessor<S>, T: TreeAccessor<S> {
        match self {
            Searched::List(a) => selectable_list::key_down(s, k, tx, key, a, Some(search), row_h),
            Searched::Tree(a) => lazy_tree::key_down(s, k, tx, key, a, Some(search), row_h),
        }
    }
}

/// Jewel's `SpeedSearchArea` with a `SpeedSearchableLazyColumn` in it: the selectable list keyed
/// `key`, which takes the keys a user types into its search. While the search shows, Down and Up
/// step through the matches, each row highlights its match, and the selection follows the matches
/// (see [`follow_matches`]). The search input, keyed `input_key`, shows above the list (or below
/// it) while the search shows ([`speed_search_input`]); its icon comes from `icons`, at `scale`.
#[allow(clippy::too_many_arguments)]
pub fn speed_searchable_lazy_column<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>>(s: &S, cx: &Cx<S>, t: &Theme, icons: Option<&Icons>, scale: f32, key: &'static str,
                                                input_key: &'static str, list: L, search: Q) -> El {
    // The input comes right after the list in the tree, so Tab from it goes on to what follows the
    // list, as Jewel's does. The list leaves the Tab order while the search shows (`column`), so
    // Shift+Tab goes back to what comes before it.
    col().w_full().h_full()
        .child(selectable_list::column(s, t, key, list, Some(search)))
        .children(speed_search_input(s, cx, t, icons, scale, input_key, key, Searched::<_, TreeAccess<S>>::List(list), search))
}

/// Jewel's `SpeedSearchArea` with a `SpeedSearchableTree` in it: the lazy tree keyed `key`, which
/// takes the keys a user types into its search, as [`speed_searchable_lazy_column`] does for a list.
/// The search matches the rows the tree shows, each by its label; Left and Right hide it and go on
/// to the tree, which opens, closes and moves as it does without a search.
#[allow(clippy::too_many_arguments)]
pub fn speed_searchable_tree<S: super::HasIx, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, key: &'static str,
                                         input_key: &'static str, tree: T, search: Q) -> El {
    let input = speed_search_input(s, cx, t, Some(icons), scale, input_key, key, Searched::<ListAccess<S>, _>::Tree(tree), search);
    lazy_tree::column(s, t, icons, scale, key, tree, Some(search), input)
}

/// Finds the matches again among the entries of `target` ([`Searched::entries`]).
fn refresh<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &mut S, target: Searched<L, T>, search: Q) {
    let entries = target.entries(s);
    search.get_mut(s).refresh(entries.iter().map(Option::as_deref));
}

/// A hash of a search's entries, to tell when they change.
fn entries_hash<'a>(entries: impl IntoIterator<Item = Option<&'a str>>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in entries { e.hash(&mut h); }
    h.finish()
}

/// While the search shows, whether the entries changed since its matches were found.
fn entries_changed<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, target: Searched<L, T>, search: Q) -> bool {
    let ss = search.get(s);
    ss.visible && ss.entries != entries_hash(target.entries(s).iter().map(Option::as_deref))
}

/// Jewel's search finds its matches again whenever the list's entries change (`attach` collects
/// them as a flow), and the scroll effect then follows them. A view can't change the state, so
/// while the rows differ from those the matches were found among, the list carries this empty
/// element: its first layout finds the matches again and lets the selection follow them, and the
/// next view, with the matches up to date, leaves it out.
pub(crate) fn entries_watch<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, key: &'static str, target: Searched<L, T>, search: Q, row_h: f32) -> Option<El> {
    if !entries_changed(s, target, search) { return None }
    Some(rune::el().w(0.0).h(0.0).a11y_hidden().on_layout_tx(move |s: &mut S, _, tx| {
        if !entries_changed(s, target, search) { return }
        refresh(s, target, search);
        follow_matches(s, tx, key, target, search, row_h);
    }))
}

/// The list's preview of a key (`processKeyEvent` in its `onPreviewKeyEvent`): the search takes the
/// keys it types. The input shows with the first character and takes the focus, as Jewel's field
/// asks for it; when the search hides, the focus goes back to the list. True when it took the key.
pub(crate) fn list_key_preview<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &mut S, k: &KeyEvent, tx: &mut Tx, key: &'static str, target: Searched<L, T>,
                                           search: Q, row_h: f32) -> bool {
    let was_visible = search.get(s).visible;
    let out = search.get_mut(s).key(k, cfg!(target_os = "macos"));
    if out.changed {
        refresh(s, target, search);
        follow_matches(s, tx, key, target, search, row_h);
    }
    let visible = search.get(s).visible;
    // The caret starts to blink again, shown, on every change of the text or the caret.
    if out.took { search.get_mut(s).caret_epoch = tx.clock() }
    if !was_visible && visible { tx.instant(); tx.focus(search_input_key(key), false) }
    if was_visible && !visible {
        dismissed(s, target);
        search.get_mut(s).returning = true;
        super::shared_popup::focus_anchor::<S>(key, false, tx);
    }
    out.took
}

/// When the search hides, the list's anchor goes back to its first selected row (the dismissal
/// branch of `SpeedSearchableLazyColumnScrollEffect`).
/// `dismissOnLoseFocus`: the input lost the focus, so the search hides.
pub(crate) fn hide_on_focus_loss<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &mut S, target: Searched<L, T>, search: Q) {
    if search.get_mut(s).hide() { dismissed(s, target); refresh(s, target, search) }
}

fn dismissed<S: super::HasIx, L: ListAccessor<S>, T: TreeAccessor<S>>(s: &mut S, target: Searched<L, T>) {
    target.with_selection(s, |rows, sel, _| {
        if let Some(i) = rows.iter().position(|r| sel.is_selected(r.key)) { sel.anchor = Some(i) }
    });
}

/// `SpeedSearchableLazyColumnScrollEffect`: when the matches or the selection change while the
/// search shows, the selection follows the matches.
/// 1. A selected row that still matches stays selected, scrolled into view if it's off screen.
/// 2. Otherwise the visible match closest to a selected row is selected.
/// 3. Otherwise the first visible match.
/// 4. Otherwise the first match from the last visible row on, or else the first match before the
///    rows that show, scrolled into view.
///
/// With no match, the anchor goes to the first selected row. As Jewel's `scrollToItem`, a list
/// that shows 6 rows or fewer doesn't scroll (**Q**: its range without 2 rows above and 4 below is
/// empty), so a match below it stays out of view.
pub(crate) fn follow_matches<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &mut S, tx: &mut Tx, key: &'static str, target: Searched<L, T>, search: Q, row_h: f32) {
    let ss = search.get(s);
    if !ss.visible { return }
    let matching = ss.matching_indexes().to_vec();
    // `visibleItemsRange`: the rows that show, partly shown ones included.
    let to = target.with_selection(s, |rows, sel, visible| {
        let selected: Vec<usize> = (0..rows.len()).filter(|&i| sel.is_selected(rows[i].key)).collect();
        if matching.is_empty() {
            if let Some(&first) = selected.first() { sel.anchor = Some(first) }
            return None;
        }
        if let Some(&m) = selected.iter().find(|i| matching.binary_search(i).is_ok()) {
            if visible.contains(&m) { return None }
            // Jewel's `scrollToItem` also makes the row the anchor (`lastActiveItemIndex`).
            sel.anchor = Some(m);
            return list_selection::scroll_to(m, visible);
        }
        let visible_matches: Vec<usize> = visible.clone().filter(|i| matching.binary_search(i).is_ok()).collect();
        let closest = visible_matches.iter().filter_map(|&v| selected.iter().map(|&sel| v.abs_diff(sel)).min().map(|d| (d, v)))
            .min_by_key(|&(d, _)| d).map(|(_, v)| v);
        if let Some(best) = closest.or(visible_matches.first().copied()) {
            list_selection::select_among(rows, sel, [best]);
            return None;
        }
        let last = visible.end.saturating_sub(1);
        let best = matching.iter().copied().find(|&i| i >= last).or_else(|| matching.iter().copied().find(|&i| i < visible.start))?;
        list_selection::select_among(rows, sel, [best]);
        list_selection::scroll_to(best, visible)
    });
    if let Some(first) = to { tx.scroll_to_y(format!("{key}_viewport"), first as f32 * row_h) }
}

/// Compose's `rememberComponentRectPositionProvider(TopStart, TopEnd)` (or `BottomStart`,
/// `BottomEnd`), as Jewel's search input uses it: the popup starts at the anchor's start and ends at
/// its top edge, or starts at its bottom edge.
struct EdgeProvider(SearchPosition);
impl PopupPositionProvider for EdgeProvider {
    fn calculate_position(&self, anchor: [f32; 4], _: (f32, f32), _: bool, content: (f32, f32)) -> (f32, f32) {
        match self.0 {
            SearchPosition::Top => (anchor[0], anchor[1] - content.1),
            SearchPosition::Bottom => (anchor[0], anchor[1] + anchor[3]),
        }
    }
}

/// [`EdgeProvider`] on the screen: the input moves in only at the screen's top and left edges, as Jewel's `JDialogRenderer` places it.
struct OnScreen(EdgeProvider);
impl PopupPositionProvider for OnScreen {
    fn calculate_position(&self, anchor: [f32; 4], screen: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let (x, y) = self.0.calculate_position(anchor, screen, rtl, content);
        (x.max(0.0), y.max(0.0))
    }
}

/// Jewel's `SpeedSearchInput` while the search of the list keyed `list_key` shows: a
/// `SearchTextField` with no clear button, keyed `input_key`, at the list's top edge (or its
/// bottom), with the speed search's background and a 1-point border, and the error look while
/// nothing matches. Jewel shows it in a popup that isn't focusable
/// (`PopupProperties(dismissOnClickOutside = …)`), but its field asks for the focus, so the field
/// has it here and passes the keys on to the list. Tab and Shift+Tab leave it, as the focus leaves
/// Jewel's: the search hides and the focus goes on from the list's place in the Tab order.
///
/// It is a native popup window, as every Ruwel popup (#389, `ruwel::popup`): Ruwel builds its root
/// (`El::native_popup`) in the tree right after the list, raised over everything ([`El::raise`]),
/// so that Rune's Tab order runs through it from the list's place, and Rune draws it on a surface of
/// its own. Like Jewel's native popup, it moves down only when the screen has no room above the
/// list, and right when the screen has none to its left, and no ancestor of the list clips it.
#[allow(clippy::too_many_arguments)]
fn speed_search_input<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, cx: &Cx<S>, t: &Theme, icons: Option<&Icons>, scale: f32, input_key: &'static str,
                                  list_key: &'static str, target: Searched<L, T>, search: Q) -> Option<El> {
    let ss = search.get(s);
    if !ss.visible { return None }
    // A dismissal the native host reports (Escape, the window losing its focus, a press in another
    // app) hides the search as Escape in the field does, and gives the focus back to the list.
    let on_dismiss: InputDismiss<S> = Rc::new(move |s: &mut S, tx: &mut Tx| {
        if search.get_mut(s).hide() {
            dismissed(s, target);
            refresh(s, target, search);
            search.get_mut(s).returning = true;
            super::shared_popup::focus_anchor::<S>(list_key, false, tx);
        }
    });
    if super::popup::shares::<S>() {
        let (t, icons) = (t.clone(), icons.cloned());
        let placement = PopupPlacement::Provider { anchor: list_key.into(), provider: Rc::new(OnScreen(EdgeProvider(ss.position))) };
        let handlers = PopupHandlers::dismiss(move |s: &mut S, tx: &mut Tx| on_dismiss(s, tx));
        return Some(view_layer(s, cx, input_key, INPUT_POPUP, handlers, placement, false, move |s, cx| input_field(s, &t, icons.as_ref(), cx.env().scale, list_key, target, search, true)));
    }
    let field = input_field(s, t, icons, scale, list_key, target, search, false);
    // Compose's `rememberComponentRectPositionProvider`, in the list's own coordinates. The popup is
    // a native popup window (#389), placed on the screen as Jewel's `JDialogRenderer` places it: it
    // moves in only at the screen's top and left edges, not the window's.
    let size = cx.layout_size(input_key).unwrap_or([0.0, 0.0]);
    let list_at = cx.window_layout(list_key).unwrap_or([0.0, 0.0, 0.0, 0.0]);
    let (x, y) = EdgeProvider(ss.position).calculate_position([0.0, 0.0, list_at[2], list_at[3]], (0.0, 0.0), false, (size[0], size[1]));
    let work = super::popup::work_area_at(list_at);
    let (x, y) = (x.max(work[0] - list_at[0]), y.max(work[1] - list_at[1]));
    // Rune records the popup for its host, at the same place in window points, snapped to pixels.
    let request = PopupRequest::new(Anchor::Rect([list_at[0] + x, list_at[1] + y, 0.0, 0.0]), super::popup::exactly(), size);
    INPUT_DISMISS.with(|d| d.borrow_mut().insert(input_key, Rc::new(on_dismiss) as Rc<dyn std::any::Any>));
    let (x, y) = popup_api::place(cx, input_key, &request, Some(on_input_event::<S>)).map_or((x, y), |p| (p.rect[0] - list_at[0], p.rect[1] - list_at[1]));
    // A press on the input stays in it: the content under it takes none.
    let fill = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().preserve_focus_on_press(true).on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase));
    Some(el().native_popup(input_key).absolute(x, y).raise().transition(rune::Transition::none())
        .child(el().key(input_key).child(fill).child(field)))
}

/// The field of the input, with what its keys and the loss of its focus do. `shared` is whether Rune's own host shows it.
#[allow(clippy::too_many_arguments)]
fn input_field<S: super::HasIx, L: ListAccessor<S>, Q: SearchAccessor<S>, T: TreeAccessor<S>>(s: &S, t: &Theme, icons: Option<&Icons>, scale: f32, list_key: &'static str, target: Searched<L, T>, search: Q, shared: bool) -> El {
    let (ss, row_h) = (search.get(s), target.row_h(t));
    search_field(t, icons, scale, ss, !ss.has_matches())
        .key(search_input_key(list_key)).focusable(true).no_focus_ring()
        .fill(t.speed_search.colors.background).border(1.0, t.speed_search.colors.border)
        .on_key(move |s: &mut S, k, tx| {
            // Tab goes on to Rune's traversal; the focus leaving hides the search (below). In a tree of its own it goes on from the list.
            if k.key == Key::Tab && !(k.mods.cmd || k.mods.ctrl || k.mods.alt) {
                if shared {
                    // The list takes no focus while the search shows.
                    hide_on_focus_loss(s, target, search);
                    search.get_mut(s).returning = true;
                    super::shared_popup::tab_from::<S>(list_key, k.mods.shift, tx);
                }
                return shared
            }
            target.key_down(s, k, tx, list_key, search, row_h);
            true
        })
        .on_mount({ let field = search_input_key(list_key); move |_: &mut S, tx| if shared { tx.focus(field.clone(), false) } })
        // `dismissOnLoseFocus`: the focus going elsewhere hides the search.
        .chain_on_focus_change(move |s: &mut S, focused, _| { if !focused { hide_on_focus_loss(s, target, search) } })
}

/// The input's popup in Rune's own host. The field handles Escape, and a press elsewhere takes its focus, which hides the search.
const INPUT_POPUP: PopupProperties = PopupProperties { dismiss_on_back_press: false, dismiss_on_click_outside: false, ..PopupProperties::NOT_FOCUSABLE };

/// What hides a search whose input popup the native host dismissed, by the input's key.
type InputDismiss<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

thread_local! {
    /// Each speed search input's [`InputDismiss`], by the input popup's key, as its view builds it.
    static INPUT_DISMISS: std::cell::RefCell<std::collections::HashMap<&'static str, Rc<dyn std::any::Any>>> = Default::default();
}

/// What Rune reports about a speed search's input popup: a dismissal hides the search.
fn on_input_event<S: 'static>(s: &mut S, name: &str, event: popup_api::PopupEvent, tx: &mut Tx) {
    if !matches!(event, popup_api::PopupEvent::Dismissed(_)) { return }
    let Some(f) = INPUT_DISMISS.with(|d| d.borrow().get(name).cloned()) else { return };
    if let Some(f) = f.downcast_ref::<InputDismiss<S>>() { f(s, tx) }
}

/// Jewel's `SearchTextField`, undecorated and with no clear button, as the speed search shows it:
/// the search icon in its content padding and the space before the text, then the text, at least as
/// wide as Compose's `BasicTextField` makes an empty one (ten "H"), and at least the text field's
/// minimum height. The text takes the text field's colour, or the search's error colour.
fn search_field(t: &Theme, icons: Option<&Icons>, scale: f32, ss: &SpeedSearch, error: bool) -> El {
    let value = ss.input_text();
    let (st, tf) = (&t.search_text_field, &t.text_field);
    let icon = match icons {
        Some(i) => i.icon(st.icons.search_icon.new_ui_path, t.is_dark, 16.0, scale),
        None => rune::el().size(16.0, 16.0),
    };
    let leading = super::search_text_field::leading(t, icon);
    let state = super::ComponentState { focused: true, ..super::ComponentState::default() };
    // The search's foreground replaces the text field's content and caret colours
    // (`withSearchInputStyle`, `SearchTextField.kt` 355-398): the error colour, or with Int UI's
    // unspecified foreground, the field's own.
    let (color, caret_color) = match super::search_text_field::foreground(t, error) {
        Some(f) => (f, f),
        None => (tf.colors.content_for(state), tf.colors.caret_for(state)),
    };
    let min_w = rune::text::measure("HHHHHHHHHH", &[], t.body(), None).0;
    let caret_x = super::caret::advance(&value[..ss.caret().min(value.len())], t.body());
    let line = rune::el()
        .child(text(value.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(color).min_w(min_w))
        .child(super::caret::caret(caret_color, caret_x, scale, ss.caret_epoch));
    row().min_h(tf.metrics.min_size.height).center_y().child(leading).child(line)
}

/// Kotlin's `CharSequence.isBlank()`: empty, or only whitespace.
fn is_blank(s: &str) -> bool { s.chars().all(char::is_whitespace) }

#[cfg(test)]
// A match of one range is a `Vec` of one range, not a range of indexes to collect.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use rune::Mods;

    fn key(k: Key) -> KeyEvent { KeyEvent { key: k, mods: Mods::default() } }
    fn with(k: Key, mods: Mods) -> KeyEvent { KeyEvent { key: k, mods } }
    fn text(s: &str) -> KeyEvent { key(Key::Text(s.into())) }
    const FILES: [&str; 5] = ["build.gradle.kts", "settings.gradle.kts", "SettingsScreen.kt", "README.md", "SettingsScreen.kt"];

    fn typed(ss: &mut SpeedSearch, s: &str) {
        for c in s.chars() { assert!(ss.key(&text(&c.to_string()), true).took, "{c} is typed") }
        ss.refresh(FILES.iter().map(|f| Some(*f)));
    }

    /// Typing shows the input and matches with the pattern matcher; a text that matches nothing
    /// keeps the input with no match.
    #[test]
    fn typing_shows_the_input_and_finds_the_matches() {
        let mut ss = SpeedSearch::default();
        assert!(!ss.visible && ss.has_matches());
        typed(&mut ss, "set");
        assert!(ss.visible);
        assert_eq!((ss.input_text(), ss.search_text()), ("set", "set"));
        assert_eq!(ss.matching_indexes(), &[1, 2, 4]);
        assert_eq!(ss.match_for("settings.gradle.kts").map(<[_]>::to_vec), Some(vec![0..3]));
        assert_eq!(ss.match_for("README.md"), None);
        typed(&mut ss, "x");
        assert!(ss.visible && !ss.has_matches() && ss.matching_indexes().is_empty());
    }

    /// Only letters, digits and Swing's punctuation marks are typed; a space on a blank text, and
    /// a character typed with ⌘ or Ctrl, are left to the list.
    #[test]
    fn only_letters_digits_and_punctuation_are_typed() {
        let mut ss = SpeedSearch::default();
        assert!(!ss.key(&text(" "), true).took, "a space doesn't start a search");
        assert!(!ss.key(&text("("), true).took, "( isn't one of the punctuation marks");
        assert!(!ss.key(&with(Key::Text("a".into()), Mods { ctrl: true, ..Mods::default() }), true).took);
        assert!(!ss.visible);
        for c in ["a", "7", ".", "_", "é"] { assert!(ss.key(&text(c), true).took, "{c}") }
        assert!(ss.key(&text(" "), true).took, "a space after a character is typed");
        assert_eq!(ss.input_text(), "a7._é ");
    }

    /// Escape hides the input and clears the text, and only then takes the key: the second
    /// Escape goes on to the list.
    #[test]
    fn escape_hides_the_search_once() {
        let mut ss = SpeedSearch::default();
        typed(&mut ss, "se");
        assert_eq!(ss.key(&key(Key::Escape), true), KeyOutcome { took: true, changed: true });
        assert!(!ss.visible && ss.input_text().is_empty());
        assert!(!ss.key(&key(Key::Escape), true).took);
    }

    /// The navigation keys go to the list, Shift or Alt with them too; Left and Right hide the
    /// search and go on, while Alt moves the caret.
    #[test]
    fn the_list_keeps_its_keys() {
        let mut ss = SpeedSearch::default();
        typed(&mut ss, "se");
        for k in [Key::Down, Key::Up, Key::Home, Key::End, Key::PageDown, Key::Enter] { assert!(!ss.key(&key(k), true).took) }
        assert!(!ss.key(&with(Key::Down, Mods { shift: true, ..Mods::default() }), true).took);
        assert!(ss.key(&with(Key::Left, Mods { alt: true, ..Mods::default() }), true).took);
        assert!(ss.visible, "Alt+Left only moves the caret");
        let right = ss.key(&key(Key::Right), true);
        assert!(!right.took && right.changed && !ss.visible, "Right hides the search and goes on");
    }

    /// Jewel's edits: a character goes at the end even with the caret at the start; Backspace
    /// removes the character before the caret, and does nothing at the start; Delete takes the key
    /// only at the end and removes nothing; Alt+Backspace clears the text, input still shown.
    #[test]
    fn the_text_edits_follow_jewel() {
        let mut ss = SpeedSearch::default();
        typed(&mut ss, "set");
        ss.key(&with(Key::Left, Mods { alt: true, ..Mods::default() }), true);
        assert!(!ss.key(&key(Key::Backspace), true).took, "nothing before the caret");
        assert!(!ss.key(&key(Key::Delete), true).took, "Delete before the end isn't taken");
        typed(&mut ss, "x");
        assert_eq!(ss.input_text(), "setx", "typed at the end, not at the caret");
        ss.key(&with(Key::Right, Mods { alt: true, ..Mods::default() }), true);
        assert_eq!(ss.key(&key(Key::Delete), true), KeyOutcome { took: true, changed: true });
        assert_eq!(ss.input_text(), "setx", "Delete at the end removes nothing");
        assert!(ss.key(&key(Key::Backspace), true).took);
        assert_eq!(ss.input_text(), "set");
        assert!(ss.key(&with(Key::Backspace, Mods { alt: true, ..Mods::default() }), true).took);
        ss.refresh(FILES.iter().map(|f| Some(*f)));
        assert!(ss.visible && ss.input_text().is_empty() && ss.has_matches() && ss.matching_indexes().is_empty());
    }

    /// ⌘ keys go on to the list on macOS; elsewhere Ctrl does (Rune gives Ctrl as `cmd` there).
    #[test]
    fn shortcuts_go_on_to_the_list() {
        let mut ss = SpeedSearch::default();
        typed(&mut ss, "se");
        let cmd = Mods { cmd: true, ..Mods::default() };
        assert!(!ss.key(&with(Key::Command('a'), cmd), true).took);
        assert!(!ss.key(&with(Key::Escape, cmd), true).took, "⌘Escape isn't the search's");
        assert!(ss.key(&with(Key::Escape, cmd), false).took, "off macOS, Jewel's meta is the Windows key");
    }

    /// Rows with the same text share one result, as Jewel keeps them by text.
    #[test]
    fn rows_with_the_same_text_share_a_match() {
        let mut ss = SpeedSearch::default();
        typed(&mut ss, "scr");
        assert_eq!(ss.matching_indexes(), &[2, 4]);
        assert_eq!(ss.match_for("SettingsScreen.kt").map(<[_]>::len), Some(1));
        ss.refresh([None, Some("x"), None]);
        assert!(!ss.has_matches() && ss.search_text() == "scr");
    }

    /// Searchable lists built from rows, each reaching its list and its search through closures that
    /// capture the row's index (#442): typing into a row's list opens that row's search only.
    #[test]
    fn accessors_capture_their_row() {
        use crate::ruwel::list_selection::SelectionMode;
        use crate::ruwel::selectable_list::{ListItem, SelectableList};
        use rune::{Env, Mods, col};
        struct Rows { ix: crate::ruwel::Ix, lists: [SelectableList; 2], searches: [SpeedSearch; 2] }
        impl crate::ruwel::HasIx for Rows { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
        const KEYS: [(&str, &str); 2] = [("files_0", "input_0"), ("files_1", "input_1")];
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = &Theme::light();
            let mut root = col().gap(8.0).pl(16.0).pt(40.0);
            for (r, (key, input)) in KEYS.into_iter().enumerate() {
                let list = ListAccess::new(move |s: &Rows| &s.lists[r], move |s: &mut Rows| &mut s.lists[r]);
                let search = SearchAccess::new(move |s: &Rows| &s.searches[r], move |s: &mut Rows| &mut s.searches[r]);
                root = root.child(col().w(220.0).h(100.0).child(speed_searchable_lazy_column(s, cx, t, None, 2.0, key, input, list, search)));
            }
            root
        }
        let list = |p: &str| SelectableList::new(vec![ListItem::new(format!("{p}a"), "Alpha.kt"), ListItem::new(format!("{p}b"), "Beta.kt")], SelectionMode::Single);
        let st = Rows { ix: Default::default(), lists: [list("r0_"), list("r1_")], searches: [SpeedSearch::default(), SpeedSearch::default()] };
        let mut rt = crate::ruwel::fonts::runtime(st, rows_view, (260.0, 360.0), Env::new(false, 2.0));
        for _ in 0..20 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("r1_a").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.4); rt.pointer_up(x, y);
        for i in 0..20 { rt.frame(0.5 + f64::from(i) / 60.0); }
        rt.key(KeyEvent { key: Key::Text("b".into()), mods: Mods::default() });
        rt.key_up(KeyEvent { key: Key::Text("b".into()), mods: Mods::default() });
        for i in 0..20 { rt.frame(1.0 + f64::from(i) / 60.0); }
        assert!(!rt.state.searches[0].visible, "row zero's search stays shut");
        assert!(rt.state.searches[1].visible, "row one's search opened");
        assert_eq!(rt.state.lists[1].selected_keys(), ["r1_b"], "row one's selection follows the match");
        assert!(rt.state.lists[0].selected_keys().is_empty());
    }

    /// The list with its search, in a window as the fixture lays it out.
    mod list {
        use super::super::*;
        use crate::ruwel::list_selection::SelectionMode;
        use crate::ruwel::selectable_list::{ListItem, SelectableList};
        use rune::{Env, Mods, Runtime, col};

        pub struct St { ix: crate::ruwel::Ix, pub list: SelectableList, pub search: SpeedSearch, pub height: f32 }
        impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
        const LIST: ListAccess<St> = ListAccess::new(|s| &s.list, |s| &mut s.list);
        const SEARCH: SearchAccess<St> = SearchAccess::new(|s| &s.search, |s| &mut s.search);
        const NAMES: [&str; 14] = ["Alpha.kt", "build.gradle.kts", "settings.gradle.kts", "Beta.kt", "Gamma.kt", "Delta.kt", "Main.kt",
            "Epsilon.kt", "SettingsScreen.kt", "Zeta.kt", "Eta.kt", "Theta.kt", "UrlUtils.kt", "Iota.kt"];

        fn view(s: &St, cx: &mut Cx<St>) -> El {
            let t = &Theme::light();
            // An element after the list, for the Tab order.
            col().w_full().h_full().pl(16.0).pt(40.0)
                .child(col().w(220.0).h(s.height).child(speed_searchable_lazy_column(s, cx, t, None, 2.0, "files", "files_input", LIST, SEARCH)))
                .child(el().key("after").focusable(true).w(20.0).h(20.0))
        }
        /// The list 120 points tall, so 5 rows show.
        pub fn runtime() -> Runtime<St> { runtime_tall(120.0) }
        pub fn runtime_tall(height: f32) -> Runtime<St> {
            let items = NAMES.iter().enumerate().map(|(i, n)| ListItem::new(format!("r{i}"), *n)).collect();
            let st = St { ix: Default::default(), list: SelectableList::new(items, SelectionMode::Single), search: SpeedSearch::default(), height };
            let mut rt = crate::ruwel::fonts::runtime(st, view, (260.0, 320.0), Env::new(false, 2.0));
            settle(&mut rt);
            rt
        }
        pub fn settle(rt: &mut Runtime<St>) { for _ in 0..20 { rt.frame(1.0 / 60.0); } }
        pub fn press(rt: &mut Runtime<St>, k: Key) {
            rt.key(KeyEvent { key: k.clone(), mods: Mods::default() });
            rt.key_up(KeyEvent { key: k, mods: Mods::default() });
            settle(rt);
        }
        pub fn typed(rt: &mut Runtime<St>, s: &str) { for c in s.chars() { press(rt, Key::Text(c.to_string())) } }
        pub fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }
        pub fn selected(rt: &Runtime<St>) -> Vec<String> { rt.state.list.selected_keys().into_iter().map(str::to_string).collect() }
        /// The node keyed `key` in an accessibility tree dumped by `Runtime::accessibility_json`.
        pub fn a11y_node<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
            if v.get("key").and_then(|k| k.as_str()) == Some(key) { return Some(v) }
            let kids = v.as_array().into_iter().flatten().chain(v.get("children").and_then(|c| c.as_array()).into_iter().flatten())
                .chain(v.as_object().into_iter().flat_map(|o| o.values()).filter(|c| c.is_object()));
            kids.filter_map(|c| a11y_node(c, key)).next()
        }
    }

    /// A dismissal of the input popup that the native host reports, here the window losing its
    /// focus, hides the search as Escape in the field does: the input goes, the list shows every
    /// row again and has the focus, and the next frame doesn't open the input again.
    #[test]
    fn a_native_dismissal_hides_the_search() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        rt.popup_turn();
        let name = rt.popup_paints().iter().find(|p| !p.exiting).map(|p| p.name.clone()).expect("the input");
        assert!(rt.popup_dismissed(Some(&name), popup_api::DismissReason::ParentDeactivated));
        rt.deliver_popup_events();
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(!rt.state.search.visible, "the search hides");
        assert!(rt.popup_paints().iter().all(|p| p.exiting), "no input popup is left");
        assert_eq!(list::focused(&rt).as_deref(), Some("files"), "the list has the focus again");
    }

    /// The input is a native popup window (#389): Rune paints it on a surface of its own, its
    /// content is under its native root in the accessibility tree, and it goes when the search hides.
    #[test]
    fn the_input_is_a_native_popup() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        let paints = |rt: &rune::Runtime<list::St>| rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(paints(&rt).len(), 1, "one native popup");
        let name = paints(&rt)[0].clone();
        let tree = rt.accessibility_value();
        let root = list::a11y_node(&tree, &format!("rune.native_popup/{name}")).expect("the native root");
        assert!(list::a11y_node(root, &search_input_key("files")).is_some(), "the field is in it");
        list::press(&mut rt, Key::Escape);
        assert!(paints(&rt).is_empty());
    }

    /// Typing shows the input, whose field takes the focus as Jewel's asks for it, and the
    /// selection moves to the first visible match; Escape hides it and gives the focus back to the
    /// list, with the selection kept.
    #[test]
    fn the_input_takes_the_focus_and_escape_gives_it_back() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        assert_eq!(list::focused(&rt).as_deref(), Some("files"));
        list::typed(&mut rt, "set");
        assert!(rt.state.search.visible);
        assert_eq!(list::focused(&rt).as_deref(), Some(search_input_key("files").as_str()));
        assert_eq!(list::selected(&rt), ["r2"], "settings.gradle.kts, the first visible match");
        assert!(rt.state.list.focused || rt.state.search.visible, "the rows draw active");
        list::press(&mut rt, Key::Escape);
        assert!(!rt.state.search.visible && rt.state.search.input_text().is_empty());
        assert_eq!(list::focused(&rt).as_deref(), Some("files"));
        assert_eq!(list::selected(&rt), ["r2"]);
        list::press(&mut rt, Key::Escape);
        assert_eq!(list::selected(&rt), ["r2"], "the second Escape does nothing to the list");
    }

    /// While the search shows, Down and Up step through the matches, wherever the input has the
    /// focus; a text that matches nothing keeps the selection.
    #[test]
    fn down_and_up_step_through_the_matches() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        list::press(&mut rt, Key::Down);
        assert_eq!(list::selected(&rt), ["r8"], "SettingsScreen.kt, skipping the rows between");
        list::press(&mut rt, Key::Down);
        assert_eq!(list::selected(&rt), ["r8"], "no match after it");
        list::press(&mut rt, Key::Up);
        assert_eq!(list::selected(&rt), ["r2"]);
        list::typed(&mut rt, "x");
        assert!(!rt.state.search.has_matches());
        assert_eq!(list::selected(&rt), ["r2"]);
    }

    /// When the rows change while the search shows, the matches are found again among the new
    /// rows, and the selection follows them, as Jewel's `attach` and scroll effect do: a selected
    /// row that no longer matches gives the selection to the closest visible match.
    #[test]
    fn changed_rows_are_matched_again() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        assert_eq!(list::selected(&rt), ["r2"]);
        rt.update(|s, _| {
            s.list.items[2].label = "Other.kt".into();
            s.list.items[3].label = "setup.kts".into();
        });
        list::settle(&mut rt);
        let ss = &rt.state.search;
        assert!(ss.match_for("settings.gradle.kts").is_none() && ss.match_for("Other.kt").is_none());
        assert_eq!(ss.match_for("setup.kts"), Some(&[0..3][..]));
        assert_eq!(ss.matching_indexes(), [3, 8]);
        assert_eq!(list::selected(&rt), ["r3"], "the visible match closest to r2");
    }

    /// A change of rows that leaves no visible match selects the first match below the rows that
    /// show, and scrolls to it.
    #[test]
    fn changed_rows_with_no_visible_match_scroll_to_one() {
        let mut rt = list::runtime_tall(240.0);
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        assert_eq!(list::selected(&rt), ["r2"]);
        rt.update(|s, _| { s.list.items[2].label = "Other.kt".into(); s.list.items[8].label = "Other2.kt".into(); s.list.items[12].label = "setup.kts".into(); });
        list::settle(&mut rt);
        assert_eq!(list::selected(&rt), ["r12"]);
        assert!(rt.state.list.visible.contains(&12), "scrolled to it: {:?}", rt.state.list.visible);
    }

    /// Each edit starts the caret's blink again, shown, as Compose restarts it on every change of
    /// the field's text: 0.83 s after "s" the caret of that start would be hidden, and typing "e"
    /// then shows it at once.
    #[test]
    fn each_edit_starts_the_blink_again() {
        crate::ruwel::caret::set_blink(true);
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "s");
        let first = rt.state.search.caret_epoch;
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        list::typed(&mut rt, "e");
        let second = rt.state.search.caret_epoch;
        assert!((second - first - 50.0 / 60.0).abs() < 1e-6, "the edit came 50 frames later: {first} then {second}");
        assert!(!crate::ruwel::caret::shown_at(first, second), "the first start's blink is hidden by then");
        assert!(crate::ruwel::caret::shown_at(second, second), "the edit shows the caret at once");
    }

    /// A match below the rows that show is selected and scrolled to, as Jewel's effect does when
    /// no visible row matches: with 10 rows showing, `scrollToItem` asks for row 6 at the top, and
    /// the list's end stops it at row 4, as a `LazyColumn` stops.
    #[test]
    fn a_match_off_screen_is_selected_and_scrolled_to() {
        let mut rt = list::runtime_tall(240.0);
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "url");
        assert_eq!(list::selected(&rt), ["r12"]);
        assert_eq!(rt.state.list.visible, 4..14, "UrlUtils.kt shows, with the list scrolled to its end");
    }

    /// In a list that shows 6 rows or fewer, Jewel's `scrollToItem` doesn't scroll: the match off
    /// screen is selected but stays out of view.
    #[test]
    fn a_short_list_selects_a_match_off_screen_without_scrolling() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "url");
        assert_eq!(list::selected(&rt), ["r12"]);
        assert_eq!(rt.state.list.visible.start, 0);
    }

    /// Tab and Shift+Tab leave the input from the list's place in the Tab order, and the search
    /// hides, as measured in the oracle with a button after the list: Tab goes to the button, and
    /// Shift+Tab goes back round to it, since nothing comes before the list.
    #[test]
    fn tab_and_shift_tab_leave_the_input_from_the_lists_place() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "s");
        assert_eq!(list::focused(&rt).as_deref(), Some(search_input_key("files").as_str()));
        // Out of the Tab order, the list stays in the accessibility tree, with its rows.
        let tree = rt.accessibility_value();
        let node = list::a11y_node(&tree, "files").expect("the list is in the accessibility tree while the search shows");
        assert_eq!(node["role"], "group");
        assert!(list::a11y_node(&tree, "r0").is_some());
        list::press(&mut rt, Key::Tab);
        assert_eq!(list::focused(&rt).as_deref(), Some("after"));
        assert!(!rt.state.search.visible && rt.state.search.input_text().is_empty());
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        list::settle(&mut rt);
        assert_eq!(list::focused(&rt).as_deref(), Some("files"), "the list is back in the Tab order");
        list::typed(&mut rt, "s");
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        list::settle(&mut rt);
        assert_eq!(list::focused(&rt).as_deref(), Some("after"), "before the list, round the end");
        assert!(!rt.state.search.visible);
    }

    /// A press on a row moves the focus off the input, which hides the search, as Jewel's
    /// `dismissOnLoseFocus` does.
    #[test]
    fn a_press_on_a_row_hides_the_search() {
        let mut rt = list::runtime();
        list::press(&mut rt, Key::Tab);
        list::typed(&mut rt, "set");
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("r4")).unwrap().rect;
        let (x, y) = (r[0] + 20.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y); rt.pointer_down(x, y); list::settle(&mut rt); rt.pointer_up(x, y); list::settle(&mut rt);
        assert!(!rt.state.search.visible);
        assert_eq!(list::selected(&rt), ["r4"]);
        assert_eq!(list::focused(&rt).as_deref(), Some("files"));
    }

    /// The tree with its search, in a window as the fixture lays it out.
    mod tree {
        use super::super::*;
        use crate::ruwel::lazy_tree::{LazyTree, TreeAccess};
        use crate::ruwel::tree::TreeItem;
        use rune::{Env, Mods, Runtime, col};

        pub struct St { ix: crate::ruwel::Ix, pub tree: LazyTree, pub search: SpeedSearch }
        impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
        const TREE: TreeAccess<St> = TreeAccess::new(|s| &s.tree, |s| &mut s.tree, |_, _| {}, |_, _| {});
        const SEARCH: SearchAccess<St> = SearchAccess::new(|s| &s.search, |s| &mut s.search);

        fn view(s: &St, cx: &mut Cx<St>) -> El {
            let t = &Theme::light();
            let icons = Icons::new(std::sync::Arc::new(|| {})).blocking();
            col().w_full().h_full().pl(16.0).pt(40.0)
                .child(el().key("before").focusable(true).w(20.0).h(20.0))
                .child(col().w(220.0).h(200.0).child(speed_searchable_tree(s, cx, t, &icons, 2.0, "files", "files_input", TREE, SEARCH)))
                .child(el().key("after").focusable(true).w(20.0).h(20.0))
        }
        /// src (main.rs, settings.rs, ui (setup.rs)), docs (settings.md), settings.gradle.kts, with
        /// src open: six rows show, and the two matches of "set" that don't are under closed nodes.
        pub fn roots() -> Vec<TreeItem> {
            vec![
                TreeItem::node("src", "src", vec![
                    TreeItem::leaf("main", "main.rs"),
                    TreeItem::leaf("settings", "settings.rs"),
                    TreeItem::node("ui", "ui", vec![TreeItem::leaf("setup", "setup.rs")]),
                ]),
                TreeItem::node("docs", "docs", vec![TreeItem::leaf("settings_md", "settings.md")]),
                TreeItem::leaf("gradle", "settings.gradle.kts"),
            ]
        }
        pub fn runtime() -> Runtime<St> {
            let st = St { ix: Default::default(), tree: LazyTree::new(roots(), &["src"]), search: SpeedSearch::default() };
            let mut rt = crate::ruwel::fonts::runtime(st, view, (260.0, 320.0), Env::new(false, 2.0));
            settle(&mut rt);
            rt
        }
        pub fn settle(rt: &mut Runtime<St>) { for _ in 0..20 { rt.frame(1.0 / 60.0); } }
        pub fn press_with(rt: &mut Runtime<St>, k: Key, mods: Mods) {
            rt.key(KeyEvent { key: k.clone(), mods });
            rt.key_up(KeyEvent { key: k, mods });
            settle(rt);
        }
        pub fn press(rt: &mut Runtime<St>, k: Key) { press_with(rt, k, Mods::default()) }
        pub fn typed(rt: &mut Runtime<St>, s: &str) { for c in s.chars() { press(rt, Key::Text(c.to_string())) } }
        pub fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }
        pub fn selected(rt: &Runtime<St>) -> Vec<String> { rt.state.tree.selected_keys().into_iter().map(str::to_string).collect() }
        /// Focuses the tree: Tab from the element before it.
        pub fn focus(rt: &mut Runtime<St>) {
            press(rt, Key::Tab);
            press(rt, Key::Tab);
            assert_eq!(focused(rt).as_deref(), Some("files"));
        }
    }

    /// A tree's search matches the rows that show, depth first, as Jewel's `toList` takes the
    /// nodes whose parent is open (`SpeedSearchableTree.kt` 139-153): the rows under a closed node
    /// don't match, and Down and Up step through the matches among the rows that show.
    #[test]
    fn a_tree_matches_the_rows_that_show() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "set");
        assert_eq!(tree::focused(&rt).as_deref(), Some(search_input_key("files").as_str()));
        let ss = &rt.state.search;
        assert_eq!(ss.matching_indexes(), [2, 5], "settings.rs and settings.gradle.kts; not setup.rs or settings.md");
        assert!(ss.match_for("setup.rs").is_none() && ss.match_for("settings.md").is_none());
        assert_eq!(tree::selected(&rt), ["settings"], "the first visible match");
        tree::press(&mut rt, Key::Down);
        assert_eq!(tree::selected(&rt), ["gradle"], "skipping ui and docs");
        tree::press(&mut rt, Key::Down);
        assert_eq!(tree::selected(&rt), ["gradle"]);
        tree::press(&mut rt, Key::Up);
        assert_eq!(tree::selected(&rt), ["settings"]);
    }

    /// Opening a node while the search shows matches its children too: the search finds its
    /// matches again among the rows that now show.
    #[test]
    fn a_tree_node_opened_while_searching_is_matched() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "set");
        rt.update(|s, _| s.tree.toggle("docs"));
        tree::settle(&mut rt);
        assert!(rt.state.search.visible);
        assert_eq!(rt.state.search.matching_indexes(), [2, 5, 6], "settings.md now shows, at row 5");
    }

    /// Left and Right with text typed hide the search and go on to the tree, as Jewel's
    /// `processKeyEvent` lets them through: Right on a leaf selects the next row.
    #[test]
    fn right_hides_a_trees_search_and_goes_on_to_the_tree() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "set");
        tree::press(&mut rt, Key::Right);
        assert!(!rt.state.search.visible && rt.state.search.input_text().is_empty());
        assert_eq!(tree::selected(&rt), ["ui"]);
        assert_eq!(tree::focused(&rt).as_deref(), Some("files"), "the focus is back on the tree");
        tree::press(&mut rt, Key::Right);
        assert!(rt.state.tree.is_open("ui"), "the tree has the keys again");
    }

    /// While a tree's search shows, its rows draw active and the matched ones highlight their
    /// match; Select All does nothing.
    #[test]
    fn a_trees_select_all_does_nothing_while_searching() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "set");
        let all = rune::Mods { cmd: cfg!(target_os = "macos"), ctrl: !cfg!(target_os = "macos"), ..rune::Mods::default() };
        tree::press_with(&mut rt, Key::Text("a".into()), all);
        assert_eq!(tree::selected(&rt), ["settings"]);
        assert!(rt.state.search.visible);
    }

    /// Tab and Shift+Tab leave a tree's input from the tree's own place in the Tab order, before
    /// its chevrons, as measured in the oracle: Tab goes to src's chevron, and Shift+Tab to the
    /// element before the tree. The search hides either way.
    #[test]
    fn tab_leaves_a_trees_input_for_the_first_chevron() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "s");
        tree::press(&mut rt, Key::Tab);
        assert!(!rt.state.search.visible);
        let src = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("src")).unwrap().rect;
        let focused = rt.elements().into_iter().find(|e| e.focused).unwrap();
        assert_eq!((focused.key, focused.rect[0], focused.rect[1]), (None, src[0], src[1]), "src's chevron");
        tree::press_with(&mut rt, Key::Tab, rune::Mods { shift: true, ..rune::Mods::default() });
        assert_eq!(tree::focused(&rt).as_deref(), Some("files"));
        tree::typed(&mut rt, "s");
        tree::press_with(&mut rt, Key::Tab, rune::Mods { shift: true, ..rune::Mods::default() });
        assert_eq!(tree::focused(&rt).as_deref(), Some("before"));
        assert!(!rt.state.search.visible);
    }

    /// A press on a tree's row hides the search, selects the row and focuses the tree.
    #[test]
    fn a_press_on_a_trees_row_hides_the_search() {
        let mut rt = tree::runtime();
        tree::focus(&mut rt);
        tree::typed(&mut rt, "set");
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("main")).unwrap().rect;
        let (x, y) = (r[0] + 10.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y); rt.pointer_down(x, y); tree::settle(&mut rt); rt.pointer_up(x, y); tree::settle(&mut rt);
        assert!(!rt.state.search.visible);
        assert_eq!(tree::selected(&rt), ["main"]);
        assert_eq!(tree::focused(&rt).as_deref(), Some("files"));
    }
}
