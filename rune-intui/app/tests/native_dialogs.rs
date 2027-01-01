//! The dialogs are the same with both ways to show a popup: Rune's patches, and Rune's own host (`ruwel::shared_popup`), where
//! each dialog is a tree of its own.
use rune::{AppSpec, Cx, El, TextEdit, Tx, col, el};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, dialog::{DialogSpec, dialog_view}, text_field::TextField};
use ruwel::icons::{DeferredIcon, Embedded, IconLayer, IconLayout, IconUnit, Shape};
use ruwel_app::about::{self, ABOUT, About, ICON, about_dialog, system_info};
use ruwel_app::bug_report::{self, BUG_REPORT, BugReport, bug_report_dialog};
use ruwel_app::registry::{RESET_ALL, RESET_ALL_NOW, Registry, registry, registry_popup, toggle_key};
use ruwel_app::settings::{self, APPLY, OwnPage, PageUi, SEARCH, SETTINGS, Settings, TREE, choices_key, option_key, settings_dialog, settings_popups};
use ruwel_app::updates::{self, LATER, NOTES, UPDATES, Updates, updates_dialog};
use ruwel_app_core::{flags::{Flag, Flags, Info, Sources}, redact::Redactor, report::Source, settings::{Page, PageOption, Pages}};
use ruwel_test::{TestWindow, Ui, role, text};
use ruwel_update::{Checker, PrivateKey, Release, Version};
use std::{fmt::Debug, time::Instant};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering::SeqCst}, mpsc::{Sender, channel}};

mod pixels;

const SIZE: (f32, f32) = (900.0, 700.0);
const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap long lines");
const FONT: Flag<str> = Flag::choice("editor.font", "Inter", &["Inter", "JetBrains Mono"]).title("Font");
const SERVER: Flag<str> = Flag::text("sync.server", "a.example").title("Server");
const FLAGS: &[Info] = &[WRAP.info(), FONT.info(), SERVER.info()];

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, about: Option<About>, registry: Registry, flags: bool, updates: Updates, settings: Settings<App>, name: TextEdit, saved: String, report: BugReport }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn app() -> App {
    let key = PrivateKey::random().unwrap().public().to_string();
    let file = std::env::temp_dir().join(format!("ruwel-native-dialogs-{}-{key}.json", std::process::id()));
    let pages = Pages::new([
        Page::new("editor", "Editor").option(WRAP.info()).option(FONT.info()),
        Page::new("sync", "Sync").option(SERVER.info()),
        Page::new("own", "Names").option(PageOption::new("own.name", "Name")),
    ]);
    let own = OwnPage { is_changed: |s: &App| s.name.text != s.saved, apply: |s| { s.saved = s.name.text.clone(); Ok(()) }, reset: |s| s.name.replace_text(s.saved.clone()) };
    App {
        ix: Ix::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(), scrolls: Scrolls::default(), about: None,
        registry: Registry::new(Flags::load(FLAGS, Sources::default()).0), flags: false,
        // Nobody listens there.
        updates: Updates::new("Notes", Checker::new("dev.notes", "1.4.0", "http://127.0.0.1:1/", &[&key], file).unwrap()),
        settings: Settings::new(Flags::load(FLAGS, Sources::default()).0, pages).own_page("own", own), name: TextEdit::default(), saved: "Ada".to_owned(),
        report: BugReport::new("Notes", || vec![Source::new("app.log", || Ok("one\ntwo\n"))]).redactor(Redactor::none()),
    }
}

/// The bug report says with Rune's host only that it takes a drop of files. That has a test of its own, so here both say the same.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let mut t = if cx.env().system_dark { Theme::dark() } else { Theme::light() };
    let mut texts = (*t.texts.app).clone();
    texts.bug_report.drop_hint = texts.bug_report.paste_hint.clone();
    t.texts.app = texts.into();
    with_theme(s, cx, &t)
}

fn with_theme(s: &App, cx: &mut Cx<App>, t: &Theme) -> El {
    let open = |key: &'static str, open: fn(&mut App)| button(s, t, key, key, ButtonKind::Outlined, true, open);
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .child(open("open about", |s| about::open(s, About::new(system_info("Notes", "1.4")).link("Website", "https://example.com/notes"), |s| &mut s.about)))
        .child(open("open settings", |s| settings::open(s, |s| &mut s.settings)))
        .child(open("open report", |s| bug_report::open(s, |s| &mut s.report)))
        .child(open("open updates", |s| {
            let notes = (1..=40).map(|i| format!("Change {i}\n\n")).collect();
            let release = Release { page: "https://notes.example/1.5.0".to_owned(), version: Version::parse("1.5.0").unwrap(), date: "2026-12-30".to_owned(), notes, systems: vec![], packages: Default::default() };
            updates::open(s, Ok(vec![release]), |s| &mut s.updates)
        }))
        .children(s.flags.then(|| registry(s, cx, t, &s.icons, |s| &s.registry, |s| &mut s.registry).grow(1.0).min_h(0.0)))
        .children(about_dialog(s, cx, t, &s.icons, Some(el().size(ICON, ICON).key("icon").label("Logo")), |s| &s.about, |s| &mut s.about))
        .children(registry_popup(s, cx, t, |s| &s.registry, |s| &mut s.registry))
        .children(updates_dialog(s, cx, t, |s| &s.updates, |s| &mut s.updates))
        .children(settings_dialog(s, cx, t, &s.icons, |s| &s.settings, |s| &mut s.settings, page))
        .children(settings_popups(s, cx, t, |s| &s.settings, |s| &mut s.settings, Vec::new))
        .children(bug_report_dialog(s, cx, t, &s.icons, |s| &s.report, |s| &mut s.report))
}

