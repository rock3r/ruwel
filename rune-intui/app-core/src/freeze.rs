//! A UI thread that hangs leaves a report next to those of the crashes, with what the thread was doing. See
//! `docs/freeze-reports.md`.
//!
//! Rune's own watchdog finds the turn that takes too long, and asks for no wake while the app is at rest. A thread of this
//! module then makes sure, and writes.
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc::{self, Receiver, RecvTimeoutError, Sender}},
    thread,
    time::{Duration, Instant, SystemTime},
};

use rune::{DiagnosticCode, diagnostic::DiagnosticGuard};

use crate::crash::{self, Crashes, HANGS, HUNG, lock_soon};

mod system;

/// The last part of the time, which this module counts itself.
const SURE: Duration = Duration::from_secs(1);
const SLICE: Duration = Duration::from_millis(100);
/// A slice that took this long means that the whole process stood still: the computer slept, or a debugger stopped it.
const LATE: Duration = Duration::from_millis(600);

/// How long an app that shows a dialog of the system has to say that it still lives.
const ANSWER: Duration = Duration::from_millis(500);

/// The most reports of one run, such as of a server that is slow each time.
const MOST: u32 = 5;

const NO_STACK: &str = "(left out: it was not read)";
const STILL: &str = "It still didn't when this was written.";

/// Reports of a UI thread that hangs. A clone is the same one. Keep it until the app ends.
#[derive(Clone)]
pub struct Freezes(Arc<Inner>);

struct Inner { shared: Arc<Shared>, after: Duration, watch: Mutex<Option<(DiagnosticGuard, Sender<Event>)>> }

struct Shared {
    crashes: Crashes,
    expected: AtomicU32,
    /// The report of the last freeze.
    last: Mutex<Option<Report>>,
    /// The app ends by itself, so it makes no new report.
    ended: AtomicBool,
}

struct Report { number: u32, path: PathBuf, text: String, stack: String }

/// While it lives, a wait of the UI thread is no freeze. See [`Freezes::expected_wait`].
#[must_use = "it counts only until it is dropped"]
pub struct ExpectedWait(Arc<Shared>);

impl Drop for ExpectedWait { fn drop(&mut self) { self.0.expected.fetch_sub(1, SeqCst); } }

enum Event { Stalled { phase: Option<String> }, WentOn, Stack { number: u32, stack: String }, End }

impl Freezes {
    /// A freeze counts after five seconds, as in Windows. The reports go where those of the crashes go.
    pub fn new(crashes: &Crashes) -> Self { Self::after(crashes, Duration::from_secs(5)) }

    /// After another time. The least is two seconds.
    pub fn after(crashes: &Crashes, after: Duration) -> Self {
        let shared = Shared { crashes: crashes.clone(), expected: AtomicU32::new(0), last: Mutex::default(), ended: AtomicBool::new(false) };
        Self(Arc::new(Inner { shared: Arc::new(shared), after: after.max(2 * SURE), watch: Mutex::default() }))
    }

    /// Watches this app. Call it on the main thread, just before `run`. It sets `App::stall_watchdog`.
    pub fn watch<S: 'static>(&self, app: rune::App<S>) -> rune::App<S> {
        let (send, events) = mpsc::channel();
        let watcher = Watcher {
            events, send: send.clone(), shared: self.0.shared.clone(), after: self.0.after,
            thread: system::Thread::current(), name: thread::current().name().unwrap_or("without a name").to_owned(),
        };
        if let Err(error) = thread::Builder::new().name("freezes".to_owned()).spawn(move || watcher.run()) { complain(&error); return app }
        let to_watcher = send.clone();
        // Rune calls it on the thread of its watchdog, which must not wait.
        let tap = rune::tap_diagnostics(move |diagnostic| {
            let _ = to_watcher.send(match diagnostic.code() {
                DiagnosticCode::UiStalled => Event::Stalled { phase: phase(diagnostic.message()) },
                DiagnosticCode::UiResumed => Event::WentOn,
                _ => return,
            });
        });
        if let Some((_, before)) = self.0.watch.lock().unwrap_or_else(PoisonError::into_inner).replace((tap, send)) { let _ = before.send(Event::End); }
        app.stall_watchdog(self.0.after - SURE)
    }

    /// For a wait that the app wants, such as for a dialog of another program. It counts until the result is dropped.
    pub fn expected_wait(&self) -> ExpectedWait {
        self.0.shared.expected.fetch_add(1, SeqCst);
        ExpectedWait(self.0.shared.clone())
    }
}

impl Drop for Inner {
    /// The app ends by itself, so it doesn't hang.
    fn drop(&mut self) {
        if let Some((_, watcher)) = self.watch.get_mut().unwrap_or_else(PoisonError::into_inner).take() { let _ = watcher.send(Event::End); }
        self.shared.ended.store(true, SeqCst);
        if let Some(mut last) = lock_soon(&self.shared.last) && let Some(report) = &mut *last { crash::rename(&mut report.path, HANGS, HUNG) }
    }
}

/// What ran, such as `handler`. The rest of the text also has the name of the window, which can be private.
fn phase(message: &str) -> Option<String> {
    let phase = message.split_once(" in phase ")?.1.split(' ').next()?;
    (!phase.is_empty() && phase.bytes().all(|b| b.is_ascii_lowercase())).then(|| phase.to_owned())
}

fn complain(error: &io::Error) {
    #[cfg(feature = "logs")]
    log::error!("The report about a freeze could not be written: {error}");
    #[cfg(not(feature = "logs"))]
    let _ = io::Write::write_fmt(&mut io::stderr(), format_args!("The report about a freeze could not be written: {error}\n"));
}

