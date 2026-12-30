//! What a UI thread that hangs leaves on the disk, and what the next start finds. The freezes are real ones, with the real times, in
//! a second process: this program starts itself again, with the name of a function in `CHILD`. The unit tests of `freeze` have the
//! rest, with short times.
use log::{Level, Log, Record};
use ruwel_app_core::{crash::{Config, CrashReport, Crashes}, freeze::Freezes, logs::{self, Logs}, redact::Redactor};
use rune::{App, AppSpec, DiagnosticCode, DiagnosticSeverity, DiagnosticSubsystem, diagnostic, el};
use std::{env, fs, hint::black_box, panic, path::{Path, PathBuf}, process::Command, sync::{Mutex, PoisonError}, thread, time::{Duration, Instant}};

type Child = (&'static str, fn(&Folder, Freezes));
const CHILDREN: [Child; 3] = [
    ("hangs", |_, freezes| { stalls(); the_window_waits(); drop(freezes) }),
    ("ends by itself", |folder, freezes| { stalls(); folder.report(); drop(freezes) }),
    ("panics", |folder, freezes| {
        stalls();
        folder.report();
        assert!(panic::catch_unwind(|| panic!("caught")).is_err());
        let resumed = "UI thread ThreadId(2) resumed after 2500 ms stall in phase handler (window \"diary of ann\")";
        diagnostic::emit(DiagnosticSubsystem::Runtime, DiagnosticSeverity::Degraded, DiagnosticCode::UiResumed, Some("diary of ann"), resumed);
        until("end of the freeze", || folder.names().iter().any(|name| name.starts_with("unfroze-")));
        drop(freezes);
    }),
];

/// What Rune's watchdog says after the first second, in its words. It says this only in an app with a real window.
fn stalls() {
    let stalled = "UI thread ThreadId(2) stalled in phase handler (window \"diary of ann\") for 1000 ms (threshold 1000 ms)";
    diagnostic::emit(DiagnosticSubsystem::Runtime, DiagnosticSeverity::Error, DiagnosticCode::UiStalled, Some("diary of ann"), stalled);
}

/// The report has its name on macOS. The limit is for a test that ended without it.
#[inline(never)]
fn the_window_waits() { thread::sleep(Duration::from_secs(300)); black_box(()); }

/// Not a test: what the second process does. It does nothing in the first one.
#[test]
fn child() {
    let (Ok(name), Some(dir)) = (env::var("CHILD"), env::var_os("CHILD_DIR")) else { return };
    let run = CHILDREN.iter().find(|(child, _)| *child == name).unwrap().1;
    let window = move || {
        let mut ann = Redactor::none();
        ann.hide("/home/ann", "~");
        let logs = Logs::new(logs::Config::default().redactor(Redactor::none()));
        logs.log(&Record::builder().level(Level::Info).target("notes").args(format_args!("opened /home/ann/diary.txt")).build());
        let crashes = Crashes::install(Config::new(&dir, "Notes 1.4").logs(&logs).redactor(ann));
        crashes.set_system("OS: Test");
        let freezes = Freezes::after(&crashes, Duration::from_secs(2));
        let _app = freezes.watch(App::new(AppSpec::new("Notes", (300.0, 120.0), || (), |_, _| el())));
        // It must not remove the folder of the test.
        run(&std::mem::ManuallyDrop::new(Folder(dir.into())), freezes);
    };
    thread::Builder::new().name("window".to_owned()).spawn(window).unwrap().join().unwrap();
}

/// Waits for what another thread or process does. The limit is only for a test that hangs.
#[track_caller]
fn until(what: &str, there: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !there() { assert!(Instant::now() < end, "no {what}"); thread::sleep(Duration::from_millis(2)) }
}

/// The folder of the reports, which goes when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("ruwel-freezes-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn child(&self, name: &str) -> Command {
        let mut child = Command::new(env::current_exe().unwrap());
        child.args(["--exact", "child", "--nocapture"]).env("CHILD", name).env("CHILD_DIR", &self.0);
        child
    }
    /// The names of all files in it.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0).into_iter().flatten().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
    /// The report of a freeze, when it is complete: with the stack, or with the reason why it has none.
    fn report(&self) -> String {
        let text = || self.names().iter().find(|name| name.starts_with("freeze-")).and_then(|name| fs::read_to_string(self.0.join(name)).ok()).filter(|text| !text.contains("(left out: it was not read)"));
        until("report", || text().is_some());
        text().unwrap()
    }
    /// What the next start of the app finds. Without its hook, which would write a report here when another test fails.
    fn found(&self) -> Vec<CrashReport> {
        static HOOK: Mutex<()> = Mutex::new(());
        let _one = HOOK.lock().unwrap_or_else(PoisonError::into_inner);
        let before = panic::take_hook();
        let crashes = Crashes::install(Config::new(&self.0, "Notes 1.4"));
        panic::set_hook(before);
        crashes.found()
    }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn an_app_that_is_killed_while_it_hangs_leaves_a_report_that_the_next_start_finds() {
    let folder = Folder::new("killed");
    let mut child = folder.child("hangs").spawn().unwrap();
    let report = panic::catch_unwind(panic::AssertUnwindSafe(|| folder.report()));
    child.kill().unwrap();
    child.wait().unwrap();
    let text = report.unwrap();

    let (names, found) = (folder.names(), folder.found());
    assert_eq!((names.len(), found.len()), (1, 1), "{names:?}");
    assert!(found[0].is_freeze() && found[0].name() == names[0] && names[0].starts_with("freeze-"), "{names:?}");
    assert_eq!(fs::read_to_string(found[0].path()).unwrap(), text);

    for part in [
        "App: Notes 1.4\n", "Thread: window\n", "Message:\nThe app did not respond for 2 seconds, in the phase \"handler\".", "The last lines of the log:\n", "opened ~/diary.txt\n",
        "The system:\nOS: Test\n",
    ] { assert!(text.contains(part), "no {part:?} in {text}") }
    for private in ["/home/ann", "diary of ann"] { assert!(!text.contains(private), "{private:?} in {text}") }

    let backtrace = text.split_once("\nBacktrace:\n").unwrap().1;
    check_the_backtrace(backtrace, &env::current_exe().unwrap());
}

