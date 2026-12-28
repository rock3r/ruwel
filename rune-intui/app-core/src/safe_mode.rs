//! A start of the app that uses none of the changed settings, after some starts that failed. See `docs/safe-mode.md`.
use std::{ffi::OsString, fs, io, path::{Path, PathBuf}, sync::{Arc, Mutex, PoisonError}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

use crate::file::write_whole;

/// The argument that starts an app in safe mode.
pub const ARGUMENT: &str = "--safe-mode";

/// How long a choice for the next start counts. The app can first ask about its documents, but a restart that never came must not matter tomorrow.
const CHOICE: Duration = Duration::from_secs(600);

/// When the app starts in safe mode.
#[derive(Clone, Debug)]
pub struct Config { file: PathBuf, failures: u32, steady: Duration }

impl Config {
    /// `file` is only for this, in a folder of the app. It is made at the first start.
    pub fn new(file: impl Into<PathBuf>) -> Self { Self { file: file.into(), failures: 3, steady: Duration::from_secs(10) } }

    /// How many starts in a row must fail before a start in safe mode. The default is 3.
    pub fn failures(mut self, failures: u32) -> Self { self.failures = failures.max(1); self }

    /// How long the app must run after [`Start::shown`], so that its start did not fail. The default is 10 seconds.
    pub fn steady(mut self, time: Duration) -> Self { self.steady = time; self }
}

/// Why the app is in safe mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The user asked for it, with [`ARGUMENT`] or in the app.
    Asked,
    /// This many starts in a row failed.
    Failed(u32),
}

/// This start of the app. A clone is the same one.
#[derive(Clone, Debug)]
pub struct Start(Arc<Shared>);

#[derive(Debug)]
struct Shared { config: Config, reason: Option<Reason>, progress: Mutex<Progress> }

#[derive(Debug)]
struct Progress {
    stage: Stage,
    /// What the file has, or has again without the choice.
    failed: u32,
    /// The file has a choice for the next start.
    chosen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// If the app stops now, its start failed.
    Starting,
    /// The same, but the time of [`Config::steady`] runs.
    Shown,
    Good,
}

/// What the file has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Record {
    /// This many starts in a row failed, or are not good yet.
    Failed(u32),
    /// The user chose at this time, in seconds, how the next start is.
    Next { safe: bool, at: u64 },
}

impl Start {
    /// Call it before the app reads its settings, but after `rune::single_instance`, because a process that ends there did not
    /// fail. It takes [`ARGUMENT`] out of `arguments`, up to a `--`.
    ///
    /// Without a file that it can write, only the argument gives safe mode.
    pub fn begin(config: Config, arguments: &mut Vec<OsString>) -> Self {
        let end = arguments.iter().position(|argument| argument == "--").unwrap_or(arguments.len());
        let own: Vec<OsString> = arguments.drain(..end).collect();
        let before = own.len();
        let rest: Vec<OsString> = own.into_iter().filter(|argument| argument != ARGUMENT).collect();
        let asked = rest.len() < before;
        arguments.splice(..0, rest);

        let (reason, failed) = match read(&config.file) {
            // A restart has the arguments of this start, so the choice is stronger than the argument.
            Record::Next { safe, at } => {
                // As in `good`: the settings that this start uses again may still stop it.
                let failed = if safe { 0 } else { config.failures - 1 };
                let safe = if now().abs_diff(at) <= CHOICE.as_secs() { safe } else { asked };
                (safe.then_some(Reason::Asked), failed)
            }
            Record::Failed(failed) if asked => (Some(Reason::Asked), failed),
            Record::Failed(failed) => ((failed >= config.failures).then_some(Reason::Failed(failed)), failed),
        };
        let failed = failed.saturating_add(1);
        let _ = write(&config.file, Record::Failed(failed));
        Self(Arc::new(Shared { config, reason, progress: Mutex::new(Progress { stage: Stage::Starting, failed, chosen: false }) }))
    }

    /// Why this start is in safe mode, if it is.
    pub fn reason(&self) -> Option<Reason> { self.0.reason }

    pub fn is_safe(&self) -> bool { self.0.reason.is_some() }

    /// Call it when the window has drawn. The start is good if the app still runs after [`Config::steady`]. A second call does
    /// nothing, so it can be in the poll of the app.
    pub fn shown(&self) {
        {
            let mut progress = self.progress();
            if progress.stage != Stage::Starting { return }
            progress.stage = Stage::Shown;
        }
        let start = self.clone();
        let wait = move || { thread::sleep(start.0.config.steady); start.good() };
        // Without a thread, the end of the app says it.
        let _ = thread::Builder::new().name("start of the app".to_owned()).spawn(wait);
    }

    /// The start did not fail. Call it when the user ends the app, such as in `App::on_quit`, because that can be soon.
    pub fn good(&self) {
        let mut progress = self.progress();
        if progress.stage == Stage::Good { return }
        progress.stage = Stage::Good;
        // Nothing says that the settings are good after a start without them. So the next start uses them, but only once.
        progress.failed = if self.is_safe() { self.0.config.failures - 1 } else { 0 };
        if !progress.chosen { let _ = write(&self.0.config.file, Record::Failed(progress.failed)); }
    }

    /// The next start is in safe mode, or is not, whatever its arguments are. It must come in the next ten minutes, so call this
    /// just before `Tx::relaunch`. After an error, don't restart: the next start would be like this one. If the restart does not
    /// come, call [`Self::take_back_choice`].
    pub fn choose_next(&self, safe: bool) -> io::Result<()> {
        let mut progress = self.progress();
        write(&self.0.config.file, Record::Next { safe, at: now() })?;
        progress.chosen = true;
        Ok(())
    }

    /// The restart of [`Self::choose_next`] does not come, because the user cancelled it. Without a choice, it does nothing.
    pub fn take_back_choice(&self) -> io::Result<()> {
        let mut progress = self.progress();
        if !progress.chosen { return Ok(()) }
        write(&self.0.config.file, Record::Failed(progress.failed))?;
        progress.chosen = false;
        Ok(())
    }

    fn progress(&self) -> std::sync::MutexGuard<'_, Progress> { self.0.progress.lock().unwrap_or_else(PoisonError::into_inner) }
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }

/// A file that can't be read counts as no failed start.
fn read(path: &Path) -> Record {
    let text = fs::read_to_string(path).unwrap_or_default();
    let (word, number) = text.trim().split_once(' ').unwrap_or_default();
    match (word, number.parse()) {
        ("failed", Ok(failed)) => Record::Failed(u32::try_from(failed).unwrap_or(u32::MAX)),
        ("safe", Ok(at)) => Record::Next { safe: true, at },
        ("normal", Ok(at)) => Record::Next { safe: false, at },
        _ => Record::Failed(0),
    }
}

fn write(path: &Path, record: Record) -> io::Result<()> {
    let text = match record {
        Record::Failed(failed) => format!("failed {failed}\n"),
        Record::Next { safe: true, at } => format!("safe {at}\n"),
        Record::Next { safe: false, at } => format!("normal {at}\n"),
    };
    if let Some(folder) = path.parent() { fs::create_dir_all(folder)? }
    write_whole(path, text.as_bytes(), |from, to| fs::rename(from, to))
}
