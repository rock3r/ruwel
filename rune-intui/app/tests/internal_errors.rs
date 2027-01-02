//! What the app does after a panic of a handler or a view, driven without a window. The panics here are real.
use rune::{AppSpec, CloseResponse, Cx, El, Env, Runtime, TextEdit, Tx, col, row, text};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, button::button_tx, icons::Embedded, theme::{AppTexts, InternalErrorTexts, Texts}, text_field::TextField};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel_app::{
    bug_report::{self, BugReport, ERROR_PAGE, bug_report_dialog, caught, error_page, notify_error},
    notifications::{self, Balloons, balloon_key, balloons},
};
use ruwel_app_core::{
    crash::{Config, Crashes},
    notifications::{Group, Muted, NotificationId, Notifications, Show},
    redact::Redactor,
};
use ruwel_test::{TestWindow, Ui};
use std::{cell::Cell, fs, panic, path::PathBuf, sync::{Arc, Mutex, MutexGuard}};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport, notes: Balloons<App>, field: TextEdit, saved: u32, clicks: u32, breaks: Cell<u32>, lines: usize, dark: bool, texts: AppTexts, dialog: bool, dialog_breaks: Cell<u32> }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
type Rt = Runtime<App>;

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = theme(s);
    if s.breaks.get() > 0 {
        s.breaks.set(s.breaks.get() - 1);
        panic!("the view broke{}", "\n".repeat(s.lines - 1));
    }
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .child(row().gap(8.0)
            .child(TextField::new("field").on_edit(|s: &mut App| &mut s.field).view(s, &t, &s.field).w(200.0))
            .child(button(s, &t, "fine", "Fine", ButtonKind::Outlined, true, |s: &mut App| s.clicks += 1))
            .child(button_tx(s, &t, "bad", "Bad", ButtonKind::Outlined, true, |s: &mut App, tx| {
                tx.copy("not finished");
                s.saved += 1;
                panic!("the handler broke")
            })))
        .child(text(format!("Clicks: {}", s.clicks)).color(t.content_color))
        .children(balloons(s, cx, &t, &s.icons, |s| &s.notes, |s| &mut s.notes))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
        .children(s.dialog.then(|| dialog_view(s, cx, &t, DialogSpec::new("dialog", "Settings", 300.0), |s: &mut App, tx| { s.dialog = false; closed(s, tx) }, in_dialog, |s, _| vec![
            button(s, &theme(s), "dialog_fine", "Apply", ButtonKind::Outlined, true, |s: &mut App| s.clicks += 1),
            button(s, &theme(s), "dialog_bad", "Break", ButtonKind::Outlined, true, |s: &mut App| { s.saved += 1; panic!("the dialog's handler broke") }),
        ])))
}
fn in_dialog(s: &App, _: &Cx<App>) -> El {
    if s.dialog_breaks.get() > 0 {
        s.dialog_breaks.set(s.dialog_breaks.get() - 1);
        panic!("the dialog's view broke");
    }
    col()
}
fn theme(s: &App) -> Theme { if s.dark { Theme::dark() } else { Theme::light() }.with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() }) }

