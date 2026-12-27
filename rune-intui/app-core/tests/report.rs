//! What is in a report, what is cut, what is taken out, and the zip.
use log::{Level, Log, Record};
use ruwel_app_core::{logs::{Config, Files, Logs}, redact::Redactor, report::{Collector, Content, Report, Source}};
use std::{fs::{self, File}, io::{ErrorKind, Read}, path::{Path, PathBuf}, thread};

/// A folder that goes when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-report-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
    fn names(&self) -> Vec<String> { fs::read_dir(&self.0).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect() }
}

impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

/// Hides one user, whoever runs the test.
fn ann() -> Redactor {
    let mut redactor = Redactor::none();
    redactor.hide("/home/ann", "~");
    redactor.hide("ann", "<user>");
    redactor
}

fn collector() -> Collector { Collector::new().redactor(ann()) }

fn text(name: &str, text: impl Into<String>) -> Source {
    let text = text.into();
    Source::new(name, move || Ok(text))
}

fn file(path: &Path) -> Source {
    let path = path.to_owned();
    Source::new("file", move || Ok(Content::file(path)?))
}

fn names(report: &Report) -> Vec<&str> { report.entries().iter().map(|entry| entry.name()).collect() }

fn get<'a>(report: &'a Report, name: &str) -> &'a str {
    report.entries().iter().find(|entry| entry.name() == name).unwrap_or_else(|| panic!("no {name}")).text().expect("text")
}

/// The line of `report.txt` about this file or source.
fn line<'a>(report: &'a Report, name: &str) -> &'a str {
    get(report, "report.txt").lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_else(|| panic!("no line for {name}"))
}

/// The only file of a report with one source.
fn one(source: Source) -> (String, String) {
    let report = collector().source(source).collect();
    let entry = &report.entries()[1];
    (entry.text().expect("text").to_owned(), line(&report, entry.name()).to_owned())
}

fn info(logs: &Logs, message: &str) { logs.log(&Record::builder().level(Level::Info).target("notes").args(format_args!("{message}")).build()); }

/// The names and the bytes in a zip, read with the crate's own reader, which checks each CRC.
fn unzip(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..zip.len()).map(|n| {
        let mut file = zip.by_index(n).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(file.unix_mode(), Some(0o100644), "the same on each OS");
        (file.name().unwrap().into_owned(), bytes)
    }).collect()
}

#[test]
fn the_sources_are_in_the_order_of_the_app() {
    let report = collector().source(text("b.txt", "bee")).source(text("a.txt", "ay")).source(Source::new("c.bin", || Ok(vec![0xFF, 0]))).collect();
    assert_eq!(names(&report), ["report.txt", "b.txt", "a.txt", "c.bin"]);
    assert_eq!(get(&report, "report.txt"), "The files in this report:\nb.txt: 3 bytes.\na.txt: 2 bytes.\n\
        c.bin: 2 bytes. Not redacted, because it is not text. It can have private data in it.\n");
    assert_eq!((report.entries()[3].bytes(), report.entries()[3].text()), (&[0xFF, 0][..], None));
}

#[test]
fn a_source_that_gives_nothing_does_not_stop_the_report() {
    let folder = Folder::new("nothing");
    let report = collector()
        .source(Source::new("fails", || Err::<String, _>("no\nnetwork for /home/ann/x".into())))
        .source(Source::new("panics", || -> Result<String, _> { panic!("ann broke it") }))
        .source(Source::new("panics with a text", || -> Result<String, _> { panic!("{}", 7) }))
        .source(text("empty", ""))
        .source(file(&folder.0.join("missing")))
        .source(file(&folder.0))
        .source(Source::new("long", || Err::<String, _>("é".repeat(5000).into())))
        .source(text("last", "still here"))
        .collect();
    assert_eq!(names(&report), ["report.txt", "last"]);
    assert_eq!(line(&report, "fails"), "no data. It failed: no network for ~/x");
    assert_eq!(line(&report, "panics"), "no data. It failed: it panicked: <user> broke it");
    assert_eq!(line(&report, "panics with a text"), "no data. It failed: it panicked: 7");
    assert_eq!(line(&report, "empty"), "no data. It is empty.");
    assert_eq!(get(&report, "report.txt").lines().filter(|line| line.starts_with("file: no data. It failed: ")).count(), 2);
    assert!(get(&report, "report.txt").contains("file: no data. It failed: this is not a file\n"), "a folder");
    assert!(line(&report, "long").len() < 600);
}

