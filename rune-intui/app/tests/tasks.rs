//! The indicator and the popup of the background tasks, driven without a window. The tasks run on real threads.
use rune::{App, AppSpec, Color, Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, row};
use ruwel::theme::{AppTexts, Plural, TaskTexts, Texts};
use ruwel::{AccessibilityValue, ButtonKind, HasIx, Icons, Ix, Theme, button, icons::Embedded, popup::{headless_host, native_border}};
use ruwel_app::tasks::{CANCEL, HIDE, POPUP, SHOW, TaskList, cancel_key, poll, task_indicator, task_popup};
use ruwel_app_core::tasks::{Outcome, Task, TaskId, connect};
use ruwel_test::{TestWindow, Ui};
use serde_json::Value;
use std::{sync::{Arc, mpsc::{self, Receiver, Sender}}, thread::sleep, time::{Duration, Instant}};

mod pixels;

struct State { ix: Ix, icons: Icons, list: TaskList<State>, ended: Vec<String>, other: u32, dark: bool, texts: AppTexts }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
type Rt = Runtime<State>;
const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s.dark || cx.env().system_dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    col().w_full().h_full().fill(t.global_colors.panel_background).justify_between()
        .child(row().child(button(s, &t, "other", "Other", ButtonKind::Outlined, true, |s: &mut State| s.other += 1)))
        .child(row().w_full().justify_end().children(task_indicator(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list)))
        .children(task_popup(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list))
}

fn start() -> Rt { start_in((900.0, 700.0)) }
fn start_in(size: (f32, f32)) -> Rt {
    let mut rt = app(size).headless_runtime(size, Env::new(false, 2.0));
    headless_host(&mut rt);
    settle(&mut rt);
    rt
}
fn app(size: (f32, f32)) -> App<State> {
    let state = || State { ix: Ix::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(), list: TaskList::default(), ended: Vec::new(), other: 0, dark: false, texts: AppTexts::default() };
    let app = ruwel::fonts::app(AppSpec { poll: Some(|s: &mut State, _, tx| poll(s, tx, |s| &mut s.list)), ..AppSpec::new("Test", size, state, view) });
    connect(&app, |s| &mut s.list.tasks);
    app
}

fn settle(rt: &mut Rt) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
/// Draws until this is true.
#[track_caller]
fn wait(rt: &mut Rt, what: impl Fn(&Rt) -> bool) {
    let start = Instant::now();
    while !what(rt) {
        assert!(start.elapsed() < Duration::from_secs(20), "it takes too long");
        settle(rt);
        sleep(Duration::from_millis(1));
    }
    settle(rt);
}
#[track_caller]
fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn key(rt: &mut Rt, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}
fn focused(rt: &Rt) -> String { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default() }
fn shows(rt: &Rt, text: &str) -> bool { rt.elements().iter().any(|e| e.text.as_deref() == Some(text)) }

/// A task that ends when the test says so, or when it is cancelled.
fn task(rt: &mut Rt, title: &str, report: impl FnOnce(&Task) + Send + 'static) -> (TaskId, Sender<()>) {
    let (finish, finished): (_, Receiver<()>) = mpsc::channel();
    let id = rt.state.list.tasks.start(title, move |task| {
        report(task);
        while finished.recv_timeout(Duration::from_millis(1)).is_err() { task.check()? }
        Ok(())
    }, |s: &mut State, outcome: Outcome<()>, _| s.ended.push(format!("{outcome:?}")));
    rt.invalidate();
    settle(rt);
    (id, finish)
}
#[track_caller]
fn finish(rt: &mut Rt, task: &Sender<()>) {
    let before = rt.state.ended.len();
    task.send(()).unwrap();
    wait(rt, |rt| rt.state.ended.len() > before);
}

