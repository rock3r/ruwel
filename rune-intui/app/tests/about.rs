//! The About dialog, driven without a window.
use rune::{Cx, El, col, el};
use ruwel::theme::{AboutTexts, AppTexts, Texts};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded};
use ruwel_app::about::{self, About, ICON, about_dialog, system_info};
use ruwel_app_core::system::SystemInfo;
use ruwel_test::{TestWindow, Ui};
use std::sync::Arc;

struct App { ix: Ix, theme: Theme, icons: Icons, scrolls: Scrolls, info: SystemInfo, about: Option<About> }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn info() -> SystemInfo { system_info("Notes", "1.4").build("8f3a2c1").line("Sync server", "eu-2") }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = &s.theme;
    let open = |s: &mut App| about::open(s, About::new(s.info.clone()).link("Website", "https://example.com/notes").link("Licenses", "https://example.com/licenses"), |s| &mut s.about);
    col().w_full().h_full()
        .child(button(s, t, "open", "About", ButtonKind::Outlined, true, open))
        .children(about_dialog(s, cx, t, &s.icons, Some(el().size(ICON, ICON).key("icon").label("Logo")), |s| &s.about, |s| &mut s.about))
}

fn start() -> Ui<App> { start_with(info()) }
fn start_with(info: SystemInfo) -> Ui<App> {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let mut ui = TestWindow::new(700.0, 600.0).open(App { ix: Ix::default(), theme: Theme::light(), icons, scrolls: Scrolls::default(), info, about: None }, view);
    ui.click("open");
    assert!(ui.has("about"), "it opens");
    ui
}

#[track_caller]
fn assert_closed(ui: &Ui<App>) {
    assert!(ui.rt.state.about.is_none() && !ui.has("about"));
    assert!(ui.rt.state.ix.popup.is_none(), "the window takes the pointer again");
    assert_eq!(ui.focused().as_deref(), Some("open"), "the focus goes back");
}

#[test]
fn it_shows_all_that_it_copies() {
    let mut ui = start();
    let texts: Vec<String> = ui.rt.elements().into_iter().filter_map(|e| e.text).collect();
    for shown in ["About Notes", "Website", "Licenses"] { assert!(texts.iter().any(|text| text == shown), "{shown} in {texts:?}") }
    let shown = texts.iter().position(|text| text == "Notes 1.4").map(|i| texts[i..i + 2].join("\n")).unwrap();
    ui.click("about.copy");
    assert_eq!(ui.clipboard(), Some(shown.clone()));
    assert_eq!(shown, info().to_string());
    assert!(shown.contains(&format!("\nRuwel: {}\nRune: ", ruwel::VERSION)) && shown.contains("\nSync server: eu-2"), "{shown}");
    assert_closed(&ui);
}

/// The report stays in English, for the developer who reads it.
#[test]
fn the_app_translates_the_dialog_and_not_the_report() {
    let mut ui = start();
    let about = AboutTexts { title: "Informazioni su {app}".into(), close: "Chiudi".into(), copy_and_close: "Copia e chiudi".into() };
    ui.update(|s, _| s.theme = Theme::light().with_texts(Texts { app: AppTexts { about, ..AppTexts::default() }.into(), ..Texts::default() }));
    ui.settle();
    let texts: Vec<String> = ui.rt.elements().into_iter().filter_map(|e| e.text).collect();
    for shown in ["Informazioni su Notes", "Chiudi", "Copia e chiudi"] { assert!(texts.iter().any(|text| text == shown), "{shown} in {texts:?}") }
    for english in ["About Notes", "Close", "Copy and Close"] { assert!(!texts.iter().any(|text| text == english), "{english} in {texts:?}") }
    ui.click("about.copy");
    assert_eq!(ui.clipboard(), Some(info().to_string()));
}

#[test]
fn escape_and_close_copy_nothing() {
    for close in [|ui: &mut Ui<App>| ui.press("escape"), |ui: &mut Ui<App>| ui.click("about.close")] {
        let mut ui = start();
        close(&mut ui);
        assert_closed(&ui);
        assert_eq!(ui.clipboard(), None);
    }
}

