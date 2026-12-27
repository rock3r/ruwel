//! The log files, the records in memory, and what is taken out of them.
use log::{Level, LevelFilter, Log, Record};
use ruwel_app_core::{logs::{Config, Files, Logs, Watch}, redact::Redactor};
use std::{fmt, fs, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicUsize, Ordering::Relaxed}}};

/// A folder that goes when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-logs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn files(&self, max_bytes: u64, max_files: usize) -> Files { Files { max_bytes, max_files, ..Files::new(&self.0) } }
    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".log")).collect();
        names.sort();
        names
    }
    fn read(&self, name: &str) -> String { fs::read_to_string(self.0.join(name)).unwrap() }
}

impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn plain() -> Config { Config::default().redactor(Redactor::none()) }

fn send(logs: &Logs, level: Level, target: &str, message: impl fmt::Display) {
    logs.log(&Record::builder().level(level).target(target).args(format_args!("{message}")).build());
}

fn info(logs: &Logs, message: impl fmt::Display) { send(logs, Level::Info, "notes", message); }

fn messages(logs: &Logs) -> Vec<String> { logs.records_from(0).iter().map(|r| r.message.clone()).collect() }

#[test]
fn a_full_file_starts_a_new_one_and_the_oldest_goes() {
    let folder = Folder::new("roll");
    let logs = Logs::new(plain().files(folder.files(250, 3)));
    let long = "x".repeat(60);
    for n in 0..20 { info(&logs, format!("{n:02} {long}")); }
    assert_eq!(folder.names(), ["app.1.log", "app.2.log", "app.log"]);
    let paths: Vec<_> = logs.file_paths().iter().map(|p| p.file_name().unwrap().to_str().unwrap().to_owned()).collect();
    assert_eq!(paths, ["app.log", "app.1.log", "app.2.log"], "the newest first");
    let text: String = ["app.2.log", "app.1.log", "app.log"].map(|name| folder.read(name)).concat();
    for name in folder.names() { assert!(folder.read(&name).len() <= 250, "{name}"); }
    let kept: Vec<usize> = text.lines().map(|line| line.split("notes: ").nth(1).unwrap()[..2].parse().unwrap()).collect();
    assert_eq!(kept, (20 - kept.len()..20).collect::<Vec<_>>(), "the newest ones, in order, with none missing");
}

#[test]
fn one_file_is_a_limit_too_and_a_long_record_still_fits_in() {
    let folder = Folder::new("one");
    let logs = Logs::new(plain().files(folder.files(100, 1)));
    for n in 0..3 { info(&logs, format!("{n} {}", "x".repeat(200))); }
    assert_eq!(folder.names(), ["app.log"]);
    assert_eq!(folder.read("app.log").lines().count(), 1);
    assert_eq!(logs.file_error(), None);
}

#[test]
fn the_next_run_goes_on_in_the_same_file_and_drops_files_over_the_limit() {
    let folder = Folder::new("again");
    let run = |files, text: &str| info(&Logs::new(plain().files(files)), text);
    for n in 0..4 { run(folder.files(10, 4), &n.to_string()); }
    assert_eq!(folder.names().len(), 4);
    run(folder.files(1000, 2), "last");
    assert_eq!(folder.names(), ["app.1.log", "app.log"]);
    let text = folder.read("app.log");
    assert!(text.contains("notes: 3\n") && text.contains("notes: last\n"), "{text}");
}

#[test]
fn two_copies_of_the_app_write_in_files_of_their_own() {
    let folder = Folder::new("two");
    let first = Logs::new(plain().files(folder.files(1000, 2)));
    let second = Logs::new(plain().files(folder.files(1000, 2)));
    info(&first, "from the first");
    info(&second, "from the second");
    assert!(folder.read("app.log").contains("first") && folder.read("app-2.log").contains("second"));
    drop(first);
    info(&Logs::new(plain().files(folder.files(1000, 2))), "from the third");
    assert!(folder.read("app.log").contains("third"), "a closed copy's files are free again");
}

