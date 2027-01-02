//! The bug report dialog, driven without a window. The runtime stands in for the clipboard, the file dialogs and the
//! drag of another app.
use rune::{
    ClipboardContent, ClipboardImage, CloseResponse, Cx, El, FileDialogKind, Key, KeyEvent, LiveRegion, Mods, PathAction, clipboard::MemoryClipboard, col,
};
use ruwel::{
    ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, button, icons::Embedded, shared_popup,
    theme::{AppTexts, BugReportErrorTexts, BugReportTexts, Plural, Texts},
};
use ruwel_app::bug_report::{self, BugReport, MAX_ATTACHMENT, bug_report_dialog, crash_banner};
use ruwel_test::{TestWindow, Ui, role};
use ruwel_app_core::{crash::{Config, CrashReport, Crashes}, redact::Redactor, report::Source};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread::sleep,
    time::Duration,
};

struct App { ix: Ix, icons: Icons, scrolls: Scrolls, report: BugReport, texts: AppTexts }
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const PASTE: Mods = if cfg!(target_os = "macos") { Mods { logo: true, ..Mods::CMD } } else { Mods { cmd: true, ..Mods::CTRL } };
const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
const LARGE: (f32, f32) = (900.0, 700.0);
const SMALL: (f32, f32) = (420.0, 480.0);

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light().with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let open = |s: &mut App| bug_report::open(s, |s| &mut s.report);
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .children(crash_banner(s, &t, &s.icons, cx.env().scale, |s| &s.report, |s| &mut s.report))
        .child(button(s, &t, "open", "Report a Bug", ButtonKind::Outlined, true, open))
        .children(bug_report_dialog(s, cx, &t, &s.icons, |s| &s.report, |s| &mut s.report))
}

fn two_sources() -> Vec<Source> { vec![Source::new("system.txt", || Ok("OS: Test")), Source::new("app.log", || Ok("one\ntwo\n"))] }

fn window(size: (f32, f32), report: BugReport, texts: AppTexts, view: fn(&App, &mut Cx<App>) -> El) -> Ui<App> {
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let app = App { ix: Ix::default(), icons, scrolls: Scrolls::default(), report: report.redactor(Redactor::none()), texts };
    TestWindow::new(size.0, size.1).open_with(app, view, |mut rt| { rt.poll = Some(|s, _, tx| s.report.poll(tx, &s.texts)); rt })
}

fn start_with(size: (f32, f32), sources: impl Fn() -> Vec<Source> + 'static) -> Ui<App> {
    let mut ui = window(size, BugReport::new("Notes", sources), AppTexts::ENGLISH, view);
    ui.click("open");
    assert!(ui.has("bug_report"), "it opens");
    ui
}
fn start() -> Ui<App> { start_with(LARGE, two_sources) }

#[track_caller]
fn key(ui: &mut Ui<App>, key: Key, mods: Mods) {
    ui.rt.key(KeyEvent { key: key.clone(), mods });
    ui.rt.key_up(KeyEvent { key, mods });
    ui.settle();
}
#[track_caller]
fn write(ui: &mut Ui<App>, text: &str) { ui.rt.paste(text); ui.settle() }
fn focused(ui: &Ui<App>) -> String { ui.focused().unwrap_or_default() }
#[track_caller]
fn wait(ui: &mut Ui<App>, what: &str) {
    for _ in 0..1000 {
        ui.settle();
        if ui.has(what) { return }
        sleep(Duration::from_millis(10));
    }
    panic!("no {what} after 10 seconds");
}
fn says(ui: &Ui<App>, text: &str) -> bool { ui.texts().iter().any(|shown| shown.contains(text)) }
/// Whether a screen reader was told this last, by the window or by the dialog.
fn heard(ui: &Ui<App>, text: &str, how: LiveRegion) -> bool {
    let how = match how { LiveRegion::Assertive => "assertive", _ => "polite" };
    // Rune adds a character without a width to every second one, so that the same words are said again.
    ui.tree().replace("\\u{200b}", "").lines().any(|line| line.trim_start() == format!("status {text:?} [live-{how}]"))
}
#[track_caller]
fn enabled(ui: &Ui<App>, key: &str) -> bool { ui.get(key).is("enabled") }
/// The names of the elements whose key has this start, and nothing after its number.
fn names(ui: &Ui<App>, start: &str) -> Vec<String> {
    ui.all(format!("{start}*")).into_iter().filter(|e| e.key[start.len()..].parse::<u64>().is_ok()).map(|e| e.name).collect()
}
fn attachments(ui: &Ui<App>) -> Vec<String> { names(ui, "bug_report.attachment") }
fn files(ui: &Ui<App>) -> Vec<String> { names(ui, "bug_report.file") }
/// The key of the button that removes the attachment at this place.
fn remove(ui: &Ui<App>, i: usize) -> String { ui.all("*.remove").swap_remove(i).key }
/// The clipboard of the window and of its dialog, which can have more than a text.
fn clipboard(ui: &mut Ui<App>) -> MemoryClipboard {
    let clipboard = rune::clipboard::memory();
    ui.rt.use_clipboard(&clipboard);
    shared_popup::host_in_mut(&mut ui.rt.state).unwrap().use_memory_clipboard(&clipboard);
    clipboard
}

