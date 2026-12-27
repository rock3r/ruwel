//! The showcase's Bug report page (#403): the dialog that writes a report, shows it, and saves it, with the data of a
//! pretend app that `ruwel_app_core::report` collects (#395). Jewel has none. The web build and hot reload have
//! `bug_report_missing.rs` in its place.
use log::{Level, Log, Record};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button};
use ruwel_app::{about::system_info, bug_report::{self, BugReport, bug_report_dialog}};
use ruwel_app_core::{logs::{Config, Logs}, report::Source};
use rune::{Cx, El, Tx, col, row, text};

pub struct BugReportPage(BugReport);

impl Default for BugReportPage {
    fn default() -> Self {
        let logs = Logs::new(Config::default());
        for (level, message) in [(Level::Info, "Notes 1.4 started"), (Level::Warn, "The server is slow: it took 4.2 s to answer"), (Level::Error, "Could not save \"Shopping\"")] {
            logs.log(&Record::builder().level(level).target("notes::sync").args(format_args!("{message}")).build());
        }
        Self(BugReport::new("Ruwel showcase", move || vec![
            Source::system(&system_info("Ruwel showcase", env!("CARGO_PKG_VERSION"))),
            Source::new("settings.toml", || Ok("theme = \"dark\"\nsync = true\n")),
            Source::logs(&logs),
        ]))
    }
}

impl BugReportPage {
    pub fn set_waker(&mut self, waker: rune::Waker) { self.0.set_waker(move || waker()) }
    pub fn poll(&mut self, tx: &mut Tx) -> bool { self.0.poll(tx) }
}

pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut BugReportPage) { bug_report::open(s, |s| &mut get_mut(s).0) }

pub fn page<S: HasIx>(s: &S, t: &Theme, get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> El {
    let caption = "Write what is wrong, and attach files by the button or a paste. Then check each file of the report, with the data of this app, and save \
                   exactly that in a zip. The dialog sends nothing.";
    col().w_full().gap(12.0)
        .child(text(caption).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "br_open", "Report a Bug…", ButtonKind::Outlined, true, move |s: &mut S| open(s, get_mut))))
}

pub fn popup<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &BugReportPage + Copy + 'static,
                                 get_mut: impl Fn(&mut S) -> &mut BugReportPage + Copy + 'static) -> Option<El> {
    bug_report_dialog(s, cx, t, icons, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
