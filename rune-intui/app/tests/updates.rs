//! The banner and the dialog that tell about a new version, driven without a window, with a real server on this computer.
use rune::{Cx, El, col};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button::button_tx, icons::Embedded};
use ruwel_app::updates::{self, BANNER, BANNER_CLOSE, BANNER_SKIP, CLOSE, DOWNLOAD, LATER, NOTES, RETRY, SKIP, UPDATES, Updates, WHATS_NEW, updates_banner, updates_dialog};
use ruwel_test::{TestWindow, Ui, text};
use ruwel_update::{Checker, PrivateKey};
use std::{fs, io::{Read, Write}, net::TcpListener, path::PathBuf, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, updates: Updates }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = if cx.env().system_dark { Theme::dark() } else { Theme::light() };
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .children(updates_banner(s, &t, &s.icons, cx.env().scale, |s| &s.updates, |s| &mut s.updates))
        .child(button_tx(s, &t, "open", "Check for Updates…", ButtonKind::Outlined, true, |s: &mut App, tx| updates::check(s, tx, |s| &mut s.updates)))
        .children(updates_dialog(s, cx, &t, |s| &s.updates, |s| &mut s.updates))
}

/// The server gives what `body` has, or fails without it. The folder goes when the test ends.
struct Test { key: PrivateKey, folder: PathBuf, address: String, body: Arc<Mutex<Option<String>>>, requests: Arc<Mutex<u32>> }
impl Drop for Test { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.folder); } }

const LONG: &str = "Read [the guide](https://notes.example/guide), not [this](file:///bin/sh).\n\n";

impl Test {
    fn new(name: &str) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (body, requests) = (Arc::<Mutex<Option<String>>>::default(), Arc::<Mutex<u32>>::default());
        let (shared, count) = (body.clone(), requests.clone());
        thread::spawn(move || for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (mut head, mut byte) = (vec![], [0]);
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 { head.push(byte[0]) }
            *count.lock().unwrap() += 1;
            let answer = match &*shared.lock().unwrap() {
                Some(body) => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()),
                None => "HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
            };
            let _ = stream.write_all(answer.as_bytes());
        });
        Self { key: PrivateKey::random().unwrap(), folder: std::env::temp_dir().join(format!("ruwel-updates-{}-{name}", std::process::id())), address, body, requests }
    }
    /// The server has these versions now.
    fn offers(&self, versions: &[(&str, &str)]) {
        let releases = versions.iter().map(|(version, notes)| format!(r#"{{"version":"{version}","date":"2026-12-29","notes":"{}","page":"https://notes.example/{version}"}}"#, notes.replace('\n', "\\n"))).collect::<Vec<_>>();
        let json = format!(r#"{{"app":"dev.notes","number":1,"expires":"9999-12-31","releases":[{}]}}"#, releases.join(","));
        *self.body.lock().unwrap() = Some(PrivateKey::sign(std::slice::from_ref(&self.key), &json).unwrap());
    }
    fn updates(&self) -> Updates {
        Updates::new("Notes", Checker::new("dev.notes", "1.4.0", &self.address, &[&self.key.public().to_string()], self.folder.join("updates.json")).unwrap())
    }
    fn open(&self, updates: Updates) -> Ui<App> {
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        let mut ui = TestWindow::new(800.0, 640.0).open_with(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), updates }, view, |mut rt| { rt.poll = Some(|s, _, tx| s.updates.poll(tx)); rt });
        // The bar of a check moves all the time.
        ui.allow_endless_motion(true);
        ui
    }
    /// After a check that the user asked for.
    fn checked(&self) -> Ui<App> {
        let mut ui = self.open(self.updates());
        ui.click("open");
        wait(&mut ui, |ui| ui.has(UPDATES) && !ui.has(text("Looking for updates…")));
        ui
    }
}

#[track_caller]
fn wait(ui: &mut Ui<App>, done: impl Fn(&Ui<App>) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done(ui) { assert!(Instant::now() < end, "{}", ui.tree()); thread::sleep(Duration::from_millis(5)); ui.advance(0.05) }
    ui.advance(0.5);
}
/// Long enough for a check to end, and for the banner to come if it did.
fn wait_for_requests(test: &Test, ui: &mut Ui<App>, count: u32) {
    wait(ui, |_| *test.requests.lock().unwrap() >= count);
    for _ in 0..40 { thread::sleep(Duration::from_millis(5)); ui.advance(0.02) }
}
#[track_caller]
fn assert_closed(ui: &Ui<App>) {
    assert!(!ui.has(UPDATES));
    assert_eq!(ui.focused().as_deref(), Some("open"), "the focus goes back");
}

