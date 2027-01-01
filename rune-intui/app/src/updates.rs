//! Tells the user about a new version: a banner after a check that the app did on its own, and a dialog with the release notes. With an
//! [`Install`], the dialog also installs it.
//! See `docs/updates.md`.
use rune::{Cx, El, Key, KeyEvent, LiveRegion, Tx, Waker, col, row, task::{Reply, spawn_reply}};
mod install;
#[cfg(feature = "self-update")]
pub mod self_update;
pub use install::{Failure, Install, Step};
use ruwel::{
    ButtonKind, HasIx, HasScrolls, Icons, Label, MarkdownDocument, ScrollKeys, Theme,
    banner::{BannerIcon, BannerKind, BannerLink, default_banner},
    button::button_tx,
    dialog::{self, BUTTON_GAP, DialogSpec, PADDING, dialog_view},
    icons::AllIconsKeys,
    horizontal_progress_bar, indeterminate_horizontal_progress_bar, markdown,
    scrollable_container::{scrollbar_content_safe_padding, vertically_scrollable_container},
    theme::{AppTexts, TextStyle},
    wrapping::wrapping_text,
};
use crate::texts::{fill, number};
use ruwel_update::{CheckError, Checker, FeedError, Release, Version};
use std::{sync::Arc, time::{Duration, Instant}};

/// The key of the dialog. The other parts have keys that start with it.
pub const UPDATES: &str = "updates";
pub const DOWNLOAD: &str = "updates.download";
/// Installs the version, in place of [`DOWNLOAD`].
pub const INSTALL: &str = "updates.install";
/// Stops the installation.
pub const CANCEL: &str = "updates.cancel";
/// Closes the dialog while the installation goes on.
pub const HIDE: &str = "updates.hide";
pub const RESTART: &str = "updates.restart";
pub const LATER: &str = "updates.later";
pub const SKIP: &str = "updates.skip";
/// Closes the dialog when it has no new version.
pub const CLOSE: &str = "updates.close";
/// Tries again after a check that failed.
pub const RETRY: &str = "updates.retry";
/// The release notes.
pub const NOTES: &str = "updates.notes";
pub const BANNER: &str = "updates.banner";
pub const WHATS_NEW: &str = "updates.banner.notes";
pub const BANNER_SKIP: &str = "updates.banner.skip";
pub const BANNER_RESTART: &str = "updates.banner.restart";
pub const BANNER_DETAILS: &str = "updates.banner.details";
pub const BANNER_CLOSE: &str = "updates.banner.close";

const WIDTH: f32 = 520.0;
/// Then the notes scroll.
const NOTES_HEIGHT: f32 = 300.0;
const SPACE: f32 = 12.0;
/// How far an arrow key scrolls.
const LINE: f32 = 40.0;
/// How often the app looks at the clock. A check that failed runs again after it.
const LOOK: Duration = Duration::from_secs(60 * 60);

/// What a check gives. `None` if it was too early for one, and whether the user skipped the newest version.
type Answer = Option<(Result<Vec<Release>, CheckError>, bool)>;

/// Why there is no answer.
enum NoAnswer { Check(CheckError), System(String) }
impl NoAnswer {
    fn text(&self, app: &AppTexts) -> String {
        let texts = &app.update_errors;
        match self {
            Self::System(why) => why.clone(),
            Self::Check(CheckError::Unreachable(why)) => fill(&texts.no_answer, &[("why", why)]),
            Self::Check(CheckError::Feed(FeedError::NotAFeed)) => texts.not_a_list.to_string(),
            Self::Check(CheckError::Feed(FeedError::BadSignature)) => texts.wrong_signature.to_string(),
            Self::Check(CheckError::Feed(FeedError::Wrong(what))) => fill(&texts.wrong_list, &[("why", what)]),
            Self::Check(CheckError::Feed(FeedError::BadKey)) => texts.wrong_key.to_string(),
            Self::Check(CheckError::OtherApp(id)) => fill(&texts.other_app, &[("id", id)]),
            Self::Check(CheckError::Older { seen, got }) => fill(&texts.older_list, &[("seen", &seen.to_string()), ("got", &got.to_string())]),
            Self::Check(CheckError::Different(number)) => fill(&texts.two_lists, &[("number", &number.to_string())]),
            Self::Check(CheckError::Expired) => texts.expired.to_string(),
        }
    }
}

