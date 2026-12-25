//! Text areas: Ruwel's `TextArea` in a light block and a dark block, the same layout and keys as the
//! Jewel oracle's `TextAreasFixture.kt`. Each block has three 104 by 64 point areas: one with two
//! lines of text, an empty one with a placeholder, and one with the error outline (#444). Below
//! them, a light area of the same size holds eight lines, more than fit, and scrolls with macOS's
//! always visible scrollbar (#452). Beside it, one holds a word that is too long for its line (#851). Scenarios: `scenarios/text_areas/`.
use super::Spec;
use rune::{Cx, El, TextEdit, col, row};
use ruwel::text_field::{Outline, TextArea};
use ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, ScrollKeys, Scrolls, Theme};
use serde_json::{Map, Value};

/// The areas of one block, in order: key, initial text, placeholder, outline.
const AREAS: [(&str, &str, &str, Outline); 3] = [
    ("area_text", "First line\nSecond", "", Outline::None),
    ("area_empty", "", "Notes", Outline::None),
    ("area_error", "Too short", "", Outline::Error),
];
const SIZE: (f32, f32) = (104.0, 64.0);
/// Each area's keys, as [`AREAS`] names them: the light block's, then the dark block's. An area's
/// scrollable content and scrollbar are keyed after it.
const KEYS: [ScrollKeys; 6] = [
    ScrollKeys { container: ruwel::UiKey::lit("area_text"), content: ruwel::UiKey::lit("area_text_content"), scrollbar: ruwel::UiKey::lit("area_text_scrollbar") },
    ScrollKeys { container: ruwel::UiKey::lit("area_empty"), content: ruwel::UiKey::lit("area_empty_content"), scrollbar: ruwel::UiKey::lit("area_empty_scrollbar") },
    ScrollKeys { container: ruwel::UiKey::lit("area_error"), content: ruwel::UiKey::lit("area_error_content"), scrollbar: ruwel::UiKey::lit("area_error_scrollbar") },
    ScrollKeys { container: ruwel::UiKey::lit("dark_area_text"), content: ruwel::UiKey::lit("dark_area_text_content"), scrollbar: ruwel::UiKey::lit("dark_area_text_scrollbar") },
    ScrollKeys { container: ruwel::UiKey::lit("dark_area_empty"), content: ruwel::UiKey::lit("dark_area_empty_content"), scrollbar: ruwel::UiKey::lit("dark_area_empty_scrollbar") },
    ScrollKeys { container: ruwel::UiKey::lit("dark_area_error"), content: ruwel::UiKey::lit("dark_area_error_content"), scrollbar: ruwel::UiKey::lit("dark_area_error_scrollbar") },
];
/// The area with more lines than fit, and its text.
const LONG: ScrollKeys = ScrollKeys { container: ruwel::UiKey::lit("area_long"), content: ruwel::UiKey::lit("area_long_content"), scrollbar: ruwel::UiKey::lit("area_long_scrollbar") };
const LONG_TEXT: &str = "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6\nLine 7\nLine 8";

/// The area with a word that is too long for its line, and that word.
const WORD: ScrollKeys = ScrollKeys { container: ruwel::UiKey::lit("area_word"), content: ruwel::UiKey::lit("area_word_content"), scrollbar: ruwel::UiKey::lit("area_word_scrollbar") };
const WORD_TEXT: &str = "Internationalization";

pub struct State {
    pub ix: Ix,
    /// The light block's areas, then the dark block's, in the order of [`AREAS`].
    pub edits: Vec<TextEdit>,
    pub long: TextEdit,
    pub word: TextEdit,
    pub scrolls: Scrolls,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), edits: (0..2).flat_map(|_| AREAS.iter().map(|a| TextEdit::new(a.1))).collect(),
                long: TextEdit::new(LONG_TEXT), word: TextEdit::new(WORD_TEXT), scrolls: Scrolls::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn key(dark: bool, name: &str) -> String { if dark { format!("dark_{name}") } else { name.to_owned() } }

fn block(s: &State, cx: &Cx<State>, dark: bool) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let base = if dark { AREAS.len() } else { 0 };
    let mut r = row().w_full().h(88.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start();
    for (i, (_, _, placeholder, outline)) in AREAS.iter().enumerate() {
        let n = base + i;
        let area = TextArea::new(KEYS[n].clone()).placeholder(*placeholder).outline(*outline)
            .on_edit(move |s: &mut State| &mut s.edits[n]).view(s, cx, t, &s.edits[n]);
        r = r.child(area.w(SIZE.0).min_w(SIZE.0).h(SIZE.1));
    }
    r
}

/// The light row with the long area, which scrolls with macOS's always visible scrollbar, as the
/// oracle's sets `scrollbarStyle` explicitly so the system's setting can't change it.
fn long_row(s: &State, cx: &Cx<State>) -> El {
    let t = &Theme::light();
    let bar = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
    let area = TextArea::new(LONG).scrollbar(bar).on_edit(|s: &mut State| &mut s.long).view(s, cx, t, &s.long);
    let word = TextArea::new(WORD).on_edit(|s: &mut State| &mut s.word).view(s, cx, t, &s.word);
    row().w_full().h(88.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0).items_start()
        .child(area.w(SIZE.0).min_w(SIZE.0).h(SIZE.1)).child(word.w(SIZE.0).min_w(SIZE.0).h(SIZE.1))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // As in the other fixtures with fields: a press on empty space keeps the focus, as in Compose.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, cx, false)).child(block(s, cx, true)).child(long_row(s, cx))
}

impl Spec for State {
    const NAME: &'static str = "text_areas";
    const SIZE: (f32, f32) = (352.0, 264.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for (dark, edits) in [(false, &self.edits[..AREAS.len()]), (true, &self.edits[AREAS.len()..])] {
            for (a, e) in AREAS.iter().zip(edits) {
                into.insert(format!("{}_text", key(dark, a.0)), e.text.clone().into());
            }
        }
        into.insert("area_long_text".into(), self.long.text.clone().into());
        into.insert("area_long_offset".into(), self.scrolls.offset(LONG.container).into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A headless runtime blends a translucent colour as the screen and Jewel do, in sRGB (#446):
    /// the long area's scrollbar thumb, black at 20 %, is #CCCCCC on the area's white. Measured on
    /// the headless oracle (`text_areas/normal.png`, device pixel 216, 400). Linear light gives #E7E7E7.
    #[test]
    fn a_translucent_scrollbar_thumb_has_jewels_colour_headless() {
        use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
        let mut rt = crate::tests::runtime::<State>();
        crate::tests::settle(&mut rt);
        let gpu = Gpu::headless();
        let (w, h) = ((rt.viewport.0 * 2.0) as u32, (rt.viewport.1 * 2.0) as u32);
        // Rune's own defaults, as an app or a test gets them.
        let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
        let target = Offscreen::new(&gpu.device, w, h);
        renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
        renderer.set_spatial_nodes(rt.spatial_nodes());
        renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (w, h));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut enc, &target.view, rt.clear_color());
        target.copy(&mut enc);
        renderer.submit(&gpu.queue, enc);
        let px = target.read(&gpu.device);
        let at = |x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; [px[i], px[i + 1], px[i + 2]] };
        assert_eq!(at(202, 400), [0xFF; 3], "the area's white, beside the thumb");
        assert!(at(216, 400).iter().all(|c| c.abs_diff(0xCC) <= 1), "the thumb is {:02X?}, Jewel's is CC", at(216, 400));
    }
}
