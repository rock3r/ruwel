//! The bug report dialog, driven without a window. The runtime stands in for the clipboard, the file dialogs and the
//! drag of another app.
use rune::{
    ClipboardContent, ClipboardImage, CloseResponse, Cx, El, Env, FileDialogKind, Key, KeyEvent, LiveRegion, Mods, PathAction, Runtime, clipboard::MemoryClipboard, col,
};
use ruwel::{
    AccessibilityValue, ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded,
    theme::{AppTexts, BugReportErrorTexts, BugReportTexts, Plural, Texts},
};
use ruwel_app::bug_report::{self, BugReport, MAX_ATTACHMENT, bug_report_dialog, crash_banner};
use ruwel_app_core::{crash::{Config, CrashReport, Crashes}, redact::Redactor, report::Source};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread::sleep,
    time::Duration,
};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

type Rt = Runtime<App>;
const PASTE: Mods = if cfg!(target_os = "macos") { Mods { logo: true, ..Mods::CMD } } else { Mods { cmd: true, ..Mods::CTRL } };
const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
const LARGE: (f32, f32) = (900.0, 700.0);
const SMALL: (f32, f32) = (420.0, 480.0);

fn view(s: &App, cx: &mut Cx<App>) -> El { view_in(Theme::light(), s, cx) }
fn view_in(t: Theme, s: &App, cx: &mut Cx<App>) -> El {
    let open = |s: &mut App| bug_report::open(s, |s| &mut s.report);
    col().w_full().h_full()
        .children(crash_banner(s, &t, &s.icons, cx.env().scale, |s| &s.report, |s| &mut s.report))
        .child(button(s, &t, "open", "Report a Bug", ButtonKind::Outlined, true, open))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
}

fn two_sources() -> Vec<Source> { vec![Source::new("system.txt", || Ok("OS: Test")), Source::new("app.log", || Ok("one\ntwo\n"))] }

fn runtime(size: (f32, f32), report: BugReport, view: fn(&App, &mut Cx<App>) -> El) -> Rt {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let mut rt = ruwel::fonts::runtime(App { ix: Ix::default(), icons, scrolls: Scrolls::default(), report: report.redactor(Redactor::none()) }, view, size, Env::new(false, 2.0));
    rt.poll = Some(|s, _, tx| s.report.poll(tx, &AppTexts::ENGLISH));
    rt
}

fn start_with(size: (f32, f32), sources: impl Fn() -> Vec<Source> + 'static) -> Rt {
    let mut rt = runtime(size, BugReport::new("Notes", sources), view);
    settle(&mut rt);
    click(&mut rt, "open");
    assert!(rt.find("bug_report").is_some(), "it opens");
    rt
}
fn start() -> Rt { start_with(LARGE, two_sources) }

fn settle(rt: &mut Rt) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }
#[track_caller]
fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn key(rt: &mut Rt, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}
fn write(rt: &mut Rt, text: &str) { rt.paste(text); settle(rt) }
/// The key of the element with the focus, or of the nearest one around it.
fn focused(rt: &Rt) -> String {
    let path = rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
    path.split('/').rfind(|part| part.starts_with("bug_report.") && !part.ends_with(".content") || *part == "open").unwrap_or_default().to_owned()
}
#[track_caller]
fn wait(rt: &mut Rt, what: &str) {
    for _ in 0..1000 {
        settle(rt);
        if rt.find(what).is_some() { return }
        sleep(Duration::from_millis(10));
    }
    panic!("no {what} after 10 seconds");
}
fn texts(rt: &Rt) -> Vec<String> { rt.elements().into_iter().filter_map(|e| e.text).collect() }
fn says(rt: &Rt, text: &str) -> bool { texts(rt).iter().any(|shown| shown.contains(text)) }
fn said(rt: &mut Rt) -> Vec<(String, LiveRegion)> { rt.take_announcements() }
fn enabled(rt: &Rt, key: &str) -> bool { !rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).disabled }
/// The labels of the elements whose key has this start, and nothing after its number.
fn labels(rt: &Rt, start: &str) -> Vec<String> {
    rt.elements().into_iter().filter(|e| e.key.as_deref().and_then(|key| key.strip_prefix(start)).is_some_and(|n| n.parse::<u64>().is_ok())).filter_map(|e| e.label).collect()
}
fn attachments(rt: &Rt) -> Vec<String> { labels(rt, "bug_report.attachment") }
fn files(rt: &Rt) -> Vec<String> { labels(rt, "bug_report.file") }
/// The key of the button that removes the attachment at this place.
fn remove(rt: &Rt, i: usize) -> String { rt.elements().into_iter().filter_map(|e| e.key).filter(|key| key.ends_with(".remove")).nth(i).unwrap() }

/// Goes to the preview, and waits for it.
#[track_caller]
fn next(rt: &mut Rt) { click(rt, "bug_report.next"); wait(rt, "bug_report.files") }
/// Saves through the file dialog, and waits for the answer.
fn save(rt: &mut Rt, path: &Path) {
    click(rt, "bug_report.save");
    assert_eq!(rt.file_dialog().map(|(kind, options)| (kind, options.file_name.clone())), Some((FileDialogKind::Save, Some("Notes bug report.zip".to_owned()))));
    rt.resolve_file_dialog(Some(path.to_owned())).unwrap();
    for _ in 0..1000 {
        settle(rt);
        if says(rt, "The report is saved in") || says(rt, "The report is not saved") { return }
        sleep(Duration::from_millis(10));
    }
    panic!("no answer after 10 seconds");
}

/// A folder of a test, which is empty and goes away.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-bug-report-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf { let path = self.0.join(name); fs::write(&path, bytes).unwrap(); path }
    /// A file that has this many bytes, and takes no place on the disk.
    fn huge(&self, name: &str, bytes: u64) -> PathBuf { let path = self.0.join(name); File::create(&path).unwrap().set_len(bytes).unwrap(); path }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn unzip(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..zip.len()).map(|i| {
        let mut file = zip.by_index(i).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        (file.name().unwrap().into_owned(), bytes)
    }).collect()
}

fn image() -> ClipboardImage { ClipboardImage::from_rgba(40, 20, &[[200, 30, 30, 255]; 800].concat()).unwrap() }

