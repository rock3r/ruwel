//! A Got It tooltip works the same with both ways to show a popup: Rune's patches, and Rune's own host (`ruwel::shared_popup`).
use rune::{Align, AppSpec, Cx, El, Key, Side, col, el};
use ruwel::got_it::{GotItBalloonPosition, GotItBody, GotItButton, GotItContent, GotItIconOrStep, GotItLink, GotItTooltip, got_it_balloon, got_it_tooltip};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};
use std::rc::Rc;

struct App { ix: Ix, icons: Icons, open: bool, log: Vec<&'static str>, hint: bool }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let button = |key: &'static str| button(s, t, key, key, ButtonKind::Outlined, true, move |s: &mut App| if key == "anchor" { s.open = true } else { s.log.push(key) });
    let action = |key: &'static str| GotItButton { key: key.into(), label: key.into(), action: Rc::new(move |s: &mut App| s.log.push(key)) };
    let tip = GotItTooltip {
        key: "tip".into(), anchor_key: "anchor".into(), container_key: Some("box".into()),
        content: GotItContent {
            // Beside this wide icon the text takes fewer letters in a line.
            icon_or_step: Some(("icon".into(), GotItIconOrStep::Icon(Rc::new(|| el().size(60.0, 16.0))))),
            body_key: "body".into(), body: GotItBody::default().append("Press Tab to move to the next field, and Shift Tab to go back to the one before it. See ").link("inline", "the keys", |s: &mut App| s.log.push("inline")),
            header: Some(("header".into(), "Keyboard".into())), link: Some(GotItLink::Regular { key: "more".into(), label: "More".into(), action: Rc::new(|s: &mut App| s.log.push("more")) }),
            primary: Some(action("ok")), secondary: Some(action("skip")), max_width: None, timeout: None, image: None,
        },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0,
        on_escape: Some(Rc::new(|s: &mut App| s.log.push("escape"))), on_show: Some(Rc::new(|s: &mut App| s.log.push("show"))),
    };
    let (anchor, balloon) = got_it_tooltip(s, cx, t, &s.icons, cx.env().scale, s.open, &tip, |s: &mut App| s.open = false, button("anchor"));
    let hint = s.hint.then(|| popup_view(s, cx, "hint", PopupProperties { focusable: false, ..PopupProperties::FOCUSABLE }, PopupHandlers::dismiss(|_: &mut App, _| {}),
        PopupPlacement::Anchored { anchor: "third".into(), side: Side::Right, align: Align::Start, gap: 4.0 }, |_, _| el().size(40.0, 20.0)));
    col().key("page").w_full().h_full().fill(t.global_colors.panel_background).padding(8.0).gap(8.0).items_start().child(anchor).child(button("second")).child(button("third")).children(hint).children(balloon)
}

