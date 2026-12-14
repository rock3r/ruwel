use rune::{Cx, El, col, row, text};
use ruwel::{HasIx, Ix, Theme, interactive};

pub struct CardState {
    pub ix: Ix,
    pub preview_shown: bool,
    pub focus_entries: u32,
    pub runs: u32,
}

impl HasIx for CardState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn action_card(s: &CardState, t: &Theme) -> El {
    let st = s.ix.state("run_card", true);
    let bg = st.choose(
        t.global_colors.panel_background,
        t.global_colors.panel_background,
        t.global_colors.panel_background,
        t.button.default.colors.background_pressed.unwrap_or(t.global_colors.panel_background),
        t.button.default.colors.background_hovered.unwrap_or(t.global_colors.panel_background),
        t.global_colors.panel_background,
    );

    let btn = row()
        .key("run_card")
        .role("button")
        .label("Run check")
        .focusable(true)
        .px(12.0)
        .py(6.0)
        .radius(4.0)
        .fill(bg)
        .border(1.0, t.global_colors.borders.normal)
        .on_hover_change(|s: &mut CardState, inside, _tx| {
            s.preview_shown = inside;
        })
        .on_press(|s: &mut CardState, tx: &mut Tx| {
            tx.instant();
            s.runs += 1;
        })
        .child(text("Run check").font(t.body()).color(t.content_color));

    let btn = interactive::<CardState>(btn, "run_card", true);

    row()
        .key("run_card.wrap")
        .on_focus_change(|s: &mut CardState, focused, _tx| {
            if focused {
                s.focus_entries += 1;
            }
        })
        .child(btn)
}

pub fn card_view(s: &CardState, _cx: &mut Cx<CardState>) -> El {
    let t = Theme::light();
    col()
        .padding(12.0)
        .gap(8.0)
        .child(action_card(s, &t))
        .child(if s.preview_shown {
            text("Preview ready").font(t.body()).color(t.content_color)
        } else {
            el_empty()
        })
}

fn el_empty() -> El {
    row()
}
