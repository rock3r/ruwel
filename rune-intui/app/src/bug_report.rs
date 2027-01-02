//! A dialog that writes a bug report with the user, shows all that is in it, and saves it in a zip on this computer. If the app
//! has a server, the user can also send it there. See `docs/bug-report.md`.
mod internal_error;
mod problem;
mod screenshot;
pub use internal_error::{ERROR_PAGE, caught, error_page, notify_error};

use std::{
    cell::{Cell, RefCell},
    fs, io, mem,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use rune::{
    ClipboardContent, CloseResponse, Cx, El, FileDialogOptions, GrowthSpec, Image, ImageCache, Key, KeyEvent, LiveRegion, Phase, TextEdit, Tx, Waker, col, el, row,
    task::{Reply, spawn_reply},
    text,
};
use ruwel::{
    BannerIcon, BannerKind, BannerLink, ButtonKind, HasIx, HasScrolls, Icons, ScrollKeys, Theme, UiKey,
    button::button_tx,
    checkbox, default_banner, dialog::{self, BUTTON_GAP, DialogSpec, PADDING, dialog_view},
    icon_button::IconButton,
    icons::AllIconsKeys,
    image::sizing::read_header,
    horizontal_progress_bar, indeterminate_horizontal_progress_bar, inline_banner, interaction,
    scrollable_container::{scrollbar_content_safe_padding, vertically_scrollable_container},
    text_field::TextArea,
    theme::{AppTexts, SharedAppTexts},
    wrapping::wrapping_text,
};
use ruwel_app_core::{
    crash::{CrashReport, Crashes},
    outbox::{AddError, Item, Outbox, State},
    redact::Redactor,
    report::{Collector, Content, Report, Source},
    upload::UploadId,
};

use crate::texts::{fill, fill_count};
use problem::{NotSent, Problem, delay, size, some_of, upload_error};
use rune_i18n::LocaleFormats;
use screenshot::{ADD, Shot, TOOLS};

/// So little that no pixel changes. With 0, the dialog would lose the focus.
const UNSEEN: f32 = 1e-6;
/// The key of the dialog. The other parts have keys that start with it.
pub const BUG_REPORT: &str = "bug_report";
const DESCRIPTION: &str = "bug_report.description";
const ATTACH: &str = "bug_report.attach";
const NEXT: &str = "bug_report.next";
const BACK: &str = "bug_report.back";
const CANCEL: &str = "bug_report.cancel";
const SAVE: &str = "bug_report.save";
const SEND: &str = "bug_report.send";
const KEEP: &str = "bug_report.keep";
const FILES: &str = "bug_report.files";
const CONTENTS: &str = "bug_report.contents";

/// The most bytes of one attachment. [`Collector`] cuts what is longer, and a cut image or zip doesn't open, so the
/// dialog refuses it.
pub const MAX_ATTACHMENT: u64 = 10_000_000;
/// The most bytes of all attachments. The rest of the 25 MB of a report is for the app's own data.
pub const MAX_ATTACHMENTS: u64 = 20_000_000;

/// The width of the dialog, in a window that is wide enough.
const WIDTH: f32 = 720.0;
const MIN_WIDTH: f32 = 380.0;
const QUESTION_WIDTH: f32 = 380.0;
/// The most reasons that are shown when files can't be attached.
const REASONS: usize = 3;

/// What the app keeps for the dialog, open or closed. The app calls [`set_waker`](Self::set_waker) in its setup and
/// [`poll`](Self::poll) in its poll hook, opens the dialog with [`open`], and draws it with [`bug_report_dialog`].
pub struct BugReport {
    setup: Setup,
    open: bool,
    /// The names of the app's sources.
    names: Vec<String>,
    images: ImageCache,
    description: TextEdit,
    attachments: Vec<Attachment>,
    /// The number of the next attachment, or of the next preview.
    next: u64,
    with_app_data: bool,
    step: Step,
    /// The number of the screenshot that the window must still give. Until then, the user can't see the dialog.
    capturing: Option<u64>,
    /// Why the last thing didn't work, a line for each file.
    problem: Vec<Problem>,
    /// A file is over the dialog.
    drop: bool,
    /// There is input that is not in a saved report.
    unsaved: bool,
    /// The user is asked whether to lose the input.
    asking: bool,
    /// The characters in a row of the preview, as the last view had room for.
    columns: Cell<usize>,
    crashes: Crashed,
    unsent: Unsent,
}

/// The reports that the outbox gave up, until the user saves or deletes them.
#[derive(Default)]
struct Unsent {
    /// The oldest one.
    item: Option<Item>,
    /// The report that the user saves now. The banner can show another one before the save starts.
    saving: Option<(UploadId, Saving)>,
    /// Why it was not saved.
    problem: Option<Problem>,
}

type Saving = Reply<(PathBuf, io::Result<()>)>;

/// The crash reports of the last runs, until the user saves or dismisses them, and the panics that this run survived.
#[derive(Default)]
struct Crashed {
    hook: Option<Crashes>,
    /// The panics of this run, until the user saves or sends them.
    errors: Vec<CrashReport>,
    /// The window shows the error page.
    stuck: bool,
    reports: Vec<CrashReport>,
    /// The banner was in a view.
    shown: Cell<bool>,
    /// The files say so too, so the next start doesn't offer them.
    offered: bool,
}

#[derive(Clone)]
struct Setup { app: String, sources: Rc<dyn Fn() -> Vec<Source>>, redactor: Option<Redactor>, wake: Waker, outbox: Option<Arc<Outbox>> }

enum Step {
    Write,
    /// The user draws on a screenshot.
    Mark(Shot),
    Collect(Reply<Preview>),
    Check(Preview),
    /// With the preview, for the way back.
    Send(Preview, Sending),
}

enum Sending {
    /// The outbox writes it to the disk. Until then, the dialog stays.
    Keeping(Reply<Result<Item, AddError>>),
    /// The outbox has it. This is what the view shows.
    Kept(Item),
}

struct Attachment { id: u64, name: String, bytes: u64, data: Data }

enum Data { File(PathBuf), Png(Arc<[u8]>) }

/// What the user checks, and what is saved.
struct Preview {
    /// Another number for each preview, so that a new one starts at the top.
    id: u64,
    report: Arc<Report>,
    /// One for each file of the report.
    shown: Vec<Shown>,
    selected: usize,
    /// The selected file, if it is an image, and whether the view knows how it went.
    image: Option<(Image, bool)>,
    list_focused: bool,
    contents_focused: bool,
    saving: Option<Saving>,
    saved: Option<PathBuf>,
    /// The user stopped the upload.
    stopped: bool,
}

enum Shown {
    /// The start of each row in the text, and the characters in a row that they are for.
    Text(RefCell<(usize, Arc<Vec<u32>>)>),
    Image(Arc<[u8]>),
    Other,
}

impl BugReport {
    /// A report about `app`, the name that the user knows.
    ///
    /// `sources` gives what the app adds. It runs on the UI thread, when the dialog opens for the names, and again for
    /// each preview. The functions in its sources run on another thread.
    pub fn new(app: impl Into<String>, sources: impl Fn() -> Vec<Source> + 'static) -> Self {
        Self::closed(Setup { app: app.into(), sources: Rc::new(sources), redactor: None, wake: Arc::new(|| {}), outbox: None }, 0, Crashed::default(), Unsent::default())
    }

    fn closed(setup: Setup, next: u64, crashes: Crashed, unsent: Unsent) -> Self {
        Self {
            open: false, names: Vec::new(), images: ImageCache::new(setup.wake.clone()), setup, description: TextEdit::default(), attachments: Vec::new(), next,
            with_app_data: true, step: Step::Write, capturing: None, problem: Vec::new(), drop: false, unsaved: false, asking: false, columns: Cell::new(80), crashes, unsent,
        }
    }

    /// What to take out of text and names, in place of [`Redactor::for_this_user`].
    pub fn redactor(mut self, redactor: Redactor) -> Self { self.setup.redactor = Some(redactor); self }

    /// Offers the reports of the crashes and freezes that the user doesn't know about yet, in [`crash_banner`].
    pub fn crashes(mut self, crashes: &Crashes) -> Self {
        self.crashes.reports = crashes.found();
        self.crashes.hook = Some(crashes.clone());
        self
    }

    /// `wake` must make the app call [`poll`](Self::poll) soon, from any thread, such as the waker of `AppSpec::setup`.
    /// Without it, the preview waits until something else wakes the app.
    pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        self.setup.wake = Arc::new(wake);
        self.images = ImageCache::new(self.setup.wake.clone());
    }

    /// Lets the user send the report with this outbox, which must have nothing else in it. Open it where the app has its waker, such
    /// as in `AppSpec::setup`, and wake the app at each of its changes. [`unsent_banner`] tells about a report that failed later.
    pub fn set_outbox(&mut self, outbox: Arc<Outbox>) { self.setup.outbox = Some(outbox) }

    /// Whether the dialog is open.
    pub fn is_open(&self) -> bool { self.open }

    /// Whether the user would lose input if the window closed now.
    pub fn has_unsaved_input(&self) -> bool { self.unsaved && self.has_input() || matches!(self.step, Step::Mark(_)) }

    /// Takes what the background work made. Returns whether to build the view again. `app` are the texts of the theme, for what a screen
    /// reader says.
    pub fn poll(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let changed = self.take_done(tx, app);
        // No handler asked for this change, so Rune would fade the colours of a button that becomes another one.
        if changed { tx.instant() }
        changed
    }

    fn take_done(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        // Not before the user could see it: the app can crash again before its first view.
        if self.crashes.shown.get() && !self.crashes.offered {
            self.crashes.offered = true;
            for report in &mut self.crashes.reports { report.offered() }
            tx.announce(crash_text(app, self), LiveRegion::Polite);
        }
        let unsent = self.poll_unsent(tx, app);
        let done = match &mut self.step {
            Step::Write => return unsent,
            Step::Mark(_) => return self.poll_shot(tx, app) | unsent,
            Step::Send(..) => return self.poll_send(tx, app) | unsent,
            Step::Collect(reply) => reply.take(),
            Step::Check(preview) => {
                if let Some((path, result)) = preview.saving.as_mut().and_then(Reply::take).map(|done| done.unwrap_or_else(|error| (PathBuf::new(), Err(io::Error::other(error))))) {
                    preview.saving = None;
                    match result {
                        Ok(()) => {
                            tx.announce(app.bug_report.saved.clone(), LiveRegion::Polite);
                            preview.saved = Some(path);
                            let report = preview.report.clone();
                            // There is nothing left to lose, so there is nothing to ask.
                            (self.unsaved, self.asking) = (false, false);
                            self.given(&report);
                            tx.focus_when_shown(CANCEL, false);
                        }
                        Err(error) => {
                            self.fail(not_saved(error, &path), tx, app);
                            tx.focus_when_shown(SAVE, false);
                        }
                    }
                    return true;
                }
                let Some((image, known)) = &mut preview.image else { return unsent };
                let done = !*known && (image.is_ready() || image.error().is_some());
                *known |= done;
                return done | unsent;
            }
        };
        match done {
            None => return unsent,
            Some(Ok(mut preview)) => {
                preview.id = self.new_id();
                self.step = Step::Check(preview);
                tx.announce(app.bug_report.ready.clone(), LiveRegion::Polite);
                tx.focus_when_shown(FILES, false);
            }
            Some(Err(error)) => {
                self.step = Step::Write;
                self.fail(Problem::NotMade(error.to_string()), tx, app);
                tx.focus_when_shown(DESCRIPTION, false);
            }
        }
        true
    }

    /// The outbox gives up when the server refuses a report, or after weeks. Then nobody has the dialog open.
    fn poll_unsent(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let Some(outbox) = self.setup.outbox.clone() else { return false };
        if let Some((id, saving)) = &mut self.unsent.saving {
            // The banner stays with it until then.
            let Some(done) = saving.take() else { return false };
            let id = id.clone();
            self.unsent.saving = None;
            let result = done.map_err(|error| Problem::NotSaved(error.to_string())).and_then(|(path, result)| result.map_err(|error| not_saved(error, &path)));
            match result {
                Ok(()) => { outbox.remove(&id); tx.announce(app.bug_report.saved.clone(), LiveRegion::Polite) }
                Err(problem) => {
                    tx.announce(problem.text(app), LiveRegion::Assertive);
                    self.unsent.problem = Some(problem);
                    tx.instant();
                    return true;
                }
            }
        }
        // The dialog itself tells about its own, which has no id yet while the outbox writes it.
        let own = match &self.step { Step::Send(_, Sending::Kept(item)) => Some(&item.id), Step::Send(..) => return false, _ => None };
        let item = outbox.items().into_iter().find(|item| matches!(item.state, State::Failed(_)) && Some(&item.id) != own);
        if item == self.unsent.item { return false }
        if item.is_some() { tx.announce(app.bug_report.banner_unsent.clone(), LiveRegion::Polite) }
        (self.unsent.item, self.unsent.problem) = (item, None);
        // What is below the banner must not slide over it, and take a click for its links.
        tx.instant();
        true
    }

    fn poll_send(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let (Step::Send(preview, sending), Some(outbox)) = (&mut self.step, &self.setup.outbox) else { return false };
        let (before, id) = match sending {
            Sending::Kept(item) => (Some(&item.state), item.id.clone()),
            Sending::Keeping(reply) => match reply.take() {
                None => return false,
                Some(Ok(Ok(item))) => (None, item.id),
                Some(Ok(Err(error))) => { self.not_sent(NotSent::NotAdded(error), tx, app); return true }
                Some(Err(error)) => { self.not_sent(NotSent::Other(error.to_string()), tx, app); return true }
            },
        };
        let Some(item) = outbox.item(&id) else { self.not_sent(NotSent::Gone, tx, app); return true };
        if before == Some(&item.state) { return false }
        match &item.state {
            State::Failed(error) => {
                let why = error.clone().map_or(NotSent::TooOld, NotSent::Upload);
                // The preview still has it, so the user can save it or try again.
                outbox.remove(&id);
                self.not_sent(why, tx, app);
                return true;
            }
            State::Sent(_) => tx.announce(app.bug_report.sent.clone(), LiveRegion::Polite),
            State::Queued(Some(_)) => tx.announce(app.bug_report.waits_said.clone(), LiveRegion::Polite),
            _ => {}
        }
        let kept = before.is_none().then(|| preview.report.clone());
        *sending = Sending::Kept(item);
        // From now on it is not lost when the dialog closes.
        if let Some(report) = kept { self.unsaved = false; self.given(&report) }
        true
    }

    /// Goes back to the preview, which still has the report.
    fn not_sent(&mut self, why: NotSent, tx: &mut Tx, app: &AppTexts) {
        self.check_again();
        self.fail(Problem::NotSent(why), tx, app);
        tx.focus_when_shown(SAVE, false);
    }

    fn check_again(&mut self) {
        self.step = match mem::replace(&mut self.step, Step::Write) { Step::Send(preview, _) => Step::Check(preview), step => step };
        self.unsaved = true;
    }

    /// The user or the outbox has this report now. A crash report that could not be read is not in it, so the banner still offers
    /// that one.
    fn given(&mut self, report: &Report) {
        let attached = |crash: &CrashReport| self.attachments.iter().any(|attachment| matches!(&attachment.data, Data::File(path) if path == crash.path()));
        let given = |crash: &CrashReport| attached(crash) && report.entries().iter().any(|file| file.name() == crash.name());
        for reports in [&mut self.crashes.reports, &mut self.crashes.errors] { reports.retain(|crash| !given(crash)) }
    }

    fn new_id(&mut self) -> u64 { self.next += 1; self.next }

    fn has_input(&self) -> bool { !self.attachments.is_empty() || !self.description.text.trim().is_empty() }

    fn ask(&mut self, tx: &mut Tx) { self.asking = true; tx.focus_when_shown(KEEP, tx.by_keys()) }

    fn fail(&mut self, problem: Problem, tx: &mut Tx, app: &AppTexts) {
        tx.announce(problem.text(app), LiveRegion::Assertive);
        self.problem = vec![problem];
    }

    fn attach(&mut self, name: String, bytes: u64, data: Data) -> Result<(), Problem> {
        if bytes > MAX_ATTACHMENT { return Err(Problem::TooLarge(name)) }
        if bytes + self.attachments.iter().map(|attachment| attachment.bytes).sum::<u64>() > MAX_ATTACHMENTS { return Err(Problem::NoRoom(name)) }
        let id = self.new_id();
        self.attachments.push(Attachment { id, name, bytes, data });
        Ok(())
    }

    fn attach_file(&mut self, path: &Path) -> Result<(), Problem> {
        if self.attachments.iter().any(|attachment| matches!(&attachment.data, Data::File(other) if other == path)) { return Ok(()) }
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let about = fs::metadata(path).map_err(|error| Problem::NotRead(name.clone(), error.to_string()))?;
        if about.is_dir() { return Err(Problem::Folder(name)) }
        if !about.is_file() { return Err(Problem::NotAFile(name)) }
        self.attach(name, about.len(), Data::File(path.to_owned()))
    }

    /// The user has written nothing yet, so there is nothing to lose: the banner still offers these.
    fn attach_reports(&mut self, reports: Vec<CrashReport>, tx: &mut Tx, app: &AppTexts) {
        let mut refused = Vec::new();
        for report in reports {
            let bytes = fs::metadata(report.path()).map(|about| about.len()).map_err(|error| Problem::NotRead(report.name().to_owned(), error.to_string()));
            if let Err(error) = bytes.and_then(|bytes| self.attach(report.name().to_owned(), bytes, Data::File(report.path().to_owned()))) { refused.push(error) }
        }
        self.attached(0, refused, tx, app);
        self.unsaved = false;
    }

    fn attach_files(&mut self, paths: &[PathBuf], tx: &mut Tx, app: &AppTexts) {
        let before = self.attachments.len();
        let refused = paths.iter().filter_map(|path| self.attach_file(path).err()).collect();
        self.attached(before, refused, tx, app);
    }

    /// Says what is new after the first `before` attachments, and why the others are not there.
    fn attached(&mut self, before: usize, refused: Vec<Problem>, tx: &mut Tx, app: &AppTexts) {
        self.problem.clear();
        match &self.attachments[before..] {
            [] => {}
            [one] => tx.announce(fill(&app.bug_report.attached, &[("file", &one.name)]), LiveRegion::Polite),
            more => tx.announce(fill_count(app, &app.bug_report.attached_more, more.len() as u64, &[]), LiveRegion::Polite),
        }
        self.unsaved |= self.attachments.len() > before;
        if refused.is_empty() { return }
        tx.announce(some_of(app, &refused, REASONS), LiveRegion::Assertive);
        self.problem = refused;
    }

    /// Takes files, or an image that comes without text. A word processor also gives an image of the text that it copies.
    fn paste(&mut self, content: &ClipboardContent, tx: &mut Tx, app: &AppTexts) -> bool {
        if !self.open || self.asking || !matches!(self.step, Step::Write) { return false }
        if !content.files().is_empty() { self.attach_files(content.files(), tx, app); return true }
        let Some(image) = content.image().filter(|_| content.text().trim().is_empty()) else { return false };
        let png: Arc<[u8]> = image.png().into();
        let before = self.attachments.len();
        let refused = self.attach("pasted image.png".to_owned(), png.len() as u64, Data::Png(png)).err();
        self.attached(before, refused.into_iter().collect(), tx, app);
        true
    }

    fn remove(&mut self, id: u64, tx: &mut Tx, app: &AppTexts) {
        let Some(i) = self.attachments.iter().position(|attachment| attachment.id == id) else { return };
        let removed = self.attachments.remove(i);
        (self.unsaved, self.problem) = (true, Vec::new());
        tx.announce(fill(&app.bug_report.removed, &[("file", &removed.name)]), LiveRegion::Polite);
        // The button that had the focus is gone. The next one is in its place.
        let next = self.attachments.get(i).or(self.attachments.last()).map_or(ATTACH.to_owned(), |attachment| remove_key(attachment.id));
        tx.focus_when_shown(next, tx.by_keys());
    }

    fn collect(&mut self, tx: &mut Tx, app: &AppTexts) {
        if !matches!(self.step, Step::Write) || !self.has_input() { return }
        self.problem.clear();
        let mut collector = Collector::new();
        if let Some(redactor) = &self.setup.redactor { collector = collector.redactor(redactor.clone()) }
        // What the user gives comes first, because the first sources get their place first.
        let description = self.description.text.clone();
        if !description.trim().is_empty() { collector = collector.source(Source::new("description.txt", move || Ok(description))) }
        for Attachment { name, data, .. } in &self.attachments {
            collector = collector.source(match data {
                Data::File(path) => { let path = path.clone(); Source::new(name.clone(), move || Ok(Content::file(path)?)) }
                Data::Png(png) => { let png = png.clone(); Source::new(name.clone(), move || Ok(png.to_vec())) }
            }.max_bytes(MAX_ATTACHMENT as usize));
        }
        if self.with_app_data { for source in (self.setup.sources)() { collector = collector.source(source) } }
        let columns = self.columns.get();
        match spawn_reply("bug report", Some(self.setup.wake.clone()), move || Preview::new(collector.collect(), columns)) {
            Ok(reply) => {
                self.step = Step::Collect(reply);
                tx.announce(app.bug_report.collecting.clone(), LiveRegion::Polite);
                tx.focus_when_shown(CANCEL, tx.by_keys());
            }
            Err(error) => self.fail(Problem::NotMade(error.to_string()), tx, app),
        }
    }

    fn back(&mut self, tx: &mut Tx) {
        (self.step, self.problem) = (Step::Write, Vec::new());
        tx.focus_when_shown(DESCRIPTION, false);
    }

    fn select(&mut self, to: usize, tx: &mut Tx) {
        let Step::Check(preview) = &mut self.step else { return };
        let to = to.min(preview.shown.len() - 1);
        if to == preview.selected { return }
        tx.instant();
        preview.selected = to;
        preview.image = match &preview.shown[to] { Shown::Image(bytes) => Some((self.images.load_scaled(bytes.clone(), 1024.0, 2.0), false)), _ => None };
        tx.scroll_into_view_in(FILES, file_key(to));
    }

    fn send(&mut self, tx: &mut Tx, app: &AppTexts) {
        let Some(outbox) = self.setup.outbox.clone() else { return };
        let Step::Check(preview) = &mut self.step else { return };
        if preview.saving.is_some() { return }
        self.problem.clear();
        preview.stopped = false;
        let report = preview.report.clone();
        let work = move || {
            let id = outbox.add(&report.zip()?)?;
            outbox.item(&id).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound).into())
        };
        match spawn_reply("send the bug report", Some(self.setup.wake.clone()), work) {
            Ok(reply) => {
                self.step = match mem::replace(&mut self.step, Step::Write) { Step::Check(preview) => Step::Send(preview, Sending::Keeping(reply)), step => step };
                tx.announce(app.bug_report.sending.clone(), LiveRegion::Polite);
                tx.focus_when_shown(CANCEL, tx.by_keys());
            }
            Err(error) => self.fail(Problem::NotSent(NotSent::Other(error.to_string())), tx, app),
        }
    }

    fn try_now(&mut self, tx: &mut Tx) {
        if let Some(outbox) = &self.setup.outbox { outbox.try_now() }
        // The button goes away while the outbox tries.
        tx.focus_when_shown(CANCEL, tx.by_keys());
    }

    fn stop(&mut self, tx: &mut Tx, app: &AppTexts) {
        let (Step::Send(preview, Sending::Kept(item)), Some(outbox)) = (&mut self.step, &self.setup.outbox) else { return };
        outbox.remove(&item.id);
        preview.stopped = true;
        self.check_again();
        tx.announce(app.bug_report.stopped.clone(), LiveRegion::Polite);
        tx.focus_when_shown(SEND, tx.by_keys());
    }

    /// Writes a report that the outbox gave up. The outbox keeps it until that is done.
    fn save_unsent(&mut self, id: UploadId, path: PathBuf) {
        let Some(outbox) = self.setup.outbox.clone() else { return };
        if self.unsent.saving.is_some() { return }
        let ((path, asked), own) = (zip_path(path), id.clone());
        let work = move || {
            let result = outbox.read(&own).and_then(|bytes| {
                let mut file = if asked { fs::File::create(&path) } else { fs::File::create_new(&path) }?;
                io::Write::write_all(&mut file, &bytes)?;
                file.sync_all()
            });
            (path, result)
        };
        self.unsent.problem = None;
        match spawn_reply("save the bug report", Some(self.setup.wake.clone()), work) {
            Ok(reply) => self.unsent.saving = Some((id, reply)),
            Err(error) => self.unsent.problem = Some(Problem::NotSaved(error.to_string())),
        }
    }

    fn save(&mut self, path: PathBuf, tx: &mut Tx, app: &AppTexts) {
        let Step::Check(preview) = &mut self.step else { return };
        if preview.saving.is_some() { return }
        let (path, asked) = zip_path(path);
        let report = preview.report.clone();
        let work = move || { let result = if asked { report.save_over(&path) } else { report.save(&path) }; (path, result) };
        (self.problem, preview.saved) = (Vec::new(), None);
        match spawn_reply("save the bug report", Some(self.setup.wake.clone()), work) {
            Ok(reply) => preview.saving = Some(reply),
            Err(error) => self.fail(Problem::NotSaved(error.to_string()), tx, app),
        }
    }
}

