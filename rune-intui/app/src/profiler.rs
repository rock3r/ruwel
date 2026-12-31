//! Shows how long the frames of an app take, which part of them, and the slowest parts of its view. See `docs/profiler.md`.
use rune::{El, Key, LiveRegion, Phase, Tx, col, el, row, text};
use ruwel::{ButtonKind, HasIx, Theme, button::button_tx, interaction, view_times::{self, Build}};
use ruwel_app_core::profiler::{self as frames, Frame, Part, Recorded};
use std::{collections::HashMap, ops::Range, time::Duration};

/// The key of the button that starts and stops.
pub const RECORD: &str = "profiler.record";
/// The key of the button that selects the slowest frame.
pub const SLOWEST: &str = "profiler.slowest";
/// The key of the button that goes back to all frames.
pub const ALL: &str = "profiler.all";
/// The key of the timeline.
pub const TIMELINE: &str = "profiler.timeline";

/// The most bars in the timeline. A longer recording has several frames in each.
const BARS: usize = 200;
const TIMELINE_HEIGHT: f32 = 96.0;
/// The slowest views that show.
const VIEWS: usize = 8;

/// One recording: the frames, and the parts of the view that were built meanwhile.
#[derive(Clone, Debug)]
pub struct Session { pub recorded: Recorded, pub builds: Vec<Build> }

/// A part of the view: all builds that the same line of code asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewTime {
    /// Of the slowest build. The rows of a list each have their own.
    pub name: String,
    /// Such as `src/main.rs:42`.
    pub place: String,
    pub builds: usize,
    /// Of all builds together, without the measured parts inside.
    pub total: Duration,
    pub slowest: Duration,
}

impl Session {
    /// The parts of the view, slowest first: those built in frame `frame`, or in the whole recording.
    pub fn views(&self, frame: Option<usize>) -> Vec<ViewTime> {
        let within = frame.and_then(|i| self.recorded.frames.get(i)).map(|frame| (frame.start, frame.end));
        let mut views: HashMap<_, ViewTime> = HashMap::new();
        for build in self.builds.iter().filter(|build| within.is_none_or(|(start, end)| build.at >= start && build.at <= end)) {
            let view = views.entry(build.place).or_insert_with(|| ViewTime { name: String::new(), place: format!("{}:{}", build.place.file, build.place.line), builds: 0, total: Duration::ZERO, slowest: Duration::ZERO });
            view.builds += 1;
            view.total += build.own;
            if view.name.is_empty() || build.own > view.slowest { (view.name, view.slowest) = (build.name.to_string(), build.own) }
        }
        let mut views: Vec<ViewTime> = views.into_values().collect();
        views.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.place.cmp(&b.place)));
        views
    }

    /// The time of a part in a frame, or the average of all frames.
    fn part(&self, frame: Option<usize>, part: Part) -> Duration {
        let frames = &self.recorded.frames;
        match frame.and_then(|i| frames.get(i)) {
            Some(frame) => frame.part(part),
            None => frames.iter().map(|frame| frame.part(part)).sum::<Duration>() / (frames.len().max(1) as u32),
        }
    }

    fn slowest_frame(&self, among: Range<usize>) -> Option<usize> { among.max_by_key(|&i| self.recorded.frames.get(i).map(Frame::work)) }

    /// The frames of bar `bar`.
    fn bar(&self, bar: usize) -> Range<usize> {
        let (count, each) = (self.recorded.frames.len(), self.frames_in_bar());
        (bar * each).min(count)..((bar + 1) * each).min(count)
    }

    fn frames_in_bar(&self) -> usize { self.recorded.frames.len().div_ceil(BARS).max(1) }

    fn bars(&self) -> usize { self.recorded.frames.len().div_ceil(self.frames_in_bar()) }

    /// In words: how many frames, and how fast.
    pub fn summary(&self) -> String {
        let recorded = &self.recorded;
        let mut works: Vec<Duration> = recorded.frames.iter().map(Frame::work).collect();
        works.sort_unstable();
        let Some(&slowest) = works.last() else {
            return "No frames were recorded. Draw something while the profiler records, and check that the app starts with profiler::frames.".to_owned();
        };
        let mut said = format!("{} in {:.1} s. Half took {} or less, 95% {} or less, and the slowest {}. {} took longer than the display shows a frame ({}).",
            count(works.len(), "frame"), (recorded.end - recorded.start).as_secs_f64(), ms(share(&works, 0.5)), ms(share(&works, 0.95)), ms(slowest),
            works.iter().filter(|&&work| work > recorded.budget).count(), ms(recorded.budget));
        let mut waits: Vec<Duration> = recorded.frames.iter().filter_map(|frame| frame.since_input).collect();
        waits.sort_unstable();
        if !waits.is_empty() { said += &format!(" 95% of the user's input was in a frame after {} or less.", ms(share(&waits, 0.95))) }
        if recorded.unchanged > 0 { said += &format!(" {} had nothing new to draw.", count(recorded.unchanged, "more frame")) }
        if recorded.lost > 0 { said += &format!(" {} at the start didn't fit.", count(recorded.lost, "frame")) }
        said
    }
}