/// The nodes of the accessibility tree with this role: their names and values.
fn nodes(rt: &Rt, role: &str) -> Vec<(String, Value)> {
    fn walk(node: &Value, role: &str, found: &mut Vec<(String, Value)>) {
        match node {
            Value::Object(fields) => {
                if fields.get("role").and_then(Value::as_str) == Some(role) { found.push((fields.get("name").and_then(Value::as_str).unwrap_or_default().to_owned(), node.clone())) }
                for child in fields.values() { walk(child, role, found) }
            }
            Value::Array(nodes) => for child in nodes { walk(child, role, found) },
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(&rt.accessibility_value(), role, &mut found);
    found
}
fn names(rt: &Rt, role: &str) -> Vec<String> { nodes(rt, role).into_iter().map(|(name, _)| name).collect() }

#[test]
fn the_indicator_shows_the_oldest_task_and_how_many_more() {
    let mut rt = start();
    assert!(rt.find("tasks").is_none());
    let (_, first) = task(&mut rt, "Copy files", |task| task.report(0.4, "4 of 10"));
    wait(&mut rt, |rt| shows(rt, "Copy files: 4 of 10"));
    assert!(!shows(&rt, "+1"));
    assert_eq!(names(&rt, "button"), ["Other", "Background tasks: Copy files: 4 of 10", "Cancel Copy files"]);
    let (_, second) = task(&mut rt, "Upload", |_| {});
    assert!(shows(&rt, "+1"));
    assert_eq!(names(&rt, "button")[1], "Background tasks: Copy files: 4 of 10, and 1 more");
    finish(&mut rt, &first);
    assert!(shows(&rt, "Upload") && !shows(&rt, "+1"));
    finish(&mut rt, &second);
    assert!(rt.find("tasks").is_none());
}

#[test]
fn the_app_translates_the_indicator_and_the_list() {
    let mut rt = start();
    rt.state.texts.tasks = TaskTexts {
        title: "Attività".into(), hide: "Nascondi".into(), cancel: "Annulla {task}".into(), stopping: "In arresto…".into(), stopping_task: "In arresto: {task}".into(),
        progress: "{progress} di {task}".into(), indicator: "Attività: {task}".into(), indicator_more: Plural::new("Altre {count} dopo {task}"),
    };
    // A value with braces is not a place for another value.
    // It sees the cancel only when the test lets it.
    let (go, wait_for) = mpsc::channel::<()>();
    let (copy, _finish) = task(&mut rt, "Copia {progress}", move |task| { task.report(0.4, "4 {count}"); let _ = wait_for.recv(); });
    wait(&mut rt, |rt| rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.contains("4 {count}"))));
    assert_eq!(names(&rt, "button"), ["Other", "Attività: 4 {count} di Copia {progress}", "Annulla Copia {progress}"]);
    let (_, send) = task(&mut rt, "Invio", |_| {});
    assert_eq!(names(&rt, "button")[1], "Altre 1 dopo 4 {count} di Copia {progress}");
    click(&mut rt, SHOW);
    assert!(shows(&rt, "Attività") && names(&rt, "button").contains(&"Nascondi".to_owned()), "{:?}", names(&rt, "button"));
    assert!(names(&rt, "group").contains(&"Attività".to_owned()), "{:?}", names(&rt, "group"));
    rt.state.list.tasks.cancel(copy);
    rt.invalidate();
    settle(&mut rt);
    assert!(shows(&rt, "In arresto…") && shows(&rt, "In arresto: Copia {progress}"));
    go.send(()).unwrap();
    finish(&mut rt, &send);
}

/// The language says which form a count needs. For a form that is left out, `other` shows.
#[test]
fn a_count_has_the_form_of_its_language() {
    let mut rt = start();
    rt.state.texts = AppTexts { language: "pl".into(), tasks: TaskTexts { indicator_more: Plural { few: Some("{count} inne".into()), ..Plural::new("{count} innych") }, ..TaskTexts::default() }, ..AppTexts::default() };
    let _first = task(&mut rt, "A", |_| {});
    let mut running = Vec::new();
    let mut seen = Vec::new();
    for more in 1..=5 {
        running.push(task(&mut rt, "B", |_| {}));
        if [2, 5].contains(&more) { seen.push(names(&rt, "button")[1].clone()) }
    }
    assert_eq!(seen, ["2 inne", "5 innych"]);
}

