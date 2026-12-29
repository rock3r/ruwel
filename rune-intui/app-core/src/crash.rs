//! A panic leaves a report in a folder of the app, and the next start of the app finds it. It sends nothing. See
//! `docs/crash-reports.md`.
use std::{
    backtrace::Backtrace,
    cell::Cell,
    fmt::{Display, Write as _},
    fs::{self, DirBuilder, File},
    io::{self, Write as _},
    panic::{self, AssertUnwindSafe, PanicHookInfo, catch_unwind},
    path::{Path, PathBuf},
    process,
    sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError, atomic::{AtomicU32, Ordering::Relaxed}, mpsc},
    thread::{self, ThreadId},
    time::{Duration, Instant, SystemTime},
};

use crate::{place::{Utc, app_folder}, redact::Redactor};

/// The most bytes of each part of a report.
const LINE_BYTES: usize = 500;
const MESSAGE_BYTES: usize = 16 * 1024;
#[cfg(feature = "logs")]
const LOG_BYTES: usize = 64 * 1024;
const SYSTEM_BYTES: usize = 16 * 1024;
const BACKTRACE_BYTES: usize = 128 * 1024;

/// The most reports of one run about panics that didn't stop the app, such as one worker thread that panics each second.
const MOST_WENT_ON: u32 = 5;

const NO_BACKTRACE: &str = "(left out: the app ended before the names of the functions were read)";

/// The standard library stops the app after a panic with one of these messages, in any thread.
const CANNOT_UNWIND: [&str; 2] = ["panic in a function that cannot unwind", "panic in a destructor during cleanup"];

