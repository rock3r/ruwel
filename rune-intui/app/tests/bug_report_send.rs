//! Sends bug reports from the dialog to a server on this computer. The dialog, the outbox, the uploader and the server are the real
//! ones. The server holds an upload until the test lets it go on, so the test can look at each state for as long as it needs.
use rune::{CloseResponse, Cx, El, FileDialogKind, LiveRegion, col, el};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded, theme::{AppTexts, BugReportErrorTexts, BugReportTexts, Texts}};
use ruwel_app::bug_report::{self, BugReport, bug_report_dialog, may_close, unsent_banner};
use ruwel_app_core::{outbox::{Config, Item, Outbox, State}, redact::Redactor, report::Source, upload::{UploadId, Uploader}};
use ruwel_test::{TestWindow, Ui};
use std::{fs::{self, File}, io::{Cursor, Read}, path::PathBuf, sync::{Arc, Condvar, Mutex}, time::Duration};
use upload_server::{Does, Server, start};

#[allow(dead_code)]
#[path = "../../app-core/tests/upload_server/mod.rs"]
mod upload_server;

const LATER: &str = "HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n";
const NO: &str = "HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n";
/// The outbox never tries again by itself in this time.
const NEVER: Duration = Duration::from_secs(100_000);
/// For a test that hangs. A good run never gets here.
const LIMIT: Duration = Duration::from_secs(60);
const LARGE: (f32, f32) = (900.0, 700.0);
const REFUSED: &str = "The report is not sent: the server refused the upload, with status 403. You can save it.";
const WAITS: &str = "The server answered with status 503. The app will try again by itself.";
const CONFIRMS: &str = "Waiting for 127.0.0.1 to confirm the report.";

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport, clicks: u32, texts: AppTexts }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// The banner comes above a part of the app that takes clicks everywhere.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light().with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    col().w_full().h_full()
        .children(unsent_banner(s, &t, &s.icons, cx.env().scale, |s| &s.report, |s| &mut s.report))
        .child(el().key("notes").role("button").label("Notes").w_full().grow(1.0).on_press(|s: &mut App| s.clicks += 1))
        .child(button(s, &t, "open", "Report a Bug", ButtonKind::Outlined, true, |s: &mut App| bug_report::open(s, |s| &mut s.report)))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
}

/// Rings when the background work has something for the window.
#[derive(Default)]
struct Bell { rung: Mutex<u64>, changed: Condvar }
impl Bell { fn ring(&self) { *self.rung.lock().unwrap() += 1; self.changed.notify_all() } }

/// The folder of a test, which goes when it ends. The outbox is in it.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-bug-report-send-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn outbox(&self) -> PathBuf { self.0.join("outbox") }
    /// The starts of the names of the files in the outbox, in order.
    fn kept(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.outbox()).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).filter(|name| name != "lock").collect();
        names.sort();
        names.iter().map(|name| name.split('-').next().unwrap().to_owned()).collect()
    }
    /// One run of the app.
    fn run(&self, server: &Server) -> Run { self.run_with(server, LARGE, |config| config) }
    fn run_with(&self, server: &Server, size: (f32, f32), change: impl FnOnce(Config) -> Config) -> Run {
        let bell = Arc::<Bell>::default();
        let config = change(Config::new(self.outbox(), Uploader::new(&server.address).unwrap()).waits(NEVER, NEVER));
        let ring = { let bell = bell.clone(); move || bell.ring() };
        let outbox = Arc::new(Outbox::open(config, ring.clone()).unwrap());
        let mut report = BugReport::new("Notes", || vec![Source::new("app.log", || Ok("one\ntwo\n"))]).redactor(Redactor::none());
        report.set_waker(ring);
        report.set_outbox(outbox.clone());
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        let mut ui = TestWindow::new(size.0, size.1).open_with(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), report, clicks: 0, texts: AppTexts::ENGLISH }, view, |mut rt| {
            rt.poll = Some(|s, _, tx| s.report.poll(tx, &s.texts));
            rt
        });
        // The bar of an upload.
        ui.allow_endless_motion(true);
        let seen = server.seen.clone();
        Run { ui, outbox, bell, requests: Box::new(move || seen.lock().unwrap().requests.len()) }
    }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

