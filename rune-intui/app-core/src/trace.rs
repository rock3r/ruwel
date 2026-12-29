//! What the app does and when, for Perfetto (<https://ui.perfetto.dev>). See `docs/tracing.md`.
//!
//! The calls stay in the app. While nothing records, each one reads one atomic number and does nothing else.
use std::{
    cell::RefCell, collections::VecDeque, marker::PhantomData, sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, atomic::{AtomicU32, AtomicU64, Ordering}},
    thread, time::Instant,
};

#[cfg(feature = "trace-frames")]
mod frames;
mod perfetto;
#[cfg(feature = "trace-frames")]
pub use frames::{frame_stage, frames, gate};

/// Events in the first piece of a thread's buffer, so that a thread that ends soon doesn't take much. Each next piece is four
/// times as large, up to `PIECE`. A thread takes the lock only when it needs a new piece.
const FIRST_PIECE: usize = 64;
const PIECE: usize = 1024;

/// How many events [`start`] keeps. They take up to about 75 MB.
pub const DEFAULT_EVENTS: usize = 1 << 20;

/// The number of the current recording. 0 while nothing records.
static RECORDING: AtomicU32 = AtomicU32::new(0);
static STATE: Mutex<State> = Mutex::new(State { last: 0, events: 0, slots: 0, lost: 0, start: None, pieces: VecDeque::new() });
static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);
static NEXT_ASYNC: AtomicU64 = AtomicU64::new(1);

thread_local! { static LOCAL: RefCell<Option<Local>> = const { RefCell::new(None) }; }

struct State { last: u32, events: usize, slots: usize, lost: u64, start: Option<Instant>, pieces: VecDeque<Arc<Piece>> }

/// What this thread writes to.
struct Local { recording: u32, thread: Arc<Thread>, piece: Arc<Piece>, len: usize }

struct Thread { number: u64, name: String }

/// Only its thread fills the slots, in order. Others only read them.
struct Piece { thread: Arc<Thread>, slots: Box<[OnceLock<Event>]> }

struct Event { at: Instant, what: What, name: &'static str, detail: Option<Box<str>> }

#[derive(Clone, Copy)]
enum What { Begin, End, Instant, Counter(f64), AsyncBegin(u64), AsyncEnd(u64) }

fn state() -> MutexGuard<'static, State> { STATE.lock().unwrap_or_else(PoisonError::into_inner) }

/// Whether something records now.
#[inline]
pub fn enabled() -> bool { recording() != 0 }

#[inline]
fn recording() -> u32 { RECORDING.load(Ordering::Relaxed) }

/// Starts to record, and keeps the last [`DEFAULT_EVENTS`] events. `false` when a recording runs already, which goes on, and in a
/// browser, where nothing records.
pub fn start() -> bool { start_with(DEFAULT_EVENTS) }

/// Like [`start`], with about this many events. When there are more, the oldest ones go. A thread that runs always keeps its newest
/// ones, up to 1024.
pub fn start_with(events: usize) -> bool {
    if cfg!(target_family = "wasm") { return false }
    let mut state = state();
    if state.start.is_some() { return false }
    // 0 means that nothing records.
    let number = state.last.checked_add(1).unwrap_or(1);
    *state = State { last: number, events, slots: 0, lost: 0, start: Some(Instant::now()), pieces: VecDeque::new() };
    RECORDING.store(number, Ordering::Release);
    #[cfg(feature = "trace-frames")]
    frames::set(true);
    true
}

/// Stops, and gives what it recorded. `None` when nothing records.
pub fn stop() -> Option<Trace> {
    let mut state = state();
    let start = state.start.take()?;
    RECORDING.store(0, Ordering::Release);
    #[cfg(feature = "trace-frames")]
    frames::set(false);
    Some(Trace { start, stop: Instant::now(), lost: state.lost, pieces: std::mem::take(&mut state.pieces).into_iter().map(|p| (p.len(), p)).collect() })
}

/// What a recording has.
///
/// It has how many events of each piece belong to it, because a thread can still add one that it began before the stop.
pub struct Trace { start: Instant, stop: Instant, lost: u64, pieces: Vec<(usize, Arc<Piece>)> }

impl Trace {
    /// How many events it has.
    pub fn events(&self) -> usize { self.pieces.iter().map(|(len, _)| len).sum() }

    /// How many older events had to go, because there were more than the recording keeps.
    pub fn lost(&self) -> u64 { self.lost }

    /// How long it recorded.
    pub fn duration(&self) -> std::time::Duration { self.stop.duration_since(self.start) }

    /// The trace in Perfetto's format. `app` is the name of the process in Perfetto. It can take some time: do it off the UI thread.
    pub fn to_perfetto(&self, app: &str) -> Vec<u8> { perfetto::write(self, app) }

