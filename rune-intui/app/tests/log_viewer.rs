//! The log viewer, driven without a window.
use log::{Level, Log, Record};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col};
use ruwel::{AccessibilityValue, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::Embedded, theme::{AppTexts, LogViewerTexts, Plural, Texts}};
use ruwel_app::log_viewer::{LIST, LogViewer, log_viewer, log_viewer_popup};
use ruwel_app_core::{logs::{Config, Logs}, redact::Redactor};
use ruwel_test::{TestWindow, Ui, text};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering::Relaxed}};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, viewer: LogViewer, logs: Logs, chatty: bool, built: AtomicUsize, theme: Theme }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

const SIZE: (f32, f32) = (700.0, 500.0);
const NONE: Mods = Mods::NONE;
const MULTI: Mods = if cfg!(target_os = "macos") { Mods { logo: true, ..Mods::CMD } } else { Mods { cmd: true, ..Mods::CTRL } };

fn view(s: &App, cx: &mut Cx<App>) -> El {
    s.built.fetch_add(1, Relaxed);
    if s.chatty { send(&s.logs, Level::Info, "the view was built") }
    let t = &s.theme;
    col().w_full().h_full().fill(t.global_colors.panel_background).child(log_viewer(s, cx, t, &s.icons, cx.env().scale, |s: &App| &s.viewer, |s: &mut App| &mut s.viewer))
        .children(log_viewer_popup(s, cx, t, |s: &App| &s.viewer, |s: &mut App| &mut s.viewer))
}

fn send(logs: &Logs, level: Level, message: &str) { logs.log(&Record::builder().level(level).target("notes::sync").args(format_args!("{message}")).build()) }

fn logs(memory: usize) -> Logs { Logs::new(Config::default().redactor(Redactor::none()).level(log::LevelFilter::Trace).memory(memory)) }

fn open(logs: &Logs) -> Runtime<App> { open_in(logs, Theme::light()) }

fn open_in(logs: &Logs, theme: Theme) -> Runtime<App> {
    let mut rt = ruwel::fonts::runtime(app(logs, theme), view, SIZE, Env::new(false, 2.0));
    rt.poll = Some(|s, _, tx| s.viewer.poll(tx));
    settle(&mut rt);
    rt
}
fn app(logs: &Logs, theme: Theme) -> App {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    App { ix: Ix::default(), scrolls: Scrolls::default(), icons, viewer: LogViewer::new(logs.clone()), logs: logs.clone(), chatty: false, built: AtomicUsize::new(0), theme }
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

fn numbered(count: usize) -> Logs {
    let logs = logs(4_000_000);
    for n in 0..count { send(&logs, Level::Info, &format!("record {n}.")) }
    logs
}

/// The texts in view, from the top.
fn texts(rt: &Runtime<App>) -> Vec<String> {
    let list = rect(rt, LIST);
    let mut texts: Vec<_> = rt.elements().into_iter().filter(|e| e.rect[1] >= list[1] - 0.5 && e.rect[1] + e.rect[3] <= list[1] + list[3] + 0.5).filter_map(|e| Some((e.rect[1], e.text?))).collect();
    texts.sort_by(|a, b| a.0.total_cmp(&b.0));
    texts.into_iter().map(|(_, text)| text).collect()
}
fn messages(rt: &Runtime<App>) -> Vec<String> { texts(rt).into_iter().filter(|text| text.ends_with('.')).collect() }
fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect }

fn row_at(rt: &Runtime<App>, message: &str) -> (f32, f32) {
    let list = rect(rt, LIST);
    let [x, y, _, h] = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(message) && e.rect[1] < list[1] + list[3]).unwrap_or_else(|| panic!("no row {message:?}")).rect;
    (x + 5.0, y + h / 2.0)
}

fn press(rt: &mut Runtime<App>, (x, y): (f32, f32), mods: Mods) {
    rt.physical_input(rune::PhysicalInput::Modifiers(mods));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.01);
    rt.pointer_up(x, y);
    rt.physical_input(rune::PhysicalInput::Modifiers(NONE));
    settle(rt);
}
fn click(rt: &mut Runtime<App>, message: &str, mods: Mods) { let at = row_at(rt, message); press(rt, at, mods) }
fn key(rt: &mut Runtime<App>, key: Key, mods: Mods) { rt.key(KeyEvent { key, mods }); settle(rt) }