struct Watcher { events: Receiver<Event>, send: Sender<Event>, shared: Arc<Shared>, after: Duration, thread: Option<system::Thread>, name: String }

impl Watcher {
    fn run(self) {
        let (mut number, mut since) = (0, None);
        while let Ok(event) = self.events.recv() {
            match event {
                Event::Stalled { phase } if number < MOST => {
                    let start = Instant::now();
                    if !self.is_freeze() { continue }
                    number += 1;
                    since = Some(start);
                    self.write(number, phase);
                }
                Event::Stalled { .. } => {}
                Event::WentOn => if let Some(start) = since.take() { self.shared.went_on(self.after - SURE + start.elapsed()) },
                Event::Stack { number, stack } => self.shared.add_stack(number, stack),
                Event::End => return,
            }
        }
    }

    /// Waits until it is sure, or until the app goes on.
    fn is_freeze(&self) -> bool {
        loop {
            let mut counted = Duration::ZERO;
            while counted < SURE {
                let start = Instant::now();
                if !self.lasts(SLICE) { return false }
                counted = if start.elapsed() > LATE { Duration::ZERO } else { counted + SLICE };
            }
            // A dialog of the system runs in the turn that opened it. But the app is alive then, and Windows and macOS know that.
            let waits = self.shared.expected.load(SeqCst) > 0 || self.thread.as_ref().is_some_and(|thread| thread.answers(ANSWER));
            if !waits { return true }
            // The app can hang after the dialog, in the same turn.
            if !self.lasts(self.after) { return false }
        }
    }

    /// Whether the app still stands after this time.
    fn lasts(&self, time: Duration) -> bool {
        let end = Instant::now() + time;
        loop {
            match self.events.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Err(RecvTimeoutError::Timeout) => return true,
                Ok(Event::Stack { number, stack }) => self.shared.add_stack(number, stack),
                Ok(Event::Stalled { .. }) => {}
                Ok(Event::End) => { let _ = self.send.send(Event::End); return false }
                Ok(Event::WentOn) | Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    /// Writes the report without the stack, because the user may end the app now. The stack comes from a thread of its own: the
    /// thread that hangs can hold a lock that the reader needs.
    fn write(&self, number: u32, phase: Option<String>) {
        let time = SystemTime::now();
        let phase = phase.map(|phase| format!(", in the phase \"{phase}\"")).unwrap_or_default();
        let message = format!("The app did not respond for {} seconds{phase}. {STILL}", self.after.as_secs_f64());
        let crashes = &self.shared.crashes.0;
        let text = crashes.text(time, &self.name, None, &message);
        // An app that ends now waits for the new file, to give it the other name. Only the end of the app holds the lock for long.
        let Some(mut last) = lock_soon(&self.shared.last) else { return };
        if self.shared.ended.load(SeqCst) { return }
        let path = match crashes.new_file(HANGS, time, &format!("{text}{NO_STACK}\n")) { Ok(path) => path, Err(error) => return complain(&error) };
        *last = Some(Report { number, path, text, stack: NO_STACK.to_owned() });
        drop(last);
        crashes.prune();
        let Some(thread) = self.thread.clone() else { return };
        let (send, shared) = (self.send.clone(), self.shared.clone());
        let read = move || {
            let stack = thread.stack().unwrap_or_else(|why| format!("(left out: {why})"));
            let _ = send.send(Event::Stack { number, stack: shared.crashes.0.backtrace(|| stack) });
        };
        let _ = thread::Builder::new().name("freeze stack".to_owned()).spawn(read);
    }
}

impl Shared {
    fn change(&self, change: impl FnOnce(&mut Report) -> bool) {
        let Some(mut last) = lock_soon(&self.last) else { return };
        let Some(report) = &mut *last else { return };
        if change(report) && let Err(error) = crash::write_private(&report.path, &format!("{}{}\n", report.text, report.stack.trim_end())) { complain(&error) }
    }

    fn add_stack(&self, number: u32, stack: String) {
        self.change(|report| { let this = report.number == number; if this { report.stack = stack } this });
    }

    fn went_on(&self, after: Duration) {
        self.change(|report| {
            // First the name, so that a start of the app right after this doesn't offer it.
            crash::rename(&mut report.path, HANGS, HUNG);
            report.text = report.text.replacen(STILL, &format!("Then it went on, after {:.1} seconds in all.", after.as_secs_f64()), 1);
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app can end at any time while its report is written. The next start must not say that it hung.
    #[test]
    fn an_app_that_ends_gets_no_report_that_it_does_not_know() {
        let dir = std::env::temp_dir().join(format!("ruwel-freeze-end-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let one = crash::tests::HOOK.lock().unwrap_or_else(PoisonError::into_inner);
        let before = std::panic::take_hook();
        let crashes = Crashes::install(crash::Config::new(&dir, "Notes 1.4"));
        std::panic::set_hook(before);
        drop(one);
        let freezes = Freezes::new(&crashes);
        let (send, events) = mpsc::channel();
        let watcher = Watcher { events, send, shared: freezes.0.shared.clone(), after: freezes.0.after, thread: None, name: "main".to_owned() };
        let reports = || std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|file| file.file_name().into_string().unwrap()).collect::<Vec<_>>();

        let ends = watcher.shared.last.lock().unwrap();
        watcher.write(1, None);
        assert_eq!(reports(), [""; 0], "the end of the app holds the lock");
        drop(ends);

        watcher.write(2, None);
        assert!(reports().len() == 1 && reports()[0].starts_with(HANGS), "{:?}", reports());
        drop(freezes);
        assert!(reports().len() == 1 && reports()[0].starts_with(HUNG), "{:?}", reports());
        watcher.write(3, None);
        assert_eq!(reports().len(), 1, "the app has ended");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
