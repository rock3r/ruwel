//! The fixed texts of the parts in `ruwel-app`, which an app can translate.
use super::Label;
use std::borrow::Cow;

/// The texts that the parts of `ruwel-app` show or give a screen reader, in English by default. They are in [`Texts::app`](super::Texts::app).
///
/// A word in braces is a place for a value, such as `{app}` for the app's name. The comment of each text says which it has. A translation
/// can put them in any order, and leave one out.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppTexts {
    /// The language of these texts, as a BCP 47 tag such as `it` or `pt-BR`. It chooses the form of a [`Plural`], and how numbers and dates
    /// look. The default is `en-GB`, which writes a date as "1 Mar 2026", as Ruwel always did. For "Mar 1, 2026", use `en-US`. A clock
    /// with 12 or 24 hours is the choice of the user in the system, and not of the language.
    pub language: Label,
    pub about: AboutTexts,
    pub tasks: TaskTexts,
    pub notifications: NotificationTexts,
    pub command_palette: PaletteTexts,
    pub keymap_page: KeymapTexts,
    pub shortcut_field: ShortcutFieldTexts,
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

/// The balloons, their menu, and the history of the notifications. A notification has its own title, text and actions from the app. In
/// these texts, `{notification}` is its title, or its text when it has no title.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NotificationTexts {
    /// The history, and the button that opens it.
    pub title: Label,
    /// The button while some are not read, for a screen reader. `{count}`
    pub title_unread: Plural,
    /// The history without a notification.
    pub empty: Label,
    pub clear_all: Label,
    /// In the menu of a notification: no more like this one.
    pub mute: Label,
    /// In the menu of a notification: takes it out of the history.
    pub remove: Label,
    /// The button that opens the menu, for a screen reader. `{notification}`
    pub more: Label,
    /// The button that closes a balloon, for a screen reader. `{notification}`
    pub close: Label,
    /// The kinds of notifications. A screen reader says one of them first.
    pub information: Label,
    pub warning: Label,
    pub error: Label,
    /// A balloon, for a screen reader. `{kind}`, `{notification}`
    pub balloon: Label,
    /// An entry of the history, for a screen reader. `{text}` is the title and the text. `{kind}`, `{text}`, `{time}`
    pub entry: Label,
    /// Such an entry that is not read. `{kind}`, `{text}`, `{time}`
    pub entry_unread: Label,
    /// The time of an entry that came yesterday. `{time}`
    pub yesterday: Label,
}

/// The command palette. The names of the actions and of their groups come from the app.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PaletteTexts {
    /// The search field, for a screen reader.
    pub search: Label,
    /// In the search field while it is empty.
    pub placeholder: Label,
    /// The list, for a screen reader.
    pub actions: Label,
    pub no_actions: Label,
    /// The checkbox that lists the actions that can't run too.
    pub with_disabled: Label,
}

/// The page where the user changes the keymap. In these texts, `{action}` is the title of an action, and `{shortcut}` its keys as Rune
/// writes them, such as "Ctrl+K".
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeymapTexts {
    pub search_by_name: Label,
    /// The field that searches by keys, for a screen reader.
    pub search_by_shortcut: Label,
    /// The list, for a screen reader.
    pub actions: Label,
    pub no_actions: Label,
    /// Takes back every change.
    pub reset_all: Label,
    /// An action whose shortcuts the user changed, for a screen reader.
    pub changed: Label,
    /// An action with a warning sign, for a screen reader. `{actions}`
    pub conflict: Label,
    /// Two actions have the same keys. `{shortcut}`, `{action}`
    pub same_keys: Label,
    /// The keys of this action are the start of those of the other one. `{shortcut}`, `{action}`, `{hidden}` for the keys of the other one
    pub hides: Label,
    /// The keys of the other action are the start of those of this one. `{shortcut}`, `{action}`, `{hidden_by}` for the keys of the other one
    pub hidden: Label,
    /// The button that takes a shortcut away, for a screen reader. `{shortcut}`
    pub remove: Label,
    /// The field that records a shortcut, for a screen reader. `{action}`
    pub new_shortcut: Label,
    pub add: Label,
    /// Takes back the changes to one action.
    pub reset: Label,
    /// Above the lines of the saved keymap that can't be read.
    pub unreadable: Label,
    /// Such a line. The reason is in English. `{line}` for its number, `{why}`
    pub unreadable_line: Label,
}

