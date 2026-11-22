//! Segmented controls: Ruwel's segmented control in a light block and a dark block, each with an enabled
//! control of three buttons and a disabled one of two, the same layout and keys as the Jewel oracle's
//! `SegmentedControlsFixture.kt`. Scenarios: `scenarios/segmented_controls/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{HasIx, Ix, Theme, segmented_control};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    /// The selected button of each block's enabled control.
    pub selected: usize,
    pub dark_selected: usize,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const PERIODS: [(&str, &str); 3] = [("seg_day", "Day"), ("seg_week", "Week"), ("seg_month", "Month")];
const DARK_PERIODS: [(&str, &str); 3] = [("dark_seg_day", "Day"), ("dark_seg_week", "Week"), ("dark_seg_month", "Month")];
const SWITCH: [(&str, &str); 2] = [("seg_on", "On"), ("seg_off_off", "Off")];
const DARK_SWITCH: [(&str, &str); 2] = [("dark_seg_on", "On"), ("dark_seg_off_off", "Off")];

/// One theme's block: the enabled control, then the disabled one, which stays on its second button.
fn block(s: &State, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let (key, periods, selected) = if dark { ("dark_seg", &DARK_PERIODS, s.dark_selected) } else { ("seg", &PERIODS, s.selected) };
    let on_select: fn(&mut State, usize) = if dark { |s, i| s.dark_selected = i } else { |s, i| s.selected = i };
    let (off_key, switch) = if dark { ("dark_seg_off", &DARK_SWITCH) } else { ("seg_off", &SWITCH) };
    // The disabled control's labels are built at run time, as an app builds them from its data
    // (#523), so the parity run covers owned labels as well as literals.
    let switch: Vec<(&'static str, String)> = switch.iter().map(|&(k, l)| (k, l.to_string())).collect();
    col().w_full().h(80.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(row().gap(8.0)
            .child(segmented_control(s, t, key, periods, selected, true, on_select))
            .child(segmented_control(s, t, off_key, &switch, 1, false, |_, _| {})))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false)).child(block(s, true))
}

impl Spec for State {
    const NAME: &'static str = "segmented_controls";
    const SIZE: (f32, f32) = (320.0, 160.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("selected".into(), self.selected.into());
        into.insert("dark_selected".into(), self.dark_selected.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};
    use rune::{Key, KeyEvent, Mods};

    fn key(k: Key) -> KeyEvent { KeyEvent { key: k, mods: Mods::default() } }
    fn tap(rt: &mut rune::Runtime<State>, k: Key) { rt.key(key(k.clone())); rt.key_up(key(k)); settle(rt); }

    /// A click on a button selects it on release, as Jewel's selectable buttons do; the control's
    /// middle is its second button.
    #[test]
    fn a_click_selects_the_button_under_the_pointer() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("seg").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!((rt.state.selected, rt.state.dark_selected), (1, 0));
    }

    /// The arrows move the selection when they come up: a held arrow's repeats change nothing, and
    /// the release selects once. At either end, an arrow changes nothing.
    #[test]
    fn the_arrows_select_on_release_and_stop_at_the_ends() {
        let mut rt = runtime::<State>();
        tap(&mut rt, Key::Tab);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("seg"), "Tab reaches the light block's control first");
        rt.key(key(Key::Right)); settle(&mut rt);
        for _ in 0..3 { rt.repeat_key(key(Key::Right)) }
        settle(&mut rt);
        assert_eq!(rt.state.selected, 0, "a held arrow selects nothing yet");
        rt.key_up(key(Key::Right)); settle(&mut rt);
        assert_eq!(rt.state.selected, 1, "the release selects the next button, once");
        tap(&mut rt, Key::Left);
        tap(&mut rt, Key::Left);
        assert_eq!(rt.state.selected, 0, "Left stops at the first button");
        for _ in 0..3 { tap(&mut rt, Key::Right) }
        assert_eq!((rt.state.selected, rt.state.dark_selected, rt.state.ix.focused.as_deref()), (2, 0, Some("seg")),
                   "Right stops at the last button, and the arrows keep focus on the control");
    }

    /// Space and Enter do nothing, as in Jewel, whose control handles only the arrows.
    #[test]
    fn space_and_enter_change_nothing() {
        let mut rt = runtime::<State>();
        tap(&mut rt, Key::Tab);
        tap(&mut rt, Key::Text(" ".into()));
        tap(&mut rt, Key::Enter);
        assert_eq!((rt.state.selected, rt.state.ix.focused.as_deref()), (0, Some("seg")));
    }

    /// A disabled control takes neither clicks nor focus: Tab goes from the light control to the
    /// dark one, past the disabled control between them.
    #[test]
    fn a_disabled_control_takes_no_clicks_or_focus() {
        let mut rt = runtime::<State>();
        let (x, y) = rt.find("seg_off").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert_eq!((rt.state.selected, rt.state.dark_selected), (0, 0));
        tap(&mut rt, Key::Tab);
        tap(&mut rt, Key::Tab);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("dark_seg"));
    }
}
