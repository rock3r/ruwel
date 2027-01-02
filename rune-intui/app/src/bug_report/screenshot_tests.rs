//! The screenshot step, driven without a window. Most tests give the picture of the window themselves. One takes a real one.
use super::*;
use crate::bug_report::{ATTACH, BUG_REPORT, CANCEL, DESCRIPTION, bug_report_dialog, may_close, open};
use rune::{CloseResponse, Cx, Key, KeyEvent, Mods, PointerButton};
use ruwel::{Icons, Ix, Scrolls, Theme, button, icons::Embedded, theme::{AppTexts, BugReportErrorTexts, ScreenshotTexts}};
use ruwel_app_core::{redact::Redactor, report::Source};
use ruwel_test::{TestWindow, Ui, role};
use std::{sync::Mutex, thread::sleep, time::Duration};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport, taken: Arc<Mutex<Option<Picture>>>, texts: AppTexts }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const LARGE: (f32, f32) = (900.0, 700.0);
const SMALL: (f32, f32) = (420.0, 480.0);
const COMMAND: Mods = if cfg!(target_os = "macos") { Mods { logo: true, ..Mods::CMD } } else { Mods { cmd: true, ..Mods::CTRL } };
const SECRET: [u8; 4] = [12, 200, 34, 255];
const PAPER: [u8; 4] = [250, 250, 250, 255];

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light().with_texts(ruwel::theme::Texts { app: s.texts.clone().into(), ..Default::default() });
    col().w_full().h_full().fill(t.global_colors.panel_background).child(button(s, &t, "open", "Report a Bug", ButtonKind::Outlined, true, |s: &mut App| open(s, |s| &mut s.report)))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
}
fn app() -> App {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let report = BugReport::new("Notes", || vec![Source::new("app.log", || Ok("one"))]).redactor(Redactor::none());
    App { ix: Ix::default(), icons, scrolls: Scrolls::default(), report, taken: Arc::default(), texts: AppTexts::ENGLISH }
}
fn start(size: (f32, f32), scale: f32) -> Ui<App> {
    let mut ui = TestWindow::new(size.0, size.1).scale(scale).allowed_lint("tests/allowed_lint.json").open_with(app(), view, |mut rt| { rt.poll = Some(|s, _, tx| s.report.poll(tx, &s.texts)); rt });
    ui.click("open");
    ui.rt.paste("It stops.");
    ui.settle();
    ui
}
#[track_caller]
fn key(ui: &mut Ui<App>, key: Key, mods: Mods) { ui.rt.key(KeyEvent { key: key.clone(), mods }); ui.rt.key_up(KeyEvent { key, mods }); ui.settle() }
fn undo(ui: &mut Ui<App>) { key(ui, Key::Command('z'), COMMAND) }
fn focused(ui: &Ui<App>) -> String { ui.focused().unwrap_or_default() }
fn says(ui: &Ui<App>, text: &str) -> bool { ui.texts().iter().any(|shown| shown.contains(text)) }
/// Whether a screen reader was told this last, by the window or by the dialog.
fn heard(ui: &Ui<App>, text: &str) -> bool {
    // Rune adds a character without a width to every second one, so that the same words are said again.
    ui.tree().replace("\\u{200b}", "").lines().any(|line| line.trim_start() == format!("status {text:?} [live-polite]"))
}
#[track_caller]
fn rect(ui: &Ui<App>, key: &str) -> [f32; 4] { ui.get(key).bounds }
fn shot(ui: &Ui<App>) -> &Shot { match &ui.rt.state.report.step { Step::Mark(shot) => shot, _ => panic!("not in the step") } }
fn description(ui: &Ui<App>) -> &str { &ui.rt.state.report.description.text }