#[test]
fn text_that_is_too_long_is_cut_between_characters() {
    // Each `é` is two bytes, so 5 is inside one.
    assert_eq!(one(text("a", "ééééé").max_bytes(5)), ("éé".into(), "4 bytes. Cut: this is the start of 10 bytes.".into()));
    assert_eq!(one(text("a", "ééééé").max_bytes(5).keep_end()), ("éé".into(), "4 bytes. Cut: this is the end of 10 bytes.".into()));
    assert_eq!(one(text("a", "ééééé").max_bytes(10)), ("ééééé".into(), "10 bytes.".into()));
    assert_eq!((one(text("a", "x")).1, one(text("a", "xyz").max_bytes(1)).1), ("1 byte.".into(), "1 byte. Cut: this is the start of 3 bytes.".into()));
    assert_eq!(one(text("a", "one\ntwo\nthree\n").max_bytes(12).keep_end()).0, "two\nthree\n", "from the start of a line");
    assert_eq!(one(text("a", "one\ntwo\nthree\n").max_bytes(10).keep_end()).0, "two\nthree\n", "a line that fits stays");
    assert_eq!(one(text("a", "one line\n").max_bytes(5).keep_end()).0, "line\n", "but the only line stays");
    let report = collector().source(text("a", "é").max_bytes(1)).collect();
    assert_eq!((names(&report), line(&report, "a")), (vec!["report.txt"], "left out, because there is no room for its 2 bytes."));
}

#[test]
fn a_file_that_is_too_long_is_cut_in_the_same_way() {
    let folder = Folder::new("cut");
    let path = folder.file("a", "€".repeat(100));
    for limit in 3..20 {
        let whole = "€".repeat(limit / 3);
        let says = |end| format!("{} bytes. Cut: this is the {end} of 300 bytes.", whole.len());
        assert_eq!(one(file(&path).max_bytes(limit)), (whole.clone(), says("start")), "{limit}");
        assert_eq!(one(file(&path).max_bytes(limit).keep_end()), (whole.clone(), says("end")), "{limit}");
    }
    assert_eq!(one(file(&path).max_bytes(300)).1, "300 bytes.");
    let lines = folder.file("lines", "one\ntwo\nthree\n");
    for limit in [10, 12] { assert_eq!(one(file(&lines).max_bytes(limit).keep_end()).0, "two\nthree\n", "{limit}"); }
}

/// 1 TB, which does not fit in memory. The file has holes, so it takes no room on the disk.
#[cfg(target_os = "linux")]
#[test]
fn a_huge_file_is_not_read_whole() {
    let folder = Folder::new("huge");
    let path = folder.file("huge", "start\n");
    File::options().write(true).open(&path).unwrap().set_len(1 << 40).unwrap();
    for source in [file(&path), file(&path).keep_end()] {
        let report = collector().source(source.max_bytes(100)).collect();
        assert_eq!(report.entries()[1].bytes().len(), 100);
        assert!(line(&report, "file").contains(" of 1099511627776 bytes."));
    }
}

#[test]
fn a_cut_leaves_no_piece_of_a_hidden_word() {
    let folder = Folder::new("piece");
    let whole = "x /home/ann/notes ann y";
    let path = folder.file("a", whole);
    for limit in 1..whole.len() {
        for source in [file(&path), text("text", whole)] {
            let (kept, _) = one(source.max_bytes(limit));
            assert!("x ~/notes <user> y".starts_with(&kept), "{limit}: {kept}");
        }
        for source in [file(&path), text("text", whole)] {
            let (kept, _) = one(source.max_bytes(limit).keep_end());
            assert!("x ~/notes <user> y".ends_with(&kept), "{limit}: {kept}");
        }
    }
}

#[test]
fn text_that_gets_longer_still_fits() {
    let (kept, says) = one(text("a", "ann ann ann").max_bytes(11));
    assert_eq!((&*kept, &*says), ("<user> <use", "11 bytes. Cut: this is the start of 20 bytes."));
}

#[test]
fn the_whole_report_has_a_limit_too() {
    let report = collector().max_bytes(10).source(text("a", "1234567")).source(text("b", "1234567")).source(text("c", "1234567"))
        .source(Source::new("ann", || -> Result<String, _> { panic!("a source that has no place must not run") })).collect();
    assert_eq!((get(&report, "a"), get(&report, "b")), ("1234567", "123"));
    assert_eq!(line(&report, "b"), "3 bytes. Cut: this is the start of 7 bytes.");
    assert_eq!(names(&report), ["report.txt", "a", "b"]);
    for name in ["c", "<user>"] { assert_eq!(line(&report, name), "left out, because the report is full."); }
}

