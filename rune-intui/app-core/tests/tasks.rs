//! Tasks of a headless app: the work runs on real threads, and the outcomes arrive in the state.
use rune::{App, AppSpec, Cx, El, Env, Runtime, el};
use ruwel_app_core::{crash::{Config, Crashes}, tasks::{self, Outcome, Progress, TaskId, Tasks}};
use std::{
    cell::Cell,
    env, fs,
    process::Command,
    sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{self, Receiver, Sender}},
    thread::{self, sleep},
    time::{Duration, Instant},
};

#[derive(Default)]
struct State { tasks: Tasks<State>, ended: Vec<String>, ui: Option<thread::ThreadId> }
type Rt = Runtime<State>;

thread_local! { static VIEWS: Cell<usize> = const { Cell::new(0) } }
fn view(_: &State, _: &mut Cx<State>) -> El { VIEWS.set(VIEWS.get() + 1); el() }

fn start() -> Rt {
    let app = App::new(AppSpec::new("Test", (100.0, 100.0), State::default, view));
    tasks::connect(&app, |s| &mut s.tasks);
    let mut rt = app.headless_runtime((100.0, 100.0), Env::new(false, 1.0));
    rt.frame(1.0 / 60.0);
    rt
}

fn end<T: std::fmt::Debug>(s: &mut State, outcome: Outcome<T>, _: &mut rune::Tx) {
    s.ended.push(format!("{outcome:?}"));
    s.ui = Some(thread::current().id());
}

/// Draws until this is true.
#[track_caller]
fn wait(rt: &mut Rt, what: impl Fn(&Rt) -> bool) {
    let start = Instant::now();
    while !what(rt) {
        assert!(start.elapsed() < Duration::from_secs(20), "it takes too long");
        rt.frame(1.0 / 60.0);
        sleep(Duration::from_millis(1));
    }
}
/// Waits for this many outcomes, and then for more that must not come.
#[track_caller]
fn outcomes(rt: &mut Rt, want: &[&str]) {
    wait(rt, |rt| rt.state.ended.len() >= want.len());
    go_on(rt);
    assert_eq!(rt.state.ended, want);
}
/// Draws for longer than reports are joined.
fn go_on(rt: &mut Rt) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(300) { rt.frame(1.0 / 60.0); sleep(Duration::from_millis(1)); }
}
fn progress(rt: &Rt, id: TaskId) -> Option<Progress> { rt.state.tasks.running().iter().find(|task| task.id() == id).map(|task| task.progress().clone()) }

/// A task that waits for the test at each step.
fn stepped(rt: &mut Rt, work: impl FnOnce(&tasks::Task, Receiver<()>) + Send + 'static) -> (TaskId, Sender<()>) {
    let (next, steps) = mpsc::channel();
    (rt.state.tasks.start("Copy", move |task| { work(task, steps); Ok(()) }, end), next)
}

#[test]
fn the_window_sees_the_progress_and_then_the_value() {
    let mut rt = start();
    let (next, steps) = mpsc::channel();
    let id = rt.state.tasks.start("Copy", move |task| {
        for (fraction, text) in [(Some(0.25), "a.txt"), (None, "b.txt"), (Some(7.0), "c.txt"), (Some(f32::NAN), "d.txt")] {
            task.report(fraction, text);
            steps.recv()?;
        }
        Ok(42)
    }, end);
    let running = &rt.state.tasks.running()[0];
    assert_eq!((running.title(), running.progress(), running.stopping()), ("Copy", &Progress::default(), false));
    for (fraction, text) in [(Some(0.25), "a.txt"), (None, "b.txt"), (Some(1.0), "c.txt"), (None, "d.txt")] {
        wait(&mut rt, |rt| progress(rt, id).is_some_and(|progress| progress.text == text));
        assert_eq!(progress(&rt, id).unwrap().fraction, fraction, "{text}");
        assert!(rt.state.ended.is_empty());
        next.send(()).unwrap();
    }
    outcomes(&mut rt, &["Finished(42)"]);
    assert!(rt.state.tasks.running().is_empty());
    assert_eq!(rt.state.ui, Some(thread::current().id()));
}

#[test]
fn an_error_is_the_outcome() {
    let mut rt = start();
    rt.state.tasks.start("Copy", |_| -> Result<(), _> { Err("the disk is full".into()) }, end);
    outcomes(&mut rt, &["Failed(\"the disk is full\")"]);
    assert!(rt.state.tasks.running().is_empty());
}

#[test]
fn cancel_stops_only_its_task_when_the_work_looks() {
    let mut rt = start();
    let work = |task: &tasks::Task| -> Result<(), _> { loop { task.check()?; sleep(Duration::from_millis(1)) } };
    let first = rt.state.tasks.start("First", work, end);
    let second = rt.state.tasks.start("Second", work, end);
    go_on(&mut rt);
    assert!(rt.state.ended.is_empty());
    rt.state.tasks.cancel(first);
    assert_eq!(rt.state.tasks.running().iter().map(|task| (task.title(), task.stopping())).collect::<Vec<_>>(), [("First", true), ("Second", false)]);
    outcomes(&mut rt, &["Cancelled"]);
    assert_eq!(rt.state.tasks.running().iter().map(|task| task.id()).collect::<Vec<_>>(), [second]);
    rt.state.tasks.cancel(first);
    rt.state.tasks.cancel(second);
    outcomes(&mut rt, &["Cancelled", "Cancelled"]);
}

