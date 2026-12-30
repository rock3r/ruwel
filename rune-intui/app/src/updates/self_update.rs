//! An [`Install`] that works: Rune's updater downloads the package, checks it, puts it in place of the app and starts it. If the new
//! version doesn't start, the updater puts the old one back. See ../../../../docs/updates.md.
use super::{Install, Step};
use ruwel_update::{Package, PrivateKey, Release, Version};
use rune::{AppHandle, QuitReason, Tx, Waker};
use rune_update::{
    apply::{self, ApplyHostConfig, run_if_asked_with},
    config::UpdaterConfig,
    feed::{CheckCtx, Feed, FeedCandidate, FeedOutcome},
    machine::View,
    model::{BuildChannel, Checksum, DeliveryMode, Payload, PayloadFormat, UpdateError, UpdateOffer},
    platform::{Platform, PlatformBuilder, StageStep},
    service::{Answer, QuitDecision, QuitRequester, Ticket, UpdaterService},
    store::{FileUpdateStore, UpdateStore},
    trust::{MacTeamPolicy, SignatureMode, TrustPolicy, WindowsPublisherPolicy},
};
use std::{env, ffi::{OsStr, OsString}, fs, io, path::{Path, PathBuf}, process, sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

/// A download fails if nothing comes for this long.
const PATIENCE: Duration = Duration::from_secs(60);
/// The variable with the secret that the app gives to the updater that it starts. The new version of the app reads it, so the name and the
/// ticket stay the same forever.
const SECRET: &str = "APP_UPDATE_SECRET";
/// How long the updater can take to say that it runs. Then the app stays open.
const START: Duration = Duration::from_secs(20);
const TOLD: &str = "told";
/// The updater can still believe that a version is ready when its files are gone.
const AGAIN: &str = "Close the app and open it again before you try once more";
const CANNOT: &str = "the app can't change this installation";

/// What the updater has to know about the app. All but `version`, `team` and `publisher` must be the same in each version of the app.
#[derive(Clone, Debug)]
pub struct Program {
    /// For people, such as `Notes`.
    pub name: String,
    /// The id of the bundle on macOS, such as `dev.notes`.
    pub id: String,
    /// The name of the program in the package, without `.exe`.
    pub file: String,
    /// The version that runs, such as `env!("CARGO_PKG_VERSION")`.
    pub version: String,
    /// A folder in the app's own data, only for the updater. The whole path, and not in the folder of the app itself. If not, the app can't
    /// install anything.
    pub folder: PathBuf,
    /// The Apple team that signs the app. With it, macOS must know the signature of a new version.
    pub team: Option<String>,
    /// The name in the certificate that signs the app on Windows.
    pub publisher: Option<String>,
}

impl Program {
    fn config(&self) -> UpdaterConfig {
        let mut config = UpdaterConfig::new(&self.name, &self.version)
            .with_updates_dir(&self.folder)
            // The server learns nothing about the user, as with the check.
            .with_user_agent("updater")
            .with_download_idle_timeout(PATIENCE)
            // The whole file is there and has the right SHA-256 before anything unpacks it.
            .with_resume_downloads(true)
            // The signature of our feed is over the size and the SHA-256 of each package, and `Checker` checked it.
            .with_trust(TrustPolicy {
                signature_mode: SignatureMode::Disabled,
                mac_team: self.team.clone().map_or(MacTeamPolicy::Disabled, MacTeamPolicy::TeamId),
                windows_publisher: self.publisher.clone().map_or(WindowsPublisherPolicy::Disabled, |name| WindowsPublisherPolicy::AnyOf(vec![name])),
                ..TrustPolicy::default()
            });
        config.app_slug = self.file.clone();
        config.bundle_id = self.id.clone();
        // The updater would end the other copies of the app that run, without a question about work that nobody saved.
        config.excluded_sibling_binaries = vec![self.file.clone()];
        // Nothing happens on its own.
        (config.prewarm, config.auto_check, config.auto_install_on_ready, config.install_on_quit) = (false, false, false, false);
        config
    }
    /// For the setup of the app, which [`setup`] uses. The app can replace only what this product installed.
    #[cfg(windows)]
    pub fn product(&self) -> rune_update::win_install::ProductSpec {
        rune_update::win_install::ProductSpec::new(&self.name, &self.id, format!("{}.exe", self.file), &self.version).with_scheme("")
    }
}

/// For an app with the setup for Windows (see `docs/packaging.md`): call it in `main`, before [`start`]. It installs the app if this
/// program is the setup, and removes it if Windows asks for that. `data` is what `--uninstall --purge` also deletes.
///
/// The setup can also install a package from a file, and nobody checks who made that one. So this refuses it.
#[cfg(windows)]
pub fn setup(program: &Program, data: Option<PathBuf>) {
    if env::args_os().skip(1).any(|argument| argument == "--payload") { eprintln!("{} installs only its own package.", program.name); process::exit(2) }
    rune_update::win_install::cli::run_if_asked_with_product(|| Some(program.product()), || data);
}

/// Call this first in `main`, before the app opens a file or a window. Only [`setup`] comes before it, on Windows. The updater starts the
/// app in special ways: to put a new version in place, and to ask for its version. On Linux, the user can also start it with
/// `--install-linux`. Then this function does it and ends the process.
///
/// It changes the environment of the process, so no other thread can run yet.
pub fn start(program: &Program) {
    let arguments = env::args_os().skip(1).collect::<Vec<_>>();
    match arguments.first().and_then(|first| first.to_str()) {
        // The updater wants this form.
        Some("--version") => { println!("{} {} ({})", program.file, program.version, BuildChannel::Stable.as_str()); process::exit(0) }
        // The updater does what the arguments say, with any folder. So only our own app may ask for it.
        Some("--apply-update") if !take_ticket(&program.folder, &arguments, env::var_os(SECRET).as_deref()) => { eprintln!("Only {} can start its update.", program.name); process::exit(2) }
        Some("--apply-update") => {}
        // SAFETY: the caller calls this first in `main`, so there is no other thread yet.
        #[allow(unsafe_code)]
        _ => unsafe {
            // As hard to guess as a key.
            match PrivateKey::random() { Ok(key) => env::set_var(SECRET, key.public().to_string()), Err(_) => env::remove_var(SECRET) }
        },
    }
    let folder = program.folder.clone();
    let host = ApplyHostConfig::new(move || Some(folder));
    #[cfg(target_os = "linux")]
    let host = { let config = program.config(); host.with_linux(move || rune_update::linux::LinuxUpdateConfig::from_updater(&config)) };
    run_if_asked_with(host);
    // Tells the program that put this version in place that it runs, and removes the variables that it set.
    // SAFETY: the caller calls this first in `main`, so there is no other thread yet.
    #[allow(unsafe_code)]
    unsafe { rune::handoff::enter_main(None) }
}

/// The process that has to end, and the folder of the updater, as the updater reads them.
fn asked(arguments: &[OsString]) -> Option<(u32, PathBuf)> {
    #[cfg(target_os = "macos")]
    let read = apply::parse_macos_apply_argv(arguments)?;
    #[cfg(windows)]
    let read = apply::parse_windows_apply_argv(arguments)?;
    #[cfg(not(any(target_os = "macos", windows)))]
    let read = apply::parse_linux_apply_argv(arguments)?;
    Some((read.wait, read.updates))
}

fn ticket(folder: &Path, id: u32) -> PathBuf { folder.join(format!("handoff-{id}")) }

/// The app writes its secret in its own folder before it starts the updater, which gets the secret from the environment. Another program
/// can start the app with any arguments, but doesn't know the secret.
fn write_ticket(folder: &Path, secret: Option<&OsStr>) -> io::Result<()> {
    let secret = secret.and_then(OsStr::to_str).ok_or_else(|| io::Error::other("`self_update::start` was not called"))?;
    fs::write(ticket(folder, process::id()), secret)
}

/// Whether the app that has to end asked for this update. A ticket is good only once.
fn take_ticket(folder: &Path, arguments: &[OsString], secret: Option<&OsStr>) -> bool {
    let (Some((wait, updates)), Some(secret)) = (asked(arguments), secret.and_then(OsStr::to_str)) else { return false };
    let file = ticket(folder, wait);
    // Who doesn't know the secret must not take the ticket away either.
    same(&updates, folder) && !secret.is_empty() && fs::read_to_string(&file).is_ok_and(|written| written == secret) && fs::remove_file(&file).is_ok()
}

/// The same folder can have two names, such as with a link in the path.
fn same(one: &Path, other: &Path) -> bool { one == other || fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).is_ok_and(|other| one == other)) }

