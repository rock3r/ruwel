//! Measures the log viewer with a full memory of 4 MB:
//!
//! ```sh
//! cargo run --release -p ruwel-app --example log_viewer_bench
//! ```
//!
//! A frame ends with its list of what to draw. The GPU isn't in it. Each number is the median and the 99th percentile.
use log::{Level, Log, Record};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime};
use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::Embedded};
use ruwel_app::log_viewer::{LogViewer, log_viewer};
use ruwel_app_core::logs::{Config, Logs};
use std::{hint::black_box, sync::Arc, time::Instant};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, viewer: Option<LogViewer> }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

const SIZE: (f32, f32) = (1000.0, 700.0);

fn view(s: &App, cx: &mut Cx<App>) -> El {
    if s.viewer.is_none() { return rune::el() }
    log_viewer(s, cx, &Theme::light(), &s.icons, cx.env().scale, |s: &App| s.viewer.as_ref().unwrap(), |s: &mut App| s.viewer.as_mut().unwrap())
}

fn send(logs: &Logs, n: usize) {
    let level = [Level::Info, Level::Debug, Level::Warn, Level::Info, Level::Error][n % 5];
    logs.log(&Record::builder().level(level).target("notes::sync").args(format_args!("saved note {n} in 12 ms, 3 more to go, and none of them failed")).build());
}

fn open(logs: Option<&Logs>) -> Runtime<App> {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let viewer = logs.map(|logs| { let mut viewer = LogViewer::new(logs.clone()); viewer.set_waker(|| {}); viewer });
    let mut rt = ruwel::fonts::runtime(App { ix: Ix::default(), scrolls: Scrolls::default(), icons, viewer }, view, SIZE, Env::new(false, 2.0));
    rt.poll = Some(|s, _, tx| s.viewer.as_mut().is_some_and(|viewer| viewer.poll(tx)));
    for _ in 0..60 { rt.frame(1.0 / 60.0); }
    rt
}

fn report(name: &str, mut run: impl FnMut(usize), rounds: usize) {
    let mut times: Vec<f64> = (0..rounds).map(|n| { let start = Instant::now(); run(n); start.elapsed().as_secs_f64() * 1e6 }).collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<48} {:>10.1} µs {:>10.1} µs", times[rounds / 2], times[rounds * 99 / 100]);
}

fn main() {
    let config = || Config::default().level(log::LevelFilter::Trace);
    let few = Logs::new(config());
    for n in 0..100 { send(&few, n) }
    let full = Logs::new(config());
    for n in 0..60_000 { send(&full, n) }
    println!("{} records in memory", full.records_from(0).len());

    report("log a record, no viewer", |n| send(&full, n), 20_000);
    for (name, logs) in [("100 records", &few), ("full", &full)] {
        let mut rt = open(Some(logs));
        report(&format!("{name}: a frame with nothing new"), |_| { rt.frame(1.0 / 60.0); }, 2000);
        for count in [1, 10, 100] {
            report(&format!("{name}: a frame with {count} new"), |n| { for i in 0..count { send(logs, n + i) } rt.frame(1.0 / 60.0); }, if name == "full" { 2000 } else { 100 });
        }
    }
    let mut rt = open(Some(&full));
    report("full: log a record, with a viewer", |n| send(&full, n), 20_000);
    rt.frame(1.0 / 60.0);
    report("full: open the viewer", |_| { black_box(LogViewer::new(full.clone())); }, 50);
    let at = rt.find("log_viewer.filter").unwrap();
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame(1.0 / 60.0);
    report("full: type a character in the filter", |n| { rt.key(KeyEvent { key: if n % 2 == 0 { Key::Text("n".into()) } else { Key::Backspace }, mods: Mods::NONE }); rt.frame(1.0 / 60.0); }, 50);
    let at = rt.find("log_viewer").unwrap();
    report("full: click a row", |n| { rt.pointer_down(at.0, at.1 + (n % 5) as f32 * 24.0); rt.frame(1.0 / 60.0); rt.pointer_up(at.0, at.1); }, 50);
    report("full: a frame with 1 new and a selection", |n| { send(&full, n); rt.frame(1.0 / 60.0); }, 2000);
}
