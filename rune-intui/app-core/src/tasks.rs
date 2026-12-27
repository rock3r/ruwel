//! Long work that runs off the UI thread, with its progress, a way to cancel it, and one outcome. See
//! `docs/background-tasks.md`.
use rune::{App, AppHandle, Tx};
use std::{
    any::Any,
    error::Error,
    fmt, mem,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, Ordering}},
    time::Duration,
};

/// How long reports are joined before the window shows the last of them: at most 20 redraws a second for each task.
const JOIN: Duration = Duration::from_millis(50);

/// How a task ended.
#[derive(Debug)]
pub enum Outcome<T> {
    /// The work returned this value. That can also be after [`Tasks::cancel`], when the work was done before it saw that.
    Finished(T),
    Failed(Box<dyn Error + Send + Sync>),
    /// The work returned an error after [`Tasks::cancel`].
    Cancelled,
    /// The work panicked, with this message.
    Panicked(String),
}

/// The error of [`Task::check`].
#[derive(Debug)]
pub struct Cancelled;
impl fmt::Display for Cancelled { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("the task was cancelled") } }
impl Error for Cancelled {}

/// How far a task is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// From 0 to 1, or `None` when nobody can know it.
    pub fraction: Option<f32>,
    pub text: String,
}

/// What the work and the list have in common.
#[derive(Default)]
struct Shared { cancelled: AtomicBool, last: Mutex<Last> }

/// The last report, and whether something waits to show it.
#[derive(Default)]
struct Last { progress: Progress, waits: bool }

impl Shared {
    fn last(&self) -> MutexGuard<'_, Last> { self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) }
}

/// What the work of a task gets. It is on another thread than the state of the app.
pub struct Task { shared: Arc<Shared>, show: Arc<dyn Fn() + Send + Sync> }

impl Task {
    /// Says how far the work is, with a fraction from 0 to 1 or `None`. Call it as often as you like: the window shows only the
    /// last of the reports that come close together.
    pub fn report(&self, fraction: impl Into<Option<f32>>, text: impl Into<String>) {
        let fraction = fraction.into().filter(|f| f.is_finite()).map(|f| f.clamp(0.0, 1.0));
        let mut last = self.shared.last();
        last.progress = Progress { fraction, text: text.into() };
        if mem::replace(&mut last.waits, true) { return }
        drop(last);
        let show = self.show.clone();
        if rune::task::spawn_after("task progress", JOIN, move || show()).is_err() { (self.show)() }
    }

    /// An error after [`Tasks::cancel`]. The work must call it often, and return the error: nothing else stops it. It only reads
    /// one flag.
    pub fn check(&self) -> Result<(), Cancelled> { if self.shared.cancelled.load(Ordering::Relaxed) { Err(Cancelled) } else { Ok(()) } }
}

/// The number of a task. No other task of the same [`Tasks`] gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TaskId(pub u64);

/// A task that has not ended yet, as the window shows it.
pub struct Running { id: TaskId, title: String, progress: Progress, shared: Arc<Shared> }

impl Running {
    pub fn id(&self) -> TaskId { self.id }
    pub fn title(&self) -> &str { &self.title }
    pub fn progress(&self) -> &Progress { &self.progress }
    /// Whether the app asked the task to stop, and the work has not stopped yet.
    pub fn stopping(&self) -> bool { self.shared.cancelled.load(Ordering::Relaxed) }
}

type Get<S> = fn(&mut S) -> &mut Tasks<S>;

/// The background tasks of an app, which keeps them in its state and connects them once ([`connect`]).
pub struct Tasks<S: 'static> { app: Option<(AppHandle<S>, Get<S>)>, running: Vec<Running>, started: u64 }

impl<S> Default for Tasks<S> {
    fn default() -> Self { Self { app: None, running: Vec::new(), started: 0 } }
}

/// Gives `app`, before it runs, the tasks that its state keeps.
pub fn connect<S: 'static>(app: &App<S>, get: Get<S>) {
    let handle = app.handle();
    app.handle().update(move |s, tx| {
        tx.instant();
        get(s).app = Some((handle, get));
    });
}

impl<S: 'static> Tasks<S> {
    /// Runs `work` on another thread. When it ends, `end` gets the outcome on the UI thread, once. `end` does not run when the app
    /// quits first.
    ///
    /// # Panics
    ///
    /// Before the first update of an app that called [`connect`].
    pub fn start<T: Send + 'static>(
        &mut self,
        title: impl Into<String>,
        work: impl FnOnce(&Task) -> Result<T, Box<dyn Error + Send + Sync>> + Send + 'static,
        end: impl FnOnce(&mut S, Outcome<T>, &mut Tx) + Send + 'static,
    ) -> TaskId {
        let (handle, get) = self.app.clone().expect("tasks::connect gives the tasks their app before it runs");
        let id = TaskId(self.started);
        self.started += 1;
        let shared = Arc::<Shared>::default();
        self.running.push(Running { id, title: title.into(), progress: Progress::default(), shared: shared.clone() });

        let show = { let (handle, shared) = (handle.clone(), shared.clone()); move || {
            let progress = { let mut last = shared.last(); last.waits = false; last.progress.clone() };
            handle.update_if(move |s, tx| {
                tx.instant();
                let Some(task) = get(s).running.iter_mut().find(|task| task.id == id) else { return false };
                mem::replace(&mut task.progress, progress) != task.progress
            });
        } };
        let task = Task { shared, show: Arc::new(show) };
        // The work takes `end` when it runs. If there is no thread for it, `end` is still here.
        let end = Arc::new(Mutex::new(Some(move |outcome: Outcome<T>| handle.update(move |s, tx| {
            tx.instant();
            get(s).running.retain(|task| task.id != id);
            end(s, outcome, tx);
        }))));
        let take = |end: &Mutex<Option<_>>| end.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        let on_thread = end.clone();
        let spawned = rune::task::spawn("background task", move || {
            let Some(end) = take(&on_thread) else { return };
            end(match catch_unwind(AssertUnwindSafe(|| work(&task))) {
                Ok(Ok(value)) => Outcome::Finished(value),
                Ok(Err(_)) if task.check().is_err() => Outcome::Cancelled,
                Ok(Err(error)) => Outcome::Failed(error),
                Err(panic) => Outcome::Panicked(message(&*panic)),
            });
        });
        if let Err(error) = spawned && let Some(end) = take(&end) { end(Outcome::Failed(error.into())) }
        id
    }

    /// Asks the task to stop. It stays in the list until its work returns. Does nothing after the task ended.
    pub fn cancel(&mut self, id: TaskId) {
        if let Some(task) = self.running.iter().find(|task| task.id == id) { task.shared.cancelled.store(true, Ordering::Relaxed) }
    }

    /// The tasks that have not ended, the oldest first.
    pub fn running(&self) -> &[Running] { &self.running }
}

/// Nobody gets the outcomes now, so the work can stop.
impl<S> Drop for Tasks<S> {
    fn drop(&mut self) { for task in &self.running { task.shared.cancelled.store(true, Ordering::Relaxed) } }
}

fn message(panic: &(dyn Any + Send)) -> String {
    panic.downcast_ref::<&str>().map(|text| (*text).to_owned()).or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a text".to_owned())
}
