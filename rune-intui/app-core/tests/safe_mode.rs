//! When an app starts in safe mode, and that it recovers from a flag that stops it. The last test runs this program again, as
//! an app that panics.
use ruwel_app_core::{flags::{Flag, Flags, Sources, Value}, safe_mode::{ARGUMENT, Config, Reason, Start}};
use std::{env, ffi::OsString, fs, path::PathBuf, process::{self, Command}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("ruwel-safe-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn file(&self) -> PathBuf { self.0.join("starts") }
    fn config(&self) -> Config { Config::new(self.file()) }
    fn start(&self) -> Start { Start::begin(self.config(), &mut Vec::new()) }
    fn start_with(&self, arguments: &[&str]) -> (Option<Reason>, Vec<OsString>) {
        let mut arguments = arguments.iter().map(OsString::from).collect();
        (Start::begin(self.config(), &mut arguments).reason(), arguments)
    }
    fn write(&self, text: &str) { fs::create_dir_all(&self.0).unwrap(); fs::write(self.file(), text).unwrap(); }
    fn text(&self) -> String { fs::read_to_string(self.file()).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

#[test]
fn three_failed_starts_in_a_row_give_safe_mode() {
    let folder = Folder::new("three");
    for _ in 0..3 { assert_eq!(folder.start().reason(), None) }
    assert_eq!(folder.start().reason(), Some(Reason::Failed(3)));
    // It failed too.
    assert_eq!(folder.start().reason(), Some(Reason::Failed(4)));
}

#[test]
fn a_good_start_forgets_the_failed_ones() {
    let folder = Folder::new("good");
    for _ in 0..4 {
        for _ in 0..2 { assert!(!folder.start().is_safe()) }
        folder.start().good();
    }
    assert!(!folder.start().is_safe());
}

/// The user may have repaired the settings. If not, they must not wait for three crashes again.
#[test]
fn one_failed_start_after_safe_mode_gives_it_again() {
    let folder = Folder::new("again");
    for _ in 0..3 { folder.start(); }
    let safe = folder.start();
    assert!(safe.is_safe());
    safe.good();
    let normal = folder.start();
    assert!(!normal.is_safe());
    assert!(folder.start().is_safe());
    folder.start().good();
    folder.start().good();
    for _ in 0..3 { assert!(!folder.start().is_safe(), "a good start without safe mode forgets all") }
}

#[test]
fn the_start_is_good_some_time_after_the_window_is_there() {
    let folder = Folder::new("steady");
    let start = Start::begin(folder.config().steady(Duration::from_millis(300)), &mut Vec::new());
    thread::sleep(Duration::from_millis(600));
    assert_eq!(folder.text(), "failed 1\n", "a window that never comes is a failed start");
    let shown = Instant::now();
    for _ in 0..100 { start.shown() }
    while folder.text() != "failed 0\n" {
        assert!(shown.elapsed() < Duration::from_secs(20), "{}", folder.text());
        thread::sleep(Duration::from_millis(5));
    }
    assert!(shown.elapsed() >= Duration::from_millis(300));
}

#[test]
fn the_argument_gives_safe_mode_and_the_app_does_not_see_it() {
    let folder = Folder::new("argument");
    let own = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
    assert_eq!(folder.start_with(&["a.txt", ARGUMENT, "--new", ARGUMENT]), (Some(Reason::Asked), own(&["a.txt", "--new"])));
    let folder = Folder::new("file-name");
    assert_eq!(folder.start_with(&["--new", "--", ARGUMENT]), (None, own(&["--new", "--", ARGUMENT])));
    assert_eq!(folder.start_with(&["--safe-mode=1", "--safe"]), (None, own(&["--safe-mode=1", "--safe"])));
}

/// "Restart Normally" uses the settings again, and they can still stop the app.
#[test]
fn one_failed_start_after_a_normal_restart_gives_safe_mode_again() {
    for good in [false, true] {
        let folder = Folder::new(if good { "normal-good" } else { "normal-failed" });
        for _ in 0..3 { folder.start(); }
        folder.start().choose_next(false).unwrap();
        let normal = folder.start();
        assert_eq!(normal.reason(), None);
        if good { normal.good() }
        assert_eq!(folder.start().reason(), (!good).then_some(Reason::Failed(3)));
    }
}

/// `Tx::relaunch` gives the new process the arguments of this one.
#[test]
fn the_choice_for_a_restart_is_stronger_than_the_arguments() {
    let folder = Folder::new("choice");
    for _ in 0..4 { folder.start(); }
    let safe = folder.start();
    safe.shown();
    safe.choose_next(false).unwrap();
    safe.good();
    assert_eq!(folder.start_with(&[ARGUMENT]).0, None, "the end of the app must not take the choice back");
    assert_eq!(folder.start_with(&[ARGUMENT]).0, Some(Reason::Asked), "it is for one start");

    let folder = Folder::new("choice-safe");
    folder.start().choose_next(true).unwrap();
    assert_eq!(folder.start().reason(), Some(Reason::Asked));
    assert_eq!(folder.start().reason(), None);
}

/// The user cancelled the restart, for example in the question about the documents that are not saved.
#[test]
fn a_choice_that_is_taken_back_leaves_no_trace() {
    let folder = Folder::new("back");
    let start = folder.start();
    start.take_back_choice().unwrap();
    assert_eq!(folder.text(), "failed 1\n", "there was no choice");
    start.choose_next(true).unwrap();
    start.take_back_choice().unwrap();
    assert_eq!(folder.text(), "failed 1\n", "this start can still fail");
    start.good();
    assert_eq!(folder.text(), "failed 0\n");

    // The start gets good while the app asks the user.
    let start = folder.start();
    start.choose_next(true).unwrap();
    start.good();
    assert!(folder.text().starts_with("safe "));
    start.take_back_choice().unwrap();
    assert_eq!(folder.text(), "failed 0\n");
    assert_eq!(folder.start().reason(), None);

    let folder = Folder::new("back-safe");
    for _ in 0..3 { folder.start(); }
    let safe = folder.start();
    safe.choose_next(false).unwrap();
    safe.take_back_choice().unwrap();
    assert_eq!(folder.text(), "failed 4\n");
    safe.good();
    assert_eq!(folder.text(), "failed 2\n", "the next start is normal, and may not fail");
}

#[test]
fn an_old_choice_does_not_count() {
    let folder = Folder::new("old");
    for (text, arguments, reason) in [("safe", &[][..], None), ("normal", &[ARGUMENT], Some(Reason::Asked))] {
        folder.write(&format!("{text} {}\n", now() - 1200));
        assert_eq!(folder.start_with(arguments).0, reason, "{text}");
        // The clock of the computer went back.
        folder.write(&format!("{text} {}\n", now() + 1200));
        assert_eq!(folder.start_with(arguments).0, reason, "{text}");
    }
}

#[test]
fn a_file_that_can_not_be_used_counts_as_no_failed_start() {
    let folder = Folder::new("damaged");
    for text in ["", "failed", "failed x", "failed -1", "safe", "\u{0}\u{0}", "9"] {
        folder.write(text);
        assert_eq!(folder.start().reason(), None, "{text:?}");
        assert_eq!(folder.text(), "failed 1\n");
    }
    folder.write("failed 99999999999999");
    assert!(folder.start().is_safe());
    // A folder has the name of the file.
    let folder = Folder::new("folder");
    fs::create_dir_all(folder.file()).unwrap();
    for _ in 0..5 { assert_eq!(folder.start().reason(), None) }
    assert_eq!(folder.start_with(&[ARGUMENT]).0, Some(Reason::Asked));
    assert!(folder.start().choose_next(true).is_err());
}

const NEW_ENGINE: Flag<bool> = Flag::bool("engine.new", false);
/// Says to this program that it is the app, and where its files are.
const APP: &str = "RUWEL_SAFE_MODE_TEST";

/// The app of the next test. It panics while it starts if the flag is on. As a test, it does nothing.
#[test]
fn app() {
    let Some(folder) = env::var_os(APP) else { return };
    let folder = PathBuf::from(folder);
    let start = Start::begin(Config::new(folder.join("starts")), &mut Vec::new());
    let (mut flags, _) = Flags::load(&[NEW_ENGINE.info()], Sources { saved: Some(folder.join("flags")), ..Sources::default() });
    if start.is_safe() { flags.use_defaults() }
    if NEW_ENGINE.get(&flags) { panic!("the new engine does not work here") }
    if start.is_safe() { flags.reset_all().unwrap() }
    start.good();
    fs::write(folder.join("ran"), if start.is_safe() { "safe" } else { "normal" }).unwrap();
}

#[test]
fn an_app_recovers_from_a_flag_that_stops_its_start() {
    let folder = Folder::new("app");
    fs::create_dir_all(&folder.0).unwrap();
    let (mut flags, _) = Flags::load(&[NEW_ENGINE.info()], Sources { saved: Some(folder.0.join("flags")), ..Sources::default() });
    flags.set("engine.new", Value::Bool(true)).unwrap();
    let run = || {
        let _ = fs::remove_file(folder.0.join("ran"));
        let output = Command::new(env::current_exe().unwrap()).args(["app", "--exact", "--nocapture"]).env(APP, &folder.0).output().unwrap();
        let ran = fs::read_to_string(folder.0.join("ran")).ok();
        assert_eq!(output.status.success(), ran.is_some(), "{output:?}");
        ran
    };
    let runs: Vec<_> = (0..5).map(|_| run()).collect();
    assert_eq!(runs, [None, None, None, Some("safe".to_owned()), Some("normal".to_owned())]);
}