#[test]
fn records_stay_in_memory_when_the_folder_cannot_be_written() {
    let folder = Folder::new("blocked");
    fs::write(&folder.0, "a file, not a folder").unwrap();
    let logs = Logs::new(plain().files(Files::new(folder.0.join("logs"))));
    info(&logs, "still here");
    assert_eq!(messages(&logs), ["still here"]);
    assert!(logs.file_error().is_some());
    fs::remove_file(&folder.0).unwrap();
}

#[test]
fn memory_keeps_the_newest_records_and_their_numbers() {
    let logs = Logs::new(plain().memory(2_000));
    for n in 0..100 { info(&logs, n); }
    let records = logs.records_from(0);
    assert!((5..50).contains(&records.len()), "{}", records.len());
    assert_eq!(records.last().unwrap().number, 99);
    assert_eq!(records[0].message, records[0].number.to_string());
    let last: Vec<_> = logs.records_from(98).iter().map(|r| r.number).collect();
    assert_eq!(last, [98, 99]);
    assert!(logs.records_from(100).is_empty());
}

#[test]
fn the_longest_module_path_decides_the_level() {
    let logs = Logs::new(plain().level_for("net", LevelFilter::Error).level_for("net::cache", LevelFilter::Debug));
    for (level, target) in [
        (Level::Info, "notes"), (Level::Debug, "notes"),
        (Level::Warn, "net::http"), (Level::Error, "net"),
        (Level::Debug, "net::cache::disk"), (Level::Info, "network"),
    ] {
        send(&logs, level, target, format!("{level} {target}"));
    }
    assert_eq!(messages(&logs), ["INFO notes", "ERROR net", "DEBUG net::cache::disk", "INFO network"]);
}

