//! The fixed texts of the parts in `ruwel-app`, which an app can translate.
use super::Label;
use std::{hash::{Hash, Hasher}, ops::Deref, sync::Arc};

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
    pub log_viewer: LogViewerTexts,
    pub profiler: ProfilerTexts,
    pub usage: UsageTexts,
    pub flags: FlagTexts,
    pub registry: RegistryTexts,
    pub settings: SettingsTexts,
    pub safe_mode: SafeModeTexts,
    pub updates: UpdateTexts,
    pub update_errors: UpdateErrorTexts,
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

/// The log viewer. A record shows as it is in the log file: its level, its time in UTC and its message are not translated.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LogViewerTexts {
    /// The choices of the levels to show.
    pub all_levels: Label,
    pub debug_and_up: Label,
    pub info_and_up: Label,
    pub warnings_and_errors: Label,
    pub errors: Label,
    /// The field that filters by text.
    pub filter: Label,
    pub copy: Label,
    /// The list, for a screen reader.
    pub records: Label,
    /// At the end of the row of a message with more lines than the one that it shows. `{count}`
    pub more_lines: Plural,
    /// Below the list while no record is selected.
    pub select_record: Label,
}

/// The profiler. The names of the views come from the app. In these texts, `{time}` and every other length of time is written with
/// [`milliseconds`](Self::milliseconds).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProfilerTexts {
    pub start: Label,
    pub stop: Label,
    pub slowest_frame: Label,
    pub all_frames: Label,
    /// While it records.
    pub recording: Label,
    /// Before the first recording.
    pub nothing_recorded: Label,
    /// After a recording without a frame. `profiler::frames` is a function that the developer calls.
    pub no_frames: Label,
    /// The first sentences about a recording. `{count}` frames, `{seconds}`, `{half}` and `{most}` for the time that 50% and 95% of the
    /// frames took at most, `{slowest}`
    pub summary: Plural,
    /// After the summary: the frames that came late. `{count}`, `{budget}` for how long the display shows a frame
    pub too_slow: Plural,
    /// After it, if the user did something. `{time}`
    pub after_input: Label,
    /// After it, if some frames had nothing new. `{count}`
    pub unchanged: Plural,
    /// After it, if the recording was too long. `{count}`
    pub lost: Plural,
    /// `{number}`
    pub milliseconds: Label,
    /// The timeline, for a screen reader. `{shown}` is `frame` or `average`
    pub timeline: Label,
    /// What the times are of, when one frame is selected. `{number}`, `{count}`, `{time}`
    pub frame: Label,
    /// The same for all frames. `{time}`
    pub average: Label,
    /// The parts of a frame.
    pub view: Label,
    pub layout: Label,
    pub text: Label,
    pub paint: Label,
    pub gpu: Label,
    pub other: Label,
    pub waiting: Label,
    /// The title of the list of views.
    pub slowest_views: Label,
    /// The same when one frame is selected.
    pub slowest_views_in_frame: Label,
    pub no_views: Label,
    /// The time of a view that was built more than once. `{time}`, `{count}`
    pub builds: Plural,
    /// Below the list, when it doesn't show all views. `{count}`
    pub more_views: Plural,
}

/// How much memory and CPU the app uses, in the status bar and in its tooltip. In these texts, `{memory}` is written with
/// [`megabytes`](Self::megabytes) or [`gigabytes`](Self::gigabytes), and `{share}` with [`percent`](Self::percent).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UsageTexts {
    /// In the status bar. `{memory}`, `{share}` for the part of the computer's CPU
    pub short: Label,
    /// `{memory}`
    pub memory: Label,
    /// `{busy}` of the computer's `{count}` cores, `{share}`
    pub cpu: Plural,
    /// `{number}`
    pub megabytes: Label,
    /// `{number}`
    pub gigabytes: Label,
    /// `{number}`
    pub percent: Label,
}

