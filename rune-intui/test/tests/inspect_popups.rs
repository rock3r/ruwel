//! The layout inspector finds what is in a popup, with both ways to show it.
use rune::{Align, AppSpec, Cx, El, Side, TextEdit, TextStyle, col, el, text};
use ruwel::inspector::{HasInspector, Inspector, sync_runtime, tree_row_key, wrap};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};

struct App { ix: Ix, inspector: Inspector, clicks: u32, dismissed: u32 }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasInspector for App {
    fn inspector(&self) -> &Inspector { &self.inspector }
    fn inspector_mut(&mut self) -> &mut Inspector { &mut self.inspector }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let button = |s: &App, key: &'static str| button(s, &Theme::light(), key, key, ButtonKind::Outlined, true, |s: &mut App| s.clicks += 1);
    wrap(s, cx, &Theme::light(), |s, cx| {
        let place = PopupPlacement::Anchored { anchor: "open".into(), side: Side::Bottom, align: Align::Start, gap: 4.0 };
        col().w_full().h_full().child(button(s, "open"))
            .child(el().key("under").role("button").raise().absolute(0.0, 0.0).w(200.0).h(200.0).inert())
            .child(popup_view(s, cx, "popup", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|s: &mut App, _| s.dismissed += 1), place, move |s, _| {
                // The text doesn't fit.
                col().padding(8.0).child(button(s, "item")).child(col().key("small").w(20.0).h(8.0).child(text("Cut off").color(rune::Color::BLACK)))
                    .child(el().key("no name").role("button").w(20.0).h(20.0).on_press(|_: &mut App| {}))
                    .child(el().key("tiny").role("button").label("Close").w(8.0).h(8.0).on_press(|_: &mut App| {}))
                    // For a screen reader it has many lines, and it is as high as one.
                    .child(rune::text_input(&TextEdit::new("Ada"), TextStyle::new(13.0, 400.0)).key("one line").w(100.0).h(24.0).color(rune::Color::BLACK))
                    // Rune draws it at its place in the list, and moves the list.
                    .child(col().w(60.0).h(20.0).scroll(rune::ScrollSpec { stick_bottom: true }).a11y_clip().child(el().w(60.0).h(40.0))
                        .child(el().key("unreadable").w(60.0).h(20.0).fill(rune::Color::BLACK).child(text("Black").color(rune::Color::BLACK))))
                    .child(el().w(60.0).h(16.0)
                        .child(el().key("stretched").role("icon").w(16.0).h(16.0).pixels(&icon(16)).absolute(0.0, 0.0))
                        .child(el().key("between pixels").role("icon").w(16.0).h(16.0).pixel_snap(false).pixels(&icon(32)).absolute(24.25, 0.0)))
            }))
    })
}

/// A grey square of `size` pixels. At the tests' scale of 2, 32 pixels fill 16 points.
fn icon(size: u32) -> rune::Pixels {
    thread_local!(static ICONS: [rune::Pixels; 2] = [16, 32].map(|size: u32| {
        let pixels = rune::Pixels::new();
        pixels.set(size, size, vec![0x80; (size * size * 4) as usize]);
        pixels
    }));
    ICONS.with(|icons| icons[usize::from(size == 32)].clone())
}

/// The app's window, with Rune's own popup host or the patches.
fn open(connect: bool, inspector: bool) -> Ui<App> {
    let state = || App { ix: Ix::default(), inspector: Inspector::enabled(), clicks: 0, dismissed: 0 };
    let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (900.0, 600.0), state, view));
    let mut ui = TestWindow::new(900.0, 600.0).without_lint().open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
    ui.update(|s, _| s.inspector.open = inspector);
    assert_eq!(ruwel::shared_popup::id(&ui.rt.state, "popup").is_some(), connect, "Rune's host shows it");
    ui
}