#[test]
fn the_files_and_the_memory_have_the_text_without_what_is_hidden() {
    let folder = Folder::new("hidden");
    let mut redactor = Redactor::none();
    redactor.hide("/home/ann", "~");
    let logs = Logs::new(Config::default().redactor(redactor).files(Files::new(&folder.0)));
    info(&logs, format!("open {:?}", Path::new("/home/ann/notes.md")));
    assert_eq!(messages(&logs), [r#"open "~/notes.md""#]);
    assert!(!folder.read("app.log").contains("ann"));
}

/// The default takes out the home folder of whoever runs the test.
#[test]
fn the_default_hides_the_home_folder() {
    let logs = Logs::new(Config::default());
    let home = std::env::home_dir().unwrap();
    info(&logs, format!("open {}", home.join("notes.md").display()));
    assert_eq!(messages(&logs), [format!("open {}", Path::new("~").join("notes.md").display())]);
}

#[test]
fn a_message_cannot_look_like_another_record() {
    let folder = Folder::new("lines");
    let logs = Logs::new(plain().files(Files::new(&folder.0)));
    info(&logs, "one\n2026-01-01T00:00:00.000Z ERROR notes: false\r\u{1b}[31m");
    let text = folder.read("app.log");
    let lines: Vec<_> = text.lines().collect();
    assert!(lines[0].ends_with("Z INFO  notes: one"), "{text}");
    assert_eq!(lines[1..], ["\t2026-01-01T00:00:00.000Z ERROR notes: false\\r\\u{1b}[31m"]);
}

#[test]
fn a_very_long_message_is_cut_between_characters() {
    let logs = Logs::new(plain());
    // The `x` puts the limit inside an `é`.
    info(&logs, format!("x{}", "é".repeat(20_000)));
    let message = &messages(&logs)[0];
    assert!(message.len() < 17_000 && message.ends_with("é… (23618 more bytes)"), "{}", &message[message.len() - 40..]);
    let kept = logs.records_from(0)[0].message.capacity();
    assert!(kept < 20_000, "it still holds {kept} bytes");
}

/// The only test that uses the macros, because a process has one logger.
#[test]
fn the_installed_logs_get_what_the_macros_send() {
    let logs = Logs::install(plain().level_for("logs::deep", LevelFilter::Debug)).unwrap();
    log::info!("shown");
    log::debug!("too low");
    log::debug!(target: "logs::deep", "shown too");
    assert_eq!(messages(&logs), ["shown", "shown too"]);
    assert_eq!(logs.records_from(0)[0].target, module_path!());
    assert!(Logs::install(plain()).is_err(), "only one");
}

/// Its `Display` logs, which must not wait for the record that it is part of.
#[test]
fn a_message_that_logs_while_it_is_written_does_not_hang() {
    struct Chatty(Logs);
    impl fmt::Display for Chatty {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { info(&self.0, "inner"); f.write_str("outer") }
    }
    let logs = Logs::new(plain());
    info(&logs, Chatty(logs.clone()));
    assert_eq!(messages(&logs), ["inner", "outer"]);
}

#[test]
fn records_from_many_threads_all_arrive_whole() {
    let folder = Folder::new("threads");
    let logs = Logs::new(plain().files(folder.files(5_000, 100)));
    std::thread::scope(|scope| for t in 0..8 {
        let logs = &logs;
        scope.spawn(move || for n in 0..200 { info(logs, format!("{t}-{n} end")); });
    });
    let numbers: Vec<_> = logs.records_from(0).iter().map(|r| r.number).collect();
    assert_eq!(numbers, (0..1600).collect::<Vec<_>>());
    let lines: Vec<String> = logs.file_paths().iter().flat_map(|p| fs::read_to_string(p).unwrap().lines().map(str::to_owned).collect::<Vec<_>>()).collect();
    assert_eq!(lines.len(), 1600);
    assert!(lines.iter().all(|line| line.ends_with(" end")));
}

/// A watch that counts its calls.
fn counted(logs: &Logs) -> (Watch, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    (logs.watch(move || { counter.fetch_add(1, Relaxed); }), calls)
}

fn from_a_thread(logs: &Logs, count: usize) { std::thread::scope(|scope| { scope.spawn(|| for n in 0..count { info(logs, n) }); }) }

#[test]
fn many_records_wake_a_view_once_until_it_takes_them() {
    let logs = Logs::new(plain());
    let (watch, calls) = counted(&logs);
    assert!(watch.take(), "a new view reads what is there");
    assert!(!watch.take());
    from_a_thread(&logs, 1000);
    assert_eq!(calls.load(Relaxed), 1);
    assert!(watch.take());
    assert!(!watch.take());
    from_a_thread(&logs, 1000);
    assert_eq!(calls.load(Relaxed), 2);
    watch.take();
    drop(watch);
    from_a_thread(&logs, 1);
    assert_eq!(calls.load(Relaxed), 2, "a dropped watch gets no calls");
}

#[test]
fn a_view_that_logs_each_time_it_is_built_does_not_wake_itself_for_ever() {
    let logs = Logs::new(plain());
    let (watch, calls) = counted(&logs);
    watch.take();
    from_a_thread(&logs, 1);
    let mut built = 0;
    while calls.load(Relaxed) > built && built < 100 {
        built += 1;
        assert!(watch.take());
        info(&logs, "built");
    }
    assert_eq!(built, 2);
    from_a_thread(&logs, 1);
    assert_eq!(calls.load(Relaxed), 3, "a record of another thread still wakes it");
}

#[test]
fn a_callback_can_read_the_logs_and_log() {
    let logs = Logs::new(plain());
    let inner = logs.clone();
    let watch = logs.watch(move || info(&inner, format!("{} records", inner.records_from(0).len())));
    info(&logs, "first");
    assert_eq!(messages(&logs), ["first", "1 records"]);
    assert!(watch.take());
}

#[test]
fn the_oldest_number_follows_what_is_in_memory() {
    let logs = Logs::new(plain().memory(1000));
    assert_eq!(logs.oldest(), 0);
    for n in 0..100 { info(&logs, n); }
    assert_eq!(logs.oldest(), logs.records_from(0)[0].number);
    assert!(logs.oldest() > 80);
}