/// The hook of this app, in a folder of its own. The hook is one for the whole program, so one test runs at a time.
struct Hook { crashes: Crashes, dir: PathBuf, _one: MutexGuard<'static, ()> }

impl Hook {
    fn new(name: &str) -> Self {
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock().unwrap_or_else(|error| error.into_inner());
        let dir = std::env::temp_dir().join(format!("ruwel-errors-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = panic::take_hook();
        Self { crashes: Crashes::install(Config::new(&dir, "Notes 1.4")), dir, _one: one }
    }

    /// The start of the name of each report.
    fn files(&self) -> Vec<String> {
        let mut files: Vec<_> = fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|file| file.file_name().into_string().unwrap()).collect();
        files.sort();
        files.iter().map(|name| name.split('-').next().unwrap().to_owned()).collect()
    }

    fn start(&self) -> Rt { self.start_in(false) }

    fn start_in(&self, dark: bool) -> Rt {
        let mut rt = Self::app().headless_runtime((900.0, 700.0), Env::new(dark, 2.0));
        self.set_up(&mut rt.state);
        rt.state.dark = dark;
        settle(&mut rt);
        rt
    }

    /// A window with either popup host.
    fn open(&self) -> Ui<App> {
        let mut ui = TestWindow::new(900.0, 700.0).open_app(Self::app());
        self.set_up(&mut ui.rt.state);
        ui.settle();
        ui
    }

    fn set_up(&self, s: &mut App) { s.report = BugReport::new("Notes", Vec::new).redactor(Redactor::none()).crashes(&self.crashes) }

    fn app() -> rune::App<App> {
        let state = || App {
            ix: Ix::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(), scrolls: Scrolls::default(),
            report: BugReport::new("Notes", Vec::new),
            notes: Balloons::new(Notifications::new([Group::new("errors", "Internal errors", Show::Sticky)], Muted::default()), |_, _| {}),
            field: TextEdit::default(), saved: 0, clicks: 0, breaks: Cell::new(0), lines: 1, dark: false, texts: AppTexts::ENGLISH, dialog: false, dialog_breaks: Cell::new(0),
        };
        let poll = |s: &mut App, _, tx: &mut Tx| notifications::poll(s, tx, &AppTexts::ENGLISH, |s| &mut s.notes) | s.report.poll(tx, &AppTexts::ENGLISH);
        ruwel::fonts::app(AppSpec { poll: Some(poll), ..AppSpec::new("Notes", (900.0, 700.0), state, view) })
            .recover_panics_with(|s, panic, cx| error_page(s, panic, cx, &theme(s), |s| &s.report, |s| &mut s.report))
            .on_panic(|s, panic, tx| if caught(s, panic, tx, &s.texts.clone(), |s| &mut s.report) {
                notify_error(&mut s.notes.notifications, "errors", tx, &s.texts, |s: &mut App| &mut s.report);
            })
    }
}

impl Drop for Hook { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }

fn settle(rt: &mut Rt) { for _ in 0..5 { rt.frame(1.0 / 60.0); } }
/// A panic soon after another one is a repeated one.
fn later(rt: &mut Rt) { rt.frame(6.0); settle(rt); }
#[track_caller]
fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn texts(rt: &Rt) -> Vec<String> { rt.elements().into_iter().filter_map(|e| e.text.as_deref().map(str::to_owned)).collect() }
fn says(rt: &Rt, words: &str) -> bool { texts(rt).iter().any(|text| text.contains(words)) }
fn balloon(rt: &Rt, id: u64) -> bool { rt.find(&balloon_key(NotificationId(id))).is_some() }

#[test]
fn the_app_goes_on_after_a_panic_in_a_handler() {
    let hook = Hook::new("handler");
    let mut rt = hook.start();
    click(&mut rt, "field");
    rt.paste("A note");
    settle(&mut rt);
    click(&mut rt, "bad");
    assert!(rt.find(ERROR_PAGE).is_none() && balloon(&rt, 0), "{:?}", texts(&rt));
    assert!(says(&rt, "Something went wrong") && says(&rt, "What you did last may not be finished."));
    assert_eq!((rt.state.saved, rt.copy_request.is_none()), (1, true), "the state keeps what the handler did before, but what it asked for doesn't happen");
    assert_eq!(rt.state.field.text, "A note");
    assert_eq!(hook.files(), ["panic"], "it did not stop the app");
    click(&mut rt, "fine");
    assert_eq!(rt.state.clicks, 1, "the first click after it works");
    assert!(hook.crashes.found().is_empty());
}

#[test]
fn the_notification_opens_the_bug_report_with_all_errors() {
    let hook = Hook::new("report");
    let mut ui = hook.open();
    ui.click("bad");
    // A panic soon after another one is a repeated one.
    ui.advance(6.0);
    ui.click("bad");
    assert!(!balloon(&ui.rt, 0) && balloon(&ui.rt, 1), "one balloon is enough");
    ui.click(notifications::action_key(NotificationId(1), 0));
    assert!(ui.rt.state.report.is_open() && !balloon(&ui.rt, 1));
    assert_eq!(ui.tree().matches("list-item \"panic-").count(), 2, "{}", ui.tree());
}

#[test]
fn a_view_that_breaks_once_comes_back_by_itself() {
    let hook = Hook::new("once");
    let mut rt = hook.start();
    rt.update(|s, _| s.breaks.set(1));
    settle(&mut rt);
    assert!(rt.find(ERROR_PAGE).is_none() && rt.find("fine").is_some() && balloon(&rt, 0));
    assert_eq!(hook.files(), ["panic"]);
}

#[test]
fn a_view_that_stays_broken_shows_the_page_until_a_reload() {
    let hook = Hook::new("broken");
    let mut rt = hook.start();
    rt.update(|s, _| s.breaks.set(2));
    settle(&mut rt);
    assert!(rt.find(ERROR_PAGE).is_some() && rt.find("fine").is_none());
    for words in ["Something keeps going wrong in Notes", "the view broke", "If you close Notes now"] { assert!(says(&rt, words), "{words}: {:?}", texts(&rt)) }
    assert!(rt.take_announcements().iter().any(|said| said.0.contains("keeps going wrong")));
    assert_eq!(rt.state.ix.focused.as_deref(), Some("error_page.reload"));
    click(&mut rt, "error_page.copy");
    assert!(rt.copy_request.take().is_some_and(|copied| copied.contains("the view broke")));
    assert_eq!(hook.files(), ["crash", "panic"], "if the app ends here, the next start offers the last one");

    click(&mut rt, "error_page.reload");
    assert!(rt.find(ERROR_PAGE).is_none() && balloon(&rt, 0));
    assert_eq!(hook.files(), ["panic", "panic"]);
    click(&mut rt, "fine");
    assert_eq!(rt.state.clicks, 1);
}

/// The message can have many lines, and the window can be short.
#[test]
fn the_buttons_of_the_page_stay_in_the_window() {
    let hook = Hook::new("long");
    for (height, lines) in [(700.0, 400), (160.0, 1)] {
        let mut rt = hook.start();
        rt.set_viewport((420.0, height), 1.0);
        rt.update(move |s, _| (s.lines, s.breaks) = (lines, Cell::new(2)));
        settle(&mut rt);
        for key in ["error_page.reload", "error_page.copy"] {
            let rect = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
            assert!(rect[1] >= 0.0 && rect[1] + rect[3] <= height, "{key} in {height}: {rect:?}");
        }
        click(&mut rt, "error_page.reload");
        assert!(rt.find(ERROR_PAGE).is_none());
    }
}

#[test]
fn the_window_can_close_from_the_page() {
    let hook = Hook::new("close");
    let mut rt = hook.start();
    rt.update(|s, _| bug_report::open(s, |s| &mut s.report));
    settle(&mut rt);
    rt.paste("It stops.");
    settle(&mut rt);
    let close = |rt: &mut Rt| { let mut answer = None; rt.update(|s, tx| answer = Some(bug_report::may_close(s, tx, |s| &mut s.report))); answer };
    rt.update(|s, _| s.breaks.set(2));
    settle(&mut rt);
    assert!(rt.find(ERROR_PAGE).is_some());
    assert_eq!(close(&mut rt), Some(CloseResponse::Close), "nobody could answer a question");
    click(&mut rt, "error_page.reload");
    assert_eq!(close(&mut rt), Some(CloseResponse::Defer), "the input is still there");
}

#[test]
fn the_page_is_drawn_in_the_colours_of_the_theme() {
    let hook = Hook::new("colours");
    for dark in [false, true] {
        let mut rt = hook.start_in(dark);
        rt.update(|s, _| s.breaks.set(2));
        settle(&mut rt);
        let t = theme(&rt.state);
        let colour = |words: &str| rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|text| text.contains(words))).unwrap().text_color.unwrap().hex();
        assert_eq!(colour("keeps going wrong"), t.content_color.hex());
        assert_eq!(colour("the view broke"), t.global_colors.text.info.hex());
        assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some(ERROR_PAGE)).unwrap().fill.hex(), t.global_colors.panel_background.hex());
    }
}

