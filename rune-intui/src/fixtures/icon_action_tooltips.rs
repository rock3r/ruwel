//! Icon action tooltips: Ruwel's icon action buttons with a tooltip (#280, step 3), the same layout
//! and keys as the Jewel oracle's `IconActionTooltipsFixture.kt`. Each button is in a tooltip area,
//! and its tooltip opens 16 pt below the pointer, as Jewel's overloads with a `tooltip` place it
//! ([`ruwel::icon_action_tooltip_placement`]). The window is active and tracks activation, as in the
//! icon action buttons fixture. The fixture is timed (#282). Scenarios: `scenarios/icon_action_tooltips/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::icons::AllIconsKeys;
use ruwel::theme::FixedCursorPoint;
use ruwel::{HasIx, Icons, Ix, Theme, TooltipState, icon_action_button, icon_action_tooltip_placement, selectable_icon_action_button,
            toggleable_icon_action_button, tooltip_area, tooltip_popup, tooltip_text};
use serde_json::{Map, Value};
use std::sync::Arc;

/// One tooltip area's state per button: light Settings, list and Run, then the dark ones.
const BUTTONS: usize = 6;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    pub tips: [TooltipState; BUTTONS],
    pub clicks: u32,
    pub selected: bool,
    pub dark_selected: bool,
    pub on: bool,
    pub dark_on: bool,
    /// The tooltips' next deadline, in ms, for the poll to wake at.
    next_ms: Option<f64>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::tracking_activation(), icons: Icons::new(Arc::new(|| {})).blocking(), tips: Default::default(), clicks: 0,
                selected: false, dark_selected: false, on: false, dark_on: false, next_ms: None }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Each button's key and its tooltip's text, in the order of [`State::tips`].
const KEYS: [(&str, &str); BUTTONS] = [("iat_settings", "Settings"), ("iat_list", "Show as list"), ("iat_run", "Run"),
                                       ("dark_iat_settings", "Settings"), ("dark_iat_list", "Show as list"), ("dark_iat_run", "Run")];
/// The keys of each tooltip's popup and of its text, in the same order.
const TIPS: [(&str, &str); BUTTONS] = [("iat_settings_tip", "iat_settings_text"), ("iat_list_tip", "iat_list_text"), ("iat_run_tip", "iat_run_text"),
                                       ("dark_iat_settings_tip", "dark_iat_settings_text"), ("dark_iat_list_tip", "dark_iat_list_text"),
                                       ("dark_iat_run_tip", "dark_iat_run_text")];
/// The state of each tooltip area, in the same order.
const TIP_STATE: [fn(&mut State) -> &mut TooltipState; BUTTONS] =
    [|s| &mut s.tips[0], |s| &mut s.tips[1], |s| &mut s.tips[2], |s| &mut s.tips[3], |s| &mut s.tips[4], |s| &mut s.tips[5]];

fn theme(i: usize) -> Theme { if i < 3 { Theme::light() } else { Theme::dark() } }

fn half(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let (base, icons) = (if dark { 3 } else { 0 }, &s.icons);
    let (selected, on) = if dark { (s.dark_selected, s.dark_on) } else { (s.selected, s.on) };
    let settings = icon_action_button(s, t, icons, scale, KEYS[base].0, "Settings", AllIconsKeys::General::Settings, true, |s: &mut State| s.clicks += 1);
    let list = selectable_icon_action_button(s, t, icons, scale, KEYS[base + 1].0, "Show as list", AllIconsKeys::Actions::ListFiles, selected, true,
        if dark { |s: &mut State| s.dark_selected = !s.dark_selected } else { |s: &mut State| s.selected = !s.selected });
    let run = toggleable_icon_action_button(s, t, icons, scale, KEYS[base + 2].0, "Run", AllIconsKeys::Actions::Execute, on, true,
        if dark { |s: &mut State| s.dark_on = !s.dark_on } else { |s: &mut State| s.on = !s.on });
    let buttons = [settings, list, run].into_iter().enumerate().map(|(i, b)| tooltip_area(&t.tooltip, TIP_STATE[base + i], b));
    col().w_full().grow(1.0).fill(t.global_colors.panel_background).child(row().padding(12.0).gap(8.0).children(buttons))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let mut root = col().w_full().h_full().child(half(s, false, scale)).child(half(s, true, scale));
    let placement: FixedCursorPoint = icon_action_tooltip_placement();
    for i in 0..BUTTONS {
        let t = theme(i);
        let ((key, text), (tip, text_key)) = (KEYS[i], TIPS[i]);
        // Keyed as the oracle's test tag on Jewel's Text, named by its text as Compose names it.
        if let Some(p) = tooltip_popup(s, cx, &t.tooltip, &placement, key, tip, &s.tips[i],
            || row().shrink().key(text_key).label(text).child(tooltip_text(&t, &t.tooltip, scale, text))) {
            root = root.child(p);
        }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "icon_action_tooltips";
    const SIZE: (f32, f32) = (240.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        let (clock, presses) = (clock_ms / 1000.0, self.ix.presses);
        let mut changed = false;
        let mut next: Option<f64> = None;
        for i in 0..BUTTONS {
            let (c, n) = self.tips[i].poll(&theme(i).tooltip, clock, presses);
            changed |= c;
            next = match (next, n) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        }
        self.next_ms = next.map(|t| t * 1000.0);
        changed
    }
    fn next_tick_ms(&self) -> Option<f64> { self.next_ms }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks".into(), self.clicks.into());
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
        into.insert("on".into(), self.on.into());
        into.insert("dark_on".into(), self.dark_on.into());
    }
}
