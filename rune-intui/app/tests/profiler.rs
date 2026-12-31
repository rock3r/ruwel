//! The profiler panel, without a window, with recordings that the test makes up.
use rune::{Cx, El, col, time::{Instant, now}};
use ruwel::{HasIx, Ix, Theme, theme::{AppTexts, Plural, ProfilerTexts, Texts}, view_times::Build};
use ruwel_app::profiler::{ALL, Profiler, RECORD, SLOWEST, Session, TIMELINE, profiler};
use ruwel_app_core::profiler::{Frame, Part, Recorded};
use ruwel_test::{TestWindow, Ui, text};
use std::{panic::Location, time::Duration};

#[derive(Default)]
struct App { ix: Ix, profiler: Profiler, texts: AppTexts }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(app: &App, _: &mut Cx<App>) -> El {
    let t = Theme::light().with_texts(Texts { app: app.texts.clone().into(), ..Texts::default() });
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

/// In Italian, a number has a comma for the decimals, and one thing has another form than many.
/// The name of the layout is longer than in English, and must still have its place.
fn italian() -> AppTexts {
    let plural = |one: &'static str, other: &'static str| Plural { one: Some(one.into()), ..Plural::new(other) };
    AppTexts {
        language: "it".into(),
        profiler: ProfilerTexts {
            start: "Registra".into(), stop: "Ferma".into(), slowest_frame: "Il più lento".into(), all_frames: "Tutti".into(), recording: "Sto registrando.".into(),
            nothing_recorded: "Ancora niente.".into(), no_frames: "Nessun fotogramma.".into(),
            summary: plural("{count} fotogramma in {seconds} s: {half}, {most}, {slowest}.", "{count} fotogrammi in {seconds} s: {half}, {most}, {slowest}."),
            too_slow: plural("{count} oltre {budget}.", "{count} oltre i {budget}."), after_input: "Risposta entro {time}.".into(),
            unchanged: plural("{count} uguale.", "{count} uguali."), lost: plural("{count} perso.", "{count} persi."), milliseconds: "{number} msec".into(),
            timeline: "Linea del tempo. {shown}".into(), frame: "Fotogramma {number} di {count}: {time}".into(), average: "In media: {time}".into(),
            view: "Vista".into(), layout: "Disposizione degli elementi".into(), text: "Testo".into(), paint: "Disegno".into(), gpu: "Per la GPU".into(), other: "Altro".into(),
            waiting: "Attesa".into(), slowest_views: "Viste più lente".into(), slowest_views_in_frame: "Viste più lente qui".into(), no_views: "Nessuna vista.".into(),
            builds: plural("{time} in {count} volta", "{time} in {count} volte"), more_views: plural("{count} altra vista", "{count} altre viste"),
        },
        ..AppTexts::default()
    }
}

#[test]
fn the_app_translates_the_panel() {
    let caller = Location::caller();
    let places: Vec<&'static Location<'static>> = vec![caller, here(), here(), here(), here(), here(), here(), here(), here()];
    #[track_caller]
    fn here() -> &'static Location<'static> { Location::caller() }
    let mut session = session(&[1, 2, 3, 30]);
    session.recorded.lost = 1;
    let first = session.recorded.frames[0].start;
    session.builds = places.iter().map(|&place| build("row", place, first, MS)).chain([build("row", caller, first, MS)]).collect();
    let mut ui = TestWindow::new(700.0, 700.0).open(App { profiler: Profiler::with_session(session), texts: italian(), ..App::default() }, view);
    assert_eq!(status(&ui), "4 fotogrammi in 0,1 s: 3,0 msec, 31,0 msec, 31,0 msec. 1 oltre 16,0 msec. Risposta entro 9,0 msec. 2 uguali. 1 perso.");
    for shown in ["Registra", "Il più lento", "Tutti", "In media: 10,0 msec", "Vista", "Testo", "Disegno", "Per la GPU", "Altro", "Attesa", "Viste più lente",
                  "2,0 msec in 2 volte", "1 altra vista"] { assert!(ui.has(text(shown)), "{shown}: {}", ui.tree()); }
    assert_eq!(ui.get(TIMELINE).info.label.as_deref(), Some("Linea del tempo. In media: 10,0 msec"));
    ui.click(SLOWEST);
    for shown in ["Fotogramma 4 di 4: 31,0 msec", "Viste più lente qui", "Nessuna vista."] { assert!(ui.has(text(shown)), "{shown}: {}", ui.tree()); }
    ui.click(RECORD);
    assert!(ui.has(text("Ferma")));
    assert_eq!(status(&ui), "Sto registrando.");
    ui.rt.take_announcements();
    ui.click(RECORD);
    assert_eq!(status(&ui), "Nessun fotogramma.");
    assert_eq!(ui.rt.take_announcements().iter().map(|(said, _)| said.as_str()).collect::<Vec<_>>(), ["Nessun fotogramma."]);
    ui.update(|app, _| app.profiler = Profiler::default());
    assert_eq!(status(&ui), "Ancora niente.");
}
