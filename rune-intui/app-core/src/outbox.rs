//! Files that the app's server must still get. They stay in a folder until it has them, also after a restart. See
//! `docs/uploads.md`.
use crate::upload::{Delay, Receipt, UploadError, UploadId, Uploader};
use std::{
    error::Error,
    fmt,
    fs::{self, DirBuilder, File, OpenOptions, TryLockError},
    io::{self, Read, Seek, Write},
    mem,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The starts of the names in the folder. After it come the time in milliseconds and the id.
const QUEUED: &str = "queued";
const FAILED: &str = "failed";
const UNFINISHED: &str = "unfinished";
/// The file that a process locks while it adds another one.
const LOCK: &str = "lock";

/// Where the outbox is, and its limits.
pub struct Config { dir: PathBuf, uploader: Uploader, content_type: String, max_files: usize, max_bytes: u64, max_age: Duration, waits: (Duration, Duration) }

impl Config {
    /// `dir` is a folder for this outbox alone.
    pub fn new(dir: impl Into<PathBuf>, uploader: Uploader) -> Self {
        let (day, minute) = (Duration::from_secs(24 * 60 * 60), Duration::from_secs(60));
        Self { dir: dir.into(), uploader, content_type: "application/zip".to_owned(), max_files: 20, max_bytes: 100 << 20, max_age: 30 * day, waits: (minute / 2, 60 * minute) }
    }
    /// The type of all files. `application/zip` at first.
    pub fn content_type(mut self, content_type: impl Into<String>) -> Self { self.content_type = content_type.into(); self }
    /// How many files the folder takes, and how many bytes in all, also from other processes. 20 files and 100 MB at first.
    pub fn limits(mut self, files: usize, bytes: u64) -> Self { (self.max_files, self.max_bytes) = (files, bytes); self }
    /// How long the outbox tries to send a file, and then how long it keeps it. 30 days at first.
    pub fn max_age(mut self, age: Duration) -> Self { self.max_age = age; self }
    /// The wait after the first try that fails, and the longest one. Each wait is twice the one before. Half a minute and an hour at
    /// first. The outbox also looks for files of other processes after the longest wait.
    pub fn waits(mut self, first: Duration, longest: Duration) -> Self { self.waits = (first, longest); self }
}

/// What happens with a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The server doesn't have it yet, and the outbox will try again. With the reason why the last try failed.
    Queued(Option<Delay>),
    /// This many bytes are out.
    Sending(u64),
    /// The server has it. The file is gone from the folder.
    Sent(Receipt),
    /// The outbox tries no more. The file is still there, for the user. There is no error for a file that got too old, or that failed
    /// in an earlier run.
    Failed(Option<UploadError>),
}

/// A file in the outbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: UploadId,
    /// When the app added it.
    pub added: SystemTime,
    pub bytes: u64,
    pub state: State,
}

/// Why a file didn't go into the outbox.
#[derive(Debug)]
pub enum AddError { Full, Io(io::Error) }
impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self { Self::Full => f.write_str("too much waits to be sent"), Self::Io(error) => write!(f, "the file could not be kept: {error}") }
    }
}
impl Error for AddError {}
impl From<io::Error> for AddError { fn from(error: io::Error) -> Self { Self::Io(error) } }

/// The files that must go to the server. A thread sends one after the other. When this is dropped, the thread stops and the files stay.
pub struct Outbox { shared: Arc<Shared>, worker: Option<JoinHandle<()>> }

struct Shared {
    config: Config,
    on_change: Box<dyn Fn() + Send + Sync>,
    now: Mutex<Now>,
    wake: Condvar,
    /// One `add` after the other, so that all of them together stay below the limits. [`LOCK`] does this for other processes.
    adds: Mutex<()>,
}

#[derive(Default)]
struct Now {
    entries: Vec<Entry>,
    /// How many tries failed since the last one that didn't.
    failures: u32,
    /// The end of the outbox's own wait, and of the one that the server asked for.
    wait: Option<Instant>,
    server_wait: Option<Instant>,
    stop: bool,
}