impl Preview {
    fn new(report: Report, columns: usize) -> Self {
        let shown = report.entries().iter().map(|entry| match entry.text() {
            Some(text) => Shown::Text(RefCell::new((columns, Arc::new(rows(text, columns))))),
            None if read_header(entry.bytes(), None).is_ok() => Shown::Image(entry.bytes().into()),
            None => Shown::Other,
        }).collect();
        Self { id: 0, report: Arc::new(report), shown, selected: 0, image: None, list_focused: false, contents_focused: false, saving: None, saved: None, stopped: false }
    }
}

/// The path with `.zip` at its end, and whether the save dialog asked about a file that is there already. It asks only about the name
/// that the user gave it. On Linux, that name can be without the extension.
fn zip_path(mut path: PathBuf) -> (PathBuf, bool) {
    let asked = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    if !asked { path.as_mut_os_string().push(".zip") }
    (path, asked)
}

fn not_saved(error: io::Error, path: &Path) -> Problem {
    if error.kind() == io::ErrorKind::AlreadyExists { Problem::NameTaken(path.file_name().unwrap_or_default().to_string_lossy().into_owned()) } else { Problem::NotSaved(error.to_string()) }
}

/// The room of a character in a font for code. Those of Chinese, Japanese and Korean, and emoji, are about two wide.
fn cells(c: char) -> usize {
    match c { '\t' => TAB.len(), '\0'..'\u{590}' | '\u{2000}'..'\u{2600}' => 1, _ => 2 }
}
const TAB: &str = "    ";

