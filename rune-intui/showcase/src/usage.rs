//! The showcase's Memory and CPU page (#400): what this program uses, in a status bar. Jewel has no such component. The page is
//! not in `showcase/`, because hot reload has `usage_missing.rs` in its place.
use crate::ruwel::{ButtonKind, HasIx, Theme, button};
use ruwel_app::usage::{UsageIndicator, usage_indicator, usage_tooltip};
use ruwel_app_core::usage::{self, Usage};
use rune::{Cx, El, Tx, col, row, text};
use std::{cell::Cell, hint::black_box, thread, time::{Duration, Instant}};

pub struct UsagePage { indicator: UsageIndicator, taken: Vec<u8> }
impl Default for UsagePage {
    fn default() -> Self { Self { indicator: UsageIndicator::new(usage::read), taken: Vec::new() } }
}

impl UsagePage {
    /// The same numbers on each computer, for a picture: 312 MB, and a twentieth of the CPU.
    pub fn sample() -> Self {
        let reads = Cell::new(0);
        let read = move || {
            reads.set(reads.get() + 1);
            Some(Usage { memory: 312 << 20, cpu: Duration::from_secs(2).mul_f64(f64::from(reads.get()) * usage::cores() as f64 / 20.0) })
        };
        Self { indicator: UsageIndicator::new(read), taken: Vec::new() }
    }

    pub fn poll(&mut self, t: &Theme, presses: u32, tx: &mut Tx) -> bool { self.indicator.poll(&t.tooltip, presses, tx) }
}

/// Keeps one core busy for five seconds.
fn work() {
    thread::spawn(|| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) { black_box(()); }
    });
}

pub fn page<S: HasIx>(s: &S, t: &Theme, get: impl Fn(&S) -> &UsagePage, get_mut: impl Fn(&mut S) -> &mut UsagePage + Copy + 'static) -> El {
    let body = |content: &str| text(content.to_owned()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info);
    let page = get(s);
    let Some(indicator) = usage_indicator(t, &page.indicator, move |s: &mut S| &mut get_mut(s).indicator) else {
        return body("A browser doesn't say how much memory and CPU a page uses, so there is no indicator. Run the desktop showcase with cargo run --bin showcase.");
    };
    let taken = !page.taken.is_empty();
    let memory = button(s, t, "us_memory", if taken { "Give 100 MB Back" } else { "Take 100 MB" }, ButtonKind::Outlined, true, move |s: &mut S| {
        let page = get_mut(s);
        page.taken = if page.taken.is_empty() { vec![1; 100 << 20] } else { Vec::new() };
    });
    let status_bar = row().w_full().h(30.0).px(8.0).center_y().justify_end().border(1.0, t.global_colors.borders.normal).child(indicator);
    col().w_full().gap(12.0)
        .child(body("The status bar below says how much memory and CPU this showcase uses. It reads both every two seconds while you can see it. \
                     Keep the pointer on the text to see what the numbers mean."))
        .child(row().gap(8.0).child(memory).child(button(s, t, "us_cpu", "Work for 5 Seconds", ButtonKind::Outlined, true, |_: &mut S| work())))
        .child(status_bar)
}

pub fn popup<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &UsagePage) -> Option<El> { usage_tooltip(s, cx, t, &get(s).indicator) }