/// What the settings dialog and the registry say about a setting. Its name, its description and its choices come from the app. In these texts,
/// `{value}` is a value of the setting: a number as the user types it, [`on`](Self::on), [`off`](Self::off), or a text in
/// [`quoted`](Self::quoted).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlagTexts {
    /// Below a field with a value that the setting can't have. `{what}` is one of the next three texts.
    pub must_be: Label,
    pub whole_number: Label,
    /// `{min}`, `{max}`
    pub whole_number_between: Label,
    pub one_line: Label,
    /// The value of a setting with a checkbox.
    pub on: Label,
    pub off: Label,
    /// `{text}`
    pub quoted: Label,
    /// Why a change does nothing yet. `{value}`
    pub command_line: Label,
    /// The same in safe mode. `{next}` is the value after a restart. `{next}`, `{value}`
    pub command_line_after_restart: Label,
    /// `{value}`
    pub environment: Label,
    /// `{next}`, `{value}`
    pub environment_after_restart: Label,
    /// The value is from a file that a team or an installer gives.
    pub overrides_file: Label,
    /// The user changed the setting. `{value}` is the one that the app still uses.
    pub waits_for_restart: Label,
    /// The user didn't change it yet.
    pub needs_restart: Label,
    /// A value that the app can't use. `{problem}` says where it is and what is wrong, in English, as in the log.
    pub ignored: Label,
    /// After the first two of them. `{count}`
    pub more_ignored: Plural,
    /// The button that closes that message, for a screen reader.
    pub close_ignored: Label,
}

/// The registry, a page with all settings of the app.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RegistryTexts {
    /// The search field.
    pub search: Label,
    /// The list, for a screen reader.
    pub settings: Label,
    /// When the search finds nothing.
    pub no_settings: Label,
    /// The button that asks the question.
    pub reset_all: Label,
    pub question: Label,
    /// Below the question. `{count}`
    pub changes_lost: Plural,
    pub cancel: Label,
    pub reset_all_now: Label,
    /// Takes back the change of the selected setting.
    pub reset: Label,
    /// The checkbox of the selected setting.
    pub enabled: Label,
    /// The same, for a screen reader. `{setting}`
    pub setting_enabled: Label,
    /// Where a value comes from, at the end of a row.
    pub command_line: Label,
    pub environment: Label,
    pub overrides_file: Label,
    /// The same when the app uses another value than the one in the row. `{source}`, `{value}` without quotes
    pub source: Label,
    /// At the end of a row.
    pub restart_needed: Label,
    /// Below the list. `{count}`
    pub restart: Plural,
    /// `{value}`, as in [`FlagTexts`]
    pub without_change: Label,
    /// `{why}` is from the system.
    pub not_saved: Label,
}

/// The settings dialog. The names of the pages come from the app.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SettingsTexts {
    pub title: Label,
    pub cancel: Label,
    pub apply: Label,
    pub ok: Label,
    /// The search field, for a screen reader.
    pub search: Label,
    /// In the search field while it is empty.
    pub placeholder: Label,
    pub no_settings: Label,
    /// A screen reader says it after a search. `{count}`
    pub pages_found: Plural,
    /// The tree, for a screen reader.
    pub pages: Label,
    /// The line between the tree and the page, for a screen reader.
    pub resize_pages: Label,
    /// A page in the tree with a value that can't be saved, for a screen reader.
    pub wrong: Label,
    /// A page in the tree with a change, for a screen reader.
    pub changed: Label,
    /// The link that takes back the changes on the page.
    pub reset: Label,
    /// The same, for a screen reader.
    pub reset_page: Label,
    /// Before a field. `{setting}`
    pub label: Label,
    /// Why OK didn't work. `{setting}`, and `{what}` as in [`FlagTexts::must_be`]
    pub setting_must_be: Label,
    /// `{why}` is from the system.
    pub not_saved: Label,
    /// A page of the app can't save its changes. `{why}` is from the app. `{page}`, `{why}`
    pub page_not_saved: Label,
}

