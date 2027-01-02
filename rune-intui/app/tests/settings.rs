//! The settings dialog, driven without a window.
use rune::{Color, Cx, El, TextEdit, col, render::{Instance, Kind}, row};
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Ix, ListComboBoxProps, ListComboState, Scrolls, Theme, button, icons::Embedded, shared_popup, list_combo_box, list_combo_box_popup, popup::native_border, text_field::TextField, theme::{AppTexts, FlagTexts, Plural, SettingsTexts, Texts}};
use ruwel_app::settings::{self, APPLY, CANCEL, OK, OwnPage, PAGE, RESET, SEARCH, SETTINGS, Settings, TREE, choices_key, option_key, row_key, settings_dialog, settings_popups};
use ruwel_app_core::{flags::{Flag, Flags, Info, Sources}, settings::{Page, PageOption, Pages}};
use ruwel_test::{TestWindow, Ui, key, role, text};
use std::{fs, path::PathBuf, process, sync::Arc};

const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap long lines").description("They continue on the next row.");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).title("Tab size");
const FONT: Flag<str> = Flag::choice("editor.font", "Inter", &["Inter", "JetBrains Mono"]).title("Font");
const SERVER: Flag<str> = Flag::text("sync.server", "a.example").title("Server");
const RENDERER: Flag<str> = Flag::choice("look.renderer", "auto", &["auto", "gpu"]).title("Renderer").needs_restart();
const LIST: &[Info] = &[WRAP.info(), TAB.info(), FONT.info(), SERVER.info(), RENDERER.info()];
/// Enough lines that the last one is not in view.
const LONG: [&str; 14] = ["long.0", "long.1", "long.2", "long.3", "long.4", "long.5", "long.6", "long.7", "long.8", "long.9", "long.10", "long.11", "long.12", "long.13"];

/// The page of the app itself: a name and a combo box, which are not flags.
#[derive(Default)]
struct Own { saved: String, name: TextEdit, size: ListComboState, refuse: bool }

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, settings: Settings<App>, own: Own, texts: AppTexts }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const OWN: OwnPage<App> = OwnPage {
    is_changed: |s| s.own.name.text != s.own.saved,
    apply: |s| if s.own.refuse { Err("the name is taken".to_owned()) } else { s.own.saved = s.own.name.text.clone(); Ok(()) },
    reset: |s| s.own.name.replace_text(s.own.saved.clone()),
};
const SIZE: ListComboBoxProps<App> = ListComboBoxProps::new("own.size", "own.sizes", true, &["Small", "Large"], |s| &s.own.size, |s| &mut s.own.size);

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let env = cx.env();
    let t = if env.system_dark { Theme::dark() } else { Theme::light() }.with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let page = |ui: &settings::PageUi<App>, id: &str| match id {
        "own" => col().gap(8.0)
            .child(ui.mark("own.name", TextField::new("own.name").label("Name").on_edit(|s: &mut App| &mut s.own.name).view(ui.state(), ui.theme(), &ui.state().own.name).w(200.0)))
            .child(list_combo_box(ui.state(), ui.theme(), Some(&ui.state().icons), ui.cx().env().scale, SIZE).label("Size").w(120.0)),
        "long" => col().children(LONG.map(|id| ui.mark(id, row().h(80.0)))),
        id => ui.options(id),
    };
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .child(button(s, &t, "open", "Settings", ButtonKind::Outlined, true, |s: &mut App| settings::open(s, |s| &mut s.settings)))
        .children(settings_dialog(s, cx, &t, &s.icons, |s| &s.settings, |s| &mut s.settings, page))
        .children(settings_popups(s, cx, &t, |s| &s.settings, |s| &mut s.settings, || s.own.size.open.then(|| list_combo_box_popup(s, cx, &t, SIZE)).into_iter().collect()))
}

fn app(sources: Sources) -> App {
    let long = LONG.iter().fold(Page::new("long", "Long"), |page, id| page.option(PageOption::new(*id, if *id == "long.13" { "Last" } else { "Line" })));
    let pages = Pages::new([
        Page::new("editor", "Editor").option(WRAP.info()).option(PageOption::from(TAB.info()).keywords("indent")),
        Page::new("editor.font", "Font").parent("editor").option(FONT.info()),
        Page::new("tools", "Tools"),
        Page::new("tools.sync", "Sync").parent("tools").option(SERVER.info()),
        Page::new("tools.sync.more", "More").parent("tools.sync").option(RENDERER.info()),
        Page::new("own", "Names").option(PageOption::new("own.name", "Name")),
        long,
    ]);
    App {
        ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(),
        settings: Settings::new(Flags::load(LIST, sources).0, pages).own_page("own", OWN), own: Own { saved: "Anna".to_owned(), ..Own::default() }, texts: AppTexts::default(),
    }
}

