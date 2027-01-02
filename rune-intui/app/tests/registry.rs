//! The page with the flags of an app, driven without a window.
use rune::{Color, Cx, El, Env, Key, KeyEvent, LiveRegion, Mods, PaintCommand, Runtime, col};
use ruwel::{AccessibilityValue, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::Embedded, popup::headless_host, theme::{AppTexts, FlagTexts, Plural, RegistryTexts, Texts}};
use ruwel_app::registry::{EDITOR, LIST, RESET, RESET_ALL, RESET_ALL_NOW, Registry, registry, registry_popup, row_key, toggle_key};
use ruwel_app_core::flags::{Flag, Flags, Info, Sources, Value};
use ruwel_test::{TestWindow, Ui, text};
use serde_json::Value as Json;
use std::{fs, path::PathBuf, process, sync::Arc};

const LOGS: Flag<bool> = Flag::bool("logs.verbose", false).title("Long logs").description("Logs each request.");
const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap lines").description("Long lines continue below.").group("Editor");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).title("Tab size").group("Editor");
const SERVER: Flag<str> = Flag::text("sync.server", "a.example").title("Server").group("Sync");
const RENDERER: Flag<str> = Flag::choice("ui.renderer", "auto", &["auto", "gpu", "cpu"]).title("Renderer").group("Window").needs_restart();
const FLAGS: &[Info] = &[LOGS.info(), WRAP.info(), TAB.info(), SERVER.info(), RENDERER.info()];

struct State { ix: Ix, scrolls: Scrolls, icons: Icons, page: Registry, dark: bool, texts: AppTexts }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
type Rt = Runtime<State>;

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    col().w_full().h_full().fill(t.global_colors.panel_background).child(registry(s, cx, &t, &s.icons, |s| &s.page, |s| &mut s.page)).children(registry_popup(s, cx, &t, |s| &s.page, |s| &mut s.page))
}

fn state(list: &'static [Info], sources: Sources) -> State {
    State {
        ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(),
        page: Registry::new(Flags::load(list, sources).0), dark: false, texts: AppTexts::default(),
    }
}
fn open_with(list: &'static [Info], sources: Sources) -> Rt {
    let mut rt = ruwel::fonts::runtime(state(list, sources), view, (700.0, 500.0), Env::new(false, 2.0));
    rt.poll = Some(|s, _, tx| s.page.poll(tx, &s.texts));
    headless_host(&mut rt);
    settle(&mut rt);
    rt
}
/// The page in a window whose popups are open too.
fn window(sources: Sources) -> Ui<State> {
    TestWindow::new(700.0, 500.0).open_with(state(FLAGS, sources), view, |mut rt| { rt.poll = Some(|s, _, tx| s.page.poll(tx, &s.texts)); rt })
}
fn open() -> Rt { open_with(FLAGS, Sources::default()) }
fn argument(argument: &str) -> Sources { Sources { arguments: vec![argument.into()], ..Sources::default() } }

fn settle(rt: &mut Rt) { for _ in 0..15 { rt.frame(1.0 / 60.0); } }
#[track_caller]
fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn key(rt: &mut Rt, key: Key) {
    rt.key(KeyEvent { key: key.clone(), mods: Mods::NONE });
    rt.key_up(KeyEvent { key, mods: Mods::NONE });
    settle(rt);
}
fn space() -> Key { Key::Text(" ".into()) }
fn write(rt: &mut Rt, text: &str) { rt.paste(text); settle(rt) }
/// Puts this in the field in place of what is there.
fn replace(rt: &mut Rt, field: &str, text: &str) {
    click(rt, field);
    key(rt, Key::End);
    for _ in 0..40 { key_fast(rt, Key::Backspace) }
    write(rt, text);
}
fn key_fast(rt: &mut Rt, key: Key) { rt.key(KeyEvent { key: key.clone(), mods: Mods::NONE }); rt.key_up(KeyEvent { key, mods: Mods::NONE }); }