/// A page that did not open, and the error of the system. `None` if its address is not safe.
struct NotOpened { url: String, why: Option<String> }
impl NotOpened {
    fn text(&self, app: &AppTexts) -> String {
        let texts = &app.update_errors;
        fill(&texts.page_not_opened, &[("url", &self.url), ("why", self.why.as_deref().unwrap_or(&texts.not_https))])
    }
}

enum View { Checking, Current, Failed(NoAnswer), New(Vec<(Release, MarkdownDocument)>), Installing }

/// The state of the dialog and the banner. The app calls [`Self::poll`].
pub struct Updates {
    app: String,
    checker: Arc<Checker>,
    wake: Option<Waker>,
    every: Option<Duration>,
    next: Option<Instant>,
    running: Option<Reply<Answer>>,
    view: Option<View>,
    /// What the banner tells about, the newest first.
    banner: Vec<Release>,
    /// The user doesn't want to hear about it until the next start.
    later: Option<Version>,
    problem: Option<NotOpened>,
    notes_focused: bool,
    /// The handler of a link in the notes can't open it itself.
    link: Option<String>,
    installer: Option<Box<dyn Install>>,
    /// What the installer got.
    installing: Option<Release>,
    /// The user closed the banner about this step.
    seen: Option<Step>,
}

impl Updates {
    /// `app` is the name that the user sees.
    pub fn new(app: impl Into<String>, checker: Checker) -> Self {
        Self {
            app: app.into(), checker: Arc::new(checker), wake: None, every: None, next: None, running: None, view: None, banner: Vec::new(), later: None,
            problem: None, notes_focused: false, link: None, installer: None, installing: None, seen: None,
        }
    }

    /// Also checks without a question from the user, at the start and then this often. The time counts from the last good check, also
    /// one of an earlier start.
    pub fn every(mut self, every: Duration) -> Self { self.every = Some(every); self.next = Some(Instant::now()); self }

    /// The dialog also installs new versions, with this.
    pub fn with_installer(mut self, installer: impl Install + 'static) -> Self { self.set_installer(installer); self }
    pub fn set_installer(&mut self, installer: impl Install + 'static) {
        let mut installer = Box::new(installer);
        if let Some(wake) = &self.wake { installer.set_waker(wake.clone()) }
        self.installer = Some(installer);
        self.after_revert();
    }

    /// Wakes the window when a check is done.
    pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        let wake: Waker = Arc::new(wake);
        if let Some(installer) = &mut self.installer { installer.set_waker(wake.clone()) }
        self.wake = Some(wake);
    }

    /// What looks for new versions.
    pub fn checker(&self) -> &Arc<Checker> { &self.checker }
    /// Where the installation is.
    pub fn step(&self) -> Step { self.installer.as_ref().map_or(Step::Idle, |installer| installer.step()) }

    /// The versions that the banner tells about, the newest first. For an app that shows them in another way.
    pub fn available(&self) -> &[Release] { &self.banner }

    /// Starts a check when it is time, and takes what one found. Returns whether to build the view again. Call it from the poll of
    /// the app. `app` is `Theme::texts.app`, for what a screen reader says.
    pub fn poll(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let mut opened = self.link.take().is_some_and(|url| self.open(&url, tx, app)) | self.poll_installer(tx, app);
        let now = Instant::now();
        if self.next.is_some_and(|next| now >= next) && let Some(every) = self.every {
            let wait = every.min(LOOK).max(Duration::from_secs(1));
            self.next = Some(now + wait);
            // A little later, as a wake that comes too early would be the last one.
            tx.wake_after(wait + Duration::from_millis(100));
            // Without a thread, the next hour tries again.
            if self.running.is_none() { let _ = self.start(Some(every)); }
        }
        let done = self.running.as_mut().and_then(Reply::take);
        opened |= self.reconcile(tx, app);
        let Some(done) = done else { return opened };
        self.running = None;
        let asked = matches!(self.view, Some(View::Checking));
        let (result, skipped) = match done {
            Ok(None) => return opened,
            Ok(Some(answer)) => answer,
            Err(error) => {
                if asked { self.show(Err(NoAnswer::System(error.to_string())), tx, app) }
                return opened || asked;
            }
        };
        if asked {
            if let Ok(releases) = &result && !self.banner.is_empty() { self.banner.clone_from(releases) }
            self.show(result.map_err(NoAnswer::Check), tx, app);
            return true;
        }
        // Nobody asked, so an error is not worth a message.
        let Ok(releases) = result else { return opened };
        let releases = match releases.first() { Some(newest) if !skipped && self.later.as_ref() != Some(&newest.version) => releases, _ => Vec::new() };
        if releases == self.banner { return opened }
        self.banner = releases;
        if let Some(text) = self.news(app) { tx.announce(text, LiveRegion::Polite) }
        // What is below the banner must not slide over it, and take a click for its links.
        tx.instant();
        true
    }