/// Goes to the preview, and waits for it.
#[track_caller]
fn next(ui: &mut Ui<App>) { ui.click("bug_report.next"); wait(ui, "bug_report.files") }
/// Saves through the file dialog, and waits for the answer.
#[track_caller]
fn save(ui: &mut Ui<App>, path: &Path) {
    ui.click("bug_report.save");
    assert_eq!(ui.rt.file_dialog().map(|(kind, options)| (kind, options.file_name.clone())), Some((FileDialogKind::Save, Some("Notes bug report.zip".to_owned()))));
    ui.rt.resolve_file_dialog(Some(path.to_owned())).unwrap();
    for _ in 0..1000 {
        ui.settle();
        if says(ui, "The report is saved in") || says(ui, "The report is not saved") { return }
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

// Write.

#[test]
fn it_opens_with_the_focus_in_the_description() {
    let ui = start();
    assert_eq!(focused(&ui), "bug_report.description");
    assert!(!enabled(&ui, "bug_report.next"), "there is nothing to report");
    assert!(says(&ui, "Report a Bug in Notes") && says(&ui, "Nothing is sent.") && says(&ui, "This is system.txt and app.log."), "{:?}", ui.texts());
}

#[test]
fn next_needs_a_description_or_an_attachment() {
    let folder = Folder::new("needs");
    let mut ui = start();
    write(&mut ui, " \n ");
    assert!(!enabled(&ui, "bug_report.next"), "spaces are no description");
    write(&mut ui, "It stops.");
    assert!(enabled(&ui, "bug_report.next"));
    let mut ui = start();
    ui.drop_files("bug_report", [folder.file("a.txt", b"a")]);
    assert!(enabled(&ui, "bug_report.next"));
}

#[test]
fn the_picker_attaches_files() {
    let folder = Folder::new("picker");
    let (a, b) = (folder.file("a.txt", b"12345"), folder.file("b.log", &[b'x'; 1500]));
    let mut ui = start();
    ui.click("bug_report.attach");
    assert!(ui.rt.file_dialog().is_some_and(|(kind, _)| kind == FileDialogKind::Open) && ui.rt.file_dialog_multiple());
    ui.rt.resolve_file_dialog_files(Some(vec![a.clone(), b])).unwrap();
    ui.settle();
    assert_eq!(attachments(&ui), ["a.txt, 5 bytes", "b.log, 1.5 KB"]);
    // Cancel changes nothing, and neither does the same file again.
    for answer in [None, Some(vec![a])] {
        ui.click("bug_report.attach");
        ui.rt.resolve_file_dialog_files(answer).unwrap();
        ui.settle();
        assert_eq!(attachments(&ui).len(), 2);
    }
    ui.click("bug_report.attach");
    ui.rt.refuse_file_dialog("no portal");
    ui.settle();
    assert!(says(&ui, "Files can't be chosen: no portal"), "{:?}", ui.texts());
}

/// A file of another app, over this element of the dialog.
#[track_caller]
fn drag(ui: &mut Ui<App>, file: &Path, over: &str) {
    let [x, y, w, h] = ui.get(over).bounds;
    let (id, [left, top, ..]) = dialog(ui);
    let host = shared_popup::host_in_mut(&mut ui.rt.state).unwrap();
    host.simulate_drag_files(id, vec![file.to_owned()], Some((x + w / 2.0 - left, y + h / 2.0 - top)));
    ui.settle();
}
#[track_caller]
fn drag_away(ui: &mut Ui<App>) {
    let (id, _) = dialog(ui);
    shared_popup::host_in_mut(&mut ui.rt.state).unwrap().simulate_drag_files_leave(id);
    ui.settle();
}
/// The dialog's window, and where it is.
fn dialog(ui: &Ui<App>) -> (rune::PopupId, [f32; 4]) {
    let place = shared_popup::trees(&ui.rt.state).into_iter().find(|(key, ..)| key == "bug_report").unwrap().1;
    (shared_popup::id(&ui.rt.state, "bug_report").unwrap(), place)
}

#[test]
fn a_drop_anywhere_attaches_files_and_shows_that_it_will() {
    let folder = Folder::new("drop");
    let file = folder.file("a.txt", b"a");
    let mut ui = start();
    for at in ["bug_report", "bug_report.description", "bug_report.next", "bug_report_title"] {
        drag(&mut ui, &file, at);
        assert!(ui.has("bug_report.drop"), "it shows at {at}");
        drag_away(&mut ui);
        assert!(!ui.has("bug_report.drop"), "it goes away with the file");
        assert!(attachments(&ui).is_empty());
        ui.drop_files(at, [&file]);
        assert!(!ui.has("bug_report.drop"));
        assert_eq!(attachments(&ui), ["a.txt, 1 byte"]);
        let key = remove(&ui, 0);
        ui.click(&key);
        assert!(attachments(&ui).is_empty());
    }
}

/// With the focus in the description, and on a button.
#[test]
fn a_paste_attaches_images_and_files() {
    let folder = Folder::new("paste");
    let file = folder.file("a.txt", b"a");
    for on_button in [false, true] {
        let mut ui = start();
        let clipboard = clipboard(&mut ui);
        if on_button { key(&mut ui, Key::Tab, Mods::NONE); assert_eq!(focused(&ui), "bug_report.attach") }
        clipboard.set_content(ClipboardContent::new("").with_image(image()));
        key(&mut ui, Key::Command('v'), PASTE);
        clipboard.set_content(ClipboardContent::new("a.txt").with_files(vec![file.clone()]));
        key(&mut ui, Key::Command('v'), PASTE);
        let png = image().png().len();
        assert_eq!(attachments(&ui), [format!("pasted image.png, {png} bytes"), "a.txt, 1 byte".to_owned()], "on a button: {on_button}");
        next(&mut ui);
        assert_eq!(files(&ui)[1..3], [format!("pasted image.png, {png} bytes"), "a.txt, 1 byte".to_owned()]);
        assert!(!files(&ui).iter().any(|file| file.starts_with("description")), "the description is still empty");
    }
}

/// A word processor puts an image of the text next to it.
#[test]
fn a_paste_of_text_goes_into_the_description() {
    let mut ui = start();
    let clipboard = clipboard(&mut ui);
    for content in [ClipboardContent::new("plain "), ClipboardContent::new("text").with_image(image())] {
        clipboard.set_content(content);
        key(&mut ui, Key::Command('v'), PASTE);
    }
    assert!(attachments(&ui).is_empty());
    assert!(ui.texts().iter().any(|text| text == "plain text"), "{:?}", ui.texts());
}

#[test]
fn what_does_not_fit_or_is_no_file_is_refused_with_a_reason() {
    let folder = Folder::new("refused");
    let mut ui = start();
    let drop = |ui: &mut Ui<App>, files: Vec<PathBuf>| { ui.drop_files("bug_report", files) };
    drop(&mut ui, vec![folder.huge("big.mov", MAX_ATTACHMENT + 1), folder.huge("most.bin", MAX_ATTACHMENT), folder.0.clone(), folder.0.join("gone.txt")]);
    assert_eq!(attachments(&ui), ["most.bin, 10 MB"]);
    for reason in ["big.mov is too large. A file can have at most 10 MB.", "is a folder. Make a zip of it", "gone.txt can't be read"] { assert!(says(&ui, reason), "{reason} in {:?}", ui.texts()) }
    assert!(ui.tree().lines().any(|line| line.trim_start().starts_with("status \"big.mov is too large.") && line.ends_with("[live-assertive]")), "{}", ui.tree());
    drop(&mut ui, vec![folder.huge("second.bin", MAX_ATTACHMENT), folder.file("third.txt", b"1")]);
    assert_eq!(attachments(&ui), ["most.bin, 10 MB", "second.bin, 10 MB"]);
    assert!(says(&ui, "There is no room for third.txt. All files together can have at most 20 MB.") && !says(&ui, "big.mov"), "{:?}", ui.texts());
    ui.click("bug_report.problem.close");
    assert!(!says(&ui, "third.txt"));
    assert_eq!(focused(&ui), "bug_report.description");
    drop(&mut ui, (0..5).map(|n| folder.0.join(format!("gone{n}.txt"))).collect());
    assert!(says(&ui, "gone2.txt") && !says(&ui, "gone3.txt") && says(&ui, "2 more can't be attached."), "{:?}", ui.texts());
}

#[test]
fn the_keyboard_removes_attachments() {
    let folder = Folder::new("remove");
    let mut ui = start();
    ui.drop_files("bug_report", ["a", "b", "c"].map(|name| folder.file(name, b"1")));
    for _ in 0..4 { key(&mut ui, Key::Tab, Mods::NONE) }
    assert_eq!(focused(&ui), remove(&ui, 1));
    for (gone, rest, at) in [("b", &["a, 1 byte", "c, 1 byte"][..], 1), ("c", &["a, 1 byte"], 0)] {
        key(&mut ui, Key::Enter, Mods::NONE);
        assert_eq!(attachments(&ui), rest);
        assert!(heard(&ui, &format!("{gone} is removed."), LiveRegion::Polite));
        assert_eq!(focused(&ui), remove(&ui, at), "the focus goes to the next one, or the last");
    }
    key(&mut ui, Key::Text(" ".into()), Mods::NONE);
    assert!(attachments(&ui).is_empty());
    assert_eq!(focused(&ui), "bug_report.attach");
    assert!(heard(&ui, "a is removed.", LiveRegion::Polite));
}

/// The controls are in the dialog for `interaction`: only the one with the focus looks so.
#[test]
fn one_control_looks_focused() {
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    assert_eq!((focused(&ui).as_str(), &ui.rt.state.ix.focused, ui.rt.state.ix.focused_behind.as_deref()), ("bug_report.files", &None, Some("open")), "the button behind keeps its look, and Cancel has none");
}

/// Enter is a new line in the description. In the list of files it goes on, as the default button does.
#[test]
fn enter_goes_on_from_the_list_of_files() {
    let mut ui = start();
    write(&mut ui, "It stops.");
    key(&mut ui, Key::Enter, Mods::NONE);
    assert_eq!(focused(&ui), "bug_report.description");
    next(&mut ui);
    assert_eq!((focused(&ui).as_str(), ui.rt.file_dialog().is_none()), ("bug_report.files", true));
    key(&mut ui, Key::Enter, Mods::NONE);
    assert!(ui.rt.file_dialog().is_some_and(|(kind, _)| kind == FileDialogKind::Save));
}

/// Tab goes through all controls and around, and a tab is never typed.
#[test]
fn tab_reaches_every_control() {
    let folder = Folder::new("tab");
    let mut ui = start();
    write(&mut ui, "It stops.");
    ui.drop_files("bug_report", [folder.file("a", b"1")]);
    let remove = remove(&ui, 0);
    let around = ["bug_report.attach", "bug_report.screenshot", &remove, "bug_report.app_data", "bug_report.cancel", "bug_report.next", "bug_report.description"];
    for control in around { key(&mut ui, Key::Tab, Mods::NONE); assert_eq!(focused(&ui), control) }
    key(&mut ui, Key::Tab, SHIFT);
    assert_eq!(focused(&ui), "bug_report.next");
    key(&mut ui, Key::Enter, Mods::NONE);
    wait(&mut ui, "bug_report.files");
    assert_eq!(focused(&ui), "bug_report.files");
    for control in ["bug_report.contents", "bug_report.back", "bug_report.cancel", "bug_report.save", "bug_report.files"] { key(&mut ui, Key::Tab, Mods::NONE); assert_eq!(focused(&ui), control) }
    assert!(says(&ui, "description.txt") && says(&ui, "9 bytes"), "no tab is in it: {:?}", ui.texts());
}

#[test]
fn the_data_of_the_app_can_be_left_out() {
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    assert_eq!(files(&ui).iter().map(|file| file.split(',').next().unwrap()).collect::<Vec<_>>(), ["report.txt", "description.txt", "system.txt", "app.log"]);
    ui.click("bug_report.back");
    ui.click("bug_report.app_data");
    next(&mut ui);
    assert_eq!(files(&ui).iter().map(|file| file.split(',').next().unwrap()).collect::<Vec<_>>(), ["report.txt", "description.txt"]);
    let ui = start_with(LARGE, Vec::new);
    assert!(!ui.has("bug_report.app_data"), "an app without sources asks nothing");
}

// Check.

#[test]
fn back_keeps_all_input() {
    let folder = Folder::new("back");
    let mut ui = start();
    write(&mut ui, "It stops.");
    ui.drop_files("bug_report", [folder.file("a", b"1")]);
    ui.click("bug_report.app_data");
    next(&mut ui);
    ui.click("bug_report.back");
    assert_eq!(focused(&ui), "bug_report.description");
    assert_eq!(attachments(&ui), ["a, 1 byte"]);
    assert!(says(&ui, "It stops."));
    write(&mut ui, " Always.");
    next(&mut ui);
    assert_eq!(files(&ui).len(), 3, "the app's data is still left out");
    key(&mut ui, Key::Down, Mods::NONE);
    assert!(says(&ui, "It stops. Always."), "{:?}", ui.texts());
}

/// The sources give something else each time, so a second look at them would show.
#[test]
fn the_zip_has_what_the_preview_shows() {
    let folder = Folder::new("same");
    let count = Arc::new(Mutex::new(0));
    let mut ui = start_with(LARGE, move || { let count = count.clone(); vec![Source::new("count.txt", move || { let mut n = count.lock().unwrap(); *n += 1; Ok(format!("this is look {n}")) })] });
    write(&mut ui, "It stops.");
    let bytes: Vec<u8> = (0..=255).collect();
    ui.drop_files("bug_report", [folder.file("a.bin", &bytes)]);
    next(&mut ui);
    assert!(says(&ui, "The files in this report:") && says(&ui, "count.txt: 14 bytes."), "report.txt is first: {:?}", ui.texts());
    key(&mut ui, Key::End, Mods::NONE);
    assert!(says(&ui, "this is look 1"));
    let to = folder.0.join("report.zip");
    save(&mut ui, &to);
    let zip = unzip(&to);
    assert_eq!(zip.iter().map(|(name, bytes)| format!("{name}, {} bytes", bytes.len())).collect::<Vec<_>>(), files(&ui));
    assert_eq!(zip[1], ("description.txt".to_owned(), b"It stops.".to_vec()));
    assert_eq!(zip[2], ("a.bin".to_owned(), bytes));
    assert_eq!(zip[3], ("count.txt".to_owned(), b"this is look 1".to_vec()));
}

#[test]
fn a_file_that_changes_after_the_preview_is_saved_as_it_was() {
    let folder = Folder::new("changes");
    let mut ui = start();
    let file = folder.file("a.txt", b"before");
    ui.drop_files("bug_report", [file.clone()]);
    next(&mut ui);
    fs::write(&file, "after").unwrap();
    let to = folder.0.join("report.zip");
    save(&mut ui, &to);
    assert_eq!(unzip(&to)[1].1, b"before");
}

#[test]
fn the_collection_can_be_cancelled() {
    let (go, wait_for_go) = mpsc::channel::<()>();
    let wait_for_go = Arc::new(Mutex::new(wait_for_go));
    let mut ui = start_with(LARGE, move || { let wait = wait_for_go.clone(); vec![Source::new("slow.txt", move || { let _ = wait.lock().unwrap().recv(); Ok("slow") })] });
    write(&mut ui, "It stops.");
    // The bar.
    ui.allow_endless_motion(true);
    for cancel in [|ui: &mut Ui<App>| key(ui, Key::Escape, Mods::NONE), |ui: &mut Ui<App>| ui.click("bug_report.cancel")] {
        ui.click("bug_report.next");
        assert!(says(&ui, "Collecting the Report") && !ui.has("bug_report.files"), "{:?}", ui.texts());
        assert_eq!(focused(&ui), "bug_report.cancel");
        assert!(heard(&ui, "Collecting the files of the report.", LiveRegion::Polite));
        cancel(&mut ui);
        assert!(says(&ui, "It stops."), "the input is there");
        assert_eq!(focused(&ui), "bug_report.description");
        go.send(()).unwrap();
        sleep(Duration::from_millis(50));
        ui.settle();
        assert!(!ui.has("bug_report.files"), "the result of a cancelled collection is not shown");
    }
    go.send(()).unwrap();
    next(&mut ui);
    assert_eq!(files(&ui).len(), 3);
}

#[test]
fn a_failed_save_stays_open_and_can_be_tried_again() {
    let folder = Folder::new("failed");
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    save(&mut ui, &folder.0.join("no such folder/report.zip"));
    assert!(says(&ui, "The report is not saved: ") && !ui.has("bug_report.show"));
    assert!(ui.tree().lines().any(|line| line.trim_start().starts_with("status \"The report is not saved: ") && line.ends_with("[live-assertive]")), "{}", ui.tree());
    assert_eq!(focused(&ui), "bug_report.save");
    // Cancel in the save dialog changes nothing.
    ui.click("bug_report.save");
    ui.rt.resolve_file_dialog(None).unwrap();
    ui.settle();
    assert!(ui.has("bug_report.files"));
    ui.click("bug_report.save");
    ui.rt.refuse_file_dialog("no portal");
    ui.settle();
    assert!(says(&ui, "The report is not saved: no portal"), "{:?}", ui.texts());
    let to = folder.0.join("report.zip");
    save(&mut ui, &to);
    assert!(says(&ui, &format!("The report is saved in {}", to.display())) && !says(&ui, "not saved"), "{:?}", ui.texts());
    assert_eq!(unzip(&to).len(), 4);
    assert!(heard(&ui, "The report is saved.", LiveRegion::Polite));
}

/// The dialog of the OS asked about the file that is there. It did not ask about a name that the user did not give.
#[test]
fn a_file_is_replaced_only_when_the_user_was_asked() {
    let folder = Folder::new("replace");
    let there = folder.file("report.zip", b"old");
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    save(&mut ui, &folder.0.join("report"));
    assert!(says(&ui, "there is a file already with the name") && fs::read(&there).unwrap() == b"old", "{:?}", ui.texts());
    save(&mut ui, &there);
    assert_eq!(unzip(&there).len(), 4);
    save(&mut ui, &folder.0.join("other"));
    assert!(folder.0.join("other.zip").exists(), "the name gets its extension");
}

#[test]
fn after_the_save_the_file_can_be_shown_and_the_dialog_closes() {
    let folder = Folder::new("show");
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    let to = folder.0.join("report.zip");
    save(&mut ui, &to);
    assert_eq!(focused(&ui), "bug_report.cancel", "this is Close now");
    assert!(!ui.rt.state.report.has_unsaved_input());
    ui.click("bug_report.show");
    let requests = ui.rt.take_path_requests();
    assert!(requests.len() == 1 && requests[0].path == to && requests[0].action == PathAction::Reveal, "{requests:?}");
    key(&mut ui, Key::Escape, Mods::NONE);
    assert!(!ui.rt.state.report.is_open() && !ui.has("bug_report"), "there is nothing to lose");
    assert_eq!(focused(&ui), "open");
}

#[test]
fn a_new_input_after_the_save_is_not_lost() {
    let folder = Folder::new("again");
    let mut ui = start();
    write(&mut ui, "It stops.");
    next(&mut ui);
    save(&mut ui, &folder.0.join("report.zip"));
    ui.click("bug_report.back");
    write(&mut ui, " Always.");
    assert!(ui.rt.state.report.has_unsaved_input());
    key(&mut ui, Key::Escape, Mods::NONE);
    assert!(says(&ui, "Discard the report?"));
}

#[test]
fn escape_asks_before_it_loses_input() {
    let folder = Folder::new("ask");
    let mut ui = start();
    key(&mut ui, Key::Escape, Mods::NONE);
    assert!(!ui.rt.state.report.is_open(), "there is nothing to lose");
    assert_eq!(focused(&ui), "open");
    for with_file in [false, true] {
        for leave in [|ui: &mut Ui<App>| key(ui, Key::Escape, Mods::NONE), |ui: &mut Ui<App>| ui.click("bug_report.cancel")] {
            let mut ui = start();
            if with_file { ui.drop_files("bug_report", [folder.file("a", b"1")]) } else { write(&mut ui, "It stops.") }
            for step in ["bug_report.description", "bug_report.files"] {
                leave(&mut ui);
                assert!(says(&ui, "Discard the report?"));
                assert_eq!(focused(&ui), "bug_report.keep", "Enter keeps it");
                // Escape and Enter both keep it.
                key(&mut ui, if with_file { Key::Escape } else { Key::Enter }, Mods::NONE);
                assert_eq!(focused(&ui), step);
                if step == "bug_report.description" {
                    assert_eq!((says(&ui, "It stops."), attachments(&ui).len()), (!with_file, with_file as usize));
                    next(&mut ui);
                }
            }
            leave(&mut ui);
            ui.click("bug_report.discard");
            assert!(!ui.rt.state.report.is_open());
            assert_eq!(focused(&ui), "open");
        }
    }
}

/// The close button of the window, which `App::on_close_request` hears.
#[test]
fn the_window_asks_before_it_closes() {
    // The source ends only with the test, however slow the computer is.
    let (_end, ended) = std::sync::mpsc::channel::<()>();
    let ended = std::sync::Arc::new(std::sync::Mutex::new(ended));
    let mut ui = start_with(LARGE, move || { let ended = ended.clone(); vec![Source::new("slow.txt", move || { let _ = ended.lock().unwrap().recv(); Ok("slow") })] });
    let close = |ui: &mut Ui<App>| { let mut answer = None; ui.update(|s, tx| answer = Some(bug_report::may_close(s, tx, |s| &mut s.report))); ui.settle(); answer.unwrap() };
    assert_eq!(close(&mut ui), CloseResponse::Close);
    write(&mut ui, "It stops.");
    // The bar.
    ui.allow_endless_motion(true);
    for collecting in [false, true] {
        if collecting { ui.click("bug_report.next") }
        assert_eq!(close(&mut ui), CloseResponse::Defer);
        assert!(says(&ui, "Discard the report?"));
        assert_eq!(focused(&ui), "bug_report.keep");
        key(&mut ui, Key::Enter, Mods::NONE);
        assert!(says(&ui, "It stops.") && focused(&ui) == "bug_report.description");
    }
    close(&mut ui);
    ui.click("bug_report.discard");
    assert_eq!(close(&mut ui), CloseResponse::Close);
}

// The contents.

/// Each row of a long text can be reached, and only the ones in view are made.
#[test]
fn a_long_text_shows_a_part_and_scrolls_with_the_keys() {
    let long: String = (0..50_000).map(|n| format!("line {n} of the log\n")).collect();
    let mut ui = start_with(LARGE, move || { let long = long.clone(); vec![Source::new("app.log", move || Ok(long))] });
    write(&mut ui, "It stops.");
    next(&mut ui);
    key(&mut ui, Key::End, Mods::NONE);
    let lines = |ui: &Ui<App>| ui.texts().into_iter().filter(|text| text.starts_with("line ")).collect::<Vec<_>>();
    assert!(lines(&ui)[0] == "line 0 of the log" && lines(&ui).len() < 100, "{}", lines(&ui).len());
    key(&mut ui, Key::Tab, Mods::NONE);
    assert_eq!(focused(&ui), "bug_report.contents");
    for (press, first, last) in [(Key::PageDown, 1, 100), (Key::End, 49_900, 49_999), (Key::Home, 0, 100)] {
        key(&mut ui, press, Mods::NONE);
        let lines = lines(&ui);
        assert!(lines.contains(&format!("line {last} of the log")) || last == 100, "{lines:?}");
        assert!(lines[0].split(' ').nth(1).unwrap().parse::<u32>().unwrap() >= first || first == 1, "{lines:?}");
    }
    key(&mut ui, Key::Down, Mods::NONE);
    let after_one = ui.rt.state.scrolls.offset(view_key(&ui));
    key(&mut ui, Key::PageDown, Mods::NONE);
    let after_page = ui.rt.state.scrolls.offset(view_key(&ui));
    assert!(after_one > 10.0 && after_one < 30.0 && after_page > 200.0, "{after_one} {after_page}");
    // Another file starts at its top.
    key(&mut ui, Key::Tab, SHIFT);
    key(&mut ui, Key::Up, Mods::NONE);
    assert_eq!(ui.rt.state.scrolls.offset(view_key(&ui)), 0.0);
}
fn view_key(ui: &Ui<App>) -> String { ui.all("bug_report.contents*.view").swap_remove(0).key }

#[test]
fn an_image_is_shown_and_other_bytes_have_a_note() {
    let folder = Folder::new("kinds");
    let mut ui = start();
    let broken = [&image().png()[..60], &[0; 40]].concat();
    ui.drop_files("bug_report", [folder.file("a.png", image().png()), folder.file("b.bin", &[0, 159, 146, 150]), folder.file("broken.png", &broken)]);
    next(&mut ui);
    key(&mut ui, Key::Down, Mods::NONE);
    wait(&mut ui, "bug_report.image");
    let image = ui.get("bug_report.image");
    assert_eq!((image.bounds[2], image.bounds[3], image.name.as_str()), (20.0, 10.0, "a.png"), "one pixel of it is one of the screen");
    key(&mut ui, Key::Down, Mods::NONE);
    assert!(says(&ui, "This file is not text") && says(&ui, "here. It has 4 bytes.") && !ui.has("bug_report.image"), "{:?}", ui.texts());
    key(&mut ui, Key::Down, Mods::NONE);
    for _ in 0..200 { ui.settle(); if says(&ui, "This image can't be shown") { break } sleep(Duration::from_millis(10)); }
    assert!(says(&ui, "This image can't be shown"), "{:?}", ui.texts());
}

// For all.

#[test]
fn a_screen_reader_gets_names() {
    let folder = Folder::new("names");
    let mut ui = start();
    write(&mut ui, "It stops.");
    ui.drop_files("bug_report", [folder.file("a.txt", b"1")]);
    let has = |ui: &Ui<App>, what: &str, name: &str| assert!(ui.has(role(what, name)), "{what} {name} in {}", ui.tree());
    for (what, name) in [("dialog", "Report a Bug in Notes"), ("button", "Attach Files…"), ("button", "Remove a.txt"), ("list-item", "a.txt, 1 byte"), ("check-box", "Add data from Notes"), ("default-button", "Next"), ("multiline-text-input", "Description"), ("button", "Cancel")] { has(&ui, what, name) }
    next(&mut ui);
    assert!(heard(&ui, "The report is ready. Check it before you save it.", LiveRegion::Polite));
    for (what, name) in [("dialog", "Check the Report"), ("list-box", "Files in the report"), ("list-box-option", "description.txt, 9 bytes"), ("group", "Contents of report.txt"), ("default-button", "Save Report…")] { has(&ui, what, name) }
}

type Rect = [f32; 4];
fn inside(inner: Rect, outer: Rect) -> bool { inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5 }
fn apart(a: Rect, b: Rect) -> bool { a[0] + a[2] <= b[0] + 0.5 || b[0] + b[2] <= a[0] + 0.5 || a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5 }

/// The controls are in the dialog, the dialog is in the window, and nothing is over another control.
#[track_caller]
fn assert_laid_out(ui: &Ui<App>, size: (f32, f32), parts: &[&str]) {
    let rects: Vec<(String, Rect)> = parts.iter().map(|part| (part.to_string(), ui.get(*part).bounds)).collect();
    let dialog = ui.get("bug_report").bounds;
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
        let mut ui = start_with(size, two_sources);
        let write_parts = ["bug_report_title", "bug_report.description", "bug_report.attach", "bug_report.screenshot", "bug_report.app_data", "bug_report.cancel", "bug_report.next"];
        assert_laid_out(&ui, size, &write_parts);
        write(&mut ui, &"A long description of what is wrong. ".repeat(30));
        let long = format!("{}.txt", "a long name ".repeat(12));
        ui.drop_files("bug_report", (0..6).map(|n| folder.file(&format!("{n} {long}"), b"1")));
        assert_eq!(attachments(&ui).len(), 6);
        let first = remove(&ui, 0);
        let parts = [&write_parts[..], &[&*first]].concat();
        assert_laid_out(&ui, size, &parts);
        // The message about refused files takes room too, also with long names.
        ui.drop_files("bug_report", (0..5).map(|n| folder.0.join(format!("gone {n} {long}"))));
        assert!(says(&ui, "more can't be attached."));
        assert_laid_out(&ui, size, &[&parts[..], &["bug_report.problem"]].concat());
        next(&mut ui);
        let parts = ["bug_report_title", "bug_report.files", "bug_report.contents", "bug_report.back", "bug_report.cancel", "bug_report.save"];
        assert_laid_out(&ui, size, &parts);
        save(&mut ui, &folder.0.join("report.zip"));
        assert_laid_out(&ui, size, &[&parts[..], &["bug_report.show"]].concat());
    }
}

/// A row of the contents is not wider than its box, no character is lost, and both stay so in a window of another size.
#[test]
fn long_lines_have_more_rows() {
    let line = "0123456789 ".repeat(60) + &"x".repeat(500);
    let source = line.clone();
    let mut ui = start_with(LARGE, move || { let line = source.clone(); vec![Source::new("app.log", move || Ok(line))] });
    write(&mut ui, "It stops.");
    next(&mut ui);
    key(&mut ui, Key::End, Mods::NONE);
    let mut counts = vec![];
    for size in [LARGE, SMALL, (640.0, 700.0)] {
        ui.rt.viewport = size;
        ui.rt.invalidate();
        ui.settle();
        let elements = shared_popup::trees(&ui.rt.state).swap_remove(0).2;
        let contents = elements.iter().find(|e| e.key.as_deref() == Some("bug_report.contents")).unwrap().rect;
        let is_row = |e: &rune::ElementInfo| e.text.as_ref().is_some_and(|text| text.starts_with("0123") || text.starts_with("xxx"));
        let rows: Vec<_> = elements.iter().filter(|e| is_row(e)).collect();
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
fn start_after(folder: &Folder) -> Ui<App> { start_in(folder, AppTexts::ENGLISH) }
fn start_in(folder: &Folder, texts: AppTexts) -> Ui<App> { window(LARGE, BugReport::new("Notes", two_sources).crashes(&crashes(&folder.0)), texts, view) }

const CRASHED: &str = "Notes closed unexpectedly the last time.";

#[test]
fn a_crash_is_offered_at_the_next_start_and_saved() {
    let folder = Folder::new("crash");
    crash(&folder);
    let mut ui = start_after(&folder);
    assert!(says(&ui, CRASHED) && !ui.rt.state.report.is_open());
    assert!(heard(&ui, CRASHED, LiveRegion::Polite));
    ui.click("bug_report.crash.open");
    assert_eq!((attachments(&ui).len(), focused(&ui).as_str(), enabled(&ui, "bug_report.next")), (1, "bug_report.description", true));
    next(&mut ui);
    let name = files(&ui)[1].split(',').next().unwrap().to_owned();
    assert!(name.starts_with("crash-20") && name.ends_with(".txt"), "{:?}", files(&ui));
    ui.click("bug_report.file1");
    assert!(says(&ui, "can't read ~/diary.txt"), "the user can read it: {:?}", ui.texts());
    let zip = folder.0.join("saved.zip");
    save(&mut ui, &zip);
    let saved = unzip(&zip).into_iter().find(|(file, _)| *file == name).expect("it is in the zip").1;
    assert!(String::from_utf8(saved).unwrap().contains("Message:\ncan't read ~/diary.txt\n"));
    ui.click("bug_report.cancel");
    assert!(!ui.rt.state.report.is_open() && !says(&ui, CRASHED), "it is reported");
}

/// The user had to end it, so it didn't close by itself.
#[test]
fn the_banner_tells_a_freeze_from_a_crash() {
    const HUNG: &str = "Notes stopped responding the last time.";
    let folder = Folder::new("freeze");
    crash(&folder);
    // What the detector leaves is in the tests of `freeze`.
    std::fs::write(folder.0.join("freeze-9999-01-01T00-00-00.000Z-1-0.txt"), "It hung").unwrap();
    let mut ui = start_after(&folder);
    assert!(says(&ui, HUNG) && !says(&ui, CRASHED), "the last time: {:?}", ui.texts());
    assert!(heard(&ui, HUNG, LiveRegion::Polite));
    ui.click("bug_report.crash.open");
    assert_eq!(attachments(&ui).len(), 2, "{:?}", ui.texts());
}

#[test]
fn a_crash_is_offered_once_but_not_before_the_user_sees_it() {
    let folder = Folder::new("once");
    crash(&folder);
    crash(&folder);
    // An app that polls, and ends before its view has the banner.
    drop(window(LARGE, BugReport::new("Notes", two_sources).crashes(&crashes(&folder.0)), AppTexts::ENGLISH, |_, _| col()));
    assert_eq!(found(&folder).len(), 2);
    let mut ui = start_after(&folder);
    assert!(says(&ui, CRASHED));
    assert_eq!(found(&folder), []);
    let again = start_after(&folder);
    assert!(!says(&again, CRASHED));
    // The files have other names now, and the dialog still finds them.
    ui.click("bug_report.crash.open");
    assert_eq!(attachments(&ui).len(), 2, "{:?}", ui.texts());
}

#[test]
fn the_offer_stays_until_the_user_saves_or_dismisses_it() {
    let folder = Folder::new("dismiss");
    crash(&folder);
    let mut ui = start_after(&folder);
    ui.click("bug_report.crash.open");
    ui.click("bug_report.cancel");
    assert!(!ui.rt.state.report.is_open(), "the user wrote nothing, so it doesn't ask");
    assert!(says(&ui, CRASHED));
    // A report without the crash is not one about it.
    ui.click("open");
    write(&mut ui, "Something else.");
    next(&mut ui);
    save(&mut ui, &folder.0.join("other.zip"));
    ui.click("bug_report.cancel");
    assert!(says(&ui, CRASHED));
    ui.click("bug_report.crash.dismiss");
    assert!(!says(&ui, CRASHED));
}

/// Nothing else wakes an app that rests, and without a poll the next start would offer it again.
#[test]
fn the_banner_wakes_the_app_once() {
    let folder = Folder::new("wake");
    crash(&folder);
    let (send, woken) = mpsc::channel();
    let mut report = BugReport::new("Notes", two_sources).crashes(&crashes(&folder.0));
    report.set_waker(move || { let _ = send.send(()); });
    let mut ui = window(LARGE, report, AppTexts::ENGLISH, view);
    // More views with the banner.
    ui.click("open");
    ui.click("bug_report.cancel");
    assert_eq!(woken.try_iter().count(), 1);
}

#[test]
fn a_crash_report_that_is_gone_is_not_attached_and_the_dialog_says_why() {
    let folder = Folder::new("gone");
    crash(&folder);
    let mut ui = start_after(&folder);
    for file in fs::read_dir(&folder.0).unwrap() { fs::remove_file(file.unwrap().path()).unwrap() }
    ui.click("bug_report.crash.open");
    assert!(attachments(&ui).is_empty() && says(&ui, "can't be read"), "{:?}", ui.texts());
}

#[test]
fn a_crash_report_that_did_not_get_into_the_zip_is_still_offered() {
    let folder = Folder::new("lost");
    crash(&folder);
    let mut ui = start_after(&folder);
    ui.click("bug_report.crash.open");
    assert_eq!(attachments(&ui).len(), 1);
    for file in fs::read_dir(&folder.0).unwrap() { fs::remove_file(file.unwrap().path()).unwrap() }
    next(&mut ui);
    let zip = folder.0.join("saved.zip");
    save(&mut ui, &zip);
    assert!(unzip(&zip).iter().all(|(file, _)| !file.starts_with("crash-")));
    ui.click("bug_report.cancel");
    assert!(!ui.rt.state.report.is_open() && says(&ui, CRASHED));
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
    let mut ui = start_in(&folder, german());
    assert!(says(&ui, "Notes wurde unerwartet beendet."), "{:?}", ui.texts());
    assert!(heard(&ui, "Notes wurde unerwartet beendet.", LiveRegion::Polite));
    ui.click("bug_report.crash.dismiss");
    ui.click("open");
    assert!(says(&ui, "Fehler in Notes melden") && says(&ui, "Das sind system.txt und app.log."), "{:?}", ui.texts());

    let drop = |ui: &mut Ui<App>, files: Vec<PathBuf>| { ui.drop_files("bug_report", files) };
    drop(&mut ui, vec![folder.huge("half.bin", 1_500_000)]);
    assert!(heard(&ui, "half.bin ist angehängt.", LiveRegion::Polite), "{}", ui.tree());
    drop(&mut ui, vec![folder.huge("big.mov", MAX_ATTACHMENT + 1)]);
    assert_eq!(attachments(&ui), ["half.bin, 1,5 MByte"]);
    assert!(says(&ui, "big.mov ist zu groß, mehr als 10 MByte."), "{:?}", ui.texts());
    assert!(heard(&ui, "big.mov ist zu groß, mehr als 10 MByte.", LiveRegion::Assertive), "{}", ui.tree());
    let dirs = ["a", "b", "c", "d"].map(|name| { let dir = folder.0.join(name); fs::create_dir(&dir).unwrap(); dir });
    drop(&mut ui, dirs.to_vec());
    assert!(says(&ui, "c ist ein Ordner.\n1 weitere fehlt."), "{:?}", ui.texts());
    let first = remove(&ui, 0);
    ui.click(&first);
    assert!(heard(&ui, "half.bin ist entfernt.", LiveRegion::Polite));

    ui.click("bug_report.description");
    write(&mut ui, "Es hält an.");
    next(&mut ui);
    assert!(says(&ui, "Bericht prüfen") && says(&ui, "Bericht sichern…"), "{:?}", ui.texts());
    assert!(heard(&ui, "Der Bericht ist fertig.", LiveRegion::Polite));
    assert!(files(&ui).contains(&"description.txt, 12 Bytes".to_owned()), "{:?}", files(&ui));
    ui.click("bug_report.save");
    assert_eq!(ui.rt.file_dialog().and_then(|(_, options)| options.file_name.clone()).as_deref(), Some("Fehlerbericht_ Notes.zip"));
    folder.file("mine.zip", b"of the user");
    // The dialog of the system did not ask about `mine.zip`.
    ui.rt.resolve_file_dialog(Some(folder.0.join("mine"))).unwrap();
    wait(&mut ui, "bug_report.problem");
    assert!(says(&ui, "Nicht gesichert: mine.zip gibt es schon."), "{:?}", ui.texts());
}
