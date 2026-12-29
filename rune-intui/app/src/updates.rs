//! Tells the user about a new version: a banner after a check that the app did on its own, and a dialog with the release notes.
//! See `docs/updates.md`.
use rune::{Cx, El, Key, KeyEvent, LiveRegion, Tx, Waker, col, row, task::{Reply, spawn_reply}};
use ruwel::{
    ButtonKind, HasIx, HasScrolls, Icons, MarkdownDocument, ScrollKeys, Theme,
    banner::{BannerIcon, BannerKind, BannerLink, default_banner},
    button::button_tx,
    dialog::{self, BUTTON_GAP, DialogSpec, PADDING, dialog},
    icons::AllIconsKeys,
    indeterminate_horizontal_progress_bar, markdown,
    scrollable_container::{scrollbar_content_safe_padding, vertically_scrollable_container},
    theme::TextStyle,
    wrapping::wrapping_text,
};
use ruwel_update::{CheckError, Checker, Release, Version};
use std::{sync::Arc, time::{Duration, Instant}};

/// The key of the dialog. The other parts have keys that start with it.
pub const UPDATES: &str = "updates";
pub const DOWNLOAD: &str = "updates.download";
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

enum View { Checking, Current, Failed(String), New(Vec<(Release, MarkdownDocument)>) }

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
    problem: Option<String>,
    notes_focused: bool,
    /// The handler of a link in the notes can't open it itself.
    link: Option<String>,
}

impl Updates {
    /// `app` is the name that the user sees.
    pub fn new(app: impl Into<String>, checker: Checker) -> Self {
        Self {
            app: app.into(), checker: Arc::new(checker), wake: None, every: None, next: None, running: None, view: None, banner: Vec::new(), later: None,
            problem: None, notes_focused: false, link: None,
        }
    }

    /// Also checks without a question from the user, at the start and then this often. The time counts from the last good check, also
    /// one of an earlier start.
    pub fn every(mut self, every: Duration) -> Self { self.every = Some(every); self.next = Some(Instant::now()); self }

    /// Wakes the window when a check is done.
    pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) { self.wake = Some(Arc::new(wake)) }

    /// The versions that the banner tells about, the newest first. For an app that shows them in another way.
    pub fn available(&self) -> &[Release] { &self.banner }

    /// Starts a check when it is time, and takes what one found. Returns whether to build the view again. Call it from the poll of
    /// the app.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let opened = self.link.take().is_some_and(|url| self.open(&url, tx));
        let now = Instant::now();
        if self.next.is_some_and(|next| now >= next) && let Some(every) = self.every {
            let wait = every.min(LOOK).max(Duration::from_secs(1));
            self.next = Some(now + wait);
            // A little later, as a wake that comes too early would be the last one.
            tx.wake_after(wait + Duration::from_millis(100));
            // Without a thread, the next hour tries again.
            if self.running.is_none() { let _ = self.start(Some(every)); }
        }
        let Some(done) = self.running.as_mut().and_then(Reply::take) else { return opened };
        self.running = None;
        let asked = matches!(self.view, Some(View::Checking));
        let (result, skipped) = match done {
            Ok(None) => return opened,
            Ok(Some(answer)) => answer,
            Err(error) => {
                if asked { self.show(Err(error.to_string()), tx) }
                return opened || asked;
            }
        };
        if asked {
            self.show(result.map_err(|error| error.to_string()), tx);
            return true;
        }
        // Nobody asked, so an error is not worth a message.
        let Ok(releases) = result else { return opened };
        let releases = match releases.first() { Some(newest) if !skipped && self.later.as_ref() != Some(&newest.version) => releases, _ => Vec::new() };
        if releases == self.banner { return opened }
        self.banner = releases;
        if let Some(text) = self.news() { tx.announce(text, LiveRegion::Polite) }
        // What is below the banner must not slide over it, and take a click for its links.
        tx.instant();
        true
    }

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

    fn look(&mut self, tx: &mut Tx) {
        self.view = Some(View::Checking);
        self.problem = None;
        match self.start(None) {
            Ok(()) => { tx.announce("Looking for updates.", LiveRegion::Polite); tx.focus_when_shown(CLOSE, tx.by_keys()) }
            Err(error) => self.show(Err(error.to_string()), tx),
        }
    }

    fn show(&mut self, result: Result<Vec<Release>, String>, tx: &mut Tx) {
        let view = View::new(result);
        tx.announce(self.says(&view), LiveRegion::Polite);
        // The buttons are others now, and the one with the focus can be gone.
        tx.focus_when_shown(match &view { View::New(_) => DOWNLOAD, _ => CLOSE }, false);
        tx.instant();
        self.view = Some(view);
    }

    fn says(&self, view: &View) -> String {
        match view {
            View::Checking => "Looking for updates…".to_owned(),
            View::Current => format!("{} {} is the newest version.", self.app, self.checker.running()),
            View::Failed(why) => format!("{} can't look for updates: {why}.", self.app),
            View::New(new) => format!("{} {} is available. You have {}.", self.app, new[0].0.version, self.checker.running()),
        }
    }
    fn news(&self) -> Option<String> { self.banner.first().map(|newest| format!("{} {} is available.", self.app, newest.version)) }

    /// Returns whether there is something new to show.
    fn open(&mut self, url: &str, tx: &mut Tx) -> bool {
        // The notes can name each address, but one that is no web page can start a program.
        let result = if url.starts_with("https://") { tx.open_url(url).map_err(|error| error.to_string()) } else { Err("only a link that starts with https is safe".to_owned()) };
        self.problem = result.err().map(|error| format!("The page {url} can't be opened: {error}."));
        if let Some(problem) = &self.problem { tx.announce(problem.clone(), LiveRegion::Assertive) }
        self.problem.is_some()
    }

    fn skip(&mut self, version: &Version) {
        // If the app can't remember it, it is still true until the next start.
        let _ = self.checker.skip(version);
        self.not_now(version);
    }
    fn not_now(&mut self, version: &Version) { self.later = Some(version.clone()); self.banner.clear(); }
}