fn wheel(rt: &mut Runtime<App>, dy: f32) {
    let [x, y, w, h] = rect(rt, LIST);
    rt.wheel(x + w / 2.0, y + h / 2.0, dy);
    settle(rt);
}

fn type_in_filter(rt: &mut Runtime<App>, text: &str) {
    let [x, y, w, h] = rect(rt, "log_viewer.filter");
    press(rt, (x + w / 2.0, y + h / 2.0), NONE);
    for c in text.chars() { key(rt, Key::Text(c.to_string()), NONE) }
}

#[test]
fn it_opens_at_the_newest_record_and_stays_there() {
    let logs = numbered(1000);
    let mut rt = open(&logs);
    assert_eq!(messages(&rt).last().unwrap(), "record 999.");
    for n in 1000..1100 { send(&logs, Level::Info, &format!("record {n}.")); rt.frame(1.0 / 60.0); }
    settle(&mut rt);
    let shown = messages(&rt);
    assert_eq!(shown.last().unwrap(), "record 1099.");
    assert_eq!(shown.len(), shown.iter().collect::<std::collections::BTreeSet<_>>().len(), "each row once");
}

#[test]
fn it_stays_where_the_user_scrolled_to_and_follows_again_at_the_end() {
    let logs = numbered(1000);
    let mut rt = open(&logs);
    wheel(&mut rt, 500.0);
    let before = messages(&rt);
    assert_ne!(before.last().unwrap(), "record 999.");
    for n in 1000..1100 { send(&logs, Level::Info, &format!("record {n}.")); rt.frame(1.0 / 60.0); }
    settle(&mut rt);
    assert_eq!(messages(&rt), before);
    wheel(&mut rt, -100_000.0);
    assert_eq!(messages(&rt).last().unwrap(), "record 1099.");
    send(&logs, Level::Info, "one more.");
    settle(&mut rt);
    assert_eq!(messages(&rt).last().unwrap(), "one more.");
}

#[test]
fn old_records_go_while_the_user_reads_newer_ones() {
    let logs = logs(100_000);
    for n in 0..2000 { send(&logs, Level::Info, &format!("record {n}.")) }
    let mut rt = open(&logs);
    wheel(&mut rt, 1000.0);
    let before = messages(&rt);
    let oldest = logs.oldest();
    for n in 2000..2300 { send(&logs, Level::Info, &format!("record {n}.")); rt.frame(1.0 / 60.0); }
    settle(&mut rt);
    assert!(logs.oldest() > oldest + 200, "the memory was full");
    assert_eq!(messages(&rt), before);
    // What it keeps longer than the logs is at most a sixteenth.
    wheel(&mut rt, 1_000_000.0);
    let first: u64 = messages(&rt)[0].trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap();
    let kept = 2300 - logs.oldest();
    assert!(first <= logs.oldest() && logs.oldest() - first <= kept / 15, "{first} {}", logs.oldest());
}

/// The list can be as long as before, with other rows.
#[test]
fn old_records_go_in_the_same_frame_as_many_new_ones_come() {
    let logs = logs(100_000);
    for n in 0..2000 { send(&logs, Level::Info, &format!("record {n}.")) }
    let mut rt = open(&logs);
    wheel(&mut rt, 1000.0);
    let (before, oldest) = (messages(&rt), logs.oldest());
    for n in 2000..2300 { send(&logs, Level::Info, &format!("record {n}.")) }
    settle(&mut rt);
    assert!(logs.oldest() > oldest + 200, "the memory was full");
    assert_eq!(messages(&rt), before);
}

#[test]
fn the_filters_go_together_and_a_new_record_must_pass_them_too() {
    let logs = logs(4_000_000);
    for (level, message) in [(Level::Error, "Disk full."), (Level::Warn, "disk slow."), (Level::Info, "disk found."), (Level::Error, "No network.")] { send(&logs, level, message) }
    let mut rt = open(&logs);
    type_in_filter(&mut rt, "DISK");
    assert_eq!(messages(&rt), ["Disk full.", "disk slow.", "disk found."]);
    let [x, y, w, h] = rect(&rt, "log_viewer.level");
    press(&mut rt, (x + w / 2.0, y + h / 2.0), NONE);
    key(&mut rt, Key::End, NONE);
    key(&mut rt, Key::Up, NONE);
    key(&mut rt, Key::Enter, NONE);
    assert_eq!(messages(&rt), ["Disk full.", "disk slow."], "warnings and errors");
    send(&logs, Level::Info, "disk is back.");
    send(&logs, Level::Error, "Disk broken.");
    settle(&mut rt);
    assert_eq!(messages(&rt), ["Disk full.", "disk slow.", "Disk broken."]);
}

