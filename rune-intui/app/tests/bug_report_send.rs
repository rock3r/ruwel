//! Sending a bug report from the dialog, without a window, to a real server on this computer.
use rune::{CloseResponse, Cx, El, LiveRegion, col};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded};
use ruwel_app::bug_report::{self, BugReport, bug_report_dialog, unsent_banner};
use ruwel_app_core::{outbox::{Config, Outbox, State}, redact::Redactor, report::Source, upload::Uploader};
use ruwel_test::{TestWindow, Ui, role};
use std::{fs, path::PathBuf, sync::Arc, thread, time::{Duration, Instant}};
use upload_server::{Does, Server, start};

#[allow(dead_code)]
#[path = "../../app-core/tests/upload_server/mod.rs"]
mod upload_server;

const LONG: Duration = Duration::from_secs(1000);
const BUSY: Does = Does::Say("HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n");
const NO: Does = Does::Say("HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n");

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport, outbox: Arc<Outbox> }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = if cx.env().system_dark { Theme::dark() } else { Theme::light() };
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .children(unsent_banner(s, &t, &s.icons, cx.env().scale, |s| &s.report, |s| &mut s.report))
        .child(button(s, &t, "open", "Report a Bug", ButtonKind::Outlined, true, |s: &mut App| bug_report::open(s, |s| &mut s.report)))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
}

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-send-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    /// How many reports the outbox has on the disk. It also has a file that it only locks.
    fn kept(&self) -> usize { fs::read_dir(self.0.join("outbox")).unwrap().filter(|file| file.as_ref().unwrap().file_name() != "lock").count() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn window(folder: &Folder, server: &Server, size: (f32, f32), set: impl FnOnce(Config) -> Config) -> Ui<App> {
    let config = Config::new(folder.0.join("outbox"), Uploader::new(&server.address).unwrap()).waits(LONG, LONG);
    let mut report = BugReport::new("Notes", || vec![Source::new("app.log", || Ok("one\ntwo\n"))]).redactor(Redactor::none());
    let outbox = Arc::new(Outbox::open(set(config), || {}).unwrap());
    report.set_outbox(outbox.clone());
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let mut ui = TestWindow::new(size.0, size.1).open_with(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), report, outbox }, view, |mut rt| { rt.poll = Some(|s, _, tx| s.report.poll(tx)); rt });
    // The bar of an upload moves until the server answers.
    ui.allow_endless_motion(true);
    ui
}

fn texts(ui: &Ui<App>) -> Vec<String> { ui.rt.elements().into_iter().filter_map(|e| e.text).collect() }
#[track_caller]
fn wait(ui: &mut Ui<App>, what: &str) {
    let end = Instant::now() + Duration::from_secs(20);
    while !texts(ui).iter().any(|text| text.contains(what)) {
        assert!(Instant::now() < end, "no {what:?} in {:?}", texts(ui));
        thread::sleep(Duration::from_millis(5));
        ui.advance(0.05);
    }
    ui.settle();
}
fn said(ui: &mut Ui<App>, what: &str) -> Option<LiveRegion> { ui.rt.take_announcements().into_iter().find(|(text, _)| text == what).map(|(_, region)| region) }

/// Writes a report and goes to the preview.
fn check(ui: &mut Ui<App>) {
    ui.click("open");
    ui.type_text("It stops.");
    ui.click("bug_report.next");
    wait(ui, "description.txt");
}
fn started(folder: &Folder, server: &Server) -> Ui<App> { let mut ui = window(folder, server, (900.0, 700.0), |config| config); check(&mut ui); ui }