/// A white window of 300 × 200 points, with a secret from 60, 40 to 120, 60.
fn window(scale: u32) -> FramePixels {
    let (width, height) = (300 * scale, 200 * scale);
    let pixel = |i: u32| { let (x, y) = (i % width / scale, i / width / scale); if (60..120).contains(&x) && (40..60).contains(&y) { SECRET } else { PAPER } };
    FramePixels { width, height, scale: scale as f32, rgba: (0..width * height).flat_map(pixel).collect() }
}
/// Presses the button, and answers in place of the window.
fn take(ui: &mut Ui<App>, result: Result<FramePixels, CaptureError>) {
    ui.click(SCREENSHOT);
    assert!(ui.rt.core().has_pending_frame_captures(), "the window must give its picture");
    assert_eq!(focused(ui), SCREENSHOT);
    let id = ui.rt.state.report.capturing.unwrap();
    ui.update(move |s: &mut App, tx| s.report.captured(id, result, tx, &s.texts));
    ui.settle();
}
/// Draws from one place in the window of the picture to another, in points, with the tool at this place.
fn draw(ui: &mut Ui<App>, tool: usize, from: [f32; 2], to: [f32; 2]) {
    ui.click(TOOL[tool]);
    let (at, seen, scale) = (rect(ui, CANVAS), shot(ui).markup.seen(), shot(ui).scale);
    let zoom = at[2] / seen.width() as f32;
    let [from, to] = [from, to].map(|[x, y]| [at[0] + (x * scale - seen.left as f32) * zoom, at[1] + (y * scale - seen.top as f32) * zoom]);
    drag(ui, from, to);
}
/// Presses at one point of the window, moves to another in a few steps, and lets go.
#[track_caller]
fn drag(ui: &mut Ui<App>, from: [f32; 2], to: [f32; 2]) { ui.drag((from[0], from[1]), to[0] - from[0], to[1] - from[1]) }
/// Waits until the picture is in the report, or the dialog says why not.
fn added(ui: &mut Ui<App>) {
    for _ in 0..3000 { ui.settle(); if !matches!(&ui.rt.state.report.step, Step::Mark(shot) if !shot.free()) { return } sleep(Duration::from_millis(10)); }
    panic!("no picture after 30 seconds");
}
fn add(ui: &mut Ui<App>) { ui.click(ADD); added(ui) }
fn attached(ui: &Ui<App>) -> Vec<(String, Picture)> {
    ui.rt.state.report.attachments.iter().map(|a| {
        let Data::Png(png) = &a.data else { panic!("not a PNG") };
        assert_eq!(a.bytes, png.len() as u64);
        let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).unwrap().into_rgba8();
        (a.name.clone(), Picture::new(image.width(), image.height(), image.into_raw()).unwrap())
    }).collect()
}
fn at(p: &Picture, x: u32, y: u32) -> [u8; 4] { p.rgba().as_chunks().0[(y * p.width() + x) as usize] }
fn has(p: &Picture, pixel: [u8; 4]) -> bool { p.rgba().as_chunks().0.contains(&pixel) }
fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] { [r, g, b, 255] }

#[test]
fn a_screenshot_without_marks_is_added_by_keyboard() {
    let mut ui = start(LARGE, 2.0);
    for _ in 0..2 { key(&mut ui, Key::Tab, Mods::NONE) }
    assert_eq!(focused(&ui), SCREENSHOT);
    key(&mut ui, Key::Enter, Mods::NONE);
    let id = ui.rt.state.report.capturing.unwrap();
    ui.update(move |s: &mut App, tx| s.report.captured(id, Ok(window(2)), tx, &AppTexts::ENGLISH));
    ui.settle();
    for stop in [TOOLS, CANCEL, ADD, TOOLS, CANCEL, ADD] { assert_eq!(focused(&ui), stop); key(&mut ui, Key::Tab, Mods::NONE) }
    // Enter from the tools presses Add, the default button.
    assert_eq!(focused(&ui), TOOLS);
    key(&mut ui, Key::Enter, Mods::NONE);
    added(&mut ui);
    let [(name, picture)] = &attached(&ui)[..] else { panic!("one screenshot") };
    assert_eq!((name.as_str(), (picture.width(), picture.height()), picture.rgba()), ("screenshot.png", (600, 400), &*window(2).rgba));
    assert_eq!((focused(&ui).as_str(), description(&ui)), (SCREENSHOT, "It stops."));
    assert!(heard(&ui, "screenshot.png is attached."));
}

#[test]
fn a_failed_capture_says_why_and_keeps_the_input() {
    let mut ui = start(LARGE, 2.0);
    for error in [CaptureError::UnsupportedSurface, CaptureError::DeviceLost] {
        take(&mut ui, Err(error.clone()));
        assert!(says(&ui, &format!("The screenshot can't be taken: {error}.")));
        assert_eq!((focused(&ui).as_str(), description(&ui), ui.rt.state.report.attachments.len()), (SCREENSHOT, "It stops.", 0));
    }
    take(&mut ui, Ok(window(2)));
    assert!(!says(&ui, "can't be taken") && matches!(ui.rt.state.report.step, Step::Mark(_)), "it can be tried again");
}

