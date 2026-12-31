//! The banner of an app in safe mode, driven without a window.
use rune::{Color, Cx, El, col, color::srgb_encode, render::{KIND_GLYPH, KIND_RECT}};
use ruwel::{HasIx, Icons, Ix, Theme, icons::Embedded, theme::{AppTexts, Plural, SafeModeTexts}};
use ruwel_app::safe_mode::{DISMISS, RESET, RESET_CANCEL, RESET_NOW, RESTART, SafeMode, safe_mode_banner};
use ruwel_app_core::safe_mode::{ARGUMENT, Config, Reason, Start};
use ruwel_test::{TestWindow, Ui, key, text};
use std::{fs, io, path::PathBuf, process, sync::Arc};

struct App { ix: Ix, icons: Icons, safe: SafeMode, resets: u32, refuse: bool, texts: AppTexts }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let env = cx.env();
    let mut t = if env.system_dark { Theme::dark() } else { Theme::light() };
    t.texts.app = s.texts.clone().into();
    let reset = |s: &mut App| if s.refuse { Err(io::Error::other("the disk is full")) } else { s.resets += 1; Ok(()) };
    col().w_full().h_full().fill(t.global_colors.panel_background).children(safe_mode_banner(s, &t, &s.icons, env.scale, |s| &s.safe, |s| &mut s.safe, reset))
}

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-safe-banner-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn start(&self) -> Start { Start::begin(Config::new(self.0.join("starts")), &mut Vec::new()) }
    fn asked(&self) -> Start { Start::begin(Config::new(self.0.join("starts")), &mut vec![ARGUMENT.into()]) }
    /// No file can have its name any more.
    fn block(&self) { fs::remove_file(self.0.join("starts")).unwrap(); fs::create_dir_all(self.0.join("starts/a")).unwrap(); }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn open(start: Start, window: TestWindow) -> Ui<App> {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    window.open(App { ix: Ix::default(), icons, safe: SafeMode::new(start), resets: 0, refuse: false, texts: AppTexts::default() }, view)
}
fn window() -> TestWindow { TestWindow::new(900.0, 200.0) }
/// Whether the app asked to start again.
fn restarts(ui: &mut Ui<App>) -> bool { ui.rt.core_mut().take_quit_consent().is_some_and(|request| format!("{request:?}").contains("Relaunch")) }

#[test]
fn a_normal_start_has_no_banner() {
    let folder = Folder::new("normal");
    let ui = open(folder.start(), window());
    assert!(!ui.has(key("safe_mode")));
}

#[test]
fn the_banner_says_why_and_restarts_the_app_without_safe_mode() {
    let folder = Folder::new("why");
    for _ in 0..3 { folder.start(); }
    let mut ui = open(folder.start(), window());
    assert!(ui.has(text("Safe mode after 3 failed starts. Your settings are not used.")));
    assert!(!restarts(&mut ui));
    ui.click(RESTART);
    assert!(restarts(&mut ui));
    assert_eq!((folder.asked().reason(), ui.rt.state.resets), (None, 0));

    let mut ui = open(folder.asked(), window());
    assert!(ui.has(text("Safe mode. Your settings are not used.")));
    ui.click(DISMISS);
    assert!(!ui.has(key("safe_mode")) && !restarts(&mut ui));
}

#[test]
fn a_reset_asks_first_and_then_restarts() {
    let folder = Folder::new("reset");
    let mut ui = open(folder.asked(), window());
    ui.click(RESET);
    assert!(ui.has(text("This deletes all changes that you made to the settings.")) && !ui.has(key(RESTART)));
    ui.click(RESET_CANCEL);
    assert!(ui.has(key(RESTART)) && ui.rt.state.resets == 0);
    ui.click(RESET);
    ui.click(RESET_NOW);
    assert_eq!((ui.rt.state.resets, restarts(&mut ui)), (1, true));
    assert_eq!(folder.asked().reason(), None);
}

#[test]
fn a_reset_that_fails_does_not_restart() {
    let folder = Folder::new("fails");
    let mut ui = open(folder.asked(), window());
    ui.rt.state.refuse = true;
    ui.click(RESET);
    ui.click(RESET_NOW);
    assert!(ui.has(text("The settings are not reset: the disk is full.")) && !restarts(&mut ui));
    ui.click(DISMISS);
    assert!(ui.has(key(RESTART)), "the app is still in safe mode");
}

/// Without the note, a restart would give the same start again.
#[test]
fn a_restart_that_can_not_be_noted_does_not_happen() {
    let folder = Folder::new("noted");
    let start = folder.start();
    folder.block();
    let mut ui = open(start, window());
    ui.update(|s, tx| s.safe.restart(true, tx));
    assert!(ui.all(key("safe_mode")).len() == 1 && !restarts(&mut ui));
    assert!(ui.rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with("The app can't restart in safe mode: "))));
    assert!(!ui.has(key(RESTART)), "it is a normal start");
    ui.click(DISMISS);
    assert!(!ui.has(key("safe_mode")));
}

/// The user closed the banner, and then asks for a restart in the menu.
#[test]
fn a_problem_shows_also_after_the_banner_is_closed() {
    let folder = Folder::new("closed");
    let mut ui = open(folder.asked(), window());
    ui.click(DISMISS);
    folder.block();
    ui.update(|s, tx| s.safe.restart(false, tx));
    assert!(ui.rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with("The app can't restart without safe mode: "))));
    ui.click(DISMISS);
    assert!(!ui.has(key("safe_mode")));
}

