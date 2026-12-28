//! The outbox with a real server on this computer and real folders.
use ruwel_app_core::{outbox::{AddError, Config, Item, Outbox, State}, upload::{UploadError, UploadId, Uploader}};
use std::{fs, path::PathBuf, process::{self, Command}, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering::SeqCst}}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use upload_server::{Does, start};

#[allow(dead_code)]
mod upload_server;

const LATER: Does = Does::Say("HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n");
const NO: Does = Does::Say("HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n");
const SHORT: Duration = Duration::from_millis(20);
const LONG: Duration = Duration::from_secs(1000);

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-outbox-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn config(&self, address: &str) -> Config { Config::new(&self.0, Uploader::new(address).unwrap()).waits(SHORT, SHORT) }
    fn open(&self, address: &str) -> Outbox { Outbox::open(self.config(address), || {}).unwrap() }
    /// The starts of the names of the files, in order.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap().split('-').next().unwrap().to_owned()).collect();
        // The outbox locks this while it adds a file.
        names.retain(|name| name != "lock");
        names.sort();
        names
    }
    /// A file that a run left some days ago.
    fn leave(&self, start: &str, days: u64) -> UploadId {
        let id = UploadId::random().unwrap();
        let millis = (SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)).duration_since(UNIX_EPOCH).unwrap().as_millis();
        fs::create_dir_all(&self.0).unwrap();
        fs::write(self.0.join(format!("{start}-{millis:013}-{}", id.as_str())), "old").unwrap();
        id
    }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[track_caller]
fn wait(what: &str, there: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !there() { assert!(Instant::now() < end, "no {what}"); thread::sleep(Duration::from_millis(5)) }
}
fn is_sent(item: Option<Item>) -> bool { matches!(item, Some(Item { state: State::Sent(_), .. })) }
fn states(outbox: &Outbox) -> Vec<State> { outbox.items().into_iter().map(|item| item.state).collect() }

#[test]
fn a_file_goes_to_the_server_and_leaves_the_folder() {
    let (folder, server) = (Folder::new("sent"), start([]));
    let changes = Arc::new(AtomicU32::new(0));
    let counted = changes.clone();
    let outbox = Outbox::open(folder.config(&server.address), move || { counted.fetch_add(1, SeqCst); }).unwrap();
    let id = outbox.add(b"a report").unwrap();
    wait("receipt", || is_sent(outbox.item(&id)));
    let Some(Item { bytes: 8, state: State::Sent(receipt), .. }) = outbox.item(&id) else { panic!() };
    assert_eq!(receipt.reference, Some(format!("NOTES-{}", &id.as_str()[..4])));
    assert_eq!(server.seen.lock().unwrap().files[id.as_str()], b"a report");
    assert_eq!(folder.names(), Vec::<String>::new());
    wait("two changes", || changes.load(SeqCst) >= 2);
    assert_eq!(outbox.read(&id).unwrap_err().kind(), std::io::ErrorKind::NotFound);
}

/// All that the app can see on the way. The server is never said to have a file that it doesn't have.
#[test]
fn a_file_that_fails_is_queued_with_the_reason_and_goes_later() {
    let (folder, server) = (Folder::new("later"), start([LATER, Does::KeepAndHangUp]));
    let outbox = Arc::new(Mutex::new(None::<Outbox>));
    let seen = Arc::<Mutex<Vec<State>>>::default();
    let look = { let (outbox, seen) = (outbox.clone(), seen.clone()); move || if let Some(outbox) = &*outbox.lock().unwrap() {
        let mut seen = seen.lock().unwrap();
        for state in states(outbox) { if seen.last() != Some(&state) && !matches!(state, State::Sending(_)) { seen.push(state) } }
    } };
    *outbox.lock().unwrap() = Some(Outbox::open(folder.config(&server.address), look).unwrap());
    let id = outbox.lock().unwrap().as_ref().unwrap().add(b"a report").unwrap();
    wait("receipt", || is_sent(outbox.lock().unwrap().as_ref().unwrap().item(&id)));
    wait("third change", || seen.lock().unwrap().len() >= 3);
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[0], State::Queued(Some("the server answered with status 503".to_owned())), "{seen:?}");
    assert!(matches!(&seen[1], State::Queued(Some(_))) && matches!(&seen[2], State::Sent(_)) && seen.len() == 3, "{seen:?}");
    let got = server.seen.lock().unwrap();
    assert_eq!((got.requests.len(), got.files.len()), (3, 1), "the answer of the second try was lost, and the third one makes no second report");
    let outbox = outbox.lock().unwrap().take();
    drop(outbox);
}

