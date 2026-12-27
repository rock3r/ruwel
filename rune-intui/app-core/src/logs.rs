//! What the app logs with the `log` crate: in files that stay small, and in memory. See `docs/logs.md`.
use std::{
    collections::VecDeque,
    env,
    fmt::{self, Write as _},
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, ThreadId},
    time::{SystemTime, UNIX_EPOCH},
};

pub use log::{Level, LevelFilter};

use crate::redact::Redactor;

/// The most bytes of one message. The rest is cut.
const MESSAGE_BYTES: usize = 16 * 1024;

/// Where the logs go, and which.
#[derive(Clone, Debug)]
pub struct Config {
    level: LevelFilter,
    targets: Vec<(String, LevelFilter)>,
    files: Option<Files>,
    memory: usize,
    redactor: Redactor,
}

/// Log files with a limit on their size: `app.log` is the newest, then `app.1.log`, and so on.
#[derive(Clone, Debug)]
pub struct Files {
    pub dir: PathBuf,
    /// A file that would get bigger than this starts a new one.
    pub max_bytes: u64,
    /// The oldest file goes when there are more.
    pub max_files: usize,
}

impl Files {
    /// Five files of 2 MB.
    pub fn new(dir: impl Into<PathBuf>) -> Self { Self { dir: dir.into(), max_bytes: 2_000_000, max_files: 5 } }
}

impl Default for Config {
    /// `Info` and up, 4 MB in memory, no files, and without the user's name and home folder.
    fn default() -> Self {
        Self { level: LevelFilter::Info, targets: Vec::new(), files: None, memory: 4_000_000, redactor: Redactor::for_this_user() }
    }
}

impl Config {
    pub fn level(mut self, level: LevelFilter) -> Self { self.level = level; self }

    /// Another level for a module path and what is inside it, such as `wgpu_core`. The longest path that fits wins.
    pub fn level_for(mut self, target: impl Into<String>, level: LevelFilter) -> Self { self.targets.push((target.into(), level)); self }

    pub fn files(mut self, files: Files) -> Self { self.files = Some(files); self }

    /// About how many bytes of the newest records stay in memory.
    pub fn memory(mut self, bytes: usize) -> Self { self.memory = bytes; self }

    /// What to take out of each message. [`Redactor::none`] keeps all.
    pub fn redactor(mut self, redactor: Redactor) -> Self { self.redactor = redactor; self }

    fn level_of(&self, target: &str) -> LevelFilter {
        let inside = |module: &str| target.strip_prefix(module).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"));
        self.targets.iter().filter(|(module, _)| inside(module)).max_by_key(|(module, _)| module.len()).map_or(self.level, |(_, level)| *level)
    }
}

/// One message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Grows by one with each record, from 0.
    pub number: u64,
    pub time: SystemTime,
    pub level: Level,
    pub target: String,
    pub message: String,
}

impl Record {
    fn bytes(&self) -> usize { size_of::<Self>() + self.target.len() + self.message.len() }
}

/// The line of a log file. The next lines of a message start with a tab, so they can't look like a record.
impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:<5} {}: ", Utc(self.time), self.level, self.target)?;
        for c in self.message.chars() {
            match c {
                '\n' => f.write_str("\n\t")?,
                '\t' => f.write_char(c)?,
                c if c.is_control() => write!(f, "{}", c.escape_default())?,
                c => f.write_char(c)?,
            }
        }
        Ok(())
    }
}

/// The logs of this app. A clone is the same logs.
#[derive(Clone)]
pub struct Logs(Arc<Shared>);

struct Shared { config: Config, state: Mutex<State> }

struct State { next: u64, records: VecDeque<Arc<Record>>, bytes: usize, file: Option<LogFile>, file_error: Option<String>, watches: Vec<Watched> }

/// Tells one view about new records, until it is dropped. Made by [`Logs::watch`].
pub struct Watch { logs: Logs, id: Arc<()> }

struct Watched {
    id: Arc<()>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// There are records that [`Watch::take`] has not told about.
    new: bool,
    /// `wake` was called since the last [`Watch::take`].
    awake: bool,
    /// The thread that takes.
    reader: Option<ThreadId>,
    /// The last record came from that thread.
    own: bool,
}

impl Watched {
    /// Notes a record of this thread, and says whether to call `wake`.
    fn record(&mut self) -> bool {
        self.new = true;
        let own = self.reader == Some(thread::current().id());
        let wake = !self.awake && !(own && self.own);
        self.own = own;
        self.awake |= wake;
        wake
    }
}

impl Watch {
    /// Whether there are new records since the last call. The first call says yes.
    pub fn take(&self) -> bool {
        let mut state = self.logs.state();
        let Some(watched) = state.watches.iter_mut().find(|watched| Arc::ptr_eq(&watched.id, &self.id)) else { return false };
        watched.awake = false;
        watched.reader = Some(thread::current().id());
        std::mem::take(&mut watched.new)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // The callback goes after the lock, because what it holds may log when it goes.
        let mut state = self.logs.state();
        let at = state.watches.iter().position(|watched| Arc::ptr_eq(&watched.id, &self.id));
        let _watched = at.map(|at| state.watches.swap_remove(at));
        drop(state);
    }
}

