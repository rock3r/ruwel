//! What the user sees after a panic in a handler or a view that Rune caught. See `docs/internal-errors.md`.
use rune::{Cx, El, LiveRegion, PanicReport, ScrollSpec, Tx, col, row, text};
use ruwel::{ButtonKind, HasIx, Theme, button::button_tx, theme::AppTexts, wrapping::wrapping_text};
use ruwel_app_core::notifications::{Kind, Notification, Notifications};

use super::{BugReport, open};
use crate::texts::fill;

/// The key of the page. The other parts have keys that start with it.
pub const ERROR_PAGE: &str = "error_page";
const RELOAD: &str = "error_page.reload";
/// The most characters of the message on the page. Copy Details takes all of it.
const SHOWN: usize = 1000;

/// Goes on after a panic, from `App::on_panic`. It returns true when the window shows the app again. Then tell the user, such as with
/// [`notify_error`]. `app` are the texts of the theme, for what a screen reader says.
///
/// It returns false after a second panic in a short time: the window shows the [`error_page`] until the user reloads it. If
/// the user ends the app there, the next start offers the crash report.
pub fn caught<S>(s: &mut S, panic: &PanicReport, tx: &mut Tx, app: &AppTexts, get_mut: impl Fn(&mut S) -> &mut BugReport) -> bool {
    let report = get_mut(s);
    report.crashes.stuck = panic.is_repeat();
    if report.crashes.stuck {
        tx.announce(heading(app, report), LiveRegion::Assertive);
        tx.focus_when_shown(RELOAD, false);
        return false;
    }
    report.went_on();
    tx.recover_panic();
    true
}

/// Says that something went wrong, with an action that opens the bug report dialog with the reports of all panics attached. `group` is
/// the id of a group of `notes` for these errors only: the new balloon takes the place of the one before. `app` are the texts of
/// the theme.
pub fn notify_error<S: HasIx + 'static>(notes: &mut Notifications<S>, group: &str, tx: &mut Tx, app: &AppTexts, get_mut: impl Fn(&mut S) -> &mut BugReport + Copy + 'static) {
    let before: Vec<_> = notes.balloons().filter(|entry| entry.group() == group).map(|entry| entry.id()).collect();
    for id in before { notes.close(id) }
    let texts = app.clone();
    let note = Notification::new(group, Kind::Error, app.internal_error.message.clone()).title(app.internal_error.title.clone())
        .closing_action(app.internal_error.details.clone(), move |s: &mut S, tx| {
            if get_mut(s).open { return }
            open(s, get_mut);
            let report = get_mut(s);
            // The folder keeps only the newest reports.
            report.crashes.errors.retain(|error| error.path().exists());
            report.attach_reports(report.crashes.errors.clone(), tx, &texts);
        });
    notes.notify(note, tx);
}

/// The page in place of the app while it can't go on, for `App::recover_panics_with`. Put the window's title bar above it, if the app
/// draws its own.
pub fn error_page<S: HasIx + 'static>(
    s: &S, panic: &PanicReport, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &BugReport, get_mut: impl Fn(&mut S) -> &mut BugReport + Copy + 'static,
) -> El {
    let (report, app) = (get(s), &t.texts.app);
    let texts = &app.internal_error;
    let scale = cx.env().scale;
    let details = panic.details();
    let mut shown: String = details.chars().take(SHOWN).collect();
    if shown.len() < details.len() { shown.push('…') }
    let line = |content: String, color| wrapping_text(&t.default_text_style, scale, content).w_full().color(color);
    let offer = report.crashes.hook.is_some().then(|| line(fill(&texts.page_offer, &[("app", &report.setup.app)]), t.content_color));
    let buttons = row().gap(8.0)
        .child(button_tx(s, t, RELOAD, texts.reload.to_string(), ButtonKind::Default, true, move |s: &mut S, tx| {
            let report = get_mut(s);
            report.crashes.stuck = false;
            report.went_on();
            tx.recover_panic();
        }))
        .child(button_tx(s, t, "error_page.copy", texts.copy_details.to_string(), ButtonKind::Outlined, true, move |_: &mut S, tx| tx.copy(details.clone())));
    // Only the texts scroll: the buttons are always in the window, also with a long message or in a short window.
    let words = col().w_full().gap(12.0).shrink().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).a11y_clip()
        .child(text(heading(app, report)).font(t.typography.h3_text_style.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).wrap().color(t.content_color))
        .child(line(texts.page_message.to_string(), t.content_color))
        .child(line(shown, t.global_colors.text.info).key("error_page.details"))
        .children(offer);
    col().key(ERROR_PAGE).w_full().grow(1.0).min_h(0.0).center().padding(24.0).fill(t.global_colors.panel_background)
        .child(col().w_full().max_w(480.0).max_h_full().min_h(0.0).shrink().gap(12.0).child(words).child(buttons))
}

fn heading(app: &AppTexts, report: &BugReport) -> String { fill(&app.internal_error.page_title, &[("app", &report.setup.app)]) }

impl BugReport {
    /// The panics until now didn't stop the app. Without this, the next start says that it closed.
    fn went_on(&mut self) {
        if let Some(crashes) = &self.crashes.hook { self.crashes.errors.extend(crashes.went_on()) }
    }
}