struct Run { ui: Ui<App>, outbox: Arc<Outbox>, bell: Arc<Bell>, requests: Box<dyn Fn() -> usize> }

impl Run {
    /// Draws a frame each time that the background work wakes the app, until this is true.
    #[track_caller]
    fn wait_for_frame(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        loop {
            let before = *self.bell.rung.lock().unwrap();
            self.ui.rt.frame(1.0 / 60.0);
            if there(self) { return }
            let (rung, wait) = self.bell.changed.wait_timeout_while(self.bell.rung.lock().unwrap(), LIMIT, |rung| *rung == before).unwrap();
            if wait.timed_out() {
                drop(rung);
                self.gave_up(what, there);
            }
        }
    }
    /// Says whether the upload is stuck, or only the dialog (#1155).
    #[track_caller]
    fn gave_up(&mut self, what: &str, there: impl Fn(&Self) -> bool) -> ! {
        let texts = self.texts();
        let late = (1..=30).find(|_| { self.ui.rt.frame(1.0 / 60.0); there(self) });
        panic!("no {what} after {LIMIT:?}: {texts:?}\nframes until it came without a wake: {late:?}\noutbox: {:?}\nrequests: {}", self.outbox.items(), (self.requests)());
    }
    #[track_caller]
    fn wait(&mut self, what: &str, there: impl Fn(&Self) -> bool) { self.wait_for_frame(what, there); self.ui.settle() }
    #[track_caller]
    fn wait_for(&mut self, text: &str) { self.wait(text, |run| run.says(text)) }

    fn texts(&self) -> Vec<String> { self.ui.texts() }
    fn says(&self, text: &str) -> bool { self.texts().iter().any(|shown| shown.contains(text)) }
    fn said(&mut self) -> Vec<(String, LiveRegion)> { self.ui.rt.take_announcements() }
    #[track_caller]
    fn heard(&mut self, text: &str, how: LiveRegion) { let said = self.said(); assert!(said.contains(&(text.to_owned(), how)), "no {text:?} in {said:?}") }
    fn focused(&self) -> String { self.ui.focused().unwrap_or_default() }
    fn has_banner(&self) -> bool { self.ui.has("bug_report.unsent") }
    fn unsaved(&self) -> bool { self.ui.rt.state.report.has_unsaved_input() }
    fn is_open(&self) -> bool { self.ui.rt.state.report.is_open() }

    /// Writes a report, and goes to the preview.
    #[track_caller]
    fn write(&mut self) {
        self.ui.click("open");
        self.ui.type_text("It stops.");
        self.preview();
    }
    #[track_caller]
    fn preview(&mut self) { self.ui.click("bug_report.next"); self.wait("preview", |run| run.ui.has("bug_report.files")) }
    #[track_caller]
    fn send(&mut self) { self.ui.click("bug_report.send") }
    #[track_caller]
    fn may_close(&mut self) -> CloseResponse {
        let mut answer = None;
        self.ui.update(|s, tx| answer = Some(may_close(s, tx, |s| &mut s.report)));
        answer.unwrap()
    }
    /// Answers the save dialog that is open.
    #[track_caller]
    fn save_as(&mut self, path: PathBuf) { self.ui.rt.resolve_file_dialog(Some(path)).unwrap(); self.ui.settle() }
    fn asks_where(&self) -> bool { self.ui.rt.file_dialog().is_some_and(|(kind, _)| kind == FileDialogKind::Save) }
    /// Whether the outbox gave up this report.
    fn failed(&self, id: &UploadId) -> bool { matches!(self.outbox.item(id), Some(Item { state: State::Failed(_), .. })) }
}

fn requests(server: &Server) -> usize { server.seen.lock().unwrap().requests.len() }

