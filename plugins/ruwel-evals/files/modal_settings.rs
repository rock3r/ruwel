use rune::{Color, Cx, El, Key, KeyEvent, ScrollSpec, col, el, row, text};
use ruwel::{ButtonKind, HasIx, HasScrolls, Ix, Scrolls, Theme, button::button_tx};

pub struct ModalState {
    pub ix: Ix,
    pub scrolls: Scrolls,
    pub modal_open: bool,
    pub dropdown_open: bool,
    pub anchor_origin: (f32, f32),
    pub region: &'static str,
}

impl HasIx for ModalState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasScrolls for ModalState {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}

const REGIONS: &[&str] = &["US", "EU", "APAC"];

pub fn modal_root(s: &ModalState, _cx: &mut Cx<ModalState>) -> El {
    let t = Theme::light();
    let base = row().child(button_tx(s, &t, "open_modal", "Settings", ButtonKind::Default, true, |s, _tx| {
        s.modal_open = true;
    }));
    if !s.modal_open {
        return base;
    }

    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK.alpha(90.0 / 255.0))
        .role("button")
        .on_press(|s: &mut ModalState, _tx: &mut Tx| s.modal_open = false);

    let scroll_body = col()
        .h(140.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(12.0)
        .child(row().h(120.0).child(text("Spacer")))
        .child(button_tx(s, &t, "region_anchor", s.region, ButtonKind::Outlined, true, |s, _tx| {
            s.dropdown_open = !s.dropdown_open;
        }));

    let dialog = col()
        .w(320.0)
        .padding(16.0)
        .fill(t.global_colors.panel_background)
        .child(scroll_body)
        .on_key(|s: &mut ModalState, k: &KeyEvent, _tx| {
            if k.key == Key::Escape {
                s.modal_open = false;
                return true;
            }
            false
        });

    let mut root = el().child(base).child(scrim).child(dialog);
    if s.dropdown_open {
        let (x, y) = s.anchor_origin;
        let menu = col()
            .pin(Some(x), Some(y), None, None)
            .fill(t.global_colors.panel_background)
            .border(1.0, t.global_colors.borders.normal);
        let menu = REGIONS.iter().fold(menu, |m, &opt| {
            m.child(row().padding(6.0).child(text(opt).font(t.body())))
        });
        root = root.child(menu);
    }
    root
}
