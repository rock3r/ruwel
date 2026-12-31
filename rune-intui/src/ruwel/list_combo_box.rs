//! Jewel's `ListComboBox` (J `ListComboBox.kt:595-794`): the base combo box (`ruwel::combo_box`)
//! with a list of items in its popup, which isn't focusable, so the field keeps the focus and the
//! keys while the list is open.
//!
//! What it adds to the base combo box, from Jewel's `ListComboBoxImpl`:
//! - While the list is open, a key handler that runs before the field's own (its
//!   `onPreviewKeyEvent`, 760-763) moves the list: Down and Up move the selection, from the
//!   previewed item when there is one; Home and End go to the first and the last item; Enter
//!   commits the previewed or the selected item and closes the list (732-756).
//! - While the list is closed, Down opens it, as the base combo box's field does: the list combo
//!   box's own Down and Up callbacks do nothing while the list is closed or open (768-775).
//! - Moving the pointer over an item previews it, and the preview hides the selection (`onMove`,
//!   `PopupContent`, 976-998). Any change of the selection, and opening or closing the list, ends
//!   the preview (684-692, 707-712).
//! - A click on an item selects it, and the popup's click closes the list.
//! - The list is as tall as its items, up to `max_popup_row_count` rows of `row_height`, plus the
//!   popup content padding (`calculatePopupHeight`, 1024-1031); a longer list scrolls.
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
use super::combo_box::{self, Ops};
use super::selectable_list::simple_list_item;
use super::{HasIx, Icons, Label, Theme, UiKey};
use rune::{Cx, El, Key, KeyEvent, Tx, col, el};
use std::marker::PhantomData;
use std::rc::Rc;

/// The state a list combo box keeps in the app: whether its list is open, the selected item and
/// the item the pointer previews. `scroll` is where a list longer than its popup is scrolled, kept
/// up to date by the list itself.
#[derive(Clone, Debug, Default)]
pub struct ListComboState {
    pub open: bool,
    pub selected: usize,
    pub preview: Option<usize>,
    pub scroll: std::rc::Rc<std::cell::Cell<f32>>,
}

/// Where the list's rows are, to scroll a selected row into view: the row height, the padding
/// above the first row, and the viewport's height, which is shorter than the rows only when the
/// list scrolls.
#[derive(Clone, Copy, Debug)]
struct Geometry { row: f32, top: f32, viewport: f32, scrolls: bool }

impl Geometry {
    fn of<S, A, M>(t: &Theme, p: &ListComboBoxProps<S, A, M>) -> Geometry {
        let m = &t.combo_box.metrics;
        let rows = p.items.len().min(m.max_popup_row_count.max(0) as usize);
        let row = t.global_metrics.row_height;
        let pad = &m.popup_content_padding;
        Geometry { row, top: pad.top, viewport: row * rows as f32 + pad.top + pad.bottom, scrolls: p.items.len() > rows }
    }

    /// Jewel's `scrollToIndex` (561-578): the offset that shows row `i` whole from `at`, scrolling
    /// as little as it can, or none when it is shown whole. A row above comes to the top, at
    /// `i × row` (the padding above it scrolls away), and a row below ends at the viewport's end.
    fn reveal(&self, i: usize, at: f32) -> Option<f32> {
        if !self.scrolls { return None }
        let (top, bottom) = (self.top + i as f32 * self.row, self.top + (i + 1) as f32 * self.row);
        if top < at { Some(i as f32 * self.row) }
        else if bottom > at + self.viewport { Some(bottom - self.viewport) }
        else { None }
    }
}


/// How a list combo box reads its state in the app: a `fn`, or a closure that captures what it
/// needs, such as the row the combo box is in (#442). It is `Copy`, as the props are.
pub trait StateRef<S>: Fn(&S) -> &ListComboState + Copy + 'static {}
impl<S, F: Fn(&S) -> &ListComboState + Copy + 'static> StateRef<S> for F {}

/// How a list combo box changes its state in the app, as [`StateRef`] reads it.
pub trait StateMut<S>: Fn(&mut S) -> &mut ListComboState + Copy + 'static {}
impl<S, F: Fn(&mut S) -> &mut ListComboState + Copy + 'static> StateMut<S> for F {}