#[test]
fn an_error_is_told_in_the_language_of_the_app() {
    let hook = Hook::new("german");
    let mut rt = hook.start();
    rt.state.texts.internal_error = InternalErrorTexts {
        title: "Etwas ging schief".into(),
        details: "Ansehen und melden".into(),
        page_title: "In {app} geht immer wieder etwas schief".into(),
        page_offer: "Wenn du {app} schließt, kannst du es später melden.".into(),
        reload: "Neu laden".into(),
        ..Default::default()
    };
    click(&mut rt, "bad");
    assert!(says(&rt, "Etwas ging schief") && says(&rt, "Ansehen und melden"), "{:?}", texts(&rt));
    later(&mut rt);
    rt.update(|s, _| s.breaks.set(2));
    settle(&mut rt);
    for words in ["In Notes geht immer wieder etwas schief", "the view broke", "Wenn du Notes schließt, kannst du es später melden.", "Neu laden"] { assert!(says(&rt, words), "{words}: {:?}", texts(&rt)) }
    assert!(rt.take_announcements().iter().any(|(said, _)| said == "In Notes geht immer wieder etwas schief"));
}

/// Each popup is a tree of its own, and the app must go on after a panic in there too.
#[test]
fn the_app_and_its_dialog_go_on_after_a_panic_in_the_dialog() {
    let hook = Hook::new("dialog");
    for in_view in [false, true] {
        let mut ui = hook.open();
        ui.update(|s, _| { s.dialog = true; opened(s, "dialog") });
        if in_view { ui.update(|s, _| s.dialog_breaks.set(1)) } else { ui.click("dialog_bad") }
        ui.settle();
        assert!(!ui.has(ERROR_PAGE) && ui.has("dialog_bad") && balloon(&ui.rt, 0), "in the view: {in_view}: {}", ui.tree());
        assert_eq!(hook.files().len(), if in_view { 2 } else { 1 });
        ui.click("dialog_fine");
        assert_eq!(ui.rt.state.clicks, 1, "in the view: {in_view}");
    }
}