/// The banner of an app that is in safe mode. In these texts, `{why}` is from the system.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SafeModeTexts {
    /// The user asked for safe mode.
    pub asked: Label,
    /// The app chose safe mode after starts that failed. `{count}`
    pub failed_starts: Plural,
    pub restart_normally: Label,
    /// The link that asks the question.
    pub reset: Label,
    pub question: Label,
    pub reset_now: Label,
    pub cancel: Label,
    /// The button that closes the banner, for a screen reader.
    pub dismiss: Label,
    /// `{why}`
    pub no_restart_in_safe_mode: Label,
    /// `{why}`
    pub no_restart_without_safe_mode: Label,
    /// After the user cancelled a restart. `{why}`
    pub not_taken_back: Label,
    /// `{why}`
    pub not_reset: Label,
}

/// The dialog and the banner about a new version. In these texts, `{app}` is the name of the app, `{version}` the new version, and `{running}`
/// the one that the user has. The notes of a version come from the feed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UpdateTexts {
    pub title: Label,
    pub looking: Label,
    /// `{app}`, `{running}`
    pub newest: Label,
    /// `{app}`, `{version}`, `{running}`
    pub available: Label,
    /// `{why}` is one of [`UpdateErrorTexts`]. `{app}`, `{why}`
    pub not_checked: Label,
    /// `{app}`, `{version}`
    pub downloading: Label,
    /// Below the bar, in millions of bytes. `{done}`, `{total}`
    pub downloaded: Label,
    /// `{app}`, `{version}`
    pub preparing: Label,
    /// `{app}`, `{version}`
    pub ready: Label,
    /// `{app}`
    pub restarting: Label,
    /// `{why}` is one of [`UpdateErrorTexts`]. `{app}`, `{version}`, `{why}`
    pub not_updated: Label,
    /// The new version did not start, so the old one is back. `{version}`, `{running}`
    pub reverted: Label,
    /// The notes, for a screen reader.
    pub notes: Label,
    pub no_notes: Label,
    pub skip: Label,
    pub not_now: Label,
    pub update: Label,
    pub open_page: Label,
    pub restart: Label,
    /// Closes the dialog about a version that is ready.
    pub later: Label,
    pub try_again: Label,
    /// Stops the check or the installation.
    pub cancel: Label,
    pub in_background: Label,
    pub close: Label,
    /// The banner has one line, so its texts are short. `{version}`
    pub banner_available: Label,
    /// `{version}`
    pub banner_ready: Label,
    /// `{version}`
    pub banner_not_updated: Label,
    /// The link that opens the dialog, if the app can install the version.
    pub banner_update: Label,
    /// The same if it can't.
    pub banner_whats_new: Label,
    /// The link that says why the update failed.
    pub banner_details: Label,
    /// The button that closes the banner, for a screen reader.
    pub dismiss: Label,
}

/// Why a check for a new version or its installation failed. Most of them go into `{why}` of [`UpdateTexts::not_checked`] or
/// [`UpdateTexts::not_updated`], so they start with a small letter and have no point at the end. In these texts, `{why}` is from the
/// system, the server or the updater, in English.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UpdateErrorTexts {
    /// `{why}`
    pub no_answer: Label,
    pub not_a_list: Label,
    pub wrong_signature: Label,
    /// `{why}`
    pub wrong_list: Label,
    pub wrong_key: Label,
    /// `{id}` is the id of the other app.
    pub other_app: Label,
    /// The numbers of the two lists. `{got}`, `{seen}`
    pub older_list: Label,
    /// `{number}`
    pub two_lists: Label,
    pub expired: Label,
    /// The app can't change its own installation.
    pub cannot_change: Label,
    pub cannot_write: Label,
    /// `{version}`
    pub in_place: Label,
    pub no_package: Label,
    pub damaged: Label,
    pub not_downloaded: Label,
    /// The files of the new version are not there any more.
    pub gone: Label,
    pub not_started: Label,
    /// The folder of the updater. `{why}`
    pub updater_folder: Label,
    /// `{why}`
    pub not_restarted: Label,
    /// A whole sentence, below the notes. `{url}`, `{why}`
    pub page_not_opened: Label,
    /// The `{why}` of a link that is not safe.
    pub not_https: Label,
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

