use rune::{Cx, El, Env, Runtime, col, row, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button::button_tx};

pub struct RowState {
    pub ix: Ix,
    pub installing: bool,
}

impl HasIx for RowState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn row_view(s: &RowState, _cx: &mut Cx<RowState>) -> El {
    let t = Theme::light();
    row()
        .gap(8.0)
        .child(button_tx(s, &t, "install_btn", "Install", ButtonKind::Default, !s.installing, |s, _tx| {
            s.installing = true;
        }))
        .child(if s.installing {
            text("Installing...").font(t.body())
        } else {
            col()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_runs_after_click() {
        let mut rt = Runtime::new(RowState { ix: Ix::default(), installing: false }, row_view, (320.0, 80.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("install_btn").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.installing);
    }
}