/// The middle of the dialog.
fn middle(rt: &Rt) -> Option<(f32, f32)> { rt.find("bug_report") }

// Write.

#[test]
fn it_opens_with_the_focus_in_the_description() {
    let rt = start();
    assert_eq!(focused(&rt), "bug_report.description");
    assert!(!enabled(&rt, "bug_report.next"), "there is nothing to report");
    assert!(says(&rt, "Report a Bug in Notes") && says(&rt, "Nothing is sent.") && says(&rt, "This is system.txt and app.log."), "{:?}", texts(&rt));
}

#[test]
fn next_needs_a_description_or_an_attachment() {
    let folder = Folder::new("needs");
    let mut rt = start();
    write(&mut rt, " \n ");
    assert!(!enabled(&rt, "bug_report.next"), "spaces are no description");
    write(&mut rt, "It stops.");
    assert!(enabled(&rt, "bug_report.next"));
    let mut rt = start();
    rt.drop_files(vec![folder.file("a.txt", b"a")], middle(&rt));
    settle(&mut rt);
    assert!(enabled(&rt, "bug_report.next"));
}

#[test]
fn the_picker_attaches_files() {
    let folder = Folder::new("picker");
    let (a, b) = (folder.file("a.txt", b"12345"), folder.file("b.log", &[b'x'; 1500]));
    let mut rt = start();
    click(&mut rt, "bug_report.attach");
    assert!(rt.file_dialog().is_some_and(|(kind, _)| kind == FileDialogKind::Open) && rt.file_dialog_multiple());
    rt.resolve_file_dialog_files(Some(vec![a.clone(), b])).unwrap();
    settle(&mut rt);
    assert_eq!(attachments(&rt), ["a.txt, 5 bytes", "b.log, 1.5 KB"]);
    // Cancel changes nothing, and neither does the same file again.
    for answer in [None, Some(vec![a])] {
        click(&mut rt, "bug_report.attach");
        rt.resolve_file_dialog_files(answer).unwrap();
        settle(&mut rt);
        assert_eq!(attachments(&rt).len(), 2);
    }
    click(&mut rt, "bug_report.attach");
    rt.refuse_file_dialog("no portal");
    settle(&mut rt);
    assert!(says(&rt, "Files can't be chosen: no portal"), "{:?}", texts(&rt));
}

#[test]
fn a_drop_anywhere_attaches_files_and_shows_that_it_will() {
    let folder = Folder::new("drop");
    let file = folder.file("a.txt", b"a");
    let mut rt = start();
    for at in [rt.find("bug_report"), rt.find("bug_report.description"), rt.find("bug_report.next"), rt.find("bug_report_title")] {
        rt.drag_files(vec![file.clone()], at);
        settle(&mut rt);
        assert!(rt.find("bug_report.drop").is_some(), "it shows at {at:?}");
        rt.drag_files_leave();
        settle(&mut rt);
        assert!(rt.find("bug_report.drop").is_none(), "it goes away with the file");
        assert!(attachments(&rt).is_empty());
        rt.drag_files(vec![file.clone()], at);
        settle(&mut rt);
        rt.drop_files(vec![file.clone()], at);
        settle(&mut rt);
        assert!(rt.find("bug_report.drop").is_none());
        assert_eq!(attachments(&rt), ["a.txt, 1 byte"]);
        let key = remove(&rt, 0);
        click(&mut rt, &key);
        assert!(attachments(&rt).is_empty());
    }
}

/// With the focus in the description, and on a button.
#[test]
fn a_paste_attaches_images_and_files() {
    let folder = Folder::new("paste");
    let file = folder.file("a.txt", b"a");
    for on_button in [false, true] {
        let mut rt = start();
        let clipboard: MemoryClipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        if on_button { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), "bug_report.attach") }
        clipboard.set_content(ClipboardContent::new("").with_image(image()));
        key(&mut rt, Key::Command('v'), PASTE);
        clipboard.set_content(ClipboardContent::new("a.txt").with_files(vec![file.clone()]));
        key(&mut rt, Key::Command('v'), PASTE);
        let png = image().png().len();
        assert_eq!(attachments(&rt), [format!("pasted image.png, {png} bytes"), "a.txt, 1 byte".to_owned()], "on a button: {on_button}");
        next(&mut rt);
        assert_eq!(files(&rt)[1..3], [format!("pasted image.png, {png} bytes"), "a.txt, 1 byte".to_owned()]);
        assert!(!files(&rt).iter().any(|file| file.starts_with("description")), "the description is still empty");
    }
}

/// A word processor puts an image of the text next to it.
#[test]
fn a_paste_of_text_goes_into_the_description() {
    let mut rt = start();
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    for content in [ClipboardContent::new("plain "), ClipboardContent::new("text").with_image(image())] {
        clipboard.set_content(content);
        key(&mut rt, Key::Command('v'), PASTE);
    }
    assert!(attachments(&rt).is_empty());
    assert!(texts(&rt).iter().any(|text| text == "plain text"), "{:?}", texts(&rt));
}

#[test]
fn what_does_not_fit_or_is_no_file_is_refused_with_a_reason() {
    let folder = Folder::new("refused");
    let mut rt = start();
    let drop = |rt: &mut Rt, files: Vec<PathBuf>| { rt.drop_files(files, middle(rt)); settle(rt) };
    drop(&mut rt, vec![folder.huge("big.mov", MAX_ATTACHMENT + 1), folder.huge("most.bin", MAX_ATTACHMENT), folder.0.clone(), folder.0.join("gone.txt")]);
    assert_eq!(attachments(&rt), ["most.bin, 10 MB"]);
    for reason in ["big.mov is too large. A file can have at most 10 MB.", "is a folder. Make a zip of it", "gone.txt can't be read"] { assert!(says(&rt, reason), "{reason} in {:?}", texts(&rt)) }
    assert!(said(&mut rt).iter().any(|(text, how)| text.contains("big.mov") && *how == LiveRegion::Assertive));
    drop(&mut rt, vec![folder.huge("second.bin", MAX_ATTACHMENT), folder.file("third.txt", b"1")]);
    assert_eq!(attachments(&rt), ["most.bin, 10 MB", "second.bin, 10 MB"]);
    assert!(says(&rt, "There is no room for third.txt. All files together can have at most 20 MB.") && !says(&rt, "big.mov"), "{:?}", texts(&rt));
    click(&mut rt, "bug_report.problem.close");
    assert!(!says(&rt, "third.txt"));
    assert_eq!(focused(&rt), "bug_report.description");
    drop(&mut rt, (0..5).map(|n| folder.0.join(format!("gone{n}.txt"))).collect());
    assert!(says(&rt, "gone2.txt") && !says(&rt, "gone3.txt") && says(&rt, "2 more can't be attached."), "{:?}", texts(&rt));
}