/// The start of the name of a report. The time comes next, so the names sort by age.
const STOPPED: &str = "crash-";
const OFFERED: &str = "offered-";
const WENT_ON: &str = "panic-";
/// The UI thread hangs, or hung until something ended the app (`freeze`).
#[cfg(feature = "freeze")]
pub(crate) const HANGS: &str = "freeze-";
#[cfg(feature = "freeze")]
pub(crate) const HUNG: &str = "unfroze-";
/// The starts of the reports that the next start of the app offers.
const TO_OFFER: &[&str] = &[STOPPED, #[cfg(feature = "freeze")] HANGS];

thread_local! {
    /// This thread writes a report. A panic there must not start another one.
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

/// Where the reports go, and what is in them.
#[derive(Clone)]
pub struct Config {
    dir: PathBuf,
    app: String,
    redactor: Redactor,
    max_reports: usize,
    max_wait: Duration,
    #[cfg(feature = "logs")]
    logs: Option<crate::logs::Logs>,
}

impl Config {
    /// `app` is its name and version, for the reader of a report. `dir` is a folder for these reports only, such as
    /// [`crash_dir`]. It is made at the first panic.
    pub fn new(dir: impl Into<PathBuf>, app: impl Into<String>) -> Self {
        Self { dir: dir.into(), app: app.into(), redactor: Redactor::for_this_user(), max_reports: 10, max_wait: Duration::from_secs(10), #[cfg(feature = "logs")] logs: None }
    }

    /// What to take out of each part, in place of [`Redactor::for_this_user`].
    pub fn redactor(mut self, redactor: Redactor) -> Self { self.redactor = redactor; self }

    /// Adds the last lines in memory.
    #[cfg(feature = "logs")]
    pub fn logs(mut self, logs: &crate::logs::Logs) -> Self { self.logs = Some(logs.clone()); self }

    /// The most reports in the folder. The default is 10. A report has at most about 230 KB.
    pub fn max_reports(mut self, reports: usize) -> Self { self.max_reports = reports.max(1); self }

    /// How long a panic waits for its report. The default is 10 seconds, which is for a disk that doesn't answer, and for a
    /// debug build with very many names to read. A report that is late has no backtrace.
    pub fn max_wait(mut self, wait: Duration) -> Self { self.max_wait = wait; self }
}

/// The panic hook of this app. A clone is the same one.
#[derive(Clone)]
pub struct Crashes(pub(crate) Arc<Shared>);

pub(crate) struct Shared {
    pub(crate) config: Config,
    /// The thread that installed the hook. A panic there stops the app, unless something catches it.
    main: ThreadId,
    system: Mutex<Option<String>>,
    /// The reports of this run.
    written: Mutex<Vec<(ThreadId, PathBuf)>>,
    next: AtomicU32,
    went_on: AtomicU32,
    /// A test holds it to make the names of the functions slow to read.
    #[cfg(test)]
    slow: Mutex<()>,
}

/// The report of a crash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReport { path: PathBuf, name: String }

impl CrashReport {
    pub fn path(&self) -> &Path { &self.path }

    /// The name of its file when it was written, such as `crash-2026-12-27T08-15-02.123Z-4711-0.txt`.
    pub fn name(&self) -> &str { &self.name }

    /// The app didn't crash: it hung, and something ended it. See `freeze`.
    #[cfg(feature = "freeze")]
    pub fn is_freeze(&self) -> bool { self.name.starts_with(HANGS) }

    /// Notes that the user knows about it, so [`Crashes::found`] doesn't give it again. The file stays, with another name.
    pub fn offered(&mut self) { for start in TO_OFFER { rename(&mut self.path, start, OFFERED) } }
}

impl Crashes {
    /// Call it first thing in `main`, on the main thread. The panic hook that was there before still runs, first.
    pub fn install(config: Config) -> Self {
        let shared = Arc::new(Shared {
            config, main: thread::current().id(), system: Mutex::default(), written: Mutex::default(), next: AtomicU32::new(0), went_on: AtomicU32::new(0),
            #[cfg(test)]
            slow: Mutex::default(),
        });
        let (before, hook) = (panic::take_hook(), shared.clone());
        panic::set_hook(Box::new(move |info| {
            before(info);
            on_panic(&hook, info);
        }));
        Self(shared)
    }

    /// The text about the system for the next reports, such as a [`SystemInfo`](crate::system::SystemInfo). The hook can't
    /// collect it, because that calls the OS, and only works on the UI thread.
    pub fn set_system(&self, info: impl Display) {
        let info = info.to_string();
        *self.0.system.lock().unwrap_or_else(PoisonError::into_inner) = Some(info);
    }

    /// Call it when something caught a panic of the main thread, such as in `App::on_panic`. Without this, the next start
    /// says that the app stopped. It gives the reports of the panics since the last call, so that the app can offer them.
    pub fn went_on(&self) -> Vec<CrashReport> {
        let Some(mut written) = lock_soon(&self.0.written) else { return Vec::new() };
        let stopped = written.iter_mut().filter(|(_, path)| name(path).starts_with(STOPPED));
        stopped.map(|(_, path)| { rename(path, STOPPED, WENT_ON); CrashReport { name: name(path).to_owned(), path: path.clone() } }).collect()
    }

    /// The reports of earlier runs that stopped, which the user doesn't know about yet, the oldest first.
    pub fn found(&self) -> Vec<CrashReport> {
        let own: Vec<PathBuf> = lock_soon(&self.0.written).iter().flat_map(|written| written.iter().map(|(_, path)| path.clone())).collect();
        let mut files: Vec<_> = TO_OFFER.iter().flat_map(|start| files(&self.0.config.dir, start)).filter(|path| !own.contains(path)).collect();
        files.sort_by(|a, b| age(a).cmp(age(b)));
        files.into_iter().map(|path| CrashReport { name: name(&path).to_owned(), path }).collect()
    }
}

/// Where the crash reports of an app belong on this OS. `app` is the name of its folder there, such as `com.example.notes`.
///
/// macOS: `~/Library/Logs/<app>/crashes`. Windows: `%LOCALAPPDATA%\<app>\crashes`. Others: `$XDG_STATE_HOME/<app>/crashes`,
/// or `~/.local/state/<app>/crashes`.
pub fn crash_dir(app: &str) -> Option<PathBuf> { Some(app_folder(app)?.join("crashes")) }

/// What the hook takes from the thread that panicked.
struct Panic { time: SystemTime, message: String, place: String, thread: ThreadId, thread_name: String, backtrace: Backtrace, cannot_unwind: bool, stops: bool }

fn on_panic(shared: &Arc<Shared>, info: &PanicHookInfo) {
    if WRITING.get() { return }
    let thread = thread::current();
    let message = info.payload_as_str().unwrap_or("The panic has no text.");
    let cannot_unwind = CANNOT_UNWIND.contains(&message);
    let stops = cfg!(panic = "abort") || cannot_unwind || thread.id() == shared.main;
    if !stops && shared.went_on.fetch_add(1, Relaxed) >= MOST_WENT_ON { return }
    let panic = Arc::new(Panic {
        time: SystemTime::now(),
        message: message.to_owned(),
        place: info.location().map(ToString::to_string).unwrap_or_default(),
        thread: thread.id(),
        thread_name: thread.name().unwrap_or("without a name").to_owned(),
        // It only takes the addresses. The names come later, in `write`.
        backtrace: Backtrace::force_capture(),
        cannot_unwind,
        stops,
    });
    // Another panic on this thread now would end the process at once. On a thread of its own it only ends that thread, and
    // one that waits without end doesn't stop this one.
    let (done, wait) = mpsc::channel();
    let work = {
        let (shared, panic) = (shared.clone(), panic.clone());
        move || {
            WRITING.set(true);
            let written = shared.write(&panic);
            let start = written.as_ref().ok().cloned();
            let _ = done.send(written.map(drop));
            if let Some((path, text)) = start { shared.add_backtrace(&panic, &path, &text) }
        }
    };
    let end = Instant::now() + shared.config.max_wait;
    let written = match thread::Builder::new().name("crash report".to_owned()).spawn(work) {
        Ok(_) => {
            let written = wait.recv_timeout(shared.config.max_wait).unwrap_or_else(|error| Err(io::Error::other(error)));
            // It gives an error as soon as the thread ends. An app that goes on gets its backtrace meanwhile: this thread can
            // hold a lock that the window waits for.
            if panic.stops { let _ = wait.recv_timeout(end.saturating_duration_since(Instant::now())); }
            written
        }
        Err(_) => { WRITING.set(true); let written = shared.write(&panic).map(drop); WRITING.set(false); written }
    };
    // `eprintln!` panics when it can't write.
    if let Err(error) = written { let _ = writeln!(io::stderr(), "The crash report could not be written: {error}"); }
}

impl Shared {
    /// Writes the report without the backtrace, and gives its path and its text. To read the names of the functions can take
    /// many seconds in a debug build of a large app, and the user may end the app before that.
    fn write(&self, panic: &Panic) -> io::Result<(PathBuf, String)> {
        let text = self.text(panic.time, &panic.thread_name, Some(&panic.place), &panic.message);
        let path = self.new_file(if panic.stops { STOPPED } else { WENT_ON }, panic.time, &format!("{text}{NO_BACKTRACE}\n"))?;
        if let Some(mut written) = lock_soon(&self.written) {
            // The panic before this one is the cause, and it did stop the app.
            if panic.cannot_unwind && let Some((_, cause)) = written.iter_mut().rfind(|(thread, _)| *thread == panic.thread) { rename(cause, WENT_ON, STOPPED) }
            written.push((panic.thread, path.clone()));
        }
        self.prune();
        Ok((path, text))
    }

    /// Writes a report with this start of its name, and gives its path.
    pub(crate) fn new_file(&self, start: &str, time: SystemTime, text: &str) -> io::Result<PathBuf> {
        let dir = &self.config.dir;
        let mut folder = DirBuilder::new();
        folder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.create(dir)?;
        let time = Utc(time).to_string().replace(':', "-");
        let path = dir.join(format!("{start}{time}-{}-{}.txt", process::id(), self.next.fetch_add(1, Relaxed)));
        write_private(&path, text)?;
        Ok(path)
    }

    /// Writes the report again, with the backtrace.
    fn add_backtrace(&self, panic: &Panic, path: &Path, text: &str) {
        #[cfg(test)]
        let _slow = self.slow.lock().unwrap_or_else(PoisonError::into_inner);
        let backtrace = self.backtrace(|| panic.backtrace.to_string());
        // `went_on` can give it another name. The lock keeps the name until the end.
        let Some(written) = lock_soon(&self.written) else { return };
        let end = |path: &Path| name(path).split_once('-').map(|(_, end)| end.to_owned());
        let path = written.iter().map(|(_, now)| now.as_path()).find(|now| end(now) == end(path)).unwrap_or(path);
        // `prune`, or the next start of the app, may have taken it.
        if path.exists() { let _ = write_private(path, &format!("{text}{}\n", backtrace.trim_end())); }
    }

    pub(crate) fn backtrace(&self, read: impl FnOnce() -> String) -> String { part(&self.config.redactor, BACKTRACE_BYTES, || Ok(read())) }

    /// All but the backtrace. Everything in it is redacted. A part that fails says so, and the others are still there.
    pub(crate) fn text(&self, time: SystemTime, thread: &str, place: Option<&str>, message: &str) -> String {
        let redactor = &self.config.redactor;
        let mut text = String::new();
        for (name, value) in [("App", Some(&*self.config.app)), ("Time", Some(&*Utc(time).to_string())), ("Thread", Some(thread)), ("Place", place)] {
            let Some(value) = value else { continue };
            let value = part(redactor, LINE_BYTES, || Ok(value.to_owned()));
            let _ = writeln!(text, "{name}: {}", value.replace(char::is_control, " "));
        }
        let mut add = |title: &str, body: String| { let _ = write!(text, "\n{title}\n{}\n", body.trim_end()); };
        add("Message:", part(redactor, MESSAGE_BYTES, || Ok(message.to_owned())));
        #[cfg(feature = "logs")]
        if let Some(logs) = &self.config.logs {
            add("The last lines of the log:", part(redactor, usize::MAX, || {
                let records = logs.newest(LOG_BYTES).ok_or("the logs were in use")?;
                Ok(records.iter().map(|record| format!("{record}\n")).collect())
            }));
        }
        add("The system:", part(redactor, SYSTEM_BYTES, || {
            let system = lock_soon(&self.system).ok_or("it was in use")?.clone();
            Ok(system.unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)))
        }));
        text += "\nBacktrace:\n";
        text
    }

    /// Removes the reports that are too many: first those of panics and freezes that didn't stop the app, then those that the user knows
    /// about, and the oldest first. So a crash at each start doesn't fill the disk, and its last reports stay.
    pub(crate) fn prune(&self) {
        let dir = &self.config.dir;
        let by_age = |starts: &[&str]| { let mut all: Vec<_> = starts.iter().flat_map(|start| files(dir, start)).collect(); all.sort_by(|a, b| age(a).cmp(age(b))); all };
        let reports: Vec<PathBuf> = [&[WENT_ON, #[cfg(feature = "freeze")] HUNG][..], &[OFFERED], TO_OFFER].into_iter().flat_map(by_age).collect();
        for path in reports.iter().take(reports.len().saturating_sub(self.config.max_reports)) { let _ = fs::remove_file(path); }
        // What a process left that ended while it wrote. A new one can be of a process that writes now.
        let old = |path: &PathBuf| fs::metadata(path).and_then(|about| about.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age.as_secs() > 60));
        for path in files(dir, ".").iter().filter(|path| old(path)) { let _ = fs::remove_file(path); }
    }
}

/// One part of a report, without private data, and not longer than this. What can't be redacted is not in it.
fn part(redactor: &Redactor, most: usize, read: impl FnOnce() -> Result<String, &'static str>) -> String {
    let clean = || read().map(|text| {
        let mut clean = redactor.redact_part(&text, 0..text.floor_char_boundary(most)).into_owned();
        clean.truncate(clean.floor_char_boundary(most));
        if text.len() > most { let _ = write!(clean, "… (cut, it had {} bytes)", text.len()); }
        clean
    });
    match catch_unwind(AssertUnwindSafe(clean)) {
        Ok(Ok(text)) => text,
        Ok(Err(why)) => format!("(left out: {why})"),
        Err(_) => "(left out: it failed)".to_owned(),
    }
}

/// The lock, unless something holds it for long. That can be the thread that panicked, which waits for the report.
pub(crate) fn lock_soon<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    for _ in 0..20 {
        match mutex.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(error)) => return Some(error.into_inner()),
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
        }
    }
    None
}