/// The two forms of English.
const fn english(one: &'static str, other: &'static str) -> Plural {
    Plural { zero: None, one: Some(Label::Borrowed(one)), two: None, few: None, many: None, other: Label::Borrowed(other) }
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
        log_viewer: LogViewerTexts {
            all_levels: Label::Borrowed("All levels"),
            debug_and_up: Label::Borrowed("Debug and up"),
            info_and_up: Label::Borrowed("Info and up"),
            warnings_and_errors: Label::Borrowed("Warnings and errors"),
            errors: Label::Borrowed("Errors"),
            filter: Label::Borrowed("Filter"),
            copy: Label::Borrowed("Copy"),
            records: Label::Borrowed("Log"),
            more_lines: english("+{count} line", "+{count} lines"),
            select_record: Label::Borrowed("Select a record to see all of its text."),
        },
        profiler: ProfilerTexts {
            start: Label::Borrowed("Start Recording"),
            stop: Label::Borrowed("Stop Recording"),
            slowest_frame: Label::Borrowed("Slowest Frame"),
            all_frames: Label::Borrowed("All Frames"),
            recording: Label::Borrowed("Recording. Do what is slow in the app, and then stop."),
            nothing_recorded: Label::Borrowed("Nothing recorded yet."),
            no_frames: Label::Borrowed("No frames were recorded. Draw something while the profiler records, and check that the app starts with profiler::frames."),
            summary: english("{count} frame in {seconds} s. Half took {half} or less, 95% {most} or less, and the slowest {slowest}.", "{count} frames in {seconds} s. Half took {half} or less, 95% {most} or less, and the slowest {slowest}."),
            too_slow: Plural::new("{count} took longer than the display shows a frame ({budget})."),
            after_input: Label::Borrowed("95% of the user's input was in a frame after {time} or less."),
            unchanged: english("{count} more frame had nothing new to draw.", "{count} more frames had nothing new to draw."),
            lost: english("{count} frame at the start didn't fit.", "{count} frames at the start didn't fit."),
            milliseconds: Label::Borrowed("{number} ms"),
            timeline: Label::Borrowed("Timeline. {shown}"),
            frame: Label::Borrowed("Frame {number} of {count}: {time}"),
            average: Label::Borrowed("All frames, on average: {time}"),
            view: Label::Borrowed("View"),
            layout: Label::Borrowed("Layout"),
            text: Label::Borrowed("Text"),
            paint: Label::Borrowed("Paint"),
            gpu: Label::Borrowed("For the GPU"),
            other: Label::Borrowed("Other work"),
            waiting: Label::Borrowed("Waiting"),
            slowest_views: Label::Borrowed("Slowest views"),
            slowest_views_in_frame: Label::Borrowed("Slowest views in this frame"),
            no_views: Label::Borrowed("Nothing that is measured was built."),
            builds: Plural::new("{time} in {count} builds"),
            more_views: english("{count} more view", "{count} more views"),
        },
        usage: UsageTexts {
            short: Label::Borrowed("{memory} · {share}"),
            memory: Label::Borrowed("Memory that only this app uses: {memory}"),
            cpu: english("CPU: {busy} of {count} core, {share} of this computer", "CPU: {busy} of {count} cores, {share} of this computer"),
            megabytes: Label::Borrowed("{number} MB"),
            gigabytes: Label::Borrowed("{number} GB"),
            percent: Label::Borrowed("{number}%"),
        },
        flags: FlagTexts {
            must_be: Label::Borrowed("It must be {what}."),
            whole_number: Label::Borrowed("a whole number"),
            whole_number_between: Label::Borrowed("a whole number from {min} to {max}"),
            one_line: Label::Borrowed("one line of text"),
            on: Label::Borrowed("true"),
            off: Label::Borrowed("false"),
            quoted: Label::Borrowed("\"{text}\""),
            command_line: Label::Borrowed("The command line sets it to {value} now. A change here acts at the next start without that."),
            command_line_after_restart: Label::Borrowed("The command line sets it to {next} after a restart. Until then the value is {value}."),
            environment: Label::Borrowed("The environment sets it to {value} now. A change here acts at the next start without that."),
            environment_after_restart: Label::Borrowed("The environment sets it to {next} after a restart. Until then the value is {value}."),
            overrides_file: Label::Borrowed("The value comes from the overrides file of the app."),
            waits_for_restart: Label::Borrowed("Restart the app to use this change. Until then the value is {value}."),
            needs_restart: Label::Borrowed("A change needs a restart of the app."),
            ignored: Label::Borrowed("Ignored {problem}."),
            more_ignored: english("{count} more value is ignored.", "{count} more values are ignored."),
            close_ignored: Label::Borrowed("Close the message"),
        },
        registry: RegistryTexts {
            search: Label::Borrowed("Search"),
            settings: Label::Borrowed("Settings"),
            no_settings: Label::Borrowed("No setting has these words."),
            reset_all: Label::Borrowed("Reset All…"),
            question: Label::Borrowed("Reset all settings?"),
            changes_lost: english("Your change of {count} setting is lost.", "Your changes of {count} settings are lost."),
            cancel: Label::Borrowed("Cancel"),
            reset_all_now: Label::Borrowed("Reset All"),
            reset: Label::Borrowed("Reset"),
            enabled: Label::Borrowed("Enabled"),
            setting_enabled: Label::Borrowed("{setting}: Enabled"),
            command_line: Label::Borrowed("Command line"),
            environment: Label::Borrowed("Environment"),
            overrides_file: Label::Borrowed("Overrides file"),
            source: Label::Borrowed("{source}: {value}"),
            restart_needed: Label::Borrowed("Restart needed"),
            restart: english("Restart the app to use {count} change.", "Restart the app to use {count} changes."),
            without_change: Label::Borrowed("Without your change it is {value}."),
            not_saved: Label::Borrowed("The change is not saved: {why}. It is lost when the app ends."),
        },
        settings: SettingsTexts {
            title: Label::Borrowed("Settings"),
            cancel: Label::Borrowed("Cancel"),
            apply: Label::Borrowed("Apply"),
            ok: Label::Borrowed("OK"),
            search: Label::Borrowed("Search settings"),
            placeholder: Label::Borrowed("Search"),
            no_settings: Label::Borrowed("No settings found"),
            pages_found: english("{count} page found", "{count} pages found"),
            pages: Label::Borrowed("Pages"),
            resize_pages: Label::Borrowed("Resize the list of pages"),
            wrong: Label::Borrowed("has a mistake"),
            changed: Label::Borrowed("changed"),
            reset: Label::Borrowed("Reset"),
            reset_page: Label::Borrowed("Reset the changes on this page"),
            label: Label::Borrowed("{setting}:"),
            setting_must_be: Label::Borrowed("{setting} must be {what}."),
            not_saved: Label::Borrowed("The settings are not saved: {why}."),
            page_not_saved: Label::Borrowed("{page}: {why}"),
        },
        safe_mode: SafeModeTexts {
            asked: Label::Borrowed("Safe mode. Your settings are not used."),
            failed_starts: english("Safe mode after {count} failed start. Your settings are not used.", "Safe mode after {count} failed starts. Your settings are not used."),
            restart_normally: Label::Borrowed("Restart Normally"),
            reset: Label::Borrowed("Reset Settings…"),
            question: Label::Borrowed("This deletes all changes that you made to the settings."),
            reset_now: Label::Borrowed("Reset and Restart"),
            cancel: Label::Borrowed("Cancel"),
            dismiss: Label::Borrowed("Dismiss"),
            no_restart_in_safe_mode: Label::Borrowed("The app can't restart in safe mode: {why}."),
            no_restart_without_safe_mode: Label::Borrowed("The app can't restart without safe mode: {why}."),
            not_taken_back: Label::Borrowed("The next start can still be like the one that you cancelled: {why}."),
            not_reset: Label::Borrowed("The settings are not reset: {why}."),
        },
        updates: UpdateTexts {
            title: Label::Borrowed("Updates"),
            looking: Label::Borrowed("Looking for updates…"),
            newest: Label::Borrowed("{app} {running} is the newest version."),
            available: Label::Borrowed("{app} {version} is available. You have {running}."),
            not_checked: Label::Borrowed("{app} can't look for updates: {why}."),
            downloading: Label::Borrowed("Downloading {app} {version}…"),
            downloaded: Label::Borrowed("{done} MB of {total} MB"),
            preparing: Label::Borrowed("Preparing {app} {version}…"),
            ready: Label::Borrowed("{app} {version} is ready. Restart {app} to use it. If you only quit {app}, it stays at the old version."),
            restarting: Label::Borrowed("Restarting {app}…"),
            not_updated: Label::Borrowed("{app} can't be updated to {version}: {why}."),
            reverted: Label::Borrowed("The update to {version} did not work. You still have {running}."),
            notes: Label::Borrowed("Release notes"),
            no_notes: Label::Borrowed("This version has no notes."),
            skip: Label::Borrowed("Skip This Version"),
            not_now: Label::Borrowed("Not Now"),
            update: Label::Borrowed("Update"),
            open_page: Label::Borrowed("Open Download Page"),
            restart: Label::Borrowed("Restart"),
            later: Label::Borrowed("Later"),
            try_again: Label::Borrowed("Try Again"),
            cancel: Label::Borrowed("Cancel"),
            in_background: Label::Borrowed("Continue in Background"),
            close: Label::Borrowed("Close"),
            banner_available: Label::Borrowed("Version {version} is available."),
            banner_ready: Label::Borrowed("Version {version} is ready."),
            banner_not_updated: Label::Borrowed("The update to {version} failed."),
            banner_update: Label::Borrowed("Update…"),
            banner_whats_new: Label::Borrowed("What's New…"),
            banner_details: Label::Borrowed("Details…"),
            dismiss: Label::Borrowed("Dismiss"),
        },
        update_errors: UpdateErrorTexts {
            no_answer: Label::Borrowed("the server for updates did not answer: {why}"),
            not_a_list: Label::Borrowed("the file is not a list of versions"),
            wrong_signature: Label::Borrowed("the signature of the list of versions is wrong"),
            wrong_list: Label::Borrowed("the list of versions has an error: {why}"),
            wrong_key: Label::Borrowed("the text is not a key"),
            other_app: Label::Borrowed("the list of versions is for \"{id}\""),
            older_list: Label::Borrowed("the list of versions has number {got}, and an earlier one had {seen}"),
            two_lists: Label::Borrowed("there are two lists of versions with the number {number}"),
            expired: Label::Borrowed("the list of versions is too old"),
            cannot_change: Label::Borrowed("the app can't change this installation"),
            cannot_write: Label::Borrowed("the app can't write to its own folder"),
            in_place: Label::Borrowed("version {version} is in its place already. Close the app and open it again"),
            no_package: Label::Borrowed("there is no package for this computer"),
            damaged: Label::Borrowed("the download is damaged, or it is another file"),
            not_downloaded: Label::Borrowed("the download did not work"),
            gone: Label::Borrowed("the new version is gone"),
            not_started: Label::Borrowed("the updater did not start. Close the app and open it again before you try once more"),
            updater_folder: Label::Borrowed("the updater can't write to its folder: {why}"),
            not_restarted: Label::Borrowed("{why}. Close the app and open it again before you try once more"),
            page_not_opened: Label::Borrowed("The page {url} can't be opened: {why}."),
            not_https: Label::Borrowed("only a link that starts with https is safe"),
        },
    };
}

