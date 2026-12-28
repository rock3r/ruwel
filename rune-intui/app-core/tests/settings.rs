//! The pages of the settings: their order, what a search finds, and how a draft becomes the values of the flags.
use ruwel_app_core::{flags::{Flag, Flags, Info, Sources}, settings::{Draft, Page, PageOption, Pages}};
use std::{fs, io, path::PathBuf, process};

const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap long lines").description("They continue on the next row.");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).title("Tab size");
const FONT: Flag<str> = Flag::choice("editor.font", "Inter", &["Inter", "JetBrains Mono"]).title("Font");
const SERVER: Flag<str> = Flag::text("sync.server", "https://example.com").title("Server");
const LIST: &[Info] = &[WRAP.info(), TAB.info(), FONT.info(), SERVER.info()];

/// The list is not in the order of the tree.
fn pages() -> Pages {
    Pages::new([
        Page::new("editor", "Editor").option(WRAP.info()),
        Page::new("tools", "Tools").keywords("utilities"),
        Page::new("editor.general", "General").parent("editor").option(PageOption::from(TAB.info()).keywords("indent whitespace")),
        Page::new("tools.sync", "Sync").parent("tools").option(SERVER.info()),
        Page::new("editor.general.font", "Font").parent("editor.general").option(FONT.info()),
        Page::new("editor.colors", "Résumé Colors").parent("editor").option(PageOption::new("scheme", "Scheme").description("Straße, ŁÓDŹ, Cafe\u{301} and İzmir")),
    ])
}

fn found(text: &str) -> Vec<String> { pages().find(text).unwrap().pages().to_vec() }
fn options(text: &str) -> Vec<&'static str> {
    let found = pages().find(text).unwrap();
    ["editor.wrap", "editor.tab-size", "editor.font", "scheme", "sync.server"].into_iter().filter(|id| found.has_option(id)).collect()
}
fn shown(text: &str) -> Vec<String> {
    let (pages, found) = (pages(), pages().find(text).unwrap());
    pages.iter().map(|page| page.id().to_owned()).filter(|id| found.shows(id)).collect()
}

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-settings-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf { self.0.join("settings") }
    fn load(&self) -> Flags { Flags::load(LIST, Sources { saved: Some(self.file()), ..Sources::default() }).0 }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn the_pages_are_in_the_order_of_the_tree() {
    let pages = pages();
    assert_eq!(pages.iter().map(Page::id).collect::<Vec<_>>(), ["editor", "editor.general", "editor.general.font", "editor.colors", "tools", "tools.sync"]);
    assert_eq!(pages.above("editor.general.font").map(Page::title).collect::<Vec<_>>(), ["Editor", "General"]);
    assert_eq!(pages.above("tools.sync").map(Page::title).collect::<Vec<_>>(), ["Tools"]);
    assert_eq!(pages.above("editor").count(), 0);
    assert_eq!(pages.under(None).map(Page::id).collect::<Vec<_>>(), ["editor", "tools"]);
    assert_eq!(pages.under(Some("editor")).map(Page::id).collect::<Vec<_>>(), ["editor.general", "editor.colors"]);
}

#[test]
#[should_panic(expected = "must come after its parent `none`")]
fn a_page_needs_its_parent() { Pages::new([Page::new("a", "A").parent("none")]); }

#[test]
#[should_panic(expected = "two pages of the settings have the id `a`")]
fn two_pages_cannot_have_one_id() { Pages::new([Page::new("a", "A"), Page::new("a", "B")]); }

#[test]
fn each_text_of_a_page_and_an_option_is_found() {
    assert_eq!(found("tools"), ["tools"]);
    assert_eq!(found("utilities"), ["tools"]);
    for text in ["tab size", "whitespace"] { assert_eq!((found(text), options(text)), (vec!["editor.general".to_owned()], vec!["editor.tab-size"]), "{text}") }
    assert_eq!((found("continue"), options("continue")), (vec!["editor".to_owned()], vec!["editor.wrap"]));
    // What the user can choose, though the page shows only the choice of now.
    assert_eq!(options("jetbrains"), ["editor.font"]);
}

#[test]
fn every_word_must_be_the_start_of_a_word() {
    assert_eq!(options("li wr LONG"), ["editor.wrap"]);
    assert!(found("rap").is_empty(), "the middle of a word");
    assert!(found("wrap server").is_empty(), "the words are on two pages");
    assert_eq!(options("tab-size"), ["editor.tab-size"], "a sign is only a space");
    for text in ["", "  ", "?!"] { assert!(pages().find(text).is_none(), "{text:?}") }
}

#[test]
fn accents_and_case_make_no_difference() {
    for text in ["resume", "RÉSUMÉ", "re\u{301}sume\u{301}"] { assert_eq!(found(text), ["editor.colors"], "{text}") }
    for text in ["strasse", "STRAẞE", "lodz", "łódź", "café", "cafe", "izmir"] { assert_eq!(options(text), ["scheme"], "{text}") }
}