#[test]
fn the_user_sees_what_is_new_and_gets_the_page() {
    let test = Test::new("new");
    test.offers(&[("1.4.0", "old"), ("1.4.1", "### Repairs"), ("1.5.0", "**Pictures**")]);
    let mut ui = test.checked();
    for shown in ["Notes 1.5.0 is available. You have 1.4.0.", "1.5.0", "1.4.1", "2026-12-29", "Pictures", "Repairs"] { assert!(ui.has(text(shown)), "{shown}\n{}", ui.tree()) }
    assert!(!ui.has(text("old")), "this version is here already");
    assert!(ui.get("updates.version0").bounds[1] < ui.get("updates.version1").bounds[1], "the newest is first");
    assert!(ui.rt.take_announcements().iter().any(|said| format!("{said:?}").contains("Notes 1.5.0 is available")));
    assert_eq!(ui.focused().as_deref(), Some(DOWNLOAD));
    ui.check_accessibility();
    ui.press("enter");
    assert_eq!(ui.rt.take_url_requests(), ["https://notes.example/1.5.0"]);
    assert_closed(&ui);
    assert!(!ui.has(BANNER));
}

#[test]
fn a_check_says_when_nothing_is_new_and_when_it_fails() {
    let test = Test::new("none");
    let mut ui = test.checked();
    assert!(ui.has(text("Notes can't look for updates: the server for updates did not answer: status 503.")), "{}", ui.tree());
    assert_eq!(ui.focused().as_deref(), Some(CLOSE));
    ui.check_accessibility();
    test.offers(&[("1.4.0", "")]);
    ui.click(RETRY);
    wait(&mut ui, |ui| ui.has(text("Notes 1.4.0 is the newest version.")));
    assert!(!ui.has(RETRY) && !ui.has(DOWNLOAD));
    assert_eq!(ui.focused().as_deref(), Some(CLOSE));
    ui.press("enter");
    assert_closed(&ui);
}

#[test]
fn a_check_that_the_user_stops_says_nothing_more() {
    let test = Test::new("stop");
    test.offers(&[("1.5.0", "")]);
    let held = test.body.lock().unwrap();
    let mut ui = test.open(test.updates());
    ui.click("open");
    assert!(ui.has(text("Looking for updates…")) && ui.focused().as_deref() == Some(CLOSE), "{}", ui.tree());
    ui.press("escape");
    assert_closed(&ui);
    drop(held);
    wait_for_requests(&test, &mut ui, 1);
    assert!(!ui.has(UPDATES) && !ui.has(BANNER));
}

#[test]
fn the_app_checks_on_its_own_and_shows_a_banner() {
    let test = Test::new("own");
    test.offers(&[("1.5.0", "**Pictures**")]);
    let day = Duration::from_secs(24 * 60 * 60);
    let mut ui = test.open(test.updates().every(day));
    wait(&mut ui, |ui| ui.has(BANNER));
    assert!(ui.has(text("Notes 1.5.0 is available.")) && !ui.has(UPDATES));
    assert_eq!(ui.rt.state.updates.available()[0].version.to_string(), "1.5.0");
    ui.check_accessibility();
    ui.click(WHATS_NEW);
    assert!(ui.has(UPDATES) && ui.has(text("Pictures")));
    // The user looked, and wants to hear about it later.
    ui.click(LATER);
    assert!(!ui.has(UPDATES) && !ui.has(BANNER));
    // The next start is on the same day.
    let mut ui = test.open(test.updates().every(day));
    for _ in 0..40 { thread::sleep(Duration::from_millis(5)); ui.advance(0.02) }
    assert_eq!((*test.requests.lock().unwrap(), ui.has(BANNER)), (1, false));
}

#[test]
fn an_app_that_stays_open_checks_again() {
    let test = Test::new("again");
    let mut ui = test.open(test.updates().every(Duration::from_millis(1)));
    // After the error of the first check too.
    wait_for_requests(&test, &mut ui, 1);
    test.offers(&[("1.5.0", "")]);
    wait(&mut ui, |ui| ui.has(BANNER));
    assert!(*test.requests.lock().unwrap() >= 2);
}