fn start() -> Ui<App> { start_with(Sources::default(), TestWindow::new(900.0, 700.0)) }
fn start_with(sources: Sources, window: TestWindow) -> Ui<App> {
    let mut ui = window.open(app(sources), view);
    ui.click("open");
    assert!(ui.has(SETTINGS), "it opens");
    ui
}

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-settings-dialog-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf { self.0.join("settings") }
    fn sources(&self) -> Sources { Sources { saved: Some(self.file()), ..Sources::default() } }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn flags(ui: &Ui<App>) -> &Flags { &ui.rt.state.settings.flags }
/// The names in the tree.
fn pages(ui: &Ui<App>) -> Vec<String> { ui.all(key("settings.tree.*")).into_iter().filter(|row| row.role == "tree-item").map(|row| row.name).collect() }
fn title(ui: &Ui<App>) -> String { ui.get("settings.title").name }
fn choose(ui: &mut Ui<App>, option: &str, choice: usize) {
    ui.click(option_key(option).as_str());
    ui.click(format!("{}_{choice}", choices_key(option)).as_str());
}
type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }
fn drawn(c: [f32; 4]) -> Rgba { c.map(|v| (v * 255.0).round() as u8) }
/// What the dialog draws, in pixels of the dialog. The parts that scroll are at the places where the user sees them.
fn drawing(ui: &Ui<App>) -> Vec<Instance> {
    let host = shared_popup::host_in(&ui.rt.state).unwrap();
    let scene = host.popup_scene(shared_popup::id(&ui.rt.state, SETTINGS).unwrap()).unwrap();
    scene.instances.iter().map(|&(mut i)| {
        // 0 is for what doesn't scroll.
        if let Some(node) = scene.spatial_nodes.get(usize::from(i.spatial_id())).filter(|_| i.spatial_id() != 0) { for axis in 0..2 { i.rect[axis] += node.offset[axis] } }
        i
    }).collect()
}
/// The options that have the frame of the search around them, and are in view.
fn marked(ui: &Ui<App>, t: &Theme) -> Vec<String> {
    let orange = colour(t.palette.orange(if t.is_dark { 4 } else { 6 }));
    let [x, y, ..] = ui.get(SETTINGS).bounds;
    let frames: Vec<[f32; 4]> = drawing(ui).iter().filter(|i| i.kind() == Some(Kind::Rect) && drawn(i.border) == orange).map(|i| i.rect.map(|v| v / 2.0))
        .map(|[left, top, width, height]| [left + x, top + y, width, height]).collect();
    let around = |b: [f32; 4], f: &[f32; 4]| f[0] < b[0] && f[1] < b[1] && f[0] + f[2] > b[0] + b[2] && f[1] + f[3] > b[1] + b[3] && f[3] < b[3] + 12.0;
    ui.all(key("settings.mark.*")).into_iter().filter(|mark| frames.iter().any(|frame| around(mark.bounds, frame))).map(|mark| mark.key["settings.mark.".len()..].to_owned()).collect()
}

#[test]
fn the_dialog_shows_the_tree_and_the_first_page() {
    let mut ui = start();
    assert_eq!(pages(&ui), ["Editor", "Font", "Tools", "Sync", "Names", "Long"], "what is under Sync is closed");
    assert_eq!((title(&ui), ui.focused().as_deref()), ("Editor".to_owned(), Some(SEARCH)));
    assert!(ui.get(row_key("editor").as_str()).is("selected") && ui.get(row_key("editor").as_str()).is("expanded") && ui.get(row_key("tools.sync").as_str()).is("collapsed"));
    assert!(ui.get(role("checkbox", "Wrap long lines")).is("checked"));
    assert_eq!(ui.get(role("textbox", "Tab size")).value, "4");
    ui.click(row_key("tools.sync").as_str());
    assert_eq!((title(&ui), ui.focused().as_deref()), ("Tools › Sync".to_owned(), Some(TREE)));
    assert_eq!(ui.get(role("textbox", "Server")).value, "a.example");
    ui.assert_snapshot("settings");
}

/// As in IntelliJ IDEA, for a page that has only other pages under it.
#[test]
fn a_page_without_options_has_links_to_the_pages_under_it() {
    let mut ui = start();
    ui.click(row_key("tools").as_str());
    ui.click(role("button", "Sync").inside(PAGE));
    assert_eq!((title(&ui), ui.focused().as_deref()), ("Tools › Sync".to_owned(), Some(TREE)));
}

