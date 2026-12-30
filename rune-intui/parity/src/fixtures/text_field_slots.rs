//! Text field slots: Ruwel's `TextField` with leading and trailing content, a light block and a dark
//! block, the same layout and keys as the Jewel oracle's `TextFieldSlotsFixture.kt`. Each block has
//! an empty search field with a search icon before its placeholder, a field holding 12 with a "px"
//! unit after it, and the same unit field disabled, whose unit keeps Jewel's text colour (#444). Scenarios: `scenarios/text_field_slots/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col, row};
use ruwel::icons::AllIconsKeys;
use ruwel::text_field::TextField;
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

const WIDTH: f32 = 104.0;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The search field, the unit field and the disabled unit field, light then dark.
    pub edits: [TextEdit; 6],
}
impl Default for State {
    fn default() -> Self {
        let edits = [0, 1].map(|_| [TextEdit::new(""), TextEdit::new("12"), TextEdit::new("12")]).concat().try_into().unwrap();
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edits }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn key(dark: bool, name: &str) -> String { if dark { format!("dark_{name}") } else { name.to_owned() } }

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let n = if dark { 3 } else { 0 };
    // As the oracle's: the icon with 8 points after it, the unit with 8 points before it.
    let search_icon = row().pr(8.0).child(s.icons.icon_key(AllIconsKeys::Actions::Search, dark, 16.0, scale));
    let search = TextField::new(key(dark, "slot_search")).placeholder("Search").leading(search_icon)
        .on_edit(move |s: &mut State| &mut s.edits[n]).view(s, t, &s.edits[n]);
    let units = TextField::new(key(dark, "slot_unit")).trailing_text("px", 8.0)
        .on_edit(move |s: &mut State| &mut s.edits[n + 1]).view(s, t, &s.edits[n + 1]);
    let disabled = TextField::new(key(dark, "slot_unit_disabled")).trailing_text("px", 8.0).enabled(false)
        .on_edit(move |s: &mut State| &mut s.edits[n + 2]).view(s, t, &s.edits[n + 2]);
    row().w_full().h(56.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .child(search.w(WIDTH).min_w(WIDTH)).child(units.w(WIDTH).min_w(WIDTH)).child(disabled.w(WIDTH).min_w(WIDTH))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the other fixtures with fields: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "text_field_slots";
    const SIZE: (f32, f32) = (352.0, 112.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        let names = ["slot_search", "slot_unit", "slot_unit_disabled", "dark_slot_search", "dark_slot_unit", "dark_slot_unit_disabled"];
        for (i, name) in names.iter().enumerate() {
            into.insert(format!("{name}_text"), self.edits[i].text.clone().into());
        }
    }
}
