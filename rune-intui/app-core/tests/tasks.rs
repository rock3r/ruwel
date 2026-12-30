//! Background tasks in an app without a window. The work runs on real threads. It stops at the gates of a test, so the test knows
//! where it is.
use ruwel_app_core::{crash::{Config, Crashes}, tasks::{Outcome, Progress, Task, TaskId, Tasks, connect}};
use rune::{App, AppHandle, AppSpec, CloseResponse, Cx, El, Env, Runtime, el};
use std::{
    cell::Cell, env, error::Error, fs, panic, process::Command,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, ThreadId}, time::{Duration, Instant},
};

#[derive(Default)]
struct State { tasks: Tasks<State>, ended: Vec<(&'static str, String)>, threads: Vec<ThreadId>, marked: bool, drawn: Cell<u32> }
type Rt = Runtime<State>;
type Work = Result<u32, Box<dyn Error + Send + Sync>>;

const SIZE: (f32, f32) = (300.0, 200.0);
/// For a test that hangs. A good run never gets here.
const LIMIT: Duration = Duration::from_secs(60);
/// The window shows the reports of a task at most once in this time.
const JOIN: Duration = Duration::from_millis(50);

fn view(s: &State, _: &mut Cx<State>) -> El { s.drawn.set(s.drawn.get() + 1); el() }
fn app() -> App<State> {
    let app = App::new(AppSpec::new("Test", SIZE, State::default, view));
    connect(&app, |s| &mut s.tasks);
    app
}
fn open(app: App<State>) -> (Rt, AppHandle<State>) {
    let handle = app.handle();
    let mut rt = app.headless_runtime(SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    (rt, handle)
}
fn start() -> Rt { open(app()).0 }

/// Starts a task that keeps its outcome in the state, with this name.
fn run(rt: &mut Rt, name: &'static str, work: impl FnOnce(&Task) -> Work + Send + 'static) -> TaskId {
    rt.state.tasks.start(name, work, move |s: &mut State, outcome, _| {
        s.threads.push(thread::current().id());
        s.ended.push((name, format!("{outcome:?}")));
    })
}
/// Draws until this is true. The updates of other threads arrive in a frame.
#[track_caller]
fn wait(rt: &mut Rt, what: impl Fn(&State) -> bool) {
    let end = Instant::now() + LIMIT;
    while !what(&rt.state) {
        assert!(Instant::now() < end, "it takes too long: {:?}", rt.state.ended);
        thread::sleep(Duration::from_millis(1));
        rt.frame(0.0);
    }
}
fn gate<T>() -> (Sender<T>, Receiver<T>) { mpsc::channel() }
/// The names of the tasks that run, and whether they are stopping.
fn running(rt: &Rt) -> Vec<(&str, bool)> { rt.state.tasks.running().iter().map(|task| (task.title(), task.stopping())).collect() }
fn ended(rt: &Rt) -> Vec<(&str, &str)> { rt.state.ended.iter().map(|(name, how)| (*name, how.as_str())).collect() }
fn shows(s: &State, text: &str) -> bool { s.tasks.running().iter().any(|task| task.progress().text == text) }

#[test]
fn a_task_shows_its_progress_and_then_gives_its_value_on_the_ui_thread() {
    let mut rt = start();
    // One task for each kind of report, so that no report has to wait for the one before it.
    let reports: [(&str, Option<f32>, Option<f32>); 4] = [("a quarter", Some(0.25), Some(0.25)), ("nobody knows", None, None), ("too much", Some(7.0), Some(1.0)), ("no number", Some(f32::NAN), None)];
    let (finish, gates): (Vec<_>, Vec<_>) = reports.iter().map(|_| gate::<()>()).unzip();
    for ((name, fraction, _), finished) in reports.into_iter().zip(gates) {
        run(&mut rt, name, move |task| { task.report(fraction, name); finished.recv()?; Ok(7) });
        let new = rt.state.tasks.running().last().unwrap();
        assert_eq!((new.title(), new.progress(), new.stopping()), (name, &Progress::default(), false));
    }
    wait(&mut rt, |s| reports.iter().all(|(name, ..)| shows(s, name)));
    let shown: Vec<_> = rt.state.tasks.running().iter().map(|task| (task.title(), task.progress().fraction)).collect();
    assert_eq!(shown, reports.map(|(name, _, shown)| (name, shown)));

    assert_eq!(ended(&rt), [], "all of them still work");
    for (i, (finish, (name, ..))) in finish.iter().zip(reports).enumerate() {
        finish.send(()).unwrap();
        wait(&mut rt, |s| s.ended.len() > i);
        assert_eq!((ended(&rt).len(), ended(&rt)[i], running(&rt).len()), (i + 1, (name, "Finished(7)"), 3 - i), "one outcome, and only this task left the list");
    }
    assert_eq!(rt.state.threads, [thread::current().id(); 4]);
}

#[test]
fn an_error_of_the_work_is_the_outcome() {
    let mut rt = start();
    rt.state.tasks.start("Export", |_| -> Work { Err("the disk is full".into()) }, |s: &mut State, outcome, _| {
        let Outcome::Failed(error) = outcome else { panic!("{outcome:?}") };
        s.ended.push(("Export", error.to_string()));
    });
    wait(&mut rt, |s| !s.ended.is_empty());
    assert_eq!((ended(&rt), running(&rt)), (vec![("Export", "the disk is full")], vec![]));
}

#[test]
fn a_cancel_stops_only_its_own_task() {
    let mut rt = start();
    let (told, tells) = gate();
    let mut tasks = ["first", "second"].map(|name| {
        let (look, looks) = gate::<()>();
        let told = told.clone();
        let id = run(&mut rt, name, move |task| { told.send(task.check().is_ok())?; looks.recv()?; task.check()?; Ok(1) });
        (id, look)
    }).into_iter();
    let ((first, look_first), (second, look_second)) = (tasks.next().unwrap(), tasks.next().unwrap());
    for _ in 0..2 { assert!(tells.recv_timeout(LIMIT).unwrap(), "nobody has cancelled it") }

    rt.state.tasks.cancel(first);
    assert_eq!(running(&rt), [("first", true), ("second", false)]);
    look_first.send(()).unwrap();
    wait(&mut rt, |s| !s.ended.is_empty());
    assert_eq!((ended(&rt), running(&rt)), (vec![("first", "Cancelled")], vec![("second", false)]));

    // The task has ended.
    rt.state.tasks.cancel(first);
    assert_eq!(running(&rt), [("second", false)]);
    look_second.send(()).unwrap();
    wait(&mut rt, |s| s.ended.len() > 1);
    rt.state.tasks.cancel(second);
    rt.frame(0.0);
    assert_eq!((ended(&rt), running(&rt)), (vec![("first", "Cancelled"), ("second", "Finished(1)")], vec![]));
}

#[test]
fn work_that_does_not_see_the_cancel_is_finished() {
    let mut rt = start();
    let (finish, finished) = gate::<()>();
    let id = run(&mut rt, "Export", move |_| { finished.recv()?; Ok(3) });
    rt.state.tasks.cancel(id);
    assert_eq!(running(&rt), [("Export", true)]);
    finish.send(()).unwrap();
    wait(&mut rt, |s| !s.ended.is_empty());
    assert_eq!((ended(&rt), running(&rt)), (vec![("Export", "Finished(3)")], vec![]));
}

#[test]
fn a_panic_of_the_work_is_an_outcome_and_the_next_task_runs() {
    let mut rt = start();
    run(&mut rt, "text", |_| panic!("it broke"));
    run(&mut rt, "formatted", |task| panic!("it broke at {}", if task.check().is_ok() { 7 } else { 8 }));
    run(&mut rt, "no text", |_| panic::panic_any(7));
    wait(&mut rt, |s| s.ended.len() == 3);
    let mut how = ended(&rt);
    how.sort();
    assert_eq!(how, [("formatted", "Panicked(\"it broke at 7\")"), ("no text", "Panicked(\"a panic without a text\")"), ("text", "Panicked(\"it broke\")")]);
    run(&mut rt, "next", |_| Ok(4));
    wait(&mut rt, |s| s.ended.len() == 4);
    assert_eq!((ended(&rt)[3], running(&rt)), (("next", "Finished(4)"), vec![]));
}

#[test]
fn reports_that_come_close_together_are_joined_and_nothing_new_draws_nothing() {
    const REPORTS: u32 = 2000;
    let (mut rt, handle) = open(app());
    let ((again, wants_again), (told, tells), (finish, finished)) = (gate::<()>(), gate(), gate::<()>());
    let (before, began) = (rt.state.drawn.get(), Instant::now());
    run(&mut rt, "Export", move |task| {
        for n in 1..=REPORTS { task.report(None, format!("{n}")) }
        wants_again.recv()?;
        task.report(None, format!("{REPORTS}"));
        told.send(())?;
        finished.recv()?;
        Ok(0)
    });
    // The work still runs, and reports nothing after this one.
    wait(&mut rt, |s| shows(s, &REPORTS.to_string()));
    let (drawn, most) = (rt.state.drawn.get() - before, began.elapsed().as_millis() / JOIN.as_millis());
    assert!(drawn >= 1 && u128::from(drawn) <= most, "{REPORTS} reports drew {drawn} times, and the time was for {most}");

    // The same report once more. The mark takes the same way to the window, after it, and draws nothing either.
    let before = rt.state.drawn.get();
    again.send(()).unwrap();
    tells.recv_timeout(LIMIT).unwrap();
    rune::task::spawn_after("mark", JOIN, move || handle.update_if(|s, _| { s.marked = true; false })).unwrap();
    wait(&mut rt, |s| s.marked);
    assert_eq!((rt.state.drawn.get() - before, running(&rt)), (0, vec![("Export", false)]));

    finish.send(()).unwrap();
    wait(&mut rt, |s| !s.ended.is_empty());
    rt.frame(0.0);
    assert!(rt.state.drawn.get() > before, "the end of the task is new");
}

#[test]
fn the_end_of_the_app_cancels_the_work_and_drops_the_outcome() {
    let mut rt = start();
    let ((told, tells), (look, looks), (ran, runs)) = (gate(), gate::<()>(), gate::<()>());
    rt.state.tasks.start("Export", move |task| {
        told.send(task.check().is_ok())?;
        looks.recv()?;
        told.send(task.check().is_ok())?;
        Ok(())
    }, move |_: &mut State, _, _| ran.send(()).unwrap());
    assert!(tells.recv_timeout(LIMIT).unwrap(), "the app is still there");
    drop(rt);
    look.send(()).unwrap();
    assert!(!tells.recv_timeout(LIMIT).unwrap());
    assert_eq!(runs.recv_timeout(LIMIT), Err(RecvTimeoutError::Disconnected), "`end` is gone, and it never ran");
}

#[test]
fn a_task_goes_on_after_the_window_closes() {
    let (mut rt, _) = open(app().keep_running());
    let ((closed, closes), (finish, finished)) = (gate::<()>(), gate::<()>());
    run(&mut rt, "Export", move |task| { closes.recv()?; task.report(0.5, "half"); finished.recv()?; task.check()?; Ok(5) });
    assert_eq!((rt.request_close(), rt.window_closed()), (CloseResponse::Close, true));
    closed.send(()).unwrap();
    wait(&mut rt, |s| shows(s, "half"));
    assert_eq!((rt.state.tasks.running()[0].progress().fraction, running(&rt)), (Some(0.5), vec![("Export", false)]));
    finish.send(()).unwrap();
    wait(&mut rt, |s| !s.ended.is_empty());
    assert_eq!((ended(&rt), running(&rt)), (vec![("Export", "Finished(5)")], vec![]));
}

/// Not a test: the second process of the next one. It does nothing in the first one.
#[test]
fn child() {
    let Some(dir) = env::var_os("CHILD_DIR") else { return };
    let _crashes = Crashes::install(Config::new(dir, "Notes 1.4"));
    let mut rt = start();
    run(&mut rt, "Export", |_| panic!("it broke"));
    wait(&mut rt, |s| !s.ended.is_empty());
    run(&mut rt, "next", |_| Ok(1));
    wait(&mut rt, |s| s.ended.len() == 2);
    assert_eq!(ended(&rt), [("Export", "Panicked(\"it broke\")"), ("next", "Finished(1)")]);
}

#[test]
fn a_panic_of_a_task_leaves_one_report_that_the_next_start_does_not_offer() {
    let dir = env::temp_dir().join(format!("ruwel-task-panic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let output = Command::new(env::current_exe().unwrap()).args(["--exact", "child", "--nocapture"]).env("CHILD_DIR", &dir).output().unwrap();
    // An app that ends while it adds the backtrace can also leave an unfinished file, whose name starts with a dot.
    let files = fs::read_dir(&dir).into_iter().flatten().map(|file| file.unwrap()).filter(|file| !file.file_name().to_string_lossy().starts_with('.'));
    let reports: Vec<_> = files.map(|file| (file.file_name().into_string().unwrap(), fs::read_to_string(file.path()).unwrap())).collect();
    let found = {
        // Only this test sets the hook of this process. The hook of another start would write the panics of the other tests here.
        let before = panic::take_hook();
        let crashes = Crashes::install(Config::new(&dir, "Notes 1.4"));
        panic::set_hook(before);
        crashes.found()
    };
    let _ = fs::remove_dir_all(&dir);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let [(name, text)] = &reports[..] else { panic!("{reports:?}") };
    assert!(name.starts_with("panic-") && text.starts_with("App: Notes 1.4\n") && text.contains("\nMessage:\nit broke\n") && text.contains("\nBacktrace:\n"), "{name}: {text}");
    assert_eq!(found, []);
}
