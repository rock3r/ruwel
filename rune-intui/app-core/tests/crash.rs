//! What a panic leaves on the disk, and what the next start finds. The panics are real ones, in a second process: this
//! program starts itself again, with the name of a function in `CHILD`.
use log::{Level, Log, Record};
use ruwel_app_core::{crash::{Config, CrashReport, Crashes}, logs::{self, Logs}, redact::Redactor};
use std::{env, fs, panic::{self, catch_unwind}, path::{Path, PathBuf}, process::{Command, Output}, sync::{Arc, Barrier}, thread};

type Child = (&'static str, fn(Crashes));
const CHILDREN: [Child; 13] = [
    ("main", |_| panic!("it broke")),
    ("not text", |_| panic::panic_any(7)),
    ("private", private),
    ("long", |_| panic!("{}", "é".repeat(1_000_000))),
    ("worker", |_| assert!(thread::Builder::new().name("sync".into()).spawn(|| panic!("no network")).unwrap().join().is_err())),
    ("many workers", |_| for _ in 0..20 { let _ = thread::spawn(|| panic!("again")).join(); }),
    ("worker, then main", |crashes| { for _ in 0..20 { let _ = thread::spawn(|| panic!("again")).join(); } drop(crashes); panic!("it broke") }),
    ("caught", |crashes| { assert!(catch_unwind(|| panic!("caught")).is_err()); assert_eq!((crashes.went_on().len(), crashes.went_on().len()), (1, 0)) }),
    ("caught, then not", |crashes| { assert!(catch_unwind(|| panic!("caught")).is_err()); crashes.went_on(); panic!("it broke") }),
    ("at once", |_| {
        let barrier = Arc::new(Barrier::new(4));
        let threads: Vec<_> = (0..4).map(|n| { let barrier = barrier.clone(); thread::spawn(move || { barrier.wait(); panic!("thread {n}") }) }).collect();
        for thread in threads { assert!(thread.join().is_err()); }
    }),
    ("cannot unwind", |_| {
        extern "C" fn callback() { panic!("the cause") }
        let _ = thread::spawn(|| callback()).join();
    }),
    ("found by itself", |crashes| { assert!(catch_unwind(|| panic!("caught")).is_err()); assert_eq!(crashes.found(), []) }),
    ("nothing", |_| {}),
];

/// Not a test: what the second process does. It does nothing in the first one.
#[test]
fn child() {
    let (Ok(name), Ok(dir)) = (env::var("CHILD"), env::var("CHILD_DIR")) else { return };
    panic::set_hook(Box::new(|info| eprintln!("the hook before: {info}")));
    #[cfg(target_os = "macos")]
    end_quietly();
    let run = CHILDREN.iter().find(|(child, _)| *child == name).unwrap().1;
    let logs = Logs::new(logs::Config::default().redactor(Redactor::none()));
    for n in 0..3000 { log(&logs, &format!("line {n} of the log")) }
    log(&logs, "opened /home/ann/diary.txt");
    let crashes = Crashes::install(Config::new(dir, "Notes 1.4").logs(&logs).redactor(ann())
        // On a busy computer, to read the names can take longer than the default.
        .max_wait(std::time::Duration::from_secs(300)));
    crashes.set_system("OS: Test\nHost: ann-laptop");
    run(crashes);
}

/// An abort ends the process with the same code as before, but without the window that macOS shows for each crash.
#[cfg(target_os = "macos")]
fn end_quietly() {
    extern "C" fn end(_: i32) { unsafe { _exit(134) } }
    unsafe extern "C" {
        fn signal(signal: i32, handler: extern "C" fn(i32)) -> usize;
        fn _exit(code: i32) -> !;
    }
    const SIGABRT: i32 = 6;
    // SAFETY: `end` calls only `_exit`, which a signal handler may call.
    unsafe { signal(SIGABRT, end) };
}

fn private(_: Crashes) {
    /// Its name is in the backtrace, as a path with the user's name can be.
    #[inline(never)]
    fn of_ann() { panic!("can't open /home/ann/diary.txt for Ann") }
    thread::Builder::new().name("ann".into()).spawn(of_ann).unwrap().join().unwrap_err();
    // The app ends with the next panic, and a report that has no backtrace by then never gets one.
    let dir = env::var_os("CHILD_DIR").unwrap();
    let has_backtrace = || fs::read_dir(&dir).unwrap().any(|file| fs::read_to_string(file.unwrap().path()).is_ok_and(|text| text.contains("private::of_<user>")));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(300);
    while !has_backtrace() && std::time::Instant::now() < end { thread::sleep(std::time::Duration::from_millis(10)) }
    panic!("ann again");
}

fn log(logs: &Logs, message: &str) { logs.log(&Record::builder().level(Level::Info).target("notes").args(format_args!("{message}")).build()); }

fn ann() -> Redactor {
    let mut redactor = Redactor::none();
    redactor.hide("/home/ann", "~");
    redactor.hide("ann", "<user>");
    redactor
}

/// The folder of the reports, which goes when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("ruwel-crash-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn run(&self, child: &str) -> Output {
        assert!(CHILDREN.iter().any(|(name, _)| *name == child));
        Command::new(env::current_exe().unwrap()).args(["--exact", "child", "--nocapture"]).env("CHILD", child).env("CHILD_DIR", &self.0).output().unwrap()
    }
    /// The app waits for this report, so it leaves no unfinished file.
    fn crash(&self) {
        let before = self.unfinished();
        assert!(!self.run("main").status.success());
        assert!(self.unfinished().iter().all(|name| before.contains(name)), "{:?}", self.files());
    }
    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0).into_iter().flatten().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
    /// The reports. An app that ends while it adds a backtrace can also leave an unfinished file, which a later start removes.
    fn names(&self) -> Vec<String> { self.files().into_iter().filter(|name| !name.starts_with('.')).collect() }
    fn unfinished(&self) -> Vec<String> { self.files().into_iter().filter(|name| name.starts_with('.')).collect() }
    /// How many files have a name with this start.
    fn count(&self, start: &str) -> usize { self.files().iter().filter(|name| name.starts_with(start)).count() }
    /// The only report.
    fn text(&self) -> String {
        let names = self.names();
        assert_eq!(names.len(), 1, "{names:?}");
        fs::read_to_string(self.0.join(&names[0])).unwrap()
    }
    /// What the next start of the app finds.
    fn found(&self) -> Vec<CrashReport> { next_start(&self.0).found() }
}

impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

/// Without its hook, which would write a report in the folder of each test when one of them fails.
fn next_start(dir: &Path) -> Crashes {
    static HOOK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = HOOK.lock().unwrap_or_else(|error| error.into_inner());
    let before = std::panic::take_hook();
    let crashes = Crashes::install(Config::new(dir, "Notes 1.4"));
    std::panic::set_hook(before);
    crashes
}

fn errors(output: &Output) -> String { String::from_utf8_lossy(&output.stderr).into_owned() }

#[test]
fn a_crash_leaves_a_report_that_the_next_start_finds() {
    let folder = Folder::new("main");
    let output = folder.run("main");
    assert!(!output.status.success() && errors(&output).contains("the hook before: ") && errors(&output).contains("it broke"), "{}", errors(&output));
    let text = folder.text();
    for part in ["App: Notes 1.4\n", "Thread: child\n", "Place: ", "crash.rs:", "Message:\nit broke\n", "line 2999 of the log\n", "The system:\nOS: Test\n", "Backtrace:\n"] {
        assert!(text.contains(part), "no {part:?} in {text}");
    }
    assert!(text.split("Backtrace:\n").nth(1).unwrap().contains("crash::"), "it has the names of functions: {text}");
    assert!(!text.contains("line 1 of the log"), "only the last lines");
    let found = folder.found();
    assert_eq!((found.len(), found[0].name(), found[0].path().parent()), (1, &*folder.names()[0], Some(&*folder.0)));
}

#[test]
fn a_report_has_no_private_data() {
    let folder = Folder::new("private");
    folder.run("private");
    assert_eq!((folder.count("panic-"), folder.count("crash-")), (1, 1));
    for name in folder.names() {
        let text = fs::read_to_string(folder.0.join(&name)).unwrap();
        assert!(!text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|word| word == "ann"), "{text}");
        assert!(text.contains("opened ~/diary.txt") && text.contains("Host: <user>-laptop"), "{text}");
        if name.starts_with("panic-") { assert!(text.contains("Thread: <user>\n") && text.contains("private::of_<user>") && text.contains("can't open ~/diary.txt for <user>\n"), "{text}") }
    }
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("mode");
    folder.crash();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&folder.0), mode(&folder.0.join(&folder.names()[0]))), (0o700, 0o600));
}

#[test]
fn a_report_has_a_limit() {
    let folder = Folder::new("long");
    folder.run("long");
    let text = folder.text();
    assert!(text.contains("é… (cut, it had 2000000 bytes)") && text.contains("Backtrace:\n") && text.len() < 230_000, "{} bytes", text.len());
}

#[test]
fn a_panic_without_text_leaves_a_report_too() {
    let folder = Folder::new("any");
    folder.run("not text");
    assert!(folder.text().contains("Message:\nThe panic has no text.\n"));
}

