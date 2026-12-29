//! The profiler panel, without a window, with recordings that the test makes up.
use rune::{Cx, El, col, time::{Instant, now}};
use ruwel::{HasIx, Ix, Theme, view_times::Build};
use ruwel_app::profiler::{ALL, Profiler, RECORD, SLOWEST, Session, TIMELINE, profiler};
use ruwel_app_core::profiler::{Frame, Part, Recorded};
use ruwel_test::{TestWindow, Ui, text};
use std::{panic::Location, time::Duration};

#[derive(Default)]
struct App { ix: Ix, profiler: Profiler }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(app: &App, _: &mut Cx<App>) -> El {
    let t = Theme::light();
    col().w_full().h_full().fill(t.global_colors.panel_background).padding(12.0).child(profiler(app, &t, &app.profiler, |app: &mut App| &mut app.profiler))
}

fn open(session: Session) -> Ui<App> { TestWindow::new(700.0, 500.0).open(App { profiler: Profiler::with_session(session), ..App::default() }, view) }

const MS: Duration = Duration::from_millis(1);

fn build(name: &str, place: &'static Location<'static>, at: Instant, own: Duration) -> Build { Build { name: name.into(), place: place.into(), at, own } }

/// A frame each 20 ms. Frame `i` has a view of `views[i]` ms, a layout of 1 ms, and 5 ms of waiting.
fn session(views: &[u32]) -> Session {
    let start = now();
    let frames: Vec<Frame> = views.iter().enumerate().map(|(i, &ms)| {
        let mut parts = [Duration::ZERO; 7];
        parts[Part::View as usize] = MS * ms;
        parts[Part::Layout as usize] = MS;
        parts[Part::Display as usize] = MS * 5;
        let start = start + MS * 20 * i as u32;
        Frame { start, end: start + parts.iter().sum::<Duration>(), parts, since_input: (i == 0).then_some(MS * 9) }
    }).collect();
    Session { recorded: Recorded { start, end: start + MS * 20 * views.len() as u32, frames, unchanged: 2, lost: 0, budget: MS * 16 }, builds: Vec::new() }
}

/// Presses the timeline this far from its left edge.
fn press_at(ui: &mut Ui<App>, right: f32) {
    let [x, y, ..] = ui.get(TIMELINE).info.rect;
    let (x, y) = (x + right, y + 50.0);
    ui.rt.pointer_move(x, y);
    ui.rt.pointer_down(x, y);
    ui.rt.pointer_up(x, y);
    ui.settle();
}

fn status(ui: &Ui<App>) -> String { ui.get("profiler.status").info.text.clone().unwrap() }

#[test]
fn the_summary_counts_the_work_and_not_the_wait() {
    let ui = open(session(&[1, 2, 3, 30]));
    assert_eq!(status(&ui), "4 frames in 0.1 s. Half took 3.0 ms or less, 95% 31.0 ms or less, and the slowest 31.0 ms. 1 took longer than the display shows a frame \
        (16.0 ms). 95% of the user's input was in a frame after 9.0 ms or less. 2 more frames had nothing new to draw.");
    assert!(ui.has(text("All frames, on average: 10.0 ms")));
}

#[test]
fn the_arrows_and_the_pointer_select_a_frame() {
    let mut ui = open(session(&[1, 2, 3, 30]));
    let selected = |ui: &Ui<App>| ui.rt.state.profiler.selected();
    ui.click(SLOWEST);
    assert_eq!(selected(&ui), Some(3));
    assert!(ui.has(text("Frame 4 of 4: 31.0 ms")), "{}", ui.tree());
    ui.click(ALL);
    assert_eq!(selected(&ui), None);
    // Four bars of 12 pt, from the left.
    press_at(&mut ui, 18.0);
    assert_eq!(selected(&ui), Some(1));
    for (key, expected) in [("right", 2), ("right", 3), ("right", 3), ("home", 0), ("left", 0), ("end", 3)] {
        ui.press(key);
        assert_eq!(selected(&ui), Some(expected), "{key:?}");
    }
    press_at(&mut ui, 600.0);
    assert_eq!(selected(&ui), Some(3), "right of the bars is the last one");
}

#[test]
fn a_bar_of_a_long_recording_has_the_slowest_of_its_frames() {
    let mut views = vec![1; 1000];
    views[503] = 40;
    let mut ui = open(session(&views));
    let width = ui.get(TIMELINE).info.rect[2];
    // Five frames in each of the 200 bars, so frame 503 is in bar 100.
    press_at(&mut ui, width / 200.0 * 100.5);
    assert_eq!(ui.rt.state.profiler.selected(), Some(503));
    ui.press("left");
    assert_eq!(ui.rt.state.profiler.selected(), Some(502), "the arrows go to each frame");
}

#[test]
fn the_slowest_views_are_of_the_frame_that_shows() {
    let (list, side) = (Location::caller(), { fn here() -> &'static Location<'static> { Location::caller() } here() });
    let mut session = session(&[10, 10]);
    let (first, second) = (session.recorded.frames[0].start, session.recorded.frames[1].start);
    session.builds = vec![build("row 1", list, first, MS), build("row 2", list, first, MS * 3), build("side", side, second, MS * 2)];
    let all = session.views(None);
    assert_eq!(all.iter().map(|v| (v.name.as_str(), v.builds, v.total, v.slowest)).collect::<Vec<_>>(), [("row 2", 2, MS * 4, MS * 3), ("side", 1, MS * 2, MS * 2)]);
    assert_eq!(all[0].place, format!("{}:{}", file!(), list.line()));
    let mut ui = open(session);
    assert!(ui.has(text("4.0 ms in 2 builds")) && ui.has(text("side")));
    ui.update(|_, tx| tx.focus(TIMELINE, false));
    ui.press("end");
    assert!(!ui.has(text("row 2")) && ui.has(text("side")));
}

#[test]
fn a_recording_has_what_was_built_and_says_when_no_frames_came() {
    let mut ui = TestWindow::new(700.0, 500.0).open(App::default(), view);
    assert_eq!(status(&ui), "Nothing recorded yet.");
    ui.click(RECORD);
    assert!(status(&ui).starts_with("Recording."));
    ruwel::view_times::timed("mine", || {});
    ui.click(RECORD);
    // This window has no real frames.
    assert!(status(&ui).starts_with("No frames were recorded."), "{}", status(&ui));
    assert!(ui.rt.state.profiler.session().unwrap().builds.iter().any(|build| &*build.name == "mine"));
}
