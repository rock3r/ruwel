//! The indicator of the memory and the CPU, driven without a window, with readings that the test makes up.
use rune::{App, AppSpec, Color, Cx, El, Env, Runtime, col, render::Kind, row};
use ruwel::{HasIx, Ix, Theme, popup::headless_host, theme::{AppTexts, Plural, Texts, UsageTexts}};
use ruwel_app::usage::{INDICATOR, TOOLTIP, UsageIndicator, usage_indicator, usage_tooltip};
use ruwel_app_core::usage::{Usage, cores};
use ruwel_test::{TestWindow, Ui, text};
use std::{cell::Cell, rc::Rc, time::Duration};

/// What the process uses, and how many times the indicator asked.
#[derive(Default)]
struct Process { memory: Cell<u64>, cpu: Cell<Duration>, reads: Cell<u32>, unknown: Cell<bool> }

struct State { ix: Ix, usage: UsageIndicator, shown: bool, dark: bool, views: Cell<u32>, texts: AppTexts }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
type Rt = Runtime<State>;

const MB: u64 = 1 << 20;
fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.views.set(s.views.get() + 1);
    let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    col().w_full().h_full().fill(t.global_colors.panel_background).justify_end()
        .child(row().key("bar").w_full().h(30.0).center_y().justify_end().children(s.shown.then(|| usage_indicator(&t, &s.usage, |s: &mut State| &mut s.usage)).flatten()))
        .children(usage_tooltip(s, cx, &t, &s.usage))
}

// An app makes its first state with a plain function. Each test has a thread of its own.
thread_local! { static PROCESS: Rc<Process> = Rc::default(); }
fn process() -> Rc<Process> { PROCESS.with(Rc::clone) }

fn state() -> State {
    let process = process();
    let read = move || {
        process.reads.set(process.reads.get() + 1);
        (!process.unknown.get()).then(|| Usage { memory: process.memory.get(), cpu: process.cpu.get() })
    };
    State { ix: Ix::default(), usage: UsageIndicator::new(read), shown: true, dark: false, views: Cell::new(0), texts: AppTexts::default() }
}

fn app() -> App<State> {
    let poll = |s: &mut State, _, tx: &mut rune::Tx| { let presses = s.ix.presses; s.usage.poll(&theme(s.dark).tooltip, presses, tx) };
    ruwel::fonts::app(AppSpec { poll: Some(poll), ..AppSpec::new("Test", (600.0, 300.0), state, view) })
}
fn start() -> Rt {
    let mut rt = app().headless_runtime((600.0, 300.0), Env::new(false, 2.0));
    headless_host(&mut rt);
    run(&mut rt, 0.2);
    rt
}
/// Lets this much time go by.
fn run(rt: &mut Rt, seconds: f32) { for _ in 0..(seconds * 60.0).round() as u32 { rt.frame(1.0 / 60.0); } }
fn shown(rt: &Rt) -> Option<String> { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(INDICATOR)).and_then(|e| e.text) }

/// A window with either popup host.
fn open() -> Ui<State> { TestWindow::new(600.0, 300.0).open_app(app()) }
/// Keeps the pointer on the indicator until the tooltip shows, which has these two lines.
#[track_caller]
fn tooltip_says(ui: &mut Ui<State>, lines: [String; 2]) {
    ui.hover(INDICATOR);
    ui.advance(1.5);
    let [first, second] = lines.map(|line| ui.get(text(line).inside(TOOLTIP)).bounds[1]);
    assert!(first < second, "{first} {second}");
}

#[test]
fn the_text_has_the_memory_and_the_share_of_the_whole_computer() {
    let process = process();
    process.memory.set(312 * MB + MB / 3);
    let mut rt = start();
    assert_eq!(shown(&rt).as_deref(), Some("312 MB"), "one reading is no load");
    // A quarter of the computer for two seconds, on any number of cores.
    process.cpu.set(Duration::from_secs(2).mul_f64(cores() as f64 / 4.0));
    process.memory.set(1536 * MB);
    run(&mut rt, 2.0);
    assert_eq!(shown(&rt).as_deref(), Some("1.5 GB · 25%"));
    run(&mut rt, 2.0);
    assert_eq!(shown(&rt).as_deref(), Some("1.5 GB · 0%"), "since the last reading, not since the start");
}

