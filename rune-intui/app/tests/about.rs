//! The About dialog, driven without a window.
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, clipboard::MemoryClipboard, col, el};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded};
use ruwel_app::about::{self, About, ICON, about_dialog, system_info};
use ruwel_app_core::system::SystemInfo;
use std::sync::Arc;

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, info: SystemInfo, about: Option<About> }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const COPY: Mods = if cfg!(target_os = "macos") { Mods { logo: true, ..Mods::CMD } } else { Mods { cmd: true, ..Mods::CTRL } };

fn info() -> SystemInfo { system_info("Notes", "1.4").build("8f3a2c1").line("Sync server", "eu-2") }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let open = |s: &mut App| about::open(s, About::new(s.info.clone()).link("Website", "https://example.com/notes").link("Licenses", "https://example.com/licenses"), |s| &mut s.about);
    col().w_full().h_full()
        .child(button(s, &t, "open", "About", ButtonKind::Outlined, true, open))
        .children(about_dialog(s, cx, &t, &s.icons, Some(el().size(ICON, ICON).key("icon").label("Logo")), |s| &s.about, |s| &mut s.about))
}

fn start() -> (Runtime<App>, MemoryClipboard) { start_with(info()) }
fn start_with(info: SystemInfo) -> (Runtime<App>, MemoryClipboard) {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let mut rt = ruwel::fonts::runtime(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), info, about: None }, view, (700.0, 600.0), Env::new(false, 2.0));
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    settle(&mut rt);
    click(&mut rt, "open");
    assert!(rt.find("about").is_some(), "it opens");
    (rt, clipboard)
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }
fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn key(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}
fn copied(clipboard: &MemoryClipboard) -> Option<String> { clipboard.text().map(|text| text.to_string()) }
fn focused(rt: &Runtime<App>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }

#[track_caller]
fn assert_closed(rt: &Runtime<App>) {
    assert!(rt.state.about.is_none() && rt.find("about").is_none());
    assert!(rt.state.ix.popup.is_none(), "the window takes the pointer again");
    assert_eq!(focused(rt).as_deref(), Some("open"), "the focus goes back");
}

#[test]
fn it_shows_all_that_it_copies() {
    let (mut rt, clipboard) = start();
    let texts: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    for shown in ["About Notes", "Website", "Licenses"] { assert!(texts.iter().any(|text| text == shown), "{shown} in {texts:?}") }
    let shown = texts.iter().position(|text| text == "Notes 1.4").map(|i| texts[i..i + 2].join("\n")).unwrap();
    click(&mut rt, "about.copy");
    assert_eq!(copied(&clipboard), Some(shown.clone()));
    assert_eq!(shown, info().to_string());
    assert!(shown.contains(&format!("\nRuwel: {}\nRune: ", ruwel::VERSION)) && shown.contains("\nSync server: eu-2"), "{shown}");
    assert_closed(&rt);
}

#[test]
fn escape_and_close_copy_nothing() {
    for close in [|rt: &mut Runtime<App>| key(rt, Key::Escape, Mods::NONE), |rt: &mut Runtime<App>| click(rt, "about.close")] {
        let (mut rt, clipboard) = start();
        close(&mut rt);
        assert_closed(&rt);
        assert_eq!(copied(&clipboard), None);
    }
}

/// From the button that has the focus at first, and from a link.
#[test]
fn the_keyboard_copies() {
    for (tabs, at) in [(0, "about.copy"), (1, "about.link0")] {
        for (press, mods) in [(Key::Command('c'), COPY), (Key::Enter, Mods::NONE)] {
            let (mut rt, clipboard) = start();
            for _ in 0..tabs { key(&mut rt, Key::Tab, Mods::NONE) }
            assert_eq!(focused(&rt).as_deref(), Some(at));
            // Enter opens a link.
            if (tabs, mods) == (1, Mods::NONE) { continue }
            key(&mut rt, press, mods);
            assert_eq!(copied(&clipboard), Some(info().to_string()));
            assert_closed(&rt);
        }
    }
}

#[test]
fn selected_text_is_copied_alone_and_the_dialog_stays() {
    let (mut rt, clipboard) = start();
    let [x, y, ..] = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("about.info")).unwrap().rect;
    // A double click selects the word "Build".
    for _ in 0..2 { rt.pointer_move(x + 8.0, y + 8.0); rt.pointer_down(x + 8.0, y + 8.0); rt.pointer_up(x + 8.0, y + 8.0); }
    settle(&mut rt);
    key(&mut rt, Key::Command('c'), COPY);
    assert_eq!(copied(&clipboard).as_deref(), Some("Build"));
    assert!(rt.state.about.is_some());
}

#[test]
fn a_link_opens_its_page_and_leaves_the_dialog_open() {
    let (mut rt, _) = start();
    click(&mut rt, "about.link1");
    assert_eq!(rt.take_url_requests(), ["https://example.com/licenses"]);
    assert!(rt.state.about.is_some());
}

#[test]
fn a_screen_reader_gets_the_names() {
    let (rt, _) = start();
    let named: Vec<String> = rt.accessibility_tree().nodes.iter().filter_map(|(_, node)| Some(format!("{:?} {}", node.role(), node.label()?))).collect();
    // The app's icon ("Logo") says nothing that the name doesn't.
    assert_eq!(named, ["Dialog About Notes", "Group About Notes", "Button Website", "Button Licenses", "Button Close", "DefaultButton Copy and Close"]);
}

/// The lines of a text reach a little out of its place in the layout, half of this above and half below.
const SPILL: f32 = 2.5;

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect }

/// Every part is in the panel, and no part covers another.
#[track_caller]
fn assert_laid_out(rt: &Runtime<App>) {
    let within = |[x, y, w, h]: [f32; 4], [px, py, pw, ph]: [f32; 4]| x >= px && y >= py && x + w <= px + pw + 0.5 && y + h <= py + ph + 0.5;
    let panel = rect(rt, "about");
    assert!(within(panel, [0.0, 0.0, 700.0, 600.0]), "the panel {panel:?} is in the window");
    let parts = ["icon", "about.name", "about.scroll", "about.link0", "about.link1", "about.close", "about.copy"].map(|key| (key, rect(rt, key)));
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
    let (rt, _) = start();
    assert_laid_out(&rt);
    let (shown, text) = (rect(&rt, "about.scroll"), rect(&rt, "about.info"));
    assert!((shown[3] - text[3]).abs() < SPILL && shown[3] > 100.0, "{shown:?} {text:?}");
}

#[test]
fn a_long_text_scrolls_and_leaves_the_buttons_in_place() {
    let long = (0..60).fold(info(), |info, i| info.line(&format!("Line {i}"), "value"));
    let (mut rt, clipboard) = start_with(long.clone());
    assert_laid_out(&rt);
    let end = |rt: &Runtime<App>| { let [_, y, _, h] = rect(rt, "about.info"); y + h };
    let [x, y, w, h] = rect(&rt, "about.scroll");
    assert!(end(&rt) > y + h + 100.0, "it is longer than its place");
    rt.wheel(x + w / 2.0, y + h / 2.0, -10_000.0);
    settle(&mut rt);
    assert!(end(&rt) <= y + h + SPILL, "its end comes into view");
    click(&mut rt, "about.copy");
    assert_eq!(copied(&clipboard), Some(long.to_string()));
}