#[test]
fn a_restart_sends_what_is_left() {
    let folder = Folder::new("restart");
    let first = Outbox::open(folder.config(&start([LATER]).address).waits(LONG, LONG), || {}).unwrap();
    let id = first.add(b"a report").unwrap();
    wait("first try", || first.item(&id).unwrap().state == State::Queued(Some("the server answered with status 503".to_owned())));
    let before = first.item(&id).unwrap();
    drop(first);
    assert_eq!(folder.names(), ["queued"]);
    let server = start([]);
    let second = folder.open(&server.address);
    wait("receipt", || is_sent(second.item(&id)));
    assert_eq!(second.item(&id).unwrap().added, before.added);
    assert_eq!(server.seen.lock().unwrap().files[id.as_str()], b"a report");
}

#[test]
fn a_stop_in_the_middle_of_an_upload_is_quick_and_keeps_the_file() {
    let (folder, server) = (Folder::new("stop"), start([Does::StallAfter(5)]));
    let outbox = folder.open(&server.address);
    outbox.add(b"a report").unwrap();
    wait("progress", || states(&outbox) == [State::Sending(8)]);
    let start_time = Instant::now();
    drop(outbox);
    assert!(start_time.elapsed() < Duration::from_secs(1));
    assert_eq!(folder.names(), ["queued"]);
}

#[test]
fn a_refused_file_stays_for_the_user_and_is_not_sent_again() {
    let (folder, server) = (Folder::new("refused"), start([NO]));
    let outbox = folder.open(&server.address);
    let id = outbox.add(b"a report").unwrap();
    wait("refusal", || outbox.item(&id).unwrap().state == State::Failed(Some(UploadError::Refused(403))));
    assert_eq!((folder.names(), outbox.read(&id).unwrap()), (vec!["failed".to_owned()], b"a report".to_vec()));
    drop(outbox);
    let outbox = folder.open(&server.address);
    outbox.try_now();
    thread::sleep(5 * SHORT);
    assert_eq!((states(&outbox), outbox.read(&id).unwrap()), (vec![State::Failed(None)], b"a report".to_vec()));
    assert_eq!(server.seen.lock().unwrap().requests.len(), 1);
    outbox.remove(&id);
    assert_eq!((outbox.items(), folder.names()), (vec![], vec![]));
}

#[test]
fn a_file_that_is_removed_in_the_middle_of_its_upload_is_gone() {
    let (folder, server) = (Folder::new("remove"), start([Does::StallAfter(5)]));
    let outbox = folder.open(&server.address);
    let (id, next) = (outbox.add(b"a report").unwrap(), outbox.add(b"another").unwrap());
    wait("progress", || outbox.item(&id).unwrap().state == State::Sending(8));
    outbox.remove(&id);
    assert_eq!((outbox.item(&id), folder.names()), (None, vec!["queued".to_owned()]));
    wait("next file", || is_sent(outbox.item(&next)));
    assert_eq!(server.seen.lock().unwrap().requests.len(), 2);
}

/// The first file fails each time, and the second one still goes.
#[test]
fn a_file_that_always_fails_holds_back_no_other() {
    let (folder, server) = (Folder::new("fair"), start([LATER, Does::Keep, LATER, LATER]));
    let outbox = Outbox::open(folder.config(&server.address).waits(Duration::from_millis(300), LONG), || {}).unwrap();
    let first = outbox.add(b"first").unwrap();
    wait("first try", || matches!(outbox.item(&first).unwrap().state, State::Queued(Some(_))));
    let second = outbox.add(b"second").unwrap();
    wait("second file", || is_sent(outbox.item(&second)));
    assert!(!is_sent(outbox.item(&first)));
}

#[test]
fn the_waits_double_and_a_click_ends_one() {
    let (folder, server) = (Folder::new("waits"), start([LATER; 5]));
    let first = Duration::from_millis(100);
    let outbox = Outbox::open(folder.config(&server.address).waits(first, LONG), || {}).unwrap();
    let requests = || server.seen.lock().unwrap().requests.len();
    let start_time = Instant::now();
    outbox.add(b"a report").unwrap();
    wait("fourth try", || requests() == 4);
    assert!(start_time.elapsed() >= 7 * first, "100, 200 and 400 ms");
    // The next wait is 800 ms.
    wait("end of the fourth try", || matches!(states(&outbox)[0], State::Queued(_)));
    let click = Instant::now();
    outbox.try_now();
    wait("fifth try", || requests() == 5);
    assert!(click.elapsed() < 4 * first, "{:?}", click.elapsed());
}

