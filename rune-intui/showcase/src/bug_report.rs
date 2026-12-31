//! The showcase's Bug report page (#403): the dialog that writes a report, shows it, and saves it, with the data of a
//! pretend app that `ruwel_app_core::report` collects (#395). Jewel has none. The web build and hot reload have
//! `bug_report_missing.rs` in its place.
use log::{Level, Log, Record};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button, segmented_control, theme::{AppTexts, SharedAppTexts}};
use ruwel_app::{about::system_info, bug_report::{self, BugReport, bug_report_dialog, error_page, notify_error}};
use ruwel_app_core::{crash::{self, Crashes, crash_dir}, freeze::Freezes, logs::{Config, Logs}, outbox::{self, Outbox}, report::Source, upload::Uploader};
use crate::notifications::NotificationsPage;
use rune::{Cx, El, PanicReport, Tx, col, row, text};
use std::{
    cell::Cell, io::{self, BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::PathBuf,
    sync::{Arc, LazyLock, OnceLock, atomic::{AtomicUsize, Ordering::Relaxed}}, thread, time::Duration,
};

const APP: &str = "Ruwel showcase";
const VERSION: &str = env!("CARGO_PKG_VERSION");
static CRASHES: OnceLock<Crashes> = OnceLock::new();
static FREEZES: OnceLock<Freezes> = OnceLock::new();
static LOGS: LazyLock<Logs> = LazyLock::new(|| {
    let logs = Logs::new(Config::default());
    for (level, message) in [(Level::Info, "Notes 1.4 started"), (Level::Warn, "The server is slow: it took 4.2 s to answer"), (Level::Error, "Could not save \"Shopping\"")] {
        logs.log(&Record::builder().level(level).target("notes::sync").args(format_args!("{message}")).build());
    }
    logs
});

/// Keeps a report of each crash of the showcase (#404). Only the program does this, not a test or a picture of a scene,
/// where the banner of an earlier crash would be in the way.
pub fn keep_crashes() {
    if std::env::args().any(|arg| arg == "--snap") { return }
    if let Some(dir) = crash_dir("dev.ruwel.showcase") { CRASHES.get_or_init(|| Crashes::install(crash::Config::new(dir, format!("{APP} {VERSION}")).logs(&LOGS))); }
}

/// Keeps a report of each freeze too (#407), where it keeps those of the crashes.
pub fn watch<S: 'static>(app: rune::App<S>) -> rune::App<S> {
    match CRASHES.get() { Some(crashes) => FREEZES.get_or_init(|| Freezes::new(crashes)).watch(app), None => app }
}

/// The dialog, how many more polls give the crash reports the system info, what the server does, and how often the view still panics.
pub struct BugReportPage(BugReport, u8, Arc<AtomicUsize>, Cell<u8>);

/// The message of the panic that the showcase does not go on after.
const CRASH: &str = "The button \"Crash the Showcase\" was pressed";

/// Goes on after a panic of a handler or a view (#406), with a notification.
pub fn recover<S: HasIx + 'static>(app: rune::App<S>, get: impl Fn(&S) -> &BugReportPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static,
                                   frame: impl Fn(&S, &Cx<S>, &dyn Fn(&Theme) -> El) -> El + 'static, notes: impl Fn(&mut S) -> &mut NotificationsPage<S> + 'static,
                                   texts: impl Fn(&S) -> SharedAppTexts + 'static) -> rune::App<S> {
    app.recover_panics_with(move |s, panic, cx| frame(s, cx, &|t| error_page(s, panic, cx, t, |s| &get(s).0, move |s: &mut S| &mut get_mut(s).0)))
        .on_panic(move |s, panic: &PanicReport, tx| {
            // As an app that doesn't recover.
            if panic.message() == CRASH { std::process::exit(101) }
            let texts = texts(s);
            if bug_report::caught(s, panic, tx, &texts, |s| &mut get_mut(s).0) {
                notify_error(notes(s).notes(), "errors", tx, &texts, move |s: &mut S| &mut get_mut(s).0)
            }
        })
}

/// The answers of the page's server, in the order of the segmented control.
const ANSWERS: [(&str, &str); 3] = [("br_keep", "Keeps the report"), ("br_busy", "Is busy"), ("br_refuse", "Refuses it")];

/// A small server on this computer, in place of the one of an app. It forgets each report. `docs/uploads.md` has the protocol.
fn serve(answer: Arc<AtomicUsize>) -> io::Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = format!("http://{}/reports", listener.local_addr()?);
    thread::Builder::new().name("report server".to_owned()).spawn(move || for stream in listener.incoming().flatten() { let _ = take(stream, answer.load(Relaxed)); })?;
    Ok(address)
}

fn take(mut stream: TcpStream, answer: usize) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut input = BufReader::new(stream.try_clone()?).take(64 << 20);
    let (mut id, mut size) = (String::new(), 0);
    loop {
        let mut line = String::new();
        input.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(": ") else { if line.trim_end().is_empty() { break } else { continue } };
        if name.eq_ignore_ascii_case("upload-id") { id = value.to_owned() }
        if name.eq_ignore_ascii_case("content-length") { size = value.parse().unwrap_or(0) }
    }
    io::copy(&mut input.take(size), &mut io::sink())?;
    // As over a slow network, so that the dialog has something to show.
    thread::sleep(Duration::from_millis(1500));
    let reference = format!("SHOWCASE-{}", id.get(..6).unwrap_or_default().to_uppercase());
    match answer {
        0 => write!(stream, "HTTP/1.1 201 Created\r\nUpload-Id: {id}\r\nContent-Length: {}\r\n\r\n{reference}", reference.len()),
        1 => write!(stream, "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n"),
        _ => write!(stream, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n"),
    }
}

