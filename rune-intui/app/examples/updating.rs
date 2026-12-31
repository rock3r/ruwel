//! An app that updates itself, for `tools/updater_smoke.py`. It uses no button: it looks for a version, installs it and restarts.
//!
//! Its arguments are the address of the feed, the public key, a folder for its data, a file for what happens, and what to do:
//! `restart`, `refuse` (the app says no the first time that it should quit), `regret` (the user stops the update while the app decides, the
//! app says yes, and quits later), `stop` (it stops the first download, and starts again) or `idle` (it only runs).
use ruwel_app::updates::{Step, Updates, self_update::{self, Program, SelfUpdate}};
use ruwel::theme::AppTexts;
use ruwel_update::Checker;
use rune::{AppSpec, QuitResponse, Tx, text};
use std::{env, fs, io::Write, path::PathBuf, time::{Duration, Instant}};

const VERSION: &str = match option_env!("UPDATING_VERSION") { Some(version) => version, None => "1.0.0" };

/// A user needs longer to choose Update.
const THINKS: Duration = Duration::from_secs(2);

/// The system must have heard "not yet" before the app says yes.
const SOON: Duration = Duration::from_millis(500);

struct State { began: Instant, updates: Updates, last: Step, asked: bool, stopped: bool, looked: bool, refused: bool, says_yes: Option<Instant>, quits: Option<Instant> }

/// After the arguments of the updater, which come first.
fn argument(at: usize) -> String { env::args().nth(at).expect("see the top of updating.rs") }
fn log(line: &str) {
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(argument(4)) { let _ = writeln!(file, "{VERSION} {line}"); }
}
fn wants(what: &str) -> bool { argument(5) == what }
/// This version was here before, and the updater took the new one back. The app must say so before anybody asks for that one again. The
/// updater needs some time to read it, and more on a slow computer.
fn tried() -> bool { fs::read_to_string(argument(4)).is_ok_and(|log| log.lines().any(|line| line == format!("{VERSION} Restarting"))) }

fn program() -> Program {
    Program {
        name: "Updating".to_owned(), id: "dev.ruwel.updating".to_owned(), file: "updating".to_owned(), version: VERSION.to_owned(),
        folder: option_env!("UPDATING_FOLDER").unwrap_or("updating").into(), team: None, publisher: None,
    }
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let changed = s.updates.poll(tx, &AppTexts::ENGLISH);
    if std::mem::take(&mut s.refused) { if wants("regret") { s.updates.cancel(); s.says_yes = Some(Instant::now() + SOON) } else { tx.cancel_quit() } }
    if s.says_yes.is_some_and(|at| at <= Instant::now()) { s.says_yes = None; log("says yes"); tx.quit(); s.quits = Some(Instant::now() + THINKS) }
    // As the menu item Quit does.
    if s.quits.is_some_and(|at| at <= Instant::now()) { s.quits = None; log("goes"); tx.request_quit() }
    if wants("idle") { return changed }
    let step = s.updates.step();
    if std::mem::discriminant(&step) != std::mem::discriminant(&s.last) { log(&format!("{step:?}").replace(|c: char| c.is_ascii_digit() && matches!(step, Step::Downloading { .. }), "")) }
    match &step {
        Step::Downloading { done, .. } if *done > 0 && wants("stop") && !std::mem::replace(&mut s.stopped, true) => { log("stops"); s.updates.cancel(); s.updates.install(tx, &AppTexts::ENGLISH) }
        Step::Idle if !s.looked => { s.looked = true; s.updates.check_quietly() }
        Step::Idle | Step::Failed(_) if s.updates.available().first().is_some_and(|new| !s.asked && new.version.to_string() != VERSION) => {
            if s.began.elapsed() < THINKS { tx.wake_after(THINKS); return changed }
            s.asked = true;
            s.updates.install(tx, &AppTexts::ENGLISH);
            // An error can be there at once.
            tx.wake_after(Duration::from_millis(100));
        }
        // Without an updater, the app must still be able to end.
        Step::Failed(_) if env::var_os("UPDATING_DEAF").is_some() && s.last != step => { s.quits = Some(Instant::now() + THINKS) }
        Step::Ready if s.last != Step::Ready && !(wants("refuse") && s.stopped) => s.updates.restart(tx, &AppTexts::ENGLISH),
        _ => {}
    }
    // A timer can end a moment too early.
    if s.says_yes.or(s.quits).is_some() { tx.wake_after(Duration::from_millis(50)) }
    s.last = step;
    changed
}

fn main() {
    // An updater that does not start, such as one that the system blocks.
    if env::var_os("UPDATING_DEAF").is_some() && env::args().nth(1).is_some_and(|first| first == "--apply-update") { std::process::exit(3) }
    #[cfg(windows)]
    self_update::setup(&program(), None);
    self_update::start(&program());
    log("start");
    // Not an abort: macOS shows the user of the computer a window about each one.
    if option_env!("UPDATING_CRASHES").is_some() { std::process::exit(134) }
    let init = || {
        let checker = Checker::new("dev.ruwel.updating", VERSION, &argument(1), &[&argument(2)], PathBuf::from(argument(3)).join("updates.json")).expect("a feed");
        State { began: Instant::now(), updates: Updates::new("Updating", checker), last: Step::Idle, asked: tried(), stopped: false, looked: false, refused: false, says_yes: None, quits: None }
    };
    let app = ruwel::fonts::app(AppSpec { setup: Some(|s: &mut State, waker| s.updates.set_waker(move || waker())), poll: Some(poll), ..AppSpec::new("Updating", (320.0, 120.0), init, |_, _| text(VERSION)) });
    let handle = app.handle();
    let own = handle.clone();
    handle.update(move |s, _| {
        // As on a busy computer.
        if env::var_os("UPDATING_SLOW").is_some() && VERSION == "1.0.0" { std::thread::sleep(THINKS) }
        s.updates.set_installer(SelfUpdate::new(&program(), own));
        log("made its updater");
    });
    // The user of the computer keeps their window.
    app.open_inactive().on_quit_request(|s, _| {
        log("decides");
        if (wants("refuse") || wants("regret")) && !std::mem::replace(&mut s.stopped, true) { log(&format!("{}s", argument(5))); s.refused = true; return QuitResponse::Defer }
        QuitResponse::Quit
    }).on_quit(|_, _| log("quits")).run();
}
