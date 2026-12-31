//! Combo boxes whose popup has a height limit (#1005), the same layout and keys as the Jewel oracle's
//! `ComboBoxHeightsFixture.kt`: the light one takes the limit of its theme, the dark one the caller's, and the third
//! one's content fits. Scenarios: `scenarios/combo_box_heights/`.
use super::Spec;
use rune::{Cx, El, col, row, text};
use ruwel::{ComboBoxProps, HasIx, Icons, Ix, Theme, combo_box, combo_box_popup, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each list is open: style_limit, fits, caller_limit.
    pub open: [bool; 3],
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; 3] } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const KEYS: [&str; 3] = ["style_limit", "fits", "caller_limit"];
const ROWS: [usize; 3] = [6, 2, 6];

/// The rows of text, keyed `<key>_1` and on.
fn rows(t: &Theme, i: usize) -> El {
    // Each row is as wide as its text, as a Compose `Text` in a `Column` is.
    col().items_start().children((1..=ROWS[i]).map(|n| {
        let label = format!("Row {n}");
        row().key(format!("{}_{n}", KEYS[i])).label(label.clone()).h(24.0).pl(8.0).pr(8.0)
            .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
    }))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let [light, dark] = [Theme::light(), Theme::dark()].map(|mut t| {
        t.combo_box.metrics.max_popup_height = Some(72.0);
        t.touch();
        t
    });
    let theme = |i: usize| if i == 2 { &dark } else { &light };
    let props = |i: usize| {
        let p = ComboBoxProps::keyed(KEYS[i], format!("{}_popup", KEYS[i]), true, move |s: &State| s.open[i], move |s: &mut State, o| s.open[i] = o, |_: &mut State| {}, |_: &mut State| {});
        if i == 2 { p.with_max_popup_height(96.0) } else { p }
    };
    let field = |i: usize| combo_box(s, theme(i), Some(&s.icons), scale, props(i), KEYS[i]).w(120.0);
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    let mut root = track_window_activation::<State>(root)
        .child(row().w_full().h(150.0).fill(light.global_colors.panel_background).padding(16.0).gap(8.0).child(field(0)).child(field(1)))
        .child(col().w_full().grow(1.0).fill(dark.global_colors.panel_background).padding(16.0).child(field(2)));
    for i in (0..3).filter(|i| s.open[*i]) {
        root = root.child(combo_box_popup(s, cx, theme(i), props(i), || rows(theme(i), i)));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "combo_box_heights";
    const SIZE: (f32, f32) = (288.0, 300.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (key, open) in KEYS.iter().zip(self.open) { into.insert(format!("{key}_open"), open.into()); }
    }
}
