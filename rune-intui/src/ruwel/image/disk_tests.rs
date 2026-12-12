//! Behaviour tests for the disk store (#632). A crash is a child process that the test kills.
use super::super::disk::MAX_OLD_LINES;
use super::super::{DiskSnapshot, DiskStore};
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A new, empty folder for one test.
fn folder(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("ruwel-disk-{}-{name}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(store: &DiskStore, key: &str, body: &[u8], metadata: &str) {
    let mut editor = store.edit(key).unwrap();
    editor.write_all(body).unwrap();
    editor.commit(metadata.as_bytes()).unwrap();
}

fn contents(mut snapshot: DiskSnapshot) -> (Vec<u8>, String) { (snapshot.body().unwrap(), String::from_utf8(snapshot.metadata().to_vec()).unwrap()) }
fn read(store: &DiskStore, key: &str) -> Option<(Vec<u8>, String)> { store.get(key).unwrap().map(contents) }
fn entry(body: &[u8], metadata: &str) -> Option<(Vec<u8>, String)> { Some((body.to_vec(), metadata.to_owned())) }

/// The files of the generations in `dir`.
fn generations(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.file_name().unwrap().len() == 16).collect();
    files.sort();
    files
}

#[test]
fn an_entry_survives_a_restart() {
    let dir = folder("restart");
    let store = DiskStore::open(dir.join("cache")).unwrap();
    assert_eq!(read(&store, "a"), None);
    write(&store, "a", b"old", "1");
    write(&store, "a", b"new", "2");
    write(&store, "b", b"", "");
    write(&store, "c", b"gone", "");
    store.remove("c").unwrap();
    store.remove("never there").unwrap();
    let check = |store: DiskStore| {
        assert_eq!(read(&store, "a"), entry(b"new", "2"));
        assert_eq!(read(&store, "b"), entry(b"", ""));
        assert_eq!(read(&store, "c"), None);
    };
    check(store);
    check(DiskStore::open(dir.join("cache")).unwrap());
    assert_eq!(generations(&dir.join("cache")).len(), 2);
}

#[test]
fn an_editor_changes_nothing_until_it_commits() {
    let dir = folder("editor");
    let store = DiskStore::open(&dir).unwrap();
    write(&store, "a", b"old", "1");
    let mut editor = store.edit("a").unwrap();
    editor.write_all(b"new").unwrap();
    assert_eq!(read(&store, "a"), entry(b"old", "1"));
    drop(editor);
    assert_eq!(read(&store, "a"), entry(b"old", "1"));
    assert_eq!(generations(&dir).len(), 1);
    // The last commit wins, whichever editor started first.
    let (first, second) = (store.edit("a").unwrap(), store.edit("a").unwrap());
    second.commit(b"second").unwrap();
    first.commit(b"first").unwrap();
    assert_eq!(read(&store, "a"), entry(b"", "first"));
    assert_eq!(generations(&dir).len(), 1);
}

/// The old file goes only when its last snapshot closes: Windows cannot always delete an open
/// file.
#[test]
fn a_snapshot_keeps_its_generation_after_a_newer_one_and_after_a_remove() {
    let dir = folder("snapshot");
    let store = DiskStore::open(&dir).unwrap();
    write(&store, "a", b"one", "1");
    let (one, again) = (store.get("a").unwrap().unwrap(), store.get("a").unwrap().unwrap());
    write(&store, "a", b"two", "2");
    let two = store.get("a").unwrap().unwrap();
    store.remove("a").unwrap();
    assert_eq!(read(&store, "a"), None);
    assert_eq!(generations(&dir).len(), 2);
    assert_eq!(contents(one), (b"one".to_vec(), "1".into()));
    assert_eq!(generations(&dir).len(), 2, "another snapshot holds it");
    assert_eq!(contents(again), (b"one".to_vec(), "1".into()));
    assert_eq!(generations(&dir).len(), 1);
    // A snapshot keeps the directory locked.
    drop(store);
    assert_eq!(DiskStore::open(&dir).unwrap_err().kind(), ErrorKind::WouldBlock);
    assert_eq!(contents(two), (b"two".to_vec(), "2".into()));
    assert_eq!(generations(&dir).len(), 0);
    DiskStore::open(&dir).unwrap();
}