#[test]
fn the_arrow_and_a_double_click_open_and_close_a_page() {
    let mut ui = start();
    ui.click(format!("{}.arrow", row_key("tools.sync")).as_str());
    assert!(pages(&ui).contains(&"More".to_owned()));
    assert_eq!(title(&ui), "Editor", "only the tree changes");
    ui.click(row_key("editor.font").as_str());
    ui.double_click(row_key("editor").as_str());
    assert_eq!((pages(&ui).contains(&"Font".to_owned()), title(&ui)), (false, "Editor".to_owned()));
}

#[test]
fn a_page_that_closes_over_the_current_one_becomes_the_current_one() {
    let mut ui = start();
    ui.click(row_key("editor.font").as_str());
    ui.click(format!("{}.arrow", row_key("editor")).as_str());
    assert_eq!(title(&ui), "Editor");
}

#[test]
fn a_search_shows_the_pages_and_marks_the_options() {
    let mut ui = start();
    ui.type_text("serv");
    assert_eq!((pages(&ui), title(&ui)), (vec!["Tools".to_owned(), "Sync".to_owned()], "Tools › Sync".to_owned()));
    assert_eq!(marked(&ui, &Theme::light()), ["sync.server"]);
    assert!(ui.tree().contains("1 page found"), "a screen reader says it");
    assert_eq!(ui.focused().as_deref(), Some(SEARCH), "the user can go on");
    ui.press("mod+a");
    // A keyword, which the page doesn't show.
    ui.type_text("indent");
    assert_eq!((title(&ui), marked(&ui, &Theme::light())), ("Editor".to_owned(), vec!["editor.tab-size".to_owned()]));
    ui.press("mod+a");
    ui.type_text("auto");
    assert_eq!((pages(&ui), title(&ui)), (vec!["Tools".to_owned(), "Sync".to_owned(), "More".to_owned()], "Tools › Sync › More".to_owned()), "a search opens what is closed");
}

#[test]
fn a_search_keeps_the_page_if_it_matches() {
    let mut ui = start();
    ui.click(row_key("own").as_str());
    ui.click(SEARCH);
    ui.type_text("n");
    assert_eq!((pages(&ui), title(&ui)), (vec!["Editor".to_owned(), "Names".to_owned()], "Names".to_owned()));
}

#[test]
fn a_search_without_a_match_says_so() {
    let mut ui = start();
    ui.type_text("zzz");
    assert!(pages(&ui).is_empty() && ui.has(text("No settings found")));
    let field = ui.get(text("zzz")).info.text_color;
    assert_eq!(field.map(colour), Some(colour(Theme::light().global_colors.text.error)));
    assert_eq!(title(&ui), "Editor");
}

#[test]
fn a_match_far_down_comes_into_view() {
    let mut ui = start();
    let in_view = |ui: &Ui<App>| { let (page, mark) = (ui.get(PAGE).bounds, ui.get("settings.mark.long.13").bounds); mark[1] >= page[1] && mark[1] + mark[3] <= page[1] + page[3] };
    ui.click(row_key("long").as_str());
    assert!(!in_view(&ui));
    ui.click(SEARCH);
    ui.type_text("last");
    assert!(in_view(&ui));
    assert_eq!(marked(&ui, &Theme::light()), ["long.13"]);
}

#[test]
fn a_link_can_open_the_dialog_with_a_search() {
    let mut ui = TestWindow::new(900.0, 700.0).open(app(Sources::default()), view);
    ui.update(|s, _| settings::open_with_search(s, "last", |s| &mut s.settings));
    assert_eq!((pages(&ui), title(&ui), marked(&ui, &Theme::light())), (vec!["Long".to_owned()], "Long".to_owned(), vec!["long.13".to_owned()]), "also when the option is far down");
    assert_eq!(ui.get(role("textbox", "Search settings")).value, "last");
    ui.press("escape");
    assert_eq!((title(&ui), ui.rt.state.settings.is_open()), ("Editor".to_owned(), true));
}

