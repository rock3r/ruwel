//! The indicator and the popup of the background tasks, driven without a window, with either popup host. The tasks run on real threads.
use rune::{App, AppSpec, Color, Cx, El, col, render::Kind, row};
use ruwel::theme::{AppTexts, Plural, TaskTexts, Texts};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, icons::Embedded, popup::native_border, shared_popup};
use ruwel_app::tasks::{CANCEL, HIDE, POPUP, SHOW, TaskList, cancel_key, poll, task_indicator, task_popup};
use ruwel_app_core::tasks::{Outcome, Task, TaskId, connect};
use ruwel_test::{TestWindow, Ui, key, role, text};
use std::{sync::{Arc, mpsc::{self, Receiver, Sender}}, thread::sleep, time::{Duration, Instant}};

mod pixels;

struct State { ix: Ix, icons: Icons, list: TaskList<State>, ended: Vec<String>, other: u32, dark: bool, texts: AppTexts }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
type Window = Ui<State>;

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s.dark || cx.env().system_dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    col().w_full().h_full().fill(t.global_colors.panel_background).justify_between()
        .child(row().child(button(s, &t, "other", "Other", ButtonKind::Outlined, true, |s: &mut State| s.other += 1)))
        .child(row().w_full().justify_end().children(task_indicator(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list)))
        .children(task_popup(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list))
}

fn start() -> Window { start_in((900.0, 700.0)) }
fn start_in(size: (f32, f32)) -> Window {
    let mut ui = TestWindow::new(size.0, size.1).open_app(app(size));
    // The bar of a task that has not said how far it is moves without an end.
    ui.allow_endless_motion(true);
    ui
}
fn app(size: (f32, f32)) -> App<State> { app_with(ruwel::fonts::app, size) }
/// With the patches, to compare them with Rune's host.
fn patched(size: (f32, f32)) -> App<State> { app_with(ruwel::fonts::app_with_patches, size) }
fn app_with(make: fn(AppSpec<State>) -> App<State>, size: (f32, f32)) -> App<State> {
    let state = || State { ix: Ix::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(), list: TaskList::default(), ended: Vec::new(), other: 0, dark: false, texts: AppTexts::default() };
    let app = make(AppSpec { poll: Some(|s: &mut State, _, tx| poll(s, tx, |s| &mut s.list)), ..AppSpec::new("Test", size, state, view) });
    connect(&app, |s| &mut s.list.tasks);
    app
}

/// Draws until this is true.
#[track_caller]
fn wait(ui: &mut Window, what: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !what(ui) {
        assert!(start.elapsed() < Duration::from_secs(20), "it takes too long");
        ui.advance(0.02);
        sleep(Duration::from_millis(1));
    }
    ui.settle();
}

/// A task that ends when the test says so, or when it is cancelled.
fn task(ui: &mut Window, title: &str, report: impl FnOnce(&Task) + Send + 'static) -> (TaskId, Sender<()>) {
    let (finish, finished): (_, Receiver<()>) = mpsc::channel();
    let id = ui.rt.state.list.tasks.start(title, move |task| {
        report(task);
        while finished.recv_timeout(Duration::from_millis(1)).is_err() { task.check()? }
        Ok(())
    }, |s: &mut State, outcome: Outcome<()>, _| s.ended.push(format!("{outcome:?}")));
    ui.rt.invalidate();
    ui.settle();
    (id, finish)
}
#[track_caller]
fn finish(ui: &mut Window, task: &Sender<()>) {
    let before = ui.rt.state.ended.len();
    task.send(()).unwrap();
    wait(ui, |ui| ui.rt.state.ended.len() > before);
}

/// What a screen reader says for each button.
fn buttons(ui: &Window) -> Vec<String> { ui.all(key("*")).into_iter().filter(|e| e.role == "button").map(|e| e.name).collect() }

#[test]
fn the_indicator_shows_the_oldest_task_and_how_many_more() {
    let mut ui = start();
    assert!(!ui.has("tasks"));
    let (_, first) = task(&mut ui, "Copy files", |task| task.report(0.4, "4 of 10"));
    wait(&mut ui, |ui| ui.has(text("Copy files: 4 of 10")));
    assert!(!ui.has(text("+1")));
    assert_eq!(buttons(&ui), ["Other", "Background tasks: Copy files: 4 of 10", "Cancel Copy files"]);
    let (_, second) = task(&mut ui, "Upload", |_| {});
    assert!(ui.has(text("+1")));
    assert_eq!(buttons(&ui)[1], "Background tasks: Copy files: 4 of 10, and 1 more");
    finish(&mut ui, &first);
    assert!(ui.has(text("Upload")) && !ui.has(text("+1")));
    finish(&mut ui, &second);
    assert!(!ui.has("tasks"));
}