fn page(ui: &PageUi<App>, id: &str) -> El {
    if id != "own" { return ui.options(id) }
    ui.mark("own.name", TextField::new("own.name").label("Name").on_edit(|s: &mut App| &mut s.name).view(ui.state(), ui.theme(), &ui.state().name).w(200.0))
}

/// Runs `steps` with the patches and then with Rune's host (the thread stays connected). Both give the same.
#[track_caller]
fn same<T: PartialEq + Debug>(steps: impl Fn(&mut Ui<App>) -> T) -> T {
    let open = |connect: bool| {
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, app, view));
        TestWindow::new(SIZE.0, SIZE.1).open_app(if connect { ruwel::shared_popup::connect(app) } else { app })
    };
    let patched = steps(&mut open(false));
    assert_eq!(steps(&mut open(true)), patched, "Rune's host on the left, and the patches on the right");
    patched
}

/// What a screen reader finds. What it says without the focus is part of the window where a key was pressed.
fn tree(ui: &Ui<App>) -> String { ui.tree().lines().map(|line| if line.trim_start().starts_with("status ") { line.trim_start() } else { line }).collect::<Vec<_>>().join("\n") }

/// What a dialog is for a person: its tree, and where its parts are.
fn looks(ui: &Ui<App>, parts: &[&str]) -> (String, Vec<[f32; 4]>) { (tree(ui), parts.iter().map(|part| ui.get(*part).bounds).collect()) }

#[test]
fn about_is_as_high_as_its_text() {
    same(|ui| {
        ui.click("open about");
        let looks = looks(ui, &[ABOUT, "icon", "about.name", "about.scroll", "about.link0", "about.copy"]);
        ui.press("mod+c");
        (looks, ui.clipboard().is_some(), ui.has(ABOUT), ui.focused())
    });
}

#[test]
fn the_question_of_the_registry_resets_the_flags() {
    let changed = same(|ui| {
        ui.update(|s, _| s.flags = true);
        ui.click(toggle_key("editor.wrap").as_str());
        ui.click(RESET_ALL);
        let looks = looks(ui, &["registry.question", RESET_ALL_NOW]);
        ui.press("enter");
        (looks, ui.rt.state.registry.flags.iter().filter(|flag| flag.is_changed()).count(), ui.focused())
    });
    assert_eq!(changed.1, 0);
}

#[test]
fn the_notes_of_an_update_scroll_with_the_keys() {
    let (.., read, _, _) = same(|ui| {
        ui.click("open updates");
        let looks = looks(ui, &[UPDATES, NOTES, "updates.version0", LATER]);
        ui.click("updates.version0");
        ui.press("end");
        let read = ui.rt.state.scrolls.offset("updates.scroll");
        ui.press("escape");
        (looks, read, ui.has(UPDATES), ui.focused())
    });
    assert!(read > 100.0, "{read}");
}

#[test]
fn the_settings_take_text_and_a_choice_and_apply_them() {
    let (_, saved, font, server, ..) = same(|ui| {
        ui.click("open settings");
        let first = looks(ui, &[SETTINGS, SEARCH, TREE, option_key("editor.font").as_str(), APPLY]);
        ui.click(option_key("editor.font").as_str());
        let list = ui.get(choices_key("editor.font").as_str()).bounds;
        ui.click(text("JetBrains Mono"));
        ui.click(SEARCH);
        ui.type_text("server");
        let found = tree(ui);
        ui.click(role("textbox", "Server"));
        ui.press("end");
        ui.type_text(".org");
        ui.press("escape");
        ui.click(text("Names"));
        ui.click("own.name");
        ui.press("mod+a");
        ui.type_text("Grace");
        ui.click(APPLY);
        let s = &ui.rt.state;
        ((first, list, found, tree(ui)), s.saved.clone(), FONT.get(&s.settings.flags).to_owned(), SERVER.get(&s.settings.flags).to_owned(), ui.focused())
    });
    assert_eq!((saved.as_str(), font.as_str(), server.as_str()), ("Grace", "JetBrains Mono", "a.example.org"));
}

