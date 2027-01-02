//! The dialog and the banner while a new version is installed. The installer here does nothing: the tests say how far it is.
use rune::{Cx, El, Tx, Waker, col};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button::button_tx, icons::Embedded, theme::{AppTexts, UpdateErrorTexts, UpdateTexts}};
use ruwel_app::updates::{
    self, BANNER, BANNER_CLOSE, BANNER_DETAILS, BANNER_RESTART, CANCEL, CLOSE, DOWNLOAD, Failure, HIDE, INSTALL, Install, NOTES, RESTART, RETRY, SKIP, Step, UPDATES, Updates, WHATS_NEW,
    updates_banner, updates_dialog,
};
use ruwel_test::{TestWindow, Ui, text};
use ruwel_update::{CheckError, Checker, FeedError, PrivateKey, Release, Version};
use std::{sync::{Arc, Mutex}, time::Duration};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, updates: Updates, texts: AppTexts }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let mut t = Theme::light();
    t.texts.app = s.texts.clone().into();
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .children(updates_banner(s, &t, &s.icons, cx.env().scale, |s| &s.updates, |s| &mut s.updates))
        .child(button_tx(s, &t, "open", "Check for Updates…", ButtonKind::Outlined, true, |s: &mut App, tx| { let texts = s.texts.clone(); updates::check(s, tx, &texts, |s| &mut s.updates) }))
        .children(updates_dialog(s, cx, &t, |s| &s.updates, |s| &mut s.updates))
}

/// What the installer was asked for, and the step that the test gives next.
#[derive(Default)]
struct Told { calls: Vec<String>, next: Option<Step> }
struct Fake { told: Arc<Mutex<Told>>, step: Step, can: bool }
impl Install for Fake {
    fn can_install(&self, _: &Release) -> bool { self.can }
    fn start(&mut self, release: &Release) { self.told.lock().unwrap().calls.push(format!("start {}", release.version)); self.step = Step::Downloading { done: 0, total: 0 } }
    fn cancel(&mut self) { self.told.lock().unwrap().calls.push("cancel".to_owned()); self.step = Step::Idle }
    fn restart(&mut self, _: &mut Tx) { self.told.lock().unwrap().calls.push("restart".to_owned()); self.step = Step::Restarting }
    fn poll(&mut self, _: &mut Tx) -> bool { self.told.lock().unwrap().next.take().map(|step| self.step = step).is_some() }
    fn step(&self) -> Step { self.step.clone() }
    fn set_waker(&mut self, _: Waker) {}
}

struct Test { ui: Ui<App>, told: Arc<Mutex<Told>> }
impl Test {
    fn new(can: bool) -> Self {
        let told = Arc::<Mutex<Told>>::default();
        let key = PrivateKey::random().unwrap().public().to_string();
        let file = std::env::temp_dir().join(format!("ruwel-update-install-{}-{key}.json", std::process::id()));
        // Nobody listens there.
        let checker = Checker::new("dev.notes", "1.4.0", "http://127.0.0.1:1/", &[&key], file).unwrap();
        let updates = Updates::new("Notes", checker).with_installer(Fake { told: told.clone(), step: Step::Idle, can });
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        let mut ui = TestWindow::new(800.0, 640.0).open_with(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), updates, texts: AppTexts::default() }, view, |mut rt| { rt.poll = Some(|s, _, tx| s.updates.poll(tx, &s.texts)); rt });
        // The bar of a step without a size moves all the time.
        ui.allow_endless_motion(true);
        Self { ui, told }
    }
    /// The dialog with the new version is open, and the user clicked "Update".
    fn updating() -> Self { let mut test = Self::new(true); test.offer("1.5.0"); test.ui.click(INSTALL); test }
    fn offer(&mut self, version: &str) {
        let version = Version::parse(version).unwrap();
        self.ui.update(move |s, _| updates::open(s, Ok(vec![Release {
            page: format!("https://notes.example/{version}"), version, date: "2026-12-30".to_owned(), notes: "**Pictures**".to_owned(), systems: vec![], packages: Default::default(),
        }]), |s| &mut s.updates));
        self.ui.advance(0.5);
    }
    fn step(&mut self, step: Step) { self.told.lock().unwrap().next = Some(step); for _ in 0..3 { self.ui.advance(0.2) } }
    fn calls(&self) -> Vec<String> { std::mem::take(&mut self.told.lock().unwrap().calls) }
    fn said(&mut self) -> String { format!("{:?}", self.ui.rt.take_announcements()) }
    /// What a handler in the dialog said last. The window has it in [`Test::said`], and a popup in its own tree.
    #[track_caller]
    fn says(&self, what: &str) { assert!(self.ui.tree().lines().any(|line| line.trim().starts_with("status ") && line.contains(what)), "{what}\n{}", self.ui.tree()) }
    #[track_caller]
    fn shows(&self, what: &str) { assert!(self.ui.has(text(what)), "{what}\n{}", self.ui.tree()) }
}