/// Writes a file that only this user can read, where the OS has that. On Windows the folder of the user already says so.
/// It gets its name when all of it is on the disk.
pub(crate) fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let unfinished = path.with_file_name(format!(".{}.tmp", name(path)));
    // A crash of a process with the same number left it.
    let _ = fs::remove_file(&unfinished);
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options.open(&unfinished).and_then(|mut file| { file.write_all(text.as_bytes())?; file.sync_all() }).and_then(|()| fs::rename(&unfinished, path));
    if written.is_err() { let _ = fs::remove_file(&unfinished); }
    written
}

/// The time in the name of a report, and what follows.
fn age(path: &Path) -> &str { name(path).split_once('-').map_or("", |(_, age)| age) }

fn name(path: &Path) -> &str { path.file_name().and_then(|name| name.to_str()).unwrap_or_default() }

/// The files whose name has this start, the oldest first.
fn files(dir: &Path, start: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|file| file.path()).filter(|path| name(path).starts_with(start)).collect();
    files.sort();
    files
}

/// Gives a report another start of its name. If that fails, it keeps its name, and is offered once more.
pub(crate) fn rename(path: &mut PathBuf, from: &str, to: &str) {
    let Some(rest) = name(path).strip_prefix(from) else { return };
    let new = path.with_file_name(format!("{to}{rest}"));
    if fs::rename(&*path, &new).is_ok() { *path = new }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn ann() -> Redactor { let mut redactor = Redactor::none(); redactor.hide("ann", "<user>"); redactor }

    #[test]
    fn a_part_is_redacted_before_it_is_cut() {
        assert_eq!(part(&ann(), 100, || Ok("for ann".into())), "for <user>");
        assert_eq!(part(&ann(), 6, || Ok("for ann".into())), "for <u… (cut, it had 7 bytes)", "no piece of the name");
        assert_eq!(part(&ann(), 5, || Ok("éééé".into())), "éé… (cut, it had 8 bytes)");
    }

    #[test]
    fn a_part_that_fails_leaves_the_others() {
        assert_eq!(part(&ann(), 100, || panic!("ann")), "(left out: it failed)");
        assert_eq!(part(&ann(), 100, || Err("it was in use")), "(left out: it was in use)");
    }

    /// The process has one hook, so one test at a time sets it.
    pub(crate) static HOOK: Mutex<()> = Mutex::new(());

    /// It can hold a lock that the window waits for.
    #[test]
    fn a_thread_that_panics_while_the_app_goes_on_does_not_wait_for_the_backtrace() {
        let _one = HOOK.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("ruwel-crash-slow-{}", process::id()));
        let max_wait = Duration::from_secs(30);
        let before = panic::take_hook();
        let crashes = Crashes::install(Config::new(&dir, "Notes").max_wait(max_wait));
        let slow = crashes.0.slow.lock().unwrap();
        let start = Instant::now();
        let _ = thread::spawn(|| panic!("of the worker")).join();
        let waited = start.elapsed();
        panic::set_hook(before);
        let texts: Vec<_> = files(&dir, WENT_ON).iter().map(|path| fs::read_to_string(path).unwrap()).collect();
        drop(slow);
        let _ = fs::remove_dir_all(&dir);
        assert!(texts.iter().any(|text| text.contains("of the worker") && text.contains(NO_BACKTRACE)), "the report is there: {texts:?}");
        assert!(waited < max_wait, "{waited:?}");
    }

    /// A panic in the code that writes a report would start another report, and so on.
    #[test]
    fn a_panic_of_the_writer_leaves_no_report() {
        let _one = HOOK.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("ruwel-crash-writer-{}", process::id()));
        let before = panic::take_hook();
        Crashes::install(Config::new(&dir, "Notes"));
        for writes in [true, false] { let _ = thread::spawn(move || { WRITING.set(writes); panic!("of the writer: {writes}") }).join(); }
        panic::set_hook(before);
        let texts: String = files(&dir, WENT_ON).iter().map(|path| fs::read_to_string(path).unwrap()).collect();
        let _ = fs::remove_dir_all(&dir);
        assert!(texts.contains("of the writer: false") && !texts.contains("of the writer: true"), "{texts}");
    }

    #[cfg(feature = "logs")]
    fn shared(name: &str) -> (PathBuf, crate::logs::Logs, Shared, Panic) {
        let dir = std::env::temp_dir().join(format!("ruwel-crash-{name}-{}", process::id()));
        let logs = crate::logs::Logs::new(crate::logs::Config::default());
        let main = thread::current().id();
        let config = Config::new(&dir, "Notes").logs(&logs);
        let panic = Panic {
            time: SystemTime::now(), message: "it broke".into(), place: "a.rs:1:2".into(), thread: main, thread_name: "main".into(),
            backtrace: Backtrace::force_capture(), cannot_unwind: false, stops: true,
        };
        (dir, logs, Shared { config, main, system: Mutex::default(), written: Mutex::default(), next: AtomicU32::new(0), went_on: AtomicU32::new(0), slow: Mutex::default() }, panic)
    }

    /// The thread that panicked holds the locks, and waits for the report.
    #[cfg(feature = "logs")]
    #[test]
    fn a_lock_that_is_held_leaves_only_its_part_out() {
        let (dir, logs, shared, panic) = shared("locks");
        let held = (logs.state(), shared.system.lock().unwrap(), shared.written.lock().unwrap());
        let (path, _) = thread::scope(|scope| scope.spawn(|| shared.write(&panic).unwrap()).join().unwrap());
        drop(held);
        let text = fs::read_to_string(path).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert!(text.contains("The last lines of the log:\n(left out: the logs were in use)") && text.contains("The system:\n(left out: it was in use)"), "{text}");
        assert!(text.contains("Message:\nit broke\n"), "{text}");
    }

    #[cfg(feature = "logs")]
    #[test]
    fn a_report_is_on_the_disk_before_its_backtrace() {
        let (dir, _, shared, panic) = shared("two-steps");
        let (path, text) = shared.write(&panic).unwrap();
        let first = fs::read_to_string(&path).unwrap();
        assert!(first.contains("Message:\nit broke\n") && first.ends_with(&format!("Backtrace:\n{NO_BACKTRACE}\n")), "{first}");
        // The app goes on before the backtrace is there.
        let crashes = Crashes(Arc::new(shared));
        crashes.went_on();
        crashes.0.add_backtrace(&panic, &path, &text);
        let all: Vec<_> = fs::read_dir(&dir).unwrap().map(|file| file.unwrap().path()).collect();
        let second = fs::read_to_string(&all[0]).unwrap();
        // The next start took it.
        fs::remove_file(&all[0]).unwrap();
        crashes.0.add_backtrace(&panic, &path, &text);
        let left = fs::read_dir(&dir).unwrap().count();
        let _ = fs::remove_dir_all(&dir);
        assert!(second.contains("crash::tests") && !second.contains(NO_BACKTRACE), "{second}");
        assert!(all.len() == 1 && name(&all[0]).starts_with(WENT_ON), "{all:?}");
        assert_eq!(left, 0);
    }
}
