//! The fixed texts of the components, which an app can translate.
use crate::ruwel::Label;

mod app;
pub use app::{AboutTexts, AppTexts, BugReportErrorTexts, BugReportTexts, FlagTexts, InternalErrorTexts, KeymapTexts, LogViewerTexts, NotificationTexts, PaletteTexts, Plural, ProfilerTexts, RegistryTexts, SafeModeTexts, ScreenshotTexts, SettingsTexts, SharedAppTexts, ShortcutFieldTexts, TaskTexts, UpdateErrorTexts, UpdateTexts, UsageTexts};

/// The texts that the components show or give a screen reader and that an app doesn't pass itself, in English by default.
/// They are in [`Theme::texts`](super::Theme::texts); see [`Theme::with_texts`](super::Theme::with_texts).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Texts {
    /// The menus of a text field and of a text that people can select.
    pub cut: Label,
    pub copy: Label,
    pub copy_as_markdown: Label,
    pub paste: Label,
    pub select_all: Label,
    /// The link of a banner that opens the menu with the links that it doesn't show.
    pub banner_more: Label,
    /// What a screen reader says for the icon of each kind of banner.
    pub banner_information: Label,
    pub banner_success: Label,
    pub banner_warning: Label,
    pub banner_error: Label,
    /// What an empty search field shows, if the app sets no placeholder.
    pub search_placeholder: Label,
    /// The search field's buttons, for a screen reader.
    pub search_history: Label,
    pub search_clear: Label,
    /// The button that closes a tab, for a screen reader.
    pub close_tab: Label,
    /// The arrow of a split button, for a screen reader.
    pub show_menu: Label,
    /// The arrow of a closed and of an open node of a tree, for a screen reader.
    pub expand: Label,
    pub collapse: Label,
    /// The title above each kind of alert in a Markdown text.
    pub alert_note: Label,
    pub alert_tip: Label,
    pub alert_important: Label,
    pub alert_warning: Label,
    pub alert_caution: Label,
    /// The texts of the parts in `ruwel-app`. Only an app that uses it needs them.
    pub app: SharedAppTexts,
}

impl Texts {
    /// The default texts.
    pub const ENGLISH: Texts = Texts {
        cut: Label::Borrowed("Cut"),
        copy: Label::Borrowed("Copy"),
        copy_as_markdown: Label::Borrowed("Copy as Markdown"),
        paste: Label::Borrowed("Paste"),
        select_all: Label::Borrowed("Select all"),
        banner_more: Label::Borrowed("More"),
        banner_information: Label::Borrowed("Information"),
        banner_success: Label::Borrowed("Success"),
        banner_warning: Label::Borrowed("Warning"),
        banner_error: Label::Borrowed("Error"),
        search_placeholder: Label::Borrowed("Search"),
        search_history: Label::Borrowed("Search History"),
        search_clear: Label::Borrowed("Clear"),
        close_tab: Label::Borrowed("Close tab"),
        show_menu: Label::Borrowed("Show menu"),
        expand: Label::Borrowed("Expand"),
        collapse: Label::Borrowed("Collapse"),
        alert_note: Label::Borrowed("Note"),
        alert_tip: Label::Borrowed("Tip"),
        alert_important: Label::Borrowed("Important"),
        alert_warning: Label::Borrowed("Warning"),
        alert_caution: Label::Borrowed("Caution"),
        app: SharedAppTexts::ENGLISH,
    };
}

impl Default for Texts {
    fn default() -> Self { Texts::ENGLISH }
}