#[test]
fn escape_ends_the_search_and_then_the_dialog() {
    let mut ui = start();
    ui.type_text("serv");
    ui.press("escape");
    assert_eq!((pages(&ui).len(), title(&ui), ui.focused().as_deref()), (6, "Editor".to_owned(), Some(SEARCH)), "the page from before the search");
    assert!(ui.rt.state.settings.is_open());
    // The page that the user goes to in the search stays.
    ui.type_text("serv");
    ui.click(row_key("tools").as_str());
    ui.press("escape");
    assert_eq!(title(&ui), "Tools");
    ui.press("escape");
    assert!(!ui.has(SETTINGS) && ui.rt.state.ix.popup.is_none());
    assert_eq!(ui.focused().as_deref(), Some("open"), "the focus goes back");
}

#[test]
fn the_keys_of_the_search_move_in_the_tree() {
    let mut ui = start();
    for (key, page) in [("down", "Editor › Font"), ("down", "Tools"), ("up", "Editor › Font")] { ui.press(key); assert_eq!(title(&ui), page) }
    assert_eq!(ui.focused().as_deref(), Some(SEARCH));
    ui.type_text("s");
    // Editor has the option "Tab size", but the page with the word in its name is the better match.
    assert_eq!((pages(&ui), title(&ui)), (vec!["Editor".to_owned(), "Tools".to_owned(), "Sync".to_owned(), "More".to_owned()], "Tools › Sync".to_owned()));
    ui.press("down");
    assert_eq!(title(&ui), "Tools › Sync › More");
}

#[test]
fn the_tree_has_its_own_keys() {
    let mut ui = start();
    ui.click(row_key("tools.sync").as_str());
    ui.press("right");
    assert!(pages(&ui).contains(&"More".to_owned()) && title(&ui) == "Tools › Sync", "it opens");
    ui.press("right");
    assert_eq!(title(&ui), "Tools › Sync › More");
    ui.press("home");
    assert_eq!(title(&ui), "Editor");
    ui.press("left");
    assert!(!pages(&ui).contains(&"Font".to_owned()));
    ui.press("end");
    assert_eq!(title(&ui), "Long");
    // What the user types is for the search.
    ui.type_text("serv");
    assert_eq!((ui.get(role("textbox", "Search settings")).value, ui.focused().as_deref(), title(&ui)), ("serv".to_owned(), Some(SEARCH), "Tools › Sync".to_owned()));
}

#[test]
fn a_shortcut_goes_to_the_search_from_each_control() {
    let mut ui = start();
    for control in [TREE, option_key("editor.tab-size").as_str(), option_key("editor.wrap").as_str(), OK] {
        ui.update(|_, tx| tx.focus(control, true));
        assert_eq!(ui.focused().as_deref(), Some(control));
        ui.press("mod+f");
        assert_eq!(ui.focused().as_deref(), Some(SEARCH), "from {control}");
    }
}

#[test]
fn enter_is_ok() {
    for control in [SEARCH, TREE, "settings.option.editor.tab-size"] {
        let mut ui = start();
        ui.click(option_key("editor.wrap").as_str());
        ui.update(|_, tx| tx.focus(control, true));
        ui.press("enter");
        assert!(!ui.has(SETTINGS) && !WRAP.get(flags(&ui)), "from {control}");
    }
}

#[test]
fn apply_saves_all_pages_and_the_dialog_stays() {
    let folder = Folder::new("apply");
    let mut ui = start_with(folder.sources(), TestWindow::new(900.0, 700.0));
    assert!(ui.get(APPLY).is("disabled"));
    ui.click(option_key("editor.wrap").as_str());
    ui.click(option_key("editor.tab-size").as_str());
    ui.press("mod+a");
    ui.type_text("8");
    ui.click(row_key("editor.font").as_str());
    choose(&mut ui, "editor.font", 1);
    ui.click(row_key("own").as_str());
    ui.click("own.name");
    ui.type_text(" B");
    assert_eq!((WRAP.get(flags(&ui)), TAB.get(flags(&ui)), folder.file().exists()), (true, 4, false), "nothing changes before");
    ui.click(APPLY);
    assert_eq!((WRAP.get(flags(&ui)), TAB.get(flags(&ui)), FONT.get(flags(&ui)), ui.rt.state.own.saved.as_str()), (false, 8, "JetBrains Mono", "Anna B"));
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), "editor.font = JetBrains Mono\neditor.tab-size = 8\neditor.wrap = false\n");
    assert!(ui.has(SETTINGS) && ui.get(APPLY).is("disabled") && !ui.has(RESET));
    assert_eq!(ui.focused().as_deref(), Some(OK));
}

