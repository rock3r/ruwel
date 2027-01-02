//! The driver lets a window with an endless motion run for a fixed time. A popup whose content changes at the end of it still gets its size.
use rune::{AppSpec, Cx, El, Tx, col, el};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::{HasIx, Ix, Theme};
use ruwel_test::TestWindow;

#[derive(Default)]
struct App { ix: Ix, open: bool, grows_at: Option<f64>, large: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let page = |s: &App, _: &Cx<App>| col().child(el().key("page").w(100.0).h(if s.large { 300.0 } else { 20.0 }));
    col().w_full().h_full().children(s.open.then(|| {
        dialog_view(s, cx, t, DialogSpec::new("dlg", "Options", 260.0), |s: &mut App, tx| { s.open = false; closed(s, tx) }, page, |_, _| Vec::new())
    }))
}

/// As background work does when it ends. The app asks for each frame, as a progress bar does.
fn grow(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if !s.open { return false }
    tx.wake_after(std::time::Duration::from_millis(1));
    if s.grows_at.is_none_or(|at| now < at) { return false }
    s.grows_at = None;
    s.large = true;
    true
}

#[test]
fn a_popup_that_grows_when_the_time_is_over_gets_its_size() {
    for frame in 25..=32 {
        let app = ruwel::fonts::app(AppSpec { poll: Some(grow), ..AppSpec::new("Test", (400.0, 500.0), App::default, view) });
        let mut ui = TestWindow::new(400.0, 500.0).open_app(app);
        ui.allow_endless_motion(true);
        ui.update(|s, _| { s.open = true; opened(s, "dlg") });
        let now = ui.rt.clock();
        // Each action checks the layout: a dialog that is larger than its popup is a problem.
        ui.update(|s, _| s.grows_at = Some(now + f64::from(frame) / 60.0));
        ui.settle();
        assert!(ui.rt.state.large && ui.get("page").info.rect[3] == 300.0, "frame {frame}");
    }
}