/// The open file has the lock that keeps other processes away from it. The system frees it when the process ends in any way.
struct Entry { item: Item, path: PathBuf, file: Option<File>, tries: u32 }

impl Outbox {
    /// Takes the files that an earlier run left, and starts to send. `on_change` runs on another thread after each change that the
    /// outbox makes itself, up to 20 times a second. It must be fast, such as a wake of the window.
    pub fn open(config: Config, on_change: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let mut folder = DirBuilder::new();
        folder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.create(&config.dir)?;
        let shared = Arc::new(Shared { config, on_change: Box::new(on_change), now: Mutex::default(), wake: Condvar::new(), adds: Mutex::default() });
        shared.look(&mut shared.now());
        let worker = { let shared = shared.clone(); thread::Builder::new().name("outbox".to_owned()).spawn(move || shared.work())? };
        Ok(Self { shared, worker: Some(worker) })
    }

    /// Keeps a file until the server has it. It is on the disk when this returns, so don't call it on the UI thread with a large file.
    pub fn add(&self, bytes: &[u8]) -> Result<UploadId, AddError> {
        let config = &self.shared.config;
        let id = UploadId::random()?;
        // The time in the name has only milliseconds.
        let added = time(millis(SystemTime::now()));
        let size = bytes.len() as u64;
        // The lock of `now` stays free, because the UI thread can ask for the items while this waits for the disk.
        let _turn = self.shared.adds.lock().unwrap_or_else(PoisonError::into_inner);
        let lock = private().write(true).create(true).truncate(false).open(config.dir.join(LOCK))?;
        // On a disk without locks, two processes can get past the limits.
        let _ = lock.lock();
        // Also the files of other processes.
        let (files, used) = found(&config.dir).fold((0, 0), |(files, used), (path, ..)| (files + 1, used + fs::metadata(path).map_or(0, |about| about.len())));
        if files >= config.max_files || used + size > config.max_bytes { return Err(AddError::Full) }
        let (unfinished, path) = (config.dir.join(name(UNFINISHED, added, &id)), config.dir.join(name(QUEUED, added, &id)));
        let file = write(&unfinished, bytes).and_then(|file| fs::rename(&unfinished, &path).map(|()| file)).inspect_err(|_| { let _ = fs::remove_file(&unfinished); })?;
        let mut now = self.shared.now();
        // On a disk without locks, `look` can have it already.
        if now.entry(&id).is_none() { now.entries.push(Entry { item: Item { id: id.clone(), added, bytes: size, state: State::Queued(None) }, path, file: Some(file), tries: 0 }) }
        self.shared.wake.notify_all();
        Ok(id)
    }

    /// The name of the server, to tell the user where the files go.
    pub fn host(&self) -> &str { self.shared.config.uploader.host() }

    /// All files that this process has in the outbox, and those that it sent, the oldest first.
    pub fn items(&self) -> Vec<Item> { self.shared.now().entries.iter().map(|entry| entry.item.clone()).collect() }

    pub fn item(&self, id: &UploadId) -> Option<Item> { self.shared.now().entries.iter().find(|entry| entry.item.id == *id).map(|entry| entry.item.clone()) }

    /// What is in a file that the server doesn't have, such as to save it for the user.
    pub fn read(&self, id: &UploadId) -> io::Result<Vec<u8>> {
        let mut now = self.shared.now();
        let entry = now.entries.iter_mut().find(|entry| entry.item.id == *id);
        entry.and_then(|entry| entry.file.as_mut()).ok_or(io::Error::from(io::ErrorKind::NotFound)).and_then(all)
    }

    /// Takes a file out of the outbox for good, also in the middle of an upload. The server can have it all the same.
    pub fn remove(&self, id: &UploadId) {
        let mut now = self.shared.now();
        now.entries.retain(|entry| {
            let this = entry.item.id == *id;
            if this && entry.file.is_some() { let _ = fs::remove_file(&entry.path); }
            !this
        });
    }

