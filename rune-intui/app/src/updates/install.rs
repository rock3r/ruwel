//! What replaces the app with a new version. The dialog and the banner show where it is.
use rune::{Tx, Waker};
use crate::texts::fill;
use ruwel::theme::AppTexts;
use ruwel_update::Release;

/// Where the installation of a version is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing happens, or an installation that the user stopped.
    Idle,
    /// In bytes. `total` is 0 until it is known.
    Downloading { done: u64, total: u64 },
    /// It unpacks the download and checks it.
    Preparing,
    /// The new version waits next to the one that runs. Only a restart is left.
    Ready,
    /// The app asks its windows whether it can quit, and then starts the new version.
    Restarting,
    /// The version that runs is as before.
    Failed(Failure),
    /// At the start of the app: the update to this version did not work, so the one before it is back.
    Reverted(String),
}

/// Why an installation failed. The app can translate each text but the ones from the system, the server and the updater.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The app can't change this installation, such as one that a package manager made.
    CannotChange,
    /// The app can't write to its own folder.
    CannotWrite,
    /// This version is in its place already, and starts the next time.
    InPlace(String),
    /// The version has no package for this computer.
    NoPackage,
    /// The download is not the file that the feed is about.
    Damaged,
    NotDownloaded,
    /// The files of the new version are not there any more.
    Gone,
    /// The updater did not start, so the app goes on.
    NotStarted,
    /// The updater can't write to its folder.
    UpdaterFolder(String),
    /// The updater could not restart the app.
    NotRestarted(String),
    /// Another reason, in the words of the installer. Without a point at its end.
    Other(String),
}
impl Failure {
    pub(super) fn text(&self, app: &AppTexts) -> String {
        let texts = &app.update_errors;
        match self {
            Self::CannotChange => texts.cannot_change.to_string(),
            Self::CannotWrite => texts.cannot_write.to_string(),
            Self::InPlace(version) => fill(&texts.in_place, &[("version", version)]),
            Self::NoPackage => texts.no_package.to_string(),
            Self::Damaged => texts.damaged.to_string(),
            Self::NotDownloaded => texts.not_downloaded.to_string(),
            Self::Gone => texts.gone.to_string(),
            Self::NotStarted => texts.not_started.to_string(),
            Self::UpdaterFolder(why) => fill(&texts.updater_folder, &[("why", why)]),
            Self::NotRestarted(why) => fill(&texts.not_restarted, &[("why", why)]),
            Self::Other(why) => why.clone(),
        }
    }
}

/// Installs new versions of the app. [`Updates`](super::Updates) calls it only after the user clicked "Update".
pub trait Install {
    /// Whether it can install this version on this computer. If not, the user gets the page to download it from.
    fn can_install(&self, release: &Release) -> bool;
    /// Starts to download it, also after another one or after an error.
    fn start(&mut self, release: &Release);
    /// Stops the download, or forgets the version that is ready.
    fn cancel(&mut self);
    /// Asks the windows of the app whether it can quit, and then starts the new version. If a window says no, the version stays ready.
    fn restart(&mut self, tx: &mut Tx);
    /// Returns whether [`Self::step`] changed.
    fn poll(&mut self, tx: &mut Tx) -> bool;
    fn step(&self) -> Step;
    /// Wakes the window when there is something for [`Self::poll`].
    fn set_waker(&mut self, wake: Waker);
}
