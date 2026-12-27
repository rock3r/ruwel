//! Search text fields: Ruwel's `SearchTextField` in its states, a light block and a dark block, the
//! same layout and keys as the Jewel oracle's `SearchTextFieldsFixture.kt` (#537). Each block has two
//! rows of three 160 pt fields: an empty field with the "Search" placeholder, a field with text and
//! its clear button, and a field with a search history, which shows the history button; then a field
//! in the error style, a disabled field and a decorated field. Escape doesn't clear a field, only the
//! clear button does, as in Jewel. No step opens the history (#389).
//! Scenarios: `scenarios/search_text_fields/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col, row};
use ruwel::search_text_field::{SearchKeys, SearchTextField};
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

/// One block's fields, in order: keys, initial text, history, error, enabled, decorated. The
/// buttons' keys are derived from the field's (`ruwel::derived_keys`), which the parity harness
/// reads as Jewel's tags (#494).
const fn keys(field: &'static str, clear: &'static str, history: &'static str) -> SearchKeys { SearchKeys { field, clear, history } }
type Field = (SearchKeys, &'static str, bool, bool, bool, bool);
const FIELDS: [[Field; 6]; 2] = [
    [
        (keys("search_empty", "search_empty.clear", "search_empty.search_history"), "", false, false, true, false),
        (keys("search_text", "search_text.clear", "search_text.search_history"), "Query", false, false, true, false),
        (keys("search_history", "search_history.clear", "search_history.search_history"), "", true, false, true, false),
        (keys("search_error", "search_error.clear", "search_error.search_history"), "Missing", false, true, true, false),
        (keys("search_disabled", "search_disabled.clear", "search_disabled.search_history"), "Disabled", false, false, false, false),
        (keys("search_decorated", "search_decorated.clear", "search_decorated.search_history"), "Boxed", false, false, true, true),
    ],
    [
        (keys("dark_search_empty", "dark_search_empty.clear", "dark_search_empty.search_history"), "", false, false, true, false),
        (keys("dark_search_text", "dark_search_text.clear", "dark_search_text.search_history"), "Query", false, false, true, false),
        (keys("dark_search_history", "dark_search_history.clear", "dark_search_history.search_history"), "", true, false, true, false),
        (keys("dark_search_error", "dark_search_error.clear", "dark_search_error.search_history"), "Missing", false, true, true, false),
        (keys("dark_search_disabled", "dark_search_disabled.clear", "dark_search_disabled.search_history"), "Disabled", false, false, false, false),
        (keys("dark_search_decorated", "dark_search_decorated.clear", "dark_search_decorated.search_history"), "Boxed", false, false, true, true),
    ],
];
const WIDTH: f32 = 160.0;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// The light block's fields, then the dark block's, in the order of [`FIELDS`].
    pub edits: Vec<TextEdit>,
}
impl Default for State {
    fn default() -> Self {
        let edits = FIELDS.iter().flat_map(|b| b.iter().map(|f| TextEdit::new(f.1))).collect();
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edits }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let b = usize::from(dark);
    let field = |i: usize| {
        let (keys, _, history, error, enabled, decorated) = FIELDS[b][i];
        let n = b * 6 + i;
        SearchTextField::new(keys).history(history).error(error).enabled(enabled).decorated(decorated)
            .on_edit(move |s: &mut State| &mut s.edits[n])
            .view(s, t, &s.icons, scale, &s.edits[n]).w(WIDTH)
    };
    // The rows align their fields to the top, as the oracle's Rows do.
    let line = |from: usize| row().gap(8.0).items_start().child(field(from)).child(field(from + 1)).child(field(from + 2));
    col().w_full().h(88.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).child(line(0)).child(line(3))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the other fixtures with fields: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "search_text_fields";
    const SIZE: (f32, f32) = (536.0, 176.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (f, e) in FIELDS.iter().flatten().zip(&self.edits) {
            into.insert(format!("{}_text", f.0.field), e.text.clone().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::play;

    /// A click on a field's Clear button empties the field, which hides the button: nothing has the
    /// focus after, as Jewel's oracle measures (`focused` is null). Rune would hand the focus to a
    /// neighbour of the button that left; Ruwel's runtimes turn that off
    /// (`Runtime::set_focus_fallback`, rune-focus-fallback.patch).
    #[test]
    fn a_clear_button_that_goes_leaves_nothing_focused() {
        let path = format!("{}/../../scenarios/search_text_fields/clear_and_escape.json", env!("CARGO_MANIFEST_DIR"));
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (obs, _) = play::<State>(&sc);
        let focused: Vec<Option<&str>> = obs.iter().map(|o| o["focused"].as_str()).collect();
        // Steps 5, 8 and 9 click a Clear button (search_text, dark_search_decorated, search_disabled).
        assert_eq!((focused[4], focused[7], focused[8]), (None, None, None), "{focused:?}");
    }
}