/// The value is real, so the app gets it.
#[test]
fn work_that_ends_after_a_cancel_it_did_not_see_is_finished() {
    let mut rt = start();
    let (id, next) = stepped(&mut rt, |_, steps| steps.recv().unwrap());
    rt.state.tasks.cancel(id);
    next.send(()).unwrap();
    outcomes(&mut rt, &["Finished(())"]);
}

#[test]
fn a_panic_is_an_outcome_and_the_app_goes_on() {
    let mut rt = start();
    rt.state.tasks.start("Text", |_| -> Result<(), _> { panic!("no text") }, end);
    wait(&mut rt, |rt| rt.state.ended.len() == 1);
    rt.state.tasks.start("Format", |_| -> Result<(), _> { let n = 3; panic!("{n} files") }, end);
    wait(&mut rt, |rt| rt.state.ended.len() == 2);
    rt.state.tasks.start("Other", |_| -> Result<(), _> { std::panic::panic_any(3) }, end);
    wait(&mut rt, |rt| rt.state.ended.len() == 3);
    rt.state.tasks.start("After", |_| Ok("still here"), end);
    outcomes(&mut rt, &["Panicked(\"no text\")", "Panicked(\"3 files\")", "Panicked(\"a panic without a text\")", "Finished(\"still here\")"]);
    assert!(rt.state.tasks.running().is_empty());
}

#[test]
fn reports_that_come_close_together_draw_once() {
    let mut rt = start();
    let before = VIEWS.get();
    let done = Arc::new(AtomicBool::new(false));
    let (id, next) = stepped(&mut rt, { let done = done.clone(); move |task, steps| {
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed() < Duration::from_millis(500) { n += 1; task.report(0.5, n.to_string()); sleep(Duration::from_millis(1)) }
        task.report(1.0, "the last");
        assert!(n > 20, "{n} reports");
        done.store(true, SeqCst);
        steps.recv().unwrap();
    } });
    wait(&mut rt, |rt| progress(rt, id).unwrap().text == "the last");
    assert!(done.load(SeqCst));
    // 500 ms at 20 a second, and the last one.
    assert!((2..=12).contains(&(VIEWS.get() - before)), "{} views", VIEWS.get() - before);
    let quiet = VIEWS.get();
    go_on(&mut rt);
    assert_eq!(VIEWS.get(), quiet, "nothing more to show");
    next.send(()).unwrap();
    outcomes(&mut rt, &["Finished(())"]);
}

/// The app is gone, so nothing gets the outcome, and the work can see that it is not needed.
#[test]
fn the_end_of_the_app_cancels_the_work_and_drops_the_outcome() {
    let mut rt = start();
    let (seen, cancelled) = mpsc::channel();
    let ended = Arc::new(AtomicBool::new(false));
    let in_end = ended.clone();
    rt.state.tasks.start("Copy", move |task| {
        while task.check().is_ok() { sleep(Duration::from_millis(1)) }
        seen.send(()).unwrap();
        Ok(())
    }, move |_, _: Outcome<()>, _| in_end.store(true, SeqCst));
    go_on(&mut rt);
    assert!(cancelled.try_recv().is_err());
    drop(rt);
    cancelled.recv_timeout(Duration::from_secs(20)).expect("the work sees it");
    sleep(Duration::from_millis(100));
    assert!(!ended.load(SeqCst));
}

/// The window can go while the app stays, as with a tray icon.
#[test]
fn a_task_goes_on_without_a_window() {
    let app = App::new(AppSpec::new("Test", (100.0, 100.0), State::default, view)).keep_running();
    tasks::connect(&app, |s| &mut s.tasks);
    let mut rt = app.headless_runtime((100.0, 100.0), Env::new(false, 1.0));
    rt.frame(1.0 / 60.0);
    let (id, next) = stepped(&mut rt, |task, steps| { steps.recv().unwrap(); task.report(0.5, "half"); steps.recv().unwrap() });
    rt.request_close();
    assert!(rt.window_closed());
    next.send(()).unwrap();
    wait(&mut rt, |rt| progress(rt, id).unwrap().text == "half");
    next.send(()).unwrap();
    outcomes(&mut rt, &["Finished(())"]);
}

/// Not a test: a second process, because a process has one panic hook. It does nothing in the first one.
#[test]
fn child() {
    let Ok(dir) = env::var("TASKS_CHILD") else { return };
    let crashes = Crashes::install(Config::new(dir, "Notes 1.4"));
    let mut rt = start();
    rt.state.tasks.start("Copy", |_| -> Result<(), _> { panic!("a bad file") }, end);
    wait(&mut rt, |rt| !rt.state.ended.is_empty());
    assert_eq!(rt.state.ended, ["Panicked(\"a bad file\")"]);
    drop(crashes);
}

#[test]
fn a_panic_of_a_task_leaves_a_report_and_no_offer() {
    let dir = env::temp_dir().join(format!("ruwel-tasks-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let run = Command::new(env::current_exe().unwrap()).args(["--exact", "child", "--nocapture"]).env("TASKS_CHILD", &dir).output().unwrap();
    assert!(run.status.success(), "the app goes on: {}", String::from_utf8_lossy(&run.stderr));
    // The app can end while it adds the backtrace. Then an unfinished file stays too, which a later start removes.
    let unfinished = |path: &std::path::PathBuf| path.file_name().unwrap().to_str().unwrap().starts_with('.');
    let files: Vec<_> = fs::read_dir(&dir).unwrap().map(|file| file.unwrap().path()).filter(|path| !unfinished(path)).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].file_name().unwrap().to_str().unwrap().starts_with("panic-"), "{files:?}");
    assert!(fs::read_to_string(&files[0]).unwrap().contains("a bad file"));
    fs::remove_dir_all(dir).unwrap();
}