#[test]
fn the_app_translates_the_indicator_and_the_list() {
    let mut ui = start();
    ui.rt.state.texts.tasks = TaskTexts {
        title: "Attività".into(), hide: "Nascondi".into(), cancel: "Annulla {task}".into(), stopping: "In arresto…".into(), stopping_task: "In arresto: {task}".into(),
        progress: "{progress} di {task}".into(), indicator: "Attività: {task}".into(), indicator_more: Plural::new("Altre {count} dopo {task}"),
    };
    // A value with braces is not a place for another value.
    // It sees the cancel only when the test lets it.
    let (go, wait_for) = mpsc::channel::<()>();
    let (copy, _finish) = task(&mut ui, "Copia {progress}", move |task| { task.report(0.4, "4 {count}"); let _ = wait_for.recv(); });
    wait(&mut ui, |ui| ui.has(text("4 {count} di Copia {progress}")));
    assert_eq!(buttons(&ui), ["Other", "Attività: 4 {count} di Copia {progress}", "Annulla Copia {progress}"]);
    let (_, send) = task(&mut ui, "Invio", |_| {});
    assert_eq!(buttons(&ui)[1], "Altre 1 dopo 4 {count} di Copia {progress}");
    ui.click(SHOW);
    assert!(ui.has(text("Attività")) && buttons(&ui).contains(&"Nascondi".to_owned()), "{:?}", buttons(&ui));
    assert!(ui.has(role("group", "Attività")), "{}", ui.tree());
    ui.rt.state.list.tasks.cancel(copy);
    ui.rt.invalidate();
    ui.settle();
    assert!(ui.has(text("In arresto…")) && ui.has(text("In arresto: Copia {progress}")));
    go.send(()).unwrap();
    finish(&mut ui, &send);
}

/// The language says which form a count needs. For a form that is left out, `other` shows.
#[test]
fn a_count_has_the_form_of_its_language() {
    let mut ui = start();
    ui.rt.state.texts = AppTexts { language: "pl".into(), tasks: TaskTexts { indicator_more: Plural { few: Some("{count} inne".into()), ..Plural::new("{count} innych") }, ..TaskTexts::default() }, ..AppTexts::default() };
    let _first = task(&mut ui, "A", |_| {});
    let mut running = Vec::new();
    let mut seen = Vec::new();
    for more in 1..=5 {
        running.push(task(&mut ui, "B", |_| {}));
        if [2, 5].contains(&more) { seen.push(buttons(&ui)[1].clone()) }
    }
    assert_eq!(seen, ["2 inne", "5 innych"]);
}

#[test]
fn the_indicator_gets_narrower_in_a_narrow_window() {
    for (width, narrow) in [(900.0, false), (300.0, true)] {
        let mut ui = start_in((width, 400.0));
        let (_, one) = task(&mut ui, "Copy the files of the project to the other computer", |_| {});
        let (_, two) = task(&mut ui, "Upload", |_| {});
        let rect = |ui: &Window, key: &str| ui.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect;
        let (all, show, cancel) = (rect(&ui, "tasks"), rect(&ui, SHOW), rect(&ui, CANCEL));
        assert!(all[0] >= 0.0 && cancel[0] + cancel[2] <= width, "{all:?} {cancel:?}");
        assert_eq!(cancel[2], 24.0, "only the text gets narrower");
        assert_eq!(show[2] < 200.0, narrow, "{show:?}");
        let found = ruwel::layout_lint::lint_runtime(&ui.rt, (width, 400.0));
        assert!(found.iter().all(|v| !["clip", "escape", "offscreen", "text-overlap", "control-overlap"].contains(&v.rule.as_str())), "{found:?}");
        for task in [one, two] { finish(&mut ui, &task) }
    }
}