#[test]
fn the_app_cannot_take_the_name_of_the_list() {
    let report = collector().source(text("report.txt", "mine")).collect();
    assert_eq!((names(&report), get(&report, "report-2.txt")), (vec!["report.txt", "report-2.txt"], "mine"));
}

#[test]
fn text_and_names_lose_the_user() {
    let folder = Folder::new("redact");
    let path = folder.file("a", "from /home/ann/file");
    let report = collector().source(text("ann.txt", "open /home/ann/x as Ann")).source(file(&path)).source(text("/home/ann/y", "")).collect();
    assert_eq!(names(&report), ["report.txt", "_user_.txt", "file"]);
    assert_eq!((get(&report, "_user_.txt"), get(&report, "file")), ("open ~/x as <user>", "from ~/file"));
    assert_eq!(line(&report, "~/y"), "no data. It is empty.");
    for entry in report.entries() { assert!(!entry.text().unwrap().to_lowercase().contains("ann"), "{}", entry.name()); }
}

/// The default takes out the home folder of whoever runs the test.
#[test]
fn the_default_hides_the_home_folder() {
    let home = std::env::home_dir().unwrap();
    let report = Collector::new().source(text("a", home.join("x").display().to_string())).collect();
    assert_eq!(get(&report, "a"), Path::new("~").join("x").display().to_string());
}

#[test]
fn the_app_can_keep_the_text_of_one_source() {
    let report = collector().source(text("ann", "ann").not_redacted()).source(text("b", "ann")).collect();
    assert_eq!((get(&report, "_user_"), get(&report, "b")), ("ann", "<user>"));
    assert_eq!(line(&report, "_user_"), "3 bytes. Not redacted, because the app asked for that.");
    assert_eq!(line(&report, "b"), "6 bytes.");
    let report = Collector::new().redactor(Redactor::none()).source(text("a", "ann")).collect();
    assert_eq!(line(&report, "a"), "3 bytes. Not redacted, because the app asked for that.");
}

#[test]
fn bytes_that_are_not_text_say_that_they_are_not_redacted() {
    let utf16: Vec<u8> = "ann".encode_utf16().flat_map(u16::to_le_bytes).collect();
    for bytes in [utf16, b"ann\xFF".to_vec(), b"\x80ann".to_vec(), b"ann\xC3".to_vec()] {
        let whole = bytes.clone();
        let report = collector().source(Source::new("a", move || Ok(bytes))).collect();
        assert_eq!((report.entries()[1].bytes(), report.entries()[1].text()), (&*whole, None));
        assert_eq!(line(&report, "a"), format!("{} bytes. Not redacted, because it is not text. It can have private data in it.", whole.len()));
    }
    let cut = |source: Source| collector().source(source.max_bytes(2)).collect().entries()[1].bytes().to_vec();
    assert_eq!(cut(Source::new("a", || Ok(vec![0xFF, 1, 2, 3]))), [0xFF, 1]);
    assert_eq!(cut(Source::new("a", || Ok(vec![0xFF, 1, 2, 3])).keep_end()), [2, 3]);
}

fn some_logs(folder: &Folder, count: usize) -> Logs {
    let files = Files { max_bytes: 1000, max_files: 3, ..Files::new(folder.0.join("logs")) };
    let logs = Logs::new(Config::default().redactor(Redactor::none()).files(files));
    for n in 0..count { info(&logs, &format!("{n:03} /home/ann")); }
    logs
}

/// The numbers of the records in a log.
fn numbers(text: &str) -> Vec<usize> { text.lines().map(|line| line.split("notes: ").nth(1).unwrap()[..3].parse().unwrap()).collect() }

#[test]
fn the_logs_are_the_records_in_memory_and_the_files() {
    let folder = Folder::new("logs");
    let logs = some_logs(&folder, 50);
    let report = collector().source(Source::logs(&logs)).collect();
    assert_eq!(names(&report), ["report.txt", "recent.log", "app.log", "app.1.log", "app.2.log"]);
    assert_eq!(numbers(get(&report, "recent.log")), (0..50).collect::<Vec<_>>());
    let files = ["app.2.log", "app.1.log", "app.log"].map(|name| get(&report, name)).concat();
    assert_eq!(numbers(&files).last(), Some(&49));
    for entry in report.entries() { assert!(!entry.text().unwrap().contains("ann")); }
    // Without files, and without records.
    let logs = Logs::new(Config::default());
    assert_eq!(line(&collector().source(Source::logs(&logs)).collect(), "logs"), "no data. It is empty.");
    info(&logs, "one");
    assert_eq!(names(&collector().source(Source::logs(&logs)).collect()), ["report.txt", "recent.log"]);
}

