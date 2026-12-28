//! What a UI thread that hangs leaves on the disk, and what the next start finds. The hang is a real one, in a second process:
//! this program starts itself again, with the name of a function in `CHILD`. There is no window, so the test says what Rune's
//! watchdog says in one.
use log::{Level, Log, Record};
use ruwel_app_core::{crash::{Config, CrashReport, Crashes}, freeze::Freezes, logs::{self, Logs}, redact::Redactor};
use rune::{DiagnosticCode, diagnostic::{self, DiagnosticSeverity, DiagnosticSubsystem}};
use std::{env, fs, hint::black_box, panic::{self, catch_unwind}, path::{Path, PathBuf}, process::Command, sync::LazyLock, thread, time::{Duration, Instant}};

/// The least that `Freezes` takes.
const AFTER: Duration = Duration::from_secs(2);

type Child = (&'static str, fn(&Crashes, &Freezes));
const CHILDREN: [Child; 8] = [
    ("for good", |_, _| { stalled(); the_app_waits_for_the_server(Duration::from_secs(1000)) }),
    ("went on", |_, _| { stalled(); until_a_report("Backtrace:\n  "); resumed(); until_a_report("went on") }),
    ("ends at once", |_, _| { stalled(); until_a_report("Backtrace:\n") }),
    ("short", |_, _| { stalled(); thread::sleep(Duration::from_millis(300)); resumed(); thread::sleep(Duration::from_secs(3)) }),
    ("paused", |_, _| {
        stalled();
        thread::sleep(Duration::from_millis(700));
        let id = std::process::id();
        Command::new("sh").args(["-c", &format!("kill -STOP {id}; sleep 2; kill -CONT {id}")]).status().unwrap();
        thread::sleep(Duration::from_millis(500));
        resumed();
        thread::sleep(Duration::from_secs(2));
    }),
    ("expected", |_, freezes| { let _wait = freezes.expected_wait(); stalled(); thread::sleep(Duration::from_secs(4)); resumed() }),
    ("after an expected one", |_, freezes| { drop(freezes.expected_wait()); stalled(); the_app_waits_for_the_server(Duration::from_secs(1000)) }),
    ("with a crash", |_, _| { stalled(); until_a_report("Backtrace:\n"); let _ = catch_unwind(|| panic!("it broke")); resumed(); until_a_report("went on") }),
];

#[inline(never)]
fn the_app_waits_for_the_server(time: Duration) { thread::sleep(time); black_box(()); }

/// What Rune says of its own when a turn of the UI thread takes this long, and when it ends.
fn stalled() { emit(DiagnosticCode::UiStalled, "UI thread ThreadId(1) stalled in phase handler (window \"diary of ann\") for 1000 ms (threshold 1000 ms)") }
fn resumed() { emit(DiagnosticCode::UiResumed, "UI thread ThreadId(1) resumed after 1000 ms stall in phase handler (window \"diary of ann\")") }
fn emit(code: DiagnosticCode, message: &'static str) {
    thread::spawn(move || diagnostic::emit(DiagnosticSubsystem::Runtime, DiagnosticSeverity::Error, code, None, message)).join().unwrap();
}

fn until_a_report(has: &str) {
    let dir = PathBuf::from(env::var_os("CHILD_DIR").unwrap());
    wait_for(|| texts(&dir).iter().any(|(_, text)| text.contains(has)));
}

fn wait_for(there: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !there() && Instant::now() < end { thread::sleep(Duration::from_millis(10)) }
}

/// Not a test: what the second process does. It does nothing in the first one.
#[test]
fn child() {
    let (Ok(name), Ok(dir)) = (env::var("CHILD"), env::var("CHILD_DIR")) else { return };
    let run = CHILDREN.iter().find(|(child, _)| *child == name).unwrap().1;
    static LOGS: LazyLock<Logs> = LazyLock::new(|| Logs::new(logs::Config::default().redactor(Redactor::none())));
    log::set_logger(&*LOGS).unwrap();
    log::set_max_level(log::LevelFilter::Info);
    LOGS.log(&Record::builder().level(Level::Info).target("notes").args(format_args!("opened /home/ann/diary.txt")).build());
    let mut redactor = Redactor::none();
    redactor.hide("/home/ann", "~");
    let crashes = Crashes::install(Config::new(dir, "Notes 1.4").logs(&LOGS).redactor(redactor));
    crashes.set_system("OS: Test");
    let freezes = Freezes::after(&crashes, AFTER);
    let _app = freezes.watch(rune::App::new(rune::AppSpec::new("Notes", (100.0, 100.0), || (), |_, _| rune::col())));
    run(&crashes, &freezes);
}

/// The folder of the reports, which goes when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("ruwel-freeze-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn start(&self, child: &str) -> std::process::Child {
        assert!(CHILDREN.iter().any(|(name, _)| *name == child));
        Command::new(env::current_exe().unwrap()).args(["--exact", "child", "--nocapture"]).env("CHILD", child).env("CHILD_DIR", &self.0).spawn().unwrap()
    }
    fn run(&self, child: &str) { assert!(self.start(child).wait().unwrap().success()) }
    /// The user ends an app that hangs, when its report is whole.
    fn run_and_kill(&self, child: &str) {
        let mut app = self.start(child);
        wait_for(|| texts(&self.0).iter().any(|(_, text)| text.contains("Backtrace:\n") && !text.contains("(left out")));
        app.kill().unwrap();
        app.wait().unwrap();
    }
    /// What the next start of the app finds, without a hook for this process.
    fn found(&self) -> Vec<CrashReport> {
        static HOOK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = HOOK.lock().unwrap_or_else(|error| error.into_inner());
        let before = panic::take_hook();
        let crashes = Crashes::install(Config::new(&self.0, "Notes 1.4"));
        panic::set_hook(before);
        crashes.found()
    }
}

impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

/// The names and the texts of the reports.
fn texts(dir: &Path) -> Vec<(String, String)> {
    let mut files: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|file| (file.file_name().into_string().unwrap(), fs::read_to_string(file.path()).unwrap_or_default()))
        .filter(|(name, _)| !name.starts_with('.')).collect();
    files.sort();
    files
}

#[test]
fn an_app_that_the_user_ends_while_it_hangs_leaves_a_report_that_the_next_start_finds() {
    let folder = Folder::new("kill");
    folder.run_and_kill("for good");
    let texts = texts(&folder.0);
    assert_eq!(texts.len(), 1, "{texts:?}");
    let text = &texts[0].1;
    for part in ["App: Notes 1.4\n", "Thread: child\n", "Message:\nThe app did not respond for 2 seconds, in the phase \"handler\".", "opened ~/diary.txt\n", "The system:\nOS: Test\n"] {
        assert!(text.contains(part), "no {part:?} in {text}");
    }
    assert!(!text.contains("ann"), "{text}");
    let found = folder.found();
    assert!(found.len() == 1 && found[0].is_freeze(), "{found:?}");
}

/// Where the thread stands, for the developer. Without the symbols, the build says which ones fit.
#[cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64")))]
#[test]
fn the_report_says_where_the_app_stands() {
    let folder = Folder::new("where");
    folder.run_and_kill("for good");
    let text = texts(&folder.0).remove(0).1;
    let stack = text.split("Backtrace:\n").nth(1).unwrap();
    let program = env::current_exe().unwrap().file_name().unwrap().to_str().unwrap().to_owned();
    assert!(stack.matches(&format!("{program} + 0x")).count() > 2, "{stack}");
    let build = stack.split("\nBuild: ").nth(1).unwrap().trim();
    assert!(build.len() >= 32 && build.bytes().all(|b| b.is_ascii_hexdigit()), "{build}");
    #[cfg(target_os = "macos")]
    {
        assert!(stack.contains("the_app_waits_for_the_server"), "{stack}");
        let uuid = Command::new("dwarfdump").arg("--uuid").arg(env::current_exe().unwrap()).output().unwrap();
        assert!(String::from_utf8_lossy(&uuid.stdout).replace('-', "").contains(build), "{build}");
    }
}

#[test]
fn a_freeze_that_ends_keeps_its_report_and_is_not_found() {
    let folder = Folder::new("on");
    folder.run("went on");
    let texts = texts(&folder.0);
    assert!(texts.len() == 1 && texts[0].1.contains("Then it went on, after "), "{texts:?}");
    assert_eq!(folder.found(), []);
    drop(folder);
    let folder = Folder::new("end");
    folder.run("ends at once");
    assert_eq!((self::texts(&folder.0).len(), folder.found()), (1, vec![]), "an app that ends by itself doesn't hang");
}

#[test]
fn what_is_not_a_freeze_leaves_no_report() {
    let folder = Folder::new("none");
    // A debugger pauses the whole app, and so does a computer that sleeps. That time doesn't count, and the app gets a new second.
    for child in ["short", "expected", #[cfg(unix)] "paused"] {
        folder.run(child);
        assert_eq!(texts(&folder.0), [], "{child}");
    }
    folder.run_and_kill("after an expected one");
    assert_eq!(folder.found().len(), 1, "only while the app says so");
}

#[test]
fn a_crash_during_a_freeze_is_still_found() {
    let folder = Folder::new("crash");
    folder.run("with a crash");
    let found = folder.found();
    assert!(texts(&folder.0).len() == 2 && found.len() == 1 && !found[0].is_freeze(), "{found:?}");
}