#[test]
fn a_report_goes_out_after_the_preview_and_comes_back_with_its_reference() {
    let (folder, server) = (Folder::new("sent"), start([]));
    let mut app = folder.run(&server);
    app.ui.click("open");
    assert!(app.says("Nothing is sent before you see all of it"), "{:?}", app.texts());
    app.ui.type_text("It stops.");
    app.ui.settle();
    app.preview();
    assert!(app.says("Send gives them to 127.0.0.1."), "{:?}", app.texts());
    assert_eq!((requests(&server), app.outbox.items()), (0, vec![]));

    app.ui.press("enter");
    app.wait_for("The report is sent to 127.0.0.1.");
    let (id, zip) = { let seen = server.seen.lock().unwrap(); assert_eq!((seen.requests.len(), seen.files.len()), (1, 1)); seen.files.clone().into_iter().next().unwrap() };
    let reference = format!("NOTES-{}", &id[..4]);
    assert!(app.says(&format!("The report is sent to 127.0.0.1. Its reference is {reference}.")), "{:?}", app.texts());
    app.heard("The report is sent.", LiveRegion::Polite);
    assert_eq!(app.focused(), "bug_report.cancel");
    let mut description = String::new();
    zip::ZipArchive::new(Cursor::new(zip)).unwrap().by_name("description.txt").unwrap().read_to_string(&mut description).unwrap();
    assert_eq!(description, "It stops.");

    app.ui.click("bug_report.copy");
    assert_eq!(app.ui.clipboard(), Some(reference));
    assert!(!app.unsaved());
    app.ui.press("escape");
    assert_eq!((app.is_open(), app.outbox.items(), folder.kept()), (false, vec![], vec![]));
}

#[test]
fn the_dialog_says_how_much_is_out_and_when_only_the_answer_is_missing() {
    let (folder, server) = (Folder::new("progress"), start([Does::Hold(1_100_000)]));
    // The zip has the same size, because the same bytes come again only after more than the 32 KB that it looks back. The buffers of
    // the system have no room for all of it.
    let mut x = 1_u64;
    let random: Vec<u8> = (0..5000).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).collect();
    let bytes = random.repeat(9_500_000 / random.len());
    let file = folder.0.join("video.bin");
    fs::write(&file, bytes).unwrap();
    let mut app = folder.run(&server);
    app.ui.click("open");
    app.ui.drop_files("bug_report", [file]);
    app.preview();
    app.send();
    app.wait("progress", |app| app.texts().iter().any(|text| text.starts_with("Sending the report to 127.0.0.1: ") && text.ends_with(" MB of 9.5 MB.")));
    server.go();
    app.wait_for(CONFIRMS);
    assert!(!app.says("is sent"), "{:?}", app.texts());
    server.go();
    app.wait_for("The report is sent to 127.0.0.1.");
    assert!(!app.says(CONFIRMS));
}

#[test]
fn a_report_that_waits_can_go_now_and_the_next_run_sends_it() {
    let (folder, server) = (Folder::new("waits"), start([Does::Say(LATER), Does::HoldAndSay(LATER)]));
    let mut app = folder.run(&server);
    app.write();
    app.send();
    for tries in [1, 2] {
        app.wait_for(WAITS);
        assert!(app.says("Report Not Sent Yet") && !app.says("is sent"), "{:?}", app.texts());
        app.heard("The report is not sent yet. The app will try again.", LiveRegion::Polite);
        assert_eq!(requests(&server), tries);
        if tries == 1 {
            // The outbox itself would wait for a day.
            app.ui.click("bug_report.try");
            app.wait_for(CONFIRMS);
            assert_eq!((app.focused(), app.says(WAITS)), ("bug_report.cancel".to_owned(), false));
            server.go();
        }
    }
    app.ui.press("escape");
    assert_eq!((app.is_open(), app.says("Discard the report?"), folder.kept()), (false, false, vec!["queued".to_owned()]));
    drop(app);

    let server = start([]);
    let mut app = folder.run(&server);
    app.wait("receipt", |app| matches!(&app.outbox.items()[..], [Item { state: State::Sent(_), .. }]));
    assert_eq!((app.has_banner(), server.seen.lock().unwrap().files.len(), folder.kept()), (false, 1, vec![]));
}

