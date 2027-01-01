//! A popup stays open when its window moves or changes its size. Windows and X11 don't move a popup with its window, and Rune closes
//! one there that doesn't ask to follow the window.
use rune::{AppSpec, Cx, El, PopupDismissReason, col};
use rune::runtime::popup_api::DismissReason;
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, shared_popup};
use ruwel_test::{TestWindow, Ui};

struct App { ix: Ix, open: bool, pressed: u32 }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let page = |s: &App, _: &Cx<App>| col().child(button(s, &Theme::light(), "press", "Press", ButtonKind::Outlined, true, |s: &mut App| s.pressed += 1));
    col().w_full().h_full().fill(t.global_colors.panel_background).children(s.open.then(|| {
        dialog_view(s, cx, t, DialogSpec::new("dlg", "Options", 260.0), |s: &mut App, tx| { s.open = false; closed(s, tx) }, page, |_, _| Vec::new())
    }))
}

fn ui(connect: bool) -> Ui<App> {
    let app = ruwel::fonts::app(AppSpec::new("Test", (400.0, 400.0), || App { ix: Ix::default(), open: false, pressed: 0 }, view));
    let mut ui = TestWindow::new(400.0, 400.0).open_app(if connect { shared_popup::connect(app) } else { app });
    ui.update(|s, _| { s.open = true; opened(s, "dlg") });
    assert!(ui.has("press"));
    ui
}

#[test]
fn a_dialog_of_the_patches_stays_open() {
    let mut ui = ui(false);
    for reason in [DismissReason::ParentMoved, DismissReason::ParentResized] { assert!(!ui.rt.popup_parent_moved(reason), "{reason:?} closes it") }
    ui.settle();
    ui.click("press");
    assert_eq!((ui.rt.state.open, ui.rt.state.pressed), (true, 1));
}

#[test]
fn a_dialog_that_runes_host_closed_opens_again() {
    let mut ui = ui(true);
    for (n, reason) in [(1, PopupDismissReason::ParentMoved), (2, PopupDismissReason::ParentResized)] {
        let before = shared_popup::id::<App>("dlg").expect("a native popup");
        ui.rt.state.ix.popups.host().dismiss(before, reason);
        for _ in 0..3 { ui.settle() }
        let after = shared_popup::id::<App>("dlg").unwrap_or_else(|| panic!("{reason:?} closed it"));
        assert_ne!(before, after);
        ui.click("press");
        assert_eq!((ui.rt.state.open, ui.rt.state.pressed), (true, n));
    }
}