#[test]
fn an_item_of_a_menu_restarts_in_safe_mode() {
    let folder = Folder::new("menu");
    let mut ui = open(folder.start(), window());
    ui.update(|s, tx| s.safe.restart(true, tx));
    assert!(restarts(&mut ui) && !ui.has(key("safe_mode")));
    assert_eq!(folder.start().reason(), Some(Reason::Asked));
}

/// The app asked about a file that is not saved, and the user chose Cancel.
#[test]
fn a_restart_that_the_user_cancels_changes_nothing() {
    let folder = Folder::new("cancelled");
    let mut ui = open(folder.start(), window());
    ui.update(|s, tx| s.safe.restart(true, tx));
    assert!(restarts(&mut ui));
    ui.update(|s, tx| s.safe.cancel_restart(tx));
    assert!(ui.rt.core_mut().take_quit_consent().is_some_and(|request| format!("{request:?}").contains("Cancel")));
    ui.rt.state.safe.start().good();
    assert_eq!(folder.start().reason(), None);

    // Its file can't go back.
    let start = folder.start();
    start.choose_next(true).unwrap();
    folder.block();
    let mut ui = open(start, window());
    ui.update(|s, tx| s.safe.cancel_restart(tx));
    assert!(ui.rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with("The next start can still be "))));
}

/// The layout check runs after each step.
#[test]
fn the_banner_fits_in_a_small_dark_window() {
    let folder = Folder::new("small");
    for _ in 0..3 { folder.start(); }
    let mut ui = open(folder.start(), TestWindow::new(480.0, 200.0).dark());
    ui.click(RESET);
    ui.click(RESET_CANCEL);
}

/// Yellow for safe mode and red for a problem, with the link colour for the two links.
#[test]
fn the_banner_has_the_colours_of_the_theme() {
    let bytes = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    let colour = |c: Color| bytes([srgb_encode(c.r), srgb_encode(c.g), srgb_encode(c.b), c.a]);
    for dark in [false, true] {
        let folder = Folder::new(if dark { "dark" } else { "light" });
        let mut ui = open(folder.asked(), if dark { window().dark() } else { window() });
        let t = if dark { Theme::dark() } else { Theme::light() };
        let drawn = |ui: &Ui<App>, kind: f32, fill: Color| ui.rt.instances.iter().filter(|i| i.params[1] == kind && bytes(i.fill) == colour(fill)).count();
        let (warning, error) = (t.default_banner.warning.colors.background, t.default_banner.error.colors.background);
        assert_eq!((drawn(&ui, KIND_RECT, warning), drawn(&ui, KIND_RECT, error)), (1, 0), "dark: {dark}");
        assert_eq!(drawn(&ui, KIND_GLYPH, t.link.colors.content), "RestartNormallyResetSettings…".chars().count(), "dark: {dark}");
        ui.rt.state.refuse = true;
        ui.click(RESET);
        ui.click(RESET_NOW);
        assert_eq!((drawn(&ui, KIND_RECT, warning), drawn(&ui, KIND_RECT, error)), (0, 1), "dark: {dark}");
    }
}

fn german() -> AppTexts {
    AppTexts {
        language: "de".into(),
        safe_mode: SafeModeTexts {
            asked: "Abgesichert. Deine Einstellungen ruhen.".into(),
            failed_starts: Plural { one: Some("Abgesichert nach {count} Fehlstart.".into()), ..Plural::new("Abgesichert nach {count} Fehlstarts.") },
            restart_normally: "Normal starten".into(),
            reset: "Zurücksetzen…".into(),
            question: "Alle Änderungen gehen verloren.".into(),
            reset_now: "Zurücksetzen und starten".into(),
            cancel: "Abbrechen".into(),
            dismiss: "Schließen".into(),
            no_restart_in_safe_mode: "Kein abgesicherter Start: {why}.".into(),
            no_restart_without_safe_mode: "Kein normaler Start: {why}.".into(),
            not_taken_back: "Der nächste Start bleibt so: {why}.".into(),
            not_reset: "Nicht zurückgesetzt: {why}.".into(),
        },
        ..AppTexts::default()
    }
}

#[test]
fn the_app_translates_the_banner() {
    let folder = Folder::new("german");
    for _ in 0..3 { folder.start(); }
    let mut ui = open(folder.start(), window());
    ui.update(|s, _| s.texts = german());
    let shows = |ui: &Ui<App>, texts: &[&str]| for shown in texts { assert!(ui.has(text(*shown)), "{shown}\n{}", ui.tree()) };
    shows(&ui, &["Abgesichert nach 3 Fehlstarts.", "Normal starten", "Zurücksetzen…"]);
    assert_eq!(ui.get(DISMISS).info.label.as_deref(), Some("Schließen"));
    ui.rt.state.refuse = true;
    ui.click(RESET);
    shows(&ui, &["Alle Änderungen gehen verloren.", "Zurücksetzen und starten", "Abbrechen"]);
    ui.click(RESET_NOW);
    shows(&ui, &["Nicht zurückgesetzt: the disk is full."]);

    let starts = |ui: &Ui<App>, start: &str| assert!(ui.rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with(start))), "{start}\n{}", ui.tree());
    let mut ui = open(folder.asked(), window());
    ui.update(|s, _| s.texts = german());
    shows(&ui, &["Abgesichert. Deine Einstellungen ruhen."]);
    folder.block();
    ui.update(|s, tx| s.safe.restart(true, tx));
    starts(&ui, "Kein abgesicherter Start: ");
    ui.update(|s, tx| s.safe.restart(false, tx));
    starts(&ui, "Kein normaler Start: ");
    // The language can change while the banner shows a problem.
    ui.update(|s, _| s.texts = AppTexts::default());
    starts(&ui, "The app can't restart without safe mode: ");
}