/// At each scale, the marks are where the user draws them, and nothing is left under the block.
#[test]
fn the_marks_are_where_the_user_draws_them() {
    for (scale, size) in [(1, LARGE), (2, LARGE), (1, SMALL), (2, SMALL)] {
        let mut ui = start(size, scale as f32);
        take(&mut ui, Ok(window(scale)));
        draw(&mut ui, 3, [125.0, 64.0], [55.0, 36.0]);
        draw(&mut ui, 0, [150.0, 100.0], [250.0, 160.0]);
        draw(&mut ui, 1, [20.0, 180.0], [120.0, 120.0]);
        add(&mut ui);
        let (_, picture) = &attached(&ui)[0];
        let pixel = |x: u32, y: u32| at(picture, x * scale, y * scale);
        assert!(!has(picture, SECRET), "scale {scale}");
        for (x, y, color) in [(57, 38, opaque(BLOCK)), (90, 50, opaque(BLOCK)), (122, 62, opaque(BLOCK)), (52, 50, PAPER), (128, 50, PAPER), (200, 101, opaque(LINE)), (151, 130, opaque(LINE)), (200, 130, PAPER), (147, 130, PAPER), (70, 150, opaque(LINE)), (115, 123, opaque(LINE)), (125, 117, PAPER)] {
            assert_eq!(pixel(x, y), color, "scale {scale}, window {size:?}: {x} {y}");
        }
    }
}

#[test]
fn a_crop_cuts_the_picture_and_later_marks_stay_in_place() {
    let mut ui = start(LARGE, 2.0);
    take(&mut ui, Ok(window(2)));
    draw(&mut ui, 2, [100.0, 50.0], [300.0, 200.0]);
    let seen = shot(&ui).markup.seen();
    assert!(seen.left.abs_diff(200) <= 1 && seen.top.abs_diff(100) <= 1 && (seen.right, seen.bottom) == (600, 400), "{seen:?}");
    // A drag starts in the picture, and can end outside it.
    draw(&mut ui, 3, [122.0, 62.0], [90.0, 40.0]);
    add(&mut ui);
    let (_, picture) = &attached(&ui)[0];
    assert_eq!((picture.width(), picture.height()), (seen.width(), seen.height()));
    assert!(!has(picture, SECRET) && at(picture, 2, 2) == opaque(BLOCK) && at(picture, 60, 60) == PAPER);
}

#[test]
fn undo_works_by_key_and_by_button() {
    let mut ui = start(LARGE, 1.0);
    take(&mut ui, Ok(window(1)));
    undo(&mut ui);
    draw(&mut ui, 3, [55.0, 36.0], [125.0, 64.0]);
    draw(&mut ui, 0, [150.0, 100.0], [250.0, 160.0]);
    assert!(has(&shot(&ui).picture, opaque(LINE)));
    undo(&mut ui);
    assert!(!has(&shot(&ui).picture, opaque(LINE)) && !has(&shot(&ui).picture, SECRET));
    ui.click(UNDO);
    assert_eq!(shot(&ui).picture.rgba(), &*window(1).rgba);
    assert_eq!(focused(&ui), TOOLS, "the button has nothing to do any more");
    assert_eq!(description(&ui), "It stops.", "the description keeps its own steps");
}

/// A click, and a drag that Escape ends, leave no mark.
#[test]
fn only_a_whole_drag_is_a_mark() {
    let mut ui = start(LARGE, 1.0);
    take(&mut ui, Ok(window(1)));
    for tool in 0..4 { draw(&mut ui, tool, [50.0, 50.0], [51.0, 51.0]); }
    assert!(shot(&ui).markup.is_empty());
    let [x, y, ..] = rect(&ui, CANVAS);
    // The driver has no half drag.
    let dialog = ruwel::shared_popup::id(&ui.rt.state, BUG_REPORT).unwrap();
    let [left, top, ..] = rect(&ui, "bug_report__dialog");
    let (x, y) = (x - left, y - top);
    let host = ruwel::shared_popup::host_in_mut(&mut ui.rt.state).unwrap();
    host.simulate_pointer_move(dialog, x + 20.0, y + 20.0);
    host.simulate_pointer_button(dialog, x + 20.0, y + 20.0, PointerButton::Primary, true);
    host.simulate_pointer_move(dialog, x + 90.0, y + 90.0);
    ui.settle();
    assert!(shot(&ui).drag.is_some());
    key(&mut ui, Key::Escape, Mods::NONE);
    ruwel::shared_popup::host_in_mut(&mut ui.rt.state).unwrap().simulate_pointer_button(dialog, x + 90.0, y + 90.0, PointerButton::Primary, false);
    ui.settle();
    assert!(shot(&ui).markup.is_empty() && shot(&ui).drag.is_none(), "the step stays, without the shape");
}

