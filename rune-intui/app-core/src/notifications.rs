//! What an app tells its user: the notifications that show now, and their history. See `docs/notifications.md`.
use rune::{LiveRegion, Tx};
use std::{fmt, rc::Rc};

/// How many balloons show at the same time. The oldest one goes when there are more.
pub const VISIBLE: usize = 2;
/// How many seconds a [`Show::Balloon`] stays.
pub const SECONDS: f64 = 10.0;
/// How many notifications the history keeps.
pub const HISTORY: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Info, Warning, Error }

impl Kind {
    /// What a screen reader says first.
    pub fn name(self) -> &'static str { match self { Self::Info => "Notification", Self::Warning => "Warning", Self::Error => "Error" } }
}

/// How the notifications of a group show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// A balloon that goes after [`SECONDS`].
    Balloon,
    /// A balloon that stays until the user closes it, or until newer ones need its place.
    Sticky,
    /// No balloon.
    HistoryOnly,
}

/// Notifications that belong together. The app gives its groups to [`Notifications::new`].
#[derive(Clone, Debug)]
pub struct Group { id: String, name: String, show: Show }

impl Group {
    /// `name` is for the user.
    ///
    /// # Panics
    ///
    /// When there is a space in `id`.
    #[track_caller]
    pub fn new(id: impl Into<String>, name: impl Into<String>, show: Show) -> Self { Self { id: checked(id.into()), name: name.into(), show } }
    pub fn id(&self) -> &str { &self.id }
    pub fn name(&self) -> &str { &self.name }
}

/// The text form of [`Muted`] needs it.
#[track_caller]
fn checked(id: String) -> String {
    assert!(!id.is_empty() && !id.contains(char::is_whitespace), "an id is one word: {id:?}");
    id
}

type Run<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// Something the user can do about a notification.
pub struct Action<S> { label: String, closes: bool, run: Run<S> }

impl<S> Action<S> {
    pub fn label(&self) -> &str { &self.label }
    pub fn closes(&self) -> bool { self.closes }
}

/// What the app tells the user.
pub struct Notification<S> { group: String, kind: Kind, title: String, text: String, actions: Vec<Action<S>>, mute: Option<(String, String)> }

impl<S> Notification<S> {
    /// `group` is the id of a [`Group`].
    pub fn new(group: impl Into<String>, kind: Kind, text: impl Into<String>) -> Self {
        Self { group: group.into(), kind, title: String::new(), text: text.into(), actions: Vec::new(), mute: None }
    }
    pub fn title(mut self, title: impl Into<String>) -> Self { self.title = title.into(); self }
    /// An action that leaves the balloon open, so the user can run it again.
    pub fn action(self, label: impl Into<String>, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.with(label.into(), false, Rc::new(run)) }
    /// An action that closes the balloon. No action of this notification can run after it.
    pub fn closing_action(self, label: impl Into<String>, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.with(label.into(), true, Rc::new(run)) }
    fn with(mut self, label: String, closes: bool, run: Run<S>) -> Self { self.actions.push(Action { label, closes, run }); self }
    /// What "Don't show again" is about: the notifications with this `id`, which has no spaces, and `name` for the user.
    /// Without it, it is about the whole group.
    #[track_caller]
    pub fn mute_as(mut self, id: impl Into<String>, name: impl Into<String>) -> Self { self.mute = Some((checked(id.into()), name.into())); self }
}

/// The number of a notification. No other one of the same [`Notifications`] gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotificationId(pub u64);

/// A notification in the history.
pub struct Entry<S> { id: NotificationId, time: i64, read: bool, notification: Notification<S> }

impl<S> Entry<S> {
    pub fn id(&self) -> NotificationId { self.id }
    /// When it arrived, in milliseconds since 1970, as `rune::LocalTime::at` takes it.
    pub fn time(&self) -> i64 { self.time }
    pub fn read(&self) -> bool { self.read }
    pub fn group(&self) -> &str { &self.notification.group }
    pub fn kind(&self) -> Kind { self.notification.kind }
    /// Empty when it has none.
    pub fn title(&self) -> &str { &self.notification.title }
    pub fn text(&self) -> &str { &self.notification.text }
    /// None after one that closes the balloon has run.
    pub fn actions(&self) -> &[Action<S>] { &self.notification.actions }
}

/// How many seconds a balloon still has. The time runs from `since`.
struct Timer { left: f64, since: Option<f64> }
struct Balloon { id: NotificationId, timer: Option<Timer> }