    /// Compares what the user sees and what is installed with the last good check, also with one whose result nobody took: the user closed
    /// its dialog, or the app did it with [`Self::checker`]. Returns whether to build the view again.
    fn reconcile(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let Some(latest) = self.checker.latest() else { return false };
        let before = self.banner.len();
        self.banner.retain(|one| latest.iter().any(|new| same(one, new)));
        self.take_back(&latest, tx, app) | (self.banner.len() != before)
    }
    /// Forgets the versions that a check doesn't have any more, or that have another package now. Returns whether to build the view again.
    fn take_back(&mut self, releases: &[Release], tx: &mut Tx, app: &AppTexts) -> bool {
        let gone = |chosen: &Release| !releases.iter().any(|one| same(one, chosen));
        let stop = self.installing.as_ref().is_some_and(gone);
        let shown = match &self.view { Some(View::New(new)) => gone(&new[0].0), Some(View::Installing) => stop, _ => false };
        if stop {
            if self.busy() { self.cancel() }
            self.installing = None;
            tx.instant();
        }
        if shown { self.show(Ok(releases.to_vec()), tx, app) }
        stop || shown
    }
    /// After the last day of the feed, only a new check can say which versions are good. Returns whether that is so.
    fn outdated(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        if self.checker.is_current() { return false }
        // The user chose this version, so the check must offer it again.
        if self.installing.as_ref().is_some_and(|chosen| self.later.as_ref() == Some(&chosen.version)) { self.later = None }
        self.take_back(&[], tx, app);
        self.banner.clear();
        if self.view.is_some() { self.look(tx, app) } else { self.check_quietly() }
        true
    }

    /// Whether a check runs now.
    pub fn is_checking(&self) -> bool { self.running.is_some() }
    /// Checks now, but tells the user only about a new version, as [`Self::every`] does. For an app with its own times for it.
    pub fn check_quietly(&mut self) {
        // Without a thread, there is nothing to tell either.
        if self.running.is_none() { let _ = self.start(None); }
    }

    /// `every` is for a check that nobody asked for.
    fn start(&mut self, every: Option<Duration>) -> std::io::Result<()> {
        let checker = self.checker.clone();
        self.running = Some(spawn_reply("look for updates", self.wake.clone(), move || {
            if every.is_some_and(|every| !checker.due(every)) { return None }
            let result = checker.check();
            let skipped = result.as_ref().is_ok_and(|releases| releases.first().is_some_and(|newest| checker.is_skipped(&newest.version)));
            Some((result, skipped))
        })?);
        Ok(())
    }

    /// The user reads that a version did not work. They can still ask for it, but the banner must not offer it again at once.
    fn after_revert(&mut self) { if let Step::Reverted(version) = self.step() && let Ok(version) = Version::parse(&version) { self.not_now(&version) } }

    fn poll_installer(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let Some(installer) = &mut self.installer else { return false };
        let before = installer.step();
        if !installer.poll(tx) { return false }
        let step = installer.step();
        if std::mem::discriminant(&before) == std::mem::discriminant(&step) { return true }
        self.seen = None;
        self.after_revert();
        let open = matches!(self.view, Some(View::Installing));
        if step == Step::Idle && open { self.show(Ok(self.installing.clone().into_iter().collect()), tx, app); return true }
        // Each step has other buttons, and what is below the banner must not slide over it.
        tx.instant();
        match &step {
            Step::Preparing if open => tx.announce(self.progress(app, &step), LiveRegion::Polite),
            Step::Ready | Step::Failed(_) | Step::Reverted(_) => {
                if let Some(text) = if open { Some(self.progress(app, &step)) } else { self.news(app) } { tx.announce(text, LiveRegion::Polite) }
                // Not on "Restart": the user can be about to press Enter for the button that was there.
                if open { tx.focus_when_shown(if step == Step::Ready { HIDE } else { CLOSE }, false) }
            }
            _ => {}
        }
        true
    }