#[test]
fn cancel_drops_the_changes() {
    for way in ["button", "escape"] {
        let mut ui = start();
        ui.click(option_key("editor.wrap").as_str());
        ui.click(option_key("editor.tab-size").as_str());
        ui.type_text("2");
        ui.click(row_key("own").as_str());
        ui.click("own.name");
        ui.type_text(" B");
        if way == "button" { ui.click(CANCEL) } else { ui.press("escape") }
        assert!(!ui.has(SETTINGS));
        assert_eq!((WRAP.get(flags(&ui)), TAB.get(flags(&ui)), ui.rt.state.own.saved.as_str()), (true, 4, "Anna"));
        ui.click("open");
        assert_eq!((title(&ui), ui.get(role("textbox", "Name")).value), ("Names".to_owned(), "Anna".to_owned()), "it opens where the user was");
        ui.click(row_key("editor").as_str());
        assert_eq!((ui.get(role("textbox", "Tab size")).value, ui.get(APPLY).is("disabled")), ("4".to_owned(), true));
        assert!(ui.get(role("checkbox", "Wrap long lines")).is("checked"));
    }
}

#[test]
fn a_changed_page_is_blue_and_has_a_reset_link() {
    let mut ui = start();
    let t = Theme::light();
    ui.click(option_key("editor.wrap").as_str());
    ui.click(row_key("editor.font").as_str());
    choose(&mut ui, "editor.font", 1);
    let label = |ui: &Ui<App>, page: &str, name: &str| ui.get(text(name).inside(row_key(page))).info.text_color.map(colour);
    assert_eq!((label(&ui, "editor", "Editor"), label(&ui, "tools", "Tools")), (Some(colour(t.link.colors.content)), Some(colour(t.content_color))));
    assert!(ui.tree().lines().any(|line| line.contains("\"Editor\"") && line.contains("changed")), "{}", ui.tree());
    ui.click(RESET);
    assert_eq!(ui.focused().as_deref(), Some(TREE));
    assert!(!ui.has(RESET));
    assert_eq!(ui.rt.state.settings.flags.iter().filter(|state| state.is_changed()).count(), 0);
    ui.click(row_key("editor").as_str());
    assert!(ui.has(RESET) && !ui.get(role("checkbox", "Wrap long lines")).is("checked"), "only the other page is reset");
    ui.click(OK);
    assert_eq!((WRAP.get(flags(&ui)), FONT.get(flags(&ui))), (false, "Inter"));
}

#[test]
fn a_page_of_the_app_can_reset_too() {
    let mut ui = start();
    ui.click(row_key("own").as_str());
    assert!(!ui.has(RESET));
    ui.click("own.name");
    ui.type_text(" B");
    ui.click(RESET);
    assert_eq!((ui.get(role("textbox", "Name")).value, ui.has(RESET)), ("Anna".to_owned(), false));
}

#[test]
fn a_wrong_number_keeps_the_dialog_open() {
    let mut ui = start();
    ui.click(option_key("editor.tab-size").as_str());
    ui.type_text("0");
    assert!(ui.has(text("It must be a whole number from 1 to 16.")));
    ui.click(row_key("tools").as_str());
    ui.type_text("serv");
    ui.click(OK);
    assert!(ui.has("settings.problem") && ui.has(text("Tab size must be a whole number from 1 to 16.")));
    assert_eq!((title(&ui), ui.focused()), ("Editor".to_owned(), Some(option_key("editor.tab-size"))));
    assert_eq!(pages(&ui).len(), 6, "the search is over, because it didn't show the page");
    ui.press("mod+a");
    ui.type_text("2");
    ui.click(OK);
    assert_eq!((ui.has(SETTINGS), TAB.get(flags(&ui))), (false, 2));
}

#[test]
fn a_failed_save_keeps_the_changes() {
    let folder = Folder::new("fail");
    let mut ui = start_with(folder.sources(), TestWindow::new(900.0, 700.0));
    // Nothing can replace a folder with a file in it.
    fs::create_dir_all(folder.file().join("in the way")).unwrap();
    ui.click(option_key("editor.wrap").as_str());
    ui.click(OK);
    assert!(ui.has(SETTINGS) && ui.tree().contains("The settings are not saved: "));
    assert!(WRAP.get(flags(&ui)) && !ui.get(role("checkbox", "Wrap long lines")).is("checked") && ui.has(RESET));
    fs::remove_dir_all(folder.file()).unwrap();
    ui.click(OK);
    assert!(!ui.has(SETTINGS) && !WRAP.get(flags(&ui)));
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), "editor.wrap = false\n");
}

#[test]
#[should_panic(expected = "the settings have no page `owm`")]
fn a_wrong_id_for_a_page_of_the_app_is_a_mistake() {
    let _ = Settings::new(Flags::load(LIST, Sources::default()).0, Pages::new([Page::new("own", "Names")])).own_page("owm", OWN);
}