#[test]
fn a_sent_report_has_its_reference() {
    let (folder, server) = (Folder::new("sent"), start([]));
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
    ui.click("open");
    assert!(texts(&ui).iter().any(|text| text.contains("Nothing is sent before you see all of it")));
    ui.type_text("It stops.");
    ui.click("bug_report.next");
    wait(&mut ui, "Send gives them to 127.0.0.1.");
    assert!(server.seen.lock().unwrap().requests.is_empty(), "nothing goes out before the button");
    ui.press("Enter");
    wait(&mut ui, "The report is sent to 127.0.0.1. Its reference is NOTES-");
    assert_eq!(said(&mut ui, "The report is sent."), Some(LiveRegion::Polite));
    assert_eq!(ui.focused().as_deref(), Some("bug_report.cancel"), "this is Close");
    let file = server.seen.lock().unwrap().files.values().next().unwrap().clone();
    assert!(file.starts_with(b"PK") && file.windows(15).any(|part| part == b"description.txt"));
    ui.click(role("button", "Copy Reference"));
    let copied = ui.clipboard().unwrap();
    assert!(copied.starts_with("NOTES-") && copied.len() == 10, "{copied}");
    assert!(!ui.rt.state.report.has_unsaved_input());
    ui.press("Escape");
    assert_eq!((ui.rt.state.report.is_open(), folder.kept(), ui.rt.state.outbox.items()), (false, 0, vec![]));
    assert_eq!(server.seen.lock().unwrap().requests.len(), 1);
}

#[test]
fn the_dialog_shows_how_much_is_out() {
    let (folder, server) = (Folder::new("progress"), start([Does::Slowly(1 << 20)]));
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
    ui.click("open");
    // Bytes that a zip can't make smaller, and more of them than the system takes at once.
    let mut last = 1u64;
    let noise: Vec<u8> = (0..9_500_000).map(|_| { last ^= last << 13; last ^= last >> 7; last ^= last << 17; last as u8 }).collect();
    let file = folder.0.join("noise.bin");
    fs::write(&file, noise).unwrap();
    let middle = ui.rt.find("bug_report");
    ui.rt.drop_files(vec![file], middle);
    ui.settle();
    ui.click("bug_report.next");
    wait(&mut ui, "noise.bin");
    ui.click("bug_report.send");
    wait(&mut ui, " MB of 9.5 MB.");
    // All of it is out before the server has it.
    wait(&mut ui, "Waiting for 127.0.0.1 to confirm the report.");
    assert!(!texts(&ui).iter().any(|text| text.contains("is sent")));
    wait(&mut ui, "The report is sent to");
}

#[test]
fn a_report_that_waits_is_not_shown_as_sent_and_can_go_now() {
    let (folder, server) = (Folder::new("later"), start([BUSY, BUSY]));
    let mut ui = started(&folder, &server);
    ui.click("bug_report.send");
    let waits = "The server answered with status 503. The app will try again by itself.";
    wait(&mut ui, waits);
    assert_eq!(said(&mut ui, "The report is not sent yet. The app will try again."), Some(LiveRegion::Polite));
    assert!(ui.has(role("dialog", "Report Not Sent Yet")) && !texts(&ui).iter().any(|text| text.contains("is sent")));
    ui.click("bug_report.try");
    assert_eq!(ui.focused().as_deref(), Some("bug_report.cancel"));
    let end = Instant::now() + Duration::from_secs(20);
    while server.seen.lock().unwrap().requests.len() < 2 { assert!(Instant::now() < end); thread::sleep(Duration::from_millis(5)) }
    wait(&mut ui, waits);
    // It is on the disk, so nobody asks.
    ui.press("Escape");
    assert_eq!((ui.rt.state.report.is_open(), folder.kept()), (false, 1));
    drop(ui);
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
    let end = Instant::now() + Duration::from_secs(20);
    while folder.kept() > 0 { assert!(Instant::now() < end, "the next run sends it"); thread::sleep(Duration::from_millis(5)); ui.advance(0.05) }
    assert!(!ui.has("bug_report.unsent"));
}

#[test]
fn a_refused_report_goes_back_to_the_preview() {
    let (folder, server) = (Folder::new("refused"), start([NO]));
    let mut ui = started(&folder, &server);
    ui.click("bug_report.send");
    let why = "The report is not sent: the server refused the upload, with status 403. You can save it.";
    wait(&mut ui, why);
    assert_eq!(said(&mut ui, why), Some(LiveRegion::Assertive));
    assert_eq!((ui.focused().as_deref(), folder.kept(), ui.has("bug_report.unsent")), (Some("bug_report.save"), 0, false));
    // The outbox doesn't have it any more, so it would be lost.
    assert!(ui.rt.state.report.has_unsaved_input());
    ui.press("Escape");
    assert!(ui.has(role("dialog", "Discard the report?")));
    ui.click("bug_report.keep");
    ui.click("bug_report.send");
    wait(&mut ui, "The report is sent to");
}