/// Whether the updater uses this folder as it is. It would take another one in place of one that goes with the old version, and it runs
/// in another folder than the app, so it must have the whole path.
fn is_good(folder: &Path, exe: &Path) -> bool { folder.is_absolute() && whole(exe).is_some_and(|app| !real(folder).starts_with(real(app))) }

/// All that an update replaces: the `.app` on macOS, the folder with `bin` on Linux, and the folder of the program on Windows.
fn whole(exe: &Path) -> Option<&Path> {
    let folder = exe.parent()?;
    if cfg!(target_os = "macos") { return exe.ancestors().find(|one| one.extension() == Some(OsStr::new("app"))).or(Some(folder)) }
    if cfg!(target_os = "linux") && folder.file_name() == Some(OsStr::new("bin")) { folder.parent() } else { Some(folder) }
}
/// Without links. The last parts of the path need not be there yet.
fn real(path: &Path) -> PathBuf {
    path.ancestors().find_map(|there| Some(fs::canonicalize(there).ok()?.join(path.strip_prefix(there).ok()?))).unwrap_or_else(|| path.to_owned())
}

/// Other users of the computer must not read or write in the folder, also if it was there before.
fn make_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)?;
    #[cfg(unix)]
    fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// Two copies of the app that install at the same time would take away the files of each other. So only the first one can install.
