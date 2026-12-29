//! How long each frame of the app's window takes, and which part of it. `ruwel_app::profiler` shows it. See `docs/profiler.md`.
use rune::time::{Instant, now};
use rune::{App, FrameGate, FrameObservation, FrameOutcome, FrameStage, FrameStageEvent, StageBoundary};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::Duration;

/// The frames that a recording keeps: ten minutes at 60 frames a second. The oldest go first.
pub const MOST_FRAMES: usize = 36_000;

/// A part of a frame. A moment counts for one part only: the text that a layout measures is in `Text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The app's view function, and what Rune does to find the changes in it.
    View,
    /// Sizes and places.
    Layout,
    /// The shapes of the characters.
    Text,
    /// The list of what to draw.
    Paint,
    /// What the GPU needs, on the CPU. The GPU's own time isn't in it.
    Gpu,
    /// The rest of the work, such as input, motion, the app's poll and accessibility.
    Other,
    /// Waiting for the display. It is not work, so it isn't in [`Frame::work`].
    Display,
}

impl Part {
    pub const ALL: [Part; 7] = [Part::View, Part::Layout, Part::Text, Part::Paint, Part::Gpu, Part::Other, Part::Display];

    fn of(stage: FrameStage) -> Part {
        match stage {
            FrameStage::View | FrameStage::Commit => Part::View,
            FrameStage::Layout | FrameStage::Apply => Part::Layout,
            FrameStage::Text | FrameStage::GlyphAtlas | FrameStage::TextWarm | FrameStage::SystemFontFallback => Part::Text,
            FrameStage::Paint | FrameStage::Occlude | FrameStage::Layers => Part::Paint,
            FrameStage::Damage | FrameStage::Upload | FrameStage::Encode | FrameStage::Submit => Part::Gpu,
            FrameStage::DisplayLink | FrameStage::Acquire | FrameStage::Present => Part::Display,
            _ => Part::Other,
        }
    }
}

/// One frame that was drawn.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub start: Instant,
    pub end: Instant,
    /// How long each of [`Part::ALL`] took.
    pub parts: [Duration; Part::ALL.len()],
    /// From the user's input that the frame shows to its end, when it shows one.
    pub since_input: Option<Duration>,
}

impl Frame {
    pub fn part(&self, part: Part) -> Duration { self.parts[part as usize] }

    /// What the frame took on the UI thread, without the wait for the display.
    pub fn work(&self) -> Duration { Part::ALL.iter().filter(|&&part| part != Part::Display).map(|&part| self.part(part)).sum() }
}

/// What a recording has.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub start: Instant,
    pub end: Instant,
    /// The frames, in order.
    pub frames: Vec<Frame>,
    /// Frames that were built, but had nothing new to draw.
    pub unchanged: usize,
    /// Old frames that didn't fit any more.
    pub lost: usize,
    /// How long the display shows a frame.
    pub budget: Duration,
}

struct Recording { recorded: Recorded, frames: VecDeque<Frame>, frame: Option<Open> }

/// A frame that isn't finished.
struct Open {
    start: Instant, end: Option<Instant>, parts: [Duration; Part::ALL.len()],
    /// The parts that are running, innermost last, and since when each has the time for itself.
    running: Vec<Part>, since: Instant,
}

impl Open {
    fn stage(&mut self, event: &FrameStageEvent) {
        let at = event.at();
        if let Some(&part) = self.running.last() { self.parts[part as usize] += at.duration_since(self.since) }
        self.since = at;
        match event.boundary() {
            StageBoundary::Begin => self.running.push(Part::of(event.stage())),
            StageBoundary::End => { self.running.pop(); }
        }
    }
}

thread_local! {
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
    static GATE: FrameGate = FrameGate::new(cfg!(feature = "system"));
    static GPU_KNOWN: Cell<bool> = const { Cell::new(!cfg!(feature = "system")) };
}

/// Records the frames of the app's window from now on, without those before. Call it on the UI thread. The app needs [`frames`].
pub fn start() {
    let at = now();
    let recorded = Recorded { start: at, end: at, frames: Vec::new(), unchanged: 0, lost: 0, budget: Duration::from_secs(1) / 60 };
    RECORDING.set(Some(Recording { recorded, frames: VecDeque::new(), frame: None }));
    set_gate();
}

/// Stops, and gives the frames that ended. `None` if nothing records.
pub fn stop() -> Option<Recorded> {
    let recording = RECORDING.take();
    set_gate();
    recording.map(|Recording { recorded, frames, .. }| Recorded { end: now(), frames: frames.into(), ..recorded })
}

pub fn recording() -> bool { RECORDING.with_borrow(Option::is_some) }

fn set_gate() { GATE.with(|gate| gate.set_enabled(recording() || !GPU_KNOWN.get())) }

/// Lets the profiler see the frames of the app's window. While nothing records, Rune doesn't call it. It takes the place of the app's
/// own `App::on_frame_observation_when`, because Rune keeps only one. That is also the one of `system::watch_gpu`, so it does the work
/// of that function too.
pub fn frames<S: 'static>(app: App<S>) -> App<S> { app.on_frame_observation_when(GATE.with(FrameGate::clone), observe) }

fn observe(observation: FrameObservation<'_>) {
    #[cfg(feature = "system")]
    if let FrameObservation::GpuMeta(meta) = observation {
        crate::system::note_gpu(meta);
        GPU_KNOWN.set(true);
        set_gate();
        return;
    }
    RECORDING.with_borrow_mut(|recording| if let Some(recording) = recording { recording.observe(observation) });
}

impl Recording {
    fn observe(&mut self, observation: FrameObservation<'_>) {
        match observation {
            // What runs between two frames is in none.
            FrameObservation::Stage(event) if event.seq().is_some() => {
                let begins = event.boundary() == StageBoundary::Begin;
                if event.stage() == FrameStage::Redraw && begins {
                    self.frame = Some(Open { start: event.at(), end: None, parts: Default::default(), running: Vec::new(), since: event.at() });
                }
                let Some(frame) = self.frame.as_mut().filter(|frame| frame.end.is_none()) else { return };
                frame.stage(event);
                if frame.running.is_empty() { frame.end = Some(event.at()) }
            }
            // Another window drew in the middle, so the times are not only this window's.
            FrameObservation::Interrupted => self.frame = None,
            FrameObservation::Encoded(encoded) => {
                if let Some(hz) = encoded.refresh_hz().filter(|hz| hz.is_finite() && *hz >= 1.0) { self.recorded.budget = Duration::from_secs_f64(1.0 / hz) }
                let Some(Open { start, end: Some(end), parts, .. }) = self.frame.take() else { return };
                match encoded.outcome() {
                    FrameOutcome::Drawn => {
                        if self.frames.len() == MOST_FRAMES {
                            self.frames.pop_front();
                            self.recorded.lost += 1;
                        }
                        self.frames.push_back(Frame { start, end, parts, since_input: encoded.input_to_frame() });
                    }
                    FrameOutcome::Unchanged => self.recorded.unchanged += 1,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