fn element(rt: &Rt, key: &str) -> Option<rune::ElementInfo> { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)) }
fn enabled(rt: &Rt, key: &str) -> bool { !element(rt, key).unwrap_or_else(|| panic!("no {key}")).disabled }
/// The key of the element with the focus, or of the nearest one around it.
fn focused(rt: &Rt) -> String {
    let path = rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
    path.split('/').rfind(|part| part.starts_with("registry")).unwrap_or_default().to_owned()
}
fn texts(rt: &Rt) -> Vec<String> { rt.elements().into_iter().filter_map(|e| e.text).collect() }
fn shows(rt: &Rt, text: &str) -> bool { texts(rt).iter().any(|shown| shown == text) }
/// The texts of the rows, one list for each row in view.
fn rows(rt: &Rt) -> Vec<Vec<String>> {
    let list = element(rt, LIST).unwrap().rect;
    let mut found: Vec<(f32, f32, String)> = rt.elements().into_iter().filter_map(|e| Some((e.rect[1] + e.rect[3] / 2.0, e.rect[0], e.text?)))
        .filter(|(y, _, text)| *y > list[1] && *y < list[1] + list[3] && !text.is_empty()).collect();
    found.sort_by(|a, b| (a.0 / 24.0).round().total_cmp(&(b.0 / 24.0).round()).then(a.1.total_cmp(&b.1)));
    found.chunk_by(|a, b| (a.0 - b.0).abs() < 12.0).map(|row| row.iter().map(|(.., text)| text.clone()).collect()).collect()
}
fn value(rt: &Rt, id: &str) -> String { rt.state.page.flags.state(id).unwrap().setting().to_string() }
/// The flag in the part below the list, by its title.
#[track_caller]
fn selected(rt: &Rt) -> &'static str { FLAGS.iter().map(|info| info.title).find(|title| shows(rt, title)).expect("a selected flag") }