#[cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64")))]
fn check_the_backtrace(backtrace: &str, program: &Path) {
    let own = format!(" {} + 0x", program.file_name().unwrap().display());
    assert!(backtrace.lines().filter(|line| line.contains(&own)).count() > 2, "the thread that hangs is in{own}: {backtrace}");
    let build = backtrace.split_once("\nBuild: ").unwrap_or_else(|| panic!("no build: {backtrace}")).1.trim_end();
    assert!(build.chars().take_while(char::is_ascii_hexdigit).count() >= 32, "{build}");
    #[cfg(target_os = "macos")]
    {
        assert!(backtrace.contains("the_window_waits"), "{backtrace}");
        let uuid = String::from_utf8(Command::new("dwarfdump").arg("--uuid").arg(program).output().unwrap().stdout).unwrap();
        assert_eq!(uuid.split(' ').nth(1).map(|uuid| uuid.replace('-', "")).as_deref(), Some(build), "{uuid}");
    }
}
#[cfg(not(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64"))))]
fn check_the_backtrace(backtrace: &str, _: &Path) { assert!(backtrace.starts_with("(left out: "), "{backtrace}") }

#[test]
fn an_app_that_ends_by_itself_during_a_freeze_leaves_a_report_that_is_not_found() {
    let folder = Folder::new("ends");
    assert!(folder.child("ends by itself").status().unwrap().success());
    let names = folder.names();
    assert!(names.len() == 1 && names[0].starts_with("unfroze-"), "{names:?}");
    assert_eq!(folder.found(), []);
}

#[test]
fn a_caught_panic_during_a_freeze_is_found_and_the_freeze_is_not() {
    let folder = Folder::new("panics");
    assert!(folder.child("panics").status().unwrap().success());
    let (names, found) = (folder.names(), folder.found());
    assert!(names.len() == 2 && names[0].starts_with("crash-") && names[1].starts_with("unfroze-"), "{names:?}");
    assert!(found.len() == 1 && !found[0].is_freeze() && found[0].name() == names[0], "{found:?}");
    assert!(fs::read_to_string(found[0].path()).unwrap().contains("Message:\ncaught\n"));
    let freeze = fs::read_to_string(folder.0.join(&names[1])).unwrap();
    assert!(freeze.contains("in the phase \"handler\". Then it went on, after "), "{freeze}");
}