#[test]
fn a_got_it_tooltip_works_the_same_with_runes_own_popup_host() {
    let steps = |connect: bool| {
        let state = || App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), open: false, log: vec![], hint: false };
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (460.0, 360.0), state, view));
        let mut ui = TestWindow::new(460.0, 360.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
        let mut seen = Vec::new();
        let mut see = |ui: &mut Ui<App>, what: &str| {
            let places: Vec<_> = ["box", "header", "body", "more", "ok"].iter().filter(|key| ui.has(**key)).map(|key| ui.get(*key).bounds).collect();
            // The patches keep the tooltip inside the root of the window, and Rune's host beside it.
            let tree: Vec<_> = ui.tree().lines().map(|line| line.trim().to_owned()).collect();
            seen.push((what.to_owned(), tree, places, ui.focused(), std::mem::take(&mut ui.rt.state.log)));
        };
        // Opened with the keys: the focus stays on the anchor, and Tab gets to the tooltip after the window.
        for keys in ["tab", "space"] { ui.press(keys); }
        assert_eq!(ruwel::shared_popup::id(&ui.rt.state, "tip").is_some(), connect, "Rune's host shows it");
        see(&mut ui, "open");
        for i in 0..8 { ui.press("tab"); see(&mut ui, &format!("tab {i}")); }
        for i in 0..4 { ui.press("shift+tab"); see(&mut ui, &format!("shift+tab {i}")); }
        ui.press("space");
        see(&mut ui, "space on a control of the tooltip");
        // Each way to close it, with the focus in the tooltip and on another control of the window.
        type Way = fn(&mut Ui<App>);
        let ways: [(&str, Way); 5] = [("escape", |ui| ui.press("escape")), ("ok", |ui| ui.click("ok")), ("skip", |ui| ui.click("skip")),
            ("the app", |ui| ui.update(|s, _| s.open = false)), ("a click outside, which leaves it open", |ui| ui.click("third"))];
        for (name, way) in ways {
            for focus in ["anchor", "second", "more", "ok"] {
                ui.update(|s, tx| { s.open = true; tx.focus("anchor", true) });
                ui.update(move |_, tx| tx.focus(focus, true));
                see(&mut ui, &format!("{name}, focus on {focus}, before"));
                way(&mut ui);
                see(&mut ui, &format!("{name}, focus on {focus}"));
            }
        }
        // A popup that comes and goes before the tooltip in the tree of the window leaves the focus in the tooltip.
        ui.update(|s, tx| { s.open = true; tx.focus("anchor", true) });
        ui.update(|_, tx| tx.focus("more", true));
        for hint in [true, false] { ui.update(move |s, _| s.hint = hint); assert_eq!(ui.focused().as_deref(), Some("more"), "another popup: {hint}"); }
        // With the pointer alone.
        ui.update(|s, tx| { s.open = false; tx.blur() });
        for key in ["anchor", "more", "ok", "anchor", "inline", "skip"] { ui.click(key); see(&mut ui, &format!("click on {key}")); }
        seen
    };
    // The thread stays connected after the second one.
    let (patched, shared) = (steps(false), steps(true));
    let bad: Vec<_> = shared.iter().zip(&patched).filter(|(a, b)| a != b).map(|(a, b)| {
        format!("{}: focus {:?} and not {:?}, ran {:?} and not {:?}, places {}, tree {}", a.0, a.3, b.3, a.4, b.4, if a.2 == b.2 { "ok".to_owned() } else { format!("{:?} and not {:?}", a.2, b.2) }, a.1 == b.1)
    }).collect();
    assert!(bad.is_empty(), "{} of {} steps differ:\n{}", bad.len(), shared.len(), bad.join("\n"));
    assert_eq!(shared.len(), patched.len());
}

/// The tooltip gives the focus to its anchor only if it has it when it closes.
#[test]
fn a_balloon_that_lost_the_focus_gives_none_back() {
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = &Theme::light();
        let root = col().w_full().h_full().fill(t.global_colors.panel_background).child(button(s, t, "anchor", "anchor", ButtonKind::Outlined, true, |_: &mut App| {}));
        root.children(s.open.then(|| got_it_balloon(s, cx, &t.got_it_tooltip, "tip", "anchor", None, GotItBalloonPosition::Below, (0.0, 1.0), 0.0, |s, _| {
            col().on_key(|_: &mut App, k, tx| { if k.key == Key::Escape { tx.blur() } k.key == Key::Escape })
                .child(button(s, &Theme::light(), "inside", "inside", ButtonKind::Outlined, true, |_: &mut App| {}))
        })))
    }
    for connect in [false, true] {
        for (blurs, then) in [(false, Some("anchor")), (true, None)] {
            let state = || App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), open: true, log: vec![], hint: false };
            let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (300.0, 200.0), state, view));
            let mut ui = TestWindow::new(300.0, 200.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
            ui.update(|_, tx| tx.focus("inside", true));
            if blurs { ui.press("escape") }
            assert_eq!(ui.focused().is_none(), blurs);
            ui.update(|s, _| s.open = false);
            assert_eq!(ui.focused().as_deref(), then, "connected: {connect}");
        }
    }
}
