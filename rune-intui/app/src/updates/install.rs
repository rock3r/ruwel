//! What replaces the app with a new version. The dialog and the banner show where it is.
use rune::{Tx, Waker};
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
    /// The version that runs is as before. The text has no point at its end.
    Failed(String),
    /// At the start of the app: the update to this version did not work, so the one before it is back.
    Reverted(String),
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

/// As the system does it: 1 MB is a million bytes.
pub(super) fn size(bytes: u64) -> String { format!("{:.1} MB", bytes as f64 / 1e6) }
