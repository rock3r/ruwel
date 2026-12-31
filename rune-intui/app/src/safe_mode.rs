//! What the user sees and can do when the app starts in safe mode. See `docs/safe-mode.md`.
use std::io;

use rune::{El, Tx};
use ruwel::{HasIx, Icons, Theme, banner::{BannerIcon, BannerKind, BannerLink, default_banner}, icons::AllIconsKeys, theme::AppTexts};
use ruwel_app_core::safe_mode::{Reason, Start};
use crate::texts::{fill, fill_count};

pub const RESTART: &str = "safe_mode.restart";
pub const RESET: &str = "safe_mode.reset";
pub const RESET_NOW: &str = "safe_mode.reset.now";
pub const RESET_CANCEL: &str = "safe_mode.reset.cancel";
pub const DISMISS: &str = "safe_mode.dismiss";

/// What went wrong, with the error of the system.
enum Problem { InSafeMode(String), WithoutSafeMode(String), NotTakenBack(String), NotReset(String) }
impl Problem {
    fn text(&self, app: &AppTexts) -> String {
        let texts = &app.safe_mode;
        let (text, why) = match self {
            Self::InSafeMode(why) => (&texts.no_restart_in_safe_mode, why),
            Self::WithoutSafeMode(why) => (&texts.no_restart_without_safe_mode, why),
            Self::NotTakenBack(why) => (&texts.not_taken_back, why),
            Self::NotReset(why) => (&texts.not_reset, why),
        };
        fill(text, &[("why", why)])
    }
}

/// The state of [`safe_mode_banner`].
pub struct SafeMode {
    start: Start,
    dismissed: bool,
    /// The banner asks whether to reset the settings.
    asking: bool,
    problem: Option<Problem>,
}

impl SafeMode {
    pub fn new(start: Start) -> Self { Self { start, dismissed: false, asking: false, problem: None } }

    pub fn start(&self) -> &Start { &self.start }

    /// Restarts the app in safe mode, or without it, such as for an item of the Help menu. `App::on_quit_request` can still ask
    /// the user: if the user cancels there, call [`Self::cancel_restart`]. If the app can't note the choice, it goes on, and the
    /// banner tells the user.
    pub fn restart(&mut self, safe: bool, tx: &mut Tx) {
        match self.start.choose_next(safe) {
            Ok(()) => { self.problem = None; tx.request_relaunch() }
            Err(error) => self.problem = Some((if safe { Problem::InSafeMode } else { Problem::WithoutSafeMode })(error.to_string())),
        }
    }

    /// The user cancelled the question of `App::on_quit_request`. The app goes on, and the next start is as if nobody had asked for
    /// a restart. It is right for every way to end the app, so call it in place of `Tx::cancel_quit`.
    pub fn cancel_restart(&mut self, tx: &mut Tx) {
        tx.cancel_quit();
        if let Err(error) = self.start.take_back_choice() {
            self.problem = Some(Problem::NotTakenBack(error.to_string()));
        }
    }
}

/// Says that the app is in safe mode, and why. For the top of the window. It is `None` in a normal start.
///
/// `reset` puts all settings back to their defaults and saves that, such as with
/// `Flags::reset_all`. The banner first asks the user, and restarts the app after it.
pub fn safe_mode_banner<S: HasIx + 'static>(
    s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &SafeMode, get_mut: impl Fn(&mut S) -> &mut SafeMode + Copy + 'static,
    reset: impl Fn(&mut S) -> io::Result<()> + Copy + 'static,
) -> Option<El> {
    let state = get(s);
    if state.problem.is_none() && (state.dismissed || !state.start.is_safe()) { return None }
    let texts = &t.texts.app.safe_mode;
    let (text, links) = if state.asking {
        (texts.question.to_string(), vec![
            BannerLink::new_tx(RESET_NOW, texts.reset_now.clone(), move |s: &mut S, tx: &mut Tx| {
                let result = reset(s);
                let state = get_mut(s);
                state.asking = false;
                match result {
                    Ok(()) => state.restart(false, tx),
                    Err(error) => state.problem = Some(Problem::NotReset(error.to_string())),
                }
            }),
            BannerLink::new(RESET_CANCEL, texts.cancel.clone(), move |s: &mut S| get_mut(s).asking = false),
        ])
    } else {
        let text = match (&state.problem, state.start.reason()) {
            (Some(problem), _) => problem.text(&t.texts.app),
            (None, Some(Reason::Failed(times))) => fill_count(&t.texts.app, &texts.failed_starts, times.into(), &[]),
            _ => texts.asked.to_string(),
        };
        let mut links = Vec::new();
        if state.start.is_safe() {
            links.push(BannerLink::new_tx(RESTART, texts.restart_normally.clone(), move |s: &mut S, tx: &mut Tx| get_mut(s).restart(false, tx)));
            links.push(BannerLink::new(RESET, texts.reset.clone(), move |s: &mut S| { let state = get_mut(s); (state.asking, state.problem) = (true, None) }));
        }
        (text, links)
    };
    let kind = if state.problem.is_some() { BannerKind::Error } else { BannerKind::Warning };
    let dismiss = [BannerIcon::new(DISMISS, texts.dismiss.clone(), AllIconsKeys::General::Close, move |s: &mut S| {
        let state = get_mut(s);
        // A problem goes alone. Safe mode is still there after it.
        if state.problem.take().is_none() { state.dismissed = true }
    })];
    Some(default_banner(s, t, icons, scale, kind, text, &links, None, &dismiss).key("safe_mode").w_full())
}