#[test]
fn the_indicator_gets_narrower_in_a_narrow_window() {
    for (width, narrow) in [(900.0, false), (300.0, true)] {
        let mut rt = start_in((width, 400.0));
        let (_, one) = task(&mut rt, "Copy the files of the project to the other computer", |_| {});
        let (_, two) = task(&mut rt, "Upload", |_| {});
        let rect = |rt: &Rt, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect;
        let (all, show, cancel) = (rect(&rt, "tasks"), rect(&rt, SHOW), rect(&rt, CANCEL));
        assert!(all[0] >= 0.0 && cancel[0] + cancel[2] <= width, "{all:?} {cancel:?}");
        assert_eq!(cancel[2], 24.0, "only the text gets narrower");
        assert_eq!(show[2] < 200.0, narrow, "{show:?}");
        let found = ruwel::layout_lint::lint_runtime(&rt, (width, 400.0));
        assert!(found.iter().all(|v| !["clip", "escape", "offscreen", "text-overlap", "control-overlap"].contains(&v.rule.as_str())), "{found:?}");
        for task in [one, two] { finish(&mut rt, &task) }
    }
}

#[test]
fn a_screen_reader_gets_the_progress() {
    let mut rt = start();
    let _first = task(&mut rt, "Copy files", |task| task.report(0.4, "4 of 10"));
    wait(&mut rt, |rt| shows(rt, "Copy files: 4 of 10"));
    let bars = nodes(&rt, "progress-indicator");
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].0, "Copy files");
    assert!(bars[0].1.to_string().contains("40"), "{}", bars[0].1);
    let _second = task(&mut rt, "Index", |_| {});
    click(&mut rt, SHOW);
    assert_eq!(names(&rt, "progress-indicator"), ["Copy files", "Copy files", "Index"]);
    let unknown = nodes(&rt, "progress-indicator").pop().unwrap().1;
    assert!(!unknown.to_string().contains("value"), "nobody knows how far it is: {unknown}");
}

#[test]
fn the_buttons_cancel_their_task() {
    let mut rt = start();
    let (_, _first) = task(&mut rt, "First", |_| {});
    let (second, _second) = task(&mut rt, "Second", |_| {});
    click(&mut rt, SHOW);
    click(&mut rt, &cancel_key(second));
    wait(&mut rt, |rt| rt.state.ended.len() == 1);
    assert_eq!(rt.state.list.tasks.running().iter().map(|task| task.title()).collect::<Vec<_>>(), ["First"]);
    click(&mut rt, CANCEL);
    wait(&mut rt, |rt| rt.state.ended.len() == 2);
    assert_eq!(rt.state.ended, ["Cancelled", "Cancelled"]);
}

/// The work can need time to stop.
#[test]
fn a_task_that_is_stopping_says_so() {
    let mut rt = start();
    let (go, wait_for) = mpsc::channel::<()>();
    let (id, _finish) = task(&mut rt, "Copy files", move |_| { let _ = wait_for.recv(); });
    click(&mut rt, SHOW);
    click(&mut rt, CANCEL);
    assert!(shows(&rt, "Stopping: Copy files") && shows(&rt, "Stopping…"));
    for key in [CANCEL.to_owned(), cancel_key(id)] { assert!(rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&key)).unwrap().disabled, "{key}") }
    go.send(()).unwrap();
    wait(&mut rt, |rt| rt.state.ended == ["Cancelled"]);
}

#[test]
fn the_popup_is_a_native_window_that_leaves_the_window_usable() {
    let mut rt = start();
    let _first = task(&mut rt, "First", |_| {});
    click(&mut rt, SHOW);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("rune.native_popup/tasks.popup")), "a window of its own");
    // The order of a native host: first the press outside the popup, then the press in the window.
    let (x, y) = rt.find("other").unwrap();
    rt.pointer_move(x, y);
    rt.popup_turn();
    assert!(!rt.popup_outside_press(), "the press reaches the window");
    rt.deliver_popup_events();
    click(&mut rt, "other");
    assert_eq!(rt.state.other, 1);
    assert!(rt.find(POPUP).is_some(), "it stays open");
    assert_eq!(focused(&rt), "other");
    // The focus is in the window, so the keys go there.
    key(&mut rt, Key::Text(" ".into()), Mods::NONE);
    assert_eq!(rt.state.other, 2);
    click(&mut rt, SHOW);
    assert!(rt.find(POPUP).is_none());
}