/// The nodes of the accessibility tree with this role: their names and values.
fn nodes(rt: &Rt, role: &str) -> Vec<(String, Json)> {
    fn walk(node: &Json, role: &str, found: &mut Vec<(String, Json)>) {
        match node {
            Json::Object(fields) => {
                if fields.get("role").and_then(Json::as_str) == Some(role) { found.push((fields.get("name").and_then(Json::as_str).unwrap_or_default().to_owned(), node.clone())) }
                for child in fields.values() { walk(child, role, found) }
            }
            Json::Array(nodes) => for child in nodes { walk(child, role, found) },
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(&rt.accessibility_value(), role, &mut found);
    found
}

#[test]
fn the_list_has_each_flag_in_its_group_with_its_value() {
    let rt = open();
    assert_eq!(rows(&rt), [vec!["logs.verbose"], vec!["Editor"], vec!["editor.wrap"], vec!["editor.tab-size", "4"], vec!["Sync"], vec!["sync.server", "a.example"], vec!["Window"], vec!["ui.renderer", "auto"]]);
    assert_eq!(selected(&rt), "Long logs");
    assert!(shows(&rt, "Logs each request."));
    assert!(!enabled(&rt, RESET) && !enabled(&rt, RESET_ALL));
}

/// Each word can be in another text of the flag.
#[test]
fn the_search_looks_in_each_text() {
    let mut rt = open();
    for (words, found) in [("TAB", vec!["editor.tab-size"]), ("continue", vec!["editor.wrap"]), ("editor tab", vec!["editor.tab-size"]), ("editor", vec!["editor.wrap", "editor.tab-size"]), ("", vec!["logs.verbose", "editor.wrap", "editor.tab-size", "sync.server", "ui.renderer"])] {
        replace(&mut rt, "registry.search", words);
        let ids: Vec<String> = rows(&rt).into_iter().map(|row| row[0].clone()).filter(|text| text.contains('.')).collect();
        assert_eq!(ids, found, "{words:?}");
    }
    replace(&mut rt, "registry.search", "tab");
    assert_eq!(selected(&rt), "Tab size", "the first one that is left");
    replace(&mut rt, "registry.search", "nothing like this");
    assert!(rows(&rt).is_empty() && shows(&rt, "No setting has these words.") && rt.find(EDITOR).is_none());
}

#[test]
fn a_flag_that_is_on_or_off_changes_with_each_checkbox_and_with_space() {
    let mut rt = open();
    click(&mut rt, &toggle_key("editor.wrap"));
    assert!(!WRAP.get(&rt.state.page.flags));
    assert_eq!((selected(&rt), focused(&rt).as_str()), ("Wrap lines", LIST));
    key(&mut rt, space());
    assert!(WRAP.get(&rt.state.page.flags));
    click(&mut rt, EDITOR);
    assert!(!WRAP.get(&rt.state.page.flags));
    assert!(!LOGS.get(&rt.state.page.flags), "only the selected one");
}

#[test]
fn a_text_acts_after_enter_or_when_the_user_leaves_the_field() {
    let mut rt = open();
    click(&mut rt, &row_key("editor.tab-size"));
    replace(&mut rt, EDITOR, "1");
    assert_eq!(value(&rt, "editor.tab-size"), "4", "the user can go on to 16");
    write(&mut rt, "2");
    key(&mut rt, Key::Enter);
    assert_eq!((TAB.get(&rt.state.page.flags), focused(&rt).as_str()), (12, EDITOR));
    replace(&mut rt, EDITOR, "8");
    click(&mut rt, &row_key("sync.server"));
    assert_eq!((TAB.get(&rt.state.page.flags), selected(&rt)), (8, "Server"));
    replace(&mut rt, EDITOR, "b.example");
    key(&mut rt, Key::Tab);
    assert_eq!(SERVER.get(&rt.state.page.flags), "b.example");
}

#[test]
fn a_text_that_the_flag_cannot_have_says_why_and_changes_nothing() {
    let mut rt = open();
    click(&mut rt, &row_key("editor.tab-size"));
    replace(&mut rt, EDITOR, "17");
    assert!(shows(&rt, "It must be a whole number from 1 to 16."));
    key(&mut rt, Key::Enter);
    assert_eq!(value(&rt, "editor.tab-size"), "4");
    key(&mut rt, Key::Escape);
    assert!(shows(&rt, "4") && !shows(&rt, "17") && rt.find("registry.error").is_none(), "Escape brings the value back");
    replace(&mut rt, EDITOR, "17");
    click(&mut rt, &row_key("sync.server"));
    click(&mut rt, &row_key("editor.tab-size"));
    assert!(rt.find("registry.error").is_none());
}

#[test]
fn a_choice_comes_from_a_list() {
    let mut ui = window(Sources::default());
    ui.click(row_key("ui.renderer"));
    ui.click(EDITOR);
    ui.click("registry.choices_2");
    assert_eq!(value(&ui.rt, "ui.renderer"), "cpu");
    assert!(!ui.has("registry.choices_2"));
    assert_eq!(rows(&ui.rt).last().unwrap(), &["ui.renderer", "cpu", "Restart needed"]);
}

#[test]
fn a_change_that_waits_for_a_restart_says_so() {
    let mut rt = open();
    click(&mut rt, &row_key("ui.renderer"));
    assert!(shows(&rt, "A change needs a restart of the app.") && rt.find("registry.restart").is_none());
    rt.update(|s, _| s.page.flags.set("ui.renderer", Value::Text("gpu".into())).unwrap());
    settle(&mut rt);
    assert!(shows(&rt, "Restart the app to use this change. Until then the value is \"auto\".") && shows(&rt, "Restart the app to use 1 change."));
    assert_eq!(RENDERER.get(&rt.state.page.flags), "auto");
}

#[test]
fn a_flag_that_the_command_line_sets_says_so() {
    let mut rt = open_with(FLAGS, argument("--flag=editor.tab-size=2"));
    click(&mut rt, &row_key("editor.tab-size"));
    assert_eq!(rows(&rt)[3], ["editor.tab-size", "4", "Command line: 2"]);
    assert!(shows(&rt, "The command line sets it to 2 now. A change here acts at the next start without that."));
    replace(&mut rt, EDITOR, "8");
    key(&mut rt, Key::Enter);
    assert_eq!(rows(&rt)[3], ["editor.tab-size", "8", "Command line: 2"]);
    assert_eq!(TAB.get(&rt.state.page.flags), 2);
    let variables = vec![("EDITOR_TAB_SIZE".into(), "3".into())];
    let rt = open_with(FLAGS, Sources { variables, ..Sources::default() });
    assert_eq!(rows(&rt)[3], ["editor.tab-size", "4", "Environment: 3"]);
}

#[test]
fn a_reset_changes_only_the_selected_flag() {
    let mut rt = open();
    click(&mut rt, &toggle_key("editor.wrap"));
    click(&mut rt, &toggle_key("logs.verbose"));
    assert!(shows(&rt, "Without your change it is false."));
    click(&mut rt, RESET);
    assert_eq!((value(&rt, "logs.verbose"), value(&rt, "editor.wrap")), ("false".into(), "false".into()));
    assert_eq!(focused(&rt), LIST, "the button is disabled now");
    click(&mut rt, &row_key("editor.wrap"));
    key(&mut rt, Key::Delete);
    assert_eq!(value(&rt, "editor.wrap"), "true");
}

#[test]
fn a_reset_of_all_flags_asks_first() {
    let mut ui = window(Sources::default());
    ui.click(toggle_key("editor.wrap"));
    ui.click(toggle_key("logs.verbose"));
    ui.click(RESET_ALL);
    assert!(ui.has(text("Your changes of 2 settings are lost.")));
    assert_eq!(ui.focused().as_deref(), Some(RESET_ALL_NOW));
    ui.press("escape");
    assert!(!ui.has(RESET_ALL_NOW));
    assert_eq!((ui.focused().as_deref(), value(&ui.rt, "editor.wrap").as_str()), (Some(RESET_ALL), "false"));
    ui.click(RESET_ALL);
    ui.click(RESET_ALL_NOW);
    assert!(ui.rt.state.page.flags.iter().all(|state| !state.is_changed()));
    assert!(ui.get(RESET_ALL).is("disabled"));
    assert_eq!(ui.focused().as_deref(), Some(LIST));
}

const MANY: &[Info] = &{
    const IDS: [&str; 40] = ["f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24", "f25", "f26", "f27", "f28", "f29", "f30", "f31", "f32", "f33", "f34", "f35", "f36", "f37", "f38", "f39"];
    let mut list = [Flag::bool("f0", false).info(); 40];
    let mut i = 0;
    while i < 40 { list[i] = Flag::bool(IDS[i], false).info(); i += 1; }
    list
};

#[test]
fn the_keys_go_through_the_list_and_over_the_groups() {
    let mut rt = open();
    click(&mut rt, &row_key("logs.verbose"));
    for want in ["Wrap lines", "Tab size", "Server", "Renderer", "Renderer"] { key(&mut rt, Key::Down); assert_eq!(selected(&rt), want) }
    for want in ["Server", "Tab size"] { key(&mut rt, Key::Up); assert_eq!(selected(&rt), want) }
    key(&mut rt, Key::Enter);
    assert_eq!(focused(&rt), EDITOR);

    let mut rt = open_with(MANY, Sources::default());
    click(&mut rt, &row_key("f0"));
    let in_view = |rt: &Rt, id: &str| { let list = element(rt, LIST).unwrap().rect; element(rt, &row_key(id)).is_some_and(|row| row.rect[1] >= list[1] - 0.5 && row.rect[1] + row.rect[3] <= list[1] + list[3] + 0.5) };
    assert!(in_view(&rt, "f0") && !in_view(&rt, "f39"));
    key(&mut rt, Key::End);
    assert!(in_view(&rt, "f39") && !in_view(&rt, "f0"));
    key(&mut rt, Key::Home);
    assert!(in_view(&rt, "f0"));
    key(&mut rt, Key::PageDown);
    key(&mut rt, space());
    let changed = |rt: &Rt| rt.state.page.flags.iter().filter(|state| state.is_changed()).map(|state| state.info().id[1..].parse::<usize>().unwrap()).collect::<Vec<_>>();
    let page = changed(&rt)[0];
    assert_eq!(page, 12, "the last row that showed a part of itself");
    key(&mut rt, Key::PageUp);
    key(&mut rt, space());
    assert_eq!(changed(&rt), [0, page]);
}

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn a_failed_save_is_shown_and_said() {
    let folder = Folder(std::env::temp_dir().join(format!("ruwel-registry-{}", process::id())));
    let _ = fs::remove_dir_all(&folder.0);
    fs::create_dir_all(&folder.0).unwrap();
    // A file in the place of the folder.
    fs::write(folder.0.join("app"), "").unwrap();
    let mut rt = open_with(FLAGS, Sources { saved: Some(folder.0.join("app/flags")), ..Sources::default() });
    rt.take_announcements();
    click(&mut rt, &toggle_key("editor.wrap"));
    assert!(rt.find("registry.not_saved").is_some());
    let said = rt.take_announcements();
    assert!(matches!(&said[..], [(text, LiveRegion::Assertive)] if text.starts_with("The change is not saved: ") && text.ends_with(". It is lost when the app ends.")), "{said:?}");
    fs::remove_file(folder.0.join("app")).unwrap();
    click(&mut rt, &toggle_key("logs.verbose"));
    assert!(rt.find("registry.not_saved").is_none());
    assert_eq!(fs::read_to_string(folder.0.join("app/flags")).unwrap(), "editor.wrap = false\nlogs.verbose = true\n");
}

#[test]
fn values_that_cannot_be_used_are_shown_until_the_user_closes_the_message() {
    let arguments = ["--flag=a=1", "--flag=b=1", "--flag=c=1", "--flag=d=1"].map(Into::into).to_vec();
    let mut rt = open_with(FLAGS, Sources { arguments, ..Sources::default() });
    assert!(shows(&rt, "Ignored the argument \"--flag=a=1\": there is no flag `a`.\nIgnored the argument \"--flag=b=1\": there is no flag `b`.\n2 more values are ignored."), "{:?}", texts(&rt));
    click(&mut rt, "registry.problems.close");
    assert!(rt.find("registry.problems").is_none());
}

#[test]
fn a_screen_reader_gets_the_names_and_the_states() {
    let mut rt = open();
    let names = |rt: &Rt, role: &str| nodes(rt, role).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&rt, "check-box"), ["Long logs", "Wrap lines", "Long logs: Enabled"], "in the rows, and in the part below, where the box says Enabled");
    assert_eq!(names(&rt, "text-input"), ["Search"]);
    click(&mut rt, &row_key("editor.tab-size"));
    assert_eq!(names(&rt, "text-input"), ["Search", "Tab size"], "{}", rt.accessibility_value());
    click(&mut rt, &row_key("ui.renderer"));
    assert_eq!(names(&rt, "combo-box"), ["Renderer"], "{}", rt.accessibility_value());
}