/// The GPU is known only after the first frames.
const SYSTEM_POLLS: u8 = 10;

fn sample() -> BugReport {
    BugReport::new(APP, || vec![
        Source::system(&system_info(APP, VERSION)),
        Source::new("settings.toml", || Ok("theme = \"dark\"\nsync = true\n")),
        Source::logs(&LOGS),
    ])
}

impl Default for BugReportPage {
    fn default() -> Self { Self(match CRASHES.get() { Some(crashes) => sample().crashes(crashes), None => sample() }, SYSTEM_POLLS, Arc::default(), Cell::default()) }
}

impl BugReportPage {
    #[cfg(test)]
    pub fn with_crashes(crashes: &Crashes) -> Self { Self(sample().crashes(crashes), SYSTEM_POLLS, Arc::default(), Cell::default()) }

    pub fn set_waker(&mut self, waker: rune::Waker) {
        // The program keeps its reports next to the crash reports. A test and a picture of a scene have no server.
        if CRASHES.get().is_some() && let Some(dir) = crash_dir("dev.ruwel.showcase") { self.sends(dir.with_file_name("outbox"), waker.clone()) }
        self.0.set_waker(move || waker())
    }

    /// Lets the user send reports. Without a server or a folder, they can still save them.
    pub fn sends(&mut self, dir: PathBuf, waker: rune::Waker) {
        let Some(uploader) = serve(self.2.clone()).ok().and_then(|address| Uploader::new(&address).ok()) else { return };
        let config = outbox::Config::new(dir, uploader).waits(Duration::from_secs(10), Duration::from_secs(60));
        if let Ok(outbox) = Outbox::open(config, move || waker()) { self.0.set_outbox(Arc::new(outbox)) }
    }
    pub fn poll(&mut self, tx: &mut Tx, texts: &AppTexts) -> bool {
        if self.1 > 0 && let Some(crashes) = CRASHES.get() {
            let info = system_info(APP, VERSION);
            self.1 = if info.gpu.is_some() { 0 } else { self.1 - 1 };
            crashes.set_system(info);
        }
        self.0.poll(tx, texts)
    }
}

pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut BugReportPage) { bug_report::open(s, |s| &mut get_mut(s).0) }

pub fn page<S: HasIx>(s: &S, t: &Theme, get: impl Fn(&S) -> &BugReportPage, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> El {
    let breaks = &get(s).3;
    if breaks.get() > 0 {
        breaks.set(breaks.get() - 1);
        panic!("The button \"Break This Page\" was pressed");
    }
    let caption = "Write what is wrong, and attach files or a screenshot, on which you can draw. Then check each file of the report, with the data of this app, and save \
                   exactly that in a zip, or send it. Here it goes to a small server inside the showcase, on this computer, which forgets it. What does the server do?";
    col().w_full().gap(12.0)
        .child(text(caption).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap())
        .child(row().child(segmented_control(s, t, "br_server", &ANSWERS, get(s).2.load(Relaxed), true, move |s: &mut S, answer| get_mut(s).2.store(answer, Relaxed))))
        .child(row().child(button(s, t, "br_open", "Report a Bug…", ButtonKind::Outlined, true, move |s: &mut S| open(s, get_mut))))
        .child(text("An error in a button doesn't end the showcase. It shows a notification, which opens the dialog with a report of the error. When a page can't be drawn, \
                     another page takes its place until you reload the window.")
            .font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap())
        .child(row().gap(8.0).child(button(s, t, "br_error", "Cause an Error", ButtonKind::Outlined, true, |_: &mut S| panic!("The button \"Cause an Error\" was pressed")))
            // The first time, the showcase tries again by itself.
            .child(button(s, t, "br_break", "Break This Page", ButtonKind::Outlined, true, move |s: &mut S| get_mut(s).3.set(2))))
        .child(text("A crash leaves a report on this computer. When you start the showcase again after a crash, it offers to open the dialog with that report.")
            .font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "br_crash", "Crash the Showcase", ButtonKind::Outlined, true, |_: &mut S| panic!("{CRASH}"))))
        .child(text("If the showcase doesn't respond for five seconds, that leaves a report too. End the showcase in that time, and it offers the report when you start it again.")
            .font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "br_freeze", "Freeze the Showcase for 15 Seconds", ButtonKind::Outlined, true, |_: &mut S| thread::sleep(Duration::from_secs(15)))))
}

/// For the top of each page, after a crash, or when a report could not be sent.
pub fn banners<S: HasIx + 'static>(s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &BugReportPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> Vec<El> {
    let crash = bug_report::crash_banner(s, t, icons, scale, |s| &get(s).0, move |s: &mut S| &mut get_mut(s).0);
    crash.into_iter().chain(bug_report::unsent_banner(s, t, icons, scale, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)).collect()
}

pub fn popup<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &BugReportPage + Copy + 'static,
                                 get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> Option<El> {
    bug_report_dialog(s, cx, t, icons, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