impl View {
    fn new(result: Result<Vec<Release>, String>) -> Self {
        match result {
            Err(why) => Self::Failed(why),
            Ok(releases) if releases.is_empty() => Self::Current,
            Ok(releases) => Self::New(releases.into_iter().map(|release| { let notes = MarkdownDocument::parse(&release.notes); (release, notes) }).collect()),
        }
    }
}

/// Opens the dialog and starts a check, from the handler of a menu item or a button.
pub fn check<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    let open = updates.view.is_some();
    updates.look(tx);
    if !open { dialog::opened(s, UPDATES) }
}

/// Opens the dialog with a result that the app has already.
pub fn open<S: HasIx>(s: &mut S, result: Result<Vec<Release>, CheckError>, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    updates.problem = None;
    let was_open = updates.view.replace(View::new(result.map_err(|error| error.to_string()))).is_some();
    if !was_open { dialog::opened(s, UPDATES) }
}

fn close<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut Updates) {
    let updates = get_mut(s);
    if matches!(updates.view.take(), Some(View::Checking)) { updates.running = None }
    (updates.problem, updates.notes_focused) = (None, false);
    dialog::closed(s, tx);
}

/// Says that there is a new version, after a check that nobody asked for, or `None`. For the top of the window.
pub fn updates_banner<S: HasIx + 'static>(
    s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &Updates, get_mut: impl Fn(&mut S) -> &mut Updates + Copy + 'static,
) -> Option<El> {
    let text = get(s).news()?;
    let links = [
        BannerLink::new(WHATS_NEW, "What's New…", move |s: &mut S| { let new = get_mut(s).banner.clone(); open(s, Ok(new), get_mut) }),
        BannerLink::new_tx(BANNER_SKIP, "Skip This Version", move |s: &mut S, tx: &mut Tx| {
            let updates = get_mut(s);
            if let Some(newest) = updates.banner.first().map(|release| release.version.clone()) { updates.skip(&newest) }
            tx.instant();
        }),
    ];
    let dismiss = [BannerIcon::new(BANNER_CLOSE, "Dismiss", AllIconsKeys::General::Close, move |s: &mut S| {
        let updates = get_mut(s);
        if let Some(newest) = updates.banner.first().map(|release| release.version.clone()) { updates.not_now(&newest) }
    })];
    Some(default_banner(s, t, icons, scale, BannerKind::Information, text, &links, None, &dismiss).key(BANNER).w_full())
}

