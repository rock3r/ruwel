//! The check for stale memos (`ruwel::memo::Shadow`) also looks into the native popups.
#![cfg(debug_assertions)]
use rune::{AppSpec, Cx, El, col, text};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::{HasIx, Ix, Theme, memo};
use ruwel_test::TestWindow;
use std::hash::{Hash, Hasher};

#[derive(Default)]
struct App { ix: Ix, open: bool, word: &'static str, broken: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// When it is broken, its `Hash` leaves the word out.
struct Label { word: &'static str, broken: bool }
impl Hash for Label {
    fn hash<H: Hasher>(&self, h: &mut H) { if !self.broken { self.word.hash(h) } }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    memo::view_pass(|| {
        let t = &Theme::light();
        let page = |s: &App, _: &Cx<App>| col().child(memo::memo_pure("label", Label { word: s.word, broken: s.broken }, |l| text(l.word).color(rune::Color::BLACK).key("word")));
        col().w_full().h_full().children(s.open.then(|| {
            dialog_view(s, cx, t, DialogSpec::new("dlg", "Options", 260.0), |s: &mut App, tx| { s.open = false; closed(s, tx) }, page, |_, _| Vec::new())
        }))
    })
}

#[test]
fn the_shadow_check_finds_a_stale_memo_in_a_native_popup() {
    for broken in [false, true] {
        let app = ruwel::fonts::app(AppSpec::new("Test", (400.0, 400.0), || App { word: "one", ..App::default() }, view));
        let mut ui = TestWindow::new(400.0, 400.0).open_app(app);
        ui.update(|s, _| { s.broken = broken; s.open = true; opened(s, "dlg") });
        assert!(ruwel::shared_popup::id(&ui.rt.state, "dlg").is_some(), "Rune's own host shows the dialog");
        let mut shadow = memo::Shadow::new();
        shadow.check(&mut ui.rt).expect("the first build is fresh");
        ui.update(|s, _| s.word = "two");
        match shadow.check(&mut ui.rt) {
            Ok(()) => assert!(!broken, "the memo kept \"one\""),
            Err(e) => assert!(broken && e.contains("an element differs") && e.contains("pixels differ"), "{e}"),
        }
    }
}