/// Where the rows of a text start, with at most `columns` characters in each. A long line has more than one row, and goes
/// on after a space if there is one near.
fn rows(text: &str, columns: usize) -> Vec<u32> {
    let (mut starts, mut at) = (Vec::new(), 0);
    for line in text.split_inclusive('\n') {
        starts.push(at as u32);
        // Most lines are short. A character has at least a byte for each cell, except a tab.
        if line.len() > columns || line.contains('\t') {
            let (mut used, mut start, mut space) = (0, 0, None);
            for (i, c) in line.char_indices().filter(|&(_, c)| c != '\n' && c != '\r') {
                used += cells(c);
                if used > columns && i > start {
                    start = space.filter(|&space| space > start && i - space < columns / 3).unwrap_or(i);
                    starts.push((at + start) as u32);
                    used = line[start..i + c.len_utf8()].chars().map(cells).sum();
                }
                if c == ' ' { space = Some(i + 1) }
            }
        }
        at += line.len();
    }
    if starts.is_empty() { starts.push(0) }
    starts
}

/// The text of a row, as it is drawn: a tab is some spaces, and a control character has a sign that it is there.
///
/// It takes bytes, because `Entry::text` reads the whole text to give it, which took most of the time of a frame.
fn row_text(text: &[u8], starts: &[u32], i: usize) -> String {
    let end = starts.get(i + 1).map_or(text.len(), |&end| end as usize);
    let line = String::from_utf8_lossy(&text[starts[i] as usize..end]);
    // A space at the end of a row can't be seen.
    let line = line.trim_end_matches([' ', '\n', '\r']);
    let mut drawn = String::with_capacity(line.len());
    for c in line.chars() { match c { '\t' => drawn.push_str(TAB), c if c.is_control() => drawn.push('\u{FFFD}'), c => drawn.push(c) } }
    drawn
}