/// A list combo box's items: literals, as a `const` holds them, or labels the app builds at run
/// time, such as the names of its files (#584).
#[derive(Clone)]
pub enum ListItems {
    Static(&'static [&'static str]),
    Owned(Rc<[Label]>),
}
impl ListItems {
    pub fn len(&self) -> usize { match self { ListItems::Static(i) => i.len(), ListItems::Owned(i) => i.len() } }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    /// Item `i`, if there is one.
    pub fn get(&self, i: usize) -> Option<&str> {
        match self { ListItems::Static(items) => items.get(i).copied(), ListItems::Owned(items) => items.get(i).map(|l| l.as_ref()) }
    }
}
impl<L: Into<Label>> FromIterator<L> for ListItems {
    fn from_iter<I: IntoIterator<Item = L>>(iter: I) -> Self { ListItems::Owned(iter.into_iter().map(Into::into).collect()) }
}

/// What a list combo box needs from the app: its keys, its items and where it keeps its state.
/// Build it with [`ListComboBoxProps::new`], in a `const` with `fn` accessors and literal items, or
/// in the view with [`ListComboBoxProps::keyed`], with keys and items built at run time and closures
/// that capture the row the combo box is in.
pub struct ListComboBoxProps<S, A = fn(&S) -> &ListComboState, M = fn(&mut S) -> &mut ListComboState> {
    /// The field's key. The popup is keyed `popup_key`, and each item `{popup_key}_{index}`.
    pub key: UiKey,
    pub popup_key: UiKey,
    pub enabled: bool,
    pub items: ListItems,
    pub state: A,
    pub state_mut: M,
    /// The app's state type, which only the accessors name.
    _s: PhantomData<fn(&S)>,
}
impl<S, A: Clone, M: Clone> Clone for ListComboBoxProps<S, A, M> {
    fn clone(&self) -> Self {
        ListComboBoxProps { key: self.key.clone(), popup_key: self.popup_key.clone(), enabled: self.enabled, items: self.items.clone(),
                            state: self.state.clone(), state_mut: self.state_mut.clone(), _s: PhantomData }
    }
}

impl<S, A: StateRef<S>, M: StateMut<S>> ListComboBoxProps<S, A, M> {
    pub const fn new(key: &'static str, popup_key: &'static str, enabled: bool, items: &'static [&'static str], state: A, state_mut: M) -> Self {
        ListComboBoxProps { key: UiKey::lit(key), popup_key: UiKey::lit(popup_key), enabled, items: ListItems::Static(items), state, state_mut, _s: PhantomData }
    }
    /// [`ListComboBoxProps::new`] with keys and items built at run time (#584): the items may be
    /// any labels, such as `files.iter().map(|f| f.name.clone()).collect()`.
    pub fn keyed(key: impl Into<UiKey>, popup_key: impl Into<UiKey>, enabled: bool, items: ListItems, state: A, state_mut: M) -> Self {
        ListComboBoxProps { key: key.into(), popup_key: popup_key.into(), enabled, items, state, state_mut, _s: PhantomData }
    }
}

/// `setSelectedItem` (630-640): a valid index other than the selected one becomes the selection,
/// which ends the preview.
fn select<S, A: StateRef<S>, M: StateMut<S>>(s: &mut S, p: &ListComboBoxProps<S, A, M>, index: usize) {
    let st = (p.state_mut)(s);
    if index == st.selected || index >= p.items.len() { return }
    st.selected = index;
    st.preview = None;
}

/// The keys of the open list (`handlePopupKeyDown`, 732-756). True when the key was taken. A key
/// that changes the selection scrolls the selected row into view, as Jewel's `setSelectedItem`
/// does (`scrollToIndex`, 637).
fn list_key<S: 'static, A: StateRef<S>, M: StateMut<S>>(s: &mut S, p: &ListComboBoxProps<S, A, M>, g: Geometry, k: &KeyEvent, tx: &mut Tx) -> bool {
    let before = (p.state)(s).selected;
    let took = list_key_moves(s, p, k, tx);
    let st = (p.state)(s);
    if took && st.selected != before && let Some(to) = g.reveal(st.selected, st.scroll.get()) {
        st.scroll.set(to);
        let list = super::derived_keys::combo_box_list(&p.popup_key);
        super::popup::in_tree_of::<S>(&p.popup_key, tx, move |tx| tx.scroll_to_y(list.clone(), to));
    }
    took
}