#[test]
fn the_user_installs_a_version_and_restarts() {
    let mut test = Test::new(true);
    test.offer("1.5.0");
    assert!(test.ui.has(SKIP) && !test.ui.has(DOWNLOAD) && test.calls().is_empty(), "nothing starts on its own");
    test.ui.click(INSTALL);
    assert_eq!(test.calls(), ["start 1.5.0"]);
    test.shows("Downloading Notes 1.5.0…");
    assert_eq!(test.ui.focused().as_deref(), Some(HIDE));
    test.ui.check_accessibility();
    test.step(Step::Downloading { done: 12_340_000, total: 48_000_000 });
    test.shows("12.3 MB of 48.0 MB");
    let _ = test.said();
    test.step(Step::Downloading { done: 24_000_000, total: 48_000_000 });
    assert_eq!(test.said(), "[]", "a screen reader does not say each number");
    test.step(Step::Preparing);
    test.shows("Preparing Notes 1.5.0…");
    assert!(test.said().contains("Preparing"));
    test.step(Step::Ready);
    test.shows("Notes 1.5.0 is ready. Restart Notes to use it. If you only quit Notes, it stays at the old version.");
    assert!(test.said().contains("Notes 1.5.0 is ready") && !test.ui.has(BANNER), "the banner does not say it again");
    // An Enter that was for "Continue in Background" does the same now.
    assert_eq!(test.ui.focused().as_deref(), Some(HIDE));
    test.ui.check_accessibility();
    test.ui.press("enter");
    assert!(test.calls().is_empty() && test.ui.has(BANNER_RESTART));
    test.ui.click("open");
    test.ui.click(RESTART);
    assert_eq!(test.calls(), ["restart"]);
    assert!(!test.ui.has(UPDATES), "the app can ask about its documents now");
    // The user wants to save something first.
    test.step(Step::Ready);
    assert!(test.ui.has(BANNER_RESTART));
}

#[test]
fn an_installation_in_the_background_ends_in_the_banner() {
    let mut test = Test::updating();
    test.ui.press("escape");
    assert!(!test.ui.has(UPDATES) && !test.ui.has(BANNER));
    assert_eq!(test.calls(), ["start 1.5.0"], "Escape stops nothing");
    // The menu item shows how far it is, and asks no server.
    test.ui.click("open");
    test.shows("Downloading Notes 1.5.0…");
    test.ui.click(HIDE);
    let _ = test.said();
    test.step(Step::Ready);
    assert!(test.ui.has(BANNER) && !test.ui.has(WHATS_NEW) && test.said().contains("is ready"));
    test.ui.check_accessibility();
    test.ui.click(BANNER_CLOSE);
    assert!(!test.ui.has(BANNER));
    test.ui.click("open");
    test.ui.click(HIDE);
    assert!(!test.ui.has(BANNER), "the user closed it already");
    test.ui.click("open");
    test.ui.click(RESTART);
    assert_eq!(test.calls(), ["restart"]);
}

#[test]
fn the_banner_restarts() {
    let mut test = Test::updating();
    test.ui.click(HIDE);
    test.step(Step::Ready);
    test.calls();
    test.ui.click(BANNER_RESTART);
    assert_eq!(test.calls(), ["restart"]);
    assert!(!test.ui.has(BANNER));
}

#[test]
fn the_user_can_stop_it() {
    let mut test = Test::updating();
    test.ui.click(CANCEL);
    assert_eq!(test.calls(), ["start 1.5.0", "cancel"]);
    assert!(!test.ui.has(UPDATES) && !test.ui.has(BANNER));
    test.offer("1.5.0");
    test.ui.click(INSTALL);
    assert_eq!(test.calls(), ["start 1.5.0"]);
}

#[test]
fn an_app_can_start_a_version_again_that_it_stopped() {
    let mut test = Test::updating();
    test.ui.click(HIDE);
    test.ui.update(|s, tx| { s.updates.cancel(); s.updates.install(tx, &s.texts) });
    assert_eq!(test.calls(), ["start 1.5.0", "cancel", "start 1.5.0"]);
}