fn remove_key(id: u64) -> String { format!("{BUG_REPORT}.attachment{id}.remove") }
fn file_key(i: usize) -> String { format!("{BUG_REPORT}.file{i}") }

/// Opens the dialog with no input, from the handler of a menu item or a button.
pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut BugReport) {
    let report = get_mut(s);
    if report.open { return }
    report.open = true;
    report.names = (report.setup.sources)().iter().map(|source| source.name().to_owned()).collect();
    dialog::opened(s, BUG_REPORT);
}

/// Says that the app closed unexpectedly or stopped responding the last time, or `None` if it didn't. It has a link that opens the dialog with
/// the crash reports attached. For the top of the window, on each page of the app, because it is offered only once.
pub fn crash_banner<S: HasIx + 'static>(
    s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &BugReport, get_mut: impl Fn(&mut S) -> &mut BugReport + Copy + 'static,
) -> Option<El> {
    let report = get(s);
    if report.crashes.reports.is_empty() { return None }
    if !report.crashes.shown.replace(true) { (report.setup.wake)() }
    let (texts, app) = (&t.texts.app.bug_report, t.texts.app.clone());
    let link = [BannerLink::new_tx("bug_report.crash.open", texts.banner_details.clone(), move |s: &mut S, tx: &mut Tx| {
        if get_mut(s).open { return }
        open(s, get_mut);
        let report = get_mut(s);
        report.attach_reports(report.crashes.reports.clone(), tx, &app);
    })];
    let dismiss = [BannerIcon::new_tx("bug_report.crash.dismiss", texts.dismiss.clone(), AllIconsKeys::General::Close, move |s: &mut S, tx: &mut Tx| {
        tx.instant();
        get_mut(s).crashes.reports.clear();
    })];
    Some(default_banner(s, t, icons, scale, BannerKind::Error, crash_text(&t.texts.app, report), &link, None, &dismiss).key("bug_report.crash").w_full())
}

