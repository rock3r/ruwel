use rune::{El, col, row, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button::button_tx};

pub struct SectionState {
    pub ix: Ix,
    pub advanced_open: bool,
    pub saved_count: u32,
}

impl HasIx for SectionState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn collapsible_section(s: &SectionState, t: &Theme) -> El {
    let header = row()
        .key("adv_toggle")
        .role("button")
        .label("Advanced options")
        .focusable(true)
        .on_press(|s: &mut SectionState, tx: &mut Tx| {
            tx.instant();
            s.advanced_open = !s.advanced_open;
        })
        .child(text("Advanced options").font(t.body()));

    let save = button_tx(s, t, "save_btn", "Save", ButtonKind::Default, true, |s, _tx| {
        s.saved_count += 1;
    });

    col()
        .gap(8.0)
        .child(header)
        .child(row().h(if s.advanced_open { 64.0 } else { 0.0 }).child(save))
}