/// Nothing of the picture stays anywhere.
#[test]
fn cancel_and_escape_go_back_without_the_picture() {
    for by_key in [false, true] {
        let mut ui = start(LARGE, 1.0);
        take(&mut ui, Ok(window(1)));
        draw(&mut ui, 0, [50.0, 50.0], [100.0, 100.0]);
        let picture = Arc::downgrade(&shot(&ui).picture);
        if by_key { key(&mut ui, Key::Escape, Mods::NONE) } else { ui.click(CANCEL) }
        assert!(matches!(ui.rt.state.report.step, Step::Write) && ui.rt.state.report.attachments.is_empty() && picture.upgrade().is_none());
        assert_eq!((focused(&ui).as_str(), description(&ui)), (SCREENSHOT, "It stops."), "by key: {by_key}");
    }
}

#[test]
fn a_late_picture_is_not_shown() {
    let mut ui = start(LARGE, 1.0);
    let send = |ui: &mut Ui<App>, id| { ui.update(move |s: &mut App, tx| with(s, |s: &mut App| &mut s.report, |report| report.captured(id, Ok(window(1)), tx, &AppTexts::ENGLISH))); ui.settle() };
    ui.click(SCREENSHOT);
    let first = ui.rt.state.report.capturing.unwrap();
    // The dialog can't be seen now, so only the keyboard works.
    key(&mut ui, Key::Enter, Mods::NONE);
    send(&mut ui, first);
    assert!(matches!(ui.rt.state.report.step, Step::Write), "only the last one counts");
    let second = ui.rt.state.report.capturing.unwrap();
    key(&mut ui, Key::Escape, Mods::NONE);
    send(&mut ui, second);
    assert!(ui.rt.state.report.asking && matches!(ui.rt.state.report.step, Step::Write), "the question stays");
    ui.click("bug_report.discard");
    ui.click("open");
    send(&mut ui, second);
    assert!(matches!(ui.rt.state.report.step, Step::Write), "the next dialog doesn't get it");
}

/// Pixels without a pattern make a PNG as large as the pixels. A crop makes it fit.
#[test]
fn a_picture_that_is_too_large_stays_and_can_be_cropped() {
    let mut ui = start(LARGE, 1.0);
    let mut n = 1u32;
    let mut noise = || { n ^= n << 13; n ^= n >> 17; n ^= n << 5; n };
    let rgba = (0..2400 * 1600).flat_map(|_| { let [r, g, b, _] = noise().to_le_bytes(); [r, g, b, 255] }).collect();
    take(&mut ui, Ok(FramePixels { width: 2400, height: 1600, scale: 1.0, rgba }));
    add(&mut ui);
    assert!(says(&ui, "screenshot.png is too large. A file can have at most 10 MB. You can crop the screenshot."));
    assert!(ui.rt.state.report.attachments.is_empty());
    draw(&mut ui, 2, [100.0, 100.0], [700.0, 500.0]);
    add(&mut ui);
    assert_eq!(attached(&ui).len(), 1);
    assert!(!says(&ui, "too large"));
}

#[test]
fn each_screenshot_has_its_own_name() {
    let mut ui = start(LARGE, 1.0);
    for _ in 0..3 { take(&mut ui, Ok(window(1))); add(&mut ui) }
    let names = |ui: &Ui<App>| ui.rt.state.report.attachments.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&ui), ["screenshot.png", "screenshot 2.png", "screenshot 3.png"]);
}

/// The window would take the picture with it.
#[test]
fn the_window_asks_before_it_closes() {
    let mut ui = start(LARGE, 1.0);
    // The picture is the only thing that the user would lose.
    (ui.rt.state.report.description, ui.rt.state.report.unsaved) = (rune::TextEdit::default(), false);
    take(&mut ui, Ok(window(1)));
    ui.update(|s: &mut App, tx| assert_eq!(may_close(s, tx, |s| &mut s.report), CloseResponse::Defer));
    ui.settle();
    ui.click("bug_report.keep");
    assert_eq!(focused(&ui), TOOLS);
}

