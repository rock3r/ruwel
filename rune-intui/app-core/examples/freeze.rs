//! Opens a window, keeps its UI thread busy in one way, and after 20 seconds prints the reports that this left.
//!
//! ```sh
//! cargo run -p ruwel-app-core --features freeze --example freeze -- hang
//! ```
//!
//! | Argument | What the window does | Reports |
//! | --- | --- | --- |
//! | `hang` | It hangs for 8 seconds | One, with the time in all |
//! | `twice` | It hangs for 6 seconds, two times | Two |
//! | `for-good` | It hangs until the end | One, `freeze-…` |
//! | `work` | It works for 3 seconds | None |
//! | `dialog` | It opens a dialog of the system, which waits for a click. Leave it open | None on macOS and Windows |
//! | `expected` | The same, with `expected_wait` | None |
//! | `rest` | Nothing | None |
use ruwel_app_core::{crash::{Config, Crashes}, freeze::Freezes};
use rune::{AppSpec, Cx, El, Tx, col, text};
use std::{env, fs, hint::black_box, process, sync::OnceLock, thread, time::{Duration, Instant}};

#[derive(Default)]
struct App { done: u32, start: Option<Instant> }
static CASE: OnceLock<String> = OnceLock::new();
static FREEZES: OnceLock<Freezes> = OnceLock::new();

#[inline(never)]
fn the_window_waits(seconds: u64) { thread::sleep(Duration::from_secs(seconds)); black_box(()); }

fn poll(app: &mut App, _: f64, tx: &mut Tx) -> bool {
    let start = *app.start.get_or_insert_with(Instant::now);
    let case = CASE.get().unwrap().as_str();
    let due = Duration::from_secs(if app.done == 0 { 2 } else { 10 });
    if case == "rest" || app.done == if case == "twice" { 2 } else { 1 } { return false }
    if start.elapsed() < due { tx.wake_after(due - start.elapsed()); return false }
    app.done += 1;
    match case {
        "hang" => the_window_waits(8),
        "twice" => the_window_waits(6),
        "for-good" => the_window_waits(1000),
        "work" => the_window_waits(3),
        "dialog" => { rune::MessageDialog::info("Leave this dialog open").show(); }
        "expected" => { let _wait = FREEZES.get().unwrap().expected_wait(); rune::MessageDialog::info("Leave this dialog open").show(); }
        _ => panic!("no case {case:?}"),
    }
    tx.wake_after(Duration::from_millis(100));
    true
}

fn view(app: &App, _: &mut Cx<App>) -> El { col().w_full().h_full().child(text(format!("{}: {}", CASE.get().unwrap(), app.done))) }

fn main() {
    CASE.set(env::args().nth(1).unwrap_or_else(|| "hang".to_owned())).unwrap();
    let dir = env::temp_dir().join(format!("ruwel-freeze-{}", process::id()));
    let crashes = Crashes::install(Config::new(&dir, "Freeze"));
    let freezes = FREEZES.get_or_init(|| Freezes::new(&crashes));
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(20));
        let mut files: Vec<_> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|file| file.path()).collect();
        files.sort();
        println!("{}: {} reports", CASE.get().unwrap(), files.len());
        for file in files { println!("\n{}\n{}", file.file_name().unwrap().display(), fs::read_to_string(&file).unwrap()) }
        let _ = fs::remove_dir_all(&dir);
        process::exit(0);
    });
    let spec = AppSpec { poll: Some(poll), ..AppSpec::new("Freeze", (300.0, 120.0), App::default, view) };
    freezes.watch(rune::App::new(spec)).run();
}