#[test]
fn the_keyboard_removes_attachments() {
    let folder = Folder::new("remove");
    let mut rt = start();
    rt.drop_files(["a", "b", "c"].map(|name| folder.file(name, b"1")).to_vec(), middle(&rt));
    settle(&mut rt);
    for _ in 0..4 { key(&mut rt, Key::Tab, Mods::NONE) }
    assert_eq!(focused(&rt), remove(&rt, 1));
    said(&mut rt);
    for (rest, at) in [(&["a, 1 byte", "c, 1 byte"][..], 1), (&["a, 1 byte"], 0)] {
        key(&mut rt, Key::Enter, Mods::NONE);
        assert_eq!(attachments(&rt), rest);
        assert_eq!(said(&mut rt).len(), 1);
        assert_eq!(focused(&rt), remove(&rt, at), "the focus goes to the next one, or the last");
    }
    key(&mut rt, Key::Text(" ".into()), Mods::NONE);
    assert!(attachments(&rt).is_empty());
    assert_eq!(focused(&rt), "bug_report.attach");
    assert_eq!(said(&mut rt)[0].0, "a is removed.");
}

/// The controls are in the dialog for `interaction`: only the one with the focus looks so.
#[test]
fn one_control_looks_focused() {
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    assert_eq!((focused(&rt).as_str(), &rt.state.ix.focused, rt.state.ix.focused_behind.as_deref()), ("bug_report.files", &None, Some("open")), "the button behind keeps its look, and Cancel has none");
}

/// Enter is a new line in the description. In the list of files it goes on, as the default button does.
#[test]
fn enter_goes_on_from_the_list_of_files() {
    let mut rt = start();
    write(&mut rt, "It stops.");
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(focused(&rt), "bug_report.description");
    next(&mut rt);
    assert_eq!((focused(&rt).as_str(), rt.file_dialog().is_none()), ("bug_report.files", true));
    key(&mut rt, Key::Enter, Mods::NONE);
    assert!(rt.file_dialog().is_some_and(|(kind, _)| kind == FileDialogKind::Save));
}

/// Tab goes through all controls and around, and a tab is never typed.
#[test]
fn tab_reaches_every_control() {
    let folder = Folder::new("tab");
    let mut rt = start();
    write(&mut rt, "It stops.");
    rt.drop_files(vec![folder.file("a", b"1")], middle(&rt));
    settle(&mut rt);
    let remove = remove(&rt, 0);
    let around = ["bug_report.attach", "bug_report.screenshot", &remove, "bug_report.app_data", "bug_report.cancel", "bug_report.next", "bug_report.description"];
    for control in around { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), control) }
    key(&mut rt, Key::Tab, SHIFT);
    assert_eq!(focused(&rt), "bug_report.next");
    key(&mut rt, Key::Enter, Mods::NONE);
    wait(&mut rt, "bug_report.files");
    assert_eq!(focused(&rt), "bug_report.files");
    for control in ["bug_report.contents", "bug_report.back", "bug_report.cancel", "bug_report.save", "bug_report.files"] { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), control) }
    assert!(says(&rt, "description.txt") && says(&rt, "9 bytes"), "no tab is in it: {:?}", texts(&rt));
}

#[test]
fn the_data_of_the_app_can_be_left_out() {
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    assert_eq!(files(&rt).iter().map(|file| file.split(',').next().unwrap()).collect::<Vec<_>>(), ["report.txt", "description.txt", "system.txt", "app.log"]);
    click(&mut rt, "bug_report.back");
    click(&mut rt, "bug_report.app_data");
    next(&mut rt);
    assert_eq!(files(&rt).iter().map(|file| file.split(',').next().unwrap()).collect::<Vec<_>>(), ["report.txt", "description.txt"]);
    let rt = start_with(LARGE, Vec::new);
    assert!(rt.find("bug_report.app_data").is_none(), "an app without sources asks nothing");
}

// Check.

#[test]
fn back_keeps_all_input() {
    let folder = Folder::new("back");
    let mut rt = start();
    write(&mut rt, "It stops.");
    rt.drop_files(vec![folder.file("a", b"1")], middle(&rt));
    click(&mut rt, "bug_report.app_data");
    next(&mut rt);
    click(&mut rt, "bug_report.back");
    assert_eq!(focused(&rt), "bug_report.description");
    assert_eq!(attachments(&rt), ["a, 1 byte"]);
    assert!(says(&rt, "It stops."));
    write(&mut rt, " Always.");
    next(&mut rt);
    assert_eq!(files(&rt).len(), 3, "the app's data is still left out");
    key(&mut rt, Key::Down, Mods::NONE);
    assert!(says(&rt, "It stops. Always."), "{:?}", texts(&rt));
}

/// The sources give something else each time, so a second look at them would show.
#[test]
fn the_zip_has_what_the_preview_shows() {
    let folder = Folder::new("same");
    let count = Arc::new(Mutex::new(0));
    let mut rt = start_with(LARGE, move || { let count = count.clone(); vec![Source::new("count.txt", move || { let mut n = count.lock().unwrap(); *n += 1; Ok(format!("this is look {n}")) })] });
    write(&mut rt, "It stops.");
    let bytes: Vec<u8> = (0..=255).collect();
    rt.drop_files(vec![folder.file("a.bin", &bytes)], middle(&rt));
    settle(&mut rt);
    next(&mut rt);
    assert!(says(&rt, "The files in this report:") && says(&rt, "count.txt: 14 bytes."), "report.txt is first: {:?}", texts(&rt));
    key(&mut rt, Key::End, Mods::NONE);
    assert!(says(&rt, "this is look 1"));
    let to = folder.0.join("report.zip");
    save(&mut rt, &to);
    let zip = unzip(&to);
    assert_eq!(zip.iter().map(|(name, bytes)| format!("{name}, {} bytes", bytes.len())).collect::<Vec<_>>(), files(&rt));
    assert_eq!(zip[1], ("description.txt".to_owned(), b"It stops.".to_vec()));
    assert_eq!(zip[2], ("a.bin".to_owned(), bytes));
    assert_eq!(zip[3], ("count.txt".to_owned(), b"this is look 1".to_vec()));
}