#[test]
fn a_page_of_the_app_can_refuse() {
    let mut ui = start();
    ui.rt.state.own.refuse = true;
    ui.click(row_key("own").as_str());
    ui.click("own.name");
    ui.type_text(" B");
    ui.click(row_key("editor").as_str());
    ui.click(OK);
    assert!(ui.has(text("Names: the name is taken")));
    assert_eq!((title(&ui), ui.rt.state.own.name.text.as_str()), ("Names".to_owned(), "Anna B"));
}

/// The lists are windows of their own, also the one of a page that the app draws.
#[test]
fn the_lists_of_the_dialog_are_native_windows() {
    let mut ui = start();
    ui.click(row_key("editor.font").as_str());
    for (control, list, page) in [(option_key("editor.font"), choices_key("editor.font"), "own"), ("own.size".to_owned(), "own.sizes".to_owned(), "own")] {
        let before = shared_popup::open(&ui.rt.state).len();
        ui.click(control.as_str());
        assert!(ui.has(list.as_str()));
        assert_eq!(shared_popup::open(&ui.rt.state).len(), before + 1);
        ui.press("escape");
        assert!(!ui.has(list.as_str()) && ui.has(SETTINGS), "Escape is for the list first");
        ui.click(row_key(page).as_str());
    }
}

#[test]
fn a_file_with_a_mistake_is_told() {
    let folder = Folder::new("broken");
    fs::write(folder.file(), "editor.tab-size = many\n").unwrap();
    let mut ui = start_with(folder.sources(), TestWindow::new(900.0, 700.0));
    assert!(ui.tree().contains("`editor.tab-size` must be a whole number from 1 to 16"));
    ui.click("settings.warning.close");
    assert!(!ui.has("settings.warning"));
}

#[test]
fn an_option_says_what_the_app_uses_now() {
    let sources = Sources { arguments: vec!["--flag=editor.tab-size=2".into()], ..Sources::default() };
    let mut ui = start_with(sources, TestWindow::new(900.0, 700.0));
    assert!(ui.has(text("The command line sets it to 2 now. A change here acts at the next start without that.")));
    ui.type_text("renderer");
    assert!(ui.has(text("A change needs a restart of the app.")));
    choose(&mut ui, "look.renderer", 1);
    ui.click(APPLY);
    assert!(ui.has(text("Restart the app to use this change. Until then the value is \"auto\".")));
}

#[test]
fn a_small_window_has_all_parts() {
    let ui = start_with(Sources::default(), TestWindow::new(560.0, 420.0));
    let dialog = ui.get(SETTINGS).bounds;
    assert!(dialog[0] >= 0.0 && dialog[1] >= 0.0 && dialog[0] + dialog[2] <= 560.0 && dialog[1] + dialog[3] <= 420.0, "{dialog:?}");
    for part in [SEARCH, TREE, PAGE, OK] { assert!(ui.has(part), "{part}") }
}

/// The page can be as narrow as 280 pt, and it doesn't scroll to the side.
#[test]
fn the_controls_fit_in_a_narrow_page() {
    let mut ui = start_with(Sources::default(), TestWindow::new(560.0, 420.0));
    ui.drag("settings.split.handle", 300.0, 0.0);
    for (page, option) in [("editor", "editor.tab-size"), ("editor.font", "editor.font"), ("tools.sync", "sync.server")] {
        ui.click(row_key(page).as_str());
        let (page, control) = (ui.get(PAGE).bounds, ui.get(option_key(option).as_str()).bounds);
        assert!((page[2] - 280.0).abs() <= 2.0, "{page:?}");
        assert!(control[2] >= 90.0 && control[0] + control[2] <= page[0] + page[2] - 16.0, "{option} at {control:?} on the page {page:?}");
    }
}

#[test]
fn a_long_label_wraps() {
    const WIDE: Flag<str> = Flag::text("wide", "").title("The address of the server that keeps a copy of all the notes, also of the ones that nobody has opened for a year");
    for width in [560.0, 900.0] {
        let settings = Settings::new(Flags::load(&[WIDE.info()], Sources::default()).0, Pages::new([Page::new("wide", "Wide").option(WIDE.info())]));
        // `TestWindow` checks that everything is inside the page.
        let mut ui = TestWindow::new(width, 700.0).open(App { settings, ..app(Sources::default()) }, view);
        ui.click("open");
        assert!(ui.get(option_key("wide").as_str()).bounds[2] >= 144.0);
    }
}

