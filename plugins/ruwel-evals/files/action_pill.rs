use rune::{Cx, El, col, row, text};
use ruwel::{HasIx, Ix, Theme, TooltipState, tooltip_area};

pub struct AppState {
    pub ix: Ix,
    pub expanded: bool,
    pub count: u32,
    pub tip: TooltipState,
}

impl HasIx for AppState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn action_pill(_s: &AppState, t: &Theme) -> El {
    let mut b = row()
        .key("action_pill")
        .role("button")
        .label("Refresh")
        .pl(10.0).pr(10.0).pt(4.0).pb(4.0)
        .radius(4.0)
        .fill(t.button.default.colors.background.unwrap_or(t.global_colors.panel_background))
        .border(1.0, t.button.default.colors.border)
        .child(text("Refresh").font(t.body()).color(t.content_color));

    b = b.on_press(|s: &mut AppState, _tx: &mut Tx| {
        s.count += 1;
        s.ix.pressed = None;
    });
    b
}

pub fn app_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let t = Theme::light();
    let tip = tooltip_area::<AppState>(
        &t.tooltip,
        |s: &mut AppState| &mut s.tip,
        action_pill(s, &t),
    );
    col().padding(12.0).gap(8.0)
        .child(tip)
        .child(if s.expanded { row().h(48.0) } else { row().h(0.0) })
}