#[test]
fn readers_never_see_a_mix_of_two_generations() {
    let dir = folder("readers");
    let store = DiskStore::open(&dir).unwrap();
    let generation = |n: u8| (vec![n; 1000 + n as usize * 100], n.to_string());
    let done = AtomicBool::new(false);
    write(&store, "a", &generation(0).0, "0");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut newest = 0;
                while !done.load(Ordering::SeqCst) {
                    let found = read(&store, "a").unwrap();
                    let n = found.1.parse().unwrap();
                    assert!(found == generation(n) && n >= newest, "{n} after {newest}");
                    newest = n;
                }
            });
        }
        for n in 1..=200 {
            let (body, metadata) = generation(n);
            let mut editor = store.edit("a").unwrap();
            for chunk in body.chunks(100) {
                editor.write_all(chunk).unwrap();
            }
            editor.commit(metadata.as_bytes()).unwrap();
        }
        done.store(true, Ordering::SeqCst);
    });
    assert_eq!(read(&store, "a").unwrap().1, "200");
    assert_eq!(generations(&dir).len(), 1);
}

/// Runs the test below in a process of its own, until it has done `what` to the store in `dir`.
fn child(what: &str, dir: &Path) -> Child {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([concat!(module_path!(), "::changes_a_store_and_waits").split_once("::").unwrap().1, "--exact", "--ignored", "--nocapture"])
        .env("RUWEL_TEST_DISK", dir)
        .env("RUWEL_TEST_DO", what)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    assert!(out.lines().any(|l| l.unwrap().contains("the store is ready")), "{what}");
    child
}

/// The child process of the tests below.
#[test]
#[ignore]
fn changes_a_store_and_waits() {
    let (Ok(dir), Ok(what)) = (std::env::var("RUWEL_TEST_DISK"), std::env::var("RUWEL_TEST_DO")) else { return };
    let store = DiskStore::open(dir).unwrap();
    if what == "seed" {
        write(&store, "a", b"old", "1");
        println!("the store is ready");
        return;
    }
    let mut editor = store.edit("a").unwrap();
    editor.write_all(b"half").unwrap();
    let _snapshot = store.get("a").unwrap();
    if what == "commit" {
        editor.commit(b"2").unwrap();
    }
    println!("the store is ready");
    std::thread::sleep(std::time::Duration::from_secs(60));
}

/// A second process cannot open the store, and a crash unlocks it. A write that the crash cut
/// short leaves nothing. A commit stays, and the old generation that a snapshot held goes. A first
/// child writes the old entry: this process keeps a store's lock until it exits.
#[test]
fn a_crash_loses_only_what_was_not_committed() {
    for (what, want) in [("half", entry(b"old", "1")), ("commit", entry(b"half", "2"))] {
        let dir = folder(what);
        child("seed", &dir).wait().unwrap();
        let mut child = child(what, &dir);
        let opened = DiskStore::open(&dir).map(drop).map_err(|e| e.kind());
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(opened, Err(ErrorKind::WouldBlock));
        assert_eq!(generations(&dir).len(), 2);
        let store = DiskStore::open(&dir).unwrap();
        assert_eq!(read(&store, "a"), want, "{what}");
        assert_eq!(generations(&dir).len(), 1);
        // A new generation never gets the file of the lost one.
        write(&store, "a", b"new", "3");
        assert_eq!(read(&store, "a"), entry(b"new", "3"));
    }
}

