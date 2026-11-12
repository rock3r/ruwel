//! Selectable lists: Ruwel's selectable lists in a light block and a dark block (#207), each with a
//! multiple-selection list of 40 rows, 168 points tall so that 7 rows show, whose rows 5 and 9
//! can't be selected, and a single-selection list of 10 rows, 96 points tall. The same layout and
//! keys as the Jewel oracle's `SelectableListsFixture.kt`. Scenarios: `scenarios/selectable_lists/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::list_selection::SelectionMode;
use ruwel::selectable_list::{ListAccess, ListItem, SelectableList, selectable_lazy_column};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};

/// Each list's tag, row count, rows that can't be selected, mode and height.
const SPECS: [(&str, usize, &[usize], SelectionMode, f32); 2] = [
    ("multi", 40, &[5, 9], SelectionMode::Multiple, 168.0),
    ("single", 10, &[], SelectionMode::Single, 96.0),
];
/// The lists, light then dark, in the order of `State::lists`.
const TAGS: [&str; 4] = ["multi", "single", "dark_multi", "dark_single"];

pub struct State { pub ix: Ix, pub lists: [SelectableList; 4] }
impl Default for State {
    fn default() -> Self {
        let list = |tag: &str, (_, rows, fixed, mode, _): (&str, usize, &[usize], SelectionMode, f32)| {
            let items = (0..rows).map(|i| {
                let item = ListItem::new(format!("{tag}_r{i}"), format!("Row {i}"));
                if fixed.contains(&i) { item.fixed() } else { item }
            }).collect();
            SelectableList::new(items, mode)
        };
        State { ix: Ix::default(), lists: [list(TAGS[0], SPECS[0]), list(TAGS[1], SPECS[1]), list(TAGS[2], SPECS[0]), list(TAGS[3], SPECS[1])] }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const ACCESS: [ListAccess<State>; 4] = [
    ListAccess { get: |s| &s.lists[0], get_mut: |s| &mut s.lists[0] },
    ListAccess { get: |s| &s.lists[1], get_mut: |s| &mut s.lists[1] },
    ListAccess { get: |s| &s.lists[2], get_mut: |s| &mut s.lists[2] },
    ListAccess { get: |s| &s.lists[3], get_mut: |s| &mut s.lists[3] },
];

fn block(s: &State, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let first = if dark { 2 } else { 0 };
    let mut r = row().w_full().h(192.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).items_start();
    for (j, spec) in SPECS.iter().enumerate() {
        r = r.child(col().w(200.0).h(spec.4).child(selectable_lazy_column(s, t, TAGS[first + j], ACCESS[first + j])));
    }
    r
}

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    col().w_full().h_full().child(block(s, false)).child(block(s, true))
}

impl Spec for State {
    const NAME: &'static str = "selectable_lists";
    const SIZE: (f32, f32) = (440.0, 384.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (tag, l) in TAGS.iter().zip(&self.lists) {
            into.insert(format!("{tag}_selected"), l.selected_keys().into());
            into.insert(format!("{tag}_anchor"), l.selection.anchor.map_or(-1, |a| a as i64).into());
            into.insert(format!("{tag}_first"), l.visible.start.into());
        }
    }
}