#[test]
fn a_panic_that_does_not_stop_the_app_is_kept_but_not_found() {
    let folder = Folder::new("worker");
    assert!(folder.run("worker").status.success());
    assert!(folder.text().contains("Thread: sync\n") && folder.names()[0].starts_with("panic-"));
    assert!(folder.found().is_empty());
    assert!(folder.run("caught").status.success());
    assert_eq!((folder.count("panic-"), folder.found()), (2, vec![]));
    folder.run("caught, then not");
    assert_eq!((folder.count("panic-"), folder.found().len()), (3, 1));
}

#[test]
fn an_app_does_not_find_its_own_reports() { assert!(Folder::new("own").run("found by itself").status.success()) }

#[test]
fn threads_that_panic_at_once_each_leave_a_whole_report() {
    let folder = Folder::new("once");
    assert!(folder.run("at once").status.success());
    let texts: Vec<_> = folder.names().iter().map(|name| fs::read_to_string(folder.0.join(name)).unwrap()).collect();
    assert_eq!(texts.len(), 4);
    for n in 0..4 { assert!(texts.iter().any(|text| text.contains(&format!("Message:\nthread {n}\n")) && text.contains("Backtrace:\n"))) }
}

/// The library stops the app in any thread then. The first panic says why.
#[test]
fn a_panic_that_cannot_unwind_stops_the_app_and_so_did_its_cause() {
    let folder = Folder::new("unwind");
    assert!(!folder.run("cannot unwind").status.success());
    let found: Vec<_> = folder.found().iter().map(|report| fs::read_to_string(report.path()).unwrap()).collect();
    assert_eq!((found.len(), folder.names().len()), (2, 2), "{:?}", folder.names());
    assert!(found[0].contains("Message:\nthe cause\n") && found[1].contains("Message:\npanic in a function that cannot unwind\n"), "{found:?}");
}

#[test]
fn a_thread_that_panics_again_and_again_does_not_hide_a_crash() {
    let folder = Folder::new("many");
    folder.crash();
    assert!(folder.run("many workers").status.success());
    assert_eq!((folder.count("panic-"), folder.count("crash-")), (5, 1));
    folder.run("worker, then main");
    assert_eq!((folder.count("panic-"), folder.count("crash-")), (8, 2), "there is still room for a crash, and 10 in all");
}

#[test]
fn a_crash_at_each_start_keeps_the_last_reports() {
    let folder = Folder::new("loop");
    folder.crash();
    let first = folder.names();
    for _ in 0..12 { folder.crash() }
    assert_eq!((folder.names().len(), folder.found().len()), (10, 10));
    assert!(!folder.names().contains(&first[0]));
}

#[test]
fn a_report_that_was_offered_is_not_found_again_and_goes_first() {
    let folder = Folder::new("offered");
    folder.crash();
    let mut report = folder.found().remove(0);
    let name = report.name().to_owned();
    report.offered();
    assert!(report.path().exists() && report.name() == name && name.starts_with("crash-"));
    assert_eq!((folder.found(), folder.count("offered-")), (vec![], 1));
    for _ in 0..10 { folder.crash() }
    assert_eq!((folder.count("offered-"), folder.found().len()), (0, 10));
}

/// A file is in the place of the folder, so no user and no OS can write there.
#[test]
fn a_folder_that_can_not_be_written_does_not_hide_the_panic() {
    let folder = Folder::new("blocked");
    fs::write(&folder.0, "a file").unwrap();
    let output = folder.run("main");
    let _ = fs::remove_file(&folder.0);
    let errors = errors(&output);
    assert!(errors.contains("the hook before: ") && errors.contains("it broke") && errors.contains("The crash report could not be written: "), "{errors}");
    assert_eq!(output.status.code(), Some(101), "it ends as without the hook");
}

#[test]
fn a_file_that_was_not_finished_goes_when_it_is_old() {
    let folder = Folder::new("unfinished");
    fs::create_dir_all(&folder.0).unwrap();
    for (name, age) in [(".crash-1-0.tmp", 3600), (".crash-2-0.tmp", 0)] {
        let file = fs::File::create(folder.0.join(name)).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
    }
    folder.crash();
    assert_eq!((folder.files().len(), folder.count(".crash-2-0.tmp"), folder.found().len()), (2, 1, 1));
}

#[test]
fn an_app_that_ends_well_leaves_nothing() {
    let folder = Folder::new("nothing");
    assert!(folder.run("nothing").status.success());
    assert!(folder.names().is_empty() && !folder.0.exists());
}
