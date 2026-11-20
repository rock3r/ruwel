use rune::{Color, El, TextEdit, row, text};
use ruwel::{HasIx, Ix, Theme};

pub struct FormState {
    pub ix: Ix,
    pub edit: TextEdit,
    pub error: Option<String>,
}

impl HasIx for FormState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn validated_input_row(s: &FormState, t: &Theme) -> El {
    let st = s.ix.state("host_input_btn", true);
    let hover_border = if st.hovered { 2.0 } else { 0.0 };

    let input_box = row()
        .key("host_input")
        .w(180.0)
        .h(20.0)
        .child(
            rune::el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .border(1.5, rune::color::hex("#C82828").unwrap()),
        )
        .child(text(&s.edit.text).font(t.body()));

    let icon_btn = row()
        .key("host_clear")
        .focusable(true)
        .border(hover_border, t.button.default.colors.border_focused)
        .child(text("x").font(t.body()));

    row().gap(6.0).child(input_box).child(icon_btn)
}