/// The notifications of an app, which keeps them in its state.
pub struct Notifications<S> { groups: Vec<Group>, muted: Muted, history: Vec<Entry<S>>, balloons: Vec<Balloon>, next: u64 }

impl<S> Notifications<S> {
    /// `muted` is what the user muted in earlier runs of the app.
    pub fn new(groups: impl IntoIterator<Item = Group>, muted: Muted) -> Self {
        Self { groups: groups.into_iter().collect(), muted, history: Vec::new(), balloons: Vec::new(), next: 0 }
    }

    /// Shows the notification as its group says, and puts it in the history. A screen reader says it when it has a balloon. Does
    /// nothing, and returns `None`, when the user muted it.
    ///
    /// # Panics
    ///
    /// When there is no such group.
    #[track_caller]
    pub fn notify(&mut self, notification: Notification<S>, tx: &mut Tx) -> Option<NotificationId> {
        let group = self.group(&notification.group);
        let show = group.show;
        if self.muted.contains(notification.mute.as_ref().map_or(group.id(), |(id, _)| id)) { return None }
        let id = NotificationId(self.next);
        self.next += 1;
        if show != Show::HistoryOnly {
            let how = if notification.kind == Kind::Error { LiveRegion::Assertive } else { LiveRegion::Polite };
            let words = [notification.kind.name(), &notification.title, &notification.text];
            tx.announce(words.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(". "), how);
            self.balloons.push(Balloon { id, timer: (show == Show::Balloon).then_some(Timer { left: SECONDS, since: None }) });
        }
        self.history.push(Entry { id, time: tx.unix_ms(), read: false, notification });
        self.trim();
        Some(id)
    }

    /// Keeps the history at its limit. One that still has a balloon stays, and there can be many before the next `poll`.
    fn trim(&mut self) {
        while self.history.len() > HISTORY && let Some(old) = self.history.iter().position(|entry| !self.shows(entry.id)) { self.history.remove(old); }
    }

    /// Closes the balloons whose time is over, or that have no place. It says whether it closed one, and the time of the next call,
    /// for `Tx::wake_at`. No time passes while the user is at the balloon `used`, or while the app is not `active`. `used` also keeps
    /// its place.
    pub fn poll(&mut self, clock: f64, used: Option<NotificationId>, active: bool) -> (bool, Option<f64>) {
        let before = self.balloons.len();
        for timer in self.balloons.iter_mut().filter_map(|balloon| balloon.timer.as_mut()) {
            if let Some(since) = timer.since { timer.left -= clock - since }
            timer.since = (active && used.is_none()).then_some(clock);
        }
        // The clock can be a little before the time that it was asked for.
        self.balloons.retain(|balloon| Some(balloon.id) == used || balloon.timer.as_ref().is_none_or(|timer| timer.left > 1e-6));
        while self.balloons.len() > VISIBLE && let Some(old) = self.balloons.iter().position(|balloon| Some(balloon.id) != used) { self.balloons.remove(old); }
        self.trim();
        let next = self.balloons.iter().filter_map(|balloon| balloon.timer.as_ref()).filter_map(|timer| Some(timer.since? + timer.left)).reduce(f64::min);
        (self.balloons.len() != before, next)
    }

    /// The notifications with a balloon, the oldest first.
    pub fn balloons(&self) -> impl DoubleEndedIterator<Item = &Entry<S>> { self.balloons.iter().filter_map(|balloon| self.get(balloon.id)) }
    pub fn shows(&self, id: NotificationId) -> bool { self.balloons.iter().any(|balloon| balloon.id == id) }

    /// The user closed the balloon, so the notification is read.
    pub fn close(&mut self, id: NotificationId) {
        self.balloons.retain(|balloon| balloon.id != id);
        if let Some(entry) = self.get_mut(id) { entry.read = true }
    }

    /// Closes all balloons. Their notifications stay as not read.
    pub fn hide_balloons(&mut self) { self.balloons.clear() }

    /// "Don't show again": closes the balloons that it is about too. The app saves [`Notifications::muted`] then.
    pub fn mute(&mut self, id: NotificationId) {
        let Some((key, name)) = self.get(id).map(|entry| self.mute_of(entry)) else { return };
        self.muted.add(&key, &name);
        let same: Vec<_> = self.balloons().filter(|entry| self.is_muted(entry)).map(Entry::id).chain([id]).collect();
        for id in same { self.close(id) }
    }
    /// Whether the user muted such notifications.
    pub fn is_muted(&self, entry: &Entry<S>) -> bool { self.muted.contains(&self.mute_of(entry).0) }
    /// What "Don't show again" is about: an id, and its name for the user.
    fn mute_of(&self, entry: &Entry<S>) -> (String, String) {
        entry.notification.mute.clone().unwrap_or_else(|| { let group = self.group(entry.group()); (group.id.clone(), group.name.clone()) })
    }

