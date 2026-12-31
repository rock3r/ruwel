//! The showcase's Profiler page (#418): how long the frames of this program take. The web build and hot reload have
//! `profiler_missing.rs` in its place.
use crate::ruwel::{ButtonKind, HasIx, Theme, button, view_times::{Build, Place, timed}};
use ruwel_app::profiler::{Profiler, Session, profiler};
use ruwel_app_core::profiler::{self as frames, Frame, Recorded};
use rune::{App, El, Tx, col, el, row, text, time::now};
use std::{thread, time::Duration};

/// How long the pretend work goes on, in seconds.
const WORK: f64 = 3.0;
/// One in this many of its frames is slow.
const SLOW_EVERY: u32 = 12;
/// How slow, if it isn't a test.
const SLOW: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 25 });
const BALLS: usize = 24;

#[derive(Default)]
pub struct ProfilerPage { pub profiler: Profiler, ends: Option<f64>, frame: u32 }

impl ProfilerPage {
    /// The recording in `profiler_sample.csv`, which is the same on each computer, for a picture.
    pub fn sample(slowest: bool) -> Self {
        let mut profiler = Profiler::with_session(sample());
        if slowest { profiler.select_slowest() }
        Self { profiler, ..Self::default() }
    }

    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Some(ends) = self.ends else { return false };
        // The button doesn't know the time.
        if ends == 0.0 { self.ends = Some(clock + WORK) } else if clock >= ends { self.ends = None }
        self.frame += 1;
        tx.wake_at(clock + 1.0 / 60.0);
        true
    }
}

/// The pretend work of "Move the Dots", recorded in a real window. The first line has the whole recording: its length, the frames with
/// nothing new, and how long the display shows a frame. Then come the frames (`f`) and the builds of views (`b`). Times are in µs.
fn sample() -> Session {
    let (start, micros) = (now(), |field: &str| Duration::from_micros(field.parse().expect("a time")));
    let mut lines = include_str!("profiler_sample.csv").lines().map(|line| line.split(',').collect::<Vec<_>>());
    let first = lines.next().expect("the first line");
    let mut session = Session {
        recorded: Recorded { start, end: start + micros(first[0]), frames: vec![], unchanged: first[1].parse().expect("a number"), lost: 0, budget: micros(first[2]) },
        builds: vec![],
    };
    for line in lines {
        let at = start + micros(line[1]);
        if line[0] == "f" {
            let parts = std::array::from_fn(|i| micros(line[i + 3]));
            session.recorded.frames.push(Frame { start: at, end: at + parts.iter().sum::<Duration>(), parts, since_input: (!line[2].is_empty()).then(|| micros(line[2])) });
        } else {
            let place = Place { file: line[4], line: line[5].parse().expect("a line"), column: 0 };
            session.builds.push(Build { name: line[3].into(), place, at, own: micros(line[2]) });
        }
    }
    session
}

/// The profiler sees the frames of the showcase's window.
pub fn frames<S: 'static>(app: App<S>) -> App<S> { frames::frames(app) }

fn dots(t: &Theme, page: &ProfilerPage) -> El {
    let moves = page.ends.is_some();
    // Nothing else needs this wait: it is what the profiler must find.
    if moves && page.frame.is_multiple_of(SLOW_EVERY) { timed("Slow part of the dots", || thread::sleep(SLOW)) }
    timed("Dots", || row().w_full().h(40.0).gap(4.0).items_start().a11y_hidden().children((0..BALLS).map(|i| {
        let phase = if moves { page.frame as f32 / 12.0 } else { 0.0 };
        el().size(8.0, 8.0).radius(4.0).mt(16.0 + 14.0 * (phase + i as f32 / 3.0).sin()).fill(t.slider.colors.track_filled)
    })))
}

pub fn page<S: HasIx>(s: &S, t: &Theme, page: &ProfilerPage, get_mut: impl Fn(&mut S) -> &mut ProfilerPage + Copy + 'static) -> El {
    let body = |content: String| text(content).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info);
    let work = button(s, t, "pf_work", "Move the Dots", ButtonKind::Outlined, page.ends.is_none(), move |s: &mut S| get_mut(s).ends = Some(0.0));
    col().w_full().gap(12.0)
        .child(body("Shows how long the frames of this program take, and why. Start a recording, and move the dots or use another page. Then stop \
                     it here. The dots have a slow part on purpose.".to_owned()))
        .child(row().w_full().gap(16.0).center_y().child(work).child(dots(t, page).grow(1.0).min_w(0.0)))
        .child(profiler(s, t, &page.profiler, move |s: &mut S| &mut get_mut(s).profiler))
}