#[test]
fn a_file_that_changes_after_the_preview_is_saved_as_it_was() {
    let folder = Folder::new("changes");
    let mut rt = start();
    let file = folder.file("a.txt", b"before");
    rt.drop_files(vec![file.clone()], middle(&rt));
    settle(&mut rt);
    next(&mut rt);
    fs::write(&file, "after").unwrap();
    let to = folder.0.join("report.zip");
    save(&mut rt, &to);
    assert_eq!(unzip(&to)[1].1, b"before");
}

#[test]
fn the_collection_can_be_cancelled() {
    let (go, wait_for_go) = mpsc::channel::<()>();
    let wait_for_go = Arc::new(Mutex::new(wait_for_go));
    let mut rt = start_with(LARGE, move || { let wait = wait_for_go.clone(); vec![Source::new("slow.txt", move || { let _ = wait.lock().unwrap().recv(); Ok("slow") })] });
    write(&mut rt, "It stops.");
    for cancel in [|rt: &mut Rt| key(rt, Key::Escape, Mods::NONE), |rt: &mut Rt| click(rt, "bug_report.cancel")] {
        click(&mut rt, "bug_report.next");
        assert!(says(&rt, "Collecting the Report") && rt.find("bug_report.files").is_none(), "{:?}", texts(&rt));
        assert_eq!(focused(&rt), "bug_report.cancel");
        assert_eq!(said(&mut rt)[0].0, "Collecting the files of the report.");
        cancel(&mut rt);
        assert!(says(&rt, "It stops."), "the input is there");
        assert_eq!(focused(&rt), "bug_report.description");
        go.send(()).unwrap();
        sleep(Duration::from_millis(50));
        settle(&mut rt);
        assert!(rt.find("bug_report.files").is_none(), "the result of a cancelled collection is not shown");
    }
    go.send(()).unwrap();
    next(&mut rt);
    assert_eq!(files(&rt).len(), 3);
}

#[test]
fn a_failed_save_stays_open_and_can_be_tried_again() {
    let folder = Folder::new("failed");
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    said(&mut rt);
    save(&mut rt, &folder.0.join("no such folder/report.zip"));
    assert!(says(&rt, "The report is not saved: ") && rt.find("bug_report.show").is_none());
    assert!(said(&mut rt).iter().any(|(text, how)| text.contains("not saved") && *how == LiveRegion::Assertive));
    assert_eq!(focused(&rt), "bug_report.save");
    // Cancel in the save dialog changes nothing.
    click(&mut rt, "bug_report.save");
    rt.resolve_file_dialog(None).unwrap();
    settle(&mut rt);
    assert!(rt.find("bug_report.files").is_some());
    click(&mut rt, "bug_report.save");
    rt.refuse_file_dialog("no portal");
    settle(&mut rt);
    assert!(says(&rt, "The report is not saved: no portal"), "{:?}", texts(&rt));
    let to = folder.0.join("report.zip");
    save(&mut rt, &to);
    assert!(says(&rt, &format!("The report is saved in {}", to.display())) && !says(&rt, "not saved"), "{:?}", texts(&rt));
    assert_eq!(unzip(&to).len(), 4);
    assert_eq!(said(&mut rt).last().unwrap().0, "The report is saved.");
}

/// The dialog of the OS asked about the file that is there. It did not ask about a name that the user did not give.
#[test]
fn a_file_is_replaced_only_when_the_user_was_asked() {
    let folder = Folder::new("replace");
    let there = folder.file("report.zip", b"old");
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    save(&mut rt, &folder.0.join("report"));
    assert!(says(&rt, "there is a file already with the name") && fs::read(&there).unwrap() == b"old", "{:?}", texts(&rt));
    save(&mut rt, &there);
    assert_eq!(unzip(&there).len(), 4);
    save(&mut rt, &folder.0.join("other"));
    assert!(folder.0.join("other.zip").exists(), "the name gets its extension");
}

#[test]
fn after_the_save_the_file_can_be_shown_and_the_dialog_closes() {
    let folder = Folder::new("show");
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    let to = folder.0.join("report.zip");
    save(&mut rt, &to);
    assert_eq!(focused(&rt), "bug_report.cancel", "this is Close now");
    assert!(!rt.state.report.has_unsaved_input());
    click(&mut rt, "bug_report.show");
    let requests = rt.take_path_requests();
    assert!(requests.len() == 1 && requests[0].path == to && requests[0].action == PathAction::Reveal, "{requests:?}");
    key(&mut rt, Key::Escape, Mods::NONE);
    assert!(!rt.state.report.is_open() && rt.find("bug_report").is_none(), "there is nothing to lose");
    assert_eq!(focused(&rt), "open");
}

#[test]
fn a_new_input_after_the_save_is_not_lost() {
    let folder = Folder::new("again");
    let mut rt = start();
    write(&mut rt, "It stops.");
    next(&mut rt);
    save(&mut rt, &folder.0.join("report.zip"));
    click(&mut rt, "bug_report.back");
    write(&mut rt, " Always.");
    assert!(rt.state.report.has_unsaved_input());
    key(&mut rt, Key::Escape, Mods::NONE);
    assert!(says(&rt, "Discard the report?"));
}