#[test]
fn a_full_outbox_says_so() {
    let (folder, server) = (Folder::new("full"), start([]));
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config.limits(0, 0));
    check(&mut ui);
    ui.click("bug_report.send");
    wait(&mut ui, "The report is not sent: too much waits to be sent. You can save it.");
    assert!(ui.rt.state.report.has_unsaved_input());
}

#[test]
fn the_user_can_stop_an_upload() {
    let (folder, server) = (Folder::new("stop"), start([Does::StallAfter(5)]));
    let mut ui = started(&folder, &server);
    ui.click("bug_report.send");
    wait(&mut ui, "Waiting for");
    ui.click("bug_report.stop");
    wait(&mut ui, "You stopped the report. The server can have it all the same.");
    assert_eq!((folder.kept(), ui.rt.state.report.has_unsaved_input()), (0, true));
    ui.click("bug_report.send");
    wait(&mut ui, "The report is sent to");
}

/// The window can close in the middle of an upload, because the next run goes on with it.
#[test]
fn the_window_closes_during_an_upload_but_not_before_the_report_is_on_the_disk() {
    let (folder, server) = (Folder::new("close"), start([Does::StallAfter(5)]));
    let mut ui = started(&folder, &server);
    let close = |ui: &mut Ui<App>| { let mut answer = None; ui.update(|s, tx| answer = Some(bug_report::may_close(s, tx, |s| &mut s.report))); answer.unwrap() };
    assert_eq!(close(&mut ui), CloseResponse::Defer);
    ui.click("bug_report.keep");
    ui.click("bug_report.send");
    wait(&mut ui, "Waiting for");
    assert_eq!(close(&mut ui), CloseResponse::Close);
}

/// The banner moves the rest of the window down. If that slid, it would be over the banner for a moment and take the click.
#[test]
fn the_banner_takes_clicks_as_soon_as_it_is_there() {
    let (folder, server) = (Folder::new("at-once"), start([NO]));
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
    ui.settle();
    ui.rt.state.outbox.add(b"new").unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    // Without a frame in between, so that the window knows nothing of it yet.
    while !matches!(ui.rt.state.outbox.items()[0].state, State::Failed(_)) { assert!(Instant::now() < end); thread::sleep(Duration::from_millis(5)) }
    let mut frames = 0;
    while !ui.has("bug_report.unsent.save") { assert!(frames < 10, "no banner"); ui.rt.frame(1.0 / 60.0); frames += 1 }
    ui.click("bug_report.unsent.save");
    assert!(!ui.rt.state.report.is_open(), "the click is not for the button below the banner");
    assert!(ui.rt.file_dialog().is_some());
}

/// A report that waited, and that the server refused when nobody had the dialog open.
/// The older report fails while the save dialog of the newer one is open, and the banner then shows the older one.
#[test]
fn a_save_takes_the_report_that_the_user_chose() {
    let (folder, server) = (Folder::new("two"), start([BUSY, NO, BUSY, NO]));
    let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
    let outbox = ui.rt.state.outbox.clone();
    let until = |ui: &mut Ui<App>, done: &dyn Fn(&App) -> bool| {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(&ui.rt.state) { assert!(Instant::now() < end, "{:?}", ui.rt.state.outbox.items()); thread::sleep(Duration::from_millis(5)); ui.advance(0.05) }
        ui.advance(0.05);
    };
    let old = outbox.add(b"old").unwrap();
    until(&mut ui, &|app| matches!(app.outbox.items()[0].state, State::Queued(Some(_))));
    outbox.add(b"new").unwrap();
    // The new one goes first, because it has the fewest tries.
    outbox.try_now();
    until(&mut ui, &|app| matches!(app.outbox.items()[1].state, State::Failed(_)));
    // Then the old one goes again by itself. A `try_now` during that try changes nothing.
    until(&mut ui, &|app| server.seen.lock().unwrap().requests.len() == 3 && matches!(app.outbox.items()[0].state, State::Queued(Some(_))));
    ui.click("bug_report.unsent.save");
    outbox.try_now();
    until(&mut ui, &|app| matches!(app.outbox.items()[0].state, State::Failed(_)));
    let to = folder.0.join("a.zip");
    ui.rt.resolve_file_dialog(Some(to.clone())).unwrap();
    until(&mut ui, &|app| app.outbox.items().len() == 1);
    assert_eq!((fs::read(&to).unwrap(), &outbox.items()[0].id), (b"new".to_vec(), &old));
    assert!(ui.has("bug_report.unsent"), "the other report is still there");
}