#[test]
fn a_banner_that_the_user_closes_comes_back_with_the_next_version_or_the_next_start() {
    let test = Test::new("close");
    test.offers(&[("1.5.0", "")]);
    let quiet = |ui: &mut Ui<App>, count| { ui.update(|s, _| s.updates.check_quietly()); wait_for_requests(&test, ui, count) };
    let mut ui = test.open(test.updates());
    quiet(&mut ui, 1);
    ui.click(BANNER_CLOSE);
    quiet(&mut ui, 2);
    assert!(!ui.has(BANNER));
    let mut next = test.open(test.updates());
    quiet(&mut next, 3);
    assert!(next.has(BANNER));
    test.offers(&[("1.5.0", ""), ("1.6.0", "")]);
    quiet(&mut ui, 4);
    assert!(ui.has(text("Notes 1.6.0 is available.")));
}

#[test]
fn a_skipped_version_shows_only_if_the_user_asks() {
    let test = Test::new("skip");
    test.offers(&[("1.5.0", "")]);
    for from_banner in [true, false] {
        let _ = fs::remove_dir_all(&test.folder);
        let before = *test.requests.lock().unwrap();
        let mut ui = test.open(test.updates());
        if from_banner { ui.update(|s, _| s.updates.check_quietly()); wait(&mut ui, |ui| ui.has(BANNER)); ui.click(BANNER_SKIP) }
        else { ui.click("open"); wait(&mut ui, |ui| ui.has(SKIP)); ui.click(SKIP); assert_closed(&ui) }
        assert!(!ui.has(BANNER));
        // Also after the next start.
        let mut ui = test.open(test.updates());
        ui.update(|s, _| s.updates.check_quietly());
        wait_for_requests(&test, &mut ui, before + 2);
        assert!(!ui.has(BANNER), "from the banner: {from_banner}");
        ui.click("open");
        wait(&mut ui, |ui| ui.has(DOWNLOAD));
    }
}

#[test]
fn an_error_of_a_check_that_nobody_asked_for_is_quiet() {
    let test = Test::new("quiet");
    let mut ui = test.open(test.updates());
    ui.update(|s, _| s.updates.check_quietly());
    wait_for_requests(&test, &mut ui, 1);
    assert!(!ui.has(BANNER) && !ui.has(UPDATES) && ui.rt.take_announcements().is_empty());
}

#[test]
fn a_link_in_the_notes_opens_only_a_web_page() {
    let test = Test::new("links");
    test.offers(&[("1.5.0", LONG)]);
    let mut ui = test.checked();
    ui.click(text("the guide"));
    ui.advance(0.2);
    assert_eq!(ui.rt.take_url_requests(), ["https://notes.example/guide"]);
    assert!(!ui.has("updates.problem"));
    ui.click(text("this"));
    ui.advance(0.2);
    assert!(ui.rt.take_url_requests().is_empty());
    assert!(ui.has(text("The page file:///bin/sh can't be opened: only a link that starts with https is safe.")), "{}", ui.tree());
}

#[test]
fn long_notes_scroll_with_the_keys_and_the_buttons_stay() {
    let test = Test::new("long");
    test.offers(&[("1.5.0", &LONG.repeat(60)), ("1.4.1", "end")]);
    let mut ui = test.checked();
    let [_, y, _, h] = ui.get(UPDATES).bounds;
    assert!(y >= 0.0 && y + h <= 640.0, "the dialog is in the window");
    let at = |ui: &Ui<App>| ui.rt.state.scrolls.offset("updates.scroll");
    // Tab goes from the last button to the notes.
    ui.press("tab");
    assert_eq!(ui.focused().as_deref(), Some(NOTES));
    let mut last = at(&ui);
    for key in ["down", "pagedown", "end"] { ui.press(key); ui.advance(1.0); assert!(at(&ui) > last, "{key}: {} after {last}", at(&ui)); last = at(&ui) }
    let (end, notes) = (ui.get("updates.doc1").bounds, ui.get(NOTES).bounds);
    assert!(end[1] + end[3] <= notes[1] + notes[3], "{end:?} {notes:?}");
    for key in ["up", "pageup", "home"] { ui.press(key); ui.advance(1.0); assert!(at(&ui) < last, "{key}: {} after {last}", at(&ui)); last = at(&ui) }
    assert_eq!(last, 0.0);
}