#[test]
fn a_wait_of_the_server_counts_also_after_a_click() {
    let (folder, server) = (Folder::new("server"), start([Does::Say("HTTP/1.1 429 Slow\r\nRetry-After: 1\r\nContent-Length: 0\r\n\r\n")]));
    let outbox = folder.open(&server.address);
    let id = outbox.add(b"a report").unwrap();
    wait("first try", || matches!(outbox.item(&id).unwrap().state, State::Queued(Some(_))));
    let start_time = Instant::now();
    outbox.try_now();
    wait("receipt", || is_sent(outbox.item(&id)));
    assert!(start_time.elapsed() > Duration::from_millis(900), "{:?}", start_time.elapsed());
}

#[test]
fn a_full_outbox_takes_no_more() {
    let (folder, server) = (Folder::new("full"), start([LATER; 9]));
    let outbox = Outbox::open(folder.config(&server.address).waits(LONG, LONG).limits(2, 10), || {}).unwrap();
    outbox.add(b"12345").unwrap();
    assert!(matches!(outbox.add(b"123456"), Err(AddError::Full)), "11 bytes");
    let second = outbox.add(b"12345").unwrap();
    assert!(matches!(outbox.add(b""), Err(AddError::Full)), "3 files");
    assert_eq!(folder.names(), ["queued", "queued"]);
    outbox.remove(&second);
    assert!(outbox.add(b"1").is_ok());
}

/// As in two processes: each outbox knows only its own files.
#[test]
fn two_outboxes_share_the_limit_of_their_folder() {
    let (folder, server) = (Folder::new("shared"), start([LATER; 9]));
    let open = || Outbox::open(folder.config(&server.address).waits(LONG, LONG).limits(3, 1 << 30), || {}).unwrap();
    let (one, two) = (open(), open());
    let file = vec![0; 1 << 20];
    let added = thread::scope(|scope| {
        let all: Vec<_> = [&one, &two].into_iter().cycle().take(16).map(|outbox| { let file = &file; scope.spawn(move || outbox.add(file).is_ok()) }).collect();
        all.into_iter().map(|one| one.join().unwrap()).filter(|added| *added).count()
    });
    assert_eq!((added, folder.names().len(), one.items().len() + two.items().len()), (3, 3, 3));
}

/// Two processes that count at the same moment would both find room.
#[test]
fn an_add_waits_for_the_one_of_another_process() {
    let (folder, server) = (Folder::new("turn"), start([]));
    let outbox = folder.open(&server.address);
    let other = fs::File::create(folder.0.join("lock")).unwrap();
    other.lock().unwrap();
    thread::scope(|scope| {
        let add = scope.spawn(|| outbox.add(b"a report").is_ok());
        thread::sleep(10 * SHORT);
        assert!(!add.is_finished());
        other.unlock().unwrap();
        assert!(add.join().unwrap());
    });
}

/// An `add` makes its file and then locks it. Another outbox must not take the file for one that a crash left (#968).
#[test]
fn a_file_that_an_add_writes_now_stays() {
    let (folder, server) = (Folder::new("adding"), start([]));
    folder.leave("unfinished", 0);
    let adding = fs::File::create(folder.0.join("lock")).unwrap();
    adding.lock().unwrap();
    let _outbox = folder.open(&server.address);
    thread::sleep(10 * SHORT);
    assert_eq!(folder.names(), ["unfinished"]);
    adding.unlock().unwrap();
    wait("end of the file", || folder.names().is_empty());
}

/// Each thread writes its file while the others count.
#[test]
fn many_threads_do_not_get_past_the_limit() {
    let (folder, server) = (Folder::new("threads"), start([LATER; 9]));
    let outbox = Outbox::open(folder.config(&server.address).waits(LONG, LONG).limits(3, 1 << 30), || {}).unwrap();
    let file = vec![0; 1 << 20];
    let added = thread::scope(|scope| {
        let all: Vec<_> = (0..16).map(|_| scope.spawn(|| outbox.add(&file).is_ok())).collect();
        all.into_iter().map(|one| one.join().unwrap()).filter(|added| *added).count()
    });
    assert_eq!((added, folder.names().len(), outbox.items().len()), (3, 3, 3));
}