/// The field that records a shortcut, and its menu with the keys that leave the field.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShortcutFieldTexts {
    /// In the field while it has no shortcut.
    pub placeholder: Label,
    /// The button that opens the menu, for a screen reader.
    pub add_key: Label,
    /// The names of the keys in the menu on macOS. Elsewhere the menu has the names that Rune gives them, as the field does.
    pub return_key: Label,
    pub escape_key: Label,
    pub tab_key: Label,
    pub shift_tab_keys: Label,
    pub clear: Label,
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
        language: Label::Borrowed("en-GB"),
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
        notifications: NotificationTexts {
            title: Label::Borrowed("Notifications"),
            title_unread: Plural::new("Notifications, {count} not read"),
            empty: Label::Borrowed("Events and errors will appear here"),
            clear_all: Label::Borrowed("Clear all"),
            mute: Label::Borrowed("Don't show again"),
            remove: Label::Borrowed("Remove"),
            more: Label::Borrowed("More about {notification}"),
            close: Label::Borrowed("Close {notification}"),
            information: Label::Borrowed("Notification"),
            warning: Label::Borrowed("Warning"),
            error: Label::Borrowed("Error"),
            balloon: Label::Borrowed("{kind}: {notification}"),
            entry: Label::Borrowed("{kind}: {text}. {time}"),
            entry_unread: Label::Borrowed("Not read. {kind}: {text}. {time}"),
            yesterday: Label::Borrowed("Yesterday {time}"),
        },
        command_palette: PaletteTexts {
            search: Label::Borrowed("Search for an action"),
            placeholder: Label::Borrowed("Type the name of an action"),
            actions: Label::Borrowed("Actions"),
            no_actions: Label::Borrowed("No actions found"),
            with_disabled: Label::Borrowed("Include disabled actions"),
        },
        keymap_page: KeymapTexts {
            search_by_name: Label::Borrowed("Search by name"),
            search_by_shortcut: Label::Borrowed("Search by shortcut"),
            actions: Label::Borrowed("Actions"),
            no_actions: Label::Borrowed("No actions found"),
            reset_all: Label::Borrowed("Reset All"),
            changed: Label::Borrowed("changed"),
            conflict: Label::Borrowed("conflict with {actions}"),
            same_keys: Label::Borrowed("{shortcut} is also the shortcut of {action}. Only one runs where both can."),
            hides: Label::Borrowed("{shortcut} hides {hidden} of {action} where both can run."),
            hidden: Label::Borrowed("{shortcut} is hidden by {hidden_by} of {action} where both can run."),
            remove: Label::Borrowed("Remove {shortcut}"),
            new_shortcut: Label::Borrowed("New shortcut for {action}"),
            add: Label::Borrowed("Add"),
            reset: Label::Borrowed("Reset"),
            unreadable: Label::Borrowed("These lines of the saved keymap can't be read. They stay in it."),
            unreadable_line: Label::Borrowed("line {line}: {why}"),
        },
        shortcut_field: ShortcutFieldTexts {
            placeholder: Label::Borrowed("Press a shortcut"),
            add_key: Label::Borrowed("Add a key"),
            return_key: Label::Borrowed("Return"),
            escape_key: Label::Borrowed("Escape"),
            tab_key: Label::Borrowed("Tab"),
            shift_tab_keys: Label::Borrowed("Shift+Tab"),
            clear: Label::Borrowed("Clear"),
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
impl Default for NotificationTexts {
    fn default() -> Self { AppTexts::ENGLISH.notifications }
}
impl Default for PaletteTexts {
    fn default() -> Self { AppTexts::ENGLISH.command_palette }
}
impl Default for KeymapTexts {
    fn default() -> Self { AppTexts::ENGLISH.keymap_page }
}
impl Default for ShortcutFieldTexts {
    fn default() -> Self { AppTexts::ENGLISH.shortcut_field }
}