#[test]
fn a_report_that_fails_later_is_offered_until_it_is_saved_or_deleted() {
    for save in [true, false] {
        let (folder, server) = (Folder::new(if save { "banner-save" } else { "banner-delete" }), start([BUSY, NO]));
        let mut ui = started(&folder, &server);
        ui.click("bug_report.send");
        wait(&mut ui, "The app will try again");
        ui.press("Escape");
        drop(ui);
        let mut ui = window(&folder, &server, (900.0, 700.0), |config| config);
        wait(&mut ui, "A bug report could not be sent. The server refused the upload, with status 403.");
        assert_eq!(said(&mut ui, "A bug report could not be sent."), Some(LiveRegion::Polite));
        assert_eq!(folder.kept(), 1);
        if save {
            // Where it can't write, it keeps the report.
            ui.click("bug_report.unsent.save");
            ui.rt.resolve_file_dialog(Some(folder.0.join("no folder/a.zip"))).unwrap();
            wait(&mut ui, "The report is not saved:");
            assert_eq!(folder.kept(), 1);
            // The save dialog didn't ask about this name.
            let to = folder.0.join("mine.zip");
            fs::write(&to, "mine").unwrap();
            ui.click("bug_report.unsent.save");
            ui.rt.resolve_file_dialog(Some(folder.0.join("mine"))).unwrap();
            wait(&mut ui, "there is a file already with the name mine.zip");
            assert_eq!(fs::read(&to).unwrap(), b"mine");
            ui.click("bug_report.unsent.save");
            ui.rt.resolve_file_dialog(Some(to.clone())).unwrap();
            let end = Instant::now() + Duration::from_secs(20);
            while ui.has("bug_report.unsent") { assert!(Instant::now() < end); thread::sleep(Duration::from_millis(5)); ui.advance(0.05) }
            assert!(fs::read(&to).unwrap().starts_with(b"PK"));
        } else {
            ui.click("bug_report.unsent.delete");
        }
        assert_eq!((folder.kept(), ui.has("bug_report.unsent")), (0, false));
    }
}

/// The test window checks the layout after each step.
#[test]
fn all_steps_fit_in_a_small_window() {
    let (folder, server) = (Folder::new("small"), start([BUSY, Does::Keep]));
    let mut ui = window(&folder, &server, (420.0, 480.0), |config| config);
    check(&mut ui);
    let inside = |ui: &Ui<App>, keys: &[&str]| {
        let dialog = ui.get("bug_report").info.rect;
        for key in keys {
            let rect = ui.get(*key).info.rect;
            assert!(rect[0] >= dialog[0] && rect[0] + rect[2] <= dialog[0] + dialog[2] && rect[1] + rect[3] <= dialog[1] + dialog[3], "{key} {rect:?} in {dialog:?}");
        }
    };
    inside(&ui, &["bug_report.back", "bug_report.cancel", "bug_report.save", "bug_report.send"]);
    ui.click("bug_report.send");
    wait(&mut ui, "The app will try again");
    inside(&ui, &["bug_report.outcome", "bug_report.stop", "bug_report.try", "bug_report.cancel"]);
    ui.click("bug_report.try");
    wait(&mut ui, "The report is sent to");
    inside(&ui, &["bug_report.outcome", "bug_report.copy", "bug_report.cancel"]);
}