fn list_key_moves<S, A: StateRef<S>, M: StateMut<S>>(s: &mut S, p: &ListComboBoxProps<S, A, M>, k: &KeyEvent, tx: &mut Tx) -> bool {
    let st = (p.state)(s).clone();
    if !st.open || p.items.is_empty() { return false }
    let last = p.items.len() - 1;
    tx.instant();
    match &k.key {
        Key::Home => { select(s, p, 0); (p.state_mut)(s).preview = None }
        Key::End => { select(s, p, last); (p.state_mut)(s).preview = None }
        // `navigateDown` and `navigateUp` (644-668): from the previewed item, unless it is the last
        // item (Down) or the first (Up).
        Key::Down => {
            let from = match st.preview { Some(h) if h < last => { (p.state_mut)(s).preview = None; h } _ => st.selected };
            select(s, p, (from + 1).min(last));
        }
        Key::Up => {
            let from = match st.preview { Some(h) if h > 0 => { (p.state_mut)(s).preview = None; h } _ => st.selected };
            select(s, p, from.saturating_sub(1));
        }
        // `commitSelectionFromHoverOrMapped` (716-728), then the list closes.
        Key::Enter => {
            select(s, p, st.preview.unwrap_or(st.selected));
            let st = (p.state_mut)(s);
            st.preview = None;
            st.open = false;
        }
        _ => return false,
    }
    true
}

/// The base combo box's behaviour for this list: its open state, the list's keys first, and no
/// Down and Up of its own.
fn ops<S: super::HasIx, A: StateRef<S>, M: StateMut<S>>(p: &ListComboBoxProps<S, A, M>, g: Geometry) -> Ops<S> {
    let (state, state_mut, keys) = (p.state, p.state_mut, p.clone());
    Ops {
        open: Rc::new(move |s: &S| state(s).open),
        // Opening or closing ends the preview (`PopupManager.onPopupVisibleChange`, 684-692).
        set_open: Rc::new(move |s: &mut S, open| { let st = state_mut(s); st.open = open; st.preview = None }),
        preview_key: Some(Rc::new(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| list_key(s, &keys, g, k, tx))),
        on_arrow_down: Rc::new(|_: &mut S| {}),
        on_arrow_up: Rc::new(|_: &mut S| {}),
    }
}

/// The field, showing the selected item.
pub fn list_combo_box<S: HasIx + 'static, A: StateRef<S>, M: StateMut<S>>(s: &S, t: &Theme, icons: Option<&Icons>, scale: f32, p: ListComboBoxProps<S, A, M>) -> El {
    let label = p.items.get((p.state)(s).selected).unwrap_or("");
    combo_box::field(s, t, icons, scale, &p.key, p.enabled, label, ops(&p, Geometry::of(t, &p)))
}

/// Item `i` of the open list: a `SimpleListItem`, drawn selected when it's previewed or, with no
/// item previewed, selected.
fn item<S: super::HasIx, A: StateRef<S>, M: StateMut<S>>(t: &Theme, p: &ListComboBoxProps<S, A, M>, st: &ListComboState, i: usize) -> El {
    let label = p.items.get(i).unwrap_or("").to_owned();
    let shown = st.preview == Some(i) || (st.preview.is_none() && st.selected == i);
    // An item has no role, as Jewel's has none: the press lies on a layer over it that
    // accessibility doesn't see, since a pressable element reads as a button (as in
    // `selectable_list`). The press selects the item, as Jewel's list does on the press,
    // and the release on it closes the list, as the popup's click does.
    let (pressed, state_mut) = (p.clone(), p.state_mut);
    let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .on_drag(move |s: &mut S, d, tx| {
            super::interaction::note_press(s, d.phase);
            tx.instant();
            match d.phase {
                rune::Phase::Down => select(s, &pressed, i),
                rune::Phase::Up if d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h => {
                    let st = state_mut(s);
                    st.preview = None;
                    st.open = false;
                }
                _ => {}
            }
        });
    el().key(format!("{}_{i}", p.popup_key)).label(label.clone()).role("group").w_full()
        .child(simple_list_item(t, &label, shown, true))
        .child(press)
        // Jewel previews on a pointer move over the item (`onMove`), not on its entry: an
        // item that scrolls under a still pointer isn't previewed.
        .on_pointer_move(move |s: &mut S, _| {
            let st = state_mut(s);
            if st.preview != Some(i) { st.preview = Some(i) }
        })
}

