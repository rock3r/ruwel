//! The showcase's Log viewer page (#393): the logs of a pretend app, and buttons that add to them. Jewel has no log
//! viewer. The page is not in `showcase/`, because the web build and hot reload have `log_viewer_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button};
use ruwel_app::log_viewer::{LogViewer, log_viewer, log_viewer_popup};
use ruwel_app_core::logs::{Config, Level, LevelFilter, Logs};
use log::{Log, Record};
use rune::{Cx, El, Tx, col, row, text};
use std::time::Duration;

/// How many records the button for a thread logs, one in each millisecond.
const FAST: usize = 2000;

pub struct LogPage { logs: Logs, viewer: LogViewer }

impl Default for LogPage {
    fn default() -> Self {
        let logs = Logs::new(Config::default().level(LevelFilter::Trace));
        send(&logs, Level::Info, "notes", "Notes 1.4 started");
        send(&logs, Level::Debug, "notes::settings", "No settings file, so the defaults are used");
        send(&logs, Level::Info, "notes::sync", "42 notes to check");
        send(&logs, Level::Trace, "notes::sync", "GET /notes?after=1766822400");
        send(&logs, Level::Warn, "notes::sync", "The server is slow: it took 4.2 s to answer, and the next try waits for 30 s so that it can recover");
        send(&logs, Level::Error, "notes::sync", "Could not save \"Shopping\"\ncaused by: the connection closed\ncaused by: no route to host");
        let viewer = LogViewer::new(logs.clone());
        Self { logs, viewer }
    }
}

/// An app calls `Logs::install`, and then logs with `log::info!("…")`. The showcase must not change the logs of the whole
/// program for one page.
fn send(logs: &Logs, level: Level, target: &str, message: &str) { logs.log(&Record::builder().level(level).target(target).args(format_args!("{message}")).build()) }

impl LogPage {
    /// Another page with the same records, which have the same times.
    #[cfg(test)]
    pub fn with_same_logs(&self) -> Self { Self { logs: self.logs.clone(), viewer: LogViewer::new(self.logs.clone()) } }

    pub fn set_waker(&mut self, waker: rune::Waker) { self.viewer.set_waker(move || waker()) }
    pub fn poll(&mut self, tx: &mut Tx) -> bool { self.viewer.poll(tx) }

    fn log(&self, level: Level) { send(&self.logs, level, "showcase", &format!("A record from the button {level}")) }

    fn log_fast(&self) {
        let logs = self.logs.clone();
        std::thread::spawn(move || for n in 1..=FAST {
            send(&logs, Level::Debug, "showcase::worker", &format!("Step {n} of {FAST}"));
            std::thread::sleep(Duration::from_millis(1));
        });
    }
}

pub fn page<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32,
                                             get: impl Fn(&S) -> &LogPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut LogPage + Copy + 'static) -> El {
    let caption = |label: &str| text(label.to_owned()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap();
    let level = |key: &'static str, label: &'static str, level: Level| button(s, t, key, label, ButtonKind::Outlined, true, move |s: &mut S| get(s).log(level));
    col().w_full().gap(12.0)
        .child(caption("The view stays at the newest record until you scroll up. Select records to copy them, or to read a long one."))
        .child(row().w_full().gap(8.0).flex_wrap()
            .child(level("lv_error", "Error", Level::Error)).child(level("lv_warn", "Warn", Level::Warn)).child(level("lv_info", "Info", Level::Info))
            .child(level("lv_debug", "Debug", Level::Debug)).child(level("lv_trace", "Trace", Level::Trace))
            .child(button(s, t, "lv_fast", "Log 2,000 from a thread", ButtonKind::Outlined, true, move |s: &mut S| get(s).log_fast())))
        .child(col().w_full().h(340.0).child(log_viewer(s, cx, t, icons, scale, move |s: &S| &get(s).viewer, move |s: &mut S| &mut get_mut(s).viewer)))
}

pub fn popup<S: HasIx + 'static>(s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &LogPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut LogPage + Copy + 'static) -> Option<El> {
    log_viewer_popup(s, cx, t, move |s: &S| &get(s).viewer, move |s: &mut S| &mut get_mut(s).viewer)
}
