//! A menu's item runs on the release of Enter or Space, and a menu is a tree of its own. Rune gives the window the release of a key only if
//! something in the window's own tree hears releases. Headless input goes around that check, so this asks for what the check reads.
use rune::{Cx, El, Tx, col, el};
use ruwel::popup::{self, PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{HasIx, Ix};
use ruwel_test::TestWindow;

#[derive(Default)]
struct App { ix: Ix, open: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Nothing in the window hears the release of a key.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let root = col().w_full().h_full().child(el().key("anchor").size(50.0, 20.0));
    let place = PopupPlacement::Anchored { anchor: "anchor".into(), side: rune::Side::Bottom, align: rune::Align::Start, gap: 4.0 };
    let close = PopupHandlers::dismiss(|s: &mut App, tx: &mut Tx| { s.open = false; popup::closed(s, tx) });
    root.children(s.open.then(|| popup_view(s, cx, "popup", PopupProperties::FOCUSABLE, close, place, |_, _| el().key("item").size(80.0, 20.0))))
}

#[test]
fn the_window_hears_the_release_of_a_key_while_a_popup_is_open() {
    let mut ui = TestWindow::new(200.0, 150.0).open_app(ruwel::fonts::app(rune::AppSpec::new("Test", (200.0, 150.0), App::default, view)));
    for open in [true, false, true] {
        ui.update(move |s, tx| if open { s.open = true; popup::opened(s, "popup") } else { s.open = false; popup::closed(s, tx) });
        assert_eq!(ui.rt.wants_key_up(), open);
    }
}