#[test]
fn an_error_leaves_a_way_on() {
    let mut test = Test::updating();
    test.calls();
    test.step(Step::Failed(Failure::Other("the disk is full".to_owned())));
    test.shows("Notes can't be updated to 1.5.0: the disk is full.");
    assert_eq!(test.ui.focused().as_deref(), Some(CLOSE));
    test.ui.check_accessibility();
    test.ui.click(RETRY);
    assert_eq!(test.calls(), ["start 1.5.0"]);
    test.shows("Downloading Notes 1.5.0…");
    test.ui.click(HIDE);
    test.step(Step::Failed(Failure::Other("the disk is full".to_owned())));
    test.shows("The update to 1.5.0 failed.");
    test.ui.click(BANNER_DETAILS);
    test.shows("Notes can't be updated to 1.5.0: the disk is full.");
    test.ui.click(DOWNLOAD);
    test.ui.advance(0.2);
    assert_eq!(test.ui.rt.take_url_requests(), ["https://notes.example/1.5.0"]);
    assert!(!test.ui.has(UPDATES) && !test.ui.has(BANNER), "the user has read it");
    test.ui.click("open");
    test.ui.advance(0.2);
    assert!(test.ui.has(UPDATES) && !test.ui.has(DOWNLOAD), "a new check, which fails here");
}

#[test]
fn a_version_that_did_not_start_gives_a_warning_at_the_next_start() {
    let mut test = Test::new(true);
    test.step(Step::Reverted("1.5.0".to_owned()));
    test.shows("The update to 1.5.0 did not work. You still have 1.4.0.");
    assert!(test.said().contains("did not work"));
    test.ui.check_accessibility();
    test.ui.click(BANNER_CLOSE);
    assert!(!test.ui.has(BANNER));
    // The menu item checks as always.
    test.ui.click("open");
    test.ui.advance(Duration::from_millis(500).as_secs_f64() as _);
    assert!(test.ui.has(UPDATES) && !test.ui.has(HIDE));
}

#[test]
fn an_app_that_cannot_install_it_gives_the_page() {
    let mut test = Test::new(false);
    test.offer("1.5.0");
    assert!(test.ui.has(DOWNLOAD) && !test.ui.has(INSTALL));
}

fn german() -> AppTexts {
    AppTexts {
        language: "de".into(),
        updates: UpdateTexts {
            title: "Aktualisierung".into(),
            looking: "Suche läuft…".into(),
            newest: "{app} {running} ist aktuell.".into(),
            available: "{version} von {app} ist da, du hast {running}.".into(),
            not_checked: "{app} findet nichts: {why}.".into(),
            downloading: "{version} von {app} wird geladen…".into(),
            downloaded: "{done} von {total} MB".into(),
            preparing: "{version} von {app} wird entpackt…".into(),
            ready: "{version} von {app} ist bereit.".into(),
            restarting: "{app} startet neu…".into(),
            not_updated: "{app} bleibt ohne {version}: {why}.".into(),
            reverted: "{version} ging nicht, du hast weiter {running}.".into(),
            notes: "Neuigkeiten".into(),
            no_notes: "Ohne Neuigkeiten.".into(),
            skip: "Auslassen".into(),
            not_now: "Nicht jetzt".into(),
            update: "Aktualisieren".into(),
            open_page: "Seite öffnen".into(),
            restart: "Neu starten".into(),
            later: "Später".into(),
            try_again: "Noch einmal".into(),
            cancel: "Abbrechen".into(),
            in_background: "Im Hintergrund".into(),
            close: "Schließen".into(),
            banner_available: "{version} ist da.".into(),
            banner_ready: "{version} ist bereit.".into(),
            banner_not_updated: "{version} ging schief.".into(),
            banner_update: "Aktualisieren…".into(),
            banner_whats_new: "Was ist neu…".into(),
            banner_details: "Warum…".into(),
            dismiss: "Meldung schließen".into(),
        },
        update_errors: UpdateErrorTexts {
            no_answer: "keine Antwort ({why})".into(),
            not_a_list: "keine Liste".into(),
            wrong_signature: "falsche Unterschrift".into(),
            wrong_list: "falsche Liste ({why})".into(),
            wrong_key: "kein Schlüssel".into(),
            other_app: "Liste für {id}".into(),
            older_list: "Liste {got} nach {seen}".into(),
            two_lists: "zweimal Liste {number}".into(),
            expired: "alte Liste".into(),
            cannot_change: "feste Installation".into(),
            cannot_write: "Ordner gesperrt".into(),
            in_place: "{version} ist schon da".into(),
            no_package: "kein Paket".into(),
            damaged: "kaputtes Paket".into(),
            not_downloaded: "nicht geladen".into(),
            gone: "Dateien weg".into(),
            not_started: "kein Start".into(),
            updater_folder: "Ordner voll ({why})".into(),
            not_restarted: "kein Neustart ({why})".into(),
            page_not_opened: "{url} geht nicht auf: {why}.".into(),
            not_https: "nur https ist sicher".into(),
        },
        ..AppTexts::default()
    }
}

