//! The fixed texts of the parts in `ruwel-app`, which an app can translate.
use super::Label;
use std::borrow::Cow;

/// The texts that the parts of `ruwel-app` show or give a screen reader, in English by default. They are in [`Texts::app`](super::Texts::app).
///
/// A word in braces is a place for a value, such as `{app}` for the app's name. The comment of each text says which it has. A translation
/// can put them in any order, and leave one out.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppTexts {
    /// The language of these texts, as a BCP 47 tag such as `it` or `pt-BR`. It chooses the form of a [`Plural`] and how numbers look.
    pub language: Label,
    pub about: AboutTexts,
    pub tasks: TaskTexts,
}

/// The About dialog. The text that it copies stays in English, for the developer who reads a report.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AboutTexts {
    /// `{app}`
    pub title: Label,
    pub close: Label,
    pub copy_and_close: Label,
}

/// The indicator and the list of the background tasks.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TaskTexts {
    /// The title of the list.
    pub title: Label,
    /// The button that closes the list, for a screen reader.
    pub hide: Label,
    /// The button that cancels a task, for a screen reader. `{task}`
    pub cancel: Label,
    /// Below a task in the list that is cancelled and still runs.
    pub stopping: Label,
    /// Such a task in the indicator. `{task}`
    pub stopping_task: Label,
    /// A task in the indicator that says how far it is. `{task}`, `{progress}`
    pub progress: Label,
    /// The indicator, for a screen reader. `{task}`
    pub indicator: Label,
    /// The indicator when more tasks run than the one that it shows. `{task}`, `{count}`
    pub indicator_more: Plural,
}

/// A text with a count in it, in the forms that its language needs. The names are CLDR's, which has the
/// [rules of each language](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html): English uses `one` and
/// `other`, and Polish also `few` and `many`. For a form that is left out, `other` shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Plural {
    pub zero: Option<Label>,
    pub one: Option<Label>,
    pub two: Option<Label>,
    pub few: Option<Label>,
    pub many: Option<Label>,
    pub other: Label,
}

impl Plural {
    /// The same text for every count. To add a form: `Plural { one: Some("…".into()), ..Plural::new("…") }`.
    pub const fn new(other: &'static str) -> Plural {
        Plural { zero: None, one: None, two: None, few: None, many: None, other: Label::Borrowed(other) }
    }
}

impl AppTexts {
    /// The default texts.
    pub const ENGLISH: AppTexts = AppTexts {
        language: Label::Borrowed("en"),
        about: AboutTexts {
            title: Label::Borrowed("About {app}"),
            close: Label::Borrowed("Close"),
            copy_and_close: Label::Borrowed("Copy and Close"),
        },
        tasks: TaskTexts {
            title: Label::Borrowed("Background tasks"),
            hide: Label::Borrowed("Hide"),
            cancel: Label::Borrowed("Cancel {task}"),
            stopping: Label::Borrowed("Stopping…"),
            stopping_task: Label::Borrowed("Stopping: {task}"),
            progress: Label::Borrowed("{task}: {progress}"),
            indicator: Label::Borrowed("Background tasks: {task}"),
            indicator_more: Plural::new("Background tasks: {task}, and {count} more"),
        },
    };
}

impl Default for AppTexts {
    fn default() -> Self { AppTexts::ENGLISH }
}
/// For the field [`Texts::app`](super::Texts::app).
impl From<AppTexts> for Cow<'static, AppTexts> {
    fn from(texts: AppTexts) -> Self { Cow::Owned(texts) }
}
impl Default for AboutTexts {
    fn default() -> Self { AppTexts::ENGLISH.about }
}
impl Default for TaskTexts {
    fn default() -> Self { AppTexts::ENGLISH.tasks }
}