/// Says that the outbox gave up a report, and lets the user save or delete it, or `None` if there is none. For the top of the window,
/// next to [`crash_banner`].
pub fn unsent_banner<S: HasIx + 'static>(
    s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &BugReport + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut BugReport + Copy + 'static,
) -> Option<El> {
    let unsent = &get(s).unsent;
    let item = unsent.item.as_ref()?;
    let app = t.texts.app.clone();
    let (texts, asks) = (&t.texts.app.bug_report, app.clone());
    let links = [
        BannerLink::new_tx("bug_report.unsent.save", texts.save_report.clone(), move |s: &mut S, tx: &mut Tx| {
            let Some(id) = get(s).unsent.item.as_ref().map(|item| item.id.clone()) else { return };
            tx.save_file(save_options(&asks, get(s)), move |s: &mut S, answer, tx| match answer {
                Ok(Some(path)) => get_mut(s).save_unsent(id, path),
                Ok(None) => {}
                Err(error) => { tx.instant(); get_mut(s).unsent.problem = Some(Problem::NotSaved(error.to_string())) }
            });
        }),
        BannerLink::new_tx("bug_report.unsent.delete", texts.delete.clone(), move |s: &mut S, tx: &mut Tx| {
            let report = get_mut(s);
            if report.unsent.saving.is_some() { return }
            tx.instant();
            if let (Some(outbox), Some(item)) = (&report.setup.outbox, report.unsent.item.take()) { outbox.remove(&item.id) }
        }),
    ];
    let text = match (&unsent.problem, &item.state) {
        (Some(problem), _) => problem.text(&app),
        (None, State::Failed(Some(error))) => fill(&texts.banner_unsent_why, &[("why", &capital(&upload_error(&app, error)))]),
        _ => texts.banner_unsent.to_string(),
    };
    Some(default_banner(s, t, icons, scale, BannerKind::Error, text, &links, None, &[]).key("bug_report.unsent").w_full())
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn crash_text(app: &AppTexts, report: &BugReport) -> String {
    let hung = report.crashes.reports.last().is_some_and(CrashReport::is_freeze);
    fill(if hung { &app.bug_report.banner_froze } else { &app.bug_report.banner_crashed }, &[("app", &report.setup.app)])
}

/// A function that gives the state of the dialog, in the app's state.
trait Get<S>: Fn(&S) -> &BugReport + Copy + 'static {}
impl<S, F: Fn(&S) -> &BugReport + Copy + 'static> Get<S> for F {}
trait GetMut<S>: Fn(&mut S) -> &mut BugReport + Copy + 'static {}
impl<S, F: Fn(&mut S) -> &mut BugReport + Copy + 'static> GetMut<S> for F {}

/// Runs `change` if the dialog is still open: the answer of a file dialog or of the clipboard can come later.
fn with<S>(s: &mut S, get_mut: impl GetMut<S>, change: impl FnOnce(&mut BugReport)) {
    let report = get_mut(s);
    if report.open { change(report) }
}

/// Leaves the question, the progress, or the dialog. It asks first if that would lose input.
fn leave<S: HasIx>(s: &mut S, tx: &mut Tx, app: &AppTexts, get_mut: impl GetMut<S>) {
    let report = get_mut(s);
    if report.asking {
        report.asking = false;
        tx.focus_when_shown(match report.step { Step::Write => DESCRIPTION, Step::Mark(_) => TOOLS, _ => FILES }, false);
    } else if matches!(report.step, Step::Mark(_)) {
        report.drop_shot(tx);
    } else if matches!(report.step, Step::Collect(_)) {
        tx.announce(app.bug_report.cancelled.clone(), LiveRegion::Polite);
        report.back(tx);
    } else if matches!(report.step, Step::Send(_, Sending::Keeping(_))) {
        // This takes a moment. After it, there is nothing to lose, or the dialog says why it is not sent.
    } else if report.has_unsaved_input() {
        report.ask(tx);
    } else {
        // The outbox goes on with a report that is not sent yet. It doesn't need to know about a sent one any more.
        if let (Step::Send(_, Sending::Kept(item)), Some(outbox)) = (&report.step, &report.setup.outbox) && matches!(item.state, State::Sent(_)) { outbox.remove(&item.id) }
        close(s, tx, get_mut)
    }
}

/// The answer for `App::on_close_request`. When the window would take unsaved input with it, it stays open and the dialog
/// asks. After Discard, the user closes the window again.
pub fn may_close<S>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut BugReport) -> CloseResponse {
    let report = get_mut(s);
    // The error page has no place for the question.
    if report.crashes.stuck || !report.has_unsaved_input() { return CloseResponse::Close }
    if matches!(report.step, Step::Send(..)) { return CloseResponse::Defer }
    if matches!(report.step, Step::Collect(_)) { report.back(tx) }
    report.ask(tx);
    CloseResponse::Defer
}

fn close<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl GetMut<S>) {
    let report = get_mut(s);
    *report = BugReport::closed(report.setup.clone(), report.next, mem::take(&mut report.crashes), mem::take(&mut report.unsent));
    dialog::closed(s, tx)
}

/// The dialog, for the root of the window, or `None` while it is closed.
pub fn bug_report_dialog<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons,
    get: impl Fn(&S) -> &BugReport + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut BugReport + Copy + 'static,
) -> Option<El> {
    let report = get(s);
    if !report.open { return None }
    let app = t.texts.app.clone();
    let texts = &t.texts.app.bug_report;
    let window = cx.window_size();
    let width = if report.asking { QUESTION_WIDTH } else { (window.0 - 2.0 * PADDING).clamp(MIN_WIDTH, WIDTH) };
    let title = match &report.step {
        _ if report.asking => texts.title_discard.to_string(),
        Step::Write => fill(&texts.title, &[("app", &report.setup.app)]),
        Step::Mark(_) => t.texts.app.screenshot.title.to_string(),
        Step::Collect(_) => texts.title_collecting.to_string(),
        Step::Check(_) => texts.title_check.to_string(),
        Step::Send(_, Sending::Kept(Item { state: State::Sent(_), .. })) => texts.title_sent.to_string(),
        Step::Send(_, Sending::Kept(Item { state: State::Queued(Some(_)), .. })) => texts.title_waits.to_string(),
        Step::Send(..) => texts.title_sending.to_string(),
    };
    let over = (report.drop && !report.asking && matches!(report.step, Step::Write)).then(|| Ui::new(s, cx, t, icons, get, get_mut).drop_target());
    let takes_files = !report.asking && matches!(report.step, Step::Write);
    let marks = !report.asking && matches!(report.step, Step::Mark(_));
    let hidden = report.capturing.is_some();
    let texts = app.clone();
    let around = move |content: El| {
        let (dropped, pasted, undone) = (texts.clone(), texts.clone(), texts.clone());
        let content = if hidden { content.opacity(UNSEEN) } else { content };
        if marks {
            return content.on_key(move |s: &mut S, k, tx| {
                let undoes = k.is_command('z') && !k.mods.shift;
                if undoes { with(s, get_mut, |report| report.undo(tx, &undone)) }
                undoes
            })
        }
        if !takes_files { return content }
        // Only a popup of Rune's own host gets a drop. See `texts.drop_hint`.
        content.children(over.clone())
            .on_drop_files(move |s: &mut S, files, tx| with(s, get_mut, |report| { report.drop = false; report.attach_files(files, tx, &dropped) }))
            .on_drop_hover(move |s: &mut S, over, tx| { tx.instant(); with(s, get_mut, |report| report.drop = over) })
            // The description pastes for itself. This is for a paste while a button has the focus.
            .on_key(move |_: &mut S, k, tx| {
                let pastes = k.is_command('v') && !tx.focus_within(DESCRIPTION);
                let app = pasted.clone();
                if pastes { tx.read_clipboard(move |s: &mut S, content, tx| with(s, get_mut, |report| { report.paste(content, tx, &app); })) }
                pastes
            })
    };
    // The dialog builds its content itself, from the state of that moment: a text field that is built here takes no text in a window
    // of its own.
    let look = Rc::new((t.clone(), icons.clone()));
    let for_buttons = look.clone();
    let body = move |s: &S, cx: &Cx<S>| Ui::new(s, cx, &look.0, &look.1, get, get_mut).body(window.1, width - 2.0 * PADDING);
    let buttons = move |s: &S, cx: &Cx<S>| vec![row().gap(BUTTON_GAP).children(Ui::new(s, cx, &for_buttons.0, &for_buttons.1, get, get_mut).buttons())];
    Some(dialog_view(s, cx, t, DialogSpec::new(BUG_REPORT, title, width).around(around), move |s: &mut S, tx| leave(s, tx, &app, get_mut), body, buttons))
}

fn save_options(app: &AppTexts, report: &BugReport) -> FileDialogOptions {
    let texts = &app.bug_report;
    let name: String = fill(&texts.file_name, &[("app", &report.setup.app)]).chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    FileDialogOptions { title: texts.save_title.to_string(), file_name: Some(format!("{name}.zip")), ..FileDialogOptions::default() }.filter(&*texts.zip_file, &["zip"])
}

/// Opens the save dialog of the OS.
fn ask_where<S: 'static>(s: &mut S, tx: &mut Tx, app: SharedAppTexts, get: impl Get<S>, get_mut: impl GetMut<S>) {
    tx.save_file(save_options(&app, get(s)), move |s: &mut S, answer, tx| with(s, get_mut, |report| match answer {
        Ok(Some(path)) => report.save(path, tx, &app),
        Ok(None) => {}
        Err(error) => report.fail(Problem::NotSaved(error.to_string()), tx, &app),
    }));
}

/// What the parts of the view need.
struct Ui<'a, S: 'static, G, M> { s: &'a S, cx: &'a Cx<S>, t: &'a Theme, icons: &'a Icons, scale: f32, get: G, get_mut: M, report: &'a BugReport, app: SharedAppTexts }

impl<'a, S: HasIx + HasScrolls + 'static, G: Get<S>, M: GetMut<S>> Ui<'a, S, G, M> {
    fn new(s: &'a S, cx: &'a Cx<S>, t: &'a Theme, icons: &'a Icons, get: G, get_mut: M) -> Self {
        Self { s, cx, t, icons, scale: cx.env().scale, get, get_mut, report: get(s), app: t.texts.app.clone() }
    }

