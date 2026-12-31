//! Theme switch: one window whose theme changes while it is open (#21), from light to light with a
//! light header, to dark, and back to light. The same layout and keys as the Jewel oracle's
//! `ThemeSwitchFixture.kt`. Scenarios: `scenarios/theme_switch/`.

use super::Spec;
use rune::{Cx, El, TextEdit, col, row, text};
use ruwel::text_field::TextField;
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, checkbox, chip, external_link, horizontal_progress_bar, radio, slider, title_bar, track_window_activation};
use serde_json::{Map, Value};
use std::sync::Arc;

const THEMES: [&str; 3] = ["light", "light_header", "dark"];

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The place of the window's theme in [`THEMES`].
    pub theme: usize,
    pub field: TextEdit,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), theme: 0, field: TextEdit::new("Notes") } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &match THEMES[s.theme] { "dark" => Theme::dark(), "light_header" => Theme::light_with_light_header(), _ => Theme::light() };
    let scale = cx.env().scale;
    let bar = title_bar(t, "ts_title_bar", s.ix.window_active, None, |tb| {
        row().w_full().h_full().center()
            .child(row().key("ts_title").label("Ruwel").child(text("Ruwel").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(tb.content)))
    });
    // As in the buttons fixture: a press on empty space keeps the focus.
    let root = col().w_full().h_full().fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true);
    track_window_activation::<State>(root).child(bar).child(col().w_full().padding(12.0).gap(12.0)
        .child(row().gap(8.0)
            .child(button(s, t, "ts_next", "Next theme", ButtonKind::Outlined, true, |s| s.theme = (s.theme + 1) % THEMES.len()))
            .child(button(s, t, "ts_ok", "OK", ButtonKind::Default, true, |_| {}))
            .child(button(s, t, "ts_off", "Off", ButtonKind::Default, false, |_| {})))
        .child(row().gap(16.0).center_y()
            .child(checkbox(s, t, &s.icons, scale, "ts_check", "Checked", true, true, |_| {}))
            .child(radio(s, t, &s.icons, scale, "ts_radio", "Selected", true, true, |_| {}))
            .child(external_link(s, t, &s.icons, scale, "ts_link", "Docs", true, |_| {})))
        .child(row().gap(16.0).center_y()
            .child(slider(s, t, "ts_slider", "Volume", 0.5, (0.0, 1.0), 0, true, |_, _| {}, |_| {}).w(160.0))
            .child(horizontal_progress_bar(t, 0.3).w(120.0).key("ts_progress")))
        .child(row().gap(16.0).center_y()
            .child(TextField::new("ts_field").on_edit(|s: &mut State| &mut s.field).view(s, t, &s.field).w(160.0).min_w(160.0))
            .child(chip(s, cx, t, "ts_chip", "Default", false, true, |_| {}))))
}

impl Spec for State {
    const NAME: &'static str = "theme_switch";
    const SIZE: (f32, f32) = (400.0, 240.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("theme".into(), THEMES[self.theme].into()); }
}