#[test]
fn a_long_title_of_a_checkbox_wraps() {
    const LONG: &str = "Keep a copy of all the notes on the server, also of the ones that nobody has opened for a year, and of the ones in the bin";
    const TICK: Flag<bool> = Flag::bool("tick", false).title(LONG);
    for (width, lines) in [(560.0, 3.0), (900.0, 2.0)] {
        let settings = Settings::new(Flags::load(&[TICK.info()], Sources::default()).0, Pages::new([Page::new("tick", "Tick").option(TICK.info())]));
        // `TestWindow` checks that everything is inside the page.
        let mut ui = TestWindow::new(width, 700.0).open(App { settings, ..app(Sources::default()) }, view);
        ui.click("open");
        let (page, control) = (ui.get(PAGE).bounds, ui.get(role("checkbox", LONG)).bounds);
        assert!(control[3] >= lines * 15.0 && control[0] + control[2] <= page[0] + page[2], "{control:?} on {page:?}");
        ui.click(option_key("tick").as_str());
        assert!(ui.get(role("checkbox", LONG)).is("checked"));
    }
}

#[test]
fn a_long_name_of_a_page_stays_inside() {
    const LONG: &str = "The copies of all the notes on the server, also of the ones that nobody has opened for a year";
    for width in [560.0, 900.0] {
        let pages = Pages::new([Page::new("group", LONG).option(WRAP.info())]);
        let settings = Settings::new(Flags::load(&[WRAP.info()], Sources::default()).0, pages);
        let mut ui = TestWindow::new(width, 700.0).open(App { settings, ..app(Sources::default()) }, view);
        ui.click("open");
        // The title wraps, and the tree shortens the name.
        assert!(ui.get("settings.title").bounds[3] >= 30.0);
        assert_eq!(ui.get(row_key("group").as_str()).bounds[3], 24.0);
    }
}

#[test]
fn ok_needs_no_file_without_a_change_of_a_flag() {
    let folder = Folder::new("unread");
    fs::create_dir_all(folder.file().join("in the way")).unwrap();
    let mut ui = start_with(folder.sources(), TestWindow::new(900.0, 700.0));
    ui.click(row_key("own").as_str());
    ui.click("own.name");
    ui.type_text(" B");
    ui.click(OK);
    assert!(!ui.has(SETTINGS));
    assert_eq!(ui.rt.state.own.saved, "Anna B");
}

/// The dialog, the selected page, the lines, the names and the frame of a match, in both themes.
#[test]
fn the_dialog_is_drawn_in_the_colours_of_the_theme() {
    for t in [Theme::light(), Theme::dark()] {
        let window = TestWindow::new(900.0, 700.0);
        let mut ui = start_with(Sources::default(), if t.is_dark { window.dark() } else { window });
        let shapes = |ui: &Ui<App>| drawing(ui).iter().filter(|i| i.kind() == Some(Kind::Rect)).map(|i| ([i.rect[2] / 2.0, i.rect[3] / 2.0], drawn(i.fill), i.params[0] / 2.0, drawn(i.border))).collect::<Vec<_>>();
        let letters = |ui: &Ui<App>, c: Color| drawing(ui).iter().filter(|i| i.kind() == Some(Kind::Glyph) && drawn(i.fill) == colour(c)).count();
        let bounds = ui.get(SETTINGS).bounds;
        let panel = shapes(&ui).into_iter().find(|(size, fill, ..)| *size == [bounds[2], bounds[3]] && *fill == colour(t.popup_container.colors.background)).expect("the dialog");
        let border = native_border(&t);
        assert_eq!(panel.2, border.0);
        if border.0 > 0.0 { assert_eq!(panel.3, colour(border.1)) }
        assert!(shapes(&ui).iter().any(|(.., width, border)| *width == 1.0 && *border == colour(t.global_colors.borders.normal)), "the line around the panes");
        let row = |ui: &Ui<App>, fill: Option<Color>| shapes(ui).iter().filter(|(size, drawn, ..)| size[1] < 30.0 && size[1] > 15.0 && Some(*drawn) == fill.map(colour)).count();
        assert_eq!(row(&ui, t.lazy_tree.colors.background_selected), 1, "dark: {}", t.is_dark);
        assert_eq!(letters(&ui, t.link.colors.content), 0);
        ui.click(option_key("editor.wrap").as_str());
        ui.click(row_key("editor.font").as_str());
        assert_eq!(row(&ui, t.lazy_tree.colors.background_selected_active), 1, "dark: {}", t.is_dark);
        assert_eq!(letters(&ui, t.link.colors.content), "Editor".len(), "the page with a change");
        ui.click(row_key("editor").as_str());
        ui.type_text("indent");
        assert_eq!(marked(&ui, &t), ["editor.tab-size"]);
    }
}