#[test]
fn a_refused_report_goes_back_to_the_preview_and_is_not_lost() {
    let (folder, server) = (Folder::new("refused"), start([Does::Say(NO)]));
    let mut app = folder.run(&server);
    app.write();
    app.send();
    app.wait_for(REFUSED);
    // The dialog tells about it, so the banner says nothing.
    let said = app.said();
    assert!(said.contains(&(REFUSED.to_owned(), LiveRegion::Assertive)) && !said.iter().any(|(text, _)| text == "A bug report could not be sent."), "{said:?}");
    assert_eq!((app.ui.has("bug_report.files"), app.focused(), folder.kept(), app.has_banner()), (true, "bug_report.save".to_owned(), vec![], false));
    app.ui.press("escape");
    assert!(app.says("Discard the report?"), "{:?}", app.texts());
    app.ui.click("bug_report.keep");
    app.send();
    app.wait_for("The report is sent to 127.0.0.1.");
}

#[test]
fn a_full_outbox_says_so_and_the_report_is_not_lost() {
    let (folder, server) = (Folder::new("full"), start([]));
    let mut app = folder.run_with(&server, LARGE, |config| config.limits(0, 0));
    app.write();
    app.send();
    app.wait_for("The report is not sent: too much waits to be sent. You can save it.");
    assert!(app.unsaved());
    assert_eq!((requests(&server), folder.kept()), (0, vec![]));
}

#[test]
fn a_stopped_upload_leaves_the_outbox_and_can_be_sent_again() {
    let (folder, server) = (Folder::new("stopped"), start([Does::Hold(0)]));
    let mut app = folder.run(&server);
    app.write();
    app.send();
    app.wait_for(CONFIRMS);
    app.ui.click("bug_report.stop");
    assert!(app.says("You stopped the report. The server can have it all the same."), "{:?}", app.texts());
    assert_eq!((folder.kept(), app.unsaved()), (vec![], true));
    app.send();
    app.wait_for("The report is sent to 127.0.0.1.");
}

#[test]
fn the_window_closes_during_an_upload_but_not_before_the_report_is_on_the_disk() {
    let (folder, server) = (Folder::new("close"), start([Does::Hold(0)]));
    let mut app = folder.run(&server);
    app.write();
    assert_eq!(app.may_close(), CloseResponse::Defer);
    assert!(app.says("Discard the report?"), "{:?}", app.texts());
    app.ui.click("bug_report.keep");
    // Another app adds a file at this moment, so the outbox can't write yet.
    let lock = File::options().write(true).create(true).truncate(false).open(folder.outbox().join("lock")).unwrap();
    lock.lock().unwrap();
    app.send();
    assert_eq!((app.may_close(), folder.kept()), (CloseResponse::Defer, vec![]));
    drop(lock);
    app.wait_for(CONFIRMS);
    assert_eq!((app.may_close(), folder.kept()), (CloseResponse::Close, vec!["queued".to_owned()]));
}

#[test]
fn the_banner_takes_clicks_from_its_first_frame() {
    let (folder, server) = (Folder::new("first-frame"), start([Does::HoldAndSay(NO)]));
    let mut app = folder.run(&server);
    app.outbox.add(b"a report").unwrap();
    app.ui.settle();
    let [left, top, width, height] = app.ui.get("notes").bounds;
    server.go();
    app.wait_for_frame("banner", Run::has_banner);
    let (x, y) = app.ui.rt.find("bug_report.unsent.save").unwrap();
    assert!(x > left && x < left + width && y > top && y < top + height, "the link is where the notes were");
    app.ui.rt.pointer_move(x, y);
    app.ui.rt.pointer_down(x, y);
    app.ui.rt.pointer_up(x, y);
    app.ui.settle();
    assert_eq!((app.asks_where(), app.ui.rt.state.clicks), (true, 0));
}