/// The list's popup, while the list is open: each item a `SimpleListItem`, the previewed item or,
/// without one, the selected item drawn selected. Attach it at the window root.
pub fn list_combo_box_popup<S: HasIx + 'static, A: StateRef<S>, M: StateMut<S>>(s: &S, cx: &Cx<S>, t: &Theme, p: ListComboBoxProps<S, A, M>) -> El {
    let st = (p.state)(s).clone();
    let m = &t.combo_box.metrics;
    let pad = &m.popup_content_padding;
    let row_height = t.global_metrics.row_height;
    let rows = p.items.len().min(m.max_popup_row_count.max(0) as usize);
    let height = row_height * rows as f32 + pad.top + pad.bottom;
    let width = cx.layout(&p.key).map(|r| r[2]);
    let list_props = p.clone();
    let content = move || {
        let p = &list_props;
        // The list, the element `scroll_to_y` targets inside the viewport it scrolls in, keyed from
        // the popup's key (#494), where Jewel tags every combo box's list the same.
        let list = col().key(super::derived_keys::combo_box_list(&p.popup_key)).w_full().pl(pad.start).pt(pad.top).pr(pad.end).pb(pad.bottom)
            .children((0..p.items.len()).map(|i| item(t, p, &st, i)));
        if p.items.len() <= rows { return list }
        // A longer list scrolls in a viewport with no key and no role, as the selectable list's:
        // Rune exposes it as a scroll view that clips, so the rows' bounds in the accessibility tree
        // follow the scroll (#217). Every row is built, while Jewel's lazy list composes only those
        // that show: a row out of view is an empty rect in Rune's tree and absent from Jewel's.
        let scroll = st.scroll.clone();
        col().w_full().h(height).scroll(rune::ScrollSpec { stick_bottom: false }).a11y_clip()
            .on_scroll_offset(move |at| scroll.set(at.offset[1]))
            .child(list)
    };
    combo_box::popup(cx, t, &p.key, &p.popup_key, &ops(&p, Geometry::of(t, &p)), width, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{Ix, Theme};
    use rune::{Env, Mods, Runtime, el};

    #[derive(Default)]
    struct St { ix: Ix, days: ListComboState, many: ListComboState }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    const DAYS: ListComboBoxProps<St> = ListComboBoxProps::new("days", "days_popup", true,
        &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"], |s| &s.days, |s| &mut s.days);
    const MANY: ListComboBoxProps<St> = ListComboBoxProps::new("many", "many_popup", true,
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"], |s| &s.many, |s| &mut s.many);

    /// The days near the top of a 320x480 window, a list of twelve items below it.
    fn view(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let mut root = col().w_full().h_full().padding(16.0).gap(16.0).role("none").on_press(|_: &mut St| {}).preserve_focus_on_press(true)
            .child(list_combo_box(s, t, None, 2.0, DAYS).w(160.0))
            .child(el().h(200.0))
            .child(list_combo_box(s, t, None, 2.0, MANY).w(160.0));
        if s.days.open { root = root.child(list_combo_box_popup(s, cx, t, DAYS)) }
        if s.many.open { root = root.child(list_combo_box_popup(s, cx, t, MANY)) }
        root
    }

    fn runtime() -> Runtime<St> {
        let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (320.0, 480.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn click(rt: &mut Runtime<St>, k: &str) {
        let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
    }
    fn key(rt: &mut Runtime<St>, k: Key) { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); }
    fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no element {k}")).rect
    }

    /// The field shows the selected item; Down opens the list without changing it, as the base
    /// combo box's field does.
    #[test]
    fn down_opens_the_list_and_the_field_shows_the_selection() {
        let mut rt = runtime();
        rt.update(|s, _| s.days.selected = 2);
        settle(&mut rt);
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Down);
        assert_eq!((rt.state.days.open, rt.state.days.selected), (true, 2));
        let field = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("days")).unwrap();
        assert_eq!(field.label.as_deref(), Some("Wednesday"));
    }

    /// While the list is open: Down and Up move the selection and stop at the ends, Home and End go
    /// to the ends, and Enter closes the list keeping the selection.
    #[test]
    fn the_open_list_takes_down_up_home_end_and_enter() {
        let mut rt = runtime();
        click(&mut rt, "days");
        for (k, want) in [(Key::Down, 1), (Key::Down, 2), (Key::Up, 1), (Key::Up, 0), (Key::Up, 0), (Key::End, 4), (Key::Down, 4), (Key::Home, 0)] {
            key(&mut rt, k.clone());
            assert_eq!(rt.state.days.selected, want, "after {k:?}");
            assert!(rt.state.days.open);
        }
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!((rt.state.days.open, rt.state.days.selected), (false, 1));
    }

    /// The pointer over an item previews it: it is drawn selected and the selection isn't. Down
    /// then moves from the previewed item, and Enter commits the previewed one.
    #[test]
    fn the_pointer_previews_an_item_and_the_keys_start_from_it() {
        let mut rt = runtime();
        click(&mut rt, "days");
        let (x, y) = rt.find("days_popup_3").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!((rt.state.days.preview, rt.state.days.selected), (Some(3), 0));
        key(&mut rt, Key::Down);
        assert_eq!((rt.state.days.preview, rt.state.days.selected), (None, 4));
        let (x, y) = rt.find("days_popup_1").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        key(&mut rt, Key::Enter);
        assert_eq!((rt.state.days.open, rt.state.days.selected, rt.state.days.preview), (false, 1, None));
    }

    /// A click on an item selects it and closes the list; the field keeps the focus.
    #[test]
    fn a_click_on_an_item_selects_it_and_closes_the_list() {
        let mut rt = runtime();
        click(&mut rt, "days");
        click(&mut rt, "days_popup_2");
        assert_eq!((rt.state.days.open, rt.state.days.selected), (false, 2));
        assert_eq!(rt.state.ix.focused.as_deref(), Some("days"));
    }

    /// With the list scrolling, a key scrolls the selected row into view as Jewel does: End puts the
    /// last row's bottom at the viewport's bottom (twelve rows, 8 points of padding above them, a
    /// 256-point viewport: 8 + 12 × 24 - 256 = 40), Up to a row already shown whole doesn't scroll,
    /// and Home goes back to the top.
    #[test]
    fn a_key_scrolls_the_selected_row_into_view() {
        let mut rt = runtime();
        click(&mut rt, "many");
        key(&mut rt, Key::End);
        assert_eq!((rt.state.many.selected, rt.state.many.scroll.get()), (11, 40.0));
        let (popup, last) = (rect(&rt, "many_popup"), rect(&rt, "many_popup_11"));
        assert_eq!(last[1] + last[3], popup[1] + popup[3], "the last row ends at the viewport's end, the popup's");
        key(&mut rt, Key::Up);
        assert_eq!((rt.state.many.selected, rt.state.many.scroll.get()), (10, 40.0));
        key(&mut rt, Key::Home);
        assert_eq!((rt.state.many.selected, rt.state.many.scroll.get()), (0, 0.0));
    }

    /// The list is as tall as its items, up to ten rows of 24 points plus 8 points above and below;
    /// a longer list scrolls inside that.
    #[test]
    fn the_list_is_at_most_ten_rows_tall() {
        let mut rt = runtime();
        click(&mut rt, "days");
        assert_eq!(rect(&rt, "days_popup")[3], 5.0 * 24.0 + 16.0, "five rows and the padding; the border is drawn inside");
        key(&mut rt, Key::Escape);
        click(&mut rt, "many");
        assert_eq!(rect(&rt, "many_popup")[3], 10.0 * 24.0 + 16.0);
    }

    #[derive(Default)]
    struct Rows { ix: Ix, combos: [ListComboState; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const COLUMNS: &[&str] = &["Text", "Number", "Date"];

    /// List combo boxes built from rows, each reaching its state through closures that capture its
    /// row's index (#442): a combo box opens and picks in its own row's state only.
    #[test]
    fn accessors_capture_their_row() {
        fn props(row: usize) -> ListComboBoxProps<Rows, impl Fn(&Rows) -> &ListComboState + Copy, impl Fn(&mut Rows) -> &mut ListComboState + Copy> {
            const KEYS: [(&str, &str); 2] = [("col_0", "col_0_popup"), ("col_1", "col_1_popup")];
            ListComboBoxProps::new(KEYS[row].0, KEYS[row].1, true, COLUMNS, move |s: &Rows| &s.combos[row], move |s: &mut Rows| &mut s.combos[row])
        }
        fn rows_view(s: &Rows, cx: &mut rune::Cx<Rows>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).gap(16.0).role("none").on_press(|_: &mut Rows| {}).preserve_focus_on_press(true);
            for row in 0..2 { root = root.child(list_combo_box(s, t, None, 2.0, props(row)).w(160.0)) }
            for row in 0..2 { if s.combos[row].open { root = root.child(list_combo_box_popup(s, cx, t, props(row))) } }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (320.0, 320.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        for k in ["col_1", "col_1_popup_2"] {
            let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        }
        let [a, b] = &rt.state.combos;
        assert_eq!((a.open, a.selected, b.open, b.selected), (false, 0, false, 2));
    }

    /// List combo boxes built from the app's data (#584): each keyed from its document's id at run
    /// time, with items that are the document's own labels, owned at run time. A press on a field
    /// opens its list, a press on an item picks it, and the field shows the label picked.
    #[test]
    fn keys_and_items_built_at_run_time() {
        struct Doc { id: u32, columns: Vec<String> }
        #[derive(Default)]
        struct Docs { ix: crate::ruwel::Ix, docs: Vec<Doc>, combos: Vec<ListComboState> }
        impl HasIx for Docs {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn props(s: &Docs, row: usize) -> ListComboBoxProps<Docs, impl Fn(&Docs) -> &ListComboState + Copy + use<>, impl Fn(&mut Docs) -> &mut ListComboState + Copy + use<>> {
            let d = &s.docs[row];
            ListComboBoxProps::keyed(format!("doc{}_column", d.id), format!("doc{}_columns", d.id), true, d.columns.iter().cloned().collect(),
                move |s: &Docs| &s.combos[row], move |s: &mut Docs| &mut s.combos[row])
        }
        fn docs_view(s: &Docs, cx: &mut rune::Cx<Docs>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).gap(16.0).role("none").on_press(|_: &mut Docs| {}).preserve_focus_on_press(true);
            for row in 0..s.docs.len() { root = root.child(list_combo_box(s, t, None, 2.0, props(s, row)).w(160.0)) }
            for row in 0..s.docs.len() { if s.combos[row].open { root = root.child(list_combo_box_popup(s, cx, t, props(s, row))) } }
            root
        }
        let columns = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let docs = vec![Doc { id: 4, columns: columns(&["Name", "Size"]) }, Doc { id: 8, columns: columns(&["Title", "Author", "Year"]) }];
        let s = Docs { combos: vec![ListComboState::default(), ListComboState::default()], docs, ..Default::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, docs_view, (320.0, 320.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        for k in ["doc8_column", "doc8_columns_2"] {
            let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        }
        let [a, b] = &rt.state.combos[..] else { unreachable!() };
        assert_eq!((a.open, a.selected, b.open, b.selected), (false, 0, false, 2));
        let field = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("doc8_column")).expect("the field");
        assert_eq!(field.label.as_deref(), Some("Year"));
    }
}