/// Red, green, blue and opacity from 0 to 255, as on the screen.
type Rgba = [u8; 4];
type Shapes = Vec<([f32; 4], Rgba)>;
type Letters = Vec<(f32, Rgba)>;
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// The filled shapes and the letters without the spaces that the last frame drew: where they are, and their colours. The rows are
/// in a layer that scrolls, so this follows the layers.
fn drawing(rt: &mut Rt) -> (Shapes, Letters) {
    let (mut shapes, mut letters, mut layers) = (Vec::new(), Vec::new(), Vec::new());
    let at = |layers: &[f32], y: f32| y + layers.iter().sum::<f32>();
    rt.invalidate();
    for command in rt.frame_snapshot(0.0).snapshot.commands {
        match command {
            PaintCommand::PushTransform(m) => layers.push(m[5]),
            PaintCommand::PushClip(_) | PaintCommand::PushOpacityGroup(_) => layers.push(0.0),
            PaintCommand::Pop => { layers.pop(); }
            PaintCommand::Fill { shape, color, .. } => shapes.push(([shape.rect[0], at(&layers, shape.rect[1]), shape.rect[2], shape.rect[3]], colour(color))),
            PaintCommand::Text(run) => letters.extend(run.display[run.bytes].chars().filter(|c| *c != ' ').map(|_| (at(&layers, run.baseline_origin[1]), colour(run.color)))),
            _ => {}
        }
    }
    (shapes, letters)
}

