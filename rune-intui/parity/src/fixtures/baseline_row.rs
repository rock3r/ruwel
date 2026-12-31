//! Baseline row: two rows aligned by first baseline (#556), as the Jewel oracle's
//! `BaselineRowFixture.kt` does with `Modifier.alignByBaseline()`, light theme only, the same layout
//! and keys. The first holds texts of different sizes and a padded box around a text, which takes
//! its text's baseline. The second holds components beside a text, as an app lines up a label with
//! a control: a button, a text field and a link, each giving the baseline of its text. The third holds
//! a checkbox beside a text.
use super::Spec;
use rune::{Cx, El, TextEdit, col, el, row, text};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, checkbox, link, text_field};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub field: TextEdit, pub checked: bool }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), field: TextEdit::new("Value"), checked: false }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    // Each text in a keyed row named by the text, as the oracle tags the text's own node (as in the
    // glyph_offsets fixture); the row takes its text's baseline.
    let label = |key: &'static str, s: &str, style: rune::TextStyle| {
        row().key(key).label(s.to_owned())
            .child(text(s.to_owned()).font(style).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
    };
    let texts = row().gap(8.0).items_baseline()
        .child(label("bl_small", "Small", t.typography.small.to_rune()))
        .child(label("bl_h0", "Title", t.typography.h0_text_style.to_rune()))
        .child(label("bl_regular", "Body", t.body()))
        .child(el().key("bl_box").pt(6.0)
            .child(text("Boxed").font(t.typography.h2_text_style.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color)));
    let controls = row().gap(8.0).items_baseline()
        .child(label("blc_label", "Name", t.body()))
        .child(button(s, t, "blc_button", "Save", ButtonKind::Default, true, |_: &mut State| {}))
        .child(text_field(s, t, "blc_field", &s.field, "", true, |s: &mut State| &mut s.field).w(80.0).min_w(80.0))
        .child(link(s, t, scale, "blc_link", "Help", true, |_: &mut State| {}));
    // A checkbox beside a text: a row takes its baseline from the children that have one, as
    // Compose's does (#570), so the checkbox gives its label's, not its icon's bottom edge.
    let check = row().gap(8.0).items_baseline()
        .child(label("blk_label", "Options", t.body()))
        .child(checkbox(s, t, &s.icons, scale, "blk_check", "Keep", s.checked, true, |s: &mut State| s.checked = !s.checked));
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).gap(12.0).items_start()
        .child(texts).child(controls).child(check)
}

impl Spec for State {
    const NAME: &'static str = "baseline_row";
    const SIZE: (f32, f32) = (440.0, 152.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text beside the checkbox sits on the checkbox label's baseline, where Jewel puts it, 98.5
    /// points down at 2x; it was 105.5 while the row took the icon's bottom edge (#570). Within a
    /// quarter of a point, as beside the button and the field: Compose centres the label on a whole
    /// pixel before it reads the baseline, and Rune moves it there only as it places it.
    #[test]
    fn the_text_beside_a_checkbox_takes_its_label_s_baseline() {
        let mut rt = ruwel::fonts::runtime(State::default(), view, <State as Spec>::SIZE, rune::Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(0.0);
        let top = |k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no {k}")).rect[1];
        let label = top("blk_label");
        assert!((label - 98.5).abs() <= 0.25, "blk_label's top: {label}");
    }
}