#[test]
fn a_snapshot_has_what_is_in_a_popup() {
    let found = [false, true].map(|connect| {
        let mut ui = open(connect, true);
        // The window's view runs again after the popup opened.
        for _ in 0..3 { ui.update(|s, _| s.ix.hovered = None) }
        let snapshot = sync_runtime(&mut ui.rt);
        let item = snapshot.find("item").expect("the button");
        let [x, y, w, h] = item.info.rect;
        let picked = snapshot.pick_at(x + w / 2.0, y + h / 2.0, true).and_then(|n| n.info.key.clone());
        let parent = item.info.parent.map(|p| snapshot.nodes[p].info.rect);
        let meta = item.meta.as_ref().map(|m| (m.component, m.caller.map(|at| at.line()), m.props.clone()));
        let problems: Vec<_> = snapshot.violations.iter().map(|v| (v.rule.clone(), v.key.clone())).collect();
        let item = (item.info.rect, item.info.role, parent, picked, meta, problems);
        // The panel has a row for the text, and its problem.
        let bad = &snapshot.nodes.iter().find(|n| !n.lints.is_empty()).expect("the text that doesn't fit").info.path;
        ui.update(|s, tx| s.inspector.select_and_reveal(bad, tx));
        sync_runtime(&mut ui.rt);
        ui.settle();
        let shown = (ui.get(tree_row_key(bad).as_str()).name, ui.has(ruwel_test::text("text-overflow")), ui.has(ruwel_test::text("The text overflows its container by 23 pt.")));
        (item, shown)
    });
    for problem in [("text-overflow", "Cut off"), ("a11y-unnamed-control", "no name"), ("tiny-hit-target", "tiny"), ("a11y-input-role", "one line"),
        ("invisible-text-contrast", "Black"), ("icon-raster-mismatch", "stretched"), ("icon-pixel-grid", "between pixels")] {
        assert!(found[0].0.5.iter().any(|(rule, key)| rule == problem.0 && key.contains(problem.1)), "{problem:?} in {:?}", found[0].0.5);
    }
    assert!(found[0].0.4.is_some() && found[0].1 == ("text".to_owned(), true, true), "{:?}", found[0].1);
    assert_eq!(found[1], found[0], "Rune's own host, and the patches");
}

#[test]
fn a_press_while_picking_selects_a_control_of_a_popup() {
    let run = |connect| {
        let mut ui = open(connect, false);
        sync_runtime(&mut ui.rt);
        let mut seen = Vec::new();
        for (key, secondary) in [("item", false), ("open", false), ("item", true)] {
            ui.update(|s, tx| s.inspector.set_ctrl_alt(true, tx));
            ui.hover(key);
            let hovered = sync_runtime(&mut ui.rt).find(ui.rt.state.inspector.hovered_path.as_deref().unwrap_or("none")).and_then(|n| n.info.key.clone());
            if secondary { ui.right_click(key) } else { ui.click(key) }
            ui.update(|s, tx| s.inspector.set_ctrl_alt(false, tx));
            let snapshot = sync_runtime(&mut ui.rt);
            ui.settle();
            let s = &ui.rt.state;
            let picked = s.inspector.selected_path.as_deref().and_then(|path| snapshot.find(path)).and_then(|n| n.info.key.clone());
            let outline = ui.has("__insp_overlay_sel").then(|| ui.get("__insp_overlay_sel").bounds);
            assert_eq!(outline, Some(ui.get(key).bounds), "{key}, Rune's own host: {connect}");
            if connect && key == "item" {
                let ([_, top, _, height], [_, popup, _, tall]) = (ui.get("__insp_hud_tag").bounds, ui.get("popup").bounds);
                assert!(top + height <= popup || top >= popup + tall, "the popup covers no part of the name tag: {top}, {height}; {popup}, {tall}");
            }
            seen.push((hovered, picked, s.inspector.open, s.clicks, s.dismissed));
        }
        // The cover goes when nobody picks.
        ui.click("item");
        seen.push((None, None, true, ui.rt.state.clicks, ui.rt.state.dismissed));
        seen
    };
    let (patched, shared) = (run(false), run(true));
    let picks = |key: &str| (Some(key.to_owned()), Some(key.to_owned()), true, 0, 0);
    assert_eq!(patched, [picks("item"), picks("open"), picks("item"), (None, None, true, 1, 0)]);
    assert_eq!(shared, patched, "Rune's own host, and the patches");
}

/// The cover of a popup is drawn on the popup's own surface.
#[test]
fn the_outline_of_a_picked_control_is_in_the_picture_of_its_popup() {
    let mut ui = open(true, false);
    // A pixel in the middle of the button's top border.
    let edge = |ui: &mut Ui<App>| {
        let ([x, y, w, _], [left, top, ..]) = (ui.get("item").bounds, ui.get("popup").bounds);
        let (width, _, rgba) = ui.popup_pictures().remove("popup").expect("the popup's picture");
        let at = (((y - top) * 2.0) as usize * width as usize + ((x - left + w / 2.0) * 2.0) as usize) * 4;
        format!("#{:02X}{:02X}{:02X}", rgba[at], rgba[at + 1], rgba[at + 2])
    };
    let before = edge(&mut ui);
    sync_runtime(&mut ui.rt);
    ui.update(|s, tx| s.inspector.set_ctrl_alt(true, tx));
    ui.click("item");
    ui.update(|s, tx| s.inspector.set_ctrl_alt(false, tx));
    sync_runtime(&mut ui.rt);
    ui.settle();
    let picked = edge(&mut ui);
    ui.update(|s, _| s.inspector.open = false);
    // A button under the pointer has another border.
    ui.hover((600.0, 500.0));
    let outline = ruwel::inspector::format_color(Theme::light().global_colors.outlines.focused);
    assert_eq!([before.as_str(), &picked, &edge(&mut ui)], ["#C9CCD6", &outline, "#C9CCD6"]);
}