#[test]
fn the_target_is_searched_too() {
    let logs = numbered(3);
    let mut rt = open(&logs);
    type_in_filter(&mut rt, "Sync");
    assert_eq!(messages(&rt).len(), 3);
    type_in_filter(&mut rt, "x");
    assert_eq!(messages(&rt).len(), 0);
}

#[test]
fn a_record_that_was_found_is_in_view_when_the_filter_goes() {
    let logs = numbered(1000);
    let mut rt = open(&logs);
    type_in_filter(&mut rt, "cord 300.");
    click(&mut rt, "record 300.", NONE);
    let [x, y, w, h] = rect(&rt, "log_viewer.filter.clear");
    press(&mut rt, (x + w / 2.0, y + h / 2.0), NONE);
    let shown = messages(&rt);
    for message in ["record 299.", "record 300.", "record 301."] { assert!(shown.iter().any(|m| m == message), "{shown:?}") }
}

#[test]
fn many_records_are_selected_and_copied_as_in_the_file() {
    let logs = logs(4_000_000);
    for message in ["one.", "two\nlines.", "three.", "four."] { send(&logs, Level::Warn, message) }
    let lines: Vec<String> = logs.records_from(0).iter().map(|r| r.to_string()).collect();
    let mut rt = open(&logs);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    let copied = |rt: &mut Runtime<App>| { key(rt, Key::Command('c'), MULTI); clipboard.text().map(|t| t.to_string()).unwrap_or_default() };
    click(&mut rt, "one.", NONE);
    click(&mut rt, "four.", MULTI);
    assert_eq!(copied(&mut rt), [&*lines[0], &lines[3]].join("\n"));
    click(&mut rt, "two", NONE);
    click(&mut rt, "three.", Mods::SHIFT);
    assert_eq!(copied(&mut rt), "two\n\tlines.|three.".split('|').zip(&lines[1..]).map(|(end, line)| { assert!(line.ends_with(end)); line.as_str() }).collect::<Vec<_>>().join("\n"));
    key(&mut rt, Key::Command('a'), MULTI);
    assert_eq!(copied(&mut rt), lines.join("\n"));
    click(&mut rt, "three.", NONE);
    let [x, y, w, h] = rect(&rt, "log_viewer.copy");
    press(&mut rt, (x + w / 2.0, y + h / 2.0), NONE);
    assert_eq!(clipboard.text().unwrap().to_string(), lines[2]);
}

#[test]
fn a_hidden_record_is_not_copied() {
    let logs = numbered(3);
    let mut rt = open(&logs);
    click(&mut rt, "record 0.", NONE);
    click(&mut rt, "record 2.", Mods::SHIFT);
    type_in_filter(&mut rt, "cord 1.");
    let record = logs.records_from(1)[0].to_string();
    assert_eq!(rt.state.viewer.selected_text(), record);
    let [x, y, w, h] = rect(&rt, "log_viewer.filter.clear");
    press(&mut rt, (x + w / 2.0, y + h / 2.0), NONE);
    assert_eq!(rt.state.viewer.selected_text(), record, "what was hidden is not selected again");
}

/// As in Jewel's lists, the place where the keys start goes to the record that was selected first.
#[test]
fn another_selected_record_is_shown_whole_when_the_last_one_goes() {
    let mut rt = open(&numbered(9));
    let whole = |rt: &Runtime<App>| rt.elements().iter().find_map(|e| e.text.as_deref()?.split_once("sync: ").map(|(_, text)| text.to_owned()));
    click(&mut rt, "record 5.", NONE);
    for n in [2, 7] { click(&mut rt, &format!("record {n}."), MULTI) }
    assert_eq!(whole(&rt).unwrap(), "record 7.");
    click(&mut rt, "record 7.", MULTI);
    assert_eq!(whole(&rt).unwrap(), "record 5.");
    type_in_filter(&mut rt, "cord 2.");
    assert_eq!(whole(&rt).unwrap(), "record 2.", "a filter hides the one that was whole");
    let [x, y, w, h] = rect(&rt, "log_viewer.filter.clear");
    press(&mut rt, (x + w / 2.0, y + h / 2.0), NONE);
    click(&mut rt, "record 4.", MULTI);
    click(&mut rt, "record 4.", MULTI);
    key(&mut rt, Key::Down, NONE);
    assert_eq!(whole(&rt).unwrap(), "record 3.", "the keys start there too");
}