#[test]
fn a_file_that_can_not_be_kept_is_an_error_and_takes_no_place() {
    let folder = Folder::new("disk");
    let outbox = Outbox::open(folder.config(&start([]).address).limits(1, 10), || {}).unwrap();
    fs::remove_dir_all(&folder.0).unwrap();
    assert!(matches!(outbox.add(b"a report"), Err(AddError::Io(_))));
    fs::create_dir_all(&folder.0).unwrap();
    assert!(outbox.add(b"a report").is_ok());
}

#[test]
fn an_old_file_fails_first_and_goes_later() {
    let (folder, server) = (Folder::new("old"), start([]));
    let (new, old) = (folder.leave("queued", 29), folder.leave("queued", 31));
    let (failed, _) = (folder.leave("failed", 59), folder.leave("failed", 61));
    folder.leave("unfinished", 0);
    for other in ["notes.txt", "queued-1-x", "queued-0000000000000-../../x".replace('/', "_").as_str()] { fs::write(folder.0.join(other), "").unwrap(); }
    let outbox = folder.open(&server.address);
    wait("receipt", || is_sent(outbox.item(&new)));
    assert_eq!(outbox.items().iter().map(|item| &item.id).collect::<Vec<_>>(), [&failed, &old, &new]);
    assert_eq!((outbox.item(&old).unwrap().state, server.seen.lock().unwrap().requests.len()), (State::Failed(None), 1));
    assert_eq!(folder.names(), ["failed", "failed", "notes.txt", "queued", "queued"], "it leaves what it doesn't know");
}

/// The app runs for longer than a file may stay.
#[test]
fn a_file_gets_old_while_the_app_runs() {
    let (folder, server) = (Folder::new("aging"), start([NO].into_iter().chain([LATER; 200])));
    // The state after the last try stays for the same time again. One slow upload must not hide it.
    let outbox = Outbox::open(folder.config(&server.address).max_age(Duration::from_millis(1500)), || {}).unwrap();
    let refused = outbox.add(b"refused").unwrap();
    wait("refusal", || matches!(outbox.item(&refused).unwrap().state, State::Failed(Some(_))));
    let waits = outbox.add(b"a report").unwrap();
    wait("end of the tries", || outbox.item(&waits).is_some_and(|item| item.state == State::Failed(None)));
    wait("end of both files", || outbox.items().is_empty());
    assert_eq!(folder.names(), Vec::<String>::new());
}

/// Not a test: the second process of the next one. It has a file that it can't send, until the test ends it.
#[test]
fn child() {
    let Some(dir) = std::env::var_os("CHILD_DIR") else { return };
    let outbox = Outbox::open(Config::new(&dir, Uploader::new(&std::env::var("CHILD_ADDRESS").unwrap()).unwrap()), || {}).unwrap();
    outbox.add(b"of the child").unwrap();
    wait("first try", || matches!(states(&outbox)[..], [State::Queued(Some(_))]));
    fs::write(PathBuf::from(dir).join("ready"), "").unwrap();
    thread::sleep(LONG);
}

#[test]
fn a_file_belongs_to_one_process_until_that_ends() {
    let (folder, busy, server) = (Folder::new("processes"), start([LATER]), start([]));
    /// It ends with the test, also after a failure. `cargo test` would wait for its output.
    struct Child(process::Child);
    impl Child { fn end(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    impl Drop for Child { fn drop(&mut self) { self.end() } }
    let mut child = Child(Command::new(std::env::current_exe().unwrap()).args(["--exact", "child"]).env("CHILD_DIR", &folder.0).env("CHILD_ADDRESS", &busy.address).spawn().unwrap());
    wait("child", || folder.0.join("ready").exists());
    let outbox = folder.open(&server.address);
    let own = outbox.add(b"own").unwrap();
    wait("receipt", || is_sent(outbox.item(&own)));
    thread::sleep(10 * SHORT);
    assert_eq!(outbox.items().len(), 1);
    // As after a crash.
    child.end();
    wait("file of the child", || states(&outbox).iter().filter(|state| matches!(state, State::Sent(_))).count() == 2);
    assert!(server.seen.lock().unwrap().files.values().any(|file| file == b"of the child"));
}

#[cfg(unix)]
#[test]
fn only_this_user_can_read_the_files() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("mode");
    let outbox = Outbox::open(folder.config(&start([LATER]).address).waits(LONG, LONG), || {}).unwrap();
    outbox.add(b"a report").unwrap();
    let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let files: Vec<_> = fs::read_dir(&folder.0).unwrap().map(|file| mode(file.unwrap().path())).collect();
    assert_eq!((mode(folder.0.clone()), files), (0o700, vec![0o600; 2]));
}