/// The dialog, for the root of the window, or `None` while it is closed.
pub fn updates_dialog<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &Updates, get_mut: impl Fn(&mut S) -> &mut Updates + Copy + 'static,
) -> Option<El> {
    let updates = get(s);
    let view = updates.view.as_ref()?;
    let scale = cx.env().scale;
    let line = |text: String, color| wrapping_text(&t.default_text_style, scale, text).color(color);
    // Escape is as the button that changes nothing.
    let leave = move |s: &mut S, tx: &mut Tx| {
        if let Some(View::New(new)) = &get_mut(s).view { let version = new[0].0.version.clone(); get_mut(s).not_now(&version) }
        close(s, tx, get_mut);
    };
    let body = || {
        let head = match view {
            View::New(_) => wrapping_text(&TextStyle { font_weight: 700.0, ..t.default_text_style }, scale, updates.says(view)).color(t.content_color),
            _ => line(updates.says(view), t.content_color),
        };
        col().w_full().gap(SPACE).items_start().child(head.key("updates.text"))
            .children(matches!(view, View::Checking).then(|| indeterminate_horizontal_progress_bar(t, WIDTH - 2.0 * PADDING, scale)))
            .children(if let View::New(new) = view { Some(notes(s, cx, t, updates, new, get_mut)) } else { None })
            .children(updates.problem.clone().map(|problem| line(problem, t.global_colors.text.error).key("updates.problem")))
    };
    let button = |key: &'static str, label: &'static str, kind, run: fn(&mut Updates, &mut Tx) -> bool| button_tx(s, t, key, label, kind, true, move |s: &mut S, tx: &mut Tx| {
        if run(get_mut(s), tx) { close(s, tx, get_mut) }
    });
    let buttons = || vec![match view {
        View::New(_) => row().w_full().gap(BUTTON_GAP)
            .child(button(SKIP, "Skip This Version", ButtonKind::Outlined, |updates, _| { if let Some(version) = updates.newest() { updates.skip(&version) } true }))
            .child(row().grow(1.0))
            .child(button_tx(s, t, LATER, "Remind Me Later", ButtonKind::Outlined, true, leave))
            .child(button(DOWNLOAD, "Download", ButtonKind::Default, |updates, tx| {
                let Some(View::New(new)) = &updates.view else { return true };
                let (page, version) = (new[0].0.page.clone(), new[0].0.version.clone());
                if updates.open(&page, tx) { return false }
                updates.not_now(&version);
                true
            }).autofocus().default_button()),
        View::Failed(_) => row().gap(BUTTON_GAP)
            .child(button(RETRY, "Try Again", ButtonKind::Outlined, |updates, tx| { updates.look(tx); false }))
            .child(button_tx(s, t, CLOSE, "Close", ButtonKind::Default, true, leave).autofocus().default_button()),
        View::Checking => row().child(button_tx(s, t, CLOSE, "Cancel", ButtonKind::Outlined, true, leave).autofocus()),
        View::Current => row().child(button_tx(s, t, CLOSE, "Close", ButtonKind::Default, true, leave).autofocus().default_button()),
    }];
    Some(dialog(cx, t, DialogSpec::new(UPDATES, "Updates", WIDTH), leave, body, buttons))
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
        let text = if release.notes.trim().is_empty() { wrapping_text(&t.default_text_style, scale, "This version has no notes.".to_owned()).color(t.global_colors.text.info) }
            else { markdown(s, cx, t, format!("updates.doc{i}"), doc, width, true, &bar, open) };
        col().w_full().gap(SPACE).items_start().child(head).child(text)
    }));
    let height = cx.layout_size(&keys.content).map_or(NOTES_HEIGHT, |size| size[1].min(NOTES_HEIGHT));
    let border = if updates.notes_focused { t.global_colors.outlines.focused } else { t.global_colors.borders.normal };
    let scroll = vertically_scrollable_container(s, cx, t, scale, keys, &bar, lines).w_full().h(height);
    col().key(NOTES).role("group").label("Release notes").w_full().focusable(true).no_focus_ring().border(1.0, border).padding(1.0)
        .on_focus_change(move |s: &mut S, focused, tx: &mut Tx| { tx.instant(); get_mut(s).notes_focused = focused })
        .on_key(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
            let (at, page) = (s.scrolls().offset("updates.scroll"), height - LINE);
            let to = match k.key { Key::Up => at - LINE, Key::Down => at + LINE, Key::PageUp => at - page, Key::PageDown => at + page, Key::Home => 0.0, Key::End => f32::MAX, _ => return false };
            tx.scroll_to_y("updates.scroll.content".to_owned(), to);
            true
        })
        .child(scroll)
}