#[test]
fn a_screen_reader_gets_the_progress() {
    let mut ui = start();
    let _first = task(&mut ui, "Copy files", |task| task.report(0.4, "4 of 10"));
    wait(&mut ui, |ui| ui.has(text("Copy files: 4 of 10")));
    assert_eq!(ui.get(role("progress-indicator", "Copy files")).value, "40");
    let _second = task(&mut ui, "Index", |_| {});
    ui.click(SHOW);
    assert_eq!(ui.all(role("progress-indicator", "Copy files")).len(), 2, "in the window and in the popup");
    assert_eq!(ui.get(role("progress-indicator", "Index")).value, "", "nobody knows how far it is");
}

#[test]
fn the_buttons_cancel_their_task() {
    let mut ui = start();
    let (_, _first) = task(&mut ui, "First", |_| {});
    let (second, _second) = task(&mut ui, "Second", |_| {});
    ui.click(SHOW);
    ui.click(cancel_key(second));
    wait(&mut ui, |ui| ui.rt.state.ended.len() == 1);
    assert_eq!(ui.rt.state.list.tasks.running().iter().map(|task| task.title()).collect::<Vec<_>>(), ["First"]);
    ui.click(CANCEL);
    wait(&mut ui, |ui| ui.rt.state.ended.len() == 2);
    assert_eq!(ui.rt.state.ended, ["Cancelled", "Cancelled"]);
}

/// The work can need time to stop.
#[test]
fn a_task_that_is_stopping_says_so() {
    let mut ui = start();
    let (go, wait_for) = mpsc::channel::<()>();
    let (id, _finish) = task(&mut ui, "Copy files", move |_| { let _ = wait_for.recv(); });
    ui.click(SHOW);
    ui.click(CANCEL);
    assert!(ui.has(text("Stopping: Copy files")) && ui.has(text("Stopping…")));
    for key in [CANCEL.to_owned(), cancel_key(id)] { assert!(ui.get(&key).is("disabled"), "{key}") }
    go.send(()).unwrap();
    wait(&mut ui, |ui| ui.rt.state.ended == ["Cancelled"]);
}

#[test]
fn the_popup_is_a_native_window_that_leaves_the_window_usable() {
    let mut ui = start();
    let _first = task(&mut ui, "First", |_| {});
    ui.click(SHOW);
    assert!(ui.popup_pictures().contains_key(POPUP), "a window of its own");
    // The order of a native host: first the press outside the popup, then the press in the window.
    ui.hover("other");
    ui.rt.popup_turn();
    assert!(!ui.rt.popup_outside_press(), "the press reaches the window");
    ui.rt.deliver_popup_events();
    ui.click("other");
    assert_eq!(ui.rt.state.other, 1);
    assert!(ui.has(POPUP), "it stays open");
    assert_eq!(ui.focused().as_deref(), Some("other"));
    // The focus is in the window, so the keys go there.
    ui.press("space");
    assert_eq!(ui.rt.state.other, 2);
    ui.click(SHOW);
    assert!(!ui.has(POPUP));
}

#[test]
fn the_keyboard_reaches_each_button_and_escape_gives_the_focus_back() {
    let mut ui = start();
    let (first, _first) = task(&mut ui, "First", |_| {});
    let (second, _second) = task(&mut ui, "Second", |_| {});
    let (first, second) = (cancel_key(first), cancel_key(second));
    for _ in 0..2 { ui.press("tab") }
    assert_eq!(ui.focused().as_deref(), Some(SHOW));
    ui.press("enter");
    assert_eq!(ui.focused().as_deref(), Some(HIDE));
    for want in [first.as_str(), &second, HIDE, &first] { ui.press("tab"); assert_eq!(ui.focused().as_deref(), Some(want)) }
    for want in [HIDE, second.as_str(), &first] { ui.press("shift+tab"); assert_eq!(ui.focused().as_deref(), Some(want)) }
    ui.press("space");
    wait(&mut ui, |ui| ui.rt.state.ended == ["Cancelled"]);
    assert_eq!(ui.focused().as_deref(), Some(second.as_str()), "the next button gets the focus of the one that went");
    ui.press("escape");
    assert!(!ui.has(POPUP));
    assert_eq!(ui.focused().as_deref(), Some(SHOW));
}