#[test]
fn it_reads_and_draws_only_as_often_as_it_must() {
    let process = process();
    process.memory.set(100 * MB);
    let mut rt = start();
    run(&mut rt, 2.0);
    let (reads, views) = (process.reads.get(), rt.state.views.get());
    assert!(rt.wake_deadline().is_some(), "an app that draws nothing else must wake for the next reading");
    run(&mut rt, 10.0);
    assert_eq!(process.reads.get() - reads, 5, "each two seconds");
    assert_eq!(rt.state.views.get(), views, "the text is the same");
    process.memory.set(101 * MB);
    run(&mut rt, 2.0);
    assert_eq!(rt.state.views.get(), views + 1);

    // Nothing wakes the app while nobody can see the text.
    let stops = |rt: &mut Rt, process: &Process, why: &str| {
        run(rt, 0.1);
        let reads = process.reads.get();
        assert_eq!(rt.wake_deadline(), None, "{why}");
        run(rt, 10.0);
        assert_eq!(process.reads.get(), reads, "{why}");
    };
    rt.set_live_visible(false);
    stops(&mut rt, &process, "the window is hidden");
    rt.set_live_visible(true);
    process.memory.set(102 * MB);
    process.cpu.set(Duration::from_secs(1000));
    run(&mut rt, 0.1);
    assert_eq!(shown(&rt).as_deref(), Some("102 MB"), "the time in the background doesn't count");
    run(&mut rt, 2.0);
    assert_eq!(shown(&rt).as_deref(), Some("102 MB · 0%"));

    rt.update(|s, _| s.shown = false);
    stops(&mut rt, &process, "the app took the text away");
}

#[test]
fn a_system_that_does_not_say_has_no_indicator() {
    let process = process();
    process.unknown.set(true);
    let mut rt = start();
    run(&mut rt, 3.0);
    assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some(INDICATOR)).count(), 0);
    assert_eq!(rt.wake_deadline(), None);
}

#[test]
fn the_tooltip_explains_the_numbers() {
    let process = process();
    process.memory.set(312 * MB);
    let mut ui = open();
    process.cpu.set(Duration::from_secs(1));
    ui.advance(2.0);
    let cores = cores();
    tooltip_says(&mut ui, ["Memory that only this app uses: 312 MB".to_owned(), format!("CPU: 0.5 of {cores} cores, {:.0}% of this computer", 50.0 / cores as f64)]);
}

/// IntelliJ's status bar has its texts in the small font, in the colour of a label.
#[test]
fn it_looks_like_the_other_texts_of_a_status_bar() {
    let process = process();
    process.memory.set(312 * MB);
    let mut rt = start();
    for dark in [false, true] {
        rt.update(|s, _| s.dark = dark);
        run(&mut rt, 0.2);
        let rects: Vec<_> = ["bar", INDICATOR].iter().map(|key| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(*key)).unwrap().rect).collect();
        let [bar, text] = [rects[0], rects[1]];
        assert!((text[1] + text[3] / 2.0 - bar[1] - bar[3] / 2.0).abs() <= 0.5, "{text:?} in the middle of {bar:?}");
        assert_eq!(text[0] + text[2], 600.0, "at the end");
        let encoded = rune::color::srgb_encode;
        let mut letters: Vec<_> = rt.instances.iter().filter(|i| i.kind() == Some(Kind::Glyph)).map(|i| i.fill.map(|v| (v * 255.0).round() as u8)).collect();
        letters.dedup();
        let Color { r, g, b, a } = theme(dark).content_color;
        assert_eq!(letters, [[encoded(r), encoded(g), encoded(b), a].map(|v| (v * 255.0).round() as u8)]);
    }
}

#[test]
fn the_app_translates_the_text_and_the_tooltip() {
    let process = process();
    process.memory.set(1536 * MB);
    let mut ui = open();
    ui.update(|s, _| s.texts = AppTexts {
        language: "fr".into(),
        usage: UsageTexts {
            short: "{share} ; {memory}".into(), memory: "Mémoire : {memory}".into(), cpu: Plural::new("Processeur : {busy} sur {count}, {share}"),
            megabytes: "{number} Mo".into(), gigabytes: "{number} Go".into(), percent: "{number} %".into(),
        },
        ..AppTexts::default()
    });
    // One core for two seconds. The clock runs a little longer, and 1.0 and its share of the computer are far from where they round.
    process.cpu.set(Duration::from_secs(2));
    ui.advance(2.0);
    let share = format!("{:.0} %", 100.0 / cores() as f64);
    assert_eq!(shown(&ui.rt), Some(format!("{share} ; 1,5 Go")));
    let lines = ["Mémoire : 1,5 Go".to_owned(), format!("Processeur : 1,0 sur {}, {share}", cores())];
    let label = ui.get(INDICATOR).info.label;
    assert_eq!(label, Some(lines.join(". ")));
    tooltip_says(&mut ui, lines);
    process.memory.set(300 * MB);
    ui.advance(2.0);
    assert!(shown(&ui.rt).unwrap().ends_with("300 Mo"));
}