    /// The version that [`Self::install`] is about.
    fn offered(&self) -> Option<Release> {
        match &self.view {
            Some(View::New(new)) => Some(new[0].0.clone()),
            // "Try Again" is for the version that the dialog names, also if a check found a newer one meanwhile.
            Some(View::Installing) => self.installing.clone(),
            _ => self.banner.first().or(self.installing.as_ref()).cloned(),
        }
    }
    /// Installs the newest version that a check found, as the button "Update" does, and shows how far it is in the dialog if that is
    /// open. The last version again after an error or [`Self::cancel`]. For an app with a button of its own. `app` is `Theme::texts.app`.
    pub fn install(&mut self, tx: &mut Tx, app: &AppTexts) {
        if self.outdated(tx, app) { return }
        let release = self.offered();
        // The user has not seen what is there in its place.
        if self.reconcile(tx, app) && self.offered() != release { return }
        let (Some(release), Some(installer)) = (release, &mut self.installer) else { return };
        installer.start(&release);
        self.not_now(&release.version);
        self.installing = Some(release);
        (self.problem, self.seen) = (None, None);
        if self.view.is_none() { return }
        self.view = Some(View::Installing);
        let step = self.step();
        tx.announce(self.progress(app, &step), LiveRegion::Polite);
        tx.focus_when_shown(if matches!(step, Step::Failed(_)) { CLOSE } else { HIDE }, tx.by_keys());
        tx.instant();
    }
    /// Stops the installation, as the button "Cancel" does.
    pub fn cancel(&mut self) { if let Some(installer) = &mut self.installer { installer.cancel() } }
    /// Starts the version that is [`Step::Ready`], as the button "Restart" does. `app` is `Theme::texts.app`.
    pub fn restart(&mut self, tx: &mut Tx, app: &AppTexts) {
        let chosen = self.installing.clone();
        if self.outdated(tx, app) || self.reconcile(tx, app) && self.installing != chosen { return }
        if let Some(installer) = &mut self.installer { installer.restart(tx) }
    }
    fn can_install(&self, release: &Release) -> bool { self.installer.as_ref().is_some_and(|installer| installer.can_install(release)) }
    /// Whether the dialog tells about the installation, and not about a check.
    fn busy(&self) -> bool { self.installing.is_some() && !matches!(self.step(), Step::Idle | Step::Reverted(_)) }

    /// What the dialog says about a step.
    fn progress(&self, app: &AppTexts, step: &Step) -> String {
        let (texts, version) = (&app.updates, self.installing.as_ref().map(|release| release.version.to_string()).unwrap_or_default());
        let says = |text: &str| fill(text, &[("app", &self.app), ("version", &version)]);
        match step {
            Step::Idle | Step::Downloading { .. } => says(&texts.downloading),
            Step::Preparing => says(&texts.preparing),
            Step::Ready => says(&texts.ready),
            Step::Restarting => says(&texts.restarting),
            Step::Failed(why) => fill(&texts.not_updated, &[("app", &self.app), ("version", &version), ("why", &why.text(app))]),
            Step::Reverted(version) => fill(&texts.reverted, &[("version", version), ("running", &self.checker.running().to_string())]),
        }
    }

    fn look(&mut self, tx: &mut Tx, app: &AppTexts) {
        self.view = Some(View::Checking);
        self.problem = None;
        match self.start(None) {
            Ok(()) => { tx.announce(app.updates.looking.to_string(), LiveRegion::Polite); tx.focus_when_shown(CLOSE, tx.by_keys()) }
            Err(error) => self.show(Err(NoAnswer::System(error.to_string())), tx, app),
        }
    }

    fn show(&mut self, result: Result<Vec<Release>, NoAnswer>, tx: &mut Tx, app: &AppTexts) {
        let view = View::new(result);
        tx.announce(self.says(app, &view), LiveRegion::Polite);
        // The buttons are others now, and the one with the focus can be gone.
        tx.focus_when_shown(match &view { View::New(new) if self.can_install(&new[0].0) => INSTALL, View::New(_) => DOWNLOAD, _ => CLOSE }, false);
        tx.instant();
        self.view = Some(view);
    }