#[test]
fn the_filter_keeps_its_name_for_screen_readers_when_it_has_text() {
    let mut rt = open(&numbered(1));
    type_in_filter(&mut rt, "x");
    fn inputs(node: &serde_json::Value, found: &mut Vec<serde_json::Value>) {
        if node["role"] == "text-input" { found.push(node["name"].clone()) }
        node["children"].as_array().into_iter().flatten().for_each(|child| inputs(child, found));
    }
    let mut found = Vec::new();
    inputs(&rt.accessibility_value(), &mut found);
    assert_eq!(found, ["Filter"]);
}

#[test]
fn the_keys_move_the_selection_and_end_follows_again() {
    let logs = numbered(1000);
    let mut rt = open(&logs);
    let selected = |rt: &Runtime<App>| rt.state.viewer.selected_text().rsplit("sync: ").next().unwrap().to_owned();
    press(&mut rt, (rect(&open(&logs), LIST)[0] + 50.0, 60.0), NONE);
    key(&mut rt, Key::Home, NONE);
    assert_eq!(selected(&rt), "record 0.");
    assert_eq!(messages(&rt)[0], "record 0.");
    for _ in 0..30 { key(&mut rt, Key::Down, NONE) }
    assert_eq!(selected(&rt), "record 30.");
    assert!(messages(&rt).contains(&"record 30.".into()));
    key(&mut rt, Key::End, NONE);
    assert_eq!(selected(&rt), "record 999.");
    send(&logs, Level::Info, "one more.");
    settle(&mut rt);
    assert_eq!(messages(&rt).last().unwrap(), "one more.");
}

#[test]
fn the_arrow_keys_start_at_the_newest_record_in_view() {
    let logs = numbered(1000);
    let mut rt = open(&logs);
    type_in_filter(&mut rt, "");
    key(&mut rt, Key::Tab, NONE);
    key(&mut rt, Key::Up, NONE);
    assert!(rt.state.viewer.selected_text().ends_with("record 999."), "{:?}", rt.state.viewer.selected_text());
}

#[test]
fn a_long_message_is_one_row_and_whole_below_it() {
    let logs = logs(4_000_000);
    let long = format!("start {} end", "x".repeat(3000));
    send(&logs, Level::Error, "failed.\n  at a\n  at b\n");
    send(&logs, Level::Info, &long);
    let mut rt = open(&logs);
    assert!(texts(&rt).contains(&"+2 lines".into()), "{:?}", texts(&rt));
    let whole = |rt: &Runtime<App>, what: &str| rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.contains(what)));
    assert!(!whole(&rt, "  at b") && !whole(&rt, " end"));
    click(&mut rt, "failed.", NONE);
    assert!(whole(&rt, "failed.\n  at a\n  at b"));
    key(&mut rt, Key::Down, NONE);
    assert!(whole(&rt, " end") && !whole(&rt, "  at b"));
}

/// Runs the app as Rune does: a frame for each wake.
fn frames_for(rt: &mut Runtime<App>, wakes: &AtomicUsize) -> usize {
    let mut frames = 0;
    while wakes.swap(0, Relaxed) > 0 && frames < 100 { rt.frame(1.0 / 60.0); frames += 1; }
    frames
}

#[test]
fn new_records_wake_the_app_once_and_a_view_that_logs_comes_to_rest() {
    let logs = numbered(10);
    let mut rt = open(&logs);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    rt.state.viewer.set_waker(move || { counter.fetch_add(1, Relaxed); });
    settle(&mut rt);
    std::thread::scope(|scope| { scope.spawn(|| for n in 10..500 { send(&logs, Level::Info, &format!("record {n}.")) }); });
    assert_eq!(wakes.load(Relaxed), 1);
    assert_eq!(frames_for(&mut rt, &wakes), 1);
    assert_eq!(messages(&rt).last().unwrap(), "record 499.");

    rt.state.chatty = true;
    std::thread::scope(|scope| { scope.spawn(|| send(&logs, Level::Info, "last.")); });
    let frames = frames_for(&mut rt, &wakes);
    assert!((1..5).contains(&frames), "{frames}");
}