impl Logs {
    /// Makes this the logger of the `log` crate, for the whole process. Call it once, first thing in `main`.
    ///
    /// A folder that can't be written is not an error here: the records stay in memory, and
    /// [`file_error`](Self::file_error) says why.
    pub fn install(config: Config) -> Result<Self, log::SetLoggerError> {
        let most = config.targets.iter().map(|(_, level)| *level).fold(config.level, Ord::max);
        let logs = Self::new(config);
        log::set_boxed_logger(Box::new(logs.clone()))?;
        log::set_max_level(most);
        Ok(logs)
    }

    /// Logs that only get what is sent to them as a [`log::Log`], for a test or an app with its own logger.
    pub fn new(config: Config) -> Self {
        let (file, file_error) = match config.files.clone().map(LogFile::open) {
            None => (None, None),
            Some(Ok(file)) => (Some(file), None),
            Some(Err(error)) => (None, Some(error.to_string())),
        };
        Self(Arc::new(Shared { config, state: Mutex::new(State { next: 0, records: VecDeque::new(), bytes: 0, file, file_error, watches: Vec::new() }) }))
    }

    /// The records in memory, the oldest first, from the one with this number.
    pub fn records_from(&self, number: u64) -> Vec<Arc<Record>> {
        let state = self.state();
        let start = state.records.partition_point(|record| record.number < number);
        state.records.range(start..).cloned().collect()
    }

    /// The number of the oldest record in memory, or of the next one if there is none.
    pub fn oldest(&self) -> u64 {
        let state = self.state();
        state.records.front().map_or(state.next, |record| record.number)
    }

    /// Calls `wake` when there is a new record, on the thread that logged it. It is not called again until
    /// [`Watch::take`], so many records wake a view once.
    ///
    /// A view may log while it is built. If each record woke it, it would be built again without end. So the second
    /// record in a row from the thread that takes does not call `wake`: the view shows it the next time it is built.
    pub fn watch(&self, wake: impl Fn() + Send + Sync + 'static) -> Watch {
        let id = Arc::new(());
        self.state().watches.push(Watched { id: id.clone(), wake: Arc::new(wake), new: true, awake: false, reader: None, own: false });
        Watch { logs: self.clone(), id }
    }

    /// The files, the newest first. Another running copy of the app has its own.
    pub fn file_paths(&self) -> Vec<PathBuf> {
        let state = self.state();
        state.file.iter().flat_map(LogFile::paths).collect()
    }

    /// The names of the files and the open files, the newest first. The lock keeps them from getting new names meanwhile.
    #[cfg(feature = "report")]
    pub(crate) fn open_files(&self) -> Vec<(String, io::Result<File>)> {
        let state = self.state();
        let paths = state.file.iter().flat_map(LogFile::paths);
        paths.map(|path| (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), File::open(&path))).collect()
    }

    /// Why the last record is not in a file, if it should be.
    pub fn file_error(&self) -> Option<String> { self.state().file_error.clone() }

    /// A panic in another thread doesn't stop the logs.
    fn state(&self) -> MutexGuard<'_, State> { self.0.state.lock().unwrap_or_else(PoisonError::into_inner) }
}

impl log::Log for Logs {
    fn enabled(&self, metadata: &log::Metadata) -> bool { metadata.level() <= self.0.config.level_of(metadata.target()) }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) { return }
        // Before the lock, because the message's own `Display` may log too.
        let message = message(record.args(), &self.0.config.redactor);
        let mut state = self.state();
        let record = Arc::new(Record { number: state.next, time: SystemTime::now(), level: record.level(), target: record.target().to_owned(), message });
        state.next += 1;
        if let Some(file) = &mut state.file { state.file_error = file.write(&record).err().map(|error| error.to_string()); }
        state.bytes += record.bytes();
        state.records.push_back(record);
        while state.bytes > self.0.config.memory && let Some(old) = state.records.pop_front() { state.bytes -= old.bytes(); }
        let wakes: Vec<_> = state.watches.iter_mut().filter_map(|watched| watched.record().then(|| watched.wake.clone())).collect();
        // After the lock, because a callback may read the logs, and log.
        drop(state);
        for wake in wakes { wake() }
    }

    /// Each record is written at once.
    fn flush(&self) {}
}

fn message(args: &fmt::Arguments, redactor: &Redactor) -> String {
    let mut message = redactor.redact(&args.to_string()).into_owned();
    if message.len() > MESSAGE_BYTES {
        let cut = message.len() - message.floor_char_boundary(MESSAGE_BYTES);
        message.truncate(message.len() - cut);
        let _ = write!(message, "… ({cut} more bytes)");
    }
    // The limit of the memory counts the text, not what a cut message had before.
    message.shrink_to_fit();
    message
}