    /// Writes [`to_perfetto`](Self::to_perfetto) to a file. Perfetto's own files end with `.pftrace`.
    #[cfg(not(target_family = "wasm"))]
    pub fn save(&self, app: &str, path: impl AsRef<std::path::Path>) -> std::io::Result<()> { std::fs::write(path, self.to_perfetto(app)) }
}

impl Piece {
    fn new(thread: Arc<Thread>, size: usize) -> Self { Self { thread, slots: (0..size).map(|_| OnceLock::new()).collect() } }
    /// How many events it has now.
    fn len(&self) -> usize { self.slots.partition_point(|slot| slot.get().is_some()) }
    /// Its thread needs it no more: it is full, or the thread ended.
    fn done(self: &Arc<Self>) -> bool { Arc::strong_count(self) == 1 || self.len() == self.slots.len() }
}

/// `None` after the recording stopped.
fn new_piece(recording: u32, thread: &Arc<Thread>, size: usize) -> Option<Arc<Piece>> {
    let piece = Arc::new(Piece::new(thread.clone(), size));
    let mut state = state();
    if state.start.is_none() || state.last != recording { return None }
    state.slots += size;
    while state.slots > state.events {
        // The others belong to threads that still write to them, perhaps slowly.
        let Some(oldest) = state.pieces.iter().position(|p| p.done()).and_then(|i| state.pieces.remove(i)) else { break };
        state.slots -= oldest.slots.len();
        state.lost += oldest.len() as u64;
    }
    state.pieces.push_back(piece.clone());
    Some(piece)
}

fn push(recording: u32, event: Event) {
    // A thread that ends has no buffer any more.
    let _ = LOCAL.try_with(|local| {
        let mut local = local.borrow_mut();
        if !local.as_ref().is_some_and(|l| l.recording == recording && l.len < l.piece.slots.len()) {
            let old = local.take();
            let size = old.as_ref().filter(|l| l.recording == recording).map_or(FIRST_PIECE, |l| (l.piece.slots.len() * 4).min(PIECE));
            let thread = old.map_or_else(|| {
                let number = NEXT_THREAD.fetch_add(1, Ordering::Relaxed);
                Arc::new(Thread { number, name: thread::current().name().map_or_else(|| format!("Thread {number}"), str::to_owned) })
            }, |l| l.thread);
            let Some(piece) = new_piece(recording, &thread, size) else { return };
            *local = Some(Local { recording, thread, piece, len: 0 });
        }
        if let Some(l) = local.as_mut() {
            let _ = l.piece.slots[l.len].set(event);
            l.len += 1;
        }
    });
}

fn record(recording: u32, what: What, name: &'static str, detail: Option<Box<str>>) {
    push(recording, Event { at: Instant::now(), what, name, detail });
}

/// Times the rest of the block that it is in: `trace::section!("Load project")`. With more arguments it adds a text, as `format!`
/// makes it: `trace::section!("Load file", "{}", path.display())`. It makes the text only while something records.
#[macro_export]
#[doc(hidden)]
macro_rules! __trace_section {
    ($name:expr $(,)?) => { let _section = $crate::trace::section($name); };
    ($name:expr, $($detail:tt)+) => { let _section = $crate::trace::section_with($name, || ::std::format!($($detail)+)); };
}
#[doc(inline)]
pub use crate::__trace_section as section;

/// Work on this thread, from now until this goes. Sections nest.
#[must_use = "the section ends when this goes: keep it in a variable such as `_section`"]
pub struct Section { recording: u32, name: &'static str, here: PhantomData<*const ()> }

/// Starts a section. The macro [`section!`] is shorter where the section is the rest of a block.
#[inline]
pub fn section(name: &'static str) -> Section {
    let recording = recording();
    if recording != 0 { record(recording, What::Begin, name, None) }
    Section { recording, name, here: PhantomData }
}

/// The same with a text, such as the name of a file. `detail` runs only while something records.
#[inline]
pub fn section_with(name: &'static str, detail: impl FnOnce() -> String) -> Section {
    let recording = recording();
    if recording != 0 { record(recording, What::Begin, name, Some(detail().into())) }
    Section { recording, name, here: PhantomData }
}

impl Drop for Section {
    #[inline]
    fn drop(&mut self) {
        // Its start is not in a recording that began later.
        if self.recording != 0 && self.recording == recording() { record(self.recording, What::End, self.name, None) }
    }
}

/// Work that doesn't stay on one thread, such as a request, from now until this goes. It can go to another thread.
#[must_use = "the section ends when this goes: keep it as long as the work runs"]
pub struct AsyncSection { recording: u32, name: &'static str, number: u64 }

/// Starts one. Several with the same name can run at the same time.
#[inline]
pub fn async_section(name: &'static str) -> AsyncSection { begin_async(name, || None) }

/// The same with a text. `detail` runs only while something records.
#[inline]
pub fn async_section_with(name: &'static str, detail: impl FnOnce() -> String) -> AsyncSection { begin_async(name, || Some(detail().into())) }

#[inline]
fn begin_async(name: &'static str, detail: impl FnOnce() -> Option<Box<str>>) -> AsyncSection {
    let recording = recording();
    if recording == 0 { return AsyncSection { recording, name, number: 0 } }
    let number = NEXT_ASYNC.fetch_add(1, Ordering::Relaxed);
    record(recording, What::AsyncBegin(number), name, detail());
    AsyncSection { recording, name, number }
}

impl Drop for AsyncSection {
    #[inline]
    fn drop(&mut self) {
        if self.recording != 0 && self.recording == recording() { record(self.recording, What::AsyncEnd(self.number), self.name, None) }
    }
}

/// The value that a number has from now on, such as the length of a queue. Perfetto draws it over time.
#[inline]
pub fn counter(name: &'static str, value: f64) {
    let recording = recording();
    if recording != 0 { record(recording, What::Counter(value), name, None) }
}

/// Something that takes no time, such as "Settings changed".
#[inline]
pub fn instant(name: &'static str) {
    let recording = recording();
    if recording != 0 { record(recording, What::Instant, name, None) }
}

/// The same with a text. `detail` runs only while something records.
#[inline]
pub fn instant_with(name: &'static str, detail: impl FnOnce() -> String) {
    let recording = recording();
    if recording != 0 { record(recording, What::Instant, name, Some(detail().into())) }
}
