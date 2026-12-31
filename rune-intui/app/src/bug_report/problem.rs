//! What went wrong with a report, and its sentences in the language of the app.
use ruwel::theme::AppTexts;
use ruwel_app_core::{outbox::AddError, upload::{Delay, UploadError}};

use super::{MAX_ATTACHMENT, MAX_ATTACHMENTS};
use crate::texts::{fill, fill_count, number};

/// A name in it is the one of a file, and the other values are errors from the system.
pub(super) enum Problem {
    TooLarge(String),
    NoRoom(String),
    NotRead(String, String),
    Folder(String),
    NotAFile(String),
    NotChosen(String),
    NotMade(String),
    NotSaved(String),
    /// There is a file with this name, and the user was not asked about it.
    NameTaken(String),
    NotShown(String),
    NotSent(NotSent),
    /// The window gave no picture, with the error if there is one.
    NotTaken(Option<String>),
    NotAdded(String),
    NoPng,
    /// The screenshot does not fit, for this reason.
    CanCrop(Box<Problem>),
}

pub(super) enum NotSent {
    /// It is not in the outbox any more.
    Gone,
    TooOld,
    NotAdded(AddError),
    Upload(UploadError),
    Other(String),
}

impl Problem {
    pub fn text(&self, app: &AppTexts) -> String {
        let texts = &app.bug_report_errors;
        let file = |text: &str, name: &str| fill(text, &[("file", &short(name))]);
        let most = |text: &str, name: &str, bytes| fill(text, &[("file", &short(name)), ("size", &size(app, bytes))]);
        let because = |text: &str, why: &str| fill(text, &[("why", why)]);
        match self {
            Self::TooLarge(name) => most(&texts.too_large, name, MAX_ATTACHMENT),
            Self::NoRoom(name) => most(&texts.no_room, name, MAX_ATTACHMENTS),
            Self::NotRead(name, why) => fill(&texts.not_read, &[("file", &short(name)), ("why", why)]),
            Self::Folder(name) => file(&texts.folder, name),
            Self::NotAFile(name) => file(&texts.not_a_file, name),
            Self::NotChosen(why) => because(&texts.not_chosen, why),
            Self::NotMade(why) => because(&texts.not_made, why),
            Self::NotSaved(why) => because(&texts.not_saved, why),
            Self::NameTaken(name) => because(&texts.not_saved, &file(&texts.name_taken, name)),
            Self::NotShown(why) => because(&texts.file_not_shown, why),
            Self::NotSent(why) => because(&texts.not_sent, &why.text(app)),
            Self::NotTaken(why) => because(&app.screenshot.not_taken, why.as_deref().unwrap_or(&app.screenshot.empty)),
            Self::NotAdded(why) => because(&app.screenshot.not_added, why),
            Self::NoPng => because(&app.screenshot.not_added, &app.screenshot.no_png),
            Self::CanCrop(problem) => fill(&app.screenshot.can_crop, &[("problem", &problem.text(app))]),
        }
    }
}

impl NotSent {
    fn text(&self, app: &AppTexts) -> String {
        let texts = &app.bug_report_errors;
        match self {
            Self::Gone => texts.gone.to_string(),
            Self::TooOld => texts.too_old.to_string(),
            Self::NotAdded(AddError::Full) => texts.too_much_waits.to_string(),
            Self::NotAdded(AddError::Io(error)) => fill(&texts.not_kept, &[("why", &error.to_string())]),
            Self::Upload(error) => upload_error(app, error),
            Self::Other(why) => why.clone(),
        }
    }
}

pub(super) fn upload_error(app: &AppTexts, error: &UploadError) -> String {
    let texts = &app.bug_report_errors;
    let status = |text: &str, status: u16| fill(text, &[("status", &status.to_string())]);
    match error {
        UploadError::Cancelled => texts.upload_cancelled.to_string(),
        UploadError::TryLater { why, .. } => fill(&texts.upload_failed, &[("why", &delay(app, why))]),
        UploadError::Refused(code) => status(&texts.refused, *code),
        UploadError::NotConfirmed(code) => status(&texts.not_confirmed, *code),
        UploadError::TooLarge { max } => fill(&texts.too_large_to_send, &[("size", &size(app, *max))]),
    }
}

pub(super) fn delay(app: &AppTexts, why: &Delay) -> String {
    match why {
        Delay::Status(status) => fill(&app.bug_report_errors.busy, &[("status", &status.to_string())]),
        why => why.to_string(),
    }
}

/// The first `most` problems, and how many more files there are.
pub(super) fn some_of(app: &AppTexts, problems: &[Problem], most: usize) -> String {
    let mut lines: Vec<_> = problems.iter().take(most).map(|problem| problem.text(app)).collect();
    let more = problems.len() - lines.len();
    if more > 0 { lines.push(fill_count(app, &app.bug_report_errors.more, more as u64, &[])) }
    lines.join("\n")
}

/// A name for a message, which must not fill the dialog.
fn short(name: &str) -> String { if name.chars().count() <= 28 { name.to_owned() } else { format!("{}…", name.chars().take(27).collect::<String>()) } }

/// In the units of `report.txt` and of the limits, where a kilobyte is 1000 bytes.
pub(super) fn size(app: &AppTexts, bytes: u64) -> String {
    let texts = &app.bug_report;
    let amount = |text: &str, unit: f64| {
        let tenths = (bytes as f64 / unit * 10.0).round();
        fill(text, &[("size", &number(app, tenths / 10.0, usize::from(tenths % 10.0 != 0.0)))])
    };
    match bytes {
        0..1000 => fill_count(app, &texts.bytes, bytes, &[]),
        1000..999_950 => amount(&texts.kilobytes, 1e3),
        _ => amount(&texts.megabytes, 1e6),
    }
}