    fn says(&self, app: &AppTexts, view: &View) -> String {
        let (texts, running) = (&app.updates, self.checker.running().to_string());
        match view {
            View::Checking => texts.looking.to_string(),
            View::Current => fill(&texts.newest, &[("app", &self.app), ("running", &running)]),
            View::Failed(why) => fill(&texts.not_checked, &[("app", &self.app), ("why", &why.text(app))]),
            View::Installing => self.progress(app, &self.step()),
            View::New(new) => fill(&texts.available, &[("app", &self.app), ("version", &new[0].0.version.to_string()), ("running", &running)]),
        }
    }
    /// The text of the banner. Short and without the name of the app, as a banner has one line.
    fn news(&self, app: &AppTexts) -> Option<String> {
        let (texts, step) = (&app.updates, self.step());
        let about = |text: &str, version: &Version| fill(text, &[("version", &version.to_string())]);
        match step {
            _ if self.seen.as_ref() == Some(&step) => {}
            Step::Ready => return Some(about(&texts.banner_ready, &self.installing.as_ref()?.version)),
            Step::Reverted(_) => return Some(self.progress(app, &step)),
            Step::Failed(_) => return Some(about(&texts.banner_not_updated, &self.installing.as_ref()?.version)),
            _ => {}
        }
        self.banner.first().map(|newest| about(&texts.banner_available, &newest.version))
    }

    /// Returns whether there is something new to show.
    fn open(&mut self, url: &str, tx: &mut Tx, app: &AppTexts) -> bool {
        // The notes can name each address, but one that is no web page can start a program.
        let result = if url.starts_with("https://") { tx.open_url(url).map_err(|error| Some(error.to_string())) } else { Err(None) };
        self.problem = result.err().map(|why| NotOpened { url: url.to_owned(), why });
        if let Some(problem) = &self.problem { tx.announce(problem.text(app), LiveRegion::Assertive) }
        self.problem.is_some()
    }

    fn skip(&mut self, version: &Version) {
        // If the app can't remember it, it is still true until the next start.
        let _ = self.checker.skip(version);
        self.not_now(version);
    }
    fn not_now(&mut self, version: &Version) { self.later = Some(version.clone()); self.banner.clear(); }
}

/// Whether it is the same version with the same packages.
fn same(one: &Release, other: &Release) -> bool { one.version == other.version && one.packages == other.packages }

/// For the buttons "Restart".
fn restart<S: HasIx>(s: &mut S, tx: &mut Tx, app: &AppTexts, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    let open = updates.view.is_some();
    if !updates.checker.is_current() {
        // It can't restart before a new check, so the dialog shows that.
        updates.view.get_or_insert(View::Installing);
        updates.outdated(tx, app);
        if !open { dialog::opened(s, UPDATES) }
        return;
    }
    // The dialog closes first: the app can have a question of its own before it quits.
    if open { close(s, tx, &get_mut) }
    get_mut(s).restart(tx, app);
}

impl View {
    fn new(result: Result<Vec<Release>, NoAnswer>) -> Self {
        match result {
            Err(why) => Self::Failed(why),
            Ok(releases) if releases.is_empty() => Self::Current,
            Ok(releases) => Self::New(releases.into_iter().map(|release| { let notes = MarkdownDocument::parse(&release.notes); (release, notes) }).collect()),
        }
    }
}

/// Opens the dialog and starts a check, from the handler of a menu item or a button. `app` is `Theme::texts.app`, for what a
/// screen reader says.
pub fn check<S: HasIx>(s: &mut S, tx: &mut Tx, app: &AppTexts, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    let open = updates.view.is_some();
    // After an error, a new check can find a version that works.
    if updates.busy() && !matches!(updates.step(), Step::Failed(_)) {
        updates.view = Some(View::Installing);
        // The developer can have taken the version back.
        updates.check_quietly();
    } else { updates.look(tx, app) }
    if !open { dialog::opened(s, UPDATES) }
}

/// Opens the dialog with a result that the app has already. A version that is not in the last good check of [`Updates::checker`] goes away.
pub fn open<S: HasIx>(s: &mut S, result: Result<Vec<Release>, CheckError>, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    updates.problem = None;
    let was_open = updates.view.replace(View::new(result.map_err(NoAnswer::Check))).is_some();
    if !was_open { dialog::opened(s, UPDATES) }
}