/// `None` if another one runs. The system gives the lock back when the process ends.
fn only_one(folder: &Path) -> Option<fs::File> {
    make_private(folder).ok()?;
    let file = fs::File::options().create(true).truncate(false).write(true).open(folder.join("lock")).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Gives Rune's updater the release that the user chose, and nothing else. It asks no server.
struct Chosen { app: String, package: Option<&'static str>, release: Arc<Mutex<Option<Release>>> }
impl Feed for Chosen {
    fn id(&self) -> &str { "chosen" }
    fn check(&self, about: &CheckCtx<'_>) -> Result<FeedOutcome, UpdateError> { Ok(self.answer(about.feed_channel)) }
}
impl Chosen {
    fn answer(&self, channel: &str) -> FeedOutcome {
        let Some(release) = self.release.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone() else { return FeedOutcome::UpToDate };
        let Some((key, package)) = self.package.and_then(|key| Some((key, release.packages.get(key)?))) else { return FeedOutcome::NoTarget };
        FeedOutcome::Available(Box::new(FeedCandidate {
            offer: UpdateOffer {
                version: release.version.to_string(), channel: BuildChannel::Stable, sequence: None, notes: None, delivery: DeliveryMode::InAppRestart,
                payload: Some(payload(key, package)),
            },
            app: self.app.clone(), artifact: "app".to_owned(), channel: channel.to_owned(), target_key: key.to_owned(),
            // All that could be another download stays empty: nobody checked it.
            fallback: None, fallback_target_key: None, alternate_sha256s: vec![], required: false, rollout_percent: 100,
        }))
    }
}
fn payload(key: &str, package: &Package) -> Payload {
    let format = if key.ends_with("-appimage") { PayloadFormat::AppImage } else { PayloadFormat::TarZst };
    Payload { format, url: package.url.clone(), size: package.size, checksum: Checksum::Sha256(package.sha256), signature: None, deltas: vec![] }
}

/// The package in the feed that can replace the app that runs. `None` if the app can't replace itself, such as one from a `.deb`.
#[cfg(target_os = "linux")]
fn package(program: &Program, exe: &Path) -> Option<&'static str> {
    use rune_update::linux::{InstallKind, LinuxUpdateConfig, detect_install};
    let arm = cfg!(target_arch = "aarch64");
    match detect_install(exe, &LinuxUpdateConfig::from_updater(&program.config()))? {
        InstallKind::AppImageInPlace { .. } => Some(if arm { "linux-aarch64-appimage" } else { "linux-x86_64-appimage" }),
        InstallKind::UnpackedInPlace { .. } => Some(if arm { "linux-aarch64-folder" } else { "linux-x86_64-folder" }),
        InstallKind::AppImageExternal | InstallKind::Deb | InstallKind::Rpm => None,
    }
}
#[cfg(target_os = "macos")]
fn package(program: &Program, exe: &Path) -> Option<&'static str> {
    // Not from a disk image, and not in a folder where the user can't write.
    let app = whole(exe)?;
    rune_update::macos::bundle::check_replaceable_reason(app, &program.name).ok()?;
    Some(if cfg!(target_arch = "aarch64") { "macos-aarch64" } else { "macos-x86_64" })
}
/// An update replaces the whole folder. So it must be one that our setup made, and not one where the user only put the program, with
/// other files.
#[cfg(windows)]
fn package(program: &Program, exe: &Path) -> Option<&'static str> {
    rune_update::win_install::has_receipt(&program.product(), exe.parent()?).then_some(if cfg!(target_arch = "aarch64") { "windows-aarch64" } else { "windows-x86_64" })
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn package(_: &Program, _: &Path) -> Option<&'static str> { None }

/// Installs new versions of the app that runs. Give it to [`Updates::with_installer`](super::Updates::with_installer).
pub struct SelfUpdate {
    service: UpdaterService,
    platform: Arc<OnceLock<Arc<dyn Platform>>>,
    running: Version,
    package: Option<&'static str>,
    release: Arc<Mutex<Option<Release>>>,
    folder: PathBuf,
    step: Step,
    told: bool,
    /// What the updater does now, until it answers. Before that, a version that is ready can be an older one.
    checking: Option<Ticket>,
    /// The user stopped it, and maybe started another one.
    stopping: bool,
    again: bool,
    /// The restart that the user asked for.
    restart: Option<Ticket>,
    /// Why the updater could not restart, if it was not a window that said no.
    problem: Option<String>,
    refused: Arc<AtomicBool>,
    /// The version is not wanted any more, so the windows can't say yes to it.
    taken_back: Arc<AtomicBool>,
    /// Since when the updater should run and put the new version in place.
    leaves: Option<Instant>,
    _only: Option<fs::File>,
    #[cfg(windows)]
    asked: Asked,
}

/// On Windows, Rune's updater doesn't compare the version of a whole package with the one in the feed. So the app asks the new program,
/// before it says that the version is ready.
#[cfg(windows)]
struct Asked { program: Program, store: Arc<dyn UpdateStore>, wake: Option<Waker>, answer: Option<Arc<OnceLock<Result<(), String>>>> }
#[cfg(windows)]
impl Asked {
    /// `None` until the new program answers.
    fn answer(&mut self, version: &str) -> Option<Result<(), String>> {
        let answer = self.answer.get_or_insert_with(|| {
            let answer = Arc::<OnceLock<_>>::default();
            let (program, store, wake, version, to) = (self.program.clone(), self.store.clone(), self.wake.clone(), version.to_owned(), answer.clone());
            std::thread::spawn(move || {
                let _ = to.set(ask(&program, store.as_ref(), &version));
                if let Some(wake) = wake { wake() }
            });
            answer
        });
        answer.get().cloned()
    }
}
#[cfg(windows)]
fn ask(program: &Program, store: &dyn UpdateStore, version: &str) -> Result<(), String> {
    let exe = env::current_exe().map_err(|error| error.to_string())?;
    let root = exe.parent().ok_or("the app is in no folder")?;
    let staged = rune_update::windows::receipt::staged(store).filter(|staged| staged.version == version).ok_or("the new version is gone")?;
    let new = staged.staged_path(root).join(format!("{}.exe", program.file));
    rune_update::windows::verify_version_banner(&new, &program.file, &program.name, version, BuildChannel::Stable)
}

impl SelfUpdate {
    /// `app` asks the windows whether the app can quit.
    pub fn new<S: 'static>(program: &Program, app: AppHandle<S>) -> Self {
        Self::with(program, Arc::new(move |_, answer| app.request_quit_then(QuitReason::Update, move |yes| answer(if yes { QuitDecision::Approved } else { QuitDecision::Cancelled }))))
    }

    fn with(program: &Program, quit: QuitRequester) -> Self {
        let exe = env::current_exe().unwrap_or_default();
        let only = is_good(&program.folder, &exe).then(|| only_one(&program.folder)).flatten();
        let package = only.as_ref().and_then(|_| package(program, &exe));
        let release = Arc::<Mutex<Option<Release>>>::default();
        let (config, feed) = (program.config(), Chosen { app: program.id.clone(), package, release: release.clone() });
        let (settings, platform) = (config.clone(), Arc::<OnceLock<Arc<dyn Platform>>>::default());
        let made = platform.clone();
        let store: Arc<dyn UpdateStore> = Arc::new(FileUpdateStore::new(program.folder.join("store.json")));
        let own_store = store.clone();
        #[cfg(windows)]
        let (product, asked) = (program.product(), Asked { program: program.clone(), store: store.clone(), wake: None, answer: None });
        let make = Box::new(move || {
            package?;
            let builder = PlatformBuilder::new(exe, settings).feed(Arc::new(feed)).store(own_store);
            #[cfg(windows)]
            let builder = builder.windows(rune_update::windows::WindowsOptions { product: Some(product), ..Default::default() });
            let platform = builder.build()?;
            Some(made.get_or_init(|| platform).clone())
        });
        let (refused, taken_back) = (Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
        let (no, gone) = (refused.clone(), taken_back.clone());
        let quit: QuitRequester = Arc::new(move |attempt, answer| {
            let (no, gone) = (no.clone(), gone.clone());
            quit(attempt, Box::new(move |decision| {
                let decision = if gone.load(Ordering::Acquire) { QuitDecision::Cancelled } else { decision };
                no.store(decision == QuitDecision::Cancelled, Ordering::Release);
                answer(decision);
            }))
        });
        let service = UpdaterService::start(&config, make, Some(store), None, Some(quit), None);
        let running = Version::parse(&program.version).unwrap_or(Version::new(0, 0, 0));
        Self { service, platform, running, package, release, folder: program.folder.clone(), step: Step::Idle, told: false, checking: None, stopping: false, again: false, restart: None, problem: None, refused, taken_back, leaves: None, _only: only, #[cfg(windows)] asked }
    }

    fn chosen(&self) -> Option<String> { self.release.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().map(|release| release.version.to_string()) }
    fn choose(&self, release: Option<Release>) { *self.release.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = release }

    /// The version that the updater took back when the app started this time. It says so only once.
    fn reverted(&mut self) -> Option<String> {
        if self.told { return None }
        let failed = self.service.failed_apply()?;
        let (version, this) = (failed.version.clone(), format!("{} {}", failed.version, failed.count));
        self.told = true;
        let file = self.folder.join(TOLD);
        if version == self.running.to_string() || fs::read_to_string(&file).is_ok_and(|last| last == this) { return None }
        let _ = fs::write(file, this);
        Some(version)
    }

    /// Whether the package that is ready is the one that the user chose. The same version can have another one now.
    fn has_chosen(&self) -> bool {
        let hash = self.platform.get().and_then(|platform| platform.staged_digest());
        let release = self.release.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let chosen = release.as_ref().and_then(|release| release.packages.get(self.package?));
        chosen.zip(hash).is_some_and(|(package, hash)| Checksum::Sha256(package.sha256).to_hex().eq_ignore_ascii_case(&hash))
    }
    fn stop(&mut self) {
        self.stopping = true;
        if let Some(platform) = self.platform.get() { platform.cancel_in_flight(); }
    }
    /// Whether the updater took the ticket, so that the app can end. If the updater doesn't start, nobody would open the app again: then
    /// it goes on.
    fn can_leave(&mut self, tx: &mut Tx) -> bool {
        let Some(since) = self.leaves else { return false };
        let file = ticket(&self.folder, process::id());
        // Who removes the ticket decides: an updater that comes later finds none, and ends.
        if file.exists() && (since.elapsed() < START || fs::remove_file(&file).is_ok()) {
            if since.elapsed() < START { tx.wake_after(Duration::from_millis(20)); return false }
            (self.leaves, self.package) = (None, None);
            self.problem = Some(format!("the updater did not start. {AGAIN}"));
            return false;
        }
        self.leaves = None;
        true
    }
    fn forget_ticket(&self) { let _ = fs::remove_file(ticket(&self.folder, process::id())); }

    fn now(&mut self) -> Step {
        let Some(chosen) = self.chosen() else {
            return self.reverted().map_or_else(|| if let Step::Reverted(_) = &self.step { self.step.clone() } else { Step::Idle }, Step::Reverted);
        };
        if let Some(why) = &self.problem { return Step::Failed(why.clone()) }
        if self.stopping { return Step::Downloading { done: 0, total: 0 } }
        let snapshot = self.service.snapshot();
        let works = || match &snapshot.progress {
            Some(progress) if matches!(progress.step, StageStep::Downloading { .. }) => Step::Downloading { done: progress.downloaded, total: progress.total },
            Some(_) => Step::Preparing,
            None => Step::Downloading { done: 0, total: 0 },
        };
        if self.checking.is_some() { return works() }
        match &snapshot.state {
            View::Disabled => Step::Failed(CANNOT.to_owned()),
            View::DownloadRequired(_) => Step::Failed("the app can't write to its own folder".to_owned()),
            View::Installed(version) => Step::Failed(format!("version {version} is in its place already. Close the app and open it again")),
            View::UpToDate => Step::Failed("there is no package for this computer".to_owned()),
            View::Error(why) if why.contains("checksum mismatch") => Step::Failed("the download is damaged, or it is another file".to_owned()),
            View::Error(why) => Step::Failed(why.trim_end_matches('.').to_owned()),
            // The updater keeps an older version that was ready, and says nothing about the error.
            View::Ready(version) if *version != chosen || !self.has_chosen() => Step::Failed("the download did not work".to_owned()),
            #[cfg(windows)]
            View::Ready(version) => match self.asked.answer(version) {
                None => Step::Preparing,
                Some(Ok(())) => Step::Ready,
                Some(Err(why)) => Step::Failed(why),
            },
            #[cfg(not(windows))]
            View::Ready(_) => Step::Ready,
            View::Installing(_) => Step::Restarting,
            View::Starting | View::Idle | View::Checking | View::Downloading(_) => works(),
        }
    }
}

impl Install for SelfUpdate {
    fn can_install(&self, release: &Release) -> bool {
        let there = self.package.is_some_and(|key| release.packages.contains_key(key));
        there && release.version.cmp_precedence(&self.running).is_gt() && self.service.snapshot().state != View::Disabled
    }
    fn start(&mut self, release: &Release) {
        self.choose(Some(release.clone()));
        #[cfg(windows)]
        { self.asked.answer = None }
        (self.step, self.problem) = (Step::Downloading { done: 0, total: 0 }, None);
        if !self.can_install(release) {
            self.problem = Some(CANNOT.to_owned());
            self.step = Step::Failed(CANNOT.to_owned());
            return;
        }
        // One that runs already can be for another version.
        if self.checking.is_some() { self.again = true; self.stop() } else { self.checking = Some(self.service.check()) }
    }
    fn cancel(&mut self) {
        self.choose(None);
        self.taken_back.store(true, Ordering::Release);
        (self.step, self.again) = (Step::Idle, false);
        if self.checking.is_some() { self.stop() }
    }
    fn restart(&mut self, _: &mut Tx) {
        if self.step != Step::Ready || self.now() != Step::Ready { return }
        // Without it, the app would end and not come back.
        if let Err(error) = write_ticket(&self.folder, env::var_os(SECRET).as_deref()) {
            self.problem = Some(format!("the updater can't write to its folder: {error}"));
            return;
        }
        self.step = Step::Restarting;
        self.refused.store(false, Ordering::Release);
        self.taken_back.store(false, Ordering::Release);
        self.restart = Some(self.service.install());
    }
    fn poll(&mut self, tx: &mut Tx) -> bool {
        self.service.poll();
        if self.checking.is_some_and(|ticket| self.service.take_answer(ticket).is_some()) {
            (self.checking, self.stopping) = (None, false);
            if std::mem::take(&mut self.again) { self.checking = Some(self.service.check()) }
        } else if self.stopping {
            // The download can begin only now.
            self.stop();
        }
        if let Some(Answer::Installed(Err(why))) = self.restart.and_then(|ticket| self.service.take_answer(ticket)) {
            self.restart = None;
            self.forget_ticket();
            if !self.refused.load(Ordering::Acquire) { self.problem = Some(format!("{}. {AGAIN}", why.trim_end_matches('.'))) }
        }
        if self.service.take_handoff_quit() { self.leaves = Some(Instant::now()) }
        if self.can_leave(tx) { tx.quit() }
        let step = self.now();
        let changed = step != self.step;
        self.step = step;
        changed
    }
    fn step(&self) -> Step { self.step.clone() }
    fn set_waker(&mut self, wake: Waker) {
        #[cfg(windows)]
        { self.asked.wake = Some(wake.clone()) }
        self.service.add_waker(wake)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("ruwel-ticket-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }
    fn asks(waits: &[u32], updates: &Path) -> Vec<OsString> {
        let mut all = ["--apply-update", "--dest", "/a", "--root", "/a", "--staged", "/b", "--staged-name", "b", "--ready-dir", "/c", "--exe", "x", "--exe-rel", "x", "--updates"].map(OsString::from).to_vec();
        all.push(updates.into());
        for wait in waits { all.extend(["--wait".into(), wait.to_string().into()]) }
        all
    }

    #[test]
    fn only_who_knows_the_secret_can_use_the_ticket_and_only_once() {
        let (folder, me, secret) = (folder("once"), process::id(), OsStr::new("secret"));
        make_private(&folder).unwrap();
        let good = asks(&[me], &folder);
        assert!(!take_ticket(&folder, &good, Some(secret)), "no ticket");
        assert!(write_ticket(&folder, None).is_err());
        write_ticket(&folder, Some(secret)).unwrap();
        for (arguments, secret, why) in [
            (good.clone(), None, "another program"), (good.clone(), Some(OsStr::new("")), "an empty secret"), (good.clone(), Some(OsStr::new("guess")), "a wrong secret"),
            (asks(&[1], &folder), Some(secret), "another program has to end"),
            // The updater reads the last one.
            (asks(&[me, 0], &folder), Some(secret), "nobody has to end"),
            (asks(&[me], &env::temp_dir()), Some(secret), "another folder"),
            (vec!["--apply-update".into()], Some(secret), "nothing else"),
            // What comes after `--` is for the new version, and anybody can have chosen it.
            ([asks(&[], &folder), vec!["--".into(), "--wait".into(), me.to_string().into()]].concat(), Some(secret), "not for the updater"),
        ] { assert!(!take_ticket(&folder, &arguments, secret), "{why}") }
        assert!(take_ticket(&folder, &good, Some(secret)), "the wrong ones did not take it");
        assert!(!take_ticket(&folder, &good, Some(secret)), "the second time");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_updater_has_a_folder_of_its_own() {
        let root = folder("root");
        let (app, program) = if cfg!(target_os = "macos") { ("Notes.app", "Contents/MacOS/notes") } else if cfg!(windows) { ("notes", "notes.exe") } else { ("notes", "bin/notes") };
        let exe = root.join(app).join(program);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        for (folder, good) in [
            (root.join("data/updater"), true), (root.join(format!("{app}-data")), true), (PathBuf::from("updater"), false),
            (root.join(app), false), (root.join(app).join("updater"), false), (exe.parent().unwrap().join("updater"), false),
        ] {
            assert_eq!(is_good(&folder, &exe), good, "{}", folder.display());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(app), root.join("link")).unwrap();
            assert!(!is_good(&root.join("link/updater"), &exe), "the same folder with another name");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_one_copy_of_the_app_installs_and_only_its_user_reads_the_folder() {
        let folder = folder("lock");
        fs::create_dir_all(&folder).unwrap();
        let first = only_one(&folder);
        assert!(first.is_some() && only_one(&folder).is_none());
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&folder).unwrap().permissions()) & 0o777, 0o700, "it was there before");
        drop(first);
        assert!(only_one(&folder).is_some());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_updater_gets_only_the_chosen_release_with_the_hash_of_the_feed() {
        let package = Package { url: "https://notes.example/a.tar.zst".to_owned(), size: 7, sha256: [3; 32] };
        let release = Release {
            version: Version::new(2, 0, 0), date: String::new(), notes: String::new(), page: "https://notes.example".to_owned(), systems: vec![],
            packages: [("linux-x86_64-folder".to_owned(), package)].into(),
        };
        let chosen = Arc::new(Mutex::new(None));
        let feed = |package| Chosen { app: "dev.notes".to_owned(), package, release: chosen.clone() };
        assert!(matches!(feed(Some("linux-x86_64-folder")).answer("stable"), FeedOutcome::UpToDate), "the user chose nothing");
        *chosen.lock().unwrap() = Some(release);
        assert!(matches!(feed(Some("windows-x86_64")).answer("stable"), FeedOutcome::NoTarget));
        let FeedOutcome::Available(new) = feed(Some("linux-x86_64-folder")).answer("stable") else { panic!("no candidate") };
        let payload = new.offer.payload.unwrap();
        assert_eq!((new.offer.version.as_str(), payload.size, payload.url.as_str()), ("2.0.0", 7, "https://notes.example/a.tar.zst"));
        assert!(matches!(payload.checksum, Checksum::Sha256(hash) if hash == [3; 32]));
        assert!(new.fallback.is_none() && payload.deltas.is_empty() && new.alternate_sha256s.is_empty(), "nothing that the signature doesn't cover");
    }
}