/// The smallest of `sorted` that at least this share of them doesn't exceed.
fn share(sorted: &[Duration], share: f64) -> Duration { sorted[((sorted.len() as f64 * share).ceil() as usize).clamp(1, sorted.len()) - 1] }

fn ms(time: Duration) -> String {
    let ms = time.as_secs_f64() * 1e3;
    if ms == 0.0 { "0 ms".to_owned() } else if ms >= 99.95 { format!("{ms:.0} ms") } else if ms >= 0.995 { format!("{ms:.1} ms") } else { format!("{ms:.2} ms") }
}

fn count(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }

/// What the app keeps for the panel. A window can have one.
#[derive(Default)]
pub struct Profiler { session: Option<Session>, selected: Option<usize> }

impl Profiler {
    /// A panel that shows this recording, such as one that a test or a picture needs.
    pub fn with_session(session: Session) -> Self { Self { session: Some(session), selected: None } }

    /// Records from now on. The recording before is gone.
    pub fn start(&mut self) {
        *self = Self::default();
        view_times::start();
        frames::start();
    }

    /// Stops, and shows what was recorded. Without a recording it does nothing.
    pub fn stop(&mut self) {
        let Some(recorded) = frames::stop() else { return };
        *self = Self::with_session(Session { recorded, builds: view_times::stop() });
    }

    /// The last recording.
    pub fn session(&self) -> Option<&Session> { self.session.as_ref() }

    /// The number of the frame that shows, from 0. `None` for all frames.
    pub fn selected(&self) -> Option<usize> { self.selected }

    /// Shows a frame, or all frames.
    pub fn select(&mut self, frame: Option<usize>) {
        let count = self.session.as_ref().map_or(0, |session| session.recorded.frames.len());
        self.selected = frame.filter(|&frame| frame < count);
    }

    /// Shows the frame that took the longest.
    pub fn select_slowest(&mut self) {
        self.selected = self.session.as_ref().and_then(|session| session.slowest_frame(0..session.recorded.frames.len()));
    }

    fn key(&mut self, key: &Key) -> bool {
        let Some(last) = self.session.as_ref().and_then(|session| session.recorded.frames.len().checked_sub(1)) else { return false };
        self.selected = Some(match (key, self.selected) {
            (Key::Left, Some(frame)) => frame.saturating_sub(1),
            (Key::Right, Some(frame)) => (frame + 1).min(last),
            (Key::Home | Key::Right, _) => 0,
            (Key::End | Key::Left, _) => last,
            _ => return false,
        });
        true
    }
}