#[test]
fn a_record_that_the_filters_hide_builds_nothing() {
    let logs = numbered(10);
    let mut rt = open(&logs);
    type_in_filter(&mut rt, "record");
    rt.state.built.store(0, Relaxed);
    send(&logs, Level::Info, "hidden.");
    settle(&mut rt);
    assert_eq!(rt.state.built.load(Relaxed), 0);
    send(&logs, Level::Info, "record 10.");
    settle(&mut rt);
    assert_eq!(rt.state.built.load(Relaxed), 1);
}

/// The least contrast of normal text in WCAG 2 is 4.5 to 1. Jewel's colour for errors has 4.17 on the light panel and
/// 3.75 on the dark one, so an error is checked only in a selected row.
#[test]
fn the_level_can_be_read_also_in_a_selected_row() {
    for t in [Theme::light(), Theme::dark()] {
        for (level, name, message) in [(Level::Warn, "WARN", "disk slow."), (Level::Error, "ERROR", "Disk full.")] {
            let logs = logs(4_000_000);
            send(&logs, level, message);
            let mut rt = open_in(&logs, t.clone());
            let contrast = |rt: &Runtime<App>| {
                let [level, message] = [name, message].map(|text| rt.elements().into_iter().find(|e| e.text.as_deref() == Some(text)).unwrap());
                let (x, y) = (message.rect[0], message.rect[1] + message.rect[3] / 2.0);
                let holds = |e: &rune::ElementInfo| x >= e.rect[0] && x < e.rect[0] + e.rect[2] && y >= e.rect[1] && y < e.rect[1] + e.rect[3];
                let fill = rt.elements().into_iter().filter(|e| holds(e)).map(|e| e.fill).rfind(|fill| fill.a == 1.0).unwrap_or(t.global_colors.panel_background);
                // `Color` is in linear light.
                let light = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b + 0.05;
                let (a, b) = (light(fill), light(level.text_color.unwrap()));
                (a.max(b) / a.min(b), fill.hex())
            };
            let normal = contrast(&rt);
            click(&mut rt, message, NONE);
            let selected = contrast(&rt);
            assert_ne!(normal.1, selected.1, "the click selects the row");
            assert!(level == Level::Error || normal.0 >= 4.5, "{name}: {normal:?}");
            assert!(selected.0 >= 4.5, "{name}, dark {}: {selected:?}", t.is_dark);
        }
    }
}

#[test]
fn the_app_translates_the_viewer() {
    let logs = logs(4_000_000);
    send(&logs, Level::Error, "failed.\n  at a");
    send(&logs, Level::Warn, "slow.\n  at a\n  at b");
    let log_viewer = LogViewerTexts {
        all_levels: "Tutti i livelli".into(), debug_and_up: "Da debug in su".into(), info_and_up: "Da info in su".into(), warnings_and_errors: "Avvisi ed errori".into(),
        errors: "Solo errori".into(), filter: "Filtra".into(), copy: "Copia".into(), records: "Registro".into(),
        more_lines: Plural { one: Some("+{count} riga".into()), ..Plural::new("+{count} righe") }, select_record: "Seleziona una voce per leggerla tutta.".into(),
    };
    let app = app(&logs, Theme::light().with_texts(Texts { app: AppTexts { language: "it".into(), log_viewer, ..AppTexts::default() }.into(), ..Texts::default() }));
    let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_with(app, view, |mut rt| { rt.poll = Some(|s, _, tx| s.viewer.poll(tx)); rt });
    let said = |ui: &Ui<App>, said: &str| ui.has(text(said)) || ui.rt.elements().iter().any(|e| e.label.as_deref() == Some(said));
    for text in ["Tutti i livelli", "Filtra", "Copia", "Registro", "+1 riga", "+2 righe", "Seleziona una voce per leggerla tutta."] { assert!(said(&ui, text), "{text}"); }
    ui.click("log_viewer.level");
    for text in ["Da debug in su", "Da info in su", "Avvisi ed errori", "Solo errori"] { assert!(said(&ui, text), "{text}"); }
}