#[test]
fn the_newest_logs_stay_when_there_is_no_room_for_all() {
    let folder = Folder::new("newest");
    let logs = some_logs(&folder, 50);
    let report = collector().source(Source::logs(&logs).max_bytes(500)).collect();
    let kept = numbers(get(&report, "recent.log"));
    assert_eq!(kept, (50 - kept.len()..50).collect::<Vec<_>>());
    assert!((5..15).contains(&kept.len()), "{kept:?}");
    assert!(line(&report, "recent.log").contains(" Cut: this is the end of "));
    let all: usize = report.entries()[1..].iter().map(|entry| entry.bytes().len()).sum();
    assert!(all <= 500, "{all}");
}

#[test]
fn a_folder_that_the_logs_cannot_write_is_in_the_report() {
    let folder = Folder::new("blocked");
    let logs = Logs::new(Config::default().files(Files::new(folder.file("file", "").join("logs"))));
    info(&logs, "one");
    let report = collector().source(Source::logs(&logs)).collect();
    assert_eq!(names(&report), ["report.txt", "recent.log"]);
    assert!(line(&report, "log files").starts_with("no data. It failed: the last record is not in a file: "));
}

/// Each record starts a new file here, so the files get new names all the time while the report opens them.
#[test]
fn the_logs_can_grow_while_a_report_reads_them() {
    let folder = Folder::new("grow");
    let logs = Logs::new(Config::default().redactor(Redactor::none()).files(Files { max_bytes: 10, max_files: 6, ..Files::new(folder.0.join("logs")) }));
    let log = |n: usize| info(&logs, &format!("{:03} x", n % 1000));
    (0..10).for_each(log);
    thread::scope(|scope| {
        let writer = scope.spawn(|| (10..3000).for_each(log));
        while !writer.is_finished() {
            let report = collector().source(Source::logs(&logs)).collect();
            let files: String = report.entries()[2..].iter().rev().map(|entry| entry.text().unwrap()).collect();
            let kept = numbers(&files);
            assert!(kept.len() == 6 && kept.windows(2).all(|two| two[1] == (two[0] + 1) % 1000), "{kept:?}\n{}", get(&report, "report.txt"));
        }
    });
    assert_eq!(logs.file_error(), None);
}

fn sample() -> Report {
    collector().source(text("a.txt", "ann ".repeat(1000))).source(text("Übersicht.txt", "é")).source(Source::new("c", || Ok(vec![0, 0xFF]))).source(text("../a.txt", "b")).collect()
}

#[test]
fn the_zip_has_the_bytes_of_the_preview() {
    let folder = Folder::new("zip");
    let path = folder.0.join("report.zip");
    let report = sample();
    report.save(&path).unwrap();
    let preview: Vec<_> = report.entries().iter().map(|entry| (entry.name().to_owned(), entry.bytes().to_vec())).collect();
    assert_eq!(unzip(&path), preview);
    assert_eq!(names(&report), ["report.txt", "a.txt", "Übersicht.txt", "c", "_a.txt"]);
    assert_eq!(folder.names(), ["report.zip"], "nothing else is left");
    assert!(fs::metadata(&path).unwrap().len() < 1500, "it is compressed");
}

#[test]
fn the_same_input_gives_the_same_zip() {
    let zip = sample().zip().unwrap();
    // The time in a zip has steps of two seconds.
    thread::sleep(std::time::Duration::from_millis(2100));
    assert!(sample().zip().unwrap() == zip);
}

#[test]
fn a_file_that_is_there_stays() {
    let folder = Folder::new("there");
    let path = folder.file("report.zip", "old");
    let report = sample();
    assert_eq!(report.save(&path).unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert_eq!((fs::read(&path).unwrap(), folder.names()), (b"old".to_vec(), vec!["report.zip".to_owned()]));
    report.save_over(&path).unwrap();
    assert_eq!((unzip(&path).len(), folder.names().len()), (5, 1));
    assert_eq!(report.save(folder.0.join("missing/report.zip")).unwrap_err().kind(), ErrorKind::NotFound);
}

#[test]
fn a_report_can_be_made_on_another_thread() {
    let collector = collector().source(text("a", "b"));
    let report = thread::spawn(move || collector.collect()).join().unwrap();
    assert_eq!(get(&report, "a"), "b");
}
