use rune::{El, col, row, text};
use ruwel::{HasIx, Ix, Theme};

mod ui_kit {
    use rune::El;
    use ruwel::HasIx;

    pub fn interactive_lite<S: HasIx>(el: El, key: &'static str, enabled: bool) -> El {
        if !enabled {
            return el;
        }
        el.on_hover_change(move |s: &mut S, hovered, _tx| {
            s.ix_mut().hovered = if hovered { Some(key) } else { None };
        })
    }

    pub fn manual_spinner_frame(step: usize) -> &'static str {
        const FRAMES: &[&str] = &["|", "/", "-", "\\"];
        FRAMES[step % FRAMES.len()]
    }
}

pub struct ListState {
    pub ix: Ix,
    pub items: Vec<String>,
    pub show_all: bool,
    pub loading: bool,
    pub spin_step: usize,
}

impl HasIx for ListState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn device_list_panel(s: &ListState, t: &Theme) -> El {
    let limit = if s.show_all { s.items.len() } else { 6.min(s.items.len()) };
    let mut list = col().h(220.0).gap(4.0);
    for item in &s.items[..limit] {
        list = list.child(row().child(text(item).font(t.body())));
    }
    if s.items.len() > 6 && !s.show_all {
        let more_label = format!("+{} more", s.items.len() - 6);
        let band = ui_kit::interactive_lite::<ListState>(
            row().key("show_more").role("button").label("Show more").child(text(&more_label)),
            "show_more",
            true,
        )
        .on_press(|s: &mut ListState, _tx: &mut Tx| s.show_all = true);
        list = list.child(band);
    }
    if s.loading {
        list = list.child(text(ui_kit::manual_spinner_frame(s.spin_step)));
    }
    list
}