fn close<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    if matches!(updates.view.take(), Some(View::Checking)) { updates.running = None }
    (updates.problem, updates.notes_focused) = (None, false);
    dialog::closed(s, tx);
}

/// Says that there is a new version, after a check that nobody asked for, or how its installation ended, or `None`. For the top of the
/// window.
pub fn updates_banner<S: HasIx + 'static>(
    s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &Updates, get_mut: impl Fn(&mut S) -> &mut Updates + Copy + 'static,
) -> Option<El> {
    let updates = get(s);
    // The dialog says the same.
    if matches!(updates.view, Some(View::Installing)) { return None }
    let text = updates.news(&t.texts.app)?;
    let (texts, app) = (&t.texts.app.updates, t.texts.app.clone());
    let step = updates.step();
    let of_step = matches!(step, Step::Ready | Step::Failed(_) | Step::Reverted(_)) && updates.seen.as_ref() != Some(&step);
    let (kind, links) = match &step {
        Step::Ready if of_step => (BannerKind::Information, vec![BannerLink::new_tx(BANNER_RESTART, texts.restart.clone(), move |s: &mut S, tx: &mut Tx| restart(s, tx, &app, get_mut))]),
        Step::Failed(_) if of_step => (BannerKind::Error, vec![BannerLink::new(BANNER_DETAILS, texts.banner_details.clone(), move |s: &mut S| {
            get_mut(s).view = Some(View::Installing);
            dialog::opened(s, UPDATES);
        })]),
        Step::Reverted(_) if of_step => (BannerKind::Warning, vec![]),
        _ => (BannerKind::Information, vec![
            BannerLink::new(WHATS_NEW, if updates.banner.first().is_some_and(|newest| updates.can_install(newest)) { &texts.banner_update } else { &texts.banner_whats_new }.clone(), move |s: &mut S| { let new = get_mut(s).banner.clone(); open(s, Ok(new), get_mut) }),
            BannerLink::new_tx(BANNER_SKIP, texts.skip.clone(), move |s: &mut S, tx: &mut Tx| {
                let updates = get_mut(s);
                if let Some(newest) = updates.banner.first().map(|release| release.version.clone()) { updates.skip(&newest) }
                tx.instant();
            }),
        ]),
    };
    let dismiss = [BannerIcon::new(BANNER_CLOSE, texts.dismiss.clone(), AllIconsKeys::General::Close, move |s: &mut S| {
        let updates = get_mut(s);
        if of_step { updates.seen = Some(updates.step()) }
        else if let Some(newest) = updates.banner.first().map(|release| release.version.clone()) { updates.not_now(&newest) }
    })];
    Some(default_banner(s, t, icons, scale, kind, text, &links, None, &dismiss).key(BANNER).w_full())
}