#[test]
fn the_app_translates_the_dialog() {
    let folder = Folder::new("french");
    fs::write(folder.file(), "editor.tab-size = many\n").unwrap();
    let mut app = app(folder.sources());
    app.texts = AppTexts {
        language: "fr".into(),
        flags: FlagTexts {
            must_be: "Il faut {what}.".into(), whole_number_between: "un nombre de {min} à {max}".into(), needs_restart: "Demande un redémarrage.".into(),
            ignored: "Ignoré : {problem}.".into(), close_ignored: "Fermer le message".into(), ..FlagTexts::default()
        },
        settings: SettingsTexts {
            title: "Réglages".into(), cancel: "Annuler".into(), apply: "Appliquer".into(), ok: "Valider".into(), search: "Chercher un réglage".into(), placeholder: "Chercher".into(),
            no_settings: "Aucun réglage".into(), pages_found: Plural { one: Some("{count} page trouvée".into()), ..Plural::new("{count} pages trouvées") }, pages: "Liste des pages".into(),
            resize_pages: "Largeur de la liste".into(), wrong: "contient une erreur".into(), changed: "modifiée".into(), reset: "Rétablir".into(), reset_page: "Rétablir cette page".into(),
            label: "{setting} :".into(), setting_must_be: "{setting} : il faut {what}.".into(), not_saved: "Rien n'est enregistré : {why}.".into(), page_not_saved: "{page} : {why}".into(),
        },
        ..AppTexts::default()
    };
    let mut ui = TestWindow::new(900.0, 700.0).open(app, view);
    ui.click("open");
    let said = |ui: &mut Ui<App>| ui.rt.take_announcements().into_iter().map(|(text, _)| text).collect::<Vec<_>>();
    assert!(ui.has(role("dialog", "Réglages")));
    assert_eq!([CANCEL, APPLY, OK].map(|button| ui.get(button).name), ["Annuler", "Appliquer", "Valider"]);
    assert_eq!([SEARCH, TREE, "settings.split.handle", "settings.warning.close"].map(|part| ui.get(part).name), ["Chercher un réglage", "Liste des pages", "Largeur de la liste", "Fermer le message"]);
    assert!(ui.has(text("Chercher")) && ui.has(text("Tab size :")) && ui.tree().contains("Ignoré : line 1 of "));
    said(&mut ui);
    for (typed, found) in [("zzz", "Aucun réglage"), ("renderer", "1 page trouvée"), ("long", "2 pages trouvées")] {
        ui.press("mod+f");
        ui.press("mod+a");
        ui.type_text(typed);
        assert_eq!(said(&mut ui).last().map(String::as_str), Some(found));
        if typed == "zzz" { assert!(ui.has(text("Aucun réglage"))) }
        if typed == "renderer" { assert!(ui.has(text("Demande un redémarrage."))) }
    }
    ui.press("escape");
    ui.click(row_key("editor").as_str());
    ui.click(option_key("editor.wrap").as_str());
    assert!(ui.tree().contains("modifiée"));
    assert_eq!((ui.get(RESET).name.as_str(), ui.has(text("Rétablir"))), ("Rétablir cette page", true));
    ui.click(option_key("editor.tab-size").as_str());
    ui.press("mod+a");
    ui.type_text("0");
    assert!(ui.has(text("Il faut un nombre de 1 à 16.")) && ui.tree().contains("contient une erreur"));
    said(&mut ui);
    ui.click(OK);
    assert!(ui.has(text("Tab size : il faut un nombre de 1 à 16.")));
    assert_eq!(said(&mut ui), ["Tab size : il faut un nombre de 1 à 16."]);
    ui.press("mod+a");
    ui.type_text("2");
    // Nothing can replace a folder with a file in it.
    fs::remove_file(folder.file()).unwrap();
    fs::create_dir_all(folder.file().join("in the way")).unwrap();
    ui.click(OK);
    assert!(said(&mut ui).iter().any(|text| text.starts_with("Rien n'est enregistré : ")));
    fs::remove_dir_all(folder.file()).unwrap();
    ui.rt.state.own.refuse = true;
    ui.click(row_key("own").as_str());
    ui.click("own.name");
    ui.type_text("B");
    ui.click(OK);
    assert!(ui.has(text("Names : the name is taken")));
}