/// The selection and the text of the rows, in both themes: a changed flag is blue, and white or black when it is selected.
#[test]
fn the_rows_are_drawn_in_the_colours_of_the_theme() {
    for dark in [false, true] {
        let mut rt = open_with(FLAGS, argument("--flag=sync.server=x"));
        rt.update(|s, _| { s.dark = dark; s.page.flags.set("editor.tab-size", Value::Integer(8)).unwrap(); });
        settle(&mut rt);
        let t = theme(dark);
        let colors = &t.simple_list_item.colors;
        // The colours of the letters in a row, each with how many letters have it.
        let letters = |rt: &mut Rt, id: &str| {
            let row = element(rt, &row_key(id)).unwrap().rect;
            let mut found: Vec<(Rgba, usize)> = Vec::new();
            for (y, colour) in drawing(rt).1 {
                if y < row[1] || y > row[1] + row[3] { continue }
                match found.iter_mut().find(|(other, _)| *other == colour) { Some((_, count)) => *count += 1, None => found.push((colour, 1)) }
            }
            found
        };
        let fill = |rt: &mut Rt, id: &str| { let row = element(rt, &row_key(id)).unwrap().rect; drawing(rt).0.into_iter().find(|(rect, _)| rect[1] >= row[1] && rect[1] + rect[3] <= row[1] + row[3] && rect[2] > 400.0).map(|(_, fill)| fill) };
        let (changed, normal, info) = (colour(t.link.colors.content), colour(t.content_color), colour(t.global_colors.text.info));
        assert_eq!(letters(&mut rt, "editor.tab-size"), [(changed, 15 + 1)], "dark: {dark}");
        assert_eq!(letters(&mut rt, "sync.server"), [(normal, 11 + 9), (info, 14 - 1)], "dark: {dark}, without the space");
        assert_eq!(fill(&mut rt, "editor.tab-size"), None);
        click(&mut rt, &row_key("editor.tab-size"));
        assert_eq!(fill(&mut rt, "editor.tab-size"), colors.background_for(true, true).map(colour), "dark: {dark}");
        assert_eq!(letters(&mut rt, "editor.tab-size"), [(colour(colors.content_for(true, true).unwrap_or(t.content_color)), 16)], "dark: {dark}");
        click(&mut rt, EDITOR);
        assert_eq!(fill(&mut rt, "editor.tab-size"), colors.background_for(true, false).map(colour), "dark: {dark}: the focus is in the field");
        replace(&mut rt, EDITOR, "17");
        let error = element(&rt, "registry.error").unwrap().rect;
        let red = drawing(&mut rt).1.into_iter().filter(|(y, drawn)| *y >= error[1] && *y <= error[1] + error[3] && *drawn == colour(t.global_colors.text.error)).count();
        assert_eq!(red, "Itmustbeawholenumberfrom1to16.".len(), "dark: {dark}");
    }
}