/// The older report is tried first, and has to wait. So the newer one fails before it.
#[test]
fn a_save_takes_the_report_that_the_banner_showed() {
    let (folder, server) = (Folder::new("two"), start([Does::HoldAndSay(LATER), Does::Say(NO), Does::HoldAndSay(NO)]));
    let mut app = folder.run_with(&server, LARGE, |config| config.waits(Duration::from_millis(1), NEVER));
    let older = app.outbox.add(b"the older report").unwrap();
    // Two reports of the same millisecond have no order.
    let added = app.outbox.item(&older).unwrap().added;
    while added.elapsed().unwrap_or_default() < Duration::from_millis(2) { std::thread::yield_now() }
    let newer = app.outbox.add(b"the newer report").unwrap();
    server.go();
    app.wait("banner", Run::has_banner);
    assert!(app.failed(&newer) && !app.failed(&older));
    app.ui.click("bug_report.unsent.save");
    assert!(app.asks_where());
    server.go();
    app.wait("second failure", |app| app.failed(&older));

    let file = folder.0.join("mine.zip");
    app.save_as(file.clone());
    app.wait("save", |app| app.outbox.item(&newer).is_none());
    assert_eq!((fs::read(&file).unwrap(), folder.kept(), app.has_banner()), (b"the newer report".to_vec(), vec!["failed".to_owned()], true));
    app.ui.click("bug_report.unsent.delete");
    assert_eq!((app.outbox.item(&older), app.has_banner()), (None, false), "the banner showed the older one");
}

#[test]
fn a_report_that_the_next_run_can_not_send_gets_a_banner() {
    let folder = Folder::new("later");
    let mut app = folder.run(&start([Does::Say(LATER)]));
    app.write();
    app.send();
    app.wait_for(WAITS);
    drop(app);
    let mut app = folder.run(&start([Does::Say(NO)]));
    app.wait("banner", Run::has_banner);
    assert!(app.says("A bug report could not be sent. The server refused the upload, with status 403."), "{:?}", app.texts());
    app.heard("A bug report could not be sent.", LiveRegion::Polite);
    assert_eq!(folder.kept(), ["failed"]);
}

/// A run of the app with a banner for this report, which the server refused.
fn refused(folder: &Folder, report: &[u8]) -> Run {
    let mut app = folder.run(&start([Does::Say(NO)]));
    app.outbox.add(report).unwrap();
    app.wait("banner", Run::has_banner);
    app
}

#[test]
fn the_banner_saves_the_report_and_keeps_it_when_that_fails() {
    let folder = Folder::new("save");
    let mut app = refused(&folder, b"a report");
    let mine = folder.0.join("mine.zip");
    fs::write(&mine, "of the user").unwrap();
    // The save dialog did not ask about `mine.zip` when the user wrote `mine`.
    for (name, why) in [("no such folder/mine.zip", "The report is not saved:"), ("mine", "there is a file already with the name mine.zip")] {
        app.ui.click("bug_report.unsent.save");
        app.save_as(folder.0.join(name));
        app.wait_for(why);
        assert!(app.says("The report is not saved:") && app.has_banner(), "{:?}", app.texts());
        assert_eq!((folder.kept(), fs::read(&mine).unwrap()), (vec!["failed".to_owned()], b"of the user".to_vec()));
    }
    app.ui.click("bug_report.unsent.save");
    app.save_as(mine.clone());
    app.wait("end of the banner", |app| !app.has_banner());
    assert_eq!((fs::read(&mine).unwrap(), app.outbox.items(), folder.kept()), (b"a report".to_vec(), vec![], vec![]));
}

#[test]
fn delete_in_the_banner_removes_the_report() {
    let folder = Folder::new("delete");
    let mut app = refused(&folder, b"a report");
    assert_eq!(folder.kept(), ["failed"]);
    app.ui.click("bug_report.unsent.delete");
    assert_eq!((app.has_banner(), app.outbox.items(), folder.kept()), (false, vec![], vec![]));
}