    fn info(&self, label: &str) -> El { wrapping_text(&self.t.default_text_style, self.scale, label).color(self.t.global_colors.text.info) }

    fn line(&self, label: &str) -> El { text(label.to_owned()).font(self.t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(self.t.content_color) }

    fn scroll(&self, key: &str, content: El) -> El {
        let keys = ScrollKeys { container: UiKey::from(format!("{key}.view")), content: UiKey::from(content_key(key)), scrollbar: UiKey::from(format!("{key}.scrollbar")) };
        vertically_scrollable_container(self.s, self.cx, self.t, self.scale, keys, &self.t.scrollbar.system_style(self.cx), content)
    }

    fn problem(&self, most: usize) -> Option<El> {
        if self.report.problem.is_empty() { return None }
        let get_mut = self.get_mut;
        let close = [BannerIcon::new_tx("bug_report.problem.close", self.app.bug_report.close_problem.clone(), AllIconsKeys::General::Close, move |s: &mut S, tx: &mut Tx| with(s, get_mut, |report| {
            report.problem.clear();
            tx.focus_when_shown(match report.step { Step::Write => DESCRIPTION, Step::Mark(_) => TOOLS, _ => SAVE }, false);
        }))];
        let kind = if matches!(self.report.step, Step::Write) { BannerKind::Warning } else { BannerKind::Error };
        Some(inline_banner(self.s, self.t, self.icons, self.scale, kind, None, some_of(&self.app, &self.report.problem, most), &[], None, &close).key("bug_report.problem").w_full())
    }

    fn body(&self, window: f32, width: f32) -> El {
        let texts = &self.app.bug_report;
        match &self.report.step {
            _ if self.report.asking => wrapping_text(&self.t.default_text_style, self.scale, &*texts.discard_question)
                .key("bug_report.question").color(self.t.content_color),
            Step::Write => self.write(window, width),
            Step::Mark(shot) => self.mark(shot, window, width),
            Step::Collect(_) => col().key("bug_report.collecting").w_full().gap(8.0)
                .child(self.info(&texts.reading))
                .child(indeterminate_horizontal_progress_bar(self.t, width, self.scale)),
            Step::Check(preview) => self.check(preview, window, width),
            Step::Send(preview, sending) => self.send(preview, sending, width),
        }
    }

    fn send(&self, preview: &Preview, sending: &Sending, width: f32) -> El {
        let (app, texts) = (&self.app, &self.app.bug_report);
        let host = self.report.setup.outbox.as_ref().map(|outbox| outbox.host()).unwrap_or_default();
        let to_host = |text: &str| fill(text, &[("host", host)]);
        let content = col().key("bug_report.sending").w_full().gap(8.0);
        let banner = |kind, text: String, links: &[BannerLink<S>]| inline_banner(self.s, self.t, self.icons, self.scale, kind, None, text, links, None, &[]).key("bug_report.outcome").w_full();
        let (says, bar) = match sending {
            Sending::Kept(Item { state: State::Sent(receipt), .. }) => {
                let Some(reference) = &receipt.reference else { return content.child(banner(BannerKind::Success, to_host(&texts.sent_to), &[])) };
                let copied = reference.clone();
                let copy = [BannerLink::new_tx("bug_report.copy", texts.copy_reference.clone(), move |_: &mut S, tx: &mut Tx| tx.copy(copied.clone()))];
                return content.child(banner(BannerKind::Success, fill(&texts.sent_reference, &[("host", host), ("reference", reference)]), &copy));
            }
            Sending::Kept(Item { state: State::Queued(Some(why)), .. }) => {
                return content.child(banner(BannerKind::Warning, fill(&texts.waits, &[("why", &capital(&delay(app, why)))]), &[])).child(self.info(&texts.goes_on));
            }
            Sending::Kept(Item { state: State::Sending(sent), bytes, .. }) if sent < bytes => (fill(&texts.progress, &[("host", host), ("done", &size(app, *sent)), ("total", &size(app, *bytes))]), horizontal_progress_bar(self.t, *sent as f32 / *bytes as f32).w(width)),
            Sending::Kept(Item { state: State::Sending(_), .. }) => (to_host(&texts.confirming), indeterminate_horizontal_progress_bar(self.t, width, self.scale)),
            _ => (fill_count(app, &texts.sending_files, preview.shown.len() as u64, &[("host", host)]), indeterminate_horizontal_progress_bar(self.t, width, self.scale)),
        };
        content.child(self.info(&says).key("bug_report.progress")).child(bar).child(self.info(&texts.goes_on))
    }

    fn buttons(&self) -> Vec<El> {
        let &Ui { s, t, get, get_mut, report, .. } = self;
        let (normal, main) = (ButtonKind::Outlined, ButtonKind::Default);
        let texts = &self.app.bug_report;
        let button = |key: &'static str, label: &str, kind, enabled, press: fn(&mut BugReport, &mut Tx, &AppTexts)| {
            let app = self.app.clone();
            button_tx(s, t, key, label.to_owned(), kind, enabled, move |s: &mut S, tx: &mut Tx| with(s, get_mut, |report| press(report, tx, &app)))
        };
        let stop = |key: &'static str, label: &str, kind| {
            let app = self.app.clone();
            button_tx(s, t, key, label.to_owned(), kind, true, move |s: &mut S, tx: &mut Tx| leave(s, tx, &app, get_mut))
        };
        match &report.step {
            _ if report.asking => vec![button_tx(s, t, "bug_report.discard", texts.discard.to_string(), normal, true, move |s: &mut S, tx: &mut Tx| close(s, tx, get_mut)), stop(KEEP, &texts.keep_editing, main).autofocus().default_button()],
            Step::Write => vec![stop(CANCEL, &texts.cancel, normal), button(NEXT, &texts.next, main, report.has_input(), BugReport::collect).default_button()],
            Step::Mark(shot) => vec![stop(CANCEL, &texts.cancel, normal), button(ADD, &self.app.screenshot.add, main, shot.free(), BugReport::add_shot).default_button()],
            Step::Collect(_) => vec![stop(CANCEL, &texts.cancel, normal)],
            Step::Send(_, Sending::Keeping(_)) => vec![stop(CANCEL, &texts.close, main).default_button()],
            Step::Send(_, Sending::Kept(item)) => {
                let not_yet = !matches!(item.state, State::Sent(_));
                let waits = matches!(item.state, State::Queued(Some(_)));
                not_yet.then(|| button("bug_report.stop", &texts.do_not_send, normal, true, BugReport::stop)).into_iter()
                    .chain(waits.then(|| button("bug_report.try", &texts.try_now, normal, true, |report, tx, _| report.try_now(tx))))
                    .chain([stop(CANCEL, &texts.close, main).default_button()]).collect()
            }
            Step::Check(preview) => {
                let (saving, saved, sends) = (preview.saving.is_some(), preview.saved.is_some(), report.setup.outbox.is_some());
                let (app, label) = (self.app.clone(), if saving { &texts.saving } else if sends { &texts.save } else { &texts.save_report });
                let save = button_tx(s, t, SAVE, label.to_string(), if saved || sends { normal } else { main }, !saving, move |s: &mut S, tx: &mut Tx| ask_where(s, tx, app.clone(), get, get_mut));
                let back = button(BACK, &texts.back, normal, !saving, |report, tx, _| report.back(tx));
                let send = |kind| button(SEND, &texts.send, kind, !saving, BugReport::send);
                match (saved, sends) {
                    (true, true) => vec![back, save, send(normal), stop(CANCEL, &texts.close, main).default_button()],
                    (true, false) => vec![back, save, stop(CANCEL, &texts.close, main).default_button()],
                    (false, true) => vec![back, stop(CANCEL, &texts.cancel, normal), save, send(main).default_button()],
                    (false, false) => vec![back, stop(CANCEL, &texts.cancel, normal), save.default_button()],
                }
            }
        }
    }

    fn write(&self, window: f32, width: f32) -> El {
        let &Ui { s, t, icons, scale, get_mut, report, .. } = self;
        self.columns(Self::widths(width).1);
        let (texts, pastes, attaches) = (&self.app.bug_report, self.app.clone(), self.app.clone());
        // In a low window, a message takes the room of the other parts.
        let (low, message) = (window < 560.0, !report.problem.is_empty());
        let description = TextArea::new(ScrollKeys { container: DESCRIPTION.into(), content: "bug_report.description.content".into(), scrollbar: "bug_report.description.scrollbar".into() })
            .placeholder(texts.placeholder.to_string())
            .label(texts.description.to_string())
            .on_edit(move |s: &mut S| &mut get_mut(s).description)
            .on_change(move |s: &mut S, _, _| with(s, get_mut, |report| report.unsaved = true))
            .on_paste(move |s: &mut S, content, tx| get_mut(s).paste(content, tx, &pastes))
            // A tab in a description is of no use, and the user must get to the buttons.
            .on_key_preview(|_, k, tx| {
                let tab = k.key == Key::Tab && !k.mods.shift && !k.mods.ctrl && !k.mods.alt && !k.mods.cmd;
                if tab { tx.focus_next_in(BUG_REPORT, true) }
                tab
            });
        let attach = button_tx(s, t, ATTACH, texts.attach_files.to_string(), ButtonKind::Outlined, true, move |_: &mut S, tx: &mut Tx| {
            let app = attaches.clone();
            tx.open_files(FileDialogOptions { title: app.bug_report.attach_title.to_string(), ..FileDialogOptions::default() }, move |s: &mut S, answer, tx| with(s, get_mut, |report| match answer {
                Ok(Some(files)) => report.attach_files(&files, tx, &app),
                Ok(None) => {}
                Err(error) => report.fail(Problem::NotChosen(error.to_string()), tx, &app),
            }));
        });
        // Next to the buttons, it has many short lines in a narrow window.
        let hint = !(low && message && width < 460.0);
        let hint = hint.then(|| self.info(if ruwel::shared_popup::connected::<S>() { &texts.drop_hint } else { &texts.paste_hint }).grow(1.0).min_w(0.0));
        let attachments = (!report.attachments.is_empty()).then(|| {
            let list = col().w_full().pr(scrollbar_content_safe_padding(&t.scrollbar.system_style(self.cx))).children(report.attachments.iter().map(|attachment| self.attachment(attachment)));
            let most = match (low, message) { (true, true) => 1.0, (true, false) => 2.0, _ => 4.0 } * ATTACHMENT_HEIGHT;
            self.scroll("bug_report.attachments", list).w_full().h((report.attachments.len() as f32 * ATTACHMENT_HEIGHT).min(most)).role("list").label(texts.attachments.to_string())
        });
        let app_data = (!report.names.is_empty()).then(|| col().key("bug_report.data").w_full().gap(4.0).items_start()
            .child(checkbox(s, t, icons, scale, "bug_report.app_data", fill(&texts.app_data, &[("app", &report.setup.app)]), report.with_app_data, true, move |s: &mut S| with(s, get_mut, |report| report.with_app_data = !report.with_app_data)))
            .child(self.info(&fill(&texts.app_data_files, &[("files", &LocaleFormats::new(&self.app.language).list(&report.names))]))));
        col().key("bug_report.write").w_full().gap(12.0).children(self.problem(if low { 1 } else { REASONS }))
            .child(col().key("bug_report.text").w_full().gap(6.0)
                .child(self.line(&texts.description).a11y_hidden())
                .child(description.view(s, self.cx, t, &report.description).w_full().h(if low && message { 52.0 } else { (window - 440.0).clamp(72.0, 160.0) })))
            .child(col().key("bug_report.attached").w_full().gap(8.0)
                .child(row().w_full().gap(8.0).center_y().child(attach).child(self.screenshot_button()).children(hint))
                .children(attachments))
            .children(app_data)
            .child(self.info(if report.setup.outbox.is_some() { &texts.nothing_is_sent_yet } else { &texts.nothing_is_sent }).key("bug_report.note"))
    }

    fn attachment(&self, attachment: &Attachment) -> El {
        let (get_mut, id, app) = (self.get_mut, attachment.id, self.app.clone());
        let bytes = size(&self.app, attachment.bytes);
        let remove = IconButton::new(remove_key(id), fill(&self.app.bug_report.remove, &[("file", &attachment.name)])).icon(AllIconsKeys::General::Close)
            .on_click_tx(move |s: &mut S, tx| with(s, get_mut, |report| report.remove(id, tx, &app)));
        row().key(format!("{BUG_REPORT}.attachment{id}")).role("listitem").label(format!("{}, {bytes}", attachment.name)).w_full().h(ATTACHMENT_HEIGHT).gap(8.0).center_y()
            .child(self.line(&attachment.name).truncate().shrink().min_w(0.0))
            .child(self.line(&bytes).color(self.t.global_colors.text.info).grow(1.0))
            .child(remove.view(self.s, self.t, self.icons, self.scale))
    }

    /// What covers the dialog while files are over it.
    fn drop_target(&self) -> El {
        let (colors, metrics) = (&self.t.popup_container.colors, &self.t.popup_container.metrics);
        el().key("bug_report.drop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).raise().center().fill(colors.background).radius(metrics.corner_size.resolve(WIDTH, 0.0))
            .border(self.t.global_metrics.outline_width, self.t.global_colors.outlines.focused)
            .child(text(self.app.bug_report.drop.to_string()).font(self.t.typography.h3_text_style.to_rune()).color(self.t.content_color))
    }

    /// The width of the list of files in the preview, and the one of the contents. In a narrow dialog, the contents are
    /// under the list.
    fn widths(width: f32) -> (f32, f32) { if width < NARROW { (width, width) } else { (FILES_WIDTH, width - FILES_WIDTH - SPACE) } }

    /// How many characters fit in a row of contents that are this wide.
    fn columns(&self, width: f32) -> usize {
        let style = self.t.editor_text_style.to_rune();
        // JetBrains Mono, like most fonts for code, has characters 0.6 em wide.
        let columns = ((width - 2.0 * SPACE - scrollbar_content_safe_padding(&self.t.scrollbar.system_style(self.cx))) / (style.size * 0.6)).floor() as usize;
        self.report.columns.set(columns.max(10));
        columns.max(10)
    }

    fn check(&self, preview: &Preview, window: f32, width: f32) -> El {
        let (get_mut, texts) = (self.get_mut, &self.app.bug_report);
        let (files, contents) = Self::widths(width);
        let height = (window - 240.0).clamp(200.0, 400.0);
        let narrow = width < NARROW;
        let files_height = if narrow { (preview.shown.len() as f32 * self.t.global_metrics.row_height + SPACE).min(height * 0.4) } else { height };
        let contents_height = if narrow { height - files_height - SPACE } else { height };
        let boxes = if narrow { col() } else { row() };
        let saved = preview.saved.as_ref().map(|path| {
            let (shown, app) = (path.clone(), self.app.clone());
            let show = [BannerLink::new_tx("bug_report.show", show_file(&self.app), move |s: &mut S, tx: &mut Tx| {
                if let Err(error) = tx.reveal_path(&shown) { with(s, get_mut, |report| report.fail(Problem::NotShown(error.to_string()), tx, &app)) }
            })];
            inline_banner(self.s, self.t, self.icons, self.scale, BannerKind::Success, None, fill(&texts.saved_in, &[("path", &path.display().to_string())]), &show, None, &[]).key("bug_report.saved").w_full()
        });
        let note = match &self.report.setup.outbox {
            Some(_) if preview.stopped => Some(texts.stopped.to_string()),
            _ if saved.is_some() => None,
            Some(outbox) => Some(fill(&texts.goes_to, &[("host", outbox.host())])),
            None => Some(texts.goes_in_zip.to_string()),
        }.map(|note| self.info(&note).key("bug_report.note"));
        col().key("bug_report.check").w_full().gap(12.0)
            .child(boxes.key("bug_report.preview").w_full().gap(SPACE).child(self.files(preview, files).h(files_height)).child(self.contents(preview, contents, contents_height).h(contents_height)))
            .children(self.problem(REASONS)).children(saved).children(note)
    }

    /// A box with a border that shows the focus.
    fn boxed(&self, content: El, width: f32, focused: bool) -> El {
        let (colors, outline) = (&self.t.global_colors, self.t.global_metrics.outline_width);
        let boxed = content.w(width).border(BORDER, if focused { colors.borders.focused } else { colors.borders.normal });
        if focused { boxed.outline(outline, -outline / 2.0, colors.outlines.focused) } else { boxed }
    }

    /// For [`Self::boxed`]: what scrolls ends at the border, and doesn't cover it.
    fn scroll_in_border(&self, key: &str, content: El) -> El {
        col().w_full().h_full().py(BORDER).child(self.scroll(key, content).w_full().grow(1.0).min_h(0.0))
    }

    fn files(&self, preview: &Preview, width: f32) -> El {
        let get_mut = self.get_mut;
        let list = col().w_full().py(SPACE / 2.0 - BORDER).children((0..preview.shown.len()).map(|i| self.file(preview, i)));
        let list = col().key(FILES).role("listbox").label(self.app.bug_report.files.to_string()).focusable(true).no_focus_ring()
            .chain_on_focus_change(move |s: &mut S, focused, tx| { tx.instant(); on_preview(s, get_mut, |preview| preview.list_focused = focused) })
            .on_key(move |s: &mut S, k, tx| {
                let mut handled = false;
                with(s, get_mut, |report| {
                    let Step::Check(Preview { selected, .. }) = &report.step else { return };
                    let to = match k.key { Key::Up => selected.saturating_sub(1), Key::Down => selected + 1, Key::Home | Key::PageUp => 0, Key::End | Key::PageDown => usize::MAX, _ => return };
                    report.select(to, tx);
                    handled = true;
                });
                handled
            })
            .child(self.scroll_in_border(FILES, list));
        self.boxed(list, width, preview.list_focused)
    }

    fn file(&self, preview: &Preview, i: usize) -> El {
        let (t, get_mut, entry) = (self.t, self.get_mut, &preview.report.entries()[i]);
        // The colours of a tree, because a list's selection without the focus has the colour of the dialog in the dark theme.
        let (colors, metrics, selected, height) = (&t.lazy_tree.colors, &t.simple_list_item.metrics, i == preview.selected, t.global_metrics.row_height);
        let normal = colors.content_for(selected, preview.list_focused).unwrap_or(t.content_color);
        let bytes = size(&self.app, entry.bytes().len() as u64);
        let mut line = row().w_full().h_full().center_y().gap(8.0).pl(metrics.inner_padding.start).pr(metrics.inner_padding.end)
            .child(self.line(entry.name()).color(normal).truncate().grow(1.0).min_w(0.0))
            .child(self.line(&bytes).color(if selected { normal } else { t.global_colors.text.info }));
        if let Some(fill) = colors.background_for(selected, preview.list_focused) {
            let inner = height - metrics.outer_padding.top - metrics.outer_padding.bottom;
            line = line.fill(fill).radius(metrics.selection_background_corner_size.resolve(inner, inner));
        }
        let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().on_drag(move |s: &mut S, d, tx| {
            interaction::note_press(s, d.phase);
            if d.phase != Phase::Down { return }
            tx.focus(FILES, false);
            with(s, get_mut, |report| report.select(i, tx));
        });
        let file = row().key(file_key(i)).role("option").label(format!("{}, {bytes}", entry.name())).a11y_selected(selected).w_full().h(height)
            .pl(metrics.outer_padding.start).pr(metrics.outer_padding.end).pt(metrics.outer_padding.top).pb(metrics.outer_padding.bottom)
            .child(line).child(press);
        // The list keeps the focus, but a screen reader reads the file.
        if selected && preview.list_focused { file.a11y_focused() } else { file }
    }

    fn contents(&self, preview: &Preview, width: f32, height: f32) -> El {
        let (get_mut, entry, texts) = (self.get_mut, &preview.report.entries()[preview.selected], &self.app.bug_report);
        let note = |note: String| col().w_full().h_full().padding(SPACE).child(self.info(&note));
        let key = format!("{CONTENTS}{}.{}", preview.id, preview.selected);
        let row_height = self.t.editor_text_style.line_height.ceil();
        let shown = match (&preview.shown[preview.selected], &preview.image) {
            (Shown::Text(_), _) => self.scroll_in_border(&key, self.text(preview, width)),
            (Shown::Image(_), Some((image, _))) => match (image.error(), image.size()) {
                (Some(error), _) => note(fill(&self.app.bug_report_errors.image_not_shown, &[("why", &error.to_string())])),
                (None, None) => note(texts.reading_image.to_string()),
                (None, Some([w, h])) => {
                    let ([w, h], [most_w, most_h]) = ([w, h].map(|side| side as f32 / self.scale), [width, height].map(|side| side - 2.0 * SPACE));
                    let fit = (most_w / w).min(most_h / h).min(1.0);
                    col().w_full().h_full().center().child(el().key("bug_report.image").size(w * fit, h * fit).pixels(image.pixels()).role("image").label(entry.name().to_owned()))
                }
            },
            _ => note(fill(&texts.not_shown, &[("size", &size(&self.app, entry.bytes().len() as u64))])),
        };
        let contents = el().key(CONTENTS).role("group").label(fill(&texts.contents, &[("file", entry.name())])).focusable(true).no_focus_ring()
            .chain_on_focus_change(move |s: &mut S, focused, tx| { tx.instant(); on_preview(s, get_mut, |preview| preview.contents_focused = focused) })
            .on_key(move |s: &mut S, k: &KeyEvent, tx| {
                let page = ((height / row_height).floor() - 1.0).max(1.0) * row_height;
                let at = s.scrolls().offset(format!("{key}.view"));
                let to = match k.key { Key::Up => at - row_height, Key::Down => at + row_height, Key::PageUp => at - page, Key::PageDown => at + page, Key::Home => 0.0, Key::End => f32::MAX, _ => return false };
                tx.scroll_to_y(content_key(&key), to);
                true
            })
            .child(shown);
        self.boxed(contents, width, preview.contents_focused)
    }

    /// A text as rows, of which only the ones in view are made: the logs can have 10 MB.
    fn text(&self, preview: &Preview, width: f32) -> El {
        let (get, columns) = (self.get, self.columns(width));
        let (style, color, height) = (self.t.editor_text_style.to_rune(), self.t.content_color, self.t.editor_text_style.line_height.ceil());
        let selected = preview.selected;
        let Shown::Text(kept) = &preview.shown[selected] else { return el() };
        // The window has another size now.
        if kept.borrow().0 != columns { *kept.borrow_mut() = (columns, Arc::new(rows(preview.report.entries()[selected].text().unwrap_or_default(), columns))) }
        let starts = kept.borrow().1.clone();
        let lines = col().w_full().growth(GrowthSpec::default())
            .virtual_rows_key_with(starts.len(), height, |_: &S, i, key| key(&i.to_string()), move |s: &S, i| {
                let Step::Check(preview) = &get(s).step else { return el() };
                let line = preview.report.entries().get(selected).map(|entry| row_text(entry.bytes(), &starts, i));
                row().w_full().h(height).center_y().child(text(line.unwrap_or_default()).font(style).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(color))
            })
            .virtual_rows_version((preview.id, selected, columns)).virtual_overscan(0.5, 0.25);
        col().w_full().px(SPACE).py(SPACE - BORDER).child(lines)
    }
}

fn content_key(key: &str) -> String { format!("{key}.content") }

fn on_preview<S>(s: &mut S, get_mut: impl GetMut<S>, change: impl FnOnce(&mut Preview)) { with(s, get_mut, |report| if let Step::Check(preview) = &mut report.step { change(preview) }) }

/// The space around the contents of a file, and between other small parts.
const SPACE: f32 = 8.0;
/// The border of the list of files and of the contents.
const BORDER: f32 = 1.0;
const ATTACHMENT_HEIGHT: f32 = 28.0;
const FILES_WIDTH: f32 = 220.0;
const NARROW: f32 = 480.0;

fn show_file(app: &AppTexts) -> String {
    let texts = &app.bug_report;
    if cfg!(target_os = "macos") { &texts.show_in_finder } else if cfg!(target_os = "windows") { &texts.show_in_explorer } else { &texts.show_in_folder }.to_string()
}
