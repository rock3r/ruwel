//! Combo boxes (#205): Ruwel's `combo_box`, the same layout and keys as the Jewel oracle's
//! `ComboBoxesFixture.kt`. A light block with an enabled and a disabled combo box, and a dark block
//! with one whose list opens below it and one near the window's bottom whose list opens above it.
//! Each list holds three keyed rows of text, which take no press, so a click on one closes the list.
//! Each popup is attached at the window root, after everything it covers. Scenarios:
//! `scenarios/combo_boxes/`.
use super::Spec;
use rune::{Cx, El, col, el, row, text};
use ruwel::{ComboBoxProps, HasIx, Icons, Ix, Theme, combo_box, combo_box_popup, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each list is open: combo_top, combo_off, dark_combo_top, dark_combo_low.
    pub open: [bool; 4],
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 4] } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const TOP: ComboBoxProps<State> = ComboBoxProps::new("combo_top", "combo_top_popup", true, |s| s.open[0], |s, o| s.open[0] = o, |_| {}, |_| {});
const OFF: ComboBoxProps<State> = ComboBoxProps::new("combo_off", "combo_off_popup", false, |s| s.open[1], |s, o| s.open[1] = o, |_| {}, |_| {});
const DARK_TOP: ComboBoxProps<State> = ComboBoxProps::new("dark_combo_top", "dark_combo_top_popup", true, |s| s.open[2], |s, o| s.open[2] = o, |_| {}, |_| {});
const DARK_LOW: ComboBoxProps<State> = ComboBoxProps::new("dark_combo_low", "dark_combo_low_popup", true, |s| s.open[3], |s, o| s.open[3] = o, |_| {}, |_| {});

/// The combo boxes, each with its theme and width, in the order of `State::open`.
const COMBOS: [(ComboBoxProps<State>, &str, bool, f32); 4] =
    [(TOP, "Monday", false, 120.0), (OFF, "Off", false, 80.0), (DARK_TOP, "Tuesday", true, 120.0), (DARK_LOW, "Friday", true, 120.0)];

/// A list of three rows of text, keyed `<key>_one`, `<key>_two` and `<key>_three`.
fn rows(t: &Theme, key: &str) -> El {
    let keyed: [(&'static str, &str); 3] = match key {
        "combo_top" => [("combo_top_one", "One"), ("combo_top_two", "Two"), ("combo_top_three", "Three")],
        "dark_combo_top" => [("dark_combo_top_one", "One"), ("dark_combo_top_two", "Two"), ("dark_combo_top_three", "Three")],
        _ => [("dark_combo_low_one", "One"), ("dark_combo_low_two", "Two"), ("dark_combo_low_three", "Three")],
    };
    // Each row is as wide as its text, as a Compose `Text` in a `Column` is.
    col().pt(8.0).pb(8.0).items_start().children(keyed.map(|(k, label)|
        row().key(k).label(label).h(24.0).pl(8.0).pr(8.0).child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let (light, dark) = (Theme::light(), Theme::dark());
    let field = |i: usize| {
        let (p, label, is_dark, w) = COMBOS[i].clone();
        combo_box(s, if is_dark { &dark } else { &light }, Some(&s.icons), scale, p, label).w(w)
    };
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root)
        .child(row().w_full().h(150.0).fill(light.global_colors.panel_background).padding(16.0).gap(8.0).child(field(0)).child(field(1)))
        .child(col().w_full().grow(1.0).fill(dark.global_colors.panel_background).padding(16.0)
            .child(field(2)).child(el().grow(1.0)).child(field(3)));
    for (i, (p, _, is_dark, _)) in COMBOS.into_iter().enumerate() {
        if !s.open[i] || !p.enabled { continue }
        let t = if is_dark { &dark } else { &light };
        let key = p.key.clone();
        root = root.child(combo_box_popup(s, cx, t, p, || rows(t, &key)));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "combo_boxes";
    const SIZE: (f32, f32) = (240.0, 300.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (i, (p, ..)) in COMBOS.iter().enumerate() { into.insert(format!("{}_open", p.key), self.open[i].into()); }
    }
}