/// The window checks the layout after each step too.
#[test]
fn all_steps_fit_in_a_small_window() {
    let (folder, server) = (Folder::new("small"), start([Does::Say(NO), Does::Say(LATER)]));
    let mut app = folder.run_with(&server, (420.0, 480.0), |config| config);
    #[track_caller]
    fn fits(app: &Run, parts: &[&str]) {
        let [left, top, width, height] = app.ui.get("bug_report").bounds;
        for part in parts {
            let [x, y, w, h] = app.ui.get(*part).bounds;
            assert!(w > 0.0 && h > 0.0 && x >= left && y >= top && x + w <= left + width && y + h <= top + height, "{part} at {:?} is not in {:?}", [x, y, w, h], [left, top, width, height]);
        }
    }
    app.write();
    let buttons = ["bug_report.back", "bug_report.cancel", "bug_report.save", "bug_report.send"];
    fits(&app, &buttons);
    fits(&app, &["bug_report.note"]);
    app.send();
    app.wait_for(REFUSED);
    fits(&app, &buttons);
    fits(&app, &["bug_report.problem"]);
    app.send();
    app.wait_for(WAITS);
    fits(&app, &["bug_report.outcome", "bug_report.stop", "bug_report.try", "bug_report.cancel"]);
    app.ui.click("bug_report.try");
    app.wait_for("The report is sent to 127.0.0.1.");
    fits(&app, &["bug_report.outcome", "bug_report.copy", "bug_report.cancel"]);
}

/// "Close" is the default button while the report goes out, and "Cancel" isn't after the server refused it.
#[test]
fn a_button_that_becomes_another_one_does_not_fade() {
    let (folder, server) = (Folder::new("fade"), start([Does::HoldAndSay(NO)]));
    let mut app = folder.run(&server);
    fn look(app: &Run) -> Vec<String> {
        ruwel::shared_popup::trees(&app.ui.rt.state).into_iter().flat_map(|(_, _, elements)| elements).filter(|e| e.path.contains("bug_report.cancel")).map(|e| format!("{:?} {:?} {:?}", e.text, e.fill, e.text_color)).collect()
    }
    app.write();
    app.send();
    let sending = look(&app);
    server.go();
    app.wait_for_frame(REFUSED, |run| run.says(REFUSED));
    let first = look(&app);
    app.ui.settle();
    assert_eq!(first, look(&app));
    assert_ne!(first, sending);
}

#[test]
fn what_happens_to_a_report_is_in_the_language_of_the_app() {
    let (folder, server) = (Folder::new("german"), start([Does::Say(LATER), Does::Say(NO), Does::Say(NO)]));
    let mut app = folder.run(&server);
    app.ui.rt.state.texts = AppTexts {
        language: "de".into(),
        bug_report: BugReportTexts {
            waits: "{why}. Die App versucht es wieder.".into(),
            waits_said: "Noch nicht gesendet.".into(),
            banner_unsent: "Ein Bericht ging nicht hinaus.".into(),
            banner_unsent_why: "Ein Bericht ging nicht hinaus. {why}.".into(),
            ..Default::default()
        },
        bug_report_errors: BugReportErrorTexts {
            not_sent: "Nicht gesendet: {why}.".into(),
            busy: "der Server sagt {status}".into(),
            refused: "der Server will ihn nicht ({status})".into(),
            ..Default::default()
        },
        ..AppTexts::ENGLISH
    };
    app.write();
    app.send();
    app.wait_for("Der Server sagt 503. Die App versucht es wieder.");
    app.heard("Noch nicht gesendet.", LiveRegion::Polite);
    app.ui.click("bug_report.try");
    app.wait_for("Nicht gesendet: der Server will ihn nicht (403).");
    app.heard("Nicht gesendet: der Server will ihn nicht (403).", LiveRegion::Assertive);
    app.ui.press("escape");
    app.ui.click("bug_report.discard");
    app.outbox.add(b"a report").unwrap();
    app.wait("banner", Run::has_banner);
    assert!(app.says("Ein Bericht ging nicht hinaus. Der Server will ihn nicht (403)."), "{:?}", app.texts());
    app.heard("Ein Bericht ging nicht hinaus.", LiveRegion::Polite);
}