#[test]
fn a_bug_report_takes_a_description_and_asks_before_it_goes() {
    let ((.., after), _) = same(|ui| {
        ui.click("open report");
        let first = looks(ui, &[BUG_REPORT, "bug_report.description", "bug_report.next"]);
        ui.type_text("It is slow");
        let written = tree(ui);
        ui.press("escape");
        let question = looks(ui, &[BUG_REPORT, "bug_report.keep"]);
        ui.press("enter");
        ui.type_text("!");
        ((first, written, question, tree(ui)), ui.focused())
    });
    assert!(after.contains(r#"value="It is slow!""#), "{after}");
}

/// A popup of Rune's own host is a tree of its own, and the drop goes there.
#[test]
fn a_bug_report_takes_a_drop_and_says_why_it_refuses_a_file() {
    let folder = std::env::temp_dir().join(format!("ruwel-native-drop-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (fits, large) = (folder.join("a.txt"), folder.join("big.mov"));
    std::fs::write(&fits, "a").unwrap();
    std::fs::File::create(&large).unwrap().set_len(bug_report::MAX_ATTACHMENT + 1).unwrap();
    let (tree, _) = same(|ui| {
        ui.click("open report");
        ui.drop_files("bug_report.description", [&fits, &large]);
        (tree(ui), ui.focused())
    });
    std::fs::remove_dir_all(&folder).unwrap();
    for part in ["a.txt, 1 byte", "big.mov is too large. A file can have at most 10 MB."] { assert!(tree.contains(part), "{part} in {tree}") }
    assert!(!tree.contains("Drop the files"), "{tree}");
}

/// A popup of Rune's patches gets no drop of files (#926).
#[test]
fn a_bug_report_says_that_it_takes_a_drop_only_with_runes_host() {
    let hints = ["You can also paste files or an image.", "You can also drop files here, or paste files or an image."];
    for connect in [false, true] {
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, app, |s, cx| with_theme(s, cx, &Theme::light())));
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
        ui.click("open report");
        assert_eq!(hints.map(|hint| ui.has(text(hint))), [!connect, connect], "Rune's host: {connect}");
        ui.check_accessibility();
    }
}

#[test]
fn the_dialogs_are_drawn_the_same_with_both_hosts() {
    pixels::same(SIZE, || ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, app, view)), &[
        (ABOUT, |ui: &mut Ui<App>| ui.click("open about")),
        ("registry.question", |ui: &mut Ui<App>| {
            ui.update(|s, _| s.flags = true);
            ui.click(toggle_key("editor.wrap").as_str());
            ui.click(RESET_ALL);
        }),
        (UPDATES, |ui: &mut Ui<App>| ui.click("open updates")),
        (SETTINGS, |ui: &mut Ui<App>| {
            ui.click("open settings");
            ui.type_text("s");
        }),
        (BUG_REPORT, |ui: &mut Ui<App>| {
            ui.click("open report");
            ui.type_text("It is slow");
        }),
    ]);
}

struct Slow { ix: Ix, icons: Icons, icon: DeferredIcon, done: Sender<()>, rings: Arc<AtomicUsize> }
impl HasIx for Slow {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn square(size: f64) -> Vec<IconLayer> { vec![IconLayer::shape([0, 0, 0, 0xFF], Shape::rectangle(IconUnit::Dp(size), IconUnit::Dp(size)), IconLayout::new())] }

fn slow() -> Slow {
    let (done, gate) = channel();
    let rings = Arc::new(AtomicUsize::new(0));
    let bell = rings.clone();
    let icons = Icons::with_sources(Arc::new(move || { bell.fetch_add(1, SeqCst); }), vec![]);
    Slow { ix: Ix::default(), icons, icon: DeferredIcon::new(Some(square(8.0)), move || { gate.recv().unwrap(); square(24.0) }), done, rings }
}

fn slow_view(s: &Slow, cx: &mut Cx<Slow>) -> El {
    let (t, icons) = (&Theme::light(), s.icons.clone());
    let body = move |s: &Slow, cx: &Cx<Slow>| col().items_start()
        .child(icons.icon_layered(&[IconLayer::deferred(&s.icon, IconLayout::new())], false, None, cx.env().scale).key("slow").label("Slow"));
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .child(dialog_view(s, cx, t, DialogSpec::new("dialog", "Icon", 300.0), |_: &mut Slow, _: &mut Tx| {}, body, |_, _| vec![]))
}

/// A dialog draws with its own copy of the app's icons, and only the app polls them.
#[test]
fn an_icon_that_takes_time_shows_in_an_open_dialog() {
    for connect in [false, true] {
        let app = ruwel::fonts::app_with_patches(AppSpec { poll: Some(|s: &mut Slow, clock, tx| s.icons.poll(clock, tx)), ..AppSpec::new("Test", SIZE, slow, slow_view) });
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
        assert_eq!(ui.get("slow").bounds[2..], [8.0, 8.0], "connect={connect}: its placeholder");
        let before = ui.rt.state.rings.load(SeqCst);
        ui.rt.state.done.send(()).unwrap();
        let start = Instant::now();
        while ui.rt.state.rings.load(SeqCst) == before { assert!(start.elapsed().as_secs() < 5, "connect={connect}: the window is not woken"); std::thread::yield_now() }
        ui.advance(0.1);
        assert_eq!(ui.get("slow").bounds[2..], [24.0, 24.0], "connect={connect}: the icon");
    }
}