/// The dialog, for the root of the window, or `None` while it is closed.
pub fn updates_dialog<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &Updates + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Updates + Copy + 'static,
) -> Option<El> {
    get(s).view.as_ref()?;
    // Escape is as the button that changes nothing.
    let leave = move |s: &mut S, tx: &mut Tx| {
        let updates = get_mut(s);
        match &updates.view {
            Some(View::New(new)) => { let version = new[0].0.version.clone(); updates.not_now(&version) }
            // The user has read it. The one that is ready stays in the banner, as nothing else reminds of it.
            Some(View::Installing) if matches!(updates.step(), Step::Failed(_)) => updates.seen = Some(updates.step()),
            _ => {}
        }
        close(s, tx, get_mut);
    };
    let (for_body, for_buttons) = (t.clone(), t.clone());
    let body = move |s: &S, cx: &Cx<S>| {
        let (t, scale, updates) = (&for_body, cx.env().scale, get(s));
        // It can be closed already: Rune's own host builds this after the window's view.
        let Some(view) = &updates.view else { return col() };
        let line = |text: String, color| wrapping_text(&t.default_text_style, scale, text).color(color);
        let head = match view {
            View::New(_) => wrapping_text(&TextStyle { font_weight: 700.0, ..t.default_text_style }, scale, updates.says(&t.texts.app, view)).color(t.content_color),
            _ => line(updates.says(&t.texts.app, view), t.content_color),
        };
        col().w_full().gap(SPACE).items_start().child(head.key("updates.text"))
            .children(matches!(view, View::Checking).then(|| indeterminate_horizontal_progress_bar(t, WIDTH - 2.0 * PADDING, scale)))
            .children(matches!(view, View::Installing).then(|| bar(t, scale, &updates.step())).flatten())
            .children(if let View::New(new) = view { Some(notes(s, cx, t, updates, new, get_mut)) } else { None })
            .children(updates.problem.as_ref().map(|problem| line(problem.text(&t.texts.app), t.global_colors.text.error).key("updates.problem")))
    };
    let buttons = move |s: &S, _: &Cx<S>| {
        let (t, updates) = (&for_buttons, get(s));
        let Some(view) = &updates.view else { return Vec::new() };
        let (texts, app) = (&t.texts.app.updates, t.texts.app.clone());
        let button = |key: &'static str, label: &Label, kind, run: fn(&mut Updates, &mut Tx, &AppTexts) -> bool| {
            let app = app.clone();
            button_tx(s, t, key, label.clone(), kind, true, move |s: &mut S, tx: &mut Tx| if run(get_mut(s), tx, &app) { close(s, tx, get_mut) })
        };
        vec![match view {
            View::New(new) => row().w_full().gap(BUTTON_GAP)
                .child(button(SKIP, &texts.skip, ButtonKind::Outlined, |updates, _, _| { if let Some(version) = updates.newest() { updates.skip(&version) } true }))
                .child(row().grow(1.0))
                .child(button_tx(s, t, LATER, texts.not_now.clone(), ButtonKind::Outlined, true, leave))
                .child(if updates.can_install(&new[0].0) { button(INSTALL, &texts.update, ButtonKind::Default, |updates, tx, app| { updates.install(tx, app); false }).autofocus().default_button() }
                    else { button(DOWNLOAD, &texts.open_page, ButtonKind::Default, |updates, tx, app| {
                    let Some(View::New(new)) = &updates.view else { return true };
                    let (page, version) = (new[0].0.page.clone(), new[0].0.version.clone());
                    if updates.open(&page, tx, app) { return false }
                    updates.not_now(&version);
                    true
                }).autofocus().default_button() }),
            View::Installing => match updates.step() {
                Step::Ready => row().gap(BUTTON_GAP)
                    .child(button_tx(s, t, RESTART, texts.restart.clone(), ButtonKind::Outlined, true, { let app = app.clone(); move |s: &mut S, tx: &mut Tx| restart(s, tx, &app, get_mut) }))
                    // In the place of "Continue in Background", which does the same.
                    .child(button_tx(s, t, HIDE, texts.later.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
                Step::Failed(_) => row().w_full().gap(BUTTON_GAP)
                    .child(button(DOWNLOAD, &texts.open_page, ButtonKind::Outlined, |updates, tx, app| {
                        let page = updates.installing.as_ref().map(|release| release.page.clone());
                        if page.is_some_and(|page| updates.open(&page, tx, app)) { return false }
                        updates.seen = Some(updates.step());
                        true
                    }))
                    .child(row().grow(1.0))
                    .child(button(RETRY, &texts.try_again, ButtonKind::Outlined, |updates, tx, app| { updates.install(tx, app); false }))
                    .child(button_tx(s, t, CLOSE, texts.close.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
                Step::Idle | Step::Restarting | Step::Reverted(_) => row().child(button_tx(s, t, CLOSE, texts.close.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
                Step::Downloading { .. } | Step::Preparing => row().gap(BUTTON_GAP)
                    .child(button(CANCEL, &texts.cancel, ButtonKind::Outlined, |updates, _, _| {
                        updates.cancel();
                        true
                    }))
                    .child(button_tx(s, t, HIDE, texts.in_background.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
            },
            View::Failed(_) => row().gap(BUTTON_GAP)
                .child(button(RETRY, &texts.try_again, ButtonKind::Outlined, |updates, tx, app| { updates.look(tx, app); false }))
                .child(button_tx(s, t, CLOSE, texts.close.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
            View::Checking => row().child(button_tx(s, t, CLOSE, texts.cancel.clone(), ButtonKind::Outlined, true, leave).autofocus()),
            View::Current => row().child(button_tx(s, t, CLOSE, texts.close.clone(), ButtonKind::Default, true, leave).autofocus().default_button()),
        }]
    };
    Some(dialog_view(s, cx, t, DialogSpec::new(UPDATES, t.texts.app.updates.title.clone(), WIDTH), leave, body, buttons))
}

/// As the system does it: 1 MB is a million bytes.
fn megabytes(app: &AppTexts, done: u64, total: u64) -> String {
    let size = |bytes: u64| number(app, bytes as f64 / 1e6, 1);
    fill(&app.updates.downloaded, &[("done", &size(done)), ("total", &size(total))])
}

/// How far the installation is.
fn bar(t: &Theme, scale: f32, step: &Step) -> Option<El> {
    let width = WIDTH - 2.0 * PADDING;
    Some(match step {
        Step::Downloading { done, total } if *total > 0 => col().w_full().gap(SPACE / 2.0).items_start()
            .child(horizontal_progress_bar(t, (*done as f64 / *total as f64).min(1.0) as f32).w(width).key("updates.bar"))
            .child(wrapping_text(&t.default_text_style, scale, megabytes(&t.texts.app, *done, *total)).color(t.global_colors.text.info).key("updates.size")),
        Step::Idle | Step::Downloading { .. } | Step::Preparing | Step::Restarting => indeterminate_horizontal_progress_bar(t, width, scale),
        Step::Ready | Step::Failed(_) | Step::Reverted(_) => return None,
    })
}

impl Updates {
    fn newest(&self) -> Option<Version> { if let Some(View::New(new)) = &self.view { Some(new[0].0.version.clone()) } else { None } }
}

/// The notes of all versions that the user doesn't have, in a box that scrolls, also with the keys.
fn notes<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, updates: &Updates, new: &[(Release, MarkdownDocument)], get_mut: impl Fn(&mut S) -> &mut Updates + Copy + 'static,
) -> El {
    let scale = cx.env().scale;
    let bar = t.scrollbar.system_style(cx);
    let keys = ScrollKeys { container: "updates.scroll".into(), content: "updates.scroll.content".into(), scrollbar: "updates.scroll.bar".into() };
    let end = scrollbar_content_safe_padding(&bar).max(SPACE);
    let width = WIDTH - 2.0 * PADDING - 2.0 - SPACE - end;
    let title = TextStyle { font_weight: 700.0, ..t.typography.h2_text_style };
    let lines = col().w_full().pl(SPACE).pr(end).pt(SPACE).pb(SPACE).gap(2.0 * SPACE).children(new.iter().enumerate().map(|(i, (release, doc))| {
        let head = col().gap(2.0).items_start()
            .child(wrapping_text(&title, scale, release.version.to_string()).key(format!("updates.version{i}")).role("heading").color(t.content_color))
            .child(wrapping_text(&t.default_text_style, scale, release.date.clone()).key(format!("updates.date{i}")).color(t.global_colors.text.info));
        let open = move |s: &mut S, url: &str| get_mut(s).link = Some(url.to_owned());
        let text = if release.notes.trim().is_empty() { wrapping_text(&t.default_text_style, scale, t.texts.app.updates.no_notes.to_string()).color(t.global_colors.text.info) }
            else { markdown(s, cx, t, format!("updates.doc{i}"), doc, width, true, &bar, open) };
        col().w_full().gap(SPACE).items_start().child(head).child(text)
    }));
    let height = cx.layout_size(&keys.content).map_or(NOTES_HEIGHT, |size| size[1].min(NOTES_HEIGHT));
    let border = if updates.notes_focused { t.global_colors.outlines.focused } else { t.global_colors.borders.normal };
    let scroll = vertically_scrollable_container(s, cx, t, scale, keys, &bar, lines).w_full().h(height);
    col().key(NOTES).role("group").label(t.texts.app.updates.notes.to_string()).w_full().focusable(true).no_focus_ring().border(1.0, border).padding(1.0)
        .chain_on_focus_change(move |s: &mut S, focused, tx: &mut Tx| { tx.instant(); get_mut(s).notes_focused = focused })
        .on_key(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
            let (at, page) = (s.scrolls().offset("updates.scroll"), height - LINE);
            let to = match k.key { Key::Up => at - LINE, Key::Down => at + LINE, Key::PageUp => at - page, Key::PageDown => at + page, Key::Home => 0.0, Key::End => f32::MAX, _ => return false };
            tx.scroll_to_y("updates.scroll.content".to_owned(), to);
            true
        })
        .child(scroll)
}