#[test]
fn in_safe_mode_the_details_say_what_acts_after_a_restart() {
    let (mut flags, _) = Flags::load(FLAGS, argument("--flag=editor.tab-size=8"));
    flags.set("editor.wrap", Value::Bool(false)).unwrap();
    flags.use_defaults();
    let mut rt = open();
    rt.update(|s, _| s.page = Registry::new(flags));
    settle(&mut rt);
    let texts = |rt: &Rt| rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>();
    assert_eq!(texts(&rt).iter().filter(|text| *text == "Restart needed").count(), 2);
    for (id, note) in [("editor.wrap", "Restart the app to use this change. Until then the value is true."), ("editor.tab-size", "The command line sets it to 8 after a restart. Until then the value is 4.")] {
        click(&mut rt, &row_key(id));
        assert!(texts(&rt).iter().any(|text| text.contains(note)), "{id}: {:?}", texts(&rt));
    }
}

fn german() -> AppTexts {
    let plural = |one: &'static str, other: &'static str| Plural { one: Some(one.into()), ..Plural::new(other) };
    AppTexts {
        language: "de".into(),
        flags: FlagTexts {
            must_be: "Erlaubt ist {what}.".into(), whole_number: "eine ganze Zahl".into(), whole_number_between: "eine ganze Zahl von {min} bis {max}".into(), one_line: "eine Zeile".into(),
            on: "an".into(), off: "aus".into(), quoted: "„{text}“".into(),
            command_line: "Die Befehlszeile setzt {value}.".into(), command_line_after_restart: "Nach dem Neustart setzt die Befehlszeile {next}, bis dahin {value}.".into(),
            environment: "Die Umgebung setzt {value}.".into(), environment_after_restart: "Nach dem Neustart setzt die Umgebung {next}, bis dahin {value}.".into(),
            overrides_file: "Aus der Datei der App.".into(), waits_for_restart: "Neu starten, bis dahin {value}.".into(), needs_restart: "Braucht einen Neustart.".into(),
            ignored: "Ignoriert: {problem}.".into(), more_ignored: plural("{count} weiterer Wert.", "{count} weitere Werte."), close_ignored: "Meldung schließen".into(),
        },
        registry: RegistryTexts {
            search: "Suchen".into(), settings: "Einstellungen".into(), no_settings: "Nichts gefunden.".into(), reset_all: "Alle zurücksetzen…".into(), question: "Alle zurücksetzen?".into(),
            changes_lost: plural("{count} Änderung geht verloren.", "{count} Änderungen gehen verloren."), cancel: "Abbrechen".into(), reset_all_now: "Alle zurücksetzen".into(), reset: "Zurücksetzen".into(),
            enabled: "Aktiv".into(), setting_enabled: "Aktiv: {setting}".into(), command_line: "Befehlszeile".into(), environment: "Umgebung".into(), overrides_file: "Datei der App".into(),
            source: "{value} ({source})".into(), restart_needed: "Neustart nötig".into(), restart: plural("Neustart für {count} Änderung.", "Neustart für {count} Änderungen."),
            without_change: "Ohne Änderung: {value}.".into(), not_saved: "Nicht gespeichert: {why}.".into(),
        },
        ..AppTexts::default()
    }
}