#[test]
fn everything_fits_in_a_small_window() {
    let (tall, wide) = ((300, 1200), (1600, 200));
    for size in [LARGE, SMALL] {
        for (width, height) in [(900, 700), (420, 480), tall, wide] {
            let mut ui = start(size, 1.0);
            let first = [DESCRIPTION, ATTACH, SCREENSHOT, "bug_report.app_data", "bug_report.note", CANCEL, "bug_report.next"];
            laid_out(&ui, size, &first);
            take(&mut ui, Ok(FramePixels { width, height, scale: 1.0, rgba: vec![200; (width * height * 4) as usize].into() }));
            let parts = [TOOLS, UNDO, CANVAS, "bug_report.hint", CANCEL, ADD];
            for tool in TOOL { ui.click(tool); laid_out(&ui, size, &parts) }
            let [.., w, h] = rect(&ui, CANVAS);
            assert!((w / h - width as f32 / height as f32).abs() < 0.1 * w / h, "it keeps its shape: {w} × {h}");
            ui.update(|s: &mut App, tx| s.report.fail(Problem::CanCrop(Box::new(Problem::TooLarge("screenshot.png".to_owned()))), tx, &AppTexts::ENGLISH));
            ui.settle();
            laid_out(&ui, size, &[&parts[..], &["bug_report.problem"]].concat());
        }
    }
}
#[track_caller]
fn laid_out(ui: &Ui<App>, size: (f32, f32), parts: &[&str]) {
    let inside = |a: [f32; 4], b: [f32; 4]| a[0] >= b[0] - 0.5 && a[1] >= b[1] - 0.5 && a[0] + a[2] <= b[0] + b[2] + 0.5 && a[1] + a[3] <= b[1] + b[3] + 0.5;
    let apart = |a: [f32; 4], b: [f32; 4]| a[0] + a[2] <= b[0] + 0.5 || b[0] + b[2] <= a[0] + 0.5 || a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5;
    let dialog = rect(ui, BUG_REPORT);
    assert!(inside(dialog, [0.0, 0.0, size.0, size.1]), "the dialog {dialog:?} is in the window {size:?}");
    for (i, part) in parts.iter().enumerate() {
        assert!(inside(rect(ui, part), dialog), "{part} {:?} is in {dialog:?}", rect(ui, part));
        for other in &parts[i + 1..] { assert!(apart(rect(ui, part), rect(ui, other)), "{part} is over {other}") }
    }
}

#[test]
fn a_screen_reader_gets_names() {
    let mut ui = start(LARGE, 1.0);
    let has = |ui: &Ui<App>, what: &str| { let (kind, name) = what.split_once(' ').unwrap(); assert!(ui.has(role(kind, name)), "{what} in {}", ui.tree()) };
    has(&ui, "button Add Screenshot");
    take(&mut ui, Ok(window(1)));
    for name in ["dialog Mark the Screenshot", "radio-button Box", "radio-button Arrow", "radio-button Crop", "radio-button Hide", "button Undo", "image Screenshot", "button Cancel", "default-button Add"] { has(&ui, name) }
    draw(&mut ui, 3, [55.0, 36.0], [125.0, 64.0]);
    assert!(heard(&ui, "The block is in the picture."));
    undo(&mut ui);
    assert!(heard(&ui, "The block is removed."));
}