    /// Tries again now, such as when the user asks for it. A wait that the server asked for goes on.
    pub fn try_now(&self) {
        self.shared.now().wait = None;
        self.shared.wake.notify_all();
    }
}

impl Drop for Outbox {
    fn drop(&mut self) {
        self.shared.now().stop = true;
        self.shared.wake.notify_all();
        // The files are free for another outbox after this. An upload sees the stop in 50 ms. `on_change` can own the last outbox.
        if let Some(worker) = self.worker.take().filter(|worker| worker.thread().id() != thread::current().id()) { let _ = worker.join(); }
        self.shared.now().entries.clear();
    }
}

impl Shared {
    fn now(&self) -> MutexGuard<'_, Now> { self.now.lock().unwrap_or_else(PoisonError::into_inner) }

    fn work(&self) {
        let longest = self.config.waits.1;
        let mut looked = Instant::now();
        let mut now = self.now();
        while !now.stop {
            if looked.elapsed() >= longest {
                looked = Instant::now();
                if self.look(&mut now) { drop(now); (self.on_change)(); now = self.now(); continue }
            }
            let end = now.wait.max(now.server_wait);
            let left = end.map_or(Duration::ZERO, |end| end.saturating_duration_since(Instant::now()));
            // The one with the fewest tries, so that a file that always fails doesn't hold back the others.
            let next = now.entries.iter_mut().filter(|entry| matches!(entry.item.state, State::Queued(_))).min_by_key(|entry| (entry.tries, entry.item.added));
            now = match next {
                Some(entry) if left.is_zero() => {
                    entry.tries += 1;
                    entry.item.state = State::Sending(0);
                    let (id, file) = (entry.item.id.clone(), entry.file.as_mut().map_or_else(|| Err(io::ErrorKind::NotFound.into()), all));
                    drop(now);
                    (self.on_change)();
                    self.send(&id, file);
                    (self.on_change)();
                    self.now()
                }
                next => {
                    let wait = if next.is_some() { left } else { longest };
                    self.wake.wait_timeout(now, wait.min(longest.saturating_sub(looked.elapsed()))).unwrap_or_else(PoisonError::into_inner).0
                }
            };
        }
    }

    fn send(&self, id: &UploadId, file: io::Result<Vec<u8>>) {
        let result = match file {
            Ok(file) => self.config.uploader.send(id, &self.config.content_type, file, |sent| {
                let mut now = self.now();
                if now.stop { return false }
                let Some(entry) = now.entry(id) else { return false };
                let changed = mem::replace(&mut entry.item.state, State::Sending(sent)) != State::Sending(sent);
                drop(now);
                if changed { (self.on_change)() }
                true
            }),
            Err(error) => Err(UploadError::TryLater { why: Delay::Other(format!("the file could not be read: {error}")), after: None }),
        };
        let mut now = self.now();
        if let Err(UploadError::TryLater { after, .. }) = &result {
            let (first, longest) = self.config.waits;
            let wait = first.saturating_mul(1 << now.failures.min(20)).min(longest);
            now.failures += 1;
            now.wait = Some(Instant::now() + wait);
            now.server_wait = after.map(|after| Instant::now() + after);
        } else { (now.failures, now.wait, now.server_wait) = (0, None, None) }
        // The app removed it.
        let Some(entry) = now.entry(id) else { return };
        entry.item.state = match result {
            Ok(receipt) => {
                // If this fails, the next start sends it again, and the server knows the id.
                let _ = fs::remove_file(&entry.path);
                entry.file = None;
                State::Sent(receipt)
            }
            // The outbox stops.
            Err(UploadError::Cancelled) => State::Queued(None),
            Err(UploadError::TryLater { why, .. }) => State::Queued(Some(why)),
            Err(error) => { entry.fail(&self.config.dir); State::Failed(Some(error)) }
        };
    }