#[test]
fn escape_asks_before_it_loses_input() {
    let folder = Folder::new("ask");
    let mut rt = start();
    key(&mut rt, Key::Escape, Mods::NONE);
    assert!(!rt.state.report.is_open(), "there is nothing to lose");
    assert_eq!(focused(&rt), "open");
    for with_file in [false, true] {
        for leave in [|rt: &mut Rt| key(rt, Key::Escape, Mods::NONE), |rt: &mut Rt| click(rt, "bug_report.cancel")] {
            let mut rt = start();
            if with_file { rt.drop_files(vec![folder.file("a", b"1")], middle(&rt)); settle(&mut rt) } else { write(&mut rt, "It stops.") }
            for step in ["bug_report.description", "bug_report.files"] {
                leave(&mut rt);
                assert!(says(&rt, "Discard the report?"));
                assert_eq!(focused(&rt), "bug_report.keep", "Enter keeps it");
                // Escape and Enter both keep it.
                key(&mut rt, if with_file { Key::Escape } else { Key::Enter }, Mods::NONE);
                assert_eq!(focused(&rt), step);
                if step == "bug_report.description" {
                    assert_eq!((says(&rt, "It stops."), attachments(&rt).len()), (!with_file, with_file as usize));
                    next(&mut rt);
                }
            }
            leave(&mut rt);
            click(&mut rt, "bug_report.discard");
            assert!(!rt.state.report.is_open());
            assert_eq!(focused(&rt), "open");
        }
    }
}

/// The close button of the window, which `App::on_close_request` hears.
#[test]
fn the_window_asks_before_it_closes() {
    // The source ends only with the test, however slow the computer is.
    let (_end, ended) = std::sync::mpsc::channel::<()>();
    let ended = std::sync::Arc::new(std::sync::Mutex::new(ended));
    let mut rt = start_with(LARGE, move || { let ended = ended.clone(); vec![Source::new("slow.txt", move || { let _ = ended.lock().unwrap().recv(); Ok("slow") })] });
    let close = |rt: &mut Rt| { let mut answer = None; rt.update(|s, tx| answer = Some(bug_report::may_close(s, tx, |s| &mut s.report))); settle(rt); answer.unwrap() };
    assert_eq!(close(&mut rt), CloseResponse::Close);
    write(&mut rt, "It stops.");
    for collecting in [false, true] {
        if collecting { click(&mut rt, "bug_report.next") }
        assert_eq!(close(&mut rt), CloseResponse::Defer);
        assert!(says(&rt, "Discard the report?"));
        assert_eq!(focused(&rt), "bug_report.keep");
        key(&mut rt, Key::Enter, Mods::NONE);
        assert!(says(&rt, "It stops.") && focused(&rt) == "bug_report.description");
    }
    close(&mut rt);
    click(&mut rt, "bug_report.discard");
    assert_eq!(close(&mut rt), CloseResponse::Close);
}

// The contents.

/// Each row of a long text can be reached, and only the ones in view are made.
#[test]
fn a_long_text_shows_a_part_and_scrolls_with_the_keys() {
    let long: String = (0..50_000).map(|n| format!("line {n} of the log\n")).collect();
    let mut rt = start_with(LARGE, move || { let long = long.clone(); vec![Source::new("app.log", move || Ok(long))] });
    write(&mut rt, "It stops.");
    next(&mut rt);
    key(&mut rt, Key::End, Mods::NONE);
    let lines = |rt: &Rt| texts(rt).into_iter().filter(|text| text.starts_with("line ")).collect::<Vec<_>>();
    assert!(lines(&rt)[0] == "line 0 of the log" && lines(&rt).len() < 100, "{}", lines(&rt).len());
    key(&mut rt, Key::Tab, Mods::NONE);
    assert_eq!(focused(&rt), "bug_report.contents");
    for (press, first, last) in [(Key::PageDown, 1, 100), (Key::End, 49_900, 49_999), (Key::Home, 0, 100)] {
        key(&mut rt, press, Mods::NONE);
        let lines = lines(&rt);
        assert!(lines.contains(&format!("line {last} of the log")) || last == 100, "{lines:?}");
        assert!(lines[0].split(' ').nth(1).unwrap().parse::<u32>().unwrap() >= first || first == 1, "{lines:?}");
    }
    key(&mut rt, Key::Down, Mods::NONE);
    let after_one = rt.state.scrolls.offset(view_key(&rt));
    key(&mut rt, Key::PageDown, Mods::NONE);
    let after_page = rt.state.scrolls.offset(view_key(&rt));
    assert!(after_one > 10.0 && after_one < 30.0 && after_page > 200.0, "{after_one} {after_page}");
    // Another file starts at its top.
    key(&mut rt, Key::Tab, SHIFT);
    key(&mut rt, Key::Up, Mods::NONE);
    assert_eq!(rt.state.scrolls.offset(view_key(&rt)), 0.0);
}
fn view_key(rt: &Rt) -> String { rt.elements().into_iter().filter_map(|e| e.key).find(|key| key.starts_with("bug_report.contents") && key.ends_with(".view")).unwrap() }

#[test]
fn an_image_is_shown_and_other_bytes_have_a_note() {
    let folder = Folder::new("kinds");
    let mut rt = start();
    let broken = [&image().png()[..60], &[0; 40]].concat();
    rt.drop_files(vec![folder.file("a.png", image().png()), folder.file("b.bin", &[0, 159, 146, 150]), folder.file("broken.png", &broken)], middle(&rt));
    settle(&mut rt);
    next(&mut rt);
    key(&mut rt, Key::Down, Mods::NONE);
    wait(&mut rt, "bug_report.image");
    let image = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("bug_report.image")).unwrap();
    assert_eq!((image.rect[2], image.rect[3], image.label.as_deref()), (20.0, 10.0, Some("a.png")), "one pixel of it is one of the screen");
    key(&mut rt, Key::Down, Mods::NONE);
    assert!(says(&rt, "This file is not text") && says(&rt, "here. It has 4 bytes.") && rt.find("bug_report.image").is_none(), "{:?}", texts(&rt));
    key(&mut rt, Key::Down, Mods::NONE);
    for _ in 0..200 { settle(&mut rt); if says(&rt, "This image can't be shown") { break } sleep(Duration::from_millis(10)); }
    assert!(says(&rt, "This image can't be shown"), "{:?}", texts(&rt));
}

// For all.

