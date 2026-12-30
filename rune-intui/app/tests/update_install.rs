//! The dialog and the banner while a new version is installed. The installer here does nothing: the tests say how far it is.
use rune::{Cx, El, Tx, Waker, col};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button::button_tx, icons::Embedded};
use ruwel_app::updates::{
    self, BANNER, BANNER_CLOSE, BANNER_DETAILS, BANNER_RESTART, CANCEL, CLOSE, DOWNLOAD, HIDE, INSTALL, Install, RESTART, RETRY, SKIP, Step, UPDATES, Updates, WHATS_NEW,
    updates_banner, updates_dialog,
};
use ruwel_test::{TestWindow, Ui, text};
use ruwel_update::{Checker, PrivateKey, Release, Version};
use std::{sync::{Arc, Mutex}, time::Duration};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, updates: Updates }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .children(updates_banner(s, &t, &s.icons, cx.env().scale, |s| &s.updates, |s| &mut s.updates))
        .child(button_tx(s, &t, "open", "Check for Updates…", ButtonKind::Outlined, true, |s: &mut App, tx| updates::check(s, tx, |s| &mut s.updates)))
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
        let mut ui = TestWindow::new(800.0, 640.0).open_with(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), updates }, view, |mut rt| { rt.poll = Some(|s, _, tx| s.updates.poll(tx)); rt });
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
    test.ui.update(|s, tx| { s.updates.cancel(); s.updates.install(tx) });
    assert_eq!(test.calls(), ["start 1.5.0", "cancel", "start 1.5.0"]);
}

#[test]
fn an_error_leaves_a_way_on() {
    let mut test = Test::updating();
    test.calls();
    test.step(Step::Failed("the disk is full".to_owned()));
    test.shows("Notes can't be updated to 1.5.0: the disk is full.");
    assert_eq!(test.ui.focused().as_deref(), Some(CLOSE));
    test.ui.check_accessibility();
    test.ui.click(RETRY);
    assert_eq!(test.calls(), ["start 1.5.0"]);
    test.shows("Downloading Notes 1.5.0…");
    test.ui.click(HIDE);
    test.step(Step::Failed("the disk is full".to_owned()));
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