/// The user is in the popup, and the last task ends by itself.
#[test]
fn the_popup_closes_after_the_last_task() {
    let mut ui = start();
    let (_, first) = task(&mut ui, "First", |_| {});
    ui.click("other");
    // Opened with the keys, from the button that the focus comes back to.
    ui.press("tab");
    ui.press("enter");
    assert_eq!(ui.focused().as_deref(), Some(HIDE));
    finish(&mut ui, &first);
    assert!(!ui.has(POPUP) && !ui.has("tasks"));
    let _second = task(&mut ui, "Second", |_| {});
    assert!(!ui.has(POPUP), "a new task does not open it");
}

/// Red, green, blue and opacity from 0 to 255, as on the screen.
type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// A drawn rectangle: its size in points, its fill, and the width and the colour of its border.
type Shape = ([f32; 2], Rgba, f32, Rgba);
/// What the window and then its popups draw: the rectangles, and the colours of the text. A popup of Rune's host has a drawing of its own.
fn drawing(ui: &Window) -> (Vec<Shape>, Vec<Rgba>) {
    let drawn = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    let popup = shared_popup::host_in(&ui.rt.state).and_then(|host| host.popup_scene(shared_popup::id(&ui.rt.state, POPUP)?));
    let all: Vec<_> = ui.rt.instances.iter().chain(popup.iter().flat_map(|scene| scene.instances)).collect();
    let of = |kind| all.iter().filter(move |i| i.kind() == Some(kind));
    let shapes = of(Kind::Rect).map(|i| ([i.rect[2] / 2.0, i.rect[3] / 2.0], drawn(i.fill), i.params[0] / 2.0, drawn(i.border))).collect();
    (shapes, of(Kind::Glyph).map(|i| drawn(i.fill)).collect())
}

/// The sizes and the colours of the bars, the panel, its lines and its text, in both themes.
#[test]
fn the_controls_are_drawn_in_the_colours_of_the_theme() {
    for dark in [false, true] {
        let mut ui = start();
        ui.update(|s, _| s.dark = dark);
        let _first = task(&mut ui, "Copy files", |task| task.report(0.25, "1 of 4"));
        wait(&mut ui, |ui| ui.has(text("Copy files: 1 of 4")));
        let t = theme(dark);
        let (track, progress) = (colour(t.horizontal_progress_bar.colors.track), colour(t.horizontal_progress_bar.colors.progress));
        let height = t.horizontal_progress_bar.metrics.min_height;
        let bars = |ui: &Window| drawing(ui).0.into_iter().filter(|(_, fill, ..)| [track, progress].contains(fill)).map(|(size, fill, ..)| (size, fill)).collect::<Vec<_>>();
        assert_eq!(bars(&ui), [([104.0, height], track), ([26.0, height], progress)], "dark: {dark}");

        let _second = task(&mut ui, "Index", |_| {});
        ui.click(SHOW);
        let width = 360.0 - 2.0 * 13.0 - 10.0 - 24.0;
        // Nobody knows how far the second task is, so its bar has only moving colours on its track.
        assert_eq!(bars(&ui)[2..], [([width, height], track), ([width / 4.0, height], progress), ([width, height], track)], "dark: {dark}");
        let (shapes, text) = drawing(&ui);
        let border = native_border(&t);
        let panel = shapes.iter().find(|(size, fill, ..)| size[0] == 360.0 && *fill == colour(t.popup_container.colors.background)).expect("the panel");
        let lines = shapes.iter().filter(|(size, fill, ..)| *size == [360.0, t.divider.metrics.thickness] && *fill == colour(t.divider.color)).count();
        assert_eq!(lines, 1, "a line between the two tasks");
        if border.0 > 0.0 {
            let line = shapes.iter().position(|(size, fill, ..)| *size == [360.0, t.divider.metrics.thickness] && *fill == colour(t.divider.color));
            let around = shapes.iter().position(|(size, _, width, color)| *size == panel.0 && (*width, *color) == (border.0, colour(border.1)));
            assert!(around > line, "the border is over the line: {around:?} {line:?}");
        }
        // "Other", "Copy files: 1 of 4", "Background tasks", "Copy files" and "Index", then "+1" and "1 of 4".
        let letters = |c: Color| text.iter().filter(|drawn| **drawn == colour(c)).count();
        assert_eq!((letters(t.content_color), letters(t.global_colors.text.info)), (5 + 14 + 15 + 9 + 5, 2 + 4), "dark: {dark}");
    }
}