fn named(node: &serde_json::Value, found: &mut Vec<(String, String)>) {
    let text = |field: &str| node.get(field).and_then(|value| value.as_str()).unwrap_or_default().to_owned();
    found.push((text("role"), text("name")));
    for child in node.get("children").and_then(|children| children.as_array()).into_iter().flatten() { named(child, found) }
}

#[test]
fn a_screen_reader_gets_names() {
    let folder = Folder::new("names");
    let mut rt = start();
    write(&mut rt, "It stops.");
    rt.drop_files(vec![folder.file("a.txt", b"1")], middle(&rt));
    settle(&mut rt);
    let names = |rt: &Rt| { let mut found = vec![]; named(&rt.accessibility_value(), &mut found); found };
    let has = |found: &[(String, String)], role: &str, name: &str| assert!(found.iter().any(|(r, n)| r == role && n == name), "{role} {name} in {found:#?}");
    let found = names(&rt);
    for (role, name) in [("dialog", "Report a Bug in Notes"), ("button", "Attach Files…"), ("button", "Remove a.txt"), ("list-item", "a.txt, 1 byte"), ("check-box", "Add data from Notes"), ("default-button", "Next"), ("multiline-text-input", "Description"), ("button", "Cancel")] { has(&found, role, name) }
    said(&mut rt);
    next(&mut rt);
    assert_eq!(said(&mut rt).last().unwrap().0, "The report is ready. Check it before you save it.");
    let found = names(&rt);
    for (role, name) in [("dialog", "Check the Report"), ("list-box", "Files in the report"), ("list-box-option", "description.txt, 9 bytes"), ("group", "Contents of report.txt"), ("default-button", "Save Report…")] { has(&found, role, name) }
}

type Rect = [f32; 4];
fn inside(inner: Rect, outer: Rect) -> bool { inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5 }
fn apart(a: Rect, b: Rect) -> bool { a[0] + a[2] <= b[0] + 0.5 || b[0] + b[2] <= a[0] + 0.5 || a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5 }

/// The controls are in the dialog, the dialog is in the window, and nothing is over another control.
#[track_caller]
fn assert_laid_out(rt: &Rt, size: (f32, f32), parts: &[&str]) {
    let rects: Vec<(String, Rect)> = parts.iter().map(|part| (part.to_string(), rt.elements().into_iter().find(|e| e.key.as_deref() == Some(part)).unwrap_or_else(|| panic!("no {part}")).rect)).collect();
    let dialog = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("bug_report")).unwrap().rect;
    assert!(inside(dialog, [0.0, 0.0, size.0, size.1]), "the dialog {dialog:?} is in the window");
    for (i, (part, rect)) in rects.iter().enumerate() {
        assert!(rect[2] > 0.0 && rect[3] > 0.0 && inside(*rect, dialog), "{part} {rect:?} is in {dialog:?}");
        for (other, there) in &rects[i + 1..] { assert!(apart(*rect, *there), "{part} {rect:?} is over {other} {there:?}") }
    }
}

#[test]
fn everything_fits_in_a_small_window() {
    let folder = Folder::new("small");
    for size in [LARGE, SMALL] {
        let mut rt = start_with(size, two_sources);
        let write_parts = ["bug_report_title", "bug_report.description", "bug_report.attach", "bug_report.screenshot", "bug_report.app_data", "bug_report.cancel", "bug_report.next"];
        assert_laid_out(&rt, size, &write_parts);
        write(&mut rt, &"A long description of what is wrong. ".repeat(30));
        let long = format!("{}.txt", "a long name ".repeat(12));
        rt.drop_files((0..6).map(|n| folder.file(&format!("{n} {long}"), b"1")).collect(), middle(&rt));
        settle(&mut rt);
        assert_eq!(attachments(&rt).len(), 6);
        let first = remove(&rt, 0);
        let parts = [&write_parts[..], &[&*first]].concat();
        assert_laid_out(&rt, size, &parts);
        // The message about refused files takes room too, also with long names.
        rt.drop_files((0..5).map(|n| folder.0.join(format!("gone {n} {long}"))).collect(), middle(&rt));
        settle(&mut rt);
        assert!(says(&rt, "more can't be attached."));
        assert_laid_out(&rt, size, &[&parts[..], &["bug_report.problem"]].concat());
        next(&mut rt);
        let parts = ["bug_report_title", "bug_report.files", "bug_report.contents", "bug_report.back", "bug_report.cancel", "bug_report.save"];
        assert_laid_out(&rt, size, &parts);
        save(&mut rt, &folder.0.join("report.zip"));
        assert_laid_out(&rt, size, &[&parts[..], &["bug_report.show"]].concat());
    }
}

/// A row of the contents is not wider than its box, no character is lost, and both stay so in a window of another size.
#[test]
fn long_lines_have_more_rows() {
    let line = "0123456789 ".repeat(60) + &"x".repeat(500);
    let source = line.clone();
    let mut rt = start_with(LARGE, move || { let line = source.clone(); vec![Source::new("app.log", move || Ok(line))] });
    write(&mut rt, "It stops.");
    next(&mut rt);
    key(&mut rt, Key::End, Mods::NONE);
    let mut counts = vec![];
    for size in [LARGE, SMALL, (640.0, 700.0)] {
        rt.viewport = size;
        rt.invalidate();
        settle(&mut rt);
        let contents = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("bug_report.contents")).unwrap().rect;
        let is_row = |e: &rune::ElementInfo| e.text.as_ref().is_some_and(|text| text.starts_with("0123") || text.starts_with("xxx"));
        let rows: Vec<_> = rt.elements().into_iter().filter(is_row).collect();
        for row in &rows { assert!(row.rect[0] >= contents[0] && row.rect[0] + row.rect[2] <= contents[0] + contents[2], "{:?} in {contents:?}", row.rect) }
        let shown: String = rows.iter().filter_map(|row| row.text.clone()).collect();
        // A small box has room for the first rows only.
        assert!(line.replace(' ', "").starts_with(&shown.replace(' ', "")) && (size == SMALL || shown.len() > 1000), "{size:?}: {shown}");
        counts.push(rows[0].text.as_ref().unwrap().len());
    }
    assert!(counts[1] < counts[0] && counts[2] < counts[0], "a wider window has longer rows: {counts:?}");
}