/// The panel: the buttons, the timeline, the parts of a frame, and the slowest views. It takes the width that there is, and its own
/// height.
pub fn profiler<S: HasIx>(s: &S, t: &Theme, profiler: &Profiler, get_mut: impl Fn(&mut S) -> &mut Profiler + Copy + 'static) -> El {
    let recording = frames::recording();
    let session = profiler.session.as_ref().filter(|session| !recording && !session.recorded.frames.is_empty());
    let record = button_tx(s, t, RECORD, if recording { "Stop Recording" } else { "Start Recording" }, ButtonKind::Default, true, move |s: &mut S, tx: &mut Tx| {
        let profiler = get_mut(s);
        if frames::recording() { profiler.stop() } else { profiler.start() }
        tx.announce(status(profiler), LiveRegion::Polite);
    });
    let slowest = button_tx(s, t, SLOWEST, "Slowest Frame", ButtonKind::Outlined, session.is_some(), move |s: &mut S, _: &mut Tx| get_mut(s).select_slowest());
    let all = button_tx(s, t, ALL, "All Frames", ButtonKind::Outlined, session.is_some() && profiler.selected.is_some(), move |s: &mut S, _: &mut Tx| get_mut(s).select(None));
    let panel = col().w_full().gap(12.0)
        .child(row().gap(8.0).child(record).child(slowest).child(all))
        .child(text(status(profiler)).key("profiler.status").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info));
    let Some(session) = session else { return panel };
    panel.child(timeline(s, t, session, profiler.selected, get_mut))
        .child(row().w_full().gap(24.0).items_start()
            .child(parts(t, session, profiler.selected))
            .child(slowest_views(t, session, profiler.selected)))
}

fn status(profiler: &Profiler) -> String {
    if frames::recording() { return "Recording. Do what is slow in the app, and then stop.".to_owned() }
    profiler.session.as_ref().map_or_else(|| "Nothing recorded yet.".to_owned(), Session::summary)
}

/// What the numbers below the timeline are of.
fn shown(session: &Session, selected: Option<usize>) -> String {
    let recorded = &session.recorded;
    match selected.and_then(|i| Some((i, recorded.frames.get(i)?))) {
        Some((i, frame)) => format!("Frame {} of {}: {}", i + 1, recorded.frames.len(), ms(frame.work())),
        None => format!("All frames, on average: {}", ms(recorded.frames.iter().map(Frame::work).sum::<Duration>() / recorded.frames.len().max(1) as u32)),
    }
}

/// A bar for each frame, or for the slowest one of a few, and a line where the time of the display ends.
fn timeline<S: HasIx>(s: &S, t: &Theme, session: &Session, selected: Option<usize>, get_mut: impl Fn(&mut S) -> &mut Profiler + Copy + 'static) -> El {
    let (budget, count) = (session.recorded.budget, session.recorded.frames.len());
    let work = |bar: usize| session.slowest_frame(session.bar(bar)).map_or(Duration::ZERO, |i| session.recorded.frames[i].work());
    // One very slow frame must not make all others flat.
    let top = (0..session.bars()).map(work).max().unwrap_or_default().clamp(budget * 3 / 2, budget * 4).as_secs_f32();
    let bars = (0..session.bars()).map(|bar| {
        let work = work(bar);
        let height = (work.as_secs_f32() / top).min(1.0) * TIMELINE_HEIGHT;
        let is_selected = selected.is_some_and(|frame| session.bar(bar).contains(&frame));
        let fill = if is_selected { t.content_color } else if work > budget { t.global_colors.text.error } else { t.slider.colors.track_filled };
        let around = col().grow(1.0).min_w(0.0).max_w(12.0).h_full().justify_end().child(el().w_full().h(height.max(1.0)).fill(fill));
        if is_selected { around.fill(t.global_colors.borders.normal) } else { around }
    });
    let line = el().pin(Some(0.0), Some(TIMELINE_HEIGHT * (1.0 - budget.as_secs_f32() / top)), Some(0.0), None).h(1.0).fill(t.global_colors.text.info);
    let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_drag(move |s: &mut S, d, tx| {
        interaction::note_press(s, d.phase);
        tx.instant();
        if d.phase == Phase::Down { tx.focus(TIMELINE, false) }
        let profiler = get_mut(s);
        let Some(session) = &profiler.session else { return };
        // The bars of a short recording don't fill the width.
        let width = (d.w / session.bars().max(1) as f32).min(12.0);
        let bar = ((d.x / width).max(0.0) as usize).min(session.bars().saturating_sub(1));
        // Another frame of the same bar can be the one that the arrows went to.
        if d.phase == Phase::Down || !profiler.selected.is_some_and(|frame| session.bar(bar).contains(&frame)) { profiler.selected = session.slowest_frame(session.bar(bar)) }
    });
    let focused = s.ix().focused.as_deref() == Some(TIMELINE);
    let mut area = row().key(TIMELINE).w_full().h(TIMELINE_HEIGHT).focusable(true).no_focus_ring()
        .role("slider").label(format!("Timeline. {}", shown(session, selected))).range_value(selected.map_or(0.0, |frame| frame as f64 + 1.0), 0.0, count as f64)
        .chain_on_focus_change(|s: &mut S, focused, tx| {
            tx.instant();
            let ix = s.ix_mut();
            if focused { ix.focused = Some(TIMELINE.into()) } else if ix.focused.as_deref() == Some(TIMELINE) { ix.focused = None }
        })
        .on_key(move |s: &mut S, key, tx| {
            let handled = get_mut(s).key(&key.key);
            if handled { tx.instant() }
            handled
        });
    if focused { area = area.outline(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused) }
    area.child(row().w_full().h_full().a11y_hidden().children(bars)).child(line.a11y_hidden()).child(press.a11y_hidden())
}