#[test]
fn the_app_translates_the_dialog_and_the_banner() {
    let mut test = Test::new(true);
    test.ui.update(|s, _| s.texts = german());
    test.offer("1.5.0");
    for shown in ["Aktualisierung", "1.5.0 von Notes ist da, du hast 1.4.0.", "Auslassen", "Nicht jetzt", "Aktualisieren"] { test.shows(shown) }
    assert_eq!(test.ui.get(NOTES).info.label.as_deref(), Some("Neuigkeiten"));
    test.ui.click(INSTALL);
    for shown in ["1.5.0 von Notes wird geladen…", "Abbrechen", "Im Hintergrund"] { test.shows(shown) }
    test.step(Step::Downloading { done: 12_340_000, total: 48_000_000 });
    test.shows("12,3 von 48,0 MB");
    test.step(Step::Preparing);
    test.shows("1.5.0 von Notes wird entpackt…");
    test.step(Step::Ready);
    for shown in ["1.5.0 von Notes ist bereit.", "Neu starten", "Später"] { test.shows(shown) }
    test.ui.click(HIDE);
    for shown in ["1.5.0 ist bereit.", "Neu starten"] { test.shows(shown) }
    assert_eq!(test.ui.get(BANNER_CLOSE).info.label.as_deref(), Some("Meldung schließen"));
    test.step(Step::Failed(Failure::Other("the disk is full".to_owned())));
    for shown in ["1.5.0 ging schief.", "Warum…"] { test.shows(shown) }
    test.ui.click(BANNER_DETAILS);
    for shown in ["Notes bleibt ohne 1.5.0: the disk is full.", "Seite öffnen", "Noch einmal", "Schließen"] { test.shows(shown) }
    test.ui.click(CLOSE);
    test.step(Step::Reverted("1.5.0".to_owned()));
    test.shows("1.5.0 ging nicht, du hast weiter 1.4.0.");
}

#[test]
fn the_app_translates_why_it_failed() {
    let mut test = Test::new(true);
    test.ui.update(|s, _| s.texts = german());
    let list = |error| CheckError::Feed(error);
    for (error, why) in [
        (CheckError::Unreachable("status 503".to_owned()), "keine Antwort (status 503)"),
        (list(FeedError::NotAFeed), "keine Liste"), (list(FeedError::BadSignature), "falsche Unterschrift"), (list(FeedError::BadKey), "kein Schlüssel"),
        (list(FeedError::Wrong("no date".to_owned())), "falsche Liste (no date)"), (CheckError::OtherApp("dev.mail".to_owned()), "Liste für dev.mail"),
        (CheckError::Older { seen: 7, got: 5 }, "Liste 5 nach 7"), (CheckError::Different(7), "zweimal Liste 7"), (CheckError::Expired, "alte Liste"),
    ] {
        test.ui.update(move |s, _| updates::open(s, Err(error), |s| &mut s.updates));
        test.ui.advance(0.5);
        test.shows(&format!("Notes findet nichts: {why}."));
    }
    test.offer("1.5.0");
    test.ui.click(INSTALL);
    for (failure, why) in [
        (Failure::CannotChange, "feste Installation"), (Failure::CannotWrite, "Ordner gesperrt"), (Failure::InPlace("1.5.0".to_owned()), "1.5.0 ist schon da"),
        (Failure::NoPackage, "kein Paket"), (Failure::Damaged, "kaputtes Paket"), (Failure::NotDownloaded, "nicht geladen"), (Failure::Gone, "Dateien weg"),
        (Failure::NotStarted, "kein Start"), (Failure::UpdaterFolder("no space".to_owned()), "Ordner voll (no space)"),
        (Failure::NotRestarted("no file".to_owned()), "kein Neustart (no file)"),
    ] {
        test.step(Step::Failed(failure));
        test.shows(&format!("Notes bleibt ohne 1.5.0: {why}."));
    }
}

/// What a screen reader says is not from the view, so the handlers and the poll give the texts too.
#[test]
fn the_app_translates_what_a_screen_reader_says() {
    let mut test = Test::new(true);
    test.ui.update(|s, _| s.texts = german());
    test.offer("1.5.0");
    test.ui.click(INSTALL);
    test.says("1.5.0 von Notes wird geladen…");
    test.step(Step::Ready);
    assert!(test.said().contains("1.5.0 von Notes ist bereit."));
}

#[test]
fn the_app_translates_a_page_that_does_not_open_and_a_version_without_notes() {
    let mut test = Test::new(false);
    test.ui.update(|s, _| {
        s.texts = german();
        let version = Version::parse("1.5.0").unwrap();
        updates::open(s, Ok(vec![Release { page: "http://notes.example".to_owned(), version, date: String::new(), notes: " ".to_owned(), systems: vec![], packages: Default::default() }]), |s| &mut s.updates);
    });
    test.ui.advance(0.5);
    for shown in ["Ohne Neuigkeiten.", "Seite öffnen"] { test.shows(shown) }
    test.ui.click(DOWNLOAD);
    test.shows("http://notes.example geht nicht auf: nur https ist sicher.");
    test.says("geht nicht auf: nur https ist sicher.");
}