/// A crash between the files and the journal's line, or in the middle of the line.
#[test]
fn a_journal_cut_at_any_byte_gives_whole_generations() {
    let from = folder("whole");
    let store = DiskStore::open(&from).unwrap();
    write(&store, "a", b"one", "1");
    let _snapshot = store.get("a").unwrap();
    write(&store, "a", b"two", "2");
    write(&store, "b", b"bee", "b");
    let journal = fs::read_to_string(from.join("journal")).unwrap();
    let lines: Vec<usize> = journal.match_indices('\n').map(|(i, _)| i + 1).collect();
    assert_eq!(lines.len(), 3);
    for cut in 0..=journal.len() {
        let dir = folder("cut");
        for file in generations(&from) {
            fs::copy(&file, dir.join(file.file_name().unwrap())).unwrap();
        }
        fs::write(dir.join("journal"), &journal[..cut]).unwrap();
        let store = DiskStore::open(&dir).unwrap();
        let whole = lines.iter().filter(|end| **end <= cut).count();
        assert_eq!(read(&store, "a"), [None, entry(b"one", "1"), entry(b"two", "2"), entry(b"two", "2")][whole], "{cut}");
        assert_eq!(read(&store, "b"), if whole == 3 { entry(b"bee", "b") } else { None }, "{cut}");
        assert_eq!(generations(&dir).len(), [0, 1, 1, 2][whole], "{cut}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}

/// What a power cut can do: a file that is too short or whose bytes are wrong, and a journal that
/// is not text.
#[test]
fn a_damaged_file_is_not_an_entry() {
    let damaged = |damage: &dyn Fn(&mut Vec<u8>)| {
        let dir = folder("damaged");
        write(&DiskStore::open(&dir).unwrap(), "a", b"body", "metadata");
        let file = &generations(&dir)[0];
        let mut bytes = fs::read(file).unwrap();
        damage(&mut bytes);
        fs::write(file, bytes).unwrap();
        (DiskStore::open(&dir).unwrap(), dir)
    };
    let (store, dir) = damaged(&|bytes| bytes.truncate(8));
    assert!(generations(&dir).is_empty());
    assert!(store.get("a").unwrap().is_none());
    // The metadata, found by `get`.
    let (store, dir) = damaged(&|bytes| bytes[5] = 0);
    assert!(store.get("a").unwrap().is_none());
    assert!(generations(&dir).is_empty());
    // The body, found when it is read.
    let (store, dir) = damaged(&|bytes| bytes[1] = 0);
    let mut snapshot = store.get("a").unwrap().unwrap();
    assert_eq!(snapshot.metadata(), b"metadata");
    assert_eq!(snapshot.body().unwrap_err().kind(), ErrorKind::InvalidData);
    assert!(store.get("a").unwrap().is_none());
    drop(snapshot);
    assert!(generations(&dir).is_empty());
    // A file that another program deleted.
    write(&store, "a", b"body", "");
    fs::remove_file(&generations(&dir)[0]).unwrap();
    assert!(store.get("a").unwrap().is_none());
    write(&store, "a", b"again", "");
    drop(store);
    fs::write(dir.join("journal"), [b"\xff\n0000\n12345678 \xc3\xa9".as_slice(), &fs::read(dir.join("journal")).unwrap()].concat()).unwrap();
    let store = DiskStore::open(&dir).unwrap();
    write(&store, "b", b"new", "");
    assert_eq!(read(&store, "b"), entry(b"new", ""));
}

#[test]
fn the_journal_stays_short() {
    let dir = folder("journal");
    let store = DiskStore::open(&dir).unwrap();
    write(&store, "kept", b"kept", "");
    let lines = || fs::read_to_string(dir.join("journal")).unwrap().lines().count();
    for i in 0..MAX_OLD_LINES + 10 {
        write(&store, "a", &i.to_le_bytes(), "");
        assert!(lines() <= MAX_OLD_LINES + 2);
    }
    assert!(lines() < 20);
    drop(store);
    let store = DiskStore::open(&dir).unwrap();
    assert_eq!(read(&store, "a"), entry(&(MAX_OLD_LINES + 9).to_le_bytes(), ""));
    assert_eq!(read(&store, "kept"), entry(b"kept", ""));
}

/// The store never deletes a file it did not make, and its files do not say the keys.
#[test]
fn the_directory_keeps_other_files_and_no_keys() {
    let dir = folder("other");
    for name in ["notes.txt", "0123456789abcdeg", "0123456789"] {
        fs::write(dir.join(name), "mine").unwrap();
    }
    write(&DiskStore::open(&dir).unwrap(), "https://example.com/?token=secret", b"body", "");
    DiskStore::open(&dir).unwrap();
    for name in ["notes.txt", "0123456789abcdeg", "0123456789"] {
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "mine");
    }
    for file in fs::read_dir(&dir).unwrap() {
        assert!(!String::from_utf8_lossy(&fs::read(file.unwrap().path()).unwrap()).contains("secret"));
    }
}

/// #716 gate: a child process that the app, or any of its threads, starts holds a copy of the
/// lock's descriptor until it runs its program, and an `flock` lasts until every copy closes. So
/// the process keeps its lock until it exits, and a closed store opens again at once (2,000 times
/// here, with a thread starting processes; before, about one in six failed).
#[test]
fn a_closed_store_opens_again_at_once_while_the_app_starts_processes() {
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let spawner = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let _ = Command::new("/usr/bin/true").output();
            }
        })
    };
    let dir = folder("reopen");
    let blocked = (0..2000).filter(|_| DiskStore::open(&dir).map(drop).is_err()).count();
    stop.store(true, Ordering::SeqCst);
    spawner.join().unwrap();
    assert_eq!(blocked, 0);
    // While it is open, it stays locked in this process too.
    let store = DiskStore::open(&dir).unwrap();
    assert_eq!(DiskStore::open(&dir).unwrap_err().kind(), ErrorKind::WouldBlock);
    drop(store);
}

/// #716 review: a directory deleted and made again at the same path gets a lock of its own, not the
/// one this process kept for the deleted directory's lock file.
#[test]
fn a_directory_made_again_gets_a_new_lock() {
    let dir = folder("again");
    drop(DiskStore::open(&dir).unwrap());
    fs::remove_dir_all(&dir).unwrap();
    let _store = DiskStore::open(&dir).unwrap();
    let lock = fs::OpenOptions::new().write(true).open(dir.join("lock")).unwrap();
    assert!(matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)), "the new lock file is locked");
}
