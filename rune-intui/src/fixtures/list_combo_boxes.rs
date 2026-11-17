//! List combo boxes (#237): Ruwel's `list_combo_box`, the same layout and keys as the Jewel
//! oracle's `ListComboBoxesFixture.kt`. A light block with an enabled and a disabled list combo box,
//! and a dark block with one near the window's bottom. Only the light list opens in the scenarios:
//! its twelve months, more than its popup's ten rows, scroll, and its items are keyed
//! `lcb_days_popup_<index>`, as the oracle derives them. Scenarios:
//! `scenarios/list_combo_boxes/`.
use super::Spec;
use rune::{Cx, El, col, el, row};
use ruwel::{HasIx, Icons, Ix, ListComboBoxProps, ListComboState, Theme, list_combo_box, list_combo_box_popup, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Each list combo box's state: lcb_days, lcb_off, dark_lcb_days.
    pub lists: [ListComboState; 3],
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), lists: Default::default() } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const DAYS: &[&str] = &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"];
/// The light list's items: more than its popup's ten rows, so it scrolls.
const MONTHS: &[&str] = &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

const LIGHT: ListComboBoxProps<State> = ListComboBoxProps { key: "lcb_days", popup_key: "lcb_days_popup", enabled: true, items: MONTHS,
    state: |s| &s.lists[0], state_mut: |s| &mut s.lists[0] };
const OFF: ListComboBoxProps<State> = ListComboBoxProps { key: "lcb_off", popup_key: "lcb_off_popup", enabled: false, items: DAYS,
    state: |s| &s.lists[1], state_mut: |s| &mut s.lists[1] };
const DARK: ListComboBoxProps<State> = ListComboBoxProps { key: "dark_lcb_days", popup_key: "dark_lcb_days_popup", enabled: true, items: DAYS,
    state: |s| &s.lists[2], state_mut: |s| &mut s.lists[2] };

/// The list combo boxes, each with its theme and width, in the order of `State::lists`.
const LISTS: [(ListComboBoxProps<State>, bool, f32); 3] = [(LIGHT, false, 120.0), (OFF, false, 80.0), (DARK, true, 120.0)];

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let (light, dark) = (Theme::light(), Theme::dark());
    let field = |i: usize| {
        let (p, is_dark, w) = LISTS[i];
        list_combo_box(s, if is_dark { &dark } else { &light }, Some(&s.icons), scale, p).w(w)
    };
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root)
        .child(row().w_full().h(160.0).fill(light.global_colors.panel_background).padding(16.0).gap(8.0).child(field(0)).child(field(1)))
        .child(col().w_full().grow(1.0).fill(dark.global_colors.panel_background).padding(16.0)
            .child(el().grow(1.0)).child(field(2)));
    for (i, (p, is_dark, _)) in LISTS.into_iter().enumerate() {
        if !s.lists[i].open || !p.enabled { continue }
        root = root.child(list_combo_box_popup(s, cx, if is_dark { &dark } else { &light }, p));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "list_combo_boxes";
    const SIZE: (f32, f32) = (240.0, 320.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (i, (p, ..)) in LISTS.iter().enumerate() {
            into.insert(format!("{}_selected", p.key), self.lists[i].selected.into());
            into.insert(format!("{}_open", p.key), self.lists[i].open.into());
        }
    }
}