/// `FileDialogs::native` is only there with Rune's `native-file-dialog` feature. The other tests answer the dialogs
/// themselves, so they pass without it, but then the app can't attach or save a file: this must not compile.
#[test]
fn the_file_dialogs_of_the_os_are_built_in() {
    let _: fn() -> rune::FileDialogs = rune::FileDialogs::native;
}

// A crash. The app that crashes is this program again, in a second process.

/// Not a test: what the second process does. It does nothing in the first one.
#[test]
fn child() {
    let Ok(dir) = std::env::var("CRASH_DIR") else { return };
    let mut redactor = Redactor::none();
    redactor.hide("/home/ann", "~");
    Crashes::install(Config::new(dir, "Notes 1.4").redactor(redactor));
    panic!("can't read /home/ann/diary.txt");
}

fn crash(folder: &Folder) {
    let program = std::env::current_exe().unwrap();
    assert!(!std::process::Command::new(program).args(["--exact", "child"]).env("CRASH_DIR", &folder.0).output().unwrap().status.success());
}

/// Without its hook, which would write a report in the folder of each test when one of them fails.
fn crashes(dir: &Path) -> Crashes {
    static HOOK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = HOOK.lock().unwrap_or_else(|error| error.into_inner());
    let before = std::panic::take_hook();
    let crashes = Crashes::install(Config::new(dir, "Notes 1.4"));
    std::panic::set_hook(before);
    crashes
}

/// What the next start of the app finds.
fn found(folder: &Folder) -> Vec<CrashReport> { crashes(&folder.0).found() }

/// The next start of the app, before its first view.
fn start_after(folder: &Folder) -> Rt { start_with_view(folder, view) }

fn start_with_view(folder: &Folder, view: fn(&App, &mut Cx<App>) -> El) -> Rt {
    let mut rt = runtime(LARGE, BugReport::new("Notes", two_sources).crashes(&crashes(&folder.0)), view);
    rt.use_clipboard(&rune::clipboard::memory());
    rt
}

const CRASHED: &str = "Notes closed unexpectedly the last time.";

#[test]
fn a_crash_is_offered_at_the_next_start_and_saved() {
    let folder = Folder::new("crash");
    crash(&folder);
    let mut rt = start_after(&folder);
    settle(&mut rt);
    assert!(says(&rt, CRASHED) && !rt.state.report.is_open());
    assert!(said(&mut rt).contains(&(CRASHED.to_owned(), LiveRegion::Polite)));
    click(&mut rt, "bug_report.crash.open");
    assert_eq!((attachments(&rt).len(), focused(&rt).as_str(), enabled(&rt, "bug_report.next")), (1, "bug_report.description", true));
    next(&mut rt);
    let name = files(&rt)[1].split(',').next().unwrap().to_owned();
    assert!(name.starts_with("crash-20") && name.ends_with(".txt"), "{:?}", files(&rt));
    click(&mut rt, "bug_report.file1");
    assert!(says(&rt, "can't read ~/diary.txt"), "the user can read it: {:?}", texts(&rt));
    let zip = folder.0.join("saved.zip");
    save(&mut rt, &zip);
    let saved = unzip(&zip).into_iter().find(|(file, _)| *file == name).expect("it is in the zip").1;
    assert!(String::from_utf8(saved).unwrap().contains("Message:\ncan't read ~/diary.txt\n"));
    click(&mut rt, "bug_report.cancel");
    assert!(!rt.state.report.is_open() && !says(&rt, CRASHED), "it is reported");
}

/// The user had to end it, so it didn't close by itself.
#[test]
fn the_banner_tells_a_freeze_from_a_crash() {
    const HUNG: &str = "Notes stopped responding the last time.";
    let folder = Folder::new("freeze");
    crash(&folder);
    // What the detector leaves is in the tests of `freeze`.
    std::fs::write(folder.0.join("freeze-9999-01-01T00-00-00.000Z-1-0.txt"), "It hung").unwrap();
    let mut rt = start_after(&folder);
    settle(&mut rt);
    assert!(says(&rt, HUNG) && !says(&rt, CRASHED), "the last time: {:?}", texts(&rt));
    assert!(said(&mut rt).contains(&(HUNG.to_owned(), LiveRegion::Polite)));
    click(&mut rt, "bug_report.crash.open");
    assert_eq!(attachments(&rt).len(), 2, "{:?}", texts(&rt));
}

#[test]
fn a_crash_is_offered_once_but_not_before_the_user_sees_it() {
    let folder = Folder::new("once");
    crash(&folder);
    crash(&folder);
    // An app that polls, and ends before its view has the banner.
    let mut rt = start_with_view(&folder, |_, _| col());
    settle(&mut rt);
    drop(rt);
    assert_eq!(found(&folder).len(), 2);
    let mut rt = start_after(&folder);
    settle(&mut rt);
    assert!(says(&rt, CRASHED));
    assert_eq!(found(&folder), []);
    let mut again = start_after(&folder);
    settle(&mut again);
    assert!(!says(&again, CRASHED));
    // The files have other names now, and the dialog still finds them.
    click(&mut rt, "bug_report.crash.open");
    assert_eq!(attachments(&rt).len(), 2, "{:?}", texts(&rt));
}

#[test]
fn the_offer_stays_until_the_user_saves_or_dismisses_it() {
    let folder = Folder::new("dismiss");
    crash(&folder);
    let mut rt = start_after(&folder);
    settle(&mut rt);
    click(&mut rt, "bug_report.crash.open");
    click(&mut rt, "bug_report.cancel");
    assert!(!rt.state.report.is_open(), "the user wrote nothing, so it doesn't ask");
    assert!(says(&rt, CRASHED));
    // A report without the crash is not one about it.
    click(&mut rt, "open");
    write(&mut rt, "Something else.");
    next(&mut rt);
    save(&mut rt, &folder.0.join("other.zip"));
    click(&mut rt, "bug_report.cancel");
    assert!(says(&rt, CRASHED));
    click(&mut rt, "bug_report.crash.dismiss");
    assert!(!says(&rt, CRASHED));
}