/// Rune draws the window without a screen and without a GPU, and gives its picture to the button of the dialog.
#[test]
fn a_real_picture_has_the_window_without_the_dialog() {
    const BEHIND: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    for scale in ["1", "2"] {
        let taken = Arc::new(Mutex::new(None));
        let (out, tree) = (taken.clone(), std::env::temp_dir().join(format!("ruwel-screenshot-{}-{scale}.json", std::process::id())));
        let spec = rune::AppSpec {
            poll: Some(|s: &mut App, _, tx| {
                if let Step::Mark(shot) = &s.report.step { *s.taken.lock().unwrap() = Some((*shot.picture).clone()) }
                // The dialog is there, and nobody has pressed the button yet.
                if s.report.capturing.is_none() && matches!(s.report.step, Step::Write) && let Some(dialog) = ruwel::shared_popup::id(s, BUG_REPORT) {
                    let _ = ruwel::shared_popup::host_in_mut(s).unwrap().simulate_click_key(dialog, SCREENSHOT);
                }
                s.report.poll(tx, &AppTexts::ENGLISH)
            }),
            ..rune::AppSpec::new("Notes", (400.0, 300.0), app, |s: &App, cx: &mut Cx<App>| view(s, cx).fill(BEHIND))
        };
        let app = ruwel::fonts::app(spec).cpu_first(rune::CpuFirst::Only);
        app.handle().update(move |s, _| { s.taken = out; open(s, |s: &mut App| &mut s.report) });
        app.args(["--frames", "30", "--fps", "60", "--scale", scale, "--tree", tree.to_str().unwrap()].map(String::from)).try_run().unwrap();
        std::fs::remove_file(tree).unwrap();
        let picture = taken.lock().unwrap().take().expect("a picture");
        let scale: u32 = scale.parse().unwrap();
        assert_eq!((picture.width(), picture.height()), (400 * scale, 300 * scale));
        let other = (0..picture.height()).flat_map(|y| (0..picture.width()).map(move |x| (x, y))).filter(|&(x, y)| y > 40 * scale && at(&picture, x, y) != [255, 0, 0, 255]).count();
        assert_eq!(other, 0, "scale {scale}: only the app's button is on the red window");
    }
}

/// A screen reader presses the button while the description has the focus.
#[test]
fn a_press_without_the_focus_leaves_it_on_the_button() {
    let mut ui = start(LARGE, 1.0);
    assert_eq!(focused(&ui), DESCRIPTION);
    // A click would give the button the focus.
    ui.update(|s, tx| capture(s, tx, ruwel::theme::SharedAppTexts::default(), |s: &mut App| &mut s.report));
    let id = ui.rt.state.report.capturing.unwrap();
    ui.update(move |s: &mut App, tx| s.report.captured(id, Ok(window(1)), tx, &AppTexts::ENGLISH));
    ui.settle();
    assert_eq!(focused(&ui), TOOLS);
    ui.click(ADD);
    added(&mut ui);
    assert_eq!(focused(&ui), SCREENSHOT);
}

#[test]
fn the_step_is_in_the_language_of_the_app() {
    let mut ui = start(LARGE, 1.0);
    let screenshot = ScreenshotTexts {
        open: "Bildschirmfoto".into(),
        title: "Bild bearbeiten".into(),
        arrow_tool: "Pfeil".into(),
        arrow_hint: "Zieh zum Ziel.".into(),
        taken: "Das Bild ist da.".into(),
        arrow_drawn: "Der Pfeil ist im Bild.".into(),
        arrow_removed: "Der Pfeil ist weg.".into(),
        not_taken: "Kein Bild: {why}.".into(),
        empty: "es ist leer".into(),
        can_crop: "{problem} Schneide es zu.".into(),
        ..Default::default()
    };
    let bug_report_errors = BugReportErrorTexts { too_large: "{file} hat mehr als {size}.".into(), ..Default::default() };
    ui.update(move |s, _| s.texts = AppTexts { screenshot, bug_report_errors, ..AppTexts::ENGLISH });
    ui.settle();
    assert!(says(&ui, "Bildschirmfoto"));
    take(&mut ui, Ok(FramePixels { width: 0, height: 0, scale: 1.0, rgba: vec![].into() }));
    assert!(says(&ui, "Kein Bild: es ist leer."));
    let mut n = 1u32;
    let mut noise = || { n ^= n << 13; n ^= n >> 17; n ^= n << 5; n };
    let rgba = (0..2400 * 1600).flat_map(|_| { let [r, g, b, _] = noise().to_le_bytes(); [r, g, b, 255] }).collect();
    take(&mut ui, Ok(FramePixels { width: 2400, height: 1600, scale: 1.0, rgba }));
    assert!(heard(&ui, "Das Bild ist da."), "{}", ui.tree());
    draw(&mut ui, 1, [100.0, 100.0], [700.0, 500.0]);
    for text in ["Bild bearbeiten", "Pfeil", "Zieh zum Ziel."] { assert!(says(&ui, text), "{text}") }
    assert!(heard(&ui, "Der Pfeil ist im Bild."), "{}", ui.tree());
    undo(&mut ui);
    assert!(heard(&ui, "Der Pfeil ist weg."), "{}", ui.tree());
    add(&mut ui);
    assert!(says(&ui, "screenshot.png hat mehr als 10 MB. Schneide es zu."));
}