impl Default for AppTexts {
    fn default() -> Self { AppTexts::ENGLISH }
}

/// The [`AppTexts`] of a theme. Make it with `.into()`. It is a pointer, and a clone is cheap: a function can have many copies of a theme
/// on the stack, and there are hundreds of texts.
#[derive(Clone, Debug)]
pub struct SharedAppTexts(Source);
#[derive(Clone, Debug)]
enum Source { Fixed(&'static AppTexts), Shared(Arc<AppTexts>) }

impl SharedAppTexts {
    /// The default texts.
    pub const ENGLISH: SharedAppTexts = SharedAppTexts(Source::Fixed(&AppTexts::ENGLISH));
}
/// The texts count, and not where they are.
impl PartialEq for SharedAppTexts {
    fn eq(&self, other: &Self) -> bool { **self == **other }
}
impl Eq for SharedAppTexts {}
impl Hash for SharedAppTexts {
    fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) }
}
impl Default for SharedAppTexts {
    fn default() -> Self { SharedAppTexts::ENGLISH }
}
impl From<AppTexts> for SharedAppTexts {
    fn from(texts: AppTexts) -> Self { SharedAppTexts(Source::Shared(Arc::new(texts))) }
}
impl Deref for SharedAppTexts {
    type Target = AppTexts;
    fn deref(&self) -> &AppTexts { match &self.0 { Source::Fixed(texts) => texts, Source::Shared(texts) => texts } }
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
impl Default for LogViewerTexts {
    fn default() -> Self { AppTexts::ENGLISH.log_viewer }
}
impl Default for ProfilerTexts {
    fn default() -> Self { AppTexts::ENGLISH.profiler }
}
impl Default for UsageTexts {
    fn default() -> Self { AppTexts::ENGLISH.usage }
}
impl Default for FlagTexts {
    fn default() -> Self { AppTexts::ENGLISH.flags }
}
impl Default for RegistryTexts {
    fn default() -> Self { AppTexts::ENGLISH.registry }
}
impl Default for SettingsTexts {
    fn default() -> Self { AppTexts::ENGLISH.settings }
}
impl Default for SafeModeTexts {
    fn default() -> Self { AppTexts::ENGLISH.safe_mode }
}
impl Default for UpdateTexts {
    fn default() -> Self { AppTexts::ENGLISH.updates }
}
impl Default for UpdateErrorTexts {
    fn default() -> Self { AppTexts::ENGLISH.update_errors }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{Theme, theme::Texts};

    /// Copies of a theme on the stack made a test thread of 2 MB overflow, when a theme had all these texts in it.
    #[test]
    fn a_theme_only_points_to_the_texts_of_the_app() {
        assert_eq!(size_of::<SharedAppTexts>(), 2 * size_of::<usize>());
        let mut theme = Theme::light();
        theme.texts.app = AppTexts { language: "it".into(), ..AppTexts::ENGLISH }.into();
        let copy = theme.clone();
        assert!(std::ptr::eq(&*theme.texts.app, &*copy.texts.app), "a clone has the same texts, and no copy of them");
        assert_eq!(copy.texts.app.language, "it");
    }

    #[test]
    fn a_theme_with_the_same_texts_from_the_app_is_the_same_theme() {
        let own = |language: &'static str| Texts { app: AppTexts { language: language.into(), ..AppTexts::ENGLISH }.into(), ..Texts::ENGLISH };
        let theme = |texts| Theme::light().with_texts(texts);
        let english = theme(Texts::ENGLISH);
        assert!(theme(own("en-GB")) == english && theme(own("en-GB")).generation == english.generation);
        assert!(theme(own("it")) != english && theme(own("it")).generation != english.generation);
    }
}
