//! The showcase's Bug report page (#403): the dialog that writes a report, shows it, and saves it, with the data of a
//! pretend app that `ruwel_app_core::report` collects (#395). Jewel has none. The web build and hot reload have
//! `bug_report_missing.rs` in its place.
use log::{Level, Log, Record};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button};
use ruwel_app::{about::system_info, bug_report::{self, BugReport, bug_report_dialog}};
use ruwel_app_core::{crash::{self, Crashes, crash_dir}, logs::{Config, Logs}, report::Source};
use rune::{Cx, El, Tx, col, row, text};
use std::sync::{LazyLock, OnceLock};

const APP: &str = "Ruwel showcase";
const VERSION: &str = env!("CARGO_PKG_VERSION");
static CRASHES: OnceLock<Crashes> = OnceLock::new();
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

/// The dialog, and how many more polls give the crash reports the system info.
pub struct BugReportPage(BugReport, u8);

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
    fn default() -> Self { Self(match CRASHES.get() { Some(crashes) => sample().crashes(crashes), None => sample() }, SYSTEM_POLLS) }
}

impl BugReportPage {
    #[cfg(test)]
    pub fn with_crashes(crashes: &Crashes) -> Self { Self(sample().crashes(crashes), SYSTEM_POLLS) }

    pub fn set_waker(&mut self, waker: rune::Waker) { self.0.set_waker(move || waker()) }
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        if self.1 > 0 && let Some(crashes) = CRASHES.get() {
            let info = system_info(APP, VERSION);
            self.1 = if info.gpu.is_some() { 0 } else { self.1 - 1 };
            crashes.set_system(info);
        }
        self.0.poll(tx)
    }
}

pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut BugReportPage) { bug_report::open(s, |s| &mut get_mut(s).0) }

pub fn page<S: HasIx>(s: &S, t: &Theme, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> El {
    let caption = "Write what is wrong, and attach files by the button or a paste. Then check each file of the report, with the data of this app, and save \
                   exactly that in a zip. The dialog sends nothing.";
    col().w_full().gap(12.0)
        .child(text(caption).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "br_open", "Report a Bug…", ButtonKind::Outlined, true, move |s: &mut S| open(s, get_mut))))
        .child(text("A crash leaves a report on this computer. When you start the showcase again after a crash, it offers to open the dialog with that report.")
            .font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "br_crash", "Crash the Showcase", ButtonKind::Outlined, true, |_: &mut S| panic!("The button \"Crash the Showcase\" was pressed"))))
}

/// For the top of each page, after a crash.
pub fn crash_banner<S: HasIx + 'static>(s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &BugReportPage, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> Option<El> {
    bug_report::crash_banner(s, t, icons, scale, |s| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}

pub fn popup<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &BugReportPage + Copy + 'static,
                                 get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> Option<El> {
    bug_report_dialog(s, cx, t, icons, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