/// Nothing else wakes an app that rests, and without a poll the next start would offer it again.
#[test]
fn the_banner_wakes_the_app_once() {
    let folder = Folder::new("wake");
    crash(&folder);
    let (send, woken) = mpsc::channel();
    let mut rt = start_after(&folder);
    rt.state.report.set_waker(move || { let _ = send.send(()); });
    settle(&mut rt);
    // More views with the banner.
    click(&mut rt, "open");
    click(&mut rt, "bug_report.cancel");
    assert_eq!(woken.try_iter().count(), 1);
}

#[test]
fn a_crash_report_that_is_gone_is_not_attached_and_the_dialog_says_why() {
    let folder = Folder::new("gone");
    crash(&folder);
    let mut rt = start_after(&folder);
    settle(&mut rt);
    for file in fs::read_dir(&folder.0).unwrap() { fs::remove_file(file.unwrap().path()).unwrap() }
    click(&mut rt, "bug_report.crash.open");
    assert!(attachments(&rt).is_empty() && says(&rt, "can't be read"), "{:?}", texts(&rt));
}

#[test]
fn a_crash_report_that_did_not_get_into_the_zip_is_still_offered() {
    let folder = Folder::new("lost");
    crash(&folder);
    let mut rt = start_after(&folder);
    settle(&mut rt);
    click(&mut rt, "bug_report.crash.open");
    assert_eq!(attachments(&rt).len(), 1);
    for file in fs::read_dir(&folder.0).unwrap() { fs::remove_file(file.unwrap().path()).unwrap() }
    next(&mut rt);
    let zip = folder.0.join("saved.zip");
    save(&mut rt, &zip);
    assert!(unzip(&zip).iter().all(|(file, _)| !file.starts_with("crash-")));
    click(&mut rt, "bug_report.cancel");
    assert!(!rt.state.report.is_open() && says(&rt, CRASHED));
}

fn german() -> AppTexts {
    AppTexts {
        language: "de".into(),
        bug_report: BugReportTexts {
            title: "Fehler in {app} melden".into(),
            title_check: "Bericht prüfen".into(),
            attached: "{file} ist angehängt.".into(),
            removed: "{file} ist entfernt.".into(),
            app_data_files: "Das sind {files}.".into(),
            ready: "Der Bericht ist fertig.".into(),
            save_report: "Bericht sichern…".into(),
            file_name: "Fehlerbericht: {app}".into(),
            bytes: Plural { one: Some("1 Byte".into()), ..Plural::new("{count} Bytes") },
            megabytes: "{size} MByte".into(),
            banner_crashed: "{app} wurde unerwartet beendet.".into(),
            ..Default::default()
        },
        bug_report_errors: BugReportErrorTexts {
            too_large: "{file} ist zu groß, mehr als {size}.".into(),
            folder: "{file} ist ein Ordner.".into(),
            more: Plural { one: Some("1 weitere fehlt.".into()), ..Plural::new("{count} weitere fehlen.") },
            not_saved: "Nicht gesichert: {why}.".into(),
            name_taken: "{file} gibt es schon".into(),
            ..Default::default()
        },
        ..AppTexts::ENGLISH
    }
}

/// What the window shows and what a screen reader says. The report itself stays in English.
#[test]
fn the_dialog_is_in_the_language_of_the_app() {
    let folder = Folder::new("german");
    crash(&folder);
    let mut rt = start_with_view(&folder, |s, cx| view_in(Theme::light().with_texts(Texts { app: german().into(), ..Texts::default() }), s, cx));
    rt.poll = Some(|s, _, tx| s.report.poll(tx, &german()));
    settle(&mut rt);
    assert!(says(&rt, "Notes wurde unerwartet beendet."), "{:?}", texts(&rt));
    assert!(said(&mut rt).iter().any(|(text, _)| text == "Notes wurde unerwartet beendet."));
    click(&mut rt, "bug_report.crash.dismiss");
    click(&mut rt, "open");
    assert!(says(&rt, "Fehler in Notes melden") && says(&rt, "Das sind system.txt und app.log."), "{:?}", texts(&rt));

    let drop = |rt: &mut Rt, files: Vec<PathBuf>| { rt.drop_files(files, middle(rt)); settle(rt) };
    drop(&mut rt, vec![folder.huge("big.mov", MAX_ATTACHMENT + 1), folder.huge("half.bin", 1_500_000)]);
    assert_eq!(attachments(&rt), ["half.bin, 1,5 MByte"]);
    assert!(says(&rt, "big.mov ist zu groß, mehr als 10 MByte."), "{:?}", texts(&rt));
    let heard = said(&mut rt);
    for text in ["half.bin ist angehängt.", "big.mov ist zu groß, mehr als 10 MByte."] { assert!(heard.iter().any(|(said, _)| said == text), "no {text:?} in {heard:?}") }
    let dirs = ["a", "b", "c", "d"].map(|name| { let dir = folder.0.join(name); fs::create_dir(&dir).unwrap(); dir });
    drop(&mut rt, dirs.to_vec());
    assert!(says(&rt, "c ist ein Ordner.\n1 weitere fehlt."), "{:?}", texts(&rt));
    let first = remove(&rt, 0);
    click(&mut rt, &first);
    assert!(said(&mut rt).iter().any(|(text, _)| text == "half.bin ist entfernt."));

    click(&mut rt, "bug_report.description");
    write(&mut rt, "Es hält an.");
    next(&mut rt);
    assert!(says(&rt, "Bericht prüfen") && says(&rt, "Bericht sichern…"), "{:?}", texts(&rt));
    assert!(said(&mut rt).iter().any(|(text, _)| text == "Der Bericht ist fertig."));
    assert!(files(&rt).contains(&"description.txt, 12 Bytes".to_owned()), "{:?}", files(&rt));
    click(&mut rt, "bug_report.save");
    assert_eq!(rt.file_dialog().and_then(|(_, options)| options.file_name.clone()).as_deref(), Some("Fehlerbericht_ Notes.zip"));
    folder.file("mine.zip", b"of the user");
    // The dialog of the system did not ask about `mine.zip`.
    rt.resolve_file_dialog(Some(folder.0.join("mine"))).unwrap();
    wait(&mut rt, "bug_report.problem");
    assert!(says(&rt, "Nicht gesichert: mine.zip gibt es schon."), "{:?}", texts(&rt));
}