#[test]
fn the_app_translates_the_page() {
    let arguments = ["--flag=editor.wrap=0", "--flag=a=1", "--flag=b=1", "--flag=c=1"].map(Into::into).to_vec();
    let mut ui = window(Sources { arguments, ..Sources::default() });
    ui.update(|s, _| s.texts = german());
    let label = |rt: &Rt, key: &str| element(rt, key).and_then(|e| e.label);
    assert!(ui.has(text("Ignoriert: the argument \"--flag=a=1\": there is no flag `a`.\nIgnoriert: the argument \"--flag=b=1\": there is no flag `b`.\n1 weiterer Wert.")), "{:?}", ui.texts());
    assert_eq!((label(&ui.rt, "registry.problems.close").as_deref(), label(&ui.rt, LIST).as_deref()), (Some("Meldung schließen"), Some("Einstellungen")));
    assert_eq!(nodes(&ui.rt, "text-input")[0].0, "Suchen");
    assert_eq!(label(&ui.rt, EDITOR).as_deref(), Some("Aktiv: Long logs"));
    assert!(ui.has(text("Aktiv")) && ui.has(text("Suchen")) && ui.has(text("Zurücksetzen")));
    assert_eq!(rows(&ui.rt)[2], ["editor.wrap", "aus (Befehlszeile)"]);
    ui.click(row_key("editor.wrap"));
    assert!(ui.has(text("Die Befehlszeile setzt aus.")));
    ui.click(row_key("editor.tab-size"));
    replace(&mut ui.rt, EDITOR, "99");
    assert!(ui.has(text("Erlaubt ist eine ganze Zahl von 1 bis 16.")));
    ui.press("escape");
    ui.click(row_key("ui.renderer"));
    assert!(ui.has(text("Braucht einen Neustart.")));
    ui.click(EDITOR);
    ui.click("registry.choices_1");
    for shown in ["Neu starten, bis dahin „auto“.", "Ohne Änderung: „auto“.", "Neustart für 1 Änderung.", "Neustart nötig"] { assert!(ui.has(text(shown)), "{shown}: {:?}", ui.texts()) }
    ui.click(RESET_ALL);
    for shown in ["Alle zurücksetzen…", "Alle zurücksetzen?", "1 Änderung geht verloren.", "Abbrechen", "Alle zurücksetzen"] { assert!(ui.has(text(shown)), "{shown}: {:?}", ui.texts()) }
    ui.click("registry.question.cancel");
    ui.click("registry.search");
    write(&mut ui.rt, "zzz");
    assert!(ui.has(text("Nichts gefunden.")));
}

/// The announcement is not from the view, so the poll gets the texts too.
#[test]
fn the_app_translates_a_failed_save() {
    let folder = Folder(std::env::temp_dir().join(format!("ruwel-registry-german-{}", process::id())));
    let _ = fs::remove_dir_all(&folder.0);
    fs::create_dir_all(&folder.0).unwrap();
    fs::write(folder.0.join("app"), "").unwrap();
    let mut rt = open_with(FLAGS, Sources { saved: Some(folder.0.join("app/flags")), ..Sources::default() });
    rt.update(|s, _| s.texts = german());
    settle(&mut rt);
    rt.take_announcements();
    click(&mut rt, &toggle_key("editor.wrap"));
    let said = rt.take_announcements();
    assert!(matches!(&said[..], [(text, LiveRegion::Assertive)] if text.starts_with("Nicht gespeichert: ") && shows(&rt, text)), "{said:?}");
}