#[test]
fn the_keyboard_reaches_each_button_and_escape_gives_the_focus_back() {
    let mut rt = start();
    let (first, _first) = task(&mut rt, "First", |_| {});
    let (second, _second) = task(&mut rt, "Second", |_| {});
    let (first, second) = (cancel_key(first), cancel_key(second));
    for _ in 0..2 { key(&mut rt, Key::Tab, Mods::NONE) }
    assert_eq!(focused(&rt), SHOW);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(focused(&rt), HIDE);
    for want in [&first, &second, HIDE, &first] { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), *want) }
    for want in [HIDE, &second, &first] { key(&mut rt, Key::Tab, SHIFT); assert_eq!(focused(&rt), *want) }
    key(&mut rt, Key::Text(" ".into()), Mods::NONE);
    wait(&mut rt, |rt| rt.state.ended == ["Cancelled"]);
    assert_eq!(focused(&rt), second, "the next button gets the focus of the one that went");
    key(&mut rt, Key::Escape, Mods::NONE);
    assert!(rt.find(POPUP).is_none());
    assert_eq!(focused(&rt), SHOW);
}

/// The user is in the popup, and the last task ends by itself.
#[test]
fn the_popup_closes_after_the_last_task() {
    let mut rt = start();
    let (_, first) = task(&mut rt, "First", |_| {});
    click(&mut rt, "other");
    // Opened with the keys, from the button that the focus comes back to.
    key(&mut rt, Key::Tab, Mods::NONE);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(focused(&rt), HIDE);
    finish(&mut rt, &first);
    assert!(rt.find(POPUP).is_none() && rt.find("tasks").is_none());
    let _second = task(&mut rt, "Second", |_| {});
    assert!(rt.find(POPUP).is_none(), "a new task does not open it");
}

/// Red, green, blue and opacity from 0 to 255, as on the screen.
type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// A drawn rectangle: its size in points, its fill, and the width and the colour of its border.
type Shape = ([f32; 2], Rgba, f32, Rgba);
/// What the window and its popups draw: the rectangles, and the colours of the text.
fn drawing(rt: &Rt) -> (Vec<Shape>, Vec<Rgba>) {
    let drawn = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    let of = |kind| rt.instances.iter().filter(move |i| i.params[1] == kind);
    let shapes = of(rune::render::KIND_RECT).map(|i| ([i.rect[2] / 2.0, i.rect[3] / 2.0], drawn(i.fill), i.params[0] / 2.0, drawn(i.border))).collect();
    (shapes, of(rune::render::KIND_GLYPH).map(|i| drawn(i.fill)).collect())
}

/// The sizes and the colours of the bars, the panel, its lines and its text, in both themes.
#[test]
fn the_controls_are_drawn_in_the_colours_of_the_theme() {
    for dark in [false, true] {
        let mut rt = start();
        rt.update(|s, _| s.dark = dark);
        let _first = task(&mut rt, "Copy files", |task| task.report(0.25, "1 of 4"));
        wait(&mut rt, |rt| shows(rt, "Copy files: 1 of 4"));
        let t = theme(dark);
        let (track, progress) = (colour(t.horizontal_progress_bar.colors.track), colour(t.horizontal_progress_bar.colors.progress));
        let height = t.horizontal_progress_bar.metrics.min_height;
        let bars = |rt: &Rt| drawing(rt).0.into_iter().filter(|(_, fill, ..)| [track, progress].contains(fill)).map(|(size, fill, ..)| (size, fill)).collect::<Vec<_>>();
        assert_eq!(bars(&rt), [([104.0, height], track), ([26.0, height], progress)], "dark: {dark}");

        let _second = task(&mut rt, "Index", |_| {});
        click(&mut rt, SHOW);
        let width = 360.0 - 2.0 * 13.0 - 10.0 - 24.0;
        // Nobody knows how far the second task is, so its bar has only moving colours on its track.
        assert_eq!(bars(&rt)[2..], [([width, height], track), ([width / 4.0, height], progress), ([width, height], track)], "dark: {dark}");
        let (shapes, text) = drawing(&rt);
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
        let app = app(SIZE);
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if connected { ruwel::shared_popup::connect(app) } else { app });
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
        assert_eq!(ruwel::shared_popup::id::<State>(POPUP).is_some(), connected, "Rune's host shows it");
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
    pixels::same((900.0, 700.0), || app((900.0, 700.0)), &[(POPUP, |ui: &mut Ui<State>| {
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
