//! Measures the preview of the bug report dialog with a log of 10 MB, the most that a file of a report has:
//!
//! ```sh
//! cargo run --release -p ruwel-app --example bug_report_bench
//! ```
//!
//! A frame ends with its list of what to draw. The GPU isn't in it. Each number is the median and the 99th percentile.
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime};
use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::Embedded, theme::AppTexts};
use ruwel_app::bug_report::{self, BugReport, bug_report_dialog};
use ruwel_app_core::report::Source;
use std::{sync::Arc, time::Instant};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, report: BugReport }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    rune::col().w_full().h_full().children(bug_report_dialog(s, cx, &Theme::light(), &s.icons, |s: &App| &s.report, |s: &mut App| &mut s.report))
}

fn report(name: &str, rounds: usize, mut run: impl FnMut(usize)) {
    let mut times: Vec<f64> = (0..rounds).map(|n| { let start = Instant::now(); run(n); start.elapsed().as_secs_f64() * 1e3 }).collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<48} {:>10.3} ms {:>10.3} ms", times[rounds / 2], times[rounds * 99 / 100]);
}

fn main() {
    let lines: String = (0..).map(|n| format!("2026-12-27T10:00:00.120Z INFO notes::sync: saved note {n} in 12 ms, 3 more to go\n")).scan(0, |bytes, line| { *bytes += line.len(); (*bytes < 9_990_000).then_some(line) }).collect();
    let one_line = "saved a note ".repeat(9_990_000 / 13);
    for (name, log) in [("10 MB in lines", lines), ("10 MB in one line", one_line)] {
        println!("{name}: {} lines", log.lines().count());
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        let state = App { ix: Ix::default(), scrolls: Scrolls::default(), icons, report: BugReport::new("Notes", move || { let log = log.clone(); vec![Source::new("app.log", move || Ok(log))] }) };
        let mut rt = ruwel::fonts::runtime(state, view, (1000.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(|s, _, tx| s.report.poll(tx, &AppTexts::ENGLISH));
        bug_report::open(&mut rt.state, |s| &mut s.report);
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        rt.paste("It stops.");
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        let press = |rt: &mut Runtime<App>, key: Key| { rt.key(KeyEvent { key, mods: Mods::NONE }); rt.frame(1.0 / 60.0); };
        let at = rt.find("bug_report.next").unwrap();
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        let (start, mut slowest) = (Instant::now(), 0.0_f64);
        while rt.find("bug_report.files").is_none() {
            let frame = Instant::now();
            rt.frame(1.0 / 60.0);
            slowest = slowest.max(frame.elapsed().as_secs_f64() * 1e3);
        }
        println!("  collected after {:.0} ms, slowest frame until then {slowest:.3} ms", start.elapsed().as_secs_f64() * 1e3);
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        report("  show the log, from report.txt", 1, |_| press(&mut rt, Key::End));
        report("  show the log again", 20, |_| { press(&mut rt, Key::End); press(&mut rt, Key::Home) });
        press(&mut rt, Key::End);
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        report("  a frame with nothing new", 2000, |_| { rt.frame(1.0 / 60.0); });
        press(&mut rt, Key::Tab);
        report("  a page down", 2000, |_| press(&mut rt, Key::PageDown));
        report("  go to the end or the start", 200, |n| press(&mut rt, if n % 2 == 0 { Key::End } else { Key::Home }));
        println!("  {} elements", rt.elements().len());
        report("  a new width of the window", 20, |n| { rt.viewport = (if n % 2 == 0 { 600.0 } else { 1000.0 }, 700.0); rt.invalidate(); rt.frame(1.0 / 60.0); });
    }
}