fn line(t: &Theme, content: impl Into<String>) -> El { text(content.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).single_line().color(t.content_color) }

fn section(t: &Theme, title: String) -> El { col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(8.0).child(line(t, title).font(t.typography.h4_text_style.to_rune()).truncate()) }

fn parts(t: &Theme, session: &Session, selected: Option<usize>) -> El {
    let times = Part::ALL.map(|part| (part, session.part(selected, part)));
    let most = times.iter().map(|(_, time)| *time).max().unwrap_or_default().as_secs_f32().max(1e-9);
    section(t, shown(session, selected)).key("profiler.parts").children(times.into_iter().map(|(part, time)| {
        let name = match part {
            Part::View => "View",
            Part::Layout => "Layout",
            Part::Text => "Text",
            Part::Paint => "Paint",
            Part::Gpu => "For the GPU",
            Part::Other => "Other work",
            Part::Display => "Waiting",
        };
        let fill = if part == Part::Display { t.global_colors.text.info } else { t.slider.colors.track_filled };
        let part = time.as_secs_f32() / most;
        let bar = row().grow(1.0).min_w(0.0).h(6.0).a11y_hidden().child(el().h_full().grow(part.max(0.001)).fill(fill).radius(1.0)).child(el().grow((1.0 - part).max(0.001)));
        row().w_full().center_y().gap(8.0).child(line(t, name).w(84.0)).child(bar).child(row().w(60.0).justify_end().child(line(t, ms(time))))
    }))
}

fn slowest_views(t: &Theme, session: &Session, selected: Option<usize>) -> El {
    let views = session.views(selected);
    let more = views.len().saturating_sub(VIEWS);
    let gray = t.global_colors.text.info;
    let title = if selected.is_some() { "Slowest views in this frame" } else { "Slowest views" };
    let mut section = section(t, title.to_owned()).key("profiler.views");
    if views.is_empty() { section = section.child(line(t, "Nothing that is measured was built.").color(gray).truncate()) }
    section = section.children(views.into_iter().take(VIEWS).map(|view| {
        let times = if view.builds == 1 { ms(view.total) } else { format!("{} in {} builds", ms(view.total), view.builds) };
        col().w_full().gap(4.0)
            .child(row().w_full().gap(8.0).child(line(t, view.name).truncate().grow(1.0).min_w(0.0)).child(line(t, times)))
            .child(line(t, view.place).color(gray).truncate())
    }));
    if more > 0 { section.child(line(t, count(more, "more view")).color(gray)) } else { section }
}