/// From the button that has the focus at first, and from a link.
#[test]
fn the_keyboard_copies() {
    // Enter opens a link.
    for (tabs, at, keys) in [(0, "about.copy", "mod+c"), (0, "about.copy", "enter"), (1, "about.link0", "mod+c")] {
        let mut ui = start();
        for _ in 0..tabs { ui.press("tab") }
        assert_eq!(ui.focused().as_deref(), Some(at));
        ui.press(keys);
        assert_eq!(ui.clipboard(), Some(info().to_string()));
        assert_closed(&ui);
    }
}

#[test]
fn selected_text_is_copied_alone_and_the_dialog_stays() {
    let mut ui = start();
    let [x, y, ..] = ui.get("about.info").bounds;
    // On the word "Build".
    ui.double_click((x + 8.0, y + 8.0));
    ui.press("mod+c");
    assert_eq!(ui.clipboard().as_deref(), Some("Build"));
    assert!(ui.rt.state.about.is_some());
}

#[test]
fn a_link_opens_its_page_and_leaves_the_dialog_open() {
    let mut ui = start();
    ui.click("about.link1");
    assert_eq!(ui.rt.take_url_requests(), ["https://example.com/licenses"]);
    assert!(ui.rt.state.about.is_some());
}

#[test]
fn a_screen_reader_gets_the_names() {
    let ui = start();
    let named: Vec<String> = ui.rt.accessibility_tree().nodes.iter().filter_map(|(_, node)| Some(format!("{:?} {}", node.role(), node.label()?))).collect();
    // The app's icon ("Logo") says nothing that the name doesn't.
    assert_eq!(named, ["Dialog About Notes", "Group About Notes", "Button Website", "Button Licenses", "Button Close", "DefaultButton Copy and Close"]);
}

/// The lines of a text reach a little out of its place in the layout, half of this above and half below.
const SPILL: f32 = 2.5;

/// Every part is in the panel, and no part covers another.
#[track_caller]
fn assert_laid_out(ui: &Ui<App>) {
    let within = |[x, y, w, h]: [f32; 4], [px, py, pw, ph]: [f32; 4]| x >= px && y >= py && x + w <= px + pw + 0.5 && y + h <= py + ph + 0.5;
    let panel = ui.get("about").bounds;
    assert!(within(panel, [0.0, 0.0, 700.0, 600.0]), "the panel {panel:?} is in the window");
    let parts = ["icon", "about.name", "about.scroll", "about.link0", "about.link1", "about.close", "about.copy"].map(|key| (key, ui.get(key).bounds));
    for (i, (key, a)) in parts.iter().enumerate() {
        assert!(within(*a, panel), "{key} {a:?} is in {panel:?}");
        for (other, b) in &parts[i + 1..] {
            let apart = a[0] + a[2] <= b[0] + 0.5 || b[0] + b[2] <= a[0] + 0.5 || a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5;
            assert!(apart, "{key} {a:?} and {other} {b:?}");
        }
    }
}

#[test]
fn a_short_text_is_shown_whole() {
    let ui = start();
    assert_laid_out(&ui);
    let (shown, text) = (ui.get("about.scroll").bounds, ui.get("about.info").bounds);
    assert!((shown[3] - text[3]).abs() < SPILL && shown[3] > 100.0, "{shown:?} {text:?}");
}

#[test]
fn a_long_text_scrolls_and_leaves_the_buttons_in_place() {
    let long = (0..60).fold(info(), |info, i| info.line(&format!("Line {i}"), "value"));
    let mut ui = start_with(long.clone());
    assert_laid_out(&ui);
    let end = |ui: &Ui<App>| { let [_, y, _, h] = ui.get("about.info").bounds; y + h };
    let [_, y, _, h] = ui.get("about.scroll").bounds;
    assert!(end(&ui) > y + h + 100.0, "it is longer than its place");
    ui.wheel("about.scroll", 0.0, 10_000.0);
    assert!(end(&ui) <= y + h + SPILL, "its end comes into view");
    ui.click("about.copy");
    assert_eq!(ui.clipboard(), Some(long.to_string()));
}

/// A double-click takes the word under the pointer and no space, also on Windows, as in Compose.
#[test]
fn a_double_click_on_the_lines_takes_a_word_alone() {
    let mut ui = start_with(system_info("Notes", "1.4").line("Words", "word word word"));
    let [x, y, _, h] = ui.get("about.info").bounds;
    // On the first "word" of the last line.
    ui.double_click((x + 52.0, y + h - 8.0));
    ui.press("mod+c");
    assert_eq!(ui.clipboard().as_deref(), Some("word"));
}