struct LogFile {
    files: Files,
    name: String,
    file: Option<File>,
    bytes: u64,
    /// Held while the app runs, so a second copy of the app takes other files.
    _lock: File,
}

impl LogFile {
    fn open(files: Files) -> io::Result<Self> {
        fs::create_dir_all(&files.dir)?;
        let (name, lock) = free_name(&files.dir)?;
        let mut this = Self { files, name, file: None, bytes: 0, _lock: lock };
        // `max_files` may be less than the last time.
        for n in this.files.max_files.max(1).. {
            if fs::remove_file(this.path(n)).is_err() { break }
        }
        this.reopen()?;
        Ok(this)
    }

    fn path(&self, n: usize) -> PathBuf {
        self.files.dir.join(if n == 0 { format!("{}.log", self.name) } else { format!("{}.{n}.log", self.name) })
    }

    fn paths(&self) -> impl Iterator<Item = PathBuf> { (0..self.files.max_files.max(1)).map(|n| self.path(n)).filter(|path| path.exists()) }

    fn reopen(&mut self) -> io::Result<&mut File> {
        let file = File::options().create(true).append(true).open(self.path(0))?;
        self.bytes = file.metadata()?.len();
        Ok(self.file.insert(file))
    }

    fn write(&mut self, record: &Record) -> io::Result<()> {
        let line = format!("{record}\n");
        if self.bytes > 0 && self.bytes + line.len() as u64 > self.files.max_bytes { self.start_new()?; }
        let file = match &mut self.file { Some(file) => file, None => self.reopen()? };
        file.write_all(line.as_bytes())?;
        self.bytes += line.len() as u64;
        Ok(())
    }

    fn start_new(&mut self) -> io::Result<()> {
        // Windows doesn't rename an open file.
        self.file = None;
        let last = self.files.max_files.max(1) - 1;
        if last == 0 { fs::remove_file(self.path(0))?; }
        for n in (0..last).rev() {
            let from = self.path(n);
            if from.exists() { fs::rename(from, self.path(n + 1))?; }
        }
        self.bytes = 0;
        Ok(())
    }
}

/// `app`, or `app-2` and so on while other copies of the app run.
fn free_name(dir: &Path) -> io::Result<(String, File)> {
    for n in 1..100 {
        let name = if n == 1 { "app".to_owned() } else { format!("app-{n}") };
        let lock = File::options().create(true).write(true).truncate(false).open(dir.join(format!("{name}.lock")))?;
        match lock.try_lock() {
            Ok(()) => return Ok((name, lock)),
            Err(fs::TryLockError::WouldBlock) => {}
            Err(fs::TryLockError::Error(error)) => return Err(error),
        }
    }
    Err(io::Error::other("99 copies of the app write logs in this folder"))
}

/// Where the logs of an app belong on this OS. `app` is the name of its folder there, such as `com.example.notes`.
///
/// macOS: `~/Library/Logs/<app>`. Windows: `%LOCALAPPDATA%\<app>\logs`. Others: `$XDG_STATE_HOME/<app>/logs`, or
/// `~/.local/state/<app>/logs`.
pub fn log_dir(app: &str) -> Option<PathBuf> {
    let folder = |key| env::var_os(key).map(PathBuf::from).filter(|path| path.is_absolute());
    if cfg!(target_vendor = "apple") {
        Some(env::home_dir()?.join("Library/Logs").join(app))
    } else if cfg!(windows) {
        Some(folder("LOCALAPPDATA")?.join(app).join("logs"))
    } else {
        Some(folder("XDG_STATE_HOME").or_else(|| Some(env::home_dir()?.join(".local/state")))?.join(app).join("logs"))
    }
}

/// `2026-12-27T08:15:02.123Z`: the time in UTC, so a log doesn't say where the user is.
struct Utc(SystemTime);

impl fmt::Display for Utc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let since = self.0.duration_since(UNIX_EPOCH).unwrap_or_default();
        let (days, second) = (since.as_secs() / 86_400, since.as_secs() % 86_400);
        // Howard Hinnant's `civil_from_days`, for days after 1970. Its years start in March.
        let day = days + 719_468;
        let (era, day) = (day / 146_097, day % 146_097);
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let date = day - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = era * 400 + year + u64::from(month <= 2);
        write!(f, "{year:04}-{month:02}-{date:02}T{:02}:{:02}:{:02}.{:03}Z", second / 3600, second / 60 % 60, second % 60, since.subsec_millis())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_time_is_written_in_utc() {
        for (seconds, text) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_400, "2000-02-29T00:00:00.000Z"),
            (1_709_251_199, "2024-02-29T23:59:59.000Z"),
            (1_735_689_600, "2025-01-01T00:00:00.000Z"),
            (4_107_542_400, "2100-03-01T00:00:00.000Z"),
        ] {
            assert_eq!(Utc(UNIX_EPOCH + Duration::from_secs(seconds)).to_string(), text);
        }
    }
}