#[test]
fn the_popup_works_the_same_with_runes_own_popup_host() {
    const SIZE: (f32, f32) = (900.0, 700.0);
    #[track_caller]
    fn wait(ui: &mut Ui<State>, what: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !what(&ui.rt.state) {
            assert!(start.elapsed() < Duration::from_secs(20), "it takes too long");
            ui.advance(0.02);
            sleep(Duration::from_millis(1));
        }
        ui.advance(0.1);
    }
    let steps = |connected: bool| {
        let app = patched(SIZE);
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if connected { shared_popup::connect(app) } else { app });
        let (report, reports): (_, Receiver<f32>) = mpsc::channel();
        let (mut ids, mut ends) = (vec![], vec![]);
        for (i, mut reports) in [Some(reports), None, None].into_iter().enumerate() {
            let (end, ended) = mpsc::channel::<()>();
            ids.push(ui.rt.state.list.tasks.start(format!("Task {i}"), move |task| {
                task.report(0.25, "1 of 4");
                while ended.recv_timeout(Duration::from_millis(1)).is_err() {
                    task.check()?;
                    if let Some(at) = reports.as_mut().and_then(|reports| reports.try_recv().ok()) { task.report(at, "more") }
                }
                Ok(())
            }, |s: &mut State, outcome: Outcome<()>, _| s.ended.push(format!("{outcome:?}"))));
            ends.push(end);
        }
        // A task that has not reported yet has a bar that moves without an end.
        ui.allow_endless_motion(true);
        ui.update(|_, _| {});
        wait(&mut ui, |s| s.list.tasks.running().iter().all(|task| task.progress().text == "1 of 4"));
        ui.allow_endless_motion(false);
        let mut seen = vec![];
        let mut see = |ui: &Ui<State>| seen.push((ui.tree(), ui.focused(), ui.has(POPUP).then(|| ui.get(POPUP).bounds), ui.rt.state.other));
        // Opened with the keys, from the button that gets the focus back.
        for keys in ["tab", "tab", "enter"] { ui.press(keys); }
        assert_eq!(shared_popup::id(&ui.rt.state, POPUP).is_some(), connected, "Rune's host shows it");
        see(&ui);
        for keys in ["tab", "tab", "tab", "tab", "shift+tab", "shift+tab"] { ui.press(keys); see(&ui); }
        report.send(0.5).unwrap();
        wait(&mut ui, |s| s.list.tasks.running()[0].progress().text == "more");
        see(&ui);
        // The focus is on the button of the second task, which goes with it.
        ui.press("space");
        wait(&mut ui, |s| s.ended.len() == 1);
        see(&ui);
        // The window stays usable, and the popup open.
        ui.click("other");
        ui.press("space");
        see(&ui);
        ui.click(&*cancel_key(ids[2]));
        wait(&mut ui, |s| s.ended.len() == 2);
        see(&ui);
        ui.press("escape");
        see(&ui);
        ui.click(SHOW);
        see(&ui);
        // The last task ends by itself.
        ends[0].send(()).unwrap();
        wait(&mut ui, |s| s.ended.len() == 3);
        see(&ui);
        seen
    };
    // The thread stays connected after the second one.
    let (patched, shared) = (steps(false), steps(true));
    for (i, (shared, patched)) in shared.iter().zip(&patched).enumerate() { assert_eq!(shared, patched, "step {i}"); }
}

#[test]
fn the_popup_is_drawn_the_same_with_runes_own_popup_host() {
    pixels::same((900.0, 700.0), || patched((900.0, 700.0)), &[(POPUP, |ui: &mut Ui<State>| {
        for title in ["Copy files", "Index"] {
            ui.rt.state.list.tasks.start(title, |task| {
                task.report(0.25, "1 of 4");
                loop { task.check()?; sleep(Duration::from_millis(1)) }
                #[allow(unreachable_code)]
                Ok(())
            }, |_: &mut State, _: Outcome<()>, _| {});
        }
        let start = Instant::now();
        while !ui.rt.state.list.tasks.running().iter().all(|task| task.progress().text == "1 of 4") {
            assert!(start.elapsed() < Duration::from_secs(20), "it takes too long");
            ui.advance(0.02);
            sleep(Duration::from_millis(1));
        }
        ui.click(SHOW);
    })]);
}