    pub fn muted(&self) -> &Muted { &self.muted }
    /// So that the app can show again what the user muted.
    pub fn muted_mut(&mut self) -> &mut Muted { &mut self.muted }

    /// All notifications that the app keeps, the oldest first.
    pub fn history(&self) -> &[Entry<S>] { &self.history }
    pub fn unread(&self) -> usize { self.history.iter().filter(|entry| !entry.read).count() }
    pub fn mark_all_read(&mut self) { for entry in &mut self.history { entry.read = true } }
    /// Takes one out of the history, and closes its balloon.
    pub fn remove(&mut self, id: NotificationId) { self.close(id); self.history.retain(|entry| entry.id != id); }
    /// Empties the history, and closes the balloons.
    pub fn clear(&mut self) { self.history.clear(); self.balloons.clear(); }

    pub fn get(&self, id: NotificationId) -> Option<&Entry<S>> { self.history.iter().find(|entry| entry.id == id) }
    fn get_mut(&mut self, id: NotificationId) -> Option<&mut Entry<S>> { self.history.iter_mut().find(|entry| entry.id == id) }
    #[track_caller]
    fn group(&self, id: &str) -> &Group { self.groups.iter().find(|group| group.id == id).unwrap_or_else(|| panic!("no group of notifications has the id {id:?}")) }
}

/// Runs the action at this place in [`Entry::actions`]. The notification is read then. Does nothing when there is no such action, as
/// after a click on one that closes the balloon.
pub fn run<S>(s: &mut S, tx: &mut Tx, id: NotificationId, action: usize, get: impl Fn(&mut S) -> &mut Notifications<S>) {
    let notifications = get(s);
    let Some(entry) = notifications.get_mut(id) else { return };
    let Some(Action { closes, run, .. }) = entry.notification.actions.get(action) else { return };
    let (closes, run) = (*closes, run.clone());
    entry.read = true;
    if closes { entry.notification.actions.clear(); notifications.close(id) }
    run(s, tx);
}

/// What the user doesn't want to see again, for a file of the app. The text form has one on each line, such as
/// `mute build.finished Build finished`: the id, and its name for the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Muted(Vec<Line>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Entry { id: String, name: String },
    /// Kept as it is, because a newer version of the app may know what it says.
    Unreadable(String),
}

impl Muted {
    /// Reads the text form. The lines that can't be read mute nothing, and are written again as they are.
    pub fn read(text: &str) -> (Self, Vec<MutedError>) {
        let (mut muted, mut errors) = (Self::default(), Vec::new());
        for (i, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
            let entry = line.strip_prefix("mute ").map(|rest| rest.split_once(' ').unwrap_or((rest, ""))).filter(|(id, _)| !id.is_empty());
            match entry {
                Some((id, name)) => muted.add(id, name),
                None => {
                    muted.0.push(Line::Unreadable(line.to_owned()));
                    errors.push(MutedError { line: i + 1 });
                }
            }
        }
        (muted, errors)
    }

    fn add(&mut self, id: &str, name: &str) {
        self.remove(id);
        self.0.push(Line::Entry { id: id.to_owned(), name: name.split_whitespace().collect::<Vec<_>>().join(" ") });
    }

    /// Shows the notifications with this id again.
    pub fn remove(&mut self, id: &str) { self.0.retain(|line| !matches!(line, Line::Entry { id: other, .. } if other == id)) }
    pub fn contains(&self, id: &str) -> bool { self.iter().any(|(other, _)| other == id) }
    /// The ids and their names.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|line| match line { Line::Entry { id, name } => Some((id.as_str(), name.as_str())), Line::Unreadable(_) => None })
    }
}

impl fmt::Display for Muted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for line in &self.0 {
            match line {
                Line::Entry { id, name } => writeln!(f, "mute {id}{}{name}", if name.is_empty() { "" } else { " " })?,
                Line::Unreadable(line) => writeln!(f, "{line}")?,
            }
        }
        Ok(())
    }
}

/// A line of a saved [`Muted`] that can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutedError { line: usize }

impl fmt::Display for MutedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "line {}: it is not `mute`, an id and a name", self.line) }
}

impl std::error::Error for MutedError {}