    /// Takes the files that no process has. Says whether something changed.
    fn look(&self, now: &mut Now) -> bool {
        let Config { dir, max_age, .. } = &self.config;
        let mut changed = false;
        for (path, start, added, id) in found(dir) {
            if now.entry(&id).is_some() { continue }
            // An `add` can be between the new file and its lock. If one runs, the next `look` takes what is left.
            let adding = (start == UNFINISHED).then(|| private().write(true).create(true).truncate(false).open(dir.join(LOCK)).ok()).flatten();
            if adding.as_ref().is_some_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock))) { continue }
            let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
            // Without locks on this disk two processes can send the same file. The server knows the id.
            if matches!(file.try_lock(), Err(TryLockError::WouldBlock)) { continue }
            // The process that had it could be done with it just before the lock.
            if !path.exists() { continue }
            if start == UNFINISHED { let _ = fs::remove_file(&path); continue }
            let state = if start == QUEUED { State::Queued(None) } else { State::Failed(None) };
            now.entries.push(Entry { item: Item { id, added, bytes: file.metadata().map_or(0, |about| about.len()), state }, path, file: Some(file), tries: 0 });
            changed = true;
        }
        // Also those that this process has for a long time.
        now.entries.retain_mut(|entry| {
            let age = SystemTime::now().duration_since(entry.item.added).unwrap_or_default();
            match entry.item.state {
                State::Queued(_) | State::Failed(_) if age > *max_age * 2 => { let _ = fs::remove_file(&entry.path); changed = true; return false }
                State::Queued(_) if age > *max_age => { entry.fail(dir); entry.item.state = State::Failed(None); changed = true }
                _ => {}
            }
            true
        });
        now.entries.sort_by_key(|entry| entry.item.added);
        changed
    }
}

impl Now {
    fn entry(&mut self, id: &UploadId) -> Option<&mut Entry> { self.entries.iter_mut().find(|entry| entry.item.id == *id) }
}

impl Entry {
    /// The next start doesn't send it.
    fn fail(&mut self, dir: &Path) {
        let path = dir.join(name(FAILED, self.item.added, &self.item.id));
        if fs::rename(&self.path, &path).is_ok() { self.path = path }
    }
}

/// For a new file that only this user can read. On Windows the folder of the user already says so.
fn private() -> OpenOptions {
    #[allow(unused_mut)]
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// A new file with its lock.
fn write(path: &Path, bytes: &[u8]) -> io::Result<File> {
    let mut file = private().read(true).write(true).create_new(true).open(path)?;
    // Before it has its name, so that no other process takes it. See `look` for a disk without locks.
    let _ = file.try_lock();
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(file)
}

/// On Windows only the handle with the lock can read the file.
fn all(file: &mut File) -> io::Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = vec![];
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn millis(time: SystemTime) -> u64 { time.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64) }
fn time(millis: u64) -> SystemTime { UNIX_EPOCH + Duration::from_millis(millis) }
fn name(start: &str, added: SystemTime, id: &UploadId) -> String { format!("{start}-{:013}-{}", millis(added), id.as_str()) }

/// All files of outboxes in a folder, with what their names say.
fn found(dir: &Path) -> impl Iterator<Item = (PathBuf, &'static str, SystemTime, UploadId)> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|file| {
        let (start, added, id) = parts(file.file_name().to_str()?)?;
        Some((file.path(), start, added, id))
    })
}

fn parts(name: &str) -> Option<(&'static str, SystemTime, UploadId)> {
    let mut parts = name.split('-');
    let start = parts.next()?;
    let start = [QUEUED, FAILED, UNFINISHED].into_iter().find(|known| *known == start)?;
    let millis = parts.next().filter(|part| part.len() == 13)?.parse().ok()?;
    let id = UploadId::parse(parts.next()?)?;
    parts.next().is_none().then_some((start, time(millis), id))
}