#[test]
fn a_word_can_be_in_the_title_of_the_page_or_above_it() {
    assert_eq!((found("editor tab"), options("editor tab")), (vec!["editor.general".to_owned()], vec!["editor.tab-size"]));
    assert_eq!(found("editor font"), ["editor.general.font"]);
    // The title alone doesn't find what is on the page.
    assert_eq!((found("editor"), options("editor")), (vec!["editor".to_owned()], vec![]));
}

#[test]
fn a_page_with_the_name_comes_before_a_page_with_an_option() {
    let pages = Pages::new([Page::new("a", "Look").option(PageOption::new("x", "Font")), Page::new("b", "Font")]);
    assert_eq!(pages.find("font").unwrap().pages(), ["b", "a"]);
}

#[test]
fn an_option_on_two_pages_is_found_on_both() {
    let pages = Pages::new([Page::new("a", "Editor").option(WRAP.info()), Page::new("b", "Viewer").option(WRAP.info())]);
    assert_eq!(pages.find("wrap").unwrap().pages(), ["a", "b"]);
}

#[test]
fn the_tree_shows_what_is_above_a_match_and_under_a_name() {
    assert_eq!(shown("tab size"), ["editor", "editor.general"]);
    assert_eq!(shown("general"), ["editor", "editor.general", "editor.general.font"]);
    assert_eq!(shown("server"), ["tools", "tools.sync"]);
    assert!(shown("nothing").is_empty());
}

#[test]
fn a_draft_changes_nothing_before_it_is_applied() {
    let folder = Folder::new("draft");
    let (mut flags, mut draft) = (folder.load(), Draft::default());
    draft.set(&flags, "editor.tab-size", "8");
    draft.set(&flags, "editor.wrap", "false");
    assert!(draft.is_changed("editor.tab-size") && !draft.is_changed("sync.server"));
    assert_eq!((TAB.get(&flags), folder.file().exists()), (4, false));
    draft.reset("editor.wrap");
    draft.apply(&mut flags).unwrap();
    assert!(draft.is_empty());
    assert_eq!((TAB.get(&flags), WRAP.get(&flags)), (8, true));
    let next = folder.load();
    assert_eq!((TAB.get(&next), WRAP.get(&next), fs::read_to_string(folder.file()).unwrap()), (8, true, "editor.tab-size = 8\n".to_owned()));
}

#[test]
fn the_value_of_now_is_no_change() {
    let (flags, mut draft) = (Folder::new("same").load(), Draft::default());
    for text in ["8", "4"] { draft.set(&flags, "editor.tab-size", text) }
    assert!(draft.is_empty());
    draft.set(&flags, "editor.tab-size", "04");
    draft.set(&flags, "not.there", "1");
    assert!(draft.is_empty());
}

#[test]
fn a_draft_can_be_wrong_and_is_not_applied_then() {
    let folder = Folder::new("wrong");
    let (mut flags, mut draft) = (folder.load(), Draft::default());
    draft.set(&flags, "editor.wrap", "false");
    draft.set(&flags, "editor.tab-size", "80");
    assert_eq!(draft.value(flags.state("editor.tab-size").unwrap()), Err("a whole number from 1 to 16".to_owned()));
    let error = draft.apply(&mut flags).unwrap_err();
    assert_eq!((error.kind(), error.to_string()), (io::ErrorKind::InvalidInput, "`editor.tab-size` must be a whole number from 1 to 16".to_owned()));
    // The good change waits too.
    assert_eq!((WRAP.get(&flags), folder.file().exists(), draft.is_changed("editor.wrap")), (true, false, true));
}

#[test]
fn a_failed_save_loses_nothing() {
    let folder = Folder::new("fail");
    let (mut flags, mut draft) = (folder.load(), Draft::default());
    // Nothing can replace a folder with a file in it.
    fs::create_dir_all(folder.file().join("in the way")).unwrap();
    for (id, text) in [("editor.tab-size", "8"), ("sync.server", "https://b.example.com")] { draft.set(&flags, id, text) }
    assert!(draft.apply(&mut flags).is_err());
    assert_eq!((TAB.get(&flags), SERVER.get(&flags)), (4, "https://example.com"), "the app still has what is in the file");
    assert!(draft.is_changed("editor.tab-size") && draft.is_changed("sync.server"));
    assert!(Draft::default().apply(&mut flags).is_ok(), "without a change there is nothing to save");
    fs::remove_dir_all(folder.file()).unwrap();
    draft.apply(&mut flags).unwrap();
    assert_eq!((TAB.get(&folder.load()), SERVER.get(&folder.load())), (8, "https://b.example.com"));
}

#[test]
fn a_file_keeps_what_this_version_does_not_know() {
    let folder = Folder::new("unknown");
    let old = "# mine\nfrom.a.newer.version = 5\neditor.tab-size = many\nno sign\n";
    fs::write(folder.file(), old).unwrap();
    let (mut flags, mut draft) = (folder.load(), Draft::default());
    assert_eq!(flags.problems().len(), 2, "{:?}", flags.problems());
    draft.set(&flags, "editor.wrap", "false");
    draft.apply(&mut flags).unwrap();
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), format!("{old}editor.wrap = false\n"));
}
