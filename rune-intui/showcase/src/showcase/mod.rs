//! Ruwel showcase: a few Int UI components on Rune, laid out like the Components view of Jewel's
//! standalone sample. Runs natively (`cargo run --bin showcase`) and in the browser (the wasm
//! `start` export in lib.rs).
//!
//! `../hot.sh` runs it with Rune's hot reload: an edit to the body of a free function here, such
//! as `demo` or `view`, patches the open window and keeps `App`. An edit to `App`, its `impl`
//! blocks or a signature cannot patch, so hot.sh restarts the showcase. See docs/HOT_RELOAD.md.

use crate::ruwel::theme::{AboutTexts, AppTexts, BugReportErrorTexts, BugReportTexts, FlagTexts, InternalErrorTexts, KeymapTexts, LogViewerTexts, NotificationTexts, PaletteTexts, Plural, ProfilerTexts, RegistryTexts, SafeModeTexts, ScreenshotTexts, SettingsTexts, ShortcutFieldTexts, TaskTexts, UpdateErrorTexts, UpdateTexts, Texts, UsageTexts};
use crate::ruwel::{TabActions, TabItem, TabKind, TabStripKeys, tab_strip, HasScrolls, ScrollKeys, Scrolls, horizontally_scrollable_container, vertically_scrollable_container, Panes, SplitKeys, horizontal_split_layout, ButtonKind, BannerIcon, BannerKind, BannerLink, badge, clickable_badge, horizontal_progress_bar, indeterminate_horizontal_progress_bar, circular_progress_indicator, circular_progress_indicator_big, default_banner, inline_banner, DividerLook, info_text, group_header, Orientation, divider, divider_with, HasIx, Icons, Ix, Theme, TitleBarScope, ToggleableState, bare_checkbox, bare_radio, button, chip, icon_action_button, icon_button, selectable_icon_action_button,
            toggleable_chip, radio_button_chip, segmented_control, slider, toggleable_icon_action_button, checkbox, external_link, interactive, link,
            memo_pure, radio, text_field, track_hover, ComboBoxProps, combo_box, combo_box_popup, ListComboBoxProps, ListComboState, list_combo_box, list_combo_box_popup, title_bar_with_style, track_window_activation, tri_state_checkbox, view_pass,
            TooltipState, icon_action_tooltip_placement, tooltip_area, tooltip_popup, tooltip_text};
use crate::ruwel::icons::{AllIconsKeys, IconKey};
use crate::ruwel::IconButtonKind;
use crate::ruwel::menu_bar::{BarEntry, BarItem, BarMenu, MenuBarState};
use crate::ruwel::text_field::{Outline, TextArea, TextField};
use crate::ruwel::search_text_field::{SearchKeys, SearchTextField};
use crate::ruwel::popup::{self, PopupHandlers, PopupPlacement, PopupProperties};
use crate::about::{self, AboutPage};
use crate::actions::{self, ActionsPage, HasActionsPage};
use crate::background_tasks::{self, TasksPage};
use crate::bug_report::{self, BugReportPage};
use crate::log_viewer::{self, LogPage};
use crate::notifications::{self, NotificationsPage};
use crate::registry::{self, RegistryPage};
use crate::tracing::{self, TracingPage};
use crate::profiler::{self, ProfilerPage};
use crate::usage::{self, UsagePage};
use crate::updates::{self, UpdatesPage};
use crate::settings::{self, HasSettingsPage, SettingsPage};
use rune::{Align, Side, AppSpec, Chrome, Color, Cx, El, Family, TextEdit, TextStyle, col, el, row, text};

pub mod animated_section;
pub mod icons;
pub mod image_loading;
pub mod images;
pub mod markdown;
pub mod media;
#[cfg(target_arch = "wasm32")]
pub mod media_web_check;
pub mod skeleton;
pub mod typography;

const SECTIONS: [&str; 49] = ["Buttons", "Checkboxes", "Radio buttons", "Links", "Sliders", "Text fields", "Icons", "Icon patching", "Theme icons", "Icon layout", "Icon paint", "Icon layers", "Icon shapes", "Icon stroke", "Icon keys", "Icon animation", "Layout", "Scrolling", "Lists", "Speed search", "Popups", "Combo boxes", "Menus", "Split buttons", "Tooltips", "Context menus", "Got It", "Runtime list", "Typography", "Dialogs", "Media", "Image loading", "Animated section", "Images", "Markdown", "Log viewer", "About", "Actions", "Bug report", "Background tasks", "Registry", "Notifications", "Keymap", "Memory and CPU", "Settings", "Skeleton loading", "Tracing", "Profiler", "Updates"];
const H1: TextStyle = TextStyle { size: 20.0, weight: 600.0, family: Family::Sans, line_height: 24.0, ..TextStyle::new(20.0, 600.0) };

/// Jewel standalone's theme cycle: Light (dark header) -> Light with light header -> Dark.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Mode { #[default] Light, LightHeader, Dark }

pub(crate) struct App {
    ix: Ix,
    /// The menu bar, the system's on macOS (#540).
    menu_bar: MenuBarState<App>,
    /// The Menus page's own bar, in the window on every platform.
    sample_bar: MenuBarState<App>,
    sample_toolbar: bool,
    icons: Option<Icons>,
    mode: Mode,
    section: usize,
    clicks: u32,
    /// The file the Buttons page's row of keys built at run time opened last.
    opened_file: Option<usize>,
    /// The two options under "Select all", then the checkbox without a label.
    checks: [bool; 3],
    /// The Checkboxes page's checkbox with styled text in its slot.
    styled_check: bool,
    /// The Checkboxes page's checkbox with matched text in its label (#552).
    matched_check: bool,
    /// The Checkboxes page's animated section (#443, #667).
    reveal: crate::ruwel::AnimatedSectionState,
    /// The Animated section page's sections (#667).
    animated: animated_section::AnimatedSections,
    skeleton: skeleton::SkeletonPage,
    reveal_logs: bool,
    /// The Checkboxes page's on/off button.
    switched: bool,
    choice: usize,
    /// The selected radio button of the group without labels.
    bare_choice: usize,
    /// The selected view of the selectable icon buttons, and whether the toggleable one is on.
    view: usize,
    pinned: bool,
    /// The same, for the icon action buttons.
    action_view: usize,
    action_pinned: bool,
    /// The selected radio chip, and whether the toggleable chip is on.
    period: usize,
    chip_bold: bool,
    /// The selected button of the segmented control.
    segment: usize,
    /// The continuous slider's value, from 0 to 100, and the stepped slider's, from 0 to 1.
    volume: f32,
    zoom: f32,
    link_clicks: u32,
    /// Whether the components' own texts are in Italian.
    italian: bool,
    name: TextEdit,
    /// The text menu of the Text fields and the Markdown page (`ruwel::text_context_menu`).
    text_menu: crate::ruwel::text_context_menu::TextMenuState<App>,
    locked: TextEdit,
    /// The read-only field of the text fields page.
    read_only: TextEdit,
    /// The validated field of the text fields page: its outline is the error one while the text has no `@`.
    email: TextEdit,
    /// The address last submitted with Return in the validated field.
    email_sent: Option<String>,
    /// The text fields page's search field, with a search icon before it and a clear button after.
    filter: TextEdit,
    /// How often the user changed the Text fields page's notes.
    notes_changes: u32,
    /// The Text fields page's search text field, and how often it asked for its history.
    search: TextEdit,
    history_asks: u32,
    history_open: bool,
    search_clears: u32,
    /// The text fields page's text area.
    notes: TextEdit,
    /// The text fields page's field with the warning outline.
    warned: TextEdit,
    /// The Speed search page's query.
    query: TextEdit,
    /// The Icon animation page's deferred icon, made once so its work runs once.
    deferred: crate::ruwel::icons::DeferredIcon,
    /// The Layout page's split layout: the first pane's share.
    split: f32,
    /// The Scrolling page's scrollable containers.
    scrolls: Scrolls,
    /// The Scrolling page's tab strips: the selected tab of each, and the tabs still open in the first.
    tab: [usize; 2],
    open_tabs: Vec<usize>,
    /// The Lists page: a long list that selects many rows, and a short one that selects one.
    files: crate::ruwel::selectable_list::SelectableList,
    branches: crate::ruwel::selectable_list::SelectableList,
    /// The Lists page's tree, and the last element it reported a double click on.
    project: crate::ruwel::lazy_tree::LazyTree,
    opened: Option<String>,
    /// The Popups page: whether its popup is open, and the item last picked in it.
    menu_open: bool,
    picked: Option<&'static str>,
    /// The Menus page: whether its menu is open, its open submenus, and the item last picked in it.
    edit: crate::ruwel::menu::MenuButtonState,
    edit_picked: Option<&'static str>,
    /// The Context menus page: where its menu was opened in the area, if it is open, its state,
    /// and the item last picked in it.
    ctx_at: Option<(f32, f32)>,
    ctx_menu: crate::ruwel::menu::MenuState,
    ctx_picked: Option<&'static str>,
    /// The Got It page: whether its tooltip is open, and what was picked in it last, and whether its
    /// timed tooltip is open, with its timeout's state.
    got_it_open: bool,
    got_it_picked: Option<&'static str>,
    got_it_timed_open: bool,
    /// The Got It page's rich tip: open, and which of code, icon, bold, link and browser link its
    /// body has.
    got_it_rich_open: bool,
    got_it_rich: [bool; 7],
    /// The rich tip's image, decoded once.
    got_it_image: Option<crate::ruwel::got_it::GotItImage>,
    got_it_timed: crate::ruwel::got_it::GotItState,
    /// The Split buttons page: whether Run's menu is open, its state, and what was run last.
    run_open: bool,
    /// The Links page's dropdown link: whether its menu is open, its state, and the order chosen.
    sort_open: bool,
    sort_menu: crate::ruwel::menu::MenuState,
    sort_by: &'static str,
    /// The Layout page's banner with four link actions: whether its More menu is open, and its state.
    bn_more_open: bool,
    bn_more_menu: crate::ruwel::menu::MenuState,
    run_menu: crate::ruwel::menu::MenuState,
    ran: Option<&'static str>,
    /// The Combo boxes page: whether its list is open, and the day chosen in it.
    combo_open: bool,
    /// The Combo boxes page's third one, whose popup has a height limit: whether it is open, and the hour chosen.
    hour_open: bool,
    hour: usize,
    combo_choice: usize,
    /// The Combo boxes page's list combo box.
    fruit: ListComboState,
    /// The Speed search page's list of files, and the search a user types into it.
    search_files: crate::ruwel::selectable_list::SelectableList,
    file_search: crate::ruwel::speed_search::SpeedSearch,
    /// The Speed search page's tree, and the search a user types into it.
    search_tree: crate::ruwel::lazy_tree::LazyTree,
    tree_search: crate::ruwel::speed_search::SpeedSearch,
    /// The Tooltips page: one tooltip area's state per control, in the order of `TIPS`.
    tips: [TooltipState; TIPS.len()],
    /// The Runtime list page's tasks, built at run time (#527), and the id the next one takes.
    tasks: Vec<Task>,
    /// Whether the Typography page shows its long text.
    typography_long: bool,
    /// The Popups page's second window, and the menu in it.
    second: Option<rune::WindowHandle>,
    second_menu: crate::ruwel::menu::MenuButtonState,
    /// The Dialogs page: whether its dialog is open, and how it closed last.
    dialog_open: bool,
    dialog_result: Option<&'static str>,
    /// The Dialogs page's Options dialog (#662): whether it is open, its list combo box, its menu
    /// button, and the menu item picked last.
    options_open: bool,
    options_list: ListComboState,
    options_menu: crate::ruwel::menu::MenuButtonState,
    options_picked: Option<&'static str>,
    next_task: u32,
    /// Shared window waker from setup, used to initialize the Media page lazily.
    waker: Option<rune::Waker>,
    /// The Media page: animated images, video player, and thumbnail filmstrip.
    media: Option<media::MediaState>,
    /// The Image loading page: its loader, three slots and event log.
    image_loading: image_loading::ImageLoadingState,
    images: images::ImagesState,
    markdown: markdown::MarkdownPage,
    log_page: LogPage,
    about: AboutPage,
    actions_page: ActionsPage<App>,
    bug_report: BugReportPage,
    tasks_page: TasksPage<App>,
    registry_page: RegistryPage,
    notifications_page: NotificationsPage<App>,
    usage_page: UsagePage,
    tracing_page: TracingPage,
    profiler_page: ProfilerPage,
    updates_page: UpdatesPage,
    settings_page: SettingsPage<App>,
    /// The Layout Inspector (`Ctrl+Alt+Click`, `F12`, or `--inspector`).
    inspector: crate::ruwel::inspector::Inspector,
}

/// A task on the Runtime list page: its id, which keys its row's controls, its name and whether it
/// is done.
struct Task { id: u32, name: String, done: bool }

impl Default for App {
    fn default() -> Self {
        App { ix: Ix::tracking_activation(), menu_bar: MenuBarState::default(), sample_bar: MenuBarState::default(), sample_toolbar: true, icons: None, mode: Mode::Light, section: 0, clicks: 0, checks: [true, false, false], styled_check: false, matched_check: true, italian: false, reveal: Default::default(), animated: Default::default(), skeleton: Default::default(), reveal_logs: false, switched: true, choice: 0, bare_choice: 0, view: 0, pinned: false, action_view: 0, action_pinned: true, period: 0, chip_bold: true, segment: 0, volume: 40.0, zoom: 0.5, link_clicks: 0, opened_file: None,
              name: TextEdit::new(""), text_menu: Default::default(), locked: TextEdit::new("Disabled value"), read_only: TextEdit::new("Selectable text"), email: TextEdit::new("name.example.com"), email_sent: None, filter: TextEdit::new("menu"), search: TextEdit::new(""), history_asks: 0, history_open: false, search_clears: 0, notes: TextEdit::new("Return breaks the line.\nTab types a tab."), notes_changes: 0, warned: TextEdit::new("Unusual value"), query: TextEdit::new("gcu"), deferred: icons::slow_icon(), split: 0.4, scrolls: Scrolls::default(), tab: [0, 0], open_tabs: (0..8).collect(),
              files: showcase_files(), branches: showcase_branches(), project: showcase_project(), opened: None, menu_open: false, picked: None, edit: Default::default(), edit_picked: None,
              ctx_at: None, ctx_menu: Default::default(), ctx_picked: None, got_it_open: false, got_it_picked: None, got_it_timed_open: false, got_it_timed: Default::default(), got_it_rich_open: false, got_it_rich: [true, true, false, false, true, false, true],
              got_it_image: crate::ruwel::got_it::GotItImage::png("sc_got_it_rich_image", include_bytes!(concat!(env!("OUT_DIR"), "/got_it_image.png")),
                  Some("A sample image"), true),
              run_open: false, run_menu: Default::default(), ran: None,
              sort_open: false, sort_menu: Default::default(), sort_by: "name", bn_more_open: false, bn_more_menu: Default::default(), combo_open: false, hour_open: false, hour: 9, combo_choice: 0, fruit: ListComboState::default(),
              search_files: showcase_search_files(), file_search: Default::default(),
              search_tree: showcase_search_tree(), tree_search: Default::default(), tips: Default::default(),
              tasks: ["Write the spec", "Review the patch", "Run the gate"].iter().enumerate()
                  .map(|(i, n)| Task { id: i as u32 + 1, name: n.to_string(), done: i == 0 }).collect(),
              next_task: 4,
              typography_long: false,
              second: None, second_menu: Default::default(),
              dialog_open: false, dialog_result: None,
              waker: None,
              media: None,
              options_open: false, options_list: ListComboState::default(), options_menu: Default::default(), options_picked: None,
              image_loading: Default::default(),
              images: Default::default(),
              markdown: Default::default(),
              log_page: Default::default(),
              about: Default::default(),
              actions_page: Default::default(),
              bug_report: Default::default(),
              tasks_page: Default::default(),
              usage_page: Default::default(),
              tracing_page: Default::default(),
              profiler_page: Default::default(),
              updates_page: Default::default(),
              registry_page: Default::default(),
              notifications_page: Default::default(),
              settings_page: Default::default(),
              inspector: crate::ruwel::inspector::Inspector::default() }
    }
}

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl crate::ruwel::inspector::HasInspector for App {
    fn inspector(&self) -> &crate::ruwel::inspector::Inspector { &self.inspector }
    fn inspector_mut(&mut self) -> &mut crate::ruwel::inspector::Inspector { &mut self.inspector }
}
impl crate::ruwel::text_context_menu::HasTextMenu for App {
    fn text_menu(&self) -> &crate::ruwel::text_context_menu::TextMenuState<App> { &self.text_menu }
    fn text_menu_mut(&mut self) -> &mut crate::ruwel::text_context_menu::TextMenuState<App> { &mut self.text_menu }
}
impl HasActionsPage for App {
    fn actions_page(&self) -> &ActionsPage<App> { &self.actions_page }
    fn actions_page_mut(&mut self) -> &mut ActionsPage<App> { &mut self.actions_page }
}
impl HasSettingsPage for App {
    fn settings_page(&self) -> &SettingsPage<App> { &self.settings_page }
    fn settings_page_mut(&mut self) -> &mut SettingsPage<App> { &mut self.settings_page }
}
/// The Text fields page with the name field's text menu open, as a right press on "Ada" in
/// "Ada Lovelace" leaves it: the word selected, the field unfocused.
fn text_menu_scene(s: &mut App, mode: Mode) {
    s.section = TEXT_FIELDS;
    s.mode = mode;
    s.name = TextEdit::new("Ada Lovelace");
    s.name.set_selection(0, 3);
    s.text_menu = crate::ruwel::text_context_menu::TextMenuState {
        open: Some(crate::ruwel::text_context_menu::OpenTextMenu { keys: NAME_KEYS, at: TEXT_MENU_AT, selected: true, target: crate::ruwel::text_context_menu::TextMenuTarget::Field { edit: std::rc::Rc::new(name_edit), focused: false } }),
        ..Default::default()
    };
    popup::opened(s, NAME_KEYS.menu);
}
/// Where the scene's right press went down, in window points: on "Ada".
const TEXT_MENU_AT: (f32, f32) = (222.0, 127.0);

/// The Text fields page's name field, with Jewel's text menu.
const NAME_KEYS: crate::ruwel::text_context_menu::TextMenuKeys = crate::ruwel::text_context_menu::TextMenuKeys {
    field: crate::ruwel::UiKey::lit("tf_name"), menu: crate::ruwel::UiKey::lit("tf_name_menu"), cut: crate::ruwel::UiKey::lit("tf_name_cut"), copy: crate::ruwel::UiKey::lit("tf_name_copy"), paste: crate::ruwel::UiKey::lit("tf_name_paste"), select_all: crate::ruwel::UiKey::lit("tf_name_select_all"),
};
impl HasScrolls for App {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}

/// The text fields page's search field: Jewel's leading and trailing slots, with a search icon and,
/// while there is text, a clear button that empties the field.
fn filter_field(s: &App, t: &Theme, scale: f32) -> El {
    let dark = s.mode == Mode::Dark;
    let icon = |path: &str| s.icons.as_ref().map(|i| i.icon(path, dark, 16.0, scale)).unwrap_or_else(|| el().size(16.0, 16.0));
    let mut f = TextField::new("tf_filter").placeholder("Filter").leading(row().pr(8.0).child(icon("expui/general/search.svg")));
    if !s.filter.text.is_empty() {
        let clear = row().key("tf_filter_clear").role("button").label("Clear").focusable(true).pl(8.0).child(icon("expui/general/closeSmall.svg"))
            .on_press(|s: &mut App| s.filter = TextEdit::new(""));
        f = f.trailing(clear);
    }
    f.on_edit(|s: &mut App| &mut s.filter)
        .on_key_preview(|s: &mut App, k, _| {
            let clears = k.key == rune::Key::Escape && !s.filter.text.is_empty();
            if clears { s.filter.clear(); }
            clears
        })
        .view(s, t, &s.filter)
}

/// The Text fields page's search text field's keys: its buttons' keys derive from the field's (#494).
const SEARCH_KEYS: SearchKeys = SearchKeys { field: "tf_search", clear: "tf_search.clear", history: "tf_search.search_history" };

fn name_edit(s: &mut App) -> &mut TextEdit { &mut s.name }
fn locked_edit(s: &mut App) -> &mut TextEdit { &mut s.locked }
fn query_edit(s: &mut App) -> &mut TextEdit { &mut s.query }

/// The state of "Select all": on when both options are, off when neither is, else indeterminate.
fn all_state(checks: &[bool; 3]) -> ToggleableState {
    match (checks[0], checks[1]) { (true, true) => ToggleableState::On, (false, false) => ToggleableState::Off, _ => ToggleableState::Indeterminate }
}

/// A selectable or toggleable icon button as Jewel's sample builds one: its icon in the content
/// slot, with the `Selected` hint and the selectable foreground's stroke.
#[allow(clippy::too_many_arguments)]
fn selectable_slot_button(s: &App, t: &Theme, icons: &Icons, scale: f32, key: &'static str, label: &'static str, icon: IconKey,
                          kind: IconButtonKind, on_click: impl Fn(&mut App) + 'static) -> El {
    crate::ruwel::IconButton::new(key, label).kind(kind)
        .content(|c| crate::ruwel::IconButton::<App>::slot_icon_selectable(c, icons, icon, 16.0, scale))
        .on_click(on_click).view(s, t, icons, scale)
}

fn times(what: &str, n: u32) -> String { format!("{what} {n} {}", if n == 1 { "time" } else { "times" }) }

fn caption(t: &Theme, s: String) -> El { text(s).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info) }

/// The notes text area's keys: the area, its scrollable content and its scrollbar.
const NOTES_KEYS: ScrollKeys = ScrollKeys { container: crate::ruwel::UiKey::lit("tf_notes"), content: crate::ruwel::UiKey::lit("tf_notes_content"), scrollbar: crate::ruwel::UiKey::lit("tf_notes_scrollbar") };

/// The page of the section shown. `edit_button` is the Menus page's Edit button, which `page`
/// builds with its menu (`edit_menu_button`).
fn demo(s: &App, cx: &Cx<App>, t: &Theme, scale: f32, edit_button: Option<El>, sample_bar: Option<El>) -> El {
    let body = col().gap(12.0);
    // The window's icons exist from setup on; before it, the checkboxes and radios draw empty cells.
    let none;
    let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
    match s.section {
        0 => body
            .child(row().gap(8.0)
                .child(button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks += 1))
                .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks += 1)))
            .child(row().gap(8.0)
                .child(button(s, t, "ok_off", "OK", ButtonKind::Default, false, |_| {}))
                .child(button(s, t, "cancel_off", "Cancel", ButtonKind::Outlined, false, |_| {})))
            // Buttons keyed at run time from the app's data (#525): each key is ("open", i), "open_i".
            .child(row().gap(8.0).center_y()
                .children(["a.md", "b.md", "c.md"].iter().enumerate().map(|(i, name)|
                    button(s, t, ("open", i), format!("Open {name}"), ButtonKind::Outlined, true, move |s: &mut App| s.opened_file = Some(i))))
                .child(caption(t, match s.opened_file { Some(i) => format!("Run-time keys: opened {}", i + 1), None => "Run-time keys".into() })))
            .child(row().gap(8.0).center_y()
                .child(button(s, t, "slim_ok", "OK", ButtonKind::SlimDefault, true, |s| s.clicks += 1))
                .child(button(s, t, "slim_cancel", "Cancel", ButtonKind::SlimOutlined, true, |s| s.clicks += 1))
                .child(caption(t, "Slim buttons (DefaultSlimButton, OutlinedSlimButton)".into())))
            // A button whose content is a slot (#440): a spinner beside its label, in its content colour.
            .child(row().gap(8.0).center_y()
                .child(crate::ruwel::button::button_with(s, t, "installing", "Installing", ButtonKind::Outlined, false, |_| {},
                    |c| row().gap(6.0).center_y().child(circular_progress_indicator(t)).child(c.text("Installing…"))))
                .child(caption(t, "A spinner in a button slot".into())))
            .child(row().gap(8.0).center_y()
                .child(icon_button(s, t, icons, scale, "ib_settings", "Settings", AllIconsKeys::General::Settings, true, |s| s.clicks += 1))
                .child(icon_button(s, t, icons, scale, "ib_refresh", "Refresh", AllIconsKeys::Actions::Refresh, true, |s| s.clicks += 1))
                .child(icon_button(s, t, icons, scale, "ib_run_off", "Run", AllIconsKeys::Actions::Execute, false, |_| {}))
                .child(caption(t, "Icon buttons (IconButton), the last one disabled".into())))
            // An icon button built with its content in a slot (#516): an icon beside a label.
            .child(row().gap(8.0).center_y()
                .child(crate::ruwel::IconButton::new("ib_new", "New file").content(|c| row().gap(4.0).center_y()
                    .child(crate::ruwel::IconButton::<App>::slot_icon(c, icons, AllIconsKeys::General::Add, 16.0, scale)).child(c.text("New file")))
                    .on_click(|s: &mut App| s.clicks += 1).view(s, t, icons, scale))
                .child(caption(t, "An icon button slot with a label".into())))
            // As Jewel's sample, the icon is the content of the slot, drawn with the `Selected` hint and
            // stroked in the selectable (or toggleable) foreground: white on the selected blue.
            .child(row().gap(8.0).center_y()
                .child(selectable_slot_button(s, t, icons, scale, "sib_list", "Show as list", AllIconsKeys::Actions::ListFiles,
                    IconButtonKind::Selectable(s.view == 0), |s| s.view = 0))
                .child(selectable_slot_button(s, t, icons, scale, "sib_tree", "Show as tree", AllIconsKeys::Actions::ShowAsTree,
                    IconButtonKind::Selectable(s.view == 1), |s| s.view = 1))
                .child(selectable_slot_button(s, t, icons, scale, "tib_pin", "Pin", AllIconsKeys::General::Pin,
                    IconButtonKind::Toggleable(s.pinned), |s| s.pinned = !s.pinned))
                .child(caption(t, "Selectable and toggleable icon buttons".into())))
            .child(row().gap(8.0).center_y()
                .child(icon_action_button(s, t, icons, scale, "iab_settings", "Settings", AllIconsKeys::General::Settings, true, |s| s.clicks += 1))
                .child(selectable_icon_action_button(s, t, icons, scale, "siab_list", "Show as list", AllIconsKeys::Actions::ListFiles,
                    s.action_view == 0, true, |s| s.action_view = 0))
                .child(selectable_icon_action_button(s, t, icons, scale, "siab_tree", "Show as tree", AllIconsKeys::Actions::ShowAsTree,
                    s.action_view == 1, true, |s| s.action_view = 1))
                .child(toggleable_icon_action_button(s, t, icons, scale, "tiab_pin", "Pin", AllIconsKeys::General::Pin, s.action_pinned, true,
                    |s| s.action_pinned = !s.action_pinned))
                .child(caption(t, "Icon action buttons".into())))
            .child(row().gap(8.0).center_y()
                .child(chip(s, cx, t, "chip_plain", "Default", false, true, |s| s.clicks += 1))
                .child(toggleable_chip(s, cx, t, "chip_bold", "Bold", s.chip_bold, true, |s| s.chip_bold = !s.chip_bold))
                .child(radio_button_chip(s, cx, t, "chip_day", "Day", s.period == 0, true, |s| s.period = 0))
                .child(radio_button_chip(s, cx, t, "chip_week", "Week", s.period == 1, true, |s| s.period = 1))
                .child(chip(s, cx, t, "chip_off", "Off", false, false, |_| {})))
            // A chip whose content is a slot (#514): an icon beside its label, in its content colour.
            .child(row().gap(8.0).center_y()
                .child(crate::ruwel::chip::chip_with(s, cx, t, "chip_add", "Add", false, true, |s| s.clicks += 1, |c| row().gap(4.0).center_y()
                    .child(icons.icon_themed(AllIconsKeys::General::Add.new_ui_path(), &crate::ruwel::icons::IconHints::int_ui(t.is_dark), 16.0, scale))
                    .child(c.text("Add"))))
                .child(caption(t, "A chip slot with an icon".into())))
            .child(row().gap(8.0).center_y()
                .child(segmented_control(s, t, "seg_view", &SEGMENTS, s.segment, true, |s, i| s.segment = i))
                .child(segmented_control(s, t, "seg_view_off", &SEGMENTS_OFF, 1, false, |_, _| {}))
                .child(caption(t, "Segmented controls (SegmentedControl), the second one disabled".into()).wrap().grow(1.0).min_w(0.0)))
            .child(caption(t, times("Clicked", s.clicks)))
            // Jewel's buttons look the same in an inactive window: only the title bar changes.
            .child(caption(t, if s.ix.window_active { "Window active".into() }
                else { "Window inactive: only the title bar changes colour".into() })),
        1 => body
            // A three-state checkbox over two options: indeterminate when only one is on, and a
            // click turns both on, or both off when both already are.
            .child(tri_state_checkbox(s, t, icons, scale, "cb_all", "Select all", all_state(&s.checks), true,
                |s| { let on = !(s.checks[0] && s.checks[1]); s.checks[0] = on; s.checks[1] = on; }))
            .child(row().pl(24.0).child(checkbox(s, t, icons, scale, "cb_updates", "Check for updates", s.checks[0], true, |s| s.checks[0] = !s.checks[0])))
            .child(row().pl(24.0).child(checkbox(s, t, icons, scale, "cb_beta", "Include beta versions", s.checks[1], true, |s| s.checks[1] = !s.checks[1])))
            .child(checkbox(s, t, icons, scale, "cb_on_off", "Disabled, checked", true, false, |_| {}))
            .child(checkbox(s, t, icons, scale, "cb_off_off", "Disabled, unchecked", false, false, |_| {}))
            .child(tri_state_checkbox(s, t, icons, scale, "cb_mixed_off", "Disabled, some selected", ToggleableState::Indeterminate, false, |_| {}))
            .child(row().gap(8.0).center_y()
                .child(bare_checkbox(s, t, icons, scale, "cb_bare", "A checkbox without a label", s.checks[2], true, |s| s.checks[2] = !s.checks[2]))
                .child(caption(t, "A checkbox without a label (Checkbox)".into())))
            // A checkbox whose label is a slot (#513): plain and bold text, both in its content colour.
            .child(caption(t, "A checkbox slot with bold text".into()))
            // Matched text in a checkbox's label (#552), as a settings search highlights "line".
            .child(crate::ruwel::checkbox::checkbox_with(s, t, icons, scale, "cb_matched", "Show line numbers", s.matched_check, true,
                |s: &mut App| s.matched_check = !s.matched_check, |c| c.matched_text("Show line numbers", std::slice::from_ref(&(5..9)))))
            .child(caption(t, "Matched text: a search match in a checkbox label".into()))
            .child(crate::ruwel::checkbox::checkbox_with(s, t, icons, scale, "cb_styled", "Notify me about beta builds", s.styled_check, true,
                |s: &mut App| s.styled_check = !s.styled_check,
                |c| {
                    let bold = crate::ruwel::theme::TextStyle { font_weight: 700.0, ..c.theme.default_text_style.clone() }.to_rune();
                    row().gap(4.0).child(c.text("Notify me about")).child(text("beta builds").font(bold).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(c.color))
                }))
            .child(row().gap(8.0).center_y()
                .child(crate::ruwel::on_off_button(s, t, icons, scale, "sw_wifi", s.switched, true, |s: &mut App, v| s.switched = v).label("Wi-Fi"))
                .child(crate::ruwel::on_off_button(s, t, icons, scale, "sw_locked", true, false, |_: &mut App, _| {}).label("Locked"))
                .child(caption(t, format!("On/off buttons (OnOffButton): Wi-Fi is {}, the second is disabled", if s.switched { "on" } else { "off" }))))
            // A checkbox that opens a section of the app's own (#443). The checkbox draws its new
            // state in one frame, as every Ruwel control does; the animated section grows in and
            // fades on Compose's tween, as `AnimatedVisibility` does (#667).
            .child(checkbox(s, t, icons, scale, "cb_reveal", "Show advanced settings", s.reveal.is_open(), true, |s| { let open = !s.reveal.is_open(); s.reveal.set(open) }))
            .child(col().key("cb_reveal_area").gap(8.0)
                .children(crate::ruwel::animated_section(&s.reveal, "cb_reveal_section", scale, cx.layout_size("cb_reveal_content").map_or(0.0, |[_, h]| h),
                    col().key("cb_reveal_content").pl(24.0).gap(8.0)
                        .child(checkbox(s, t, icons, scale, "cb_reveal_logs", "Write verbose logs", s.reveal_logs, true, |s| s.reveal_logs = !s.reveal_logs))
                        .child(caption(t, "These settings open: the checkbox snaps, the section animates".into()))))
                .child(caption(t, "An animated section under a checkbox (animated_section)".into()))),
        2 => body
            .child(radio(s, t, icons, scale, "r_small", "Small", s.choice == 0, true, |s| s.choice = 0))
            .child(radio(s, t, icons, scale, "r_medium", "Medium", s.choice == 1, true, |s| s.choice = 1))
            .child(radio(s, t, icons, scale, "r_large", "Large", s.choice == 2, true, |s| s.choice = 2))
            .child(radio(s, t, icons, scale, "r_off", "Disabled", false, false, |_| {}))
            .child(row().gap(8.0).center_y()
                .child(bare_radio(s, t, icons, scale, "r_bare_left", "Align left", s.bare_choice == 0, true, |s| s.bare_choice = 0))
                .child(bare_radio(s, t, icons, scale, "r_bare_right", "Align right", s.bare_choice == 1, true, |s| s.bare_choice = 1))
                .child(caption(t, "Radio buttons without a label (RadioButton)".into()))),
        3 => body
            // Each link in a row of its own, so the column does not stretch it.
            .child(row().child(external_link(s, t, icons, scale, "lnk_docs", "Open the documentation", true, |s| s.link_clicks += 1)))
            .child(row().child(link(s, t, scale, "lnk_notes", "Show the release notes", true, |s| s.link_clicks += 1)))
            .child(row().child(external_link(s, t, icons, scale, "lnk_off", "Disabled external link", false, |_| {})))
            .child(caption(t, times("Links opened", s.link_clicks)))
            // The caption sits above the dropdown link, so its menu opens over empty space.
            .child(caption(t, format!("Sorted by {}", s.sort_by)))
            .child(row().child(crate::ruwel::link::dropdown_link(s, t, icons, scale, "lnk_sort", "Sort by", true, |s| s.sort_open,
                |s| { s.sort_open = true; popup::opened(s, "lnk_sort_menu") }, &sort_props(), sort_entries()))),
        4 => body
            .child(slider(s, t, "sl_volume", "Volume", s.volume, (0.0, 100.0), 0, true, |s, v| s.volume = v, |_| {}).w(240.0))
            .child(caption(t, format!("Volume {:.0}", s.volume)))
            .child(slider(s, t, "sl_zoom", "Zoom", s.zoom, (0.0, 1.0), 3, true, |s, v| s.zoom = v, |_| {}).w(240.0))
            .child(caption(t, format!("Zoom step {} of 4", (s.zoom * 4.0).round() as u32)))
            .child(slider(s, t, "sl_off", "Disabled", 0.3, (0.0, 1.0), 0, false, |_, _| {}, |_| {}).w(240.0))
            .child(caption(t, "A disabled slider".into())),
        TEXT_FIELDS => body
            .child(row().w(240.0).child(crate::ruwel::text_field::text_field_with_menu::<App>(cx, s, t, NAME_KEYS, &s.name, "Your name", true, name_edit)))
            .child(caption(t, "Right-click the first field for its menu".into()))
            .child(checkbox(s, t, icons, scale, "tf_italian", "Ruwel's own texts in Italian, on every page", s.italian, true, |s: &mut App| s.italian = !s.italian))
            .child(row().w(240.0).child(TextField::new("tf_locked").label("A disabled field").enabled(false).on_edit(locked_edit).view(s, t, &s.locked)))
            .child(caption(t, "A disabled field".into()))
            .child(row().w(240.0).child(TextField::new("tf_read_only").label("A read-only field").read_only(true).on_edit(|s: &mut App| &mut s.read_only).view(s, t, &s.read_only)))
            .child(caption(t, "A read-only field: it takes the focus and you can select its text".into()))
            .child(row().w(240.0).child(TextField::new("tf_email").placeholder("Email")
                .outline(if s.email.text.contains('@') { Outline::None } else { Outline::Error })
                .on_edit(|s: &mut App| &mut s.email)
                .on_submit(|s: &mut App, _| if s.email.text.contains('@') { s.email_sent = Some(s.email.text.clone()) })
                .view(s, t, &s.email)))
            .child(caption(t, match &s.email_sent {
                Some(sent) => format!("Return sent {sent}"),
                None => "The error outline shows while the address has no @. Return sends a valid one".into(),
            }))
            .child(row().w(240.0).child(TextField::new("tf_warned").label("A field with a warning").outline(Outline::Warning).on_edit(|s: &mut App| &mut s.warned).view(s, t, &s.warned)))
            .child(caption(t, "A field with the warning outline".into()))
            .child(row().w(240.0).child(filter_field(s, t, scale)))
            .child(caption(t, "Text field slots: a search icon, and a clear button. Escape clears it too".into()))
            .children(s.icons.as_ref().map(|icons| row().w(240.0).child(SearchTextField::new(SEARCH_KEYS).decorated(true).history(true)
                .on_edit(|s: &mut App| &mut s.search).history_open(s.history_open)
                .on_show_history(|s: &mut App, _| { s.history_asks += 1; s.history_open = true })
                .on_hide_history(|s: &mut App, _| s.history_open = false)
                .on_clear(|s: &mut App, _| s.search_clears += 1)
                .view(s, t, icons, scale, &s.search).w_full())))
            .child(caption(t, format!("A search text field: history asked for {} times", s.history_asks)))
            .child(caption(t, format!("History {}, Escape hides it; cleared {} times", if s.history_open { "open" } else { "closed" }, s.search_clears)))
            .child(row().w(240.0).child(TextArea::new(NOTES_KEYS).placeholder("Notes").on_edit(|s: &mut App| &mut s.notes)
                .on_change(|s: &mut App, _, _| s.notes_changes += 1)
                .view(s, cx, t, &s.notes).w_full().h(72.0)))
            .child(caption(t, "A text area: several lines, in Jewel's text area style; longer text scrolls".into()))
            .child(caption(t, format!("You changed it {} times", s.notes_changes))),
        6 => body.child(icons::page(s.icons.as_ref(), t, scale)),
        7 => body.child(icons::patching_page(s.icons.as_ref(), t, scale)),
        8 => body.child(icons::theme_page(s.icons.as_ref(), t, scale)),
        9 => body.child(icons::layout_page(s.icons.as_ref(), t, scale)),
        10 => body.child(icons::paint_page(s.icons.as_ref(), t, scale)),
        11 => body.child(icons::layers_page(s.icons.as_ref(), t, scale)),
        12 => body.child(icons::shapes_page(s.icons.as_ref(), t, scale)),
        13 => body.child(icons::stroke_page(s.icons.as_ref(), t, scale)),
        14 => body.child(icons::keys_page(s.icons.as_ref(), t, scale)),
        15 => body.child(icons::animation_page(s.icons.as_ref(), &s.deferred, t, scale)),
        17 => scrolling_page(s, cx, t, scale, body),
        18 => lists_page(s, t, scale, body),
        19 => speed_search_page(s, cx, t, scale, body),
        POPUPS => popups_page(s, t, body),
        COMBO_BOXES => combo_boxes_page(s, t, scale, body),
        MENUS => menus_page(s, t, body, edit_button, sample_bar),
        SPLIT_BUTTONS => split_buttons_page(s, cx, t, body),
        TOOLTIPS => tooltips_page(s, t, icons, scale, body),
        CONTEXT_MENUS => context_menus_page(s, cx, t, body),
        GOT_IT => got_it_page(s, cx, t, icons, scale, body),
        RUNTIME_LIST => runtime_list_page(s, t, icons, scale, body),
        DIALOGS => dialogs_page(s, t, body),
        TYPOGRAPHY => body.child(typography::page(s, t, icons, scale, s.typography_long, |s: &mut App| s.typography_long = !s.typography_long)),
        MEDIA => body.child(media::page(s, s.media.as_ref(), t, icons, scale, |s: &mut App| s.media.as_mut())),
        IMAGE_LOADING => body.child(image_loading::page(s, &s.image_loading, t, |s: &mut App| &mut s.image_loading)),
        IMAGES => body.child(images::page(s, &s.images, t, icons, scale, |s: &mut App| &mut s.images)),
        MARKDOWN => body.child(markdown::page(s, cx, &s.markdown, t, |s: &mut App| &mut s.markdown)),
        LOG_VIEWER => body.child(log_viewer::page(s, cx, t, icons, scale, |s: &App| &s.log_page, |s: &mut App| &mut s.log_page)),
        ABOUT => body.child(about::page(s, t, |s: &mut App| &mut s.about)),
        ACTIONS => body.child(actions::page(s, cx, t, icons)),
        BUG_REPORT => body.child(bug_report::page(s, t, |s: &App| &s.bug_report, |s: &mut App| &mut s.bug_report)),
        BACKGROUND_TASKS => body.child(background_tasks::page(s, cx, t, icons, |s: &App| &s.tasks_page, |s: &mut App| &mut s.tasks_page)),
        REGISTRY => body.child(registry::page(s, cx, t, icons, |s: &App| &s.registry_page, |s: &mut App| &mut s.registry_page)),
        NOTIFICATIONS => body.child(notifications::page(s, cx, t, icons, |s: &App| &s.notifications_page, |s: &mut App| &mut s.notifications_page)),
        USAGE => body.child(usage::page(s, t, |s: &App| &s.usage_page, |s: &mut App| &mut s.usage_page)),
        SETTINGS => body.child(settings::page(s, t)),
        TRACING => body.child(tracing::page(s, t, &s.tracing_page, |s: &mut App| &mut s.tracing_page)),
        PROFILER => body.child(profiler::page(s, t, &s.profiler_page, |s: &mut App| &mut s.profiler_page)),
        UPDATES => body.child(updates::page(s, t, s.icons.as_ref(), cx.env().scale, |s: &App| &s.updates_page, |s: &mut App| &mut s.updates_page)),
        SKELETON => body.child(skeleton::page(s, cx, t, &s.skeleton, |s: &mut App| &mut s.skeleton)),
        ANIMATED_SECTION => body.child(animated_section::page(s, cx, t, icons, scale, |s: &mut App| &mut s.animated, &s.animated)),
        _ => body
            .child(group_header(t, "Group header", true, None, None).w(320.0))
            .child(group_header(t, "Disabled group header", false, None, None).w(320.0))
            .child(info_text(t, scale, "Info text (InfoText): secondary text in the info colour, which wraps at its width.").w(240.0))
            .child(row().gap(8.0).center_y()
                .child(clickable_badge(s, cx, t, "bdg_new", "New", &t.badge.blue_secondary, true, |s: &mut App| s.clicks += 1))
                .child(badge(s, cx, t, "bdg_blue", "Blue", &t.badge.blue, true))
                .child(badge(s, cx, t, "bdg_green", "Green", &t.badge.green, true))
                .child(badge(s, cx, t, "bdg_done", "Done", &t.badge.green_secondary, true))
                .child(badge(s, cx, t, "bdg_beta", "Beta", &t.badge.purple_secondary, true))
                .child(badge(s, cx, t, "bdg_old", "Old", &t.badge.gray_secondary, true))
                .child(clickable_badge(s, cx, t, "bdg_off", "Off", &t.badge.blue_secondary, false, |_: &mut App| {})))
            .child(caption(t, "Badges (Badge): New is clickable, Off is disabled".into()))
            .child(default_banner(s, t, icons, scale, BannerKind::Information, "Indexing is paused.",
                &[BannerLink::new("bn_resume", "Resume", |s: &mut App| s.clicks += 1)], None,
                &[BannerIcon::new("bn_close", "Close", AllIconsKeys::General::Close, |s: &mut App| s.clicks += 1)]).w(480.0))
            .child(default_banner(s, t, icons, scale, BannerKind::Warning, "The SDK is out of date.", &[], None, &[]).w(480.0))
            .child(caption(t, "Default banners (DefaultInformationBanner, DefaultWarningBanner)".into()))
            .child(default_banner(s, t, icons, scale, BannerKind::Error, "The build failed.", &bn_more_links(), Some(&bn_more()), &[]).w(480.0))
            .child(caption(t, "A banner with four link actions: the banner More menu holds Logs and Report".into()))
            .child(inline_banner(s, t, icons, scale, BannerKind::Information, Some("Update available"), "Version 2.4 is ready to install.",
                &[BannerLink::new("ib_update", "Update", |s: &mut App| s.clicks += 1)], None,
                &[BannerIcon::new("ib_close", "Close", AllIconsKeys::General::Close, |s: &mut App| s.clicks += 1)]).w(480.0))
            .child(caption(t, "An inline banner with a title (InlineInformationBanner)".into()))
            .child(horizontal_progress_bar(t, 0.3).w(240.0))
            .child(caption(t, "A progress bar at 30 % (HorizontalProgressBar)".into()))
            .child(indeterminate_horizontal_progress_bar(t, 240.0, scale))
            .child(caption(t, "An indeterminate progress bar (IndeterminateHorizontalProgressBar)".into()))
            .child(row().gap(16.0).center_y()
                .child(circular_progress_indicator(t))
                .child(circular_progress_indicator_big(t)))
            .child(caption(t, "Spinners (CircularProgressIndicator, CircularProgressIndicatorBig)".into()))
            .child(caption(t, "A horizontal divider (Divider)".into()))
            .child(divider(t, Orientation::Horizontal).w(240.0))
            .child(caption(t, "A divider with a start indent of 16 points".into()))
            .child(divider_with(t, Orientation::Horizontal, DividerLook { start_indent: Some(16.0), ..Default::default() }).w(240.0))
            .child(row().h(32.0).gap(12.0).center_y()
                .child(caption(t, "Left".into()))
                .child(divider(t, Orientation::Vertical).h(24.0))
                .child(caption(t, "Right, after a vertical divider".into())))
            .child(horizontal_split_layout(cx, t, scale, SplitKeys { container: "split", handle: "split_handle", label: "Resize the panes" }, s.split,
                |s: &mut App, f| s.split = f,
                Panes { first: col().w_full().h_full().padding(8.0).child(caption(t, "Drag the divider".into())),
                        second: col().w_full().h_full().padding(8.0).child(caption(t, "At least 80 points".into())),
                        first_min: Some(80.0), second_min: Some(80.0) })
                .w(400.0).h(72.0).border(1.0, t.global_colors.borders.normal))
            .child(caption(t, "A horizontal split layout (HorizontalSplitLayout)".into()))
            .child(custom_title_bar(s, t, icons, scale))
            .child(caption(t, "A title bar with a custom style (TitleBar(style = ...)): its content takes the style's dropdown and icon button styles".into())),
    }
}

/// The Layout page's title bar style: the theme's, with a blue bar, its own dropdown text colour
/// and its own icon button colours. The app chooses these values, as Jewel's `TitleBar(style = ...)`
/// takes any `TitleBarStyle`.
fn custom_title_bar_style(t: &Theme) -> crate::ruwel::theme::TitleBarStyle {
    let hex = |c: &str| rune::color::hex(c).expect("hex");
    let mut st = t.title_bar.clone();
    st.colors.background = hex("#1F3A68");
    st.colors.inactive_background = hex("#3A4250");
    st.colors.border = hex("#16294A");
    st.colors.content = hex("#E6ECF5");
    st.dropdown_style.colors.content = hex("#FFFFFF");
    let ib = &mut st.icon_button_style.colors;
    ib.background = Some(hex("#2C4C82"));
    ib.background_hovered = Some(hex("#3A5E9C"));
    ib.background_pressed = Some(hex("#4870B4"));
    st
}

/// A title bar drawn with `custom_title_bar_style`. Its content takes the dropdown and icon button
/// styles from the `TitleBarScope`, as Jewel's title bar content takes them from
/// `LocalDefaultDropdownStyle` and `LocalIconButtonStyle`.
fn custom_title_bar(s: &App, t: &Theme, icons: &Icons, scale: f32) -> El {
    let st = custom_title_bar_style(t);
    let bar = crate::ruwel::title_bar_with_style(&st, "ctb_bar", s.ix.window_active, None, |tb| {
        let dark = tb.dark;
        let d = tb.dropdown_style;
        row().w_full().h_full().center_y().px(8.0).gap(4.0)
            .child(text("Project").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(d.colors.content))
            .child(row().size(d.metrics.arrow_min_size.width, d.metrics.arrow_min_size.height).center()
                .child(icons.icon(d.icons.chevron_down.new_ui_path, dark, 16.0, scale)))
            .child(el().grow(1.0))
            .child(crate::ruwel::IconButton::<App>::new("ctb_settings", "Settings").style(tb.icon_button_style)
                .content(move |_| icons.icon("expui/general/settings.svg", dark, 16.0, scale))
                .on_click(|s: &mut App| s.clicks += 1).view(s, t, icons, scale))
    });
    col().w(400.0).child(bar)
}

const SEGMENTS: [(&str, &str); 3] = [("seg_code", "Code"), ("seg_split", "Split"), ("seg_preview", "Preview")];
const SEGMENTS_OFF: [(&str, &str); 2] = [("seg_on", "On"), ("seg_off", "Off")];

const NAV_KEYS: [&str; SECTIONS.len()] = ["nav0", "nav1", "nav2", "nav3", "nav4", "nav5", "nav6", "nav7", "nav8", "nav9", "nav10", "nav11", "nav12", "nav13", "nav14", "nav15", "nav16", "nav17", "nav18", "nav19", "nav20", "nav21", "nav22", "nav23", "nav24", "nav25", "nav26", "nav27", "nav28", "nav29", "nav30", "nav31", "nav32", "nav33", "nav34", "nav35", "nav36", "nav37", "nav38", "nav39", "nav40", "nav41", "nav42", "nav43", "nav44", "nav45", "nav46", "nav47", "nav48"];

/// Everything one navigation row shows: the props of its `memo_pure`.
#[derive(Hash)]
struct NavRow<'a> { t: &'a Theme, i: usize, selected: bool, hovered: bool }

/// One navigation row, built again only when its own props change: hovering a row commits the
/// view, and the other rows are reused.
fn nav_item(s: &App, t: &Theme, i: usize) -> El {
    let key = NAV_KEYS[i];
    memo_pure(key, NavRow { t, i, selected: s.section == i, hovered: s.ix.hovered.as_deref() == Some(key) }, nav_row)
}

/// Its handlers capture only the row's index and key, as handlers in a memoized subtree must.
fn nav_row(&NavRow { t, i, selected, hovered }: &NavRow) -> El {
    let key = NAV_KEYS[i];
    // Jewel's list selection: blue 11 (light) / blue 2 (dark); hover: gray 12 / gray 3.
    let p = t.palette;
    let bg = if selected { Some(if t.is_dark { p.blue(2) } else { p.blue(11) }) }
        else if hovered { Some(if t.is_dark { p.gray(3) } else { p.gray(12) }) } else { None };
    let mut r = row().key(key).role("tab").label(SECTIONS[i]).checked(selected).h(28.0).px(10.0).radius(4.0).center_y()
        .child(text(SECTIONS[i]).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .on_press(move |s: &mut App, tx: &mut rune::Tx| {
            tx.instant();
            go_to(s, i);
        });
    if let Some(bg) = bg { r = r.fill(bg); }
    // The row's hover goes into Ix through `track_hover`, so an open popup takes it.
    track_hover::<App>(r, key)
}

fn icon(s: &App, path: &str, dark: bool, size: f32, scale: f32) -> El {
    match &s.icons { Some(i) => i.icon(path, dark, size, scale), None => el().size(size, size) }
}

/// The theme for each mode. Light has Jewel's dark header; LightHeader is the same light theme with
/// `TitleBarStyle.lightWithLightHeader()`.
fn theme(mode: Mode) -> Theme {
    match mode { Mode::Light => Theme::light(), Mode::LightHeader => Theme::light_with_light_header(), Mode::Dark => Theme::dark() }
}

/// Ruwel's own texts in Italian. An app gives them to every theme that it makes.
fn texts(in_italian: bool) -> Texts { if in_italian { italian() } else { Texts::default() } }

fn italian() -> Texts {
    let plural = |one: &'static str, other: &'static str| Plural { one: Some(one.into()), ..Plural::new(other) };
    Texts {
        cut: "Taglia".into(),
        copy: "Copia".into(),
        copy_as_markdown: "Copia come Markdown".into(),
        paste: "Incolla".into(),
        select_all: "Seleziona tutto".into(),
        banner_more: "Altro".into(),
        banner_information: "Informazione".into(),
        banner_success: "Operazione riuscita".into(),
        banner_warning: "Avviso".into(),
        banner_error: "Errore".into(),
        search_placeholder: "Cerca".into(),
        search_history: "Cronologia ricerche".into(),
        search_clear: "Cancella".into(),
        close_tab: "Chiudi scheda".into(),
        show_menu: "Mostra menu".into(),
        expand: "Espandi".into(),
        collapse: "Comprimi".into(),
        alert_note: "Nota".into(),
        alert_tip: "Suggerimento".into(),
        alert_important: "Importante".into(),
        alert_warning: "Avviso".into(),
        alert_caution: "Attenzione".into(),
        app: AppTexts {
            language: "it".into(),
            about: AboutTexts { title: "Informazioni su {app}".into(), close: "Chiudi".into(), copy_and_close: "Copia e chiudi".into() },
            tasks: TaskTexts {
                title: "Attività in background".into(),
                hide: "Nascondi".into(),
                cancel: "Annulla {task}".into(),
                stopping: "In arresto…".into(),
                stopping_task: "In arresto: {task}".into(),
                progress: "{task}: {progress}".into(),
                indicator: "Attività in background: {task}".into(),
                indicator_more: Plural { one: Some("Attività in background: {task}, e un'altra".into()), ..Plural::new("Attività in background: {task}, e altre {count}") },
            },
            notifications: NotificationTexts {
                title: "Notifiche".into(),
                title_unread: Plural { one: Some("Notifiche, una da leggere".into()), ..Plural::new("Notifiche, {count} da leggere") },
                empty: "Qui appariranno eventi ed errori".into(),
                clear_all: "Cancella tutto".into(),
                mute: "Non mostrare più".into(),
                remove: "Rimuovi".into(),
                more: "Altro su {notification}".into(),
                close: "Chiudi {notification}".into(),
                information: "Notifica".into(),
                warning: "Avviso".into(),
                error: "Errore".into(),
                balloon: "{kind}: {notification}".into(),
                entry: "{kind}: {text}. {time}".into(),
                entry_unread: "Da leggere. {kind}: {text}. {time}".into(),
                yesterday: "Ieri alle {time}".into(),
            },
            command_palette: PaletteTexts {
                search: "Cerca un'azione".into(),
                placeholder: "Scrivi il nome di un'azione".into(),
                actions: "Azioni".into(),
                no_actions: "Nessuna azione trovata".into(),
                with_disabled: "Includi le azioni disabilitate".into(),
            },
            keymap_page: KeymapTexts {
                search_by_name: "Cerca per nome".into(),
                search_by_shortcut: "Cerca per scorciatoia".into(),
                actions: "Azioni".into(),
                no_actions: "Nessuna azione trovata".into(),
                reset_all: "Ripristina tutto".into(),
                changed: "modificata".into(),
                conflict: "in conflitto con {actions}".into(),
                same_keys: "{shortcut} è anche la scorciatoia di {action}. Dove possono agire entrambe, ne parte solo una.".into(),
                hides: "{shortcut} nasconde {hidden} di {action} dove possono agire entrambe.".into(),
                hidden: "{hidden_by} di {action} nasconde {shortcut} dove possono agire entrambe.".into(),
                remove: "Rimuovi {shortcut}".into(),
                new_shortcut: "Nuova scorciatoia per {action}".into(),
                add: "Aggiungi".into(),
                reset: "Ripristina".into(),
                unreadable: "Queste righe delle scorciatoie salvate non si possono leggere. Restano dove sono.".into(),
                unreadable_line: "riga {line}: {why}".into(),
            },
            shortcut_field: ShortcutFieldTexts {
                placeholder: "Premi una scorciatoia".into(),
                add_key: "Aggiungi un tasto".into(),
                return_key: "Invio".into(),
                escape_key: "Esc".into(),
                tab_key: "Tab".into(),
                shift_tab_keys: "Maiusc+Tab".into(),
                clear: "Svuota".into(),
            },
            log_viewer: LogViewerTexts {
                all_levels: "Tutti i livelli".into(),
                debug_and_up: "Da debug in su".into(),
                info_and_up: "Da info in su".into(),
                warnings_and_errors: "Avvisi ed errori".into(),
                errors: "Errori".into(),
                filter: "Filtra".into(),
                copy: "Copia".into(),
                records: "Registro".into(),
                more_lines: plural("+{count} riga", "+{count} righe"),
                select_record: "Seleziona una voce per leggerla tutta.".into(),
            },
            profiler: ProfilerTexts {
                start: "Avvia registrazione".into(),
                stop: "Ferma registrazione".into(),
                slowest_frame: "Fotogramma più lento".into(),
                all_frames: "Tutti i fotogrammi".into(),
                recording: "Registrazione in corso. Fai quello che è lento nell'app, e poi fermala.".into(),
                nothing_recorded: "Ancora nessuna registrazione.".into(),
                no_frames: "Nessun fotogramma registrato. Disegna qualcosa durante la registrazione, e controlla che l'app parta con profiler::frames.".into(),
                summary: plural("{count} fotogramma in {seconds} s. La metà ha richiesto al massimo {half}, il 95% al massimo {most}, e il più lento {slowest}.",
                                "{count} fotogrammi in {seconds} s. La metà ha richiesto al massimo {half}, il 95% al massimo {most}, e il più lento {slowest}."),
                too_slow: plural("{count} è durato più di quanto lo schermo mostra un fotogramma ({budget}).", "{count} sono durati più di quanto lo schermo mostra un fotogramma ({budget})."),
                after_input: "Il 95% delle azioni dell'utente era in un fotogramma dopo al massimo {time}.".into(),
                unchanged: plural("{count} altro fotogramma non aveva niente di nuovo.", "{count} altri fotogrammi non avevano niente di nuovo."),
                lost: plural("{count} fotogramma all'inizio non c'è stato.", "{count} fotogrammi all'inizio non ci sono stati."),
                milliseconds: "{number} ms".into(),
                timeline: "Linea del tempo. {shown}".into(),
                frame: "Fotogramma {number} di {count}: {time}".into(),
                average: "Tutti i fotogrammi, in media: {time}".into(),
                view: "Vista".into(),
                layout: "Disposizione".into(),
                text: "Testo".into(),
                paint: "Disegno".into(),
                gpu: "Per la GPU".into(),
                other: "Altro lavoro".into(),
                waiting: "Attesa".into(),
                slowest_views: "Viste più lente".into(),
                slowest_views_in_frame: "Viste più lente di questo fotogramma".into(),
                no_views: "Nessuna vista misurata.".into(),
                builds: plural("{time} in {count} volta", "{time} in {count} volte"),
                more_views: plural("{count} altra vista", "{count} altre viste"),
            },
            usage: UsageTexts {
                short: "{memory} · {share}".into(),
                memory: "Memoria usata solo da questa app: {memory}".into(),
                cpu: Plural::new("CPU: {busy} di {count} core, il {share} di questo computer"),
                megabytes: "{number} MB".into(),
                gigabytes: "{number} GB".into(),
                percent: "{number}%".into(),
            },
            flags: FlagTexts {
                must_be: "Deve essere {what}.".into(),
                whole_number: "un numero intero".into(),
                whole_number_between: "un numero intero da {min} a {max}".into(),
                one_line: "una riga di testo".into(),
                on: "sì".into(),
                off: "no".into(),
                quoted: "«{text}»".into(),
                command_line: "La riga di comando imposta {value} adesso. Una modifica qui vale dal prossimo avvio senza quell'opzione.".into(),
                command_line_after_restart: "Dopo il riavvio la riga di comando imposta {next}. Fino ad allora il valore è {value}.".into(),
                environment: "L'ambiente imposta {value} adesso. Una modifica qui vale dal prossimo avvio senza quella variabile.".into(),
                environment_after_restart: "Dopo il riavvio l'ambiente imposta {next}. Fino ad allora il valore è {value}.".into(),
                overrides_file: "Il valore viene dal file delle impostazioni comuni dell'app.".into(),
                waits_for_restart: "Riavvia l'app per usare questa modifica. Fino ad allora il valore è {value}.".into(),
                needs_restart: "Una modifica vale dopo il riavvio dell'app.".into(),
                ignored: "Ignorato {problem}.".into(),
                more_ignored: plural("{count} altro valore è ignorato.", "{count} altri valori sono ignorati."),
                close_ignored: "Chiudi il messaggio".into(),
            },
            registry: RegistryTexts {
                search: "Cerca".into(),
                settings: "Impostazioni".into(),
                no_settings: "Nessuna impostazione ha queste parole.".into(),
                reset_all: "Ripristina tutto…".into(),
                question: "Ripristinare tutte le impostazioni?".into(),
                changes_lost: plural("Perdi la modifica di {count} impostazione.", "Perdi le modifiche di {count} impostazioni."),
                cancel: "Annulla".into(),
                reset_all_now: "Ripristina tutto".into(),
                reset: "Ripristina".into(),
                enabled: "Attiva".into(),
                setting_enabled: "{setting}: attiva".into(),
                command_line: "Riga di comando".into(),
                environment: "Ambiente".into(),
                overrides_file: "File comune".into(),
                source: "{source}: {value}".into(),
                restart_needed: "Serve un riavvio".into(),
                restart: plural("Riavvia l'app per usare {count} modifica.", "Riavvia l'app per usare {count} modifiche."),
                without_change: "Senza la tua modifica è {value}.".into(),
                not_saved: "La modifica non è salvata: {why}. Si perde quando l'app si chiude.".into(),
            },
            settings: SettingsTexts {
                title: "Impostazioni".into(),
                cancel: "Annulla".into(),
                apply: "Applica".into(),
                ok: "OK".into(),
                search: "Cerca nelle impostazioni".into(),
                placeholder: "Cerca".into(),
                no_settings: "Nessuna impostazione trovata".into(),
                pages_found: plural("{count} pagina trovata", "{count} pagine trovate"),
                pages: "Pagine".into(),
                resize_pages: "Ridimensiona l'elenco delle pagine".into(),
                wrong: "contiene un errore".into(),
                changed: "modificata".into(),
                reset: "Ripristina".into(),
                reset_page: "Annulla le modifiche in questa pagina".into(),
                label: "{setting}:".into(),
                setting_must_be: "{setting} deve essere {what}.".into(),
                not_saved: "Le impostazioni non sono salvate: {why}.".into(),
                page_not_saved: "{page}: {why}".into(),
            },
            safe_mode: SafeModeTexts {
                asked: "Modalità sicura. Le tue impostazioni non sono in uso.".into(),
                failed_starts: plural("Modalità sicura dopo {count} avvio non riuscito. Le tue impostazioni non sono in uso.", "Modalità sicura dopo {count} avvii non riusciti. Le tue impostazioni non sono in uso."),
                restart_normally: "Riavvia normalmente".into(),
                reset: "Ripristina le impostazioni…".into(),
                question: "Tutte le tue modifiche alle impostazioni saranno eliminate.".into(),
                reset_now: "Ripristina e riavvia".into(),
                cancel: "Annulla".into(),
                dismiss: "Chiudi il messaggio".into(),
                no_restart_in_safe_mode: "L'app non può riavviarsi in modalità sicura: {why}.".into(),
                no_restart_without_safe_mode: "L'app non può riavviarsi normalmente: {why}.".into(),
                not_taken_back: "Il prossimo avvio può ancora essere come quello che hai annullato: {why}.".into(),
                not_reset: "Le impostazioni non sono ripristinate: {why}.".into(),
            },
            updates: UpdateTexts {
                title: "Aggiornamenti".into(),
                looking: "Ricerca di aggiornamenti…".into(),
                newest: "{app} {running} è la versione più recente.".into(),
                available: "È disponibile {app} {version}. Tu hai la versione {running}.".into(),
                not_checked: "{app} non può cercare aggiornamenti: {why}.".into(),
                downloading: "Download di {app} {version}…".into(),
                downloaded: "{done} MB di {total} MB".into(),
                preparing: "Preparazione di {app} {version}…".into(),
                ready: "{app} {version} è pronta. Riavvia {app} per usarla. Se la chiudi soltanto, resta la versione precedente.".into(),
                restarting: "Riavvio di {app}…".into(),
                not_updated: "{app} non può passare alla versione {version}: {why}.".into(),
                reverted: "L'aggiornamento alla versione {version} non ha funzionato. Hai ancora la versione {running}.".into(),
                notes: "Note di rilascio".into(),
                no_notes: "Questa versione non ha note.".into(),
                skip: "Salta questa versione".into(),
                not_now: "Non ora".into(),
                update: "Aggiorna".into(),
                open_page: "Apri la pagina di download".into(),
                restart: "Riavvia".into(),
                later: "Più tardi".into(),
                try_again: "Riprova".into(),
                cancel: "Annulla".into(),
                in_background: "Continua in background".into(),
                close: "Chiudi".into(),
                banner_available: "È disponibile la versione {version}.".into(),
                banner_ready: "La versione {version} è pronta.".into(),
                banner_not_updated: "L'aggiornamento alla versione {version} non è riuscito.".into(),
                banner_update: "Aggiorna…".into(),
                banner_whats_new: "Novità…".into(),
                banner_details: "Dettagli…".into(),
                dismiss: "Chiudi il messaggio".into(),
            },
            update_errors: UpdateErrorTexts {
                no_answer: "il server degli aggiornamenti non ha risposto: {why}".into(),
                not_a_list: "il file non è un elenco di versioni".into(),
                wrong_signature: "la firma dell'elenco delle versioni è sbagliata".into(),
                wrong_list: "l'elenco delle versioni contiene un errore: {why}".into(),
                wrong_key: "il testo non è una chiave".into(),
                other_app: "l'elenco delle versioni è per «{id}»".into(),
                older_list: "l'elenco delle versioni ha il numero {got}, e uno precedente aveva {seen}".into(),
                two_lists: "ci sono due elenchi di versioni con il numero {number}".into(),
                expired: "l'elenco delle versioni è troppo vecchio".into(),
                cannot_change: "l'app non può modificare questa installazione".into(),
                cannot_write: "l'app non può scrivere nella sua cartella".into(),
                in_place: "la versione {version} è già al suo posto. Chiudi l'app e riaprila".into(),
                no_package: "non c'è un pacchetto per questo computer".into(),
                damaged: "il file scaricato è danneggiato, o è un altro file".into(),
                not_downloaded: "il download non è riuscito".into(),
                gone: "la nuova versione non c'è più".into(),
                not_started: "il programma di aggiornamento non si è avviato. Chiudi l'app e riaprila prima di riprovare".into(),
                updater_folder: "il programma di aggiornamento non può scrivere nella sua cartella: {why}".into(),
                not_restarted: "{why}. Chiudi l'app e riaprila prima di riprovare".into(),
                page_not_opened: "La pagina {url} non si può aprire: {why}.".into(),
                not_https: "è sicuro solo un link che inizia con https".into(),
            },
            bug_report: BugReportTexts {
                title: "Segnala un errore in {app}".into(),
                title_collecting: "Raccolta dei file".into(),
                title_check: "Controlla la segnalazione".into(),
                title_sending: "Invio della segnalazione".into(),
                title_sent: "Segnalazione inviata".into(),
                title_waits: "Segnalazione non ancora inviata".into(),
                title_discard: "Eliminare la segnalazione?".into(),
                discard_question: "La descrizione e gli allegati non sono salvati. Se elimini la segnalazione, li perdi.".into(),
                discard: "Elimina".into(),
                keep_editing: "Continua a scrivere".into(),
                cancel: "Annulla".into(),
                close: "Chiudi".into(),
                next: "Avanti".into(),
                back: "Indietro".into(),
                save: "Salva…".into(),
                save_report: "Salva la segnalazione…".into(),
                saving: "Salvataggio…".into(),
                send: "Invia".into(),
                try_now: "Prova ora".into(),
                do_not_send: "Non inviare".into(),
                description: "Descrizione".into(),
                placeholder: "Che cosa hai fatto? Che cosa ti aspettavi, e che cosa è successo?".into(),
                attach_files: "Allega file…".into(),
                attach_title: "Allega file".into(),
                paste_hint: "Puoi anche incollare file o un'immagine.".into(),
                drop_hint: "Puoi anche trascinare qui dei file, o incollare file o un'immagine.".into(),
                drop: "Rilascia i file per allegarli".into(),
                attachments: "Allegati".into(),
                remove: "Rimuovi {file}".into(),
                attached: "Allegato: {file}.".into(),
                attached_more: plural("1 file allegato.", "{count} file allegati."),
                removed: "Rimosso: {file}.".into(),
                app_data: "Aggiungi i dati di {app}".into(),
                app_data_files: "I file sono {files}. Puoi leggerli tutti nel passo successivo.".into(),
                nothing_is_sent: "Non viene inviato nulla. Salvi la segnalazione come file zip su questo computer.".into(),
                nothing_is_sent_yet: "Non viene inviato nulla prima che tu abbia visto tutto nel passo successivo.".into(),
                close_problem: "Chiudi il messaggio".into(),
                reading: "Lettura dei file della segnalazione. Può volerci un momento.".into(),
                collecting: "Raccolta dei file della segnalazione.".into(),
                cancelled: "Annullato.".into(),
                ready: "La segnalazione è pronta. Controllala prima di salvarla.".into(),
                files: "File della segnalazione".into(),
                contents: "Contenuto di {file}".into(),
                reading_image: "Lettura dell'immagine…".into(),
                not_shown: "Questo file non è un testo, né un'immagine che si può mostrare qui. Dimensione: {size}.".into(),
                goes_in_zip: "Questi file vanno nella segnalazione. Non viene inviato nulla. Salvi la segnalazione come file zip su questo computer.".into(),
                goes_to: "Questi file vanno nella segnalazione. Invia li manda a {host}. Salva crea un file zip su questo computer.".into(),
                stopped: "Hai fermato la segnalazione. Il server potrebbe averla ricevuta lo stesso.".into(),
                save_title: "Salva la segnalazione".into(),
                file_name: "Segnalazione di {app}".into(),
                zip_file: "File zip".into(),
                saved: "La segnalazione è salvata.".into(),
                saved_in: "La segnalazione è salvata in {path}".into(),
                show_in_finder: "Mostra nel Finder".into(),
                show_in_explorer: "Mostra in Esplora file".into(),
                show_in_folder: "Mostra nella cartella".into(),
                sending: "Invio della segnalazione.".into(),
                sending_files: plural("Invio di 1 file della segnalazione a {host}.", "Invio di {count} file della segnalazione a {host}."),
                progress: "Invio della segnalazione a {host}: {done} di {total}.".into(),
                confirming: "In attesa che {host} confermi la segnalazione.".into(),
                goes_on: "Puoi chiudere questa finestra. L'app continua con la segnalazione, anche dopo un riavvio.".into(),
                waits: "{why}. L'app riproverà da sola.".into(),
                waits_said: "La segnalazione non è ancora inviata. L'app riproverà.".into(),
                sent: "La segnalazione è inviata.".into(),
                sent_to: "La segnalazione è stata inviata a {host}.".into(),
                sent_reference: "La segnalazione è stata inviata a {host}. Il suo riferimento è {reference}.".into(),
                copy_reference: "Copia il riferimento".into(),
                bytes: plural("1 byte", "{count} byte"),
                kilobytes: "{size} KB".into(),
                megabytes: "{size} MB".into(),
                banner_crashed: "{app} si è chiuso in modo imprevisto l'ultima volta.".into(),
                banner_froze: "{app} non rispondeva più l'ultima volta.".into(),
                banner_details: "Vedi i dettagli e segnala".into(),
                dismiss: "Chiudi il messaggio".into(),
                banner_unsent: "Non è stato possibile inviare una segnalazione.".into(),
                banner_unsent_why: "Non è stato possibile inviare una segnalazione. {why}.".into(),
                delete: "Elimina la segnalazione".into(),
            },
            bug_report_errors: BugReportErrorTexts {
                too_large: "{file} è troppo grande. Un file può avere al massimo {size}.".into(),
                no_room: "Non c'è posto per {file}. Tutti i file insieme possono avere al massimo {size}.".into(),
                not_read: "{file} non si può leggere: {why}.".into(),
                folder: "{file} è una cartella. Creane uno zip e allega quello.".into(),
                not_a_file: "{file} non è un file.".into(),
                more: plural("Un altro file non si può allegare.", "Altri {count} file non si possono allegare."),
                not_chosen: "Non si possono scegliere i file: {why}. Puoi incollarli.".into(),
                not_made: "Non è stato possibile creare la segnalazione: {why}.".into(),
                image_not_shown: "Questa immagine non si può mostrare: {why}.".into(),
                not_saved: "La segnalazione non è salvata: {why}.".into(),
                name_taken: "c'è già un file con il nome {file}".into(),
                file_not_shown: "Il file non si può mostrare: {why}.".into(),
                not_sent: "La segnalazione non è inviata: {why}. Puoi salvarla.".into(),
                too_much_waits: "troppe segnalazioni aspettano di essere inviate".into(),
                not_kept: "non è stato possibile conservare il file: {why}".into(),
                gone: "non è più tra le segnalazioni da inviare".into(),
                too_old: "ha aspettato troppo a lungo".into(),
                upload_cancelled: "l'invio è stato annullato".into(),
                upload_failed: "l'invio non è riuscito: {why}".into(),
                refused: "il server ha rifiutato la segnalazione, con lo stato {status}".into(),
                not_confirmed: "il server non ha confermato la segnalazione, con lo stato {status}".into(),
                too_large_to_send: "il file supera {size}".into(),
                busy: "il server ha risposto con lo stato {status}".into(),
            },
            screenshot: ScreenshotTexts {
                open: "Aggiungi schermata".into(),
                title: "Modifica la schermata".into(),
                add: "Aggiungi".into(),
                undo: "Annulla modifica".into(),
                picture: "Schermata".into(),
                box_tool: "Riquadro".into(),
                box_hint: "Trascina sulla parte che vuoi mostrare.".into(),
                arrow_tool: "Freccia".into(),
                arrow_hint: "Trascina fino al punto che la freccia deve indicare.".into(),
                crop_tool: "Ritaglia".into(),
                crop_hint: "Trascina sulla parte che vuoi tenere. Il resto viene eliminato.".into(),
                hide_tool: "Nascondi".into(),
                hide_hint: "Trascina sui dati privati. Nell'immagine resta solo un blocco.".into(),
                taken: "La schermata è pronta. Puoi disegnarci sopra prima di aggiungerla.".into(),
                box_drawn: "Il riquadro è nell'immagine.".into(),
                arrow_drawn: "La freccia è nell'immagine.".into(),
                crop_drawn: "Il ritaglio è nell'immagine.".into(),
                block_drawn: "Il blocco è nell'immagine.".into(),
                box_removed: "Il riquadro è stato tolto.".into(),
                arrow_removed: "La freccia è stata tolta.".into(),
                crop_removed: "Il ritaglio è stato tolto.".into(),
                block_removed: "Il blocco è stato tolto.".into(),
                not_taken: "Non è stato possibile catturare la schermata: {why}.".into(),
                empty: "l'immagine è vuota".into(),
                not_added: "La schermata non è stata aggiunta: {why}.".into(),
                no_png: "non si può convertire in PNG".into(),
                can_crop: "{problem} Puoi ritagliare la schermata.".into(),
            },
            internal_error: InternalErrorTexts {
                title: "Qualcosa è andato storto".into(),
                message: "L'ultima cosa che hai fatto potrebbe non essere completa.".into(),
                details: "Vedi i dettagli e segnala".into(),
                page_title: "Qualcosa continua ad andare storto in {app}".into(),
                page_message: "L'ultima cosa che hai fatto potrebbe non essere completa. Ricarica la finestra per continuare.".into(),
                page_offer: "Se chiudi {app} adesso, al prossimo avvio ti propone di segnalare l'errore.".into(),
                reload: "Ricarica".into(),
                copy_details: "Copia i dettagli".into(),
            },
        }.into(),
    }
}

/// The project colour in the title bar gradient. It is the app's own value (Jewel's standalone
/// sample picks it per project), so it is not part of the theme.
fn project_color(mode: Mode) -> Color {
    rune::color::hex(if mode == Mode::LightHeader { "#F5D4C1" } else { "#654B40" }).expect("hex")
}

/// Space the macOS traffic lights take (Chrome places them at 14, 13; three 14 pt buttons, 23 pt apart).
const LEFT_INSET: f32 = if cfg!(target_os = "macos") { 80.0 } else { 8.0 };

/// Jewel's DecoratedWindow title bar: 40 dp, a project-colour gradient from x = -100 to 400 dp,
/// a dropdown on the left, the title centred on the whole window, icon buttons on the right. The
/// background follows window activation (see `ruwel::title_bar`).
fn title_bar(s: &App, t: &Theme, scale: f32, menu_bar: Option<El>) -> El {
    let tb = &t.title_bar;
    let (m, d) = (&tb.metrics, &tb.dropdown_style);
    // What Jewel's title bar provides to its content in this window state: the content colour and
    // OverrideDarkMode(background.isDark()), so icons on a dark bar use their dark variants.
    let scope = TitleBarScope::with_style(tb, s.ix.window_active);
    let dark_icons = scope.dark;
    let drop_f = s.ix.state("tb_view", true);
    let dropdown = interactive::<App>(row().key("tb_view").role("button").label("Components").focusable(true).no_focus_ring()
        .h(d.metrics.min_size.height).pl(d.metrics.content_padding.start).radius(d.metrics.corner_size).gap(4.0).center_y()
        .child(icon(s, "expui/toolwindows/palette.svg", dark_icons, 20.0, scale))
        .child(text("Components").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(d.colors.content))
        .child(row().size(d.metrics.arrow_min_size.width, d.metrics.arrow_min_size.height).center()
            .child(icon(s, d.icons.chevron_down.new_ui_path, dark_icons, 16.0, scale))), "tb_view", true);
    let dropdown = if drop_f.pressed { dropdown.fill(d.colors.background_pressed) }
        else if drop_f.hovered { dropdown.fill(d.colors.background_hovered) } else { dropdown };
    let theme_f = s.ix.state("tb_theme", true);
    let next = match s.mode { Mode::Light => "Light with light header", Mode::LightHeader => "Dark", Mode::Dark => "Light" };
    let mut theme = row().key("tb_theme").role("button").label(next).focusable(true).no_focus_ring()
        .size(30.0, 30.0).radius(4.0).center()
        .child(icon(s, if s.mode == Mode::Dark { "expui/meetNewUi/darkTheme.svg" } else { "expui/meetNewUi/lightTheme.svg" }, dark_icons, 20.0, scale))
        .on_press(|s: &mut App, tx: &mut rune::Tx| { tx.instant(); s.mode = match s.mode { Mode::Light => Mode::LightHeader, Mode::LightHeader => Mode::Dark, Mode::Dark => Mode::Light } });
    // Jewel's title bar icon button style (its hovered and pressed colours are swapped; see
    // docs/JEWEL_FINDINGS.md). Ruwel follows Jewel.
    let ib = &tb.icon_button_style.colors;
    let theme_bg = if theme_f.pressed { ib.background_pressed } else if theme_f.hovered { ib.background_hovered } else { ib.background };
    if let Some(bg) = theme_bg { theme = theme.fill(bg) }
    let theme = interactive::<App>(theme, "tb_theme", true);
    let h = m.height;
    // Jewel's `TitleBar(style = ...)`: the showcase passes the theme's title bar style, which is
    // what `title_bar` uses when no style is given.
    title_bar_with_style(tb, "title_bar", s.ix.window_active, Some(project_color(s.mode)), |_| row().w_full().h_full().center_y().pl(LEFT_INSET).pr(5.0)
        // The centred title sits behind the controls and takes no input.
        .child(row().absolute(0.0, 0.0).w_full().h(h).center().inert()
            .child(text(crate::ruwel::automation::title("Ruwel showcase")).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(scope.content)))
        .child(dropdown)
        .children(menu_bar)
        .child(el().grow(1.0))
        .child(row().size(h, h).center().child(theme)))
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    // `run` is for hot.sh: in the other builds, `fonts::app` does what it does.
    crate::ruwel::app_view::run(s, cx, |s, cx| crate::ruwel::inspector::wrap(s, cx, &theme(s.mode), |s, cx| view_pass(|| page(s, cx))))
}

/// Shows page `i`.
fn go_to(s: &mut App, i: usize) {
    s.section = i;
}

/// The menu bar (#540): the theme, and the pages in a submenu, each with a check mark on what shows.
fn menu_bar(s: &App) -> Vec<BarMenu<App>> {
    let mode = |key, title, mode: Mode| BarEntry::Item(BarItem::new(key, title, move |s: &mut App| s.mode = mode).checked(s.mode == mode));
    let pages = SECTIONS.iter().enumerate().map(|(i, title)| BarEntry::Item(
        BarItem::new(format!("menu_bar_page_{i}"), *title, move |s: &mut App| go_to(s, i)).checked(s.section == i))).collect();
    let next = BarItem::new("menu_bar_next", "Next Page", |s: &mut App| go_to(s, s.section + 1))
        .shortcut("mod+shift+n".parse().expect("a shortcut")).enabled(s.section + 1 < SECTIONS.len());
    vec![BarMenu::new("View", vec![
        mode("menu_bar_light", "Light", Mode::Light),
        mode("menu_bar_light_header", "Light with Light Header", Mode::LightHeader),
        mode("menu_bar_dark", "Dark", Mode::Dark),
        BarEntry::Separator,
        BarEntry::Submenu(BarMenu::new("Go to Page", pages)),
        BarEntry::Item(next),
    ])]
}

/// The Menus page's menu bar: a disabled menu, a submenu, a check mark and a shortcut.
fn sample_bar(s: &App) -> Vec<BarMenu<App>> {
    let item = |key, title, pick: &'static str| BarItem::new(key, title, move |s: &mut App| s.edit_picked = Some(pick));
    vec![
        BarMenu::new("File", vec![
            BarEntry::Item(item("sample_new", "New", "New").shortcut("mod+shift+k".parse().expect("a shortcut"))),
            BarEntry::Submenu(BarMenu::new("Open Recent", vec![
                BarEntry::Item(item("sample_recent", "ruwel", "Open Recent")),
            ])),
            BarEntry::Separator,
            BarEntry::Item(item("sample_save", "Save", "Save").enabled(false)),
        ]),
        BarMenu::new("View", vec![
            BarEntry::Item(BarItem::new("sample_toolbar", "Toolbar", |s: &mut App| s.sample_toolbar = !s.sample_toolbar).checked(s.sample_toolbar)),
            BarEntry::Item(item("sample_zoom", "Zoom In", "Zoom In")),
        ]),
        BarMenu::new("Run", vec![BarEntry::Item(item("sample_run", "Run", "Run"))]).enabled(false),
    ]
}

fn bar_parts(bar: Option<crate::ruwel::menu_bar::WindowBar>) -> (Option<El>, Option<El>) { bar.map_or((None, None), |b| (Some(b.bar), b.menu)) }

fn page(s: &App, cx: &mut Cx<App>) -> El {
    s.menu_bar.show(menu_bar(s));
    let t = &theme(s.mode).with_texts(texts(s.italian));
    let panel = t.global_colors.panel_background;
    let scale = cx.env().scale;
    let none;
    let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
    let (menu_bar, menu_bar_menu) = bar_parts(crate::ruwel::menu_bar::IN_WINDOW.then(||
        crate::ruwel::menu_bar::window_bar(cx, s, t, icons, "menu_bar", |s| &s.menu_bar, |s| &mut s.menu_bar, menu_bar(s))));
    let (sample_bar, sample_menu) = bar_parts((s.section == MENUS).then(||
        crate::ruwel::menu_bar::window_bar(cx, s, t, icons, "sample_bar", |s| &s.sample_bar, |s| &mut s.sample_bar, sample_bar(s))));
    let title_bar = title_bar(s, t, scale, menu_bar);
    // The Menus page's Edit button and its menu, built once: the page shows the button, and the
    // window root the menu.
    let (edit_button, edit_menu) = if s.section == MENUS { let v = edit_menu_button(s, cx, t); (Some(v.button), v.menu) } else { (None, None) };
    // The sections outgrow a short window, so the list scrolls.
    let nav = col().key("nav").w(180.0).h_full().fill(panel).scroll(rune::ScrollSpec { stick_bottom: false }).a11y_clip()
        .child(col().w_full().padding(8.0).gap(2.0).children((0..SECTIONS.len()).map(|i| nav_item(s, t, i))));
    // The Keymap page makes its popups together with the page.
    let (keymap, keymap_popups) = if s.section == KEYMAP { let (page, popups) = actions::keymap(s, cx, t, icons); (Some(page), popups) } else { Default::default() };
    // Tall sections (Layout, Scrolling, Lists, Speed search) outgrow a 420 pt window too.
    let content = col().key("content").grow(1.0).min_w(0.0).h_full().fill(panel).scroll(rune::ScrollSpec { stick_bottom: false }).a11y_clip()
        .child(col().w_full().padding(24.0).gap(24.0)
            .child(text(SECTIONS[s.section]).font(H1).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
            .child(keymap.unwrap_or_else(|| demo(s, cx, t, cx.env().scale, edit_button, sample_bar))));
    // Compose keeps focus when a press lands on nothing focusable; the root opts in (see the fixture).
    let root = col().w_full().h_full().fill(panel).role("none").on_press(|_: &mut App| {}).preserve_focus_on_press(true);
    let root = track_window_activation::<App>(root)
        // The banner is in one child with the title bar, so that the content keeps its place when the banner goes.
        .child(col().w_full().child(title_bar).children(bug_report::banners(s, t, icons, scale, |s: &App| &s.bug_report, |s: &mut App| &mut s.bug_report))
            .children(registry::banner(s, t, icons, scale, |s: &App| &s.registry_page, |s: &mut App| &mut s.registry_page)))
        .child(row().grow(1.0).w_full().min_h(0.0)
            .child(nav)
            .child(el().w(1.0).h_full().fill(t.global_colors.borders.normal))
            .child(content))
        // On each page, as in an app.
        .children(notifications::popup(s, cx, t, icons, |s: &App| &s.notifications_page, |s: &mut App| &mut s.notifications_page))
        .children(menu_bar_menu)
        .children(sample_menu)
        .children(keymap_popups)
        .children(if s.section == SETTINGS { settings::popup(s, cx, t, icons) } else { Vec::new() });
    // The Popups page's popup sits at the window root, after everything it covers.
    if s.section == POPUPS && s.menu_open { return root.child(popup_menu(s, cx, t)) }
    // So does the Combo boxes page's list.
    if s.section == COMBO_BOXES && s.combo_open { return root.child(combo_box_popup(s, cx, t, COMBO, || weekday_rows(s, t))) }
    if s.section == COMBO_BOXES && s.hour_open { return root.child(combo_box_popup(s, cx, t, HOUR, || hour_rows(s, t))) }
    if s.section == COMBO_BOXES && s.fruit.open { return root.child(list_combo_box_popup(s, cx, t, FRUIT)) }
    // And the Log viewer page's list of levels.
    if s.section == LOG_VIEWER && let Some(levels) = log_viewer::popup(s, cx, t, |s: &App| &s.log_page, |s: &mut App| &mut s.log_page) { return root.child(levels) }
    // And the About page's dialog.
    if s.section == ABOUT && let Some(icons) = &s.icons && let Some(dialog) = about::popup(s, cx, t, icons, |s: &App| &s.about, |s: &mut App| &mut s.about) { return root.child(dialog) }
    if s.section == UPDATES && let Some(dialog) = updates::popup(s, cx, t, |s: &App| &s.updates_page, |s: &mut App| &mut s.updates_page) { return root.child(dialog) }
    // And the Actions page's context menu or command palette.
    if s.section == ACTIONS && let Some(menu) = actions::popup(s, cx, t, icons) { return root.child(menu) }
    // And the bug report dialog, which the crash banner opens on each page.
    if let Some(icons) = &s.icons && let Some(dialog) = bug_report::popup(s, cx, t, icons, |s: &App| &s.bug_report, |s: &mut App| &mut s.bug_report) { return root.child(dialog) }
    // And the Background tasks page's list.
    if s.section == BACKGROUND_TASKS && let Some(list) = background_tasks::popup(s, cx, t, icons, |s: &App| &s.tasks_page, |s: &mut App| &mut s.tasks_page) { return root.child(list) }
    // And the Registry page's choices and question.
    if s.section == REGISTRY && let Some(popup) = registry::popup(s, cx, t, |s: &App| &s.registry_page, |s: &mut App| &mut s.registry_page) { return root.child(popup) }
    // And the Memory and CPU page's tooltip.
    if s.section == USAGE && let Some(tooltip) = usage::popup(s, cx, t, |s: &App| &s.usage_page) { return root.child(tooltip) }
    // And the Menus page's menu, with its open submenus.
    if let Some(menu) = edit_menu { return root.child(menu) }
    // And the Layout page's banner More menu.
    if s.section == LAYOUT && s.bn_more_open {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        return root.child(crate::ruwel::menu::popup_menu(cx, s, t, icons, bn_more_props(), crate::ruwel::banner::more_entries(&bn_more_links())));
    }
    // And the Links page's dropdown link's menu.
    if s.section == 3 && s.sort_open {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        return root.child(crate::ruwel::menu::popup_menu(cx, s, t, icons, sort_props(), sort_entries()));
    }
    // And the text menu of the Text fields and the Markdown page.
    if (s.section == TEXT_FIELDS || s.section == MARKDOWN) && s.text_menu.open.is_some() {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        if let Some(menu) = crate::ruwel::text_context_menu::text_context_menu(cx, s, t, icons) { return root.child(menu) }
    }
    // And the Got It page's balloons, below their buttons.
    if s.section == GOT_IT {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        let scale = cx.env().scale;
        let mut root = root;
        for b in [got_it_tooltip(s, cx, t, icons, scale).1, got_it_timed_tooltip(s, cx, t, icons, scale).1,
                  got_it_rich_tooltip(s, cx, t, icons, scale).1].into_iter().flatten() {
            root = root.child(b);
        }
        return root;
    }
    // And the Context menus page's menu, at the press point.
    if s.section == CONTEXT_MENUS && let Some(at) = s.ctx_at {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        return root.child(crate::ruwel::context_menu::context_menu(cx, s, t, icons, ctx_props(), at, ctx_entries()));
    }
    // And the Dialogs page's dialog.
    if s.section == DIALOGS && s.dialog_open { return root.child(showcase_dialog(s, cx, t)) }
    if s.section == DIALOGS && s.options_open { return options_dialog(s, cx, t, root) }
    // And the Tooltips page's open tooltip.
    if s.section == TOOLTIPS { return tooltip_popups(s, cx, t, root) }
    // And the Split buttons page's menu.
    if s.section == SPLIT_BUTTONS && s.run_open {
        let none;
        let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
        return root.child(crate::ruwel::split_button::split_button_menu(cx, s, t, icons, &run_button(), run_props(), run_entries()));
    }
    root
}

/// Scrollable containers with the host's scrollbars: one always visible, one shown while scrolling,
/// one as the system's preferences ask, one that scrolls sideways and one that scrolls both ways. Then two scroll
/// indicators, each on a virtual list.
fn scrolling_page(s: &App, cx: &Cx<App>, t: &Theme, scale: f32, body: El) -> El {
    use crate::ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
    let style = |v| t.scrollbar.style(ScrollbarPlatform::host(), v, TrackClickBehavior::JumpToSpot);
    let rows = || {
        let mut c = col().w_full();
        for n in 1..=30 { c = c.child(text(format!("Row {n}")).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color).w_full().h(24.0).pl(8.0)); }
        c
    };
    let mut columns = row().h_full();
    for n in 1..=12 { columns = columns.child(text(format!("Column {n}")).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color).w(96.0).h_full().pl(8.0).pt(8.0)); }
    let mut cells = col();
    for r in 1..=20 {
        cells = cells.child(row().children((1..=8).map(|c| text(format!("{r}, {c}")).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color).w(72.0).h(24.0).pl(8.0))));
    }
    let framed = |e: El| frame(t, e);
    let column = |keys: ScrollKeys, style: &crate::ruwel::theme::ScrollbarStyle, label: &str| col().gap(8.0).items_start()
        .child(framed(vertically_scrollable_container(s, cx, t, scale, keys, style, rows()).w(140.0).h(160.0)))
        .child(caption(t, label.into()));
    let indicator = |keys: ScrollKeys, kind, label: &str| {
        let (row_theme, slot) = (t.clone(), keys.container.as_str().to_owned());
        let rows = col().growth(rune::GrowthSpec::default()).virtual_rows(1000, 24.0, move |_: &App, i| format!("{slot}_row_{i}").into(),
            move |_: &App, i| text(format!("Row {}", i + 1)).font(row_theme.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(row_theme.content_color).w_full().h(24.0).pl(8.0));
        let viewport = col().scroll(rune::ScrollSpec::default());
        col().gap(8.0).items_start()
            .child(framed(crate::ruwel::scroll_indicator(s, cx, scale, keys, &style(kind), crate::ruwel::IndicatorOptions::default(), viewport, rows).w(160.0).h(120.0)))
            .child(caption(t, label.into()))
    };
    body.items_start()
        .child(row().gap(24.0)
            .child(column(ScrollKeys { container: crate::ruwel::UiKey::lit("sc_always"), content: crate::ruwel::UiKey::lit("sc_always_content"), scrollbar: crate::ruwel::UiKey::lit("sc_always_bar") },
                &style(VisibilityKind::AlwaysVisible), "Always visible"))
            .child(column(ScrollKeys { container: crate::ruwel::UiKey::lit("sc_when"), content: crate::ruwel::UiKey::lit("sc_when_content"), scrollbar: crate::ruwel::UiKey::lit("sc_when_bar") },
                &style(VisibilityKind::WhenScrolling), "When scrolling"))
            .child(column(ScrollKeys { container: crate::ruwel::UiKey::lit("sc_system"), content: crate::ruwel::UiKey::lit("sc_system_content"), scrollbar: crate::ruwel::UiKey::lit("sc_system_bar") },
                &t.scrollbar.system_style(cx), "System setting")))
        .child(caption(t, "An overlay scrollbar shows while you scroll and while the pointer is over it. The third follows your system's scroll bar settings.".into()).wrap().w(468.0))
        .child(framed(horizontally_scrollable_container(s, cx, t, scale, ScrollKeys { container: crate::ruwel::UiKey::lit("sc_across"), content: crate::ruwel::UiKey::lit("sc_across_content"), scrollbar: crate::ruwel::UiKey::lit("sc_across_bar") },
            &style(VisibilityKind::AlwaysVisible), columns).w(344.0).h(64.0)))
        .child(caption(t, "A container that scrolls sideways".into()))
        .child(framed(crate::ruwel::two_way_scrollable_container(s, cx, scale, crate::ruwel::TwoWayScrollKeys {
            container: crate::ruwel::UiKey::lit("sc_both"), content: crate::ruwel::UiKey::lit("sc_both_content"),
            vertical_scrollbar: crate::ruwel::UiKey::lit("sc_both_down"), horizontal_scrollbar: crate::ruwel::UiKey::lit("sc_both_across"),
        }, &style(VisibilityKind::AlwaysVisible), cells).w(344.0).h(136.0)))
        .child(caption(t, "Two-way scrolling, across and down".into()))
        .child(row().gap(24.0)
            .child(indicator(ScrollKeys { container: crate::ruwel::UiKey::lit("si_always"), content: crate::ruwel::UiKey::lit("si_always_rows"), scrollbar: crate::ruwel::UiKey::lit("si_always_bar") },
                VisibilityKind::AlwaysVisible, "Scroll indicators: always visible"))
            .child(indicator(ScrollKeys { container: crate::ruwel::UiKey::lit("si_when"), content: crate::ruwel::UiKey::lit("si_when_rows"), scrollbar: crate::ruwel::UiKey::lit("si_when_bar") },
                VisibilityKind::WhenScrolling, "Overlay indicators")))
        .child(tab_strips(s, cx, t, scale))
}

/// The Lists page's long list: 500 files, two of them section rows that can't be selected.
fn showcase_files() -> crate::ruwel::selectable_list::SelectableList {
    use crate::ruwel::selectable_list::{ListItem, SelectableList};
    let items = (0..500).map(|i| match i {
        0 => ListItem::new("sc_files_src", "src/").fixed(),
        250 => ListItem::new("sc_files_tests", "tests/").fixed(),
        _ => ListItem::new(format!("sc_file_{i}"), format!("file_{i:03}.rs")),
    }).collect();
    let mut list = SelectableList::new(items, crate::ruwel::list_selection::SelectionMode::Multiple);
    list.selection = crate::ruwel::list_selection::ListSelection::of(&["sc_file_2", "sc_file_3", "sc_file_5"], Some(5));
    list
}

/// The Lists page's short list, which selects one row.
fn showcase_branches() -> crate::ruwel::selectable_list::SelectableList {
    use crate::ruwel::selectable_list::{ListItem, SelectableList};
    let items = ["main", "release/1.0", "feature/lists", "fix/scrolling", "docs"].iter().enumerate()
        .map(|(i, b)| ListItem::new(format!("sc_branch_{i}"), *b)).collect();
    let mut list = SelectableList::new(items, crate::ruwel::list_selection::SelectionMode::Single);
    list.selection = crate::ruwel::list_selection::ListSelection::of(&["sc_branch_2"], Some(2));
    list
}

/// The Lists page's tree: a small project, with src and its main package open.
fn showcase_project() -> crate::ruwel::lazy_tree::LazyTree {
    use crate::ruwel::tree::TreeItem;
    let files = |dir: &str, names: &[&str]| names.iter().map(|n| TreeItem::leaf(format!("sc_tree_{dir}/{n}"), *n)).collect::<Vec<_>>();
    let roots = vec![
        TreeItem::node("sc_tree_src", "src", vec![
            TreeItem::node("sc_tree_main", "main", files("main", &["App.kt", "Main.kt", "Settings.kt", "Theme.kt"])),
            TreeItem::node("sc_tree_test", "test", files("test", &["AppTest.kt", "SettingsTest.kt"])),
        ]),
        TreeItem::node("sc_tree_res", "resources", (0..40).map(|i| TreeItem::leaf(format!("sc_tree_res/{i}"), format!("icon_{i:02}.svg"))).collect()),
        TreeItem::node("sc_tree_docs", "docs", files("docs", &["README.md", "CHANGELOG.md"])),
        TreeItem::leaf("sc_tree_gradle", "build.gradle.kts"),
    ];
    let mut tree = crate::ruwel::lazy_tree::LazyTree::new(roots, &["sc_tree_src", "sc_tree_main"]);
    tree.selection = crate::ruwel::list_selection::ListSelection::of(&["sc_tree_main/App.kt", "sc_tree_main/Main.kt"], Some(2));
    tree
}

/// Selectable lists, one that selects many rows and one that selects one, and a tree.
/// A 1-point border around `content`, which lays out inside it (#243). Rune's border takes no
/// room and draws under the children, so a list or tree filling its frame would paint the row
/// it cuts off over the bottom border; Compose's `Modifier.border` draws over the content instead.
fn frame(t: &Theme, content: El) -> El {
    col().border(1.0, t.global_colors.borders.normal).border_layout().child(content)
}

fn lists_page(s: &App, t: &Theme, scale: f32, body: El) -> El {
    use crate::ruwel::selectable_list::{ListAccess, selectable_lazy_column};
    let files = ListAccess::new(|s: &App| &s.files, |s: &mut App| &mut s.files);
    let branches = ListAccess::new(|s: &App| &s.branches, |s: &mut App| &mut s.branches);
    let framed = |e: El| frame(t, e);
    body
        .child(row().w_full().gap(24.0).items_start()
            .child(col().gap(8.0).items_start().grow(1.0).min_w(222.0)
                .child(framed(col().w(220.0).h(240.0).child(selectable_lazy_column(s, t, "sc_files", files))))
                .child(row().w_full().child(caption(t, "500 rows; Shift and ⌘ (Ctrl) select many".into()).wrap().grow(1.0).min_w(0.0))))
            .child(col().gap(8.0).items_start().grow(1.0).min_w(222.0)
                .child(framed(col().w(180.0).h(120.0).child(selectable_lazy_column(s, t, "sc_branches", branches))))
                .child(row().w_full().child(caption(t, "Selects one row".into()).wrap().grow(1.0).min_w(0.0)))
            .children(s.icons.as_ref().map(|icons| {
                use crate::ruwel::lazy_tree::{TreeAccess, lazy_tree};
                let project = TreeAccess::new(|s: &App| &s.project, |s: &mut App| &mut s.project, |_, _| {}, |s: &mut App, key| s.opened = Some(key.to_string()));
                let opened = s.opened.as_deref().and_then(|k| k.rsplit('/').next()).unwrap_or("nothing yet");
                col().gap(8.0).pt(16.0).w_full().items_start()
                    .child(framed(col().w(220.0).h(168.0).child(lazy_tree(s, t, icons, scale, "sc_tree", project))))
                    .child(row().w_full().child(caption(t, format!("Double-click: {opened}")).wrap().grow(1.0).min_w(0.0)))
            }))))
}

/// The names the Speed search page matches.
const SEARCH_NAMES: [&str; 12] = [
    "getCurrentUser", "setCurrentUser", "CurrentUserProvider", "UserCache", "getCachedUsers", "currentThread",
    "SpeedSearchMatcher", "searchMatchStyle", "XMLHttpRequest", "HttpRequestBuilder", "README.md", "build.gradle.kts",
];

/// The files of the Speed search page's list.
const SEARCH_FILES: [&str; 24] = [
    "AndroidManifest.xml", "build.gradle.kts", "settings.gradle.kts", "gradle.properties", "README.md", "MainActivity.kt",
    "MainViewModel.kt", "SettingsScreen.kt", "SettingsViewModel.kt", "FeedRepository.kt", "FeedParser.kt", "HttpClient.kt",
    "ImageLoader.kt", "Navigation.kt", "NotificationHelper.kt", "ReaderScreen.kt", "SearchBar.kt", "SearchViewModel.kt",
    "SyncWorker.kt", "Theme.kt", "UrlUtils.kt", "UserProfile.kt", "strings.xml", "libs.versions.toml",
];
fn showcase_search_files() -> crate::ruwel::selectable_list::SelectableList {
    use crate::ruwel::selectable_list::{ListItem, SelectableList};
    let items = SEARCH_FILES.iter().enumerate().map(|(i, f)| ListItem::new(format!("sc_search_file_{i}"), *f)).collect();
    SelectableList::new(items, crate::ruwel::list_selection::SelectionMode::Single)
}
/// The Speed search page's tree: a small project, with src and its main package open, and a test
/// package and docs that stay closed until opened, so a search finds only the rows that show.
fn showcase_search_tree() -> crate::ruwel::lazy_tree::LazyTree {
    use crate::ruwel::tree::TreeItem;
    let files = |dir: &str, names: &[&str]| names.iter().map(|n| TreeItem::leaf(format!("sc_stree_{dir}/{n}"), *n)).collect::<Vec<_>>();
    let roots = vec![
        TreeItem::node("sc_stree_src", "src", vec![
            TreeItem::node("sc_stree_main", "main", files("main", &["App.kt", "MainViewModel.kt", "Settings.kt", "SettingsScreen.kt", "Theme.kt"])),
            TreeItem::node("sc_stree_test", "test", files("test", &["AppTest.kt", "SettingsTest.kt"])),
        ]),
        TreeItem::node("sc_stree_docs", "docs", files("docs", &["README.md", "settings.md"])),
        TreeItem::leaf("sc_stree_settings", "settings.gradle.kts"),
        TreeItem::leaf("sc_stree_build", "build.gradle.kts"),
    ];
    crate::ruwel::lazy_tree::LazyTree::new(roots, &["sc_stree_src", "sc_stree_main"])
}
const SEARCH_TREE: crate::ruwel::lazy_tree::TreeAccess<App> = crate::ruwel::lazy_tree::TreeAccess::new(|s| &s.search_tree, |s| &mut s.search_tree, |_, _| {}, |_, _| {});
const TREE_SEARCH: crate::ruwel::speed_search::SearchAccess<App> =
    crate::ruwel::speed_search::SearchAccess::new(|s| &s.tree_search, |s| &mut s.tree_search);
const SEARCH_FILES_LIST: crate::ruwel::selectable_list::ListAccess<App> =
    crate::ruwel::selectable_list::ListAccess::new(|s| &s.search_files, |s| &mut s.search_files);
const FILE_SEARCH: crate::ruwel::speed_search::SearchAccess<App> =
    crate::ruwel::speed_search::SearchAccess::new(|s| &s.file_search, |s| &mut s.file_search);

/// Speed search's matcher (`ruwel::search`) on a fixed list of names: the parts of each name that
/// the typed pattern matches are highlighted with Jewel's Int UI search match colours, and the names
/// that don't match are dimmed. Beside it, a list with Jewel's `SpeedSearchArea`: typing in the
/// focused list shows the search input above it, highlights the matches and selects one. Below it,
/// the same over a tree, which matches the rows it shows.
fn speed_search_page(s: &App, cx: &Cx<App>, t: &Theme, scale: f32, body: El) -> El {
    use crate::ruwel::search::{MatchResult, MatchingCaseSensitivity, SpeedSearchMatcher};
    let matcher = SpeedSearchMatcher::pattern(&s.query.text, false, MatchingCaseSensitivity::None, "");
    // `IntUiSearchMatchStyling`: yellow 7 behind #323232 in the light theme, yellow 5 behind black in
    // the dark one.
    let (bg, fg) = if t.is_dark { (t.palette.yellow(5), rune::color::hex("#000000").expect("valid hex")) } else { (t.palette.yellow(7), rune::color::hex("#323232").expect("valid hex")) };
    let mut matched = 0;
    let rows: Vec<El> = SEARCH_NAMES.iter().map(|name| {
        let label = text(*name).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both);
        match matcher.matches(name) {
            MatchResult::Match(ranges) => {
                matched += 1;
                let spans: Vec<rune::Span> = ranges.iter().map(|r| rune::Span { start: r.start as u32, end: r.end as u32, color: Some(fg), bg: Some(bg), bg_pad: 1.0, ..Default::default() }).collect();
                row().h(24.0).center_y().child(label.color(t.content_color).spans(spans))
            }
            MatchResult::NoMatch => row().h(24.0).center_y().child(label.color(t.global_colors.text.info)),
        }
    }).collect();
    let matcher = col().gap(8.0).items_start().grow(1.0).min_w(240.0)
        .child(row().w(240.0).child(text_field::<App>(s, t, "sc_search_query", &s.query, "Type a name", true, query_edit)))
        .child(row().w_full().child(caption(t, format!("{matched} of {} names match; try gcu, CU or hreq", SEARCH_NAMES.len())).wrap().grow(1.0).min_w(0.0)))
        .child(col().children(rows));
    // The search input opens above the list, over the caption.
    let list = frame(t, col().w(220.0).h(240.0)
        .child(crate::ruwel::speed_search::speed_searchable_lazy_column(s, cx, t, s.icons.as_ref(), scale, "sc_search_files", "sc_search_input",
            SEARCH_FILES_LIST, FILE_SEARCH)));
    // The tree's input opens above it, over the gap and the caption.
    let tree = s.icons.as_ref().map(|icons| frame(t, col().w(220.0).h(200.0)
        .child(crate::ruwel::speed_search::speed_searchable_tree(s, cx, t, icons, scale, "sc_search_tree", "sc_search_tree_input",
            SEARCH_TREE, TREE_SEARCH))));
    let searched = col().gap(8.0).items_start().grow(1.0).min_w(222.0)
        .child(row().w_full().child(caption(t, "Press a row, then type: try set, vm or url".into()).wrap().grow(1.0).min_w(0.0)))
        .child(el().h(20.0))
        .child(list)
        .child(el().h(8.0))
        .child(row().w_full().child(caption(t, "In a tree: try set, then open test".into()).wrap().grow(1.0).min_w(0.0)))
        .child(el().h(20.0))
        .children(tree);
    body.child(row().w_full().gap(24.0).items_start().child(matcher).child(searched))
}

/// The Popups page's section.
const POPUPS: usize = 20;

/// The Popups page's handlers: a press outside or Escape closes the popup.
fn popup_handlers() -> PopupHandlers<App> { PopupHandlers::dismiss(|s: &mut App, tx| { s.menu_open = false; popup::closed(s, tx) }) }

/// A native popup window (`ruwel::popup`, #389), focusable as Jewel's `PopupContainer`: the button
/// opens it and keeps its focus outline, and the content behind it takes no hover or press while it
/// is open. Every Ruwel popup is a native window; the in-window primitive is for an app's own special
/// cases only (`ruwel::in_window_popup`), and no page shows it.
fn popups_page(s: &App, t: &Theme, body: El) -> El {
    let open = button(s, t, "sc_popup_open", "Open popup", ButtonKind::Outlined, true, |s: &mut App| if !s.menu_open { s.menu_open = true; popup::opened(s, "sc_popup") });
    let picked = s.picked.unwrap_or("nothing yet");
    // The captions sit above the button, so the popup opens over empty space.
    body
        .child(caption(t, "A press outside the popup or Escape closes it".into()))
        .child(caption(t, format!("Picked: {picked}")))
        .children((!cfg!(target_arch = "wasm32")).then(|| caption(t, "A second window with the same state. What you pick in its menu shows here too (shared_popup::shared_window).".into()).wrap().w(468.0)))
        .child(row().gap(8.0).child(popup::button_opener(open, "sc_popup_open", |s: &App| s.menu_open, PopupProperties::FOCUSABLE, popup_handlers()))
            .children((!cfg!(target_arch = "wasm32")).then(|| crate::ruwel::button::button_tx(s, t, "sc_second_open", "Open second window", ButtonKind::Outlined, true, open_second_window))))
}

/// Opens the Popups page's second window, or brings it to the front if it is open.
fn open_second_window(s: &mut App, tx: &mut rune::Tx) {
    if let Some(window) = s.second.as_ref().filter(|window| !window.is_closed()) { return window.focus() }
    s.second = Some(crate::ruwel::shared_popup::shared_window(rune::SharedWindowSpec::new("second", "Second window", (320.0, 200.0), second_window), |spec| tx.open_shared_window(spec)));
}

fn second_window(s: &App, cx: &mut Cx<App>) -> El {
    use crate::ruwel::menu::{MenuButton, MenuEntry, MenuItem};
    crate::ruwel::app_view::run(s, cx, |s, cx| {
        let t = &theme(s.mode).with_texts(texts(s.italian));
        let item = |key: &'static str, label: &'static str| MenuEntry::Item(MenuItem::new(key, label, move |s: &mut App| s.picked = Some(label)));
        let menu = MenuButton::new("sc_second_menu", "Pick", |s: &App| &s.second_menu, |s: &mut App| &mut s.second_menu)
            .entries(vec![item("sc_second_cut", "Cut"), item("sc_second_copy", "Copy"), item("sc_second_paste", "Paste")]);
        let menu = match &s.icons { Some(icons) => menu.icons(icons).view(s, cx, t), None => menu.view(s, cx, t) };
        col().w_full().h_full().padding(16.0).gap(8.0).fill(t.global_colors.panel_background)
            .child(caption(t, format!("Picked: {}", s.picked.unwrap_or("nothing yet"))))
            .child(row().child(menu.button))
            .children(menu.menu)
    })
}

/// The Popups page's popup, a native popup window (#389) with the look of Jewel's Int UI
/// `PopupContainerStyle`: an 8 pt corner, 2 pt below the button, on background gray 14 (light) or
/// gray 2 (dark). Its border is the platform's (`popup::native_border`), and the system draws its
/// window's shadow.
fn popup_menu(s: &App, cx: &Cx<App>, t: &Theme) -> El {
    let bg = if t.is_dark { t.palette.gray(2) } else { t.palette.gray(14) };
    let t = t.clone();
    popup::popup_view(s, cx, "sc_popup", PopupProperties::FOCUSABLE, popup_handlers(),
        PopupPlacement::Anchored { anchor: "sc_popup_open".into(), side: Side::Bottom, align: Align::Start, gap: 2.0 },
        move |s, _| {
            let item = |key: &'static str, label: &'static str, pick: fn(&mut App)| button(s, &t, key, label, ButtonKind::Outlined, true, pick).w_full();
            col().w(140.0).padding(8.0).gap(6.0).fill(bg).border(popup::native_border(&t).0, popup::native_border(&t).1).radius(8.0)
                .child(item("sc_popup_cut", "Cut", |s| s.picked = Some("Cut")))
                .child(item("sc_popup_copy", "Copy", |s| s.picked = Some("Copy")))
                .child(item("sc_popup_paste", "Paste", |s| s.picked = Some("Paste")))
        })
}

/// The Dialogs page's section.
const DIALOGS: usize = 29;

/// The Dialogs page: a button opens the dialog (`ruwel::dialog`, #492), and a caption says how it
/// closed last. Jewel's standalone sample has no dialog page, as Jewel has no dialog component; the
/// `dialogs` parity fixture builds the same dialog in Jewel by hand.
fn dialogs_page(s: &App, t: &Theme, body: El) -> El {
    let open = button(s, t, "sc_dialog_open", "Open dialog", ButtonKind::Outlined, true,
        |s: &mut App| { s.dialog_open = true; crate::ruwel::dialog::opened(s, "sc_dialog") });
    let options = button(s, t, "sc_options_open", "Open options", ButtonKind::Outlined, true,
        |s: &mut App| { s.options_open = true; crate::ruwel::dialog::opened(s, "sc_options") });
    let result = s.dialog_result.unwrap_or("not closed yet");
    let colour = OPTION_COLOURS[s.options_list.selected];
    let picked = s.options_picked.unwrap_or("nothing yet");
    body
        .child(caption(t, "A modal dialog in a native popup window, centred in the window. Tab moves the focus inside it, and Escape closes it.".into()).wrap().w(468.0))
        .child(caption(t, format!("Closed with: {result}")))
        .child(row().child(open))
        .child(caption(t, "A dialog with a combo box and a menu button. Their popups open over the dialog and take the pointer and the keys (dialog::dialog_popups).".into()).wrap().w(468.0))
        .child(caption(t, format!("Colour: {colour}. Menu: {picked}.")))
        .child(row().child(options))
}

/// The Options dialog's colours.
const OPTION_COLOURS: &[&str] = &["Red", "Green", "Blue"];
/// The Options dialog's list combo box.
const OPTIONS_LIST: crate::ruwel::ListComboBoxProps<App> = crate::ruwel::ListComboBoxProps::new("sc_options_list", "sc_options_list_popup", true, OPTION_COLOURS,
    |s| &s.options_list, |s| &mut s.options_list);

/// The Dialogs page's Options dialog (#662): a list combo box and a More button with a menu, whose
/// popups are attached with `dialog::dialog_popups`, and a Close button.
fn options_dialog(s: &App, cx: &Cx<App>, t: &Theme, root: El) -> El {
    fn close(s: &mut App, tx: &mut rune::Tx) { s.options_open = false; crate::ruwel::dialog::closed(s, tx) }
    use crate::ruwel::menu::{MenuButton, MenuEntry, MenuItem};
    let menu = MenuButton::new("sc_options_more", "More", |s: &App| &s.options_menu, |s: &mut App| &mut s.options_menu)
        .menu_key("sc_options_menu")
        .entries(vec![
            MenuEntry::Item(MenuItem::new("sc_options_reset", "Reset", |s: &mut App| { s.options_picked = Some("Reset"); s.options_list.selected = 0 })),
            MenuEntry::Item(MenuItem::new("sc_options_copy", "Copy settings", |s: &mut App| s.options_picked = Some("Copy settings"))),
        ]);
    // The button and the field go in the dialog, so they are built in the dialog's popup scope, as
    // the body is.
    let menu = crate::ruwel::interaction::in_popup_scope("sc_options", || match &s.icons { Some(icons) => menu.icons(icons).view(s, cx, t), None => menu.view(s, cx, t) });
    let field = crate::ruwel::interaction::in_popup_scope("sc_options", || crate::ruwel::list_combo_box(s, t, s.icons.as_ref(), cx.env().scale, OPTIONS_LIST).w(120.0));
    let popups = || [s.options_list.open.then(|| crate::ruwel::list_combo_box_popup(s, cx, t, OPTIONS_LIST)), menu.menu].into_iter().flatten().collect::<Vec<_>>();
    root.child(crate::ruwel::dialog::dialog(cx, t, crate::ruwel::dialog::DialogSpec::new("sc_options", "Options", 260.0), close,
            || row().gap(8.0).center_y().child(field).child(menu.button),
            || vec![crate::ruwel::button::button_tx(s, t, "sc_options_close", "Close", ButtonKind::Default, true, close).autofocus().default_button()]))
        .child(crate::ruwel::dialog::dialog_popups(cx, "sc_options", popups))
}

/// The Dialogs page's dialog: the title, a body text, and Don't Save, Cancel and Save, which
/// focuses itself when the dialog opens. Each button closes it.
fn showcase_dialog(s: &App, cx: &Cx<App>, t: &Theme) -> El {
    fn close(s: &mut App, how: &'static str, tx: &mut rune::Tx) { s.dialog_result = Some(how); s.dialog_open = false; crate::ruwel::dialog::closed(s, tx) }
    let scale = cx.env().scale;
    let action = |key: &'static str, label: &'static str, kind: ButtonKind, how: &'static str| {
        crate::ruwel::button::button_tx(s, t, key, label, kind, true, move |s: &mut App, tx: &mut rune::Tx| close(s, how, tx))
    };
    let body = "Your changes will be lost if you close the file without saving.";
    crate::ruwel::dialog::dialog(cx, t, crate::ruwel::dialog::DialogSpec::new("sc_dialog", "Save changes?", 300.0), |s: &mut App, tx| close(s, "Escape", tx),
        || col().key("sc_dialog_body").label(body).w_full().child(crate::ruwel::wrapping::wrapping_text(&t.default_text_style, scale, body).color(t.content_color)),
        || vec![
            action("sc_dialog_discard", "Don't Save", ButtonKind::Outlined, "Don't Save"),
            action("sc_dialog_cancel", "Cancel", ButtonKind::Outlined, "Cancel"),
            action("sc_dialog_save", "Save", ButtonKind::Default, "Save").autofocus().default_button(),
        ])
}

/// The Combo boxes page's section.
const COMBO_BOXES: usize = 21;

/// The Menus page's section.
const MENUS: usize = 22;

/// The Menus page's Edit button and its menu, in one call (`menu::MenuButton`, #538): the menu
/// opens below the button, at its start. The page shows the button, and the window root the menu,
/// which as a native popup hangs from the root (`page`).
fn edit_menu_button(s: &App, cx: &Cx<App>, t: &Theme) -> crate::ruwel::menu::MenuButtonView {
    let button = crate::ruwel::menu::MenuButton::new("sc_edit_open", "Edit", |s: &App| &s.edit, |s: &mut App| &mut s.edit)
        .menu_key("sc_edit_menu")
        .entries(edit_entries());
    match &s.icons { Some(icons) => button.icons(icons).view(s, cx, t), None => button.view(s, cx, t) }
}

/// The Menus page's entries: Cut, Copy and Paste with icons and keybindings, a separator, a Find
/// submenu with a nested Find in submenu, and a disabled Go to Line.
fn edit_entries() -> Vec<crate::ruwel::menu::MenuEntry<App>> {
    use crate::ruwel::icons::AllIconsKeys::Actions;
    use crate::ruwel::menu::{MenuEntry, MenuItem, Submenu};
    let item = |key, label, pick: fn(&mut App)| MenuItem::new(key, label, pick);
    let find_in = Submenu::new("sc_edit_find_in", "sc_edit_find_in_menu", "Find in", vec![
        MenuEntry::Item(item("sc_edit_project", "Project", |s| s.edit_picked = Some("Find in Project"))),
        MenuEntry::Item(item("sc_edit_module", "Module", |s| s.edit_picked = Some("Find in Module"))),
    ]);
    let find = Submenu::new("sc_edit_find", "sc_edit_find_menu", "Find", vec![
        MenuEntry::Item(item("sc_edit_find_text", "Find…", |s| s.edit_picked = Some("Find")).icon(Actions::Find).keybinding(&["⌘", "F"])),
        MenuEntry::Item(item("sc_edit_replace", "Replace…", |s| s.edit_picked = Some("Replace")).icon(Actions::Replace).keybinding(&["⌘", "R"])),
        MenuEntry::Submenu(find_in),
    ]);
    vec![
        MenuEntry::Item(item("sc_edit_cut", "Cut", |s| s.edit_picked = Some("Cut")).icon(Actions::MenuCut).keybinding(&["⌘", "X"])),
        MenuEntry::Item(item("sc_edit_copy", "Copy", |s| s.edit_picked = Some("Copy")).icon(Actions::Copy).keybinding(&["⌘", "C"])),
        MenuEntry::Item(item("sc_edit_paste", "Paste", |s| s.edit_picked = Some("Paste")).icon(Actions::MenuPaste).keybinding(&["⌘", "V"])),
        MenuEntry::Separator,
        MenuEntry::Submenu(find),
        MenuEntry::Item(item("sc_edit_line", "Go to Line…", |s| s.edit_picked = Some("Go to Line")).keybinding(&["⌘", "L"]).enabled(false)),
    ]
}

/// Jewel's popup menu (`ruwel::menu`): the Edit button opens it, the arrows, Tab, hover and Right
/// and Left move through it and its submenus, and a click, Enter or Space picks an item. A click on a
/// submenu item opens its submenu and leaves it open, as Jewel 0.43's (#480).
fn menus_page(s: &App, t: &Theme, body: El, edit_button: Option<El>, sample_bar: Option<El>) -> El {
    let picked = s.edit_picked.unwrap_or("nothing yet");
    // The captions sit above the button, so the menu opens over empty space.
    body
        .child(caption(t, "The arrows, Tab and the pointer move through it".into()))
        .child(caption(t, "Right opens a submenu and Left closes it".into()))
        .child(caption(t, "A click on a submenu item opens it and never closes it".into()))
        .child(caption(t, "One MenuButton call builds the button and its menu".into()))
        .child(caption(t, format!("Picked: {picked}")))
        .child(caption(t, "On Windows, Linux and the web, a menu bar sits in the window: F10 opens it".into()))
        .child(row().fill(t.title_bar.colors.background).padding(5.0).radius(6.0).children(sample_bar))
        .child(row().children(edit_button))
}

/// The Context menus page's section.
const CONTEXT_MENUS: usize = 25;
const GOT_IT: usize = 26;
const RUNTIME_LIST: usize = 27;
const TYPOGRAPHY: usize = 28;

/// A list built at run time from the app's `Vec<Task>` with the standard components and no
/// `Box::leak` (#527, the "done when" of #441): each row's checkbox, rename link and remove button
/// take keys built from the task's id, not its place, so hover, press and focus stay with their
/// task as rows are added above them or removed.
fn runtime_list_page(s: &App, t: &Theme, icons: &Icons, scale: f32, body: El) -> El {
    let rows = s.tasks.iter().map(|task| {
        let id = task.id;
        let at = move |s: &App| s.tasks.iter().position(|t| t.id == id);
        // The row takes the task's key too: Rune names an unkeyed element by its place among its
        // siblings in the focus path, so an unkeyed row would hand its focus to a new path, and
        // drop it, as soon as a row goes in or out above it.
        row().key(format!("task{id}")).gap(8.0).center_y()
            .child(checkbox(s, t, icons, scale, format!("task{id}_done"), task.name.clone(), task.done, true,
                move |s: &mut App| if let Some(i) = at(s) { s.tasks[i].done = !s.tasks[i].done }).w(200.0))
            .child(link(s, t, scale, format!("task{id}_rename"), "Rename", true,
                move |s: &mut App| if let Some(i) = at(s) { s.tasks[i].name = format!("{} (renamed)", s.tasks[i].name) }))
            .child(icon_button(s, t, icons, scale, format!("task{id}_remove"), format!("Remove {}", task.name), AllIconsKeys::General::Close, true,
                move |s: &mut App| s.tasks.retain(|t| t.id != id)))
    });
    body
        .child(row().gap(8.0).center_y()
            .child(button(s, t, "task_add", "Add task", ButtonKind::Outlined, true, |s: &mut App| {
                let id = s.next_task;
                s.next_task += 1;
                s.tasks.insert(0, Task { id, name: format!("Task {id}"), done: false });
            }))
            .child(caption(t, format!("{} tasks, keyed by id", s.tasks.len()))))
        .child(col().gap(4.0).children(rows))
}
const TEXT_FIELDS: usize = 5;

/// The Context menus page's menu: in its area; a dismissal closes it.
fn ctx_props() -> crate::ruwel::menu::MenuProps<App> {
    crate::ruwel::menu::MenuProps {
        key: "sc_ctx_menu".into(), anchor: "sc_ctx_area".into(), alignment: crate::ruwel::menu_position::HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
        state: |s| &s.ctx_menu, state_mut: |s| &mut s.ctx_menu,
        on_dismiss: std::rc::Rc::new(|s: &mut App, _, tx| { s.ctx_at = None; popup::closed(s, tx) }),
    }
}

/// The Context menus page's entries: Cut, Copy and Paste with icons, a separator, a disabled Go
/// to Line, and Select All.
fn ctx_entries() -> Vec<crate::ruwel::menu::MenuEntry<App>> {
    use crate::ruwel::icons::AllIconsKeys::Actions;
    use crate::ruwel::menu::{MenuEntry, MenuItem, Submenu};
    let item = |key, label, pick: fn(&mut App)| MenuItem::new(key, label, pick);
    let share = Submenu::new("sc_ctx_share", "sc_ctx_share_menu", "Share", vec![
        MenuEntry::Item(item("sc_ctx_link", "Copy Link", |s| s.ctx_picked = Some("Copy Link"))),
        MenuEntry::Item(item("sc_ctx_email", "Email", |s| s.ctx_picked = Some("Email"))),
    ]);
    vec![
        MenuEntry::Item(item("sc_ctx_cut", "Cut", |s| s.ctx_picked = Some("Cut")).icon(Actions::MenuCut)),
        MenuEntry::Item(item("sc_ctx_copy", "Copy", |s| s.ctx_picked = Some("Copy")).icon(Actions::Copy)),
        MenuEntry::Item(item("sc_ctx_paste", "Paste", |s| s.ctx_picked = Some("Paste")).icon(Actions::MenuPaste)),
        MenuEntry::Separator,
        MenuEntry::Submenu(share),
        MenuEntry::Item(item("sc_ctx_line", "Go to Line…", |s| s.ctx_picked = Some("Go to Line")).enabled(false)),
        MenuEntry::Item(item("sc_ctx_all", "Select All", |s| s.ctx_picked = Some("Select All"))),
    ]
}

/// Jewel's context menu (`ruwel::context_menu`): a right-click in the area opens it at the
/// pointer, where the arrows, the pointer, Enter and a click work as in any menu, and its Share
/// submenu opens on hover or Right.
fn context_menus_page(s: &App, cx: &Cx<App>, t: &Theme, body: El) -> El {
    let picked = s.ctx_picked.unwrap_or("nothing yet");
    let area = col().w(320.0).h(160.0).radius(4.0).border(1.0, t.global_colors.borders.normal).padding(12.0).items_start()
        .child(text("Right-click anywhere in this box").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color));
    let open = |s: &mut App, at: (f32, f32)| { s.ctx_at = Some(at); s.ctx_menu = Default::default(); popup::opened(s, "sc_ctx_menu") };
    body
        .child(caption(t, "Near the window's edge it opens on the pointer's other side".into()))
        .child(caption(t, format!("Picked: {picked}")))
        .child(crate::ruwel::context_menu::context_menu_area(cx, s, area, "sc_ctx_area", open))
}

/// Jewel's Got It tooltip (`ruwel::got_it::got_it_tooltip`): each button opens a tooltip below it.
/// The first stays open until its Got It button, its Skip action or Escape on the button closes it;
/// the second has a 3 s timeout, so it shows no button and closes by itself; the third has a rich
/// body, whose parts the checkboxes below pick, as in Jewel's showcase sample (`GotIt.kt`
/// `RichBodyControls`).
fn got_it_page(s: &App, cx: &Cx<App>, t: &Theme, icons: &Icons, scale: f32, body: El) -> El {
    const PARTS: [(&str, &str); 7] = [("sc_got_it_code", "Code"), ("sc_got_it_icon", "Icon"), ("sc_got_it_bold", "Bold"),
        ("sc_got_it_inline_link", "Link"), ("sc_got_it_browser", "Browser link"), ("sc_got_it_image", "Image"),
        ("sc_got_it_image_border", "Image border")];
    let (mut parts, mut image_parts) = (row().gap(16.0), row().gap(16.0));
    for (i, (key, label)) in PARTS.into_iter().enumerate() {
        let toggle: fn(&mut App) = match i {
            0 => |s| s.got_it_rich[0] = !s.got_it_rich[0], 1 => |s| s.got_it_rich[1] = !s.got_it_rich[1],
            2 => |s| s.got_it_rich[2] = !s.got_it_rich[2], 3 => |s| s.got_it_rich[3] = !s.got_it_rich[3],
            4 => |s| s.got_it_rich[4] = !s.got_it_rich[4], 5 => |s| s.got_it_rich[5] = !s.got_it_rich[5],
            _ => |s| s.got_it_rich[6] = !s.got_it_rich[6],
        };
        // The image border means something only with the image, as in Jewel's sample.
        let enabled = i != 6 || s.got_it_rich[5];
        let cb = crate::ruwel::checkbox::checkbox(s, t, icons, scale, key, label, s.got_it_rich[i], enabled, toggle);
        if i < 5 { parts = parts.child(cb) } else { image_parts = image_parts.child(cb) }
    }
    let parts = col().gap(8.0).child(parts).child(image_parts);
    body.child(caption(t, "The balloon's arrow points at the button's bottom centre".into()))
        .child(caption(t, "Escape on a button dismisses its tip; the timed tip closes after 3 s".into()))
        .child(caption(t, format!("Picked: {}", s.got_it_picked.unwrap_or("nothing yet"))))
        .child(row().gap(16.0).child(got_it_tooltip(s, cx, t, icons, scale).0).child(got_it_timed_tooltip(s, cx, t, icons, scale).0))
        .child(row().child(got_it_rich_tooltip(s, cx, t, icons, scale).0))
        .child(caption(t, "The rich tip's body has the parts picked here:".into()))
        .child(parts)
}

/// The Got It page's rich tip and its button: a body of the parts `got_it_rich` picks, with the
/// texts of Jewel's sample, and no buttons, so a press outside or Escape on the button closes it.
fn got_it_rich_tooltip(s: &App, cx: &Cx<App>, t: &Theme, icons: &Icons, scale: f32) -> (El, Option<El>) {
    use crate::ruwel::got_it::{GotItBalloonPosition, GotItBody, GotItContent, GotItTooltip};
    let [code, icon, bold, link, browser, show_image, image_border] = s.got_it_rich;
    let mut b: GotItBody<App> = GotItBody::default().append("This is an example of a rich body text.");
    if code { b = b.append(" You can add small code snippets here, like: ").code("./gradlew is cool").append(".") }
    if icon {
        b = b.append(" You can add any icon you want: ")
            .icon(Some("Info"), |icons: &Icons, hints: &crate::ruwel::icons::IconHints, scale: f32|
                icons.icon_themed("expui/status/info.svg", hints, 13.0, scale).size(13.0, 13.0).role("image").label("Info"))
            .append(".");
    }
    if bold { b = b.append(" You can add bold text: ").bold("This is pretty important because it's bold").append(".") }
    if link { b = b.append(" You can add a link: ").link("sc_got_it_rich_link", "Click this link!", |s| s.got_it_picked = Some("Link")).append(".") }
    if browser {
        b = b.append(" You can add external links too: ")
            .browser_link("sc_got_it_rich_browser", "This opens an external link", |s| s.got_it_picked = Some("Browser link")).append(".");
    }
    let tip = GotItTooltip {
        key: "sc_got_it_rich".into(), anchor_key: "sc_got_it_rich_open".into(), container_key: None,
        content: GotItContent { body_key: "sc_got_it_rich_body".into(), body: b, header: None, icon_or_step: None, link: None,
            primary: None, secondary: None, max_width: None, timeout: None,
            image: s.got_it_image.clone().filter(|_| show_image).map(|i| crate::ruwel::got_it::GotItImage { show_border: image_border, ..i }) },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    };
    let open = crate::ruwel::button::button(s, t, "sc_got_it_rich_open", "Show rich tip", crate::ruwel::button::ButtonKind::Outlined, true,
        |s| s.got_it_rich_open = !s.got_it_rich_open);
    crate::ruwel::got_it::got_it_tooltip(s, cx, t, icons, scale, s.got_it_rich_open, &tip, |s| s.got_it_rich_open = false, open)
}

/// The Got It page's tooltip and its button, as `got_it_tooltip` gives them: the button, and the
/// balloon while the tooltip is open.
fn got_it_tooltip(s: &App, cx: &Cx<App>, t: &Theme, icons: &Icons, scale: f32) -> (El, Option<El>) {
    use crate::ruwel::got_it::{GotItBalloonPosition, GotItTooltip};
    let tip = GotItTooltip {
        key: "sc_got_it".into(), anchor_key: "sc_got_it_open".into(), container_key: None, content: got_it_tip(),
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0,
        on_escape: Some(std::rc::Rc::new(|s: &mut App| s.got_it_picked = Some("Escape"))), on_show: None,
    };
    let open = crate::ruwel::button::button(s, t, "sc_got_it_open", if s.got_it_open { "Hide tip" } else { "Show tip" },
        crate::ruwel::button::ButtonKind::Outlined, true, |s| s.got_it_open = !s.got_it_open);
    crate::ruwel::got_it::got_it_tooltip(s, cx, t, icons, scale, s.got_it_open, &tip, |s| s.got_it_open = false, open)
}

/// The Got It page's timed tooltip and its button: it shows no button and closes after 3 s.
fn got_it_timed_tooltip(s: &App, cx: &Cx<App>, t: &Theme, icons: &Icons, scale: f32) -> (El, Option<El>) {
    use crate::ruwel::got_it::{GotItBalloonPosition, GotItContent, GotItTooltip};
    let tip = GotItTooltip {
        key: "sc_got_it_timed".into(), anchor_key: "sc_got_it_timed_open".into(), container_key: None,
        content: GotItContent { body_key: "sc_got_it_timed_body".into(), body: "This tip closes by itself after 3 seconds.".into(), header: None,
            icon_or_step: None, link: None, primary: None, secondary: None, max_width: None, timeout: Some(GOT_IT_TIMEOUT), image: None },
        position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
    };
    let open = crate::ruwel::button::button(s, t, "sc_got_it_timed_open", "Show timed tip", crate::ruwel::button::ButtonKind::Outlined, true,
        |s: &mut App| s.got_it_timed_open = !s.got_it_timed_open);
    crate::ruwel::got_it::got_it_tooltip(s, cx, t, icons, scale, s.got_it_timed_open, &tip, |s| s.got_it_timed_open = false, open)
}

/// The Got It page's timed tooltip's timeout, in seconds.
const GOT_IT_TIMEOUT: f64 = 3.0;

/// The Got It page's tooltip: the step 01, a header, the body, a link, and the Got It button with
/// a Skip action.
fn got_it_tip() -> crate::ruwel::got_it::GotItContent<App> {
    use crate::ruwel::got_it::{GotItButton, GotItContent, GotItIconOrStep, GotItLink};
    GotItContent {
        body_key: "sc_got_it_body".into(),
        body: crate::ruwel::got_it::GotItBody::default().append("Press ").bold("Tab").append(" to move to the next field, and ").bold("Shift+Tab")
            .append(" to go back."),
        header: Some(("sc_got_it_header".into(), "Keyboard navigation".into())),
        icon_or_step: Some(("sc_got_it_step".into(), GotItIconOrStep::Step(1))),
        link: Some(GotItLink::Regular { key: "sc_got_it_link".into(), label: "Learn more".into(), action: std::rc::Rc::new(|s: &mut App| s.got_it_picked = Some("Learn more")) }),
        primary: Some(GotItButton { key: "sc_got_it_primary".into(), label: "Got It".into(), action: std::rc::Rc::new(|s: &mut App| s.got_it_picked = Some("Got It")) }),
        secondary: Some(GotItButton { key: "sc_got_it_skip".into(), label: "Skip".into(), action: std::rc::Rc::new(|s: &mut App| s.got_it_picked = Some("Skip")) }),
        max_width: None,
        timeout: None,
        image: None,
    }
}

/// The Links page's dropdown link's menu: below the link; a dismissal closes it.
fn sort_props() -> crate::ruwel::menu::MenuProps<App> {
    crate::ruwel::menu::MenuProps {
        key: "lnk_sort_menu".into(), anchor: "lnk_sort".into(), alignment: crate::ruwel::menu_position::HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.sort_menu, state_mut: |s| &mut s.sort_menu,
        on_dismiss: std::rc::Rc::new(|s: &mut App, _, tx| { s.sort_open = false; popup::closed(s, tx) }),
    }
}

/// The Layout page's banner with four link actions, two of them in its More menu.
fn bn_more_links() -> [BannerLink<App>; 4] {
    [BannerLink::new("bn_retry", "Retry", |s: &mut App| s.clicks += 1), BannerLink::new("bn_details", "Details", |s: &mut App| s.clicks += 1),
     BannerLink::new("bn_logs", "Logs", |s: &mut App| s.clicks += 1), BannerLink::new("bn_report", "Report", |s: &mut App| s.clicks += 1)]
}

fn bn_more_props() -> crate::ruwel::menu::MenuProps<App> {
    crate::ruwel::menu::MenuProps {
        key: "bn_more_menu".into(), anchor: "bn_more".into(), alignment: crate::ruwel::menu_position::HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.bn_more_menu, state_mut: |s| &mut s.bn_more_menu,
        on_dismiss: std::rc::Rc::new(|s: &mut App, _, tx| { s.bn_more_open = false; popup::closed(s, tx) }),
    }
}

fn bn_more() -> crate::ruwel::banner::BannerMore<App> {
    crate::ruwel::banner::BannerMore::new("bn_more", |s: &App| s.bn_more_open, |s: &mut App| { s.bn_more_open = true; popup::opened(s, "bn_more_menu") }, bn_more_props())
}

/// The orders the dropdown link offers.
fn sort_entries() -> Vec<crate::ruwel::menu::MenuEntry<App>> {
    use crate::ruwel::menu::{MenuEntry, MenuItem};
    vec![
        MenuEntry::Item(MenuItem::new("lnk_sort_name", "Name", |s: &mut App| s.sort_by = "name")),
        MenuEntry::Item(MenuItem::new("lnk_sort_date", "Date", |s: &mut App| s.sort_by = "date")),
        MenuEntry::Item(MenuItem::new("lnk_sort_size", "Size", |s: &mut App| s.sort_by = "size")),
    ]
}

/// The Split buttons page's section.
const SPLIT_BUTTONS: usize = 23;

/// The Split buttons page's default split button: Run runs, and its chevron opens a menu of ways to.
fn run_button() -> crate::ruwel::split_button::SplitButton<App> {
    use std::rc::Rc;
    crate::ruwel::split_button::SplitButton {
        key: "sc_run".into(), chevron_key: "sc_run_chevron".into(), label: "Run".into(), kind: crate::ruwel::split_button::SplitButtonKind::Default, enabled: true,
        on_click: Rc::new(|s: &mut App| s.ran = Some("Run")), on_chevron: Rc::new(|_: &mut App| {}), open: Rc::new(|s: &App| s.run_open),
        on_open: Rc::new(|s: &mut App| { s.run_open = true; popup::opened(s, "sc_run_menu") }),
    }
}
/// Its outlined twin, which saves.
fn save_button() -> crate::ruwel::split_button::SplitButton<App> {
    use std::rc::Rc;
    let none: crate::ruwel::split_button::SplitAction<App> = Rc::new(|_: &mut App| {});
    crate::ruwel::split_button::SplitButton {
        key: "sc_save".into(), chevron_key: "sc_save_chevron".into(), label: "Save".into(), kind: crate::ruwel::split_button::SplitButtonKind::Outlined, enabled: false,
        on_click: none.clone(), on_chevron: none.clone(), open: Rc::new(|_: &App| false), on_open: none,
    }
}

/// Run's menu: below the button, at least as wide as it; a dismissal closes it.
fn run_props() -> crate::ruwel::menu::MenuProps<App> {
    crate::ruwel::menu::MenuProps {
        key: "sc_run_menu".into(), anchor: "sc_run".into(), alignment: crate::ruwel::menu_position::HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: |s| &s.run_menu, state_mut: |s| &mut s.run_menu,
        on_dismiss: std::rc::Rc::new(|s: &mut App, _, tx| { s.run_open = false; popup::closed(s, tx) }),
    }
}

/// Run's menu entries: two ways to run, a separator, and the configurations.
fn run_entries() -> Vec<crate::ruwel::menu::MenuEntry<App>> {
    use crate::ruwel::menu::{MenuEntry, MenuItem};
    vec![
        MenuEntry::Item(MenuItem::new("sc_run_coverage", "Run with Coverage", |s: &mut App| s.ran = Some("Run with Coverage"))),
        MenuEntry::Item(MenuItem::new("sc_run_profiler", "Run with Profiler", |s: &mut App| s.ran = Some("Run with Profiler"))),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::new("sc_run_configs", "Edit Configurations…", |s: &mut App| s.ran = Some("Edit Configurations"))),
    ]
}

/// Jewel's split buttons (`ruwel::split_button`): a default one whose chevron, or Down, opens its
/// menu, and a disabled outlined one.
fn split_buttons_page(s: &App, cx: &Cx<App>, t: &Theme, body: El) -> El {
    let none;
    let icons = match &s.icons { Some(i) => i, None => { none = Icons::with_sources(std::sync::Arc::new(|| {}), vec![]); &none } };
    let ran = s.ran.unwrap_or("nothing yet");
    let run = crate::ruwel::split_button::split_button(cx, s, t, icons, &run_button(), &run_props(), run_entries());
    let save = crate::ruwel::split_button::split_button(cx, s, t, icons, &save_button(), &run_props(), vec![]);
    // The captions sit above the buttons, so the menu opens over empty space.
    body
        .child(caption(t, "The chevron, or Down, opens the menu".into()))
        .child(caption(t, format!("Ran: {ran}")))
        .child(row().gap(8.0).child(run).child(save))
}

const WEEKDAYS: [(&str, &str); 7] = [("sc_day_0", "Monday"), ("sc_day_1", "Tuesday"), ("sc_day_2", "Wednesday"), ("sc_day_3", "Thursday"),
    ("sc_day_4", "Friday"), ("sc_day_5", "Saturday"), ("sc_day_6", "Sunday")];

/// The Combo boxes page's combo box: the app keeps whether its list is open, and Down and Up move
/// the chosen day while it is.
const COMBO: ComboBoxProps<App> = ComboBoxProps::new("sc_combo", "sc_combo_popup", true, |s| s.combo_open, |s, o| s.combo_open = o, |s| s.combo_choice = (s.combo_choice + 1).min(WEEKDAYS.len() - 1), |s| s.combo_choice = s.combo_choice.saturating_sub(1));

/// Jewel's base combo box (`ruwel::combo_box`) with a list of weekdays in a native popup that
/// isn't focusable, as Jewel's: the field keeps the focus and the keys while the list is open.
fn combo_boxes_page(s: &App, t: &Theme, scale: f32, body: El) -> El {
    body
        .child(caption(t, "Space or a click opens it; Down and Up choose; Escape closes it".into()).wrap())
        .child(caption(t, "The second is a list combo box: Down, Up, Home and End choose, Enter closes it".into()).wrap())
        .child(caption(t, "The third has a list of a day's hours, at most 120 points high, which scrolls".into()).wrap())
        .child(row().gap(16.0)
            .child(combo_box(s, t, s.icons.as_ref(), scale, COMBO, WEEKDAYS[s.combo_choice].1).w(160.0))
            .child(list_combo_box(s, t, s.icons.as_ref(), scale, FRUIT).w(160.0))
            .child(combo_box(s, t, s.icons.as_ref(), scale, HOUR, &hour_label(s.hour)).w(100.0)))
}

/// The Combo boxes page's third combo box, whose popup is at most 120 points high.
const HOUR: ComboBoxProps<App> = {
    let props: ComboBoxProps<App> = ComboBoxProps::new("sc_hour", "sc_hour_popup", true, |s| s.hour_open, |s, o| s.hour_open = o, |s| s.hour = (s.hour + 1).min(23), |s| s.hour = s.hour.saturating_sub(1));
    props.with_max_popup_height(120.0)
};

fn hour_label(hour: usize) -> String { format!("{hour:02}:00") }

/// The hours of a day, as [`weekday_rows`].
fn hour_rows(s: &App, t: &Theme) -> El {
    col().pt(8.0).pb(8.0).w_full().children((0..24).map(|i| {
        let mut r = row().key(format!("sc_hour_{i}")).label(hour_label(i)).w_full().h(24.0).pl(8.0).pr(8.0).center_y()
            .child(text(hour_label(i)).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
            .on_press(move |s: &mut App, tx: &mut rune::Tx| { tx.instant(); s.hour = i; s.hour_open = false });
        if let Some(bg) = t.simple_list_item.colors.background_for(i == s.hour, true) { r = r.fill(bg) }
        r
    }))
}

/// The Combo boxes page's list combo box (`ruwel::list_combo_box`), with a list of fruit.
const FRUIT: ListComboBoxProps<App> = ListComboBoxProps::new("sc_fruit", "sc_fruit_popup", true, &["Apple", "Banana", "Cherry", "Grape", "Lemon", "Mango", "Orange", "Peach"], |s| &s.fruit, |s| &mut s.fruit);

/// The weekdays, the chosen one in Jewel's list selection colour. A press on one chooses it and
/// closes the list.
fn weekday_rows(s: &App, t: &Theme) -> El {
    col().pt(8.0).pb(8.0).w_full().children(WEEKDAYS.iter().enumerate().map(|(i, &(key, label))| {
        let mut r = row().key(key).label(label).w_full().h(24.0).pl(8.0).pr(8.0).center_y()
            .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
            .on_press(move |s: &mut App, tx: &mut rune::Tx| { tx.instant(); s.combo_choice = i; s.combo_open = false });
        if let Some(bg) = t.simple_list_item.colors.background_for(i == s.combo_choice, true) { r = r.fill(bg) }
        r
    }))
}

/// The labels and keys of the showcase's tabs: eight that close, and three editor tabs.
const SHOWCASE_TABS: [(&str, &str, &str); 8] = [
    ("sc_tab_1", "sc_tab_1_x", "Overview"), ("sc_tab_2", "sc_tab_2_x", "Changes"), ("sc_tab_3", "sc_tab_3_x", "Files"),
    ("sc_tab_4", "sc_tab_4_x", "Checks"), ("sc_tab_5", "sc_tab_5_x", "Reviews"), ("sc_tab_6", "sc_tab_6_x", "History"),
    ("sc_tab_7", "sc_tab_7_x", "Settings"), ("sc_tab_8", "sc_tab_8_x", "Help"),
];

/// A default tab strip whose tabs close, and an editor tab strip.
fn tab_strips(s: &App, cx: &Cx<App>, t: &Theme, scale: f32) -> El {
    let Some(icons) = s.icons.as_ref() else { return el() };
    let bar = t.scrollbar.system_tab_strip_style(cx);
    let tabs: Vec<TabItem> = s.open_tabs.iter().map(|&i| {
        let (key, close_key, label) = SHOWCASE_TABS[i];
        TabItem { key: key.into(), close_key: close_key.into(), label: label.into(), icon: None, closable: true }
    }).collect();
    use crate::ruwel::icons::AllIconsKeys::FileTypes;
    let files = [TabItem { key: crate::ruwel::UiKey::lit("sc_file_1"), close_key: crate::ruwel::UiKey::lit("sc_file_1_x"), label: std::borrow::Cow::Borrowed("main.rs"), icon: Some(FileTypes::Any_type), closable: true },
                 TabItem { key: crate::ruwel::UiKey::lit("sc_file_2"), close_key: crate::ruwel::UiKey::lit("sc_file_2_x"), label: std::borrow::Cow::Borrowed("theme.json"), icon: Some(FileTypes::Json), closable: true },
                 TabItem { key: crate::ruwel::UiKey::lit("sc_file_3"), close_key: crate::ruwel::UiKey::lit("sc_file_3_x"), label: std::borrow::Cow::Borrowed("README.txt"), icon: Some(FileTypes::Text), closable: false }];
    let close = |s: &mut App, i: usize| {
        if i >= s.open_tabs.len() { return }
        s.open_tabs.remove(i);
        s.tab[0] = selected_after_close(s.tab[0], i, s.open_tabs.len());
    };
    col().gap(8.0)
        .child(tab_strip(s, cx, t, icons, scale, TabStripKeys { strip: crate::ruwel::UiKey::lit("sc_tabs"), area: crate::ruwel::UiKey::lit("sc_tabs_area"), content: crate::ruwel::UiKey::lit("sc_tabs_row"), scrollbar: crate::ruwel::UiKey::lit("sc_tabs_bar") },
            TabKind::Default, &t.tab.default, &bar, &tabs, s.tab[0], TabActions::new(|s: &mut App, i| s.tab[0] = i, close)).w(344.0))
        .child(caption(t, "A tab strip (TabStrip): click a tab, or Tab to it and use the arrows; × closes".into()))
        .child(tab_strip(s, cx, t, icons, scale, TabStripKeys { strip: crate::ruwel::UiKey::lit("sc_files"), area: crate::ruwel::UiKey::lit("sc_files_area"), content: crate::ruwel::UiKey::lit("sc_files_row"), scrollbar: crate::ruwel::UiKey::lit("sc_files_bar") },
            TabKind::Editor, &t.tab.editor, &bar, &files, s.tab[1], TabActions::new(|s: &mut App, i| s.tab[1] = i, |_: &mut App, _| {})).w(344.0))
        .child(caption(t, "Editor tabs show × when hovered or selected".into()))
}

/// The selected tab's index once tab `closed` is gone, `left` tabs remaining: the same tab when
/// another closes, and the tab that takes its place (or the one before, at the end) when it does.
fn selected_after_close(selected: usize, closed: usize, left: usize) -> usize {
    let at = if closed < selected { selected - 1 } else { selected };
    at.min(left.saturating_sub(1))
}

/// The scenes for `--scene`, the headless snapshots.
type Scene = (&'static str, fn(&mut App));

const SCENES: &[Scene] = &[
    ("buttons", |s| s.section = 0),
    // A headless run never reports window focus, so these scenes set the inactive state
    // themselves. The title bar takes its inactive background in every theme.
    ("buttons-inactive", |s| { s.section = 0; s.ix.window_active = false; s.ix.focused = Some("ok".into()) }),
    ("buttons-inactive-lightheader", |s| { s.section = 0; s.mode = Mode::LightHeader; s.ix.window_active = false; s.ix.focused = Some("ok".into()) }),
    ("buttons-inactive-dark", |s| { s.section = 0; s.mode = Mode::Dark; s.ix.window_active = false; s.ix.focused = Some("ok".into()) }),
    ("checkboxes", |s| s.section = 1), ("radios", |s| s.section = 2),
    ("links", |s| s.section = 3), ("links-dropdown", |s| { s.section = 3; s.sort_open = true; popup::opened(s, "lnk_sort_menu") }),
    ("links-dropdown-dark", |s| { s.section = 3; s.mode = Mode::Dark; s.sort_open = true; popup::opened(s, "lnk_sort_menu") }),
    ("sliders", |s| s.section = 4), ("sliders-dark", |s| { s.section = 4; s.mode = Mode::Dark }),
    ("fields", |s| s.section = TEXT_FIELDS),
    ("buttons-dark", |s| { s.section = 0; s.mode = Mode::Dark }), ("checkboxes-dark", |s| { s.section = 1; s.mode = Mode::Dark }),
    ("radios-dark", |s| { s.section = 2; s.mode = Mode::Dark }), ("links-dark", |s| { s.section = 3; s.mode = Mode::Dark }),
    ("fields-dark", |s| { s.section = TEXT_FIELDS; s.mode = Mode::Dark }),
    ("links-lightheader", |s| { s.section = 3; s.mode = Mode::LightHeader }),
    ("icons", |s| s.section = 6), ("icons-dark", |s| { s.section = 6; s.mode = Mode::Dark }),
    ("patching", |s| s.section = 7), ("patching-dark", |s| { s.section = 7; s.mode = Mode::Dark }),
    ("theme-icons", |s| s.section = 8), ("theme-icons-dark", |s| { s.section = 8; s.mode = Mode::Dark }),
    ("icon-layout", |s| s.section = 9), ("icon-layout-dark", |s| { s.section = 9; s.mode = Mode::Dark }),
    ("icon-paint", |s| s.section = 10), ("icon-paint-dark", |s| { s.section = 10; s.mode = Mode::Dark }),
    ("icon-layers", |s| s.section = 11), ("icon-layers-dark", |s| { s.section = 11; s.mode = Mode::Dark }),
    ("icon-shapes", |s| s.section = 12), ("icon-shapes-dark", |s| { s.section = 12; s.mode = Mode::Dark }),
    ("icon-stroke", |s| s.section = 13), ("icon-stroke-dark", |s| { s.section = 13; s.mode = Mode::Dark }),
    ("icon-keys", |s| s.section = 14), ("icon-keys-dark", |s| { s.section = 14; s.mode = Mode::Dark }),
    ("icon-animation", |s| s.section = 15), ("icon-animation-dark", |s| { s.section = 15; s.mode = Mode::Dark }),
    ("layout", |s| s.section = LAYOUT), ("layout-dark", |s| { s.section = LAYOUT; s.mode = Mode::Dark }),
    ("scrolling", |s| s.section = 17), ("scrolling-dark", |s| { s.section = 17; s.mode = Mode::Dark }),
    ("lists", |s| s.section = 18), ("lists-dark", |s| { s.section = 18; s.mode = Mode::Dark }),
    ("speed-search", |s| s.section = 19), ("speed-search-dark", |s| { s.section = 19; s.mode = Mode::Dark }),
    ("speed-search-list", |s| { s.section = 19; search_list(s, "set") }),
    ("speed-search-list-dark", |s| { s.section = 19; s.mode = Mode::Dark; search_list(s, "set") }),
    ("speed-search-tree", |s| { s.section = 19; search_tree(s, "set") }),
    ("speed-search-tree-dark", |s| { s.section = 19; s.mode = Mode::Dark; search_tree(s, "set") }),
    ("popups", |s| { s.section = POPUPS; s.menu_open = true; popup::opened(s, "sc_popup") }),
    ("popups-dark", |s| { s.section = POPUPS; s.mode = Mode::Dark; s.menu_open = true; popup::opened(s, "sc_popup") }),
    ("combo-boxes", |s| { s.section = COMBO_BOXES; s.combo_choice = 2; s.combo_open = true }),
    ("combo-boxes-dark", |s| { s.section = COMBO_BOXES; s.mode = Mode::Dark; s.combo_choice = 2; s.combo_open = true }),
    ("combo-box-height", |s| { s.section = COMBO_BOXES; s.hour = 2; s.hour_open = true }),
    ("list-combo-boxes", |s| { s.section = COMBO_BOXES; s.fruit = ListComboState { open: true, selected: 3, ..ListComboState::default() } }),
    ("list-combo-boxes-dark", |s| { s.section = COMBO_BOXES; s.mode = Mode::Dark; s.fruit = ListComboState { open: true, selected: 3, ..ListComboState::default() } }),
    ("menus", |s| { s.section = MENUS; s.edit.open = true; s.edit.menu.path = vec!["sc_edit_find".into()]; popup::opened(s, "sc_edit_menu") }),
    ("menus-dark", |s| { s.section = MENUS; s.mode = Mode::Dark; s.edit.open = true; s.edit.menu.path = vec!["sc_edit_find".into()]; popup::opened(s, "sc_edit_menu") }),
    ("window-menu-bar", |s| { s.section = MENUS; s.sample_bar.open = Some(1); popup::opened(s, "sample_bar_1_menu") }),
    ("window-menu-bar-dark", |s| { s.section = MENUS; s.mode = Mode::Dark; s.sample_bar.open = Some(0); s.sample_bar.menu.path = vec!["sample_bar_0_1".into()]; popup::opened(s, "sample_bar_0_menu") }),
    ("context-menus", |s| { s.section = CONTEXT_MENUS; s.ctx_at = Some((301.0, 208.0)); s.ctx_menu.path = vec!["sc_ctx_share".into()]; popup::opened(s, "sc_ctx_menu") }),
    ("context-menus-dark", |s| { s.section = CONTEXT_MENUS; s.mode = Mode::Dark; s.ctx_at = Some((301.0, 208.0)); s.ctx_menu.path = vec!["sc_ctx_share".into()]; popup::opened(s, "sc_ctx_menu") }),
    ("got-it", |s| { s.section = GOT_IT; s.got_it_open = true }),
    ("got-it-dark", |s| { s.section = GOT_IT; s.mode = Mode::Dark; s.got_it_open = true }),
    ("got-it-rich", |s| { s.section = GOT_IT; s.got_it_rich_open = true }),
    ("got-it-rich-dark", |s| { s.section = GOT_IT; s.mode = Mode::Dark; s.got_it_rich_open = true }),
    ("typography", |s| s.section = TYPOGRAPHY), ("typography-dark", |s| { s.section = TYPOGRAPHY; s.mode = Mode::Dark }),
    ("typography-long", |s| { s.section = TYPOGRAPHY; s.typography_long = true }),
    ("dialogs", |s| { s.section = DIALOGS; s.dialog_open = true; crate::ruwel::dialog::opened(s, "sc_dialog") }),
    ("dialogs-dark", |s| { s.section = DIALOGS; s.mode = Mode::Dark; s.dialog_open = true; crate::ruwel::dialog::opened(s, "sc_dialog") }),
    ("dialogs-options-list", |s| { s.section = DIALOGS; s.options_open = true; crate::ruwel::dialog::opened(s, "sc_options"); s.options_list.open = true; s.options_list.selected = 2 }),
    ("dialogs-options-menu", |s| {
        s.section = DIALOGS; s.options_open = true; crate::ruwel::dialog::opened(s, "sc_options");
        s.options_menu.open = true; crate::ruwel::popup::opened(s, "sc_options_menu");
    }),
    ("runtime-list", |s| s.section = RUNTIME_LIST), ("runtime-list-dark", |s| { s.section = RUNTIME_LIST; s.mode = Mode::Dark }), ("skeleton-loading", |s| { s.section = SKELETON; s.skeleton.wait = true }), ("skeleton-loading-dark", |s| { s.section = SKELETON; s.skeleton.wait = true; s.mode = Mode::Dark }),
    ("skeleton-loaded", |s| { s.section = SKELETON; s.skeleton.loading = crate::ruwel::LoadingState::new(false) }), ("animated-section", |s| s.section = ANIMATED_SECTION), ("animated-section-dark", |s| { s.section = ANIMATED_SECTION; s.mode = Mode::Dark }),
    ("text-fields-menu", |s| text_menu_scene(s, Mode::Light)),
    ("text-fields-menu-dark", |s| text_menu_scene(s, Mode::Dark)),
    ("split-buttons", |s| { s.section = SPLIT_BUTTONS; s.run_open = true; popup::opened(s, "sc_run_menu") }),
    ("split-buttons-dark", |s| { s.section = SPLIT_BUTTONS; s.mode = Mode::Dark; s.run_open = true; popup::opened(s, "sc_run_menu") }),
    // An open tooltip on the selected Show as list button, and one on the label.
    ("tooltips", |s| { s.section = TOOLTIPS; s.tips[1] = TooltipState::showing((12.0, 12.0)) }),
    ("tooltips-dark", |s| { s.section = TOOLTIPS; s.mode = Mode::Dark; s.tips[1] = TooltipState::showing((12.0, 12.0)) }),
    ("tooltips-label", |s| { s.section = TOOLTIPS; s.tips[5] = TooltipState::showing((40.0, 8.0)) }),
    ("tooltips-label-dark", |s| { s.section = TOOLTIPS; s.mode = Mode::Dark; s.tips[5] = TooltipState::showing((40.0, 8.0)) }),
    ("media", |s| s.section = MEDIA),
    ("media-dark", |s| { s.section = MEDIA; s.mode = Mode::Dark }),
    ("images", |s| { s.section = IMAGES; s.images.stage(false) }),
    ("markdown", |s| s.section = MARKDOWN), ("markdown-dark", |s| { s.section = MARKDOWN; s.mode = Mode::Dark }),
    ("log-viewer", |s| s.section = LOG_VIEWER), ("log-viewer-dark", |s| { s.section = LOG_VIEWER; s.mode = Mode::Dark }),
    ("about", |s| { s.section = ABOUT; about::open(s, |s| &mut s.about) }), ("about-dark", |s| { s.section = ABOUT; s.mode = Mode::Dark; about::open(s, |s| &mut s.about) }),
    ("actions", |s| s.section = ACTIONS), ("actions-dark", |s| { s.section = ACTIONS; s.mode = Mode::Dark }),
    ("keymap", |s| s.section = KEYMAP), ("keymap-dark", |s| { s.section = KEYMAP; s.mode = Mode::Dark }),
    ("bug-report", |s| { s.section = BUG_REPORT; bug_report::open(s, |s| &mut s.bug_report) }),
    ("bug-report-dark", |s| { s.section = BUG_REPORT; s.mode = Mode::Dark; bug_report::open(s, |s| &mut s.bug_report) }),
    ("background-tasks", |s| s.section = BACKGROUND_TASKS),
    ("background-tasks-dark", |s| { s.section = BACKGROUND_TASKS; s.mode = Mode::Dark }),
    ("registry", |s| { s.section = REGISTRY; s.registry_page = RegistryPage::sample() }),
    ("safe-mode", |s| { s.section = REGISTRY; s.registry_page = RegistryPage::safe_sample() }),
    ("safe-mode-dark", |s| { s.section = REGISTRY; s.registry_page = RegistryPage::safe_sample(); s.mode = Mode::Dark }),
    ("registry-dark", |s| { s.section = REGISTRY; s.registry_page = RegistryPage::sample(); s.mode = Mode::Dark }),
    ("notifications", |s| { s.section = NOTIFICATIONS; s.notifications_page = NotificationsPage::sample(false, |s: &mut App| &mut s.notifications_page) }),
    ("notifications-dark", |s| { s.section = NOTIFICATIONS; s.notifications_page = NotificationsPage::sample(false, |s: &mut App| &mut s.notifications_page); s.mode = Mode::Dark }),
    ("notifications-history", |s| { s.section = NOTIFICATIONS; s.notifications_page = NotificationsPage::sample(true, |s: &mut App| &mut s.notifications_page) }),
    ("notifications-history-dark", |s| { s.section = NOTIFICATIONS; s.notifications_page = NotificationsPage::sample(true, |s: &mut App| &mut s.notifications_page); s.mode = Mode::Dark }),
    ("tracing", |s| { s.section = TRACING; s.tracing_page = TracingPage::sample() }),
    ("tracing-dark", |s| { s.section = TRACING; s.tracing_page = TracingPage::sample(); s.mode = Mode::Dark }),
    ("profiler", |s| { s.section = PROFILER; s.profiler_page = ProfilerPage::sample(false) }),
    ("profiler-dark", |s| { s.section = PROFILER; s.profiler_page = ProfilerPage::sample(false); s.mode = Mode::Dark }),
    ("profiler-frame", |s| { s.section = PROFILER; s.profiler_page = ProfilerPage::sample(true) }),
    ("profiler-frame-dark", |s| { s.section = PROFILER; s.profiler_page = ProfilerPage::sample(true); s.mode = Mode::Dark }),
    ("updates", |s| { s.section = UPDATES; updates::open(s, |s| &mut s.updates_page) }),
    ("updates-dark", |s| { s.section = UPDATES; s.mode = Mode::Dark; updates::open(s, |s| &mut s.updates_page) }),
    ("usage", |s| { s.section = USAGE; s.usage_page = UsagePage::sample() }),
    ("usage-dark", |s| { s.section = USAGE; s.usage_page = UsagePage::sample(); s.mode = Mode::Dark }),
    ("settings", |s| { s.section = SETTINGS; settings::sample(s) }), ("settings-dark", |s| { s.section = SETTINGS; s.mode = Mode::Dark; settings::sample(s) }),
    ("images-loading", |s| { s.section = IMAGES; s.images.stage(true) }),
    ("images-dark", |s| { s.section = IMAGES; s.mode = Mode::Dark; s.images.stage(false) }),
    #[cfg(not(target_arch = "wasm32"))]
    ("images-next-page", |s| { s.section = IMAGES; s.images.show_next_page() }),
    ("image-loading", |s| { s.section = IMAGE_LOADING; s.image_loading.show_sizes() }),
    ("image-loading-transformed", |s| { s.section = IMAGE_LOADING; s.image_loading.pick_transform(3); s.image_loading.show_sizes() }),
    ("image-loading-loading", |s| { s.section = IMAGE_LOADING; s.image_loading.stage(image_loading::Stage::Loading) }),
    ("image-loading-done", |s| { s.section = IMAGE_LOADING; s.image_loading.stage(image_loading::Stage::Done) }),
    ("image-loading-cancelled", |s| { s.section = IMAGE_LOADING; s.image_loading.stage(image_loading::Stage::Cancelled) }),
    ("image-loading-cached", |s| { s.section = IMAGE_LOADING; s.image_loading.stage(image_loading::Stage::Cached) }),
    ("image-loading-merged", |s| { s.section = IMAGE_LOADING; s.image_loading.stage(image_loading::Stage::Merged) }),
    #[cfg(not(target_arch = "wasm32"))]
    ("image-loading-network", |s| { s.section = IMAGE_LOADING; s.image_loading.show_network() }),
    ("image-loading-done-dark", |s| { s.section = IMAGE_LOADING; s.mode = Mode::Dark; s.image_loading.stage(image_loading::Stage::Done) }),
];

/// The Tooltips page's section.
const TOOLTIPS: usize = 24;

/// One control with a tooltip on the Tooltips page: its key, its tooltip's popup and text keys, and
/// the tooltip's text.
struct Tip { area: &'static str, popup: &'static str, text_key: &'static str, text: &'static str }

/// The Tooltips page's controls, in the order of `App::tips`: four icon action buttons, whose
/// tooltips open 16 pt below the pointer, then a button and a label with the theme's placement.
const TIPS: [Tip; 6] = [
    Tip { area: "tt_iab_settings", popup: "tt_iab_settings_tip", text_key: "tt_iab_settings_text", text: "Settings" },
    Tip { area: "tt_siab_list", popup: "tt_siab_list_tip", text_key: "tt_siab_list_text", text: "Show as list" },
    Tip { area: "tt_siab_tree", popup: "tt_siab_tree_tip", text_key: "tt_siab_tree_text", text: "Show as tree" },
    Tip { area: "tt_tiab_pin", popup: "tt_tiab_pin_tip", text_key: "tt_tiab_pin_text", text: "Pin" },
    Tip { area: "tt_button", popup: "tt_button_tip", text_key: "tt_button_text", text: "Opens the project settings" },
    Tip { area: "tt_label", popup: "tt_label_tip", text_key: "tt_label_text",
          text: "A longer tooltip is at most as wide as the window, and wraps there. Its lines are the default text style's \
                 line height apart, and it hides itself after ten seconds while the pointer stays on the label." },
];
/// The first tooltip of `TIPS` that is not an icon action button's.
const FIRST_PLAIN_TIP: usize = 4;

/// The state of each tooltip area, in the order of `TIPS`.
const TIP_STATE: [fn(&mut App) -> &mut TooltipState; TIPS.len()] =
    [|s| &mut s.tips[0], |s| &mut s.tips[1], |s| &mut s.tips[2], |s| &mut s.tips[3], |s| &mut s.tips[4], |s| &mut s.tips[5]];

/// Jewel's `Tooltip` (`ruwel::tooltip`): resting the pointer on a control shows its tooltip after
/// the show delay; leaving it or pressing hides it. The icon action buttons are Jewel's overloads
/// with a `tooltip`, which open it 16 pt below the pointer.
fn tooltips_page(s: &App, t: &Theme, icons: &Icons, scale: f32, body: El) -> El {
    let area = |i: usize, content: El| tooltip_area(&t.tooltip, TIP_STATE[i], content);
    let actions = row().gap(8.0).center_y()
        .child(area(0, icon_action_button(s, t, icons, scale, TIPS[0].area, "Settings", AllIconsKeys::General::Settings, true, |s| s.clicks += 1)))
        .child(area(1, selectable_icon_action_button(s, t, icons, scale, TIPS[1].area, "Show as list", AllIconsKeys::Actions::ListFiles,
            s.action_view == 0, true, |s| s.action_view = 0)))
        .child(area(2, selectable_icon_action_button(s, t, icons, scale, TIPS[2].area, "Show as tree", AllIconsKeys::Actions::ShowAsTree,
            s.action_view == 1, true, |s| s.action_view = 1)))
        .child(area(3, toggleable_icon_action_button(s, t, icons, scale, TIPS[3].area, "Pin", AllIconsKeys::General::Pin, s.action_pinned, true,
            |s| s.action_pinned = !s.action_pinned)))
        .child(caption(t, "Icon action buttons with a tooltip".into()));
    let label = row().key(TIPS[5].area).label("Hover this label").child(caption(t, "Hover this label for a longer tooltip".into()));
    body
        .child(caption(t, "Rest the pointer on a control to show its tooltip. Moving away or pressing hides it.".into()).wrap())
        .child(actions)
        .child(row().gap(8.0).center_y()
            .child(area(4, button(s, t, TIPS[4].area, "Settings", ButtonKind::Outlined, true, |s| s.clicks += 1)))
            .child(caption(t, "A button with a tooltip (Tooltip)".into())))
        .child(row().child(area(5, label)))
}

/// The Tooltips page's open tooltip, at the window root after everything it covers.
fn tooltip_popups(s: &App, cx: &Cx<App>, t: &Theme, mut root: El) -> El {
    let action = icon_action_tooltip_placement();
    let scale = cx.env().scale;
    for (i, tip) in TIPS.iter().enumerate() {
        let placement = if i < FIRST_PLAIN_TIP { &action } else { &t.tooltip.metrics.placement };
        let content = || row().shrink().key(tip.text_key).label(tip.text).child(tooltip_text(t, &t.tooltip, scale, tip.text));
        if let Some(p) = tooltip_popup(s, cx, &t.tooltip, placement, tip.area, tip.popup, &s.tips[i], content) { root = root.child(p) }
    }
    root
}

/// Types `text` into a search, as a user would, and finds its matches among `entries`.
fn type_into<'a>(search: &mut crate::ruwel::speed_search::SpeedSearch, text: &str, entries: impl IntoIterator<Item = Option<&'a str>>) {
    for c in text.chars() { search.key(&rune::KeyEvent { key: rune::Key::Text(c.to_string()), mods: rune::Mods::default() }, false); }
    search.refresh(entries);
}

/// The Speed search page's list with `text` typed into its search and the first match selected,
/// as after typing it into the focused list.
fn search_list(s: &mut App, text: &str) {
    let labels: Vec<String> = s.search_files.items.iter().map(|i| i.label.clone()).collect();
    type_into(&mut s.file_search, text, labels.iter().map(|l| Some(l.as_str())));
    if let Some(&i) = s.file_search.matching_indexes().first() {
        let key = s.search_files.items[i].key.clone();
        s.search_files.selection = crate::ruwel::list_selection::ListSelection::of(&[key.as_str()], Some(i));
    }
}

/// The same for the page's tree, over the rows it shows.
fn search_tree(s: &mut App, text: &str) {
    let rows: Vec<(String, String)> = s.search_tree.rows().iter().map(|r| (r.key.to_string(), r.label.to_string())).collect();
    type_into(&mut s.tree_search, text, rows.iter().map(|(_, l)| Some(l.as_str())));
    if let Some(&i) = s.tree_search.matching_indexes().first() {
        s.search_tree.selection = crate::ruwel::list_selection::ListSelection::of(&[rows[i].0.as_str()], Some(i));
    }
}

/// The showcase's icons: its own bundle in front of the platform's, and a loader for its PPM file.
fn app_icons(waker: rune::Waker) -> Icons {
    Icons::with_app_sources(waker, vec![Box::new(crate::ruwel::icons::Bundle::new(icons::APP_ICONS))]).with_loader(icons::Ppm)
}

/// The poll hook: animated and deferred icons move on the frame clock. A function of its own, so
/// hot reload can patch it in place.
fn poll(s: &mut App, clock: f64, tx: &mut rune::Tx) -> bool {
    let icons = s.icons.as_ref().is_some_and(|i| i.poll(clock, tx));
    // The animated sections step on the frame clock on whichever page they are (#667).
    let (reveal, reveal_next) = s.reveal.poll(clock);
    let (animated, animated_next) = s.animated.poll(clock);
    for at in reveal_next.into_iter().chain(animated_next) { tx.wake_at(at) }
    // They have their own tween, so Rune must not add a spring to each step.
    if reveal || animated { tx.instant() }
    let skeleton = s.skeleton.poll(clock, s.section == SKELETON, tx);
    // On each page, because the crash banner is.
    let icons = s.bug_report.poll(tx, &texts(s.italian).app) || icons || reveal || animated || skeleton;
    s.registry_page.shown();
    // On each page too, because the tasks go on.
    let icons = background_tasks::poll(s, tx, |s| &mut s.tasks_page) || icons;
    // And their time goes on.
    let icons = notifications::poll(s, tx, &texts(s.italian).app, |s| &mut s.notifications_page) || icons;
    // Pause any active Media playback before section-specific early returns so navigating directly
    // from Media to Tooltips or Got It never leaves the player decoding in the background.
    if s.section != MEDIA && let Some(m) = &s.media && m.player.is_playing() {
        m.player.pause();
    }
    // The Tooltips page's tooltips wait and auto-hide on the clock: each poll steps them, and the
    // loop wakes at the next deadline only.
    if s.section == TOOLTIPS {
        let (style, presses) = (&theme(s.mode).tooltip, s.ix.presses);
        let mut changed = false;
        for tip in &mut s.tips {
            let (c, next) = tip.poll(style, clock, presses);
            changed |= c;
            if let Some(at) = next { tx.wake_at(at) }
        }
        return icons || changed;
    }
    // The Got It page's timed tooltip closes on the clock: each poll steps its timeout.
    if s.section == GOT_IT {
        let p = s.got_it_timed.poll(s.got_it_timed_open, Some(GOT_IT_TIMEOUT), clock);
        if let Some(at) = p.wake_at { tx.wake_at(at) }
        if p.timed_out { s.got_it_timed_open = false }
        return icons || p.timed_out;
    }
    // The Image loading page: a worker woke the window after it wrote a slot or the log.
    if s.section == IMAGE_LOADING {
        return s.image_loading.poll() || icons;
    }
    if s.section == IMAGES {
        return s.images.poll() || icons;
    }
    if s.section == MARKDOWN {
        return s.markdown.poll(s.mode == Mode::Dark, clock, tx) || icons;
    }
    if s.section == LOG_VIEWER {
        return s.log_page.poll(tx) || icons;
    }
    if s.section == REGISTRY {
        return s.registry_page.poll(tx, &texts(s.italian).app) || icons;
    }
    if s.section == USAGE {
        return s.usage_page.poll(&theme(s.mode), s.ix.presses, tx) || icons;
    }
    if s.section == TRACING {
        return s.tracing_page.poll(clock, tx) || icons;
    }
    if s.section == PROFILER {
        return s.profiler_page.poll(clock, tx) || icons;
    }
    if s.section == UPDATES {
        return s.updates_page.poll(tx, &texts(s.italian).app) || icons;
    }
    if s.section == ACTIONS {
        return s.actions_page.poll(&theme(s.mode), clock, s.ix.presses, tx) || icons;
    }
    if s.section == KEYMAP {
        return s.actions_page.poll_keymap(&theme(s.mode), clock, s.ix.presses, tx) || icons;
    }
    if s.section == MEDIA {
        let created = if s.media.is_none() {
            if let Some(waker) = s.waker.clone() {
                s.media = Some(media::MediaState::new(waker));
                true
            } else {
                false
            }
        } else {
            false
        };
        let polled = s.media.as_mut().is_some_and(|m| m.poll(tx));
        return icons || created || polled;
    }
    icons
}

/// The Layout page's section.
const LAYOUT: usize = 16;
/// The Media page's section.
const MEDIA: usize = 30;
/// The Image loading page's section.
const IMAGE_LOADING: usize = 31;
/// The Animated section page's section.
const ANIMATED_SECTION: usize = 32;
const SKELETON: usize = 45;
const TRACING: usize = 46;
const PROFILER: usize = 47;
const UPDATES: usize = 48;
/// The Images page's section.
const IMAGES: usize = 33;
/// The Markdown page's section.
const MARKDOWN: usize = 34;
/// The Log viewer page's section.
const LOG_VIEWER: usize = 35;
/// The About page's section.
const ABOUT: usize = 36;
/// The Actions page's section.
const ACTIONS: usize = 37;
/// The Bug report page's section.
const BUG_REPORT: usize = 38;
/// The Background tasks page's section.
const BACKGROUND_TASKS: usize = 39;
/// The Registry page's section.
const REGISTRY: usize = 40;
/// The Notifications page's section.
const NOTIFICATIONS: usize = 41;
/// The Keymap page's section.
const KEYMAP: usize = 42;
/// The Memory and CPU page's section.
const USAGE: usize = 43;
/// The Settings page's section.
const SETTINGS: usize = 44;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(
    inline_js = "export function ruwelLocationHash() { return (typeof location !== 'undefined' && location.hash) ? location.hash.slice(1) : ''; }"
)]
extern "C" {
    #[wasm_bindgen(js_name = ruwelLocationHash)]
    fn location_hash() -> String;
}

#[cfg(target_arch = "wasm32")]
fn apply_url_scene(s: &mut App) {
    let hash = location_hash();
    if let Some((_, set)) = SCENES.iter().find(|(name, _)| *name == hash) {
        set(s);
    }
}

fn showcase_spec() -> AppSpec<App> {
    AppSpec::<App> {
        min_size: Some((720.0, 420.0)),
        scenes: SCENES,
        setup: Some(|s, waker| {
            s.icons = Some(app_icons(waker.clone()));
            s.waker = Some(waker.clone());
            // Each window registers its own waker with the image loader (#645).
            s.image_loading.register(waker.clone());
            s.images.register(waker.clone());
            s.markdown.set_waker(waker.clone());
            s.log_page.set_waker(waker.clone());
            s.updates_page.set_waker(waker.clone());
            s.bug_report.set_waker(waker.clone());
            #[cfg(target_arch = "wasm32")]
            apply_url_scene(s);
            if s.section == MEDIA {
                s.media = Some(media::MediaState::new(waker));
            }
        }),
        poll: Some(poll),
        fonts: crate::ruwel::fonts::JEWEL_FONTS,
        families: crate::ruwel::fonts::FAMILIES,
        ..AppSpec::new("Ruwel showcase", (720.0, 420.0), App::default, view)
    }
}

/// The app goes on after a panic, on any page (#406).
fn recover(app: rune::App<App>) -> rune::App<App> {
    let frame = |s: &App, cx: &Cx<App>, page: &dyn Fn(&Theme) -> El| {
        let t = theme(s.mode).with_texts(texts(s.italian));
        let panel = t.global_colors.panel_background;
        track_window_activation::<App>(col().w_full().h_full().fill(panel)).child(title_bar(s, &t, cx.env().scale, None)).child(page(&t))
    };
    bug_report::recover(app, |s: &App| &s.bug_report, |s: &mut App| &mut s.bug_report, frame, |s: &mut App| &mut s.notifications_page, |s: &App| texts(s.italian).app)
}

pub fn run() {
    // Linux finds the icon of the window by the ID of the package (docs/packaging.md).
    rune::set_app_id("dev.ruwel.showcase");
    bug_report::keep_crashes();
    registry::read_flags();
    // macOS: Jewel's DecoratedWindow look. A transparent title bar with the content under it, the
    // traffic lights inside our 40 dp bar, and only `.window_drag()` regions moving the window.
    let app = crate::ruwel::inspector::attach_with(showcase_spec(), |s| s.mode == Mode::Dark, registry::inspector_window());
    crate::ruwel::menu_bar::connect(&app, |s| &s.menu_bar, |s| &mut s.menu_bar);
    background_tasks::connect(&app, |s| s.tasks_page.tasks());
    let app = bug_report::watch(profiler::frames(tracing::frames(recover(app)))).chrome(Chrome { full_size_content: true, traffic_lights: Some((14.0, 13.0)), drag_regions: true })
        .on_quit(|_, _| registry::ended());
    // In the browser, `run` shows why the app can't start.
    #[cfg(target_arch = "wasm32")]
    app.run();
    // `run` stops a run without a window in a build of the tests (docs/testing-apps.md).
    #[cfg(not(target_arch = "wasm32"))]
    app.try_run().unwrap_or_else(|error| { eprintln!("rune: {error}"); std::process::exit(1) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use rune::{Env, Runtime};

    /// The Buttons page's selectable and toggleable icon buttons draw their icons as Jewel's sample
    /// does: a selected one, and a toggleable one that is on, stroke the icon in the selected
    /// foreground (white) on the selected blue, and the pin reads its `pinSelected` variant.
    #[test]
    fn selected_icon_buttons_stroke_their_icon_in_white() {
        let icons = Icons::new(std::sync::Arc::new(|| {})).blocking();
        let app = App { section: 0, view: 0, pinned: true, action_view: 1, action_pinned: false, icons: Some(icons), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (720.0, 900.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut stroked = rt.state.icons.as_ref().unwrap().stroked();
        stroked.sort();
        let white = [0xFF, 0xFF, 0xFF, 0xFF];
        let mut want = vec![(AllIconsKeys::Actions::ListFiles.new_ui_path().to_string(), white),
                            ("expui/general/pinSelected.svg".to_string(), white),
                            // The selected icon action button, which strokes its own icon.
                            (AllIconsKeys::Actions::ShowAsTree.new_ui_path().to_string(), white)];
        want.sort();
        assert_eq!(stroked, want);
    }

    /// The Text fields page: the filter field's key preview takes Escape, which clears the field,
    /// while it holds text, and leaves every other key to the field.
    #[test]
    fn escape_clears_the_text_fields_pages_filter() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: TEXT_FIELDS, filter: TextEdit::new("menu"), ..App::default() }, view, (720.0, 900.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let key = |rt: &mut Runtime<App>, k: Key| { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); };
        settle(&mut rt);
        let (x, y) = rt.find("tf_filter").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        key(&mut rt, Key::End);
        key(&mut rt, Key::Backspace);
        assert_eq!(rt.state.filter.text, "men");
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.filter.text, "");
        // The field keeps the focus.
        key(&mut rt, Key::Text("a".into()));
        assert_eq!(rt.state.filter.text, "a");
    }

    /// The Popups page: the button opens the popup, a press on an item picks it and leaves the
    /// popup open, as Jewel's `PopupContainer` does, and Escape closes it and gives the focus back
    /// to the button.
    #[test]
    fn the_popups_page_opens_picks_and_closes_its_popup() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: POPUPS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let click = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
        };
        settle(&mut rt);
        assert!(rt.find("sc_popup_copy").is_none());
        click(&mut rt, "sc_popup_open");
        assert!(rt.state.menu_open);
        click(&mut rt, "sc_popup_copy");
        assert_eq!((rt.state.picked, rt.state.menu_open), (Some("Copy"), true));
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() }); settle(&mut rt);
        assert!(!rt.state.menu_open);
        assert!(rt.find("sc_popup_copy").is_none());
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_popup_open"));
    }

    /// A menu in the Popups page's second window picks for both windows, and a second click opens no other window.
    #[test]
    fn the_second_window_of_the_popups_page_has_a_menu_for_the_same_state() {
        let mut rt = crate::ruwel::fonts::app(AppSpec::new("showcase", (720.0, 420.0), || App { section: POPUPS, ..App::default() }, view)).headless_runtime((720.0, 420.0), Env::default());
        fn settle(rt: &mut Runtime<App>) { for _ in 0..12 { rt.frame(1.0 / 60.0); rt.with_window("second", |w| w.frame(1.0 / 60.0)); } }
        fn click(rt: &mut Runtime<App>, key: &str) {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        }
        settle(&mut rt);
        for _ in 0..2 { click(&mut rt, "sc_second_open"); settle(&mut rt); }
        rt.with_window("second", |w| click(w, "sc_second_menu")).expect("the second window");
        settle(&mut rt);
        assert!(rt.state.second_menu.open);
        for key in [rune::Key::Down, rune::Key::Enter] {
            let key = rune::KeyEvent { key, mods: Default::default() };
            rt.with_window("second", |w| { w.key(key.clone()); w.key_up(key); });
            settle(&mut rt);
        }
        let picked = |rt: &Runtime<App>| rt.elements().into_iter().filter_map(|e| e.text).find(|text| text.starts_with("Picked: "));
        assert_eq!((rt.state.second_menu.open, picked(&rt).as_deref()), (false, Some("Picked: Cut")));
        assert_eq!(rt.with_window("second", |w| picked(w)).flatten().as_deref(), Some("Picked: Cut"));
    }

    /// On a native host, a click on the button of an open popup or menu closes it and does not
    /// open it again, as Jewel's `open = !open` does: the press is outside the popup, so it closes
    /// it after the click, and the button leaves the popup's pending dismissal alone.
    #[test]
    fn a_click_on_the_opener_of_an_open_popup_closes_it() {
        for (section, opener, open) in [(POPUPS, "sc_popup_open", (|s: &App| s.menu_open) as fn(&App) -> bool),
                                        (MENUS, "sc_edit_open", |s: &App| s.edit.open)] {
            let mut rt = crate::ruwel::fonts::runtime(App { section, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
            let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
            settle(&mut rt);
            let (x, y) = rt.find(opener).unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            assert!(open(&rt.state), "{opener} opens it");
            rt.popup_turn();
            // The native host's order: the press outside every popup first, then the window's press.
            assert!(!rt.popup_outside_press(), "the press reaches the window");
            rt.deliver_popup_events();
            rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            assert!(!open(&rt.state), "{opener}: closed, not closed and opened again");
        }
    }

    /// The Checkboxes page's animated section (#443, #667): the checkbox that opens it draws its
    /// checked look in the first frame, and the section grows in and fades over the frames after,
    /// stepped by the window's poll.
    #[test]
    fn the_checkbox_page_animates_the_section_its_checkbox_opens() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: 1, ..App::default() }, view, (720.0, 900.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        let find = |rt: &Runtime<App>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k));
        let (x, y) = rt.find("cb_reveal").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.reveal.is_open());
        let checked_now: Vec<_> = rt.elements().into_iter().filter(|e| { let root = find(&rt, "cb_reveal").unwrap().path; e.path.strip_prefix(&root).is_some_and(|r| r.is_empty() || r.starts_with('/')) }).map(|e| (e.fill, e.rect, e.opacity)).collect();
        let (section, content) = (find(&rt, "cb_reveal_section").unwrap(), find(&rt, "cb_reveal_content").unwrap());
        assert!(section.rect[3] < content.rect[3] && content.opacity < 1.0, "the section grows in and fades: {section:?} {content:?}");
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        let checked_later: Vec<_> = rt.elements().into_iter().filter(|e| { let root = find(&rt, "cb_reveal").unwrap().path; e.path.strip_prefix(&root).is_some_and(|r| r.is_empty() || r.starts_with('/')) }).map(|e| (e.fill, e.rect, e.opacity)).collect();
        assert_eq!(checked_now, checked_later, "the checkbox drew its end state in the first frame");
        let (section, content) = (find(&rt, "cb_reveal_section").unwrap(), find(&rt, "cb_reveal_content").unwrap());
        assert_eq!((section.rect[3], content.opacity), (content.rect[3], 1.0), "open: as tall as its content, and opaque");
    }

    /// The Log viewer page (#393): each button's record shows, also one from another thread.
    #[test]
    fn the_buttons_of_the_log_viewer_page_log() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: LOG_VIEWER, ..App::default() }, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let shown = |rt: &Runtime<App>, start: &str| rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with(start)));
        assert!(shown(&rt, "Could not save"));
        let mut press = |key: &str, record: &str| {
            assert!(!shown(&rt, record), "{key}");
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            let start = std::time::Instant::now();
            while !shown(&rt, record) {
                assert!(start.elapsed().as_secs() < 10, "{key}: no {record:?}");
                rt.frame(1.0 / 60.0);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        for (key, record) in [("lv_error", "A record from the button ERROR"), ("lv_warn", "A record from the button WARN"), ("lv_info", "A record from the button INFO"),
                              ("lv_debug", "A record from the button DEBUG"), ("lv_trace", "A record from the button TRACE"), ("lv_fast", "Step ")] { press(key, record) }
    }

    /// The Updates page (#414): a check on its own shows the banner, and one that the user asks for opens the dialog. The page's
    /// server has all three answers.
    #[test]
    fn the_updates_page_asks_its_server() {
        let icons = app_icons(std::sync::Arc::new(|| {})).blocking();
        let mut rt = crate::ruwel::fonts::runtime(App { section: UPDATES, icons: Some(icons), ..App::default() }, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        let wait = |rt: &mut Runtime<App>, text: &str| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|shown| shown.contains(text))) {
                assert!(std::time::Instant::now() < end, "{text}");
                std::thread::sleep(std::time::Duration::from_millis(10));
                rt.frame(1.0 / 60.0);
            }
            for _ in 0..30 { rt.frame(1.0 / 60.0); }
        };
        settle(&mut rt);
        rt.click("up_quiet");
        wait(&mut rt, "Version 0.2.0 is available.");
        assert!(rt.find("updates.banner").is_some() && rt.find("updates.download").is_none());
        for (answer, text) in [("up_new", "The first version, for all who missed it:"), ("up_none", "is the newest version."), ("up_forged", "the signature of the list of versions is wrong.")] {
            rt.click(answer);
            settle(&mut rt);
            rt.click("up_check");
            wait(&mut rt, text);
            rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
            settle(&mut rt);
            assert!(rt.find("updates").is_none());
        }
        // The installation that only looks like one, with each of its ends.
        rt.click("up_new");
        for (end, texts) in [("up_offline", &["can't be updated to 0.2.0: the server gave no answer."][..]), ("up_crash", &["0.2.0 is ready.", "The update to 0.2.0 did not work."])] {
            rt.click(end);
            settle(&mut rt);
            rt.click("up_check");
            wait(&mut rt, "Ruwel showcase 0.2.0 is available.");
            rt.click("updates.install");
            wait(&mut rt, "Downloading Ruwel showcase 0.2.0…");
            wait(&mut rt, texts[0]);
            if let Some(after) = texts.get(1) {
                rt.click("updates.restart");
                wait(&mut rt, after);
            } else {
                rt.click("updates.close");
                settle(&mut rt);
            }
        }
    }

    /// The About page (#394): the button opens the dialog, and Escape gives the focus back to it.
    #[test]
    fn the_about_page_opens_its_dialog() {
        let icons = app_icons(std::sync::Arc::new(|| {})).blocking();
        let mut rt = crate::ruwel::fonts::runtime(App { section: ABOUT, icons: Some(icons), ..App::default() }, view, (900.0, 700.0), Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("ab_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with("Ruwel: ") && text.contains("\nOS: "))));
        rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert!(rt.find("about").is_none());
        assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some("ab_open"));
    }

    /// The Actions page (#894): the binding of the left pane decides what a shortcut and a menu run, and a changed
    /// shortcut shows and works at once.
    #[test]
    fn the_actions_page_runs_what_its_menus_show() {
        use rune::{Key, KeyEvent, Mods, PointerButton};
        type Rt = Runtime<App>;
        fn settle(rt: &mut Rt) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }
        fn click(rt: &mut Rt, key: &str, button: PointerButton) {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.button_down(x, y, button); rt.button_up(x, y, button); settle(rt);
        }
        fn press(rt: &mut Rt, key: Key) { rt.key(KeyEvent { key: key.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key, mods: Mods::default() }); settle(rt); }
        fn shown(rt: &Rt, text: &str) -> bool { rt.elements().iter().any(|e| e.text.as_deref() == Some(text)) }
        let mut rt = crate::ruwel::fonts::runtime(App { section: ACTIONS, ..App::default() }, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        settle(&mut rt);
        for (binding, ran, disabled) in [("ac_enabled", "Ran: Duplicate, in the left pane", false), ("ac_disabled", "Ran: Duplicate, in the page", false), ("ac_blocking", "Ran: Rename left.txt, in the page", true)] {
            click(&mut rt, binding, PointerButton::Primary);
            click(&mut rt, "ac_left", PointerButton::Primary);
            press(&mut rt, Key::Function(9));
            press(&mut rt, Key::Function(7));
            assert!(shown(&rt, ran), "{binding}, with the shortcut");
            press(&mut rt, Key::Function(9));
            click(&mut rt, "ac_left", PointerButton::Secondary);
            assert_eq!(rt.elements().into_iter().find(|e| e.key.as_deref() == Some("ac_item.duplicate")).expect("the item").disabled, disabled, "{binding}");
            click(&mut rt, "ac_item.duplicate", PointerButton::Primary);
            assert!(shown(&rt, ran), "{binding}, with the menu");
            press(&mut rt, Key::Escape);
        }
        click(&mut rt, "ac_enabled", PointerButton::Primary);
        click(&mut rt, "ac_left", PointerButton::Primary);
        click(&mut rt, "ac_toolbar.duplicate", PointerButton::Primary);
        assert!(shown(&rt, "Ran: Duplicate, in the left pane"), "with the button");
        click(&mut rt, "ac_toolbar.find", PointerButton::Primary);
        for c in "comm".chars() { press(&mut rt, Key::Text(c.to_string())); }
        press(&mut rt, Key::Enter);
        assert!(shown(&rt, "Ran: Comment, in the left pane"), "with the palette");
        click(&mut rt, "ac_right", PointerButton::Primary);
        press(&mut rt, Key::Function(9));
        assert!(shown(&rt, "Ran: the claim of the right pane"));
        for _ in 0..2 { press(&mut rt, Key::Function(8)); }
        assert!(shown(&rt, "Ran: Comment, in the right pane"));
        // The Keymap page changes the shortcuts of this one.
        rt.update(|s, _| s.section = KEYMAP);
        settle(&mut rt);
        for key in ["keymap_page.row.duplicate", "keymap_page.remove.0", "keymap_page.record"] { click(&mut rt, key, PointerButton::Primary); }
        press(&mut rt, Key::Function(6));
        click(&mut rt, "keymap_page.add", PointerButton::Primary);
        assert!(shown(&rt, "hide f7 -> duplicate\nadd f6 -> duplicate\n"), "what an app saves");
        rt.update(|s, _| s.section = ACTIONS);
        settle(&mut rt);
        click(&mut rt, "ac_right", PointerButton::Primary);
        press(&mut rt, Key::Function(6));
        assert!(shown(&rt, "Ran: Duplicate, in the right pane"));
        click(&mut rt, "ac_bar_0", PointerButton::Primary);
        assert!(shown(&rt, "F6") && !shown(&rt, "F7"));
    }

    /// The Bug report page: the app goes on after an error, and shows another page while it can't (#406).
    #[test]
    fn the_app_goes_on_after_an_error() {
        let mut rt = recover(crate::ruwel::fonts::app(showcase_spec())).headless_runtime((900.0, 700.0), Env::new(false, 2.0));
        rt.state.section = BUG_REPORT;
        let click = |rt: &mut Runtime<App>, key: &str| {
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
        };
        let says = |rt: &Runtime<App>, words: &str| rt.elements().iter().any(|e| e.text.as_deref() == Some(words));
        rt.invalidate();
        click(&mut rt, "br_error");
        assert!(says(&rt, "Something went wrong") && rt.find("br_error").is_some());
        rt.frame(6.0);
        click(&mut rt, "br_break");
        assert!(says(&rt, "Something keeps going wrong in Ruwel showcase") && rt.find("br_error").is_none() && rt.find("title_bar").is_some());
        click(&mut rt, "error_page.reload");
        assert!(rt.find("br_error").is_some());
        rt.state.italian = true;
        rt.frame(6.0);
        click(&mut rt, "br_break");
        assert!(says(&rt, "Qualcosa continua ad andare storto in Ruwel showcase"), "the page has the texts of the app too");
    }

    /// The Bug report page (#403): the dialog collects the data of the page's app, shows it, and saves that in a zip.
    #[test]
    fn the_bug_report_page_collects_shows_and_saves() {
        let icons = app_icons(std::sync::Arc::new(|| {})).blocking();
        let mut rt = crate::ruwel::fonts::runtime(App { section: BUG_REPORT, icons: Some(icons), ..App::default() }, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        let click = |rt: &mut Runtime<App>, key: &str| {
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
        };
        let wait = |rt: &mut Runtime<App>, start: &str| {
            let started = std::time::Instant::now();
            while !rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with(start))) {
                assert!(started.elapsed().as_secs() < 10, "no {start:?}");
                rt.frame(1.0 / 60.0);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        click(&mut rt, "br_open");
        rt.paste("It stops.");
        click(&mut rt, "bug_report.next");
        for file in ["report.txt", "description.txt", "system.txt", "settings.toml", "recent.log"] { wait(&mut rt, file) }
        click(&mut rt, "bug_report.save");
        let to = std::env::temp_dir().join(format!("ruwel-showcase-report-{}.zip", std::process::id()));
        rt.resolve_file_dialog(Some(to.clone())).unwrap();
        wait(&mut rt, "The report is saved in");
        assert!(std::fs::metadata(&to).unwrap().len() > 100);
        std::fs::remove_file(to).unwrap();
        click(&mut rt, "bug_report.cancel");
        assert!(rt.find("bug_report").is_none());
        // A window without a screen gives no picture, so this only asks for one.
        click(&mut rt, "br_open");
        click(&mut rt, "bug_report.screenshot");
        assert!(rt.core().has_pending_frame_captures());
    }

    /// The page's server (#960) gives each outcome in turn, and the banner is on each page.
    #[test]
    fn the_bug_report_page_sends_to_its_server() {
        let folder = std::env::temp_dir().join(format!("ruwel-showcase-outbox-{}", std::process::id()));
        let icons = app_icons(std::sync::Arc::new(|| {})).blocking();
        let mut app = App { section: BUG_REPORT, icons: Some(icons), ..App::default() };
        app.bug_report.sends(folder.clone(), std::sync::Arc::new(|| {}));
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        let click = |rt: &mut Runtime<App>, key: &str| {
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
        };
        let wait = |rt: &mut Runtime<App>, what: &str| {
            let started = std::time::Instant::now();
            while !rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.contains(what))) {
                assert!(started.elapsed().as_secs() < 20, "no {what:?}");
                rt.frame(1.0 / 60.0);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        for (answer, says) in [("br_keep", "Its reference is SHOWCASE-"), ("br_refuse", "refused the upload, with status 403"), ("br_busy", "The app will try again by itself.")] {
            click(&mut rt, answer);
            click(&mut rt, "br_open");
            rt.paste("It stops.");
            click(&mut rt, "bug_report.next");
            wait(&mut rt, "description.txt");
            click(&mut rt, "bug_report.send");
            wait(&mut rt, says);
            click(&mut rt, "bug_report.cancel");
            if answer == "br_refuse" { click(&mut rt, "bug_report.discard") }
            assert!(rt.find("bug_report").is_none());
        }
        // The last one waits. The server refuses it later, when the user is on another page.
        click(&mut rt, "br_refuse");
        rt.update(|s, _| s.section = 0);
        wait(&mut rt, "A bug report could not be sent.");
        click(&mut rt, "bug_report.unsent.delete");
        assert!(rt.find("bug_report.unsent").is_none());
        drop(rt);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The Background tasks page (#396): each button starts work that ends in its own way, and the popup cancels it.
    #[test]
    fn the_background_tasks_page_shows_each_outcome() {
        use ruwel_test::{TestWindow, Ui, text};
        let app = crate::ruwel::fonts::app(AppSpec { poll: Some(poll), ..AppSpec::new("Test", (900.0, 700.0), || App { section: BACKGROUND_TASKS, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), ..App::default() }, view) });
        background_tasks::connect(&app, |s| s.tasks_page.tasks());
        // The spinner of a task never rests.
        let mut ui = TestWindow::new(900.0, 700.0).scale(2.0).without_lint().open_app(app);
        ui.allow_endless_motion(true);
        let wait = |ui: &mut Ui<App>, shown: &str| {
            let started = std::time::Instant::now();
            while !ui.has(text(shown)) {
                assert!(started.elapsed().as_secs() < 20, "no {shown:?}");
                ui.advance(1.0 / 60.0);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        for (key, last) in [("bt_finish", "Copy files: finished with 40 files"), ("bt_unknown", "Count files: finished with 40 files"),
                            ("bt_fail", "Upload files: failed, because the server closed the connection"), ("bt_panic", "Sort files: panicked with \"The names of two files are the same\"")] {
            let hold = background_tasks::HOLD.lock().unwrap();
            ui.click(key);
            assert!(ui.has("tasks"), "{key}: the indicator");
            drop(hold);
            wait(&mut ui, last);
            assert!(!ui.has("tasks"), "{key}: no indicator");
        }
        let hold = background_tasks::HOLD.lock().unwrap();
        ui.click("bt_finish");
        ui.click("tasks.show");
        ui.click("tasks.popup.cancel.4");
        drop(hold);
        wait(&mut ui, "Copy files: cancelled");
        assert!(!ui.has("tasks.popup"));
    }

    /// The Registry page (#397): the pretend app reads what the user changes there.
    #[test]
    fn the_registry_page_changes_what_the_app_uses() {
        let app = App { section: REGISTRY, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 760.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let used = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("rg_used")).and_then(|e| e.text).unwrap();
        assert_eq!(used(&rt), "The app uses now: lines wrap on, tab 4, font JetBrains Mono, sync on with https://notes.example.com every 30 s, renderer auto, animations on.");
        let (x, y) = rt.find("registry.list.toggle.editor.wrap-lines").expect("the checkbox");
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(used(&rt).starts_with("The app uses now: lines wrap off, tab 4,"), "{}", used(&rt));
    }

    /// Safe mode (#416): the banner is on each page, and the pretend app has its defaults.
    #[test]
    fn in_safe_mode_each_page_has_the_banner() {
        let app = App { section: REGISTRY, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), registry_page: RegistryPage::safe_sample(), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 760.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let used = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("rg_used")).and_then(|e| e.text).unwrap();
        assert!(used.contains("tab 4,"), "{used}");
        for (section, name) in SECTIONS.iter().enumerate() {
            rt.update(|s, _| s.section = section);
            rt.frame(1.0 / 60.0);
            assert!(rt.find("safe_mode.restart").is_some(), "{name}");
        }
    }

    /// The Notifications page (#399): its balloons stay on the other pages.
    #[test]
    fn the_notifications_page_shows_balloons_and_the_history() {
        let app = App { section: NOTIFICATIONS, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let press = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
        };
        let says = |rt: &Runtime<App>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.text).unwrap();
        for key in ["nt_indexed", "nt_conflict", "nt_finished"] { press(&mut rt, key) }
        assert_eq!(says(&rt, "nt_history"), "In the history: 3. Not read: 3.");
        assert!(rt.find("notifications.0").is_none() && rt.find("notifications.2").is_some());
        press(&mut rt, "notifications.1.action.0");
        assert_eq!((says(&rt, "nt_last").as_str(), says(&rt, "nt_history").as_str()), ("Keep Mine ran, and closed the balloon.", "In the history: 3. Not read: 2."));
        // The bell closes the panel, and that reads all.
        assert!(rt.find("notification_history.2").is_some());
        press(&mut rt, "notification_history.button");
        assert!(rt.find("notification_history.2").is_none());
        assert_eq!(says(&rt, "nt_history"), "In the history: 3. Not read: 0.");
        rt.update(|s, _| s.section = 0);
        // The other balloon moved under the pointer.
        rt.pointer_move(10.0, 100.0);
        rt.frame(0.0);
        assert!(rt.find("notifications.2").is_some());
        rt.frame(20.0);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert!(rt.find("notifications.2").is_none());
    }

    /// The Memory and CPU page (#400), with the numbers of this process.
    #[test]
    fn the_usage_page_says_what_the_showcase_uses() {
        let app = App { section: USAGE, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 760.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..150 { rt.frame(1.0 / 60.0); }
        let shown = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("usage")).and_then(|e| e.text).unwrap();
        let (memory, cpu) = shown.split_once(" MB · ").unwrap_or_else(|| panic!("{shown}"));
        assert!(memory.parse::<u32>().unwrap() > 10 && cpu.ends_with('%'), "{shown}");
    }

    /// The Settings page (#411): the pretend app uses a change only after OK, also on the page with state of its own.
    #[test]
    fn the_settings_page_changes_what_the_app_uses() {
        let app = App { section: SETTINGS, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 760.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let press = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
        };
        let used = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("st_used")).and_then(|e| e.text).unwrap();
        press(&mut rt, "st_find");
        press(&mut rt, "settings.option.editor.tabs.spaces");
        press(&mut rt, "settings.search.clear");
        press(&mut rt, "settings.tree.signature");
        press(&mut rt, "st_signature");
        rt.paste("Hi! ");
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert!(used(&rt).contains("tab 4 as a tab") && used(&rt).ends_with("signature \"Sent from Notes\"."), "{}", used(&rt));
        press(&mut rt, "settings.ok");
        assert!(rt.find("settings").is_none());
        assert!(used(&rt).contains("tab 4 as spaces") && used(&rt).contains("Hi!"), "{}", used(&rt));
    }

    /// The banner of a crash (#404) is on each page, and opens the dialog there.
    #[test]
    fn a_crash_is_offered_on_each_page() {
        use ruwel_app_core::crash::{Config, Crashes};
        let dir = std::env::temp_dir().join(format!("ruwel-showcase-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("crash-2026-12-27T08-15-02.123Z-1-0.txt"), "Message:\nit broke\n").unwrap();
        let before = std::panic::take_hook();
        let crashes = Crashes::install(Config::new(&dir, "Ruwel showcase"));
        std::panic::set_hook(before);
        let app = App { section: 0, icons: Some(app_icons(std::sync::Arc::new(|| {})).blocking()), bug_report: BugReportPage::with_crashes(&crashes), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (900.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        assert!(crashes.found().is_empty(), "the poll of each page notes that the user saw it");
        let (x, y) = rt.find("bug_report.crash.open").expect("the banner");
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        for (section, name) in SECTIONS.iter().enumerate() {
            rt.update(|s, _| s.section = section);
            rt.frame(1.0 / 60.0);
            assert!(rt.find("bug_report.next").is_some(), "the dialog is open on the {name} page");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Runtime list page (#527): its rows come from a `Vec<Task>` keyed by task id, so a row
    /// added above or removed above a hovered or focused control leaves the hover with what is now
    /// under the pointer and the focus with the same task, and the keyboard still acts on that task.
    #[test]
    fn runtime_list_hover_and_focus_follow_their_rows() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: RUNTIME_LIST, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let hovered = |rt: &Runtime<App>| rt.state.ix.hovered.as_ref().map(|k| k.to_string());
        // Rune's own focus, not `Ix::focused`, which only hears of a lost focus at the next event.
        let focused = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        // Rest the pointer on the second row's remove button.
        let (x, y) = rt.find("task2_remove").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(hovered(&rt).as_deref(), Some("task2_remove"));
        // Add a task at the top: the rows move down a row under the still pointer.
        let (ax, ay) = rt.find("task_add").unwrap();
        rt.pointer_move(ax, ay); rt.pointer_down(ax, ay); rt.pointer_up(ax, ay); settle(&mut rt);
        assert_eq!(rt.state.tasks.iter().map(|t| t.id).collect::<Vec<_>>(), [4, 1, 2, 3]);
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(hovered(&rt).as_deref(), Some("task1_remove"), "the hover is on the row now under the pointer");
        let (_, y2) = rt.find("task2_remove").unwrap();
        assert!(y2 > y, "task 2's row moved down");
        // Focus task 3's checkbox with a press, then add and remove rows above it.
        let (cx, cy) = rt.find("task3_done").unwrap();
        rt.pointer_move(cx, cy); rt.pointer_down(cx, cy); rt.pointer_up(cx, cy); settle(&mut rt);
        assert_eq!((focused(&rt).as_deref(), rt.state.tasks[3].done), (Some("task3_done"), true));
        rt.state.tasks.insert(0, Task { id: 9, name: "Inserted".into(), done: false });
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some("task3_done"), "insert above keeps the focus on task 3");
        rt.state.tasks.retain(|t| t.id != 9 && t.id != 4);
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some("task3_done"), "removing rows above keeps the focus on task 3");
        // Space acts on the focused task, not on whichever task took its old place.
        let space = || KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() };
        rt.key(space()); rt.frame(1.0 / 60.0); rt.key_up(space()); settle(&mut rt);
        let done = |rt: &Runtime<App>, id| rt.state.tasks.iter().find(|t| t.id == id).unwrap().done;
        assert_eq!((done(&rt, 1), done(&rt, 2), done(&rt, 3)), (true, false, false));
    }

    /// The Tooltips page, with the showcase's poll: resting on an icon action button shows its
    /// tooltip once the show delay is over, below the pointer, and leaving the button hides it.
    #[test]
    fn the_tooltips_page_shows_and_hides_its_tooltips() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: TOOLTIPS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        // Each frame is a sixtieth of a second on the runtime's clock, which the poll steps on.
        let wait = |rt: &mut Runtime<App>, secs: f64| for _ in 0..(secs * 60.0).round() as u32 { rt.frame(1.0 / 60.0); };
        wait(&mut rt, 0.1);
        let (x, y) = rt.find("tt_siab_list").unwrap();
        rt.pointer_move(x, y);
        wait(&mut rt, 0.3);
        assert!(rt.find("tt_siab_list_text").is_none(), "no tooltip before the show delay");
        wait(&mut rt, 0.4);
        assert!(rt.find("tt_siab_list_text").is_some(), "the tooltip shows after the show delay");
        let (_, tip_y) = rt.find("tt_siab_list_tip").unwrap();
        assert!(tip_y > y, "the icon action button's tooltip opens below the pointer");
        let (x2, y2) = rt.find("tt_button").unwrap();
        rt.pointer_move(x2, y2 + 60.0);
        wait(&mut rt, 0.1);
        assert!(rt.find("tt_siab_list_text").is_none(), "leaving the button hides its tooltip");
        rt.pointer_move(x2, y2);
        wait(&mut rt, 0.7);
        assert!(rt.find("tt_button_text").is_some(), "the button's tooltip shows in turn");
    }

    /// Steps `rt` for `secs` seconds as a window does with no input: a frame only while motion runs
    /// or a wake is asked for. A window that rests draws nothing more, so the time passes without
    /// frames. `rt.frame` alone polls on every call and would hide a missing wake. `moving` is what
    /// the last frame returned: a window that just drew a moving frame draws the next one.
    fn run_as_window(rt: &mut Runtime<App>, secs: f64, moving: bool) {
        let (mut t, mut moving) = (0.0, moving);
        while t < secs && (moving || rt.wake_deadline().is_some()) {
            moving = rt.frame(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    }

    /// The turns of the spinners' segments as drawn: each turned layer's angle and pivot.
    fn drawn_turns(rt: &Runtime<App>) -> Vec<[f32; 3]> {
        rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_LAYER && i.border[1] != 0.0)
            .map(|i| [i.border[1], i.border[2], i.border[3]]).collect()
    }

    /// Choosing the Layout page in the list starts its spinners and indeterminate bar with no other
    /// input. They move by themselves (#432): the page needs nothing from the poll hook, and the
    /// window keeps drawing while they are on screen.
    #[test]
    fn choosing_the_layout_page_starts_its_spinners_and_bar() {
        let mut rt = crate::ruwel::fonts::runtime(App::default(), view, (720.0, 1000.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find(NAV_KEYS[LAYOUT]).unwrap();
        rt.pointer_move(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_down(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x, y);
        let moving = rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.section, LAYOUT);
        let turns = drawn_turns(&rt);
        assert!(!turns.is_empty(), "the spinners draw turned segments");
        // The bar's gradient strip: the rectangles drawn 4 points tall.
        let bar = |rt: &Runtime<App>| rt.instances.iter().filter(|i| i.rect[3] == 8.0).map(|i| i.rect[0].to_bits()).collect::<Vec<_>>();
        let strip = bar(&rt);
        let clock = rt.clock;
        run_as_window(&mut rt, 0.3, moving);
        assert!(rt.clock - clock >= 0.29, "the window keeps drawing: {clock} s, then {} s", rt.clock);
        assert_ne!(drawn_turns(&rt), turns, "the spinners turn");
        assert_ne!(bar(&rt), strip, "the bar moves");
    }

    /// Enter on the Markdown page's button streams the whole answer with no other input.
    #[test]
    fn the_answer_streams_to_its_end_by_itself() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: MARKDOWN, ..App::default() }, view, (720.0, 5000.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        rt.focus_by_role("button", "Stream the answer");
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        let end = "guide to lazy lists";
        let shows = |rt: &Runtime<App>| rt.accessibility_value().to_string().contains(end);
        assert!(shows(&rt));
        let enter = rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() };
        rt.key(enter.clone());
        rt.key_up(enter);
        let moving = rt.frame(1.0 / 60.0);
        run_as_window(&mut rt, 0.5, moving);
        assert!(!shows(&rt), "the answer starts again");
        run_as_window(&mut rt, 20.0, false);
        assert!(shows(&rt), "the answer stopped before its end");
    }

    /// The Layout page's custom title bar (#607): its bar takes the custom style's fill, and its
    /// icon button the custom style's icon button colours, which the content gets from the
    /// `TitleBarScope`, not the theme's title bar icon button style.
    #[test]
    fn the_custom_title_bar_takes_its_styles_from_the_scope() {
        for mode in [Mode::Light, Mode::LightHeader, Mode::Dark] {
            let mut rt = crate::ruwel::fonts::runtime(App { section: LAYOUT, mode, ..App::default() }, view, (720.0, 1600.0), Env::new(false, 2.0));
            rt.frame(1.0 / 60.0);
            let st = custom_title_bar_style(&theme(mode));
            let els = rt.elements();
            let fill = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("{k}")).fill;
            assert_eq!(fill("ctb_bar"), st.colors.background, "{mode:?}");
            assert_eq!(Some(fill("ctb_settings")), st.icon_button_style.colors.background, "{mode:?}");
            assert_ne!(st.icon_button_style, theme(mode).title_bar.icon_button_style, "{mode:?}");
        }
    }

    /// The Checkboxes page's animated section opens and closes with no input after the click: the
    /// window wakes for each frame of the tween, so a section closed from fully open does not stay
    /// on screen until something else wakes the window (the review of #697): Rune runs the poll again after the frame's handlers (`run_poll_follow_ups` in `runtime/frame.rs`).
    #[test]
    fn the_animated_section_opens_and_closes_on_its_own_frames() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: 1, ..App::default() }, view, (720.0, 900.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let click = |rt: &mut Runtime<App>| {
            let (x, y) = rt.find("cb_reveal").unwrap();
            rt.pointer_move(x, y);
            rt.frame(1.0 / 60.0);
            rt.pointer_down(x, y);
            rt.frame(1.0 / 60.0);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0)
        };
        let section = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("cb_reveal_section")).map(|e| e.rect[3]);
        let moving = click(&mut rt);
        run_as_window(&mut rt, 1.0, moving);
        let open = section(&rt).expect("open");
        assert!(open > 20.0, "the section opened fully by itself: {open}");
        let moving = click(&mut rt);
        run_as_window(&mut rt, 1.0, moving);
        assert_eq!(section(&rt), None, "the section closed by itself");
    }

    /// Each frame shows the section, and what follows it, where the 300 ms tween is, with no spring of Rune's on top.
    #[test]
    fn the_animated_section_keeps_to_its_tween() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: ANIMATED_SECTION, ..App::default() }, view, (720.0, 900.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        rt.click("as_page_toggle");
        let mut moving = 0;
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
            let rect = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect);
            let shown = rt.state.animated.advanced.shown();
            if shown == 0.0 { continue }
            let (section, content, button) = (rect("as_page_advanced").unwrap(), rect("as_page_advanced_content").unwrap(), rect("as_page_apply").unwrap());
            assert_eq!(section[3], (content[3] * 2.0 * shown).round() / 2.0, "at {shown}");
            assert_eq!(button[1], section[1] + section[3] + 8.0, "at {shown}");
            moving += i32::from(shown < 1.0);
        }
        assert!((16..=18).contains(&moving), "300 ms are 18 frames: {moving}");
    }

    /// The Skeleton loading page's content comes after two seconds with no input, and again after a press on the button.
    #[test]
    fn the_skeleton_page_loads_its_content_by_itself() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: SKELETON, ..App::default() }, view, (720.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let shown = |rt: &Runtime<App>| ["sk_people.skeleton", "sk_people.content"].map(|key| rt.elements().iter().any(|e| e.key.as_deref() == Some(key)));
        for time in ["the first time", "after the button"] {
            assert_eq!(shown(&rt), [true, false], "{time}");
            run_as_window(&mut rt, 1.5, true);
            assert_eq!(shown(&rt), [true, false], "{time}, not yet");
            run_as_window(&mut rt, 1.5, true);
            assert_eq!(shown(&rt), [false, true], "{time}, with the content");
            let (x, y) = rt.find("sk_again").unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        }
    }

    /// The Tracing page records the work of its second button, saves it on another thread, and says where the file is.
    #[test]
    fn the_tracing_page_saves_a_recording() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: TRACING, ..App::default() }, view, (720.0, 700.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let status = |rt: &Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("tr_status")).and_then(|e| e.text).unwrap();
        let press = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            for _ in 0..3 { rt.frame(1.0 / 60.0); }
        };
        assert_eq!(status(&rt), "Nothing recorded yet.");
        press(&mut rt, "tr_record");
        assert!(status(&rt).starts_with("Recording"), "{}", status(&rt));
        press(&mut rt, "tr_work");
        std::thread::sleep(std::time::Duration::from_millis(300));
        press(&mut rt, "tr_record");
        for _ in 0..200 {
            if status(&rt).starts_with("Recorded") { break }
            std::thread::sleep(std::time::Duration::from_millis(10));
            run_as_window(&mut rt, 0.1, true);
        }
        let said = status(&rt);
        assert!(said.starts_with("Recorded "), "{said}");
        let file = std::path::PathBuf::from(said.split_once("MB: ").unwrap().1);
        let recorded = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
        for name in ["Ruwel showcase", "Import Files pressed", "Read file", "Parse file", "parser 2", "Files left"] { assert!(recorded.contains(name), "{name}") }
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    /// The Profiler page finds the slow part of its own dots. This test's window has no real frames, so they come from the sample.
    #[test]
    fn the_profiler_page_finds_what_is_slow() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: PROFILER, ..App::default() }, view, (720.0, 900.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        rt.click("profiler.record");
        rt.frame(1.0 / 60.0);
        rt.click("pf_work");
        for _ in 0..240 { rt.frame(1.0 / 60.0); }
        rt.click("profiler.record");
        rt.frame(1.0 / 60.0);
        let views = rt.state.profiler_page.profiler.session().expect("a recording").views(None);
        assert_eq!(views[0].name, "Slow part of the dots", "{views:?}");
        assert!((10..=20).contains(&views[0].builds), "one in twelve frames of three seconds: {views:?}");
        let sample = ProfilerPage::sample(true).profiler;
        let session = sample.session().unwrap();
        assert!(session.recorded.frames.len() > 100);
        assert_eq!(session.views(sample.selected())[0].name, "Slow part of the dots");
    }

    /// The Got It page's timed tip closes after its timeout with no other input. Rune polls
    /// again after the button's handler, and that poll starts the timeout.
    #[test]
    fn the_timed_got_it_tip_closes_by_itself() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: GOT_IT, ..App::default() }, view, (720.0, 1000.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("sc_got_it_timed_open").unwrap();
        rt.pointer_move(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_down(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.got_it_timed_open);
        run_as_window(&mut rt, GOT_IT_TIMEOUT + 0.5, false);
        assert!(!rt.state.got_it_timed_open, "the tip closes after {GOT_IT_TIMEOUT} s");
    }

    /// The Menus page: the button opens the menu; Down, Right and Down reach Find… in the Find
    /// submenu, and Enter picks it, closes every level and gives the focus back to the button.
    #[test]
    fn the_menus_page_opens_its_menu_and_picks_in_a_submenu() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: MENUS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let key = |rt: &mut Runtime<App>, k: Key| { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); };
        settle(&mut rt);
        let (x, y) = rt.find("sc_edit_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert!(rt.state.edit.open);
        for _ in 0..4 { key(&mut rt, Key::Down) }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_edit_find"), "Cut, Copy, Paste, then Find: the separator is skipped");
        key(&mut rt, Key::Right);
        key(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_edit_find_text"));
        key(&mut rt, Key::Enter);
        assert_eq!((rt.state.edit_picked, rt.state.edit.open, rt.state.edit.menu.path.len()), (Some("Find"), false, 0));
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_edit_open"));
    }

    /// The Menus page: hovering Find opens its submenu, and clicks on Find, with the pointer on it,
    /// leave the submenu and the menu open and pick nothing, as Jewel 0.43's (#480).
    #[test]
    fn the_menus_page_keeps_a_submenu_open_after_a_click_on_its_item() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: MENUS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let (x, y) = rt.find("sc_edit_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        let (x, y) = rt.find("sc_edit_find").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.edit.menu.path, ["sc_edit_find"], "hovering Find opens its submenu");
        for n in 1..=2 {
            rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
            assert_eq!(rt.state.edit.menu.path, ["sc_edit_find"], "click {n} on Find leaves its submenu open");
            assert_eq!((rt.state.edit.open, rt.state.edit_picked), (true, None), "click {n} leaves the menu open and picks nothing");
            assert!(rt.find("sc_edit_find_text").is_some(), "the submenu's items are still shown");
        }
    }

    /// The Context menus page: a right-click in the box opens the menu at the pointer, with nothing
    /// focused; Down twice reaches Copy, and a click on Select All picks it and closes the menu.
    /// The Text fields page's name field: a right-click on a word selects it and opens Jewel's
    /// text menu, and Select all selects the whole name.
    #[test]
    fn the_text_fields_page_opens_the_text_menu() {
        use rune::PointerButton;
        let mut rt = crate::ruwel::fonts::runtime(App { section: TEXT_FIELDS, name: TextEdit::new("Ada Lovelace"), ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let field = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("tf_name")).unwrap().rect;
        let (x, y) = (field[0] + 14.0, field[1] + field[3] / 2.0);
        rt.pointer_move(x, y); rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        assert!(rt.state.text_menu.open.is_some());
        assert_eq!(rt.state.name.range(), (0, 3), "the word under the press");
        let (ax, ay) = rt.find("tf_name_select_all").unwrap();
        rt.pointer_move(ax, ay); settle(&mut rt); rt.pointer_down(ax, ay); rt.pointer_up(ax, ay); settle(&mut rt);
        assert_eq!(rt.state.name.range(), (0, 12));
        assert!(rt.state.text_menu.open.is_none());
    }

    /// The Text fields page's checkbox translates Ruwel's own texts, also on the other pages, and a change of theme keeps them.
    #[test]
    fn ruwels_texts_are_in_italian_in_every_theme() {
        let icons = app_icons(std::sync::Arc::new(|| {})).blocking();
        let mut rt = crate::ruwel::fonts::runtime(App { section: TEXT_FIELDS, icons: Some(icons), ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let (x, y) = rt.find("tf_italian").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        for mode in [Mode::Light, Mode::LightHeader, Mode::Dark] {
            rt.update(move |s, _| s.mode = mode);
            settle(&mut rt);
            let (x, y) = rt.find("tf_name").unwrap();
            rt.pointer_move(x, y); rt.button_down(x, y, rune::PointerButton::Secondary); rt.button_up(x, y, rune::PointerButton::Secondary); settle(&mut rt);
            let labels: Vec<String> = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("tf_name_"))).filter_map(|e| e.label.clone()).collect();
            assert!(["Taglia", "Copia", "Incolla", "Seleziona tutto"].iter().all(|text| labels.iter().any(|l| l.contains(text))), "{mode:?}: {labels:?}");
            rt.key(rune::Key::Escape.into());
            settle(&mut rt);
        }
        rt.update(|s, _| s.section = ABOUT);
        settle(&mut rt);
        let (x, y) = rt.find("ab_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Informazioni su Ruwel showcase")), "the About dialog");
        rt.update(|s, _| { s.about = Default::default(); s.section = KEYMAP });
        settle(&mut rt);
        for name in ["Ripristina tutto", "Premi una scorciatoia"] { assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some(name)), "{name} on the keymap page"); }
        rt.update(|s, _| { s.section = PROFILER; s.profiler_page = ProfilerPage::sample(false); s.usage_page = UsagePage::sample(); s.registry_page = RegistryPage::sample() });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|text| text.starts_with("151 fotogrammi in 4,7 s."))), "the numbers of the profiler");
        for (section, name) in [(LOG_VIEWER, "+2 righe"), (USAGE, "Memoria usata solo da questa app: 312 MB"), (REGISTRY, "Riavvia l'app per usare 1 modifica.")] {
            rt.update(move |s, _| s.section = section);
            settle(&mut rt);
            assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some(name) || e.label.as_deref() == Some(name)), "{name}");
        }
        rt.update(|s, _| { s.section = SETTINGS; settings::sample(s) });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Impostazioni")), "the settings dialog");
        rt.key(rune::Key::Escape.into());
        rt.key(rune::Key::Escape.into());
        settle(&mut rt);
        rt.update(|s, _| { s.section = REGISTRY; s.registry_page = RegistryPage::safe_sample() });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Riavvia normalmente")), "the banner of safe mode");
        rt.update(|s, _| { s.section = UPDATES; updates::open(s, |s| &mut s.updates_page) });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Aggiornamenti")), "the dialog about a new version");
        rt.key(rune::Key::Escape.into());
        settle(&mut rt);
        rt.update(|s, _| { s.section = BUG_REPORT; bug_report::open(s, |s| &mut s.bug_report) });
        settle(&mut rt);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Segnala un errore in Ruwel showcase")), "the bug report dialog");
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Aggiungi schermata")), "the button of the screenshot");
        rt.key(rune::Key::Escape.into());
        settle(&mut rt);
        // What a screen reader says comes from the poll and not from the view.
        rt.update(|s, _| s.section = NOTIFICATIONS);
        rt.poll = Some(poll);
        settle(&mut rt);
        let (x, y) = rt.find("nt_failed").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert!(rt.take_announcements().iter().any(|(said, _)| said.starts_with("Errore. ")), "the announcement");
    }

    #[test]
    fn the_context_menus_page_opens_its_menu_at_the_pointer() {
        use rune::{Key, KeyEvent, Mods, PointerButton};
        let mut rt = crate::ruwel::fonts::runtime(App { section: CONTEXT_MENUS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let area = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sc_ctx_area")).unwrap().rect;
        let (x, y) = (area[0] + 60.0, area[1] + 50.0);
        rt.pointer_move(x, y); rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        assert_eq!(rt.state.ctx_at, Some((x, y)), "the press point, in window points");
        let menu = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sc_ctx_menu")).unwrap().rect;
        assert_eq!((menu[0], menu[1]), (x, y + 2.0), "at the pointer, 2 pt down");
        assert_eq!(rt.state.ix.focused.as_deref(), None);
        for _ in 0..2 { rt.key(KeyEvent { key: Key::Down, mods: Mods::default() }); rt.key_up(KeyEvent { key: Key::Down, mods: Mods::default() }); settle(&mut rt); }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_ctx_copy"));
        let (ax, ay) = rt.find("sc_ctx_all").unwrap();
        rt.pointer_move(ax, ay); rt.pointer_down(ax, ay); rt.pointer_up(ax, ay); settle(&mut rt);
        assert_eq!((rt.state.ctx_picked, rt.state.ctx_at), (Some("Select All"), None));
        // Its Share submenu opens on hover, and a click on Email in it picks Email and closes both.
        rt.pointer_move(x, y); rt.button_down(x, y, PointerButton::Secondary); rt.button_up(x, y, PointerButton::Secondary); settle(&mut rt);
        let (sx, sy) = rt.find("sc_ctx_share").unwrap();
        rt.pointer_move(sx, sy); settle(&mut rt);
        let (ex, ey) = rt.find("sc_ctx_email").unwrap();
        rt.pointer_move(ex, ey); rt.pointer_down(ex, ey); rt.pointer_up(ex, ey); settle(&mut rt);
        assert_eq!((rt.state.ctx_picked, rt.state.ctx_at), (Some("Email"), None));
    }

    /// The Links page's dropdown link: a click opens its menu, and a click on Date picks it, closes
    /// the menu and gives the focus back to the link.
    #[test]
    fn the_links_page_dropdown_link_picks_an_order() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: 3, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let click = |rt: &mut Runtime<App>, k: &str| { let (x, y) = rt.find(k).unwrap(); rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt); };
        settle(&mut rt);
        click(&mut rt, "lnk_sort");
        assert!(rt.state.sort_open);
        click(&mut rt, "lnk_sort_date");
        assert_eq!((rt.state.sort_by, rt.state.sort_open, rt.state.ix.focused.as_deref()), ("date", false, Some("lnk_sort")));
    }

    /// The Split buttons page: a click on Run runs it; its chevron opens the menu, which is at
    /// least as wide as the button; Down and Enter pick Run with Coverage and close the menu.
    #[test]
    fn the_split_buttons_page_runs_and_picks_from_its_menu() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: SPLIT_BUTTONS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let key = |rt: &mut Runtime<App>, k: Key| { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); };
        let click = |rt: &mut Runtime<App>, k: &str| { let (x, y) = rt.find(k).unwrap(); rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt); };
        settle(&mut rt);
        click(&mut rt, "sc_run");
        assert_eq!(rt.state.ran, Some("Run"));
        click(&mut rt, "sc_run_chevron");
        assert!(rt.state.run_open);
        let width = |rt: &Runtime<App>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap().rect[2];
        assert!(width(&rt, crate::ruwel::split_button::POPUP_KEY) >= width(&rt, "sc_run"));
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!((rt.state.ran, rt.state.run_open, rt.state.ix.focused.as_deref()), (Some("Run with Coverage"), false, Some("sc_run")));
    }

    /// The sidebar's rows, whose hover handlers are written by hand, keep their hover while the
    /// Popups page's native popup is open and the pointer is outside it, as Jewel's main window
    /// does, and the row under the pointer stays hovered once the popup closes.
    #[test]
    fn the_sidebar_keeps_its_hover_behind_the_open_popup() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: POPUPS, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        let (x, y) = rt.find("sc_popup_open").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert!(rt.state.menu_open);
        let (x, y) = rt.find("nav3").unwrap();
        rt.pointer_move(x, y); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("nav3"), "the sidebar row outside the popup is hovered");
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() }); settle(&mut rt);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("nav3"), "the row under the pointer is hovered once the popup closes");
    }

    /// The Combo boxes page's third combo box: its list is 120 points high, and the wheel gets to an hour below that.
    #[test]
    fn an_hour_far_down_a_limited_popup_can_be_chosen() {
        let mut rt = crate::ruwel::fonts::runtime(App { section: COMBO_BOXES, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..60 { rt.frame(1.0 / 60.0); };
        settle(&mut rt);
        rt.click("sc_hour"); settle(&mut rt);
        assert!(rt.state.hour_open);
        let rect = |rt: &Runtime<App>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        let list = rect(&rt, "sc_hour_popup.container");
        assert_eq!(list[3], 120.0);
        let (x, y) = (list[0] + 30.0, list[1] + 60.0);
        rt.pointer_move(x, y); rt.wheel(x, y, -10_000.0); settle(&mut rt);
        let last = rect(&rt, "sc_hour_23");
        assert!(last[1] > list[1] && last[1] + last[3] < list[1] + list[3], "{last:?} in {list:?}");
        rt.click("sc_hour_23"); settle(&mut rt);
        assert_eq!((rt.state.hour, rt.state.hour_open), (23, false));
    }

    /// The Combo boxes page: a click opens the list, Down moves the choice while it is open, and a
    /// press on a day chooses it and closes the list.
    #[test]
    fn the_combo_boxes_page_chooses_a_day() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: COMBO_BOXES, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let click = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
        };
        settle(&mut rt);
        click(&mut rt, "sc_combo");
        assert!(rt.state.combo_open);
        rt.key(KeyEvent { key: Key::Down, mods: Mods::default() }); settle(&mut rt);
        assert_eq!((rt.state.combo_choice, rt.state.combo_open), (1, true));
        click(&mut rt, "sc_day_4");
        assert_eq!((rt.state.combo_choice, rt.state.combo_open), (4, false));
        assert_eq!(rt.state.ix.focused.as_deref(), Some("sc_combo"));
    }

    /// The Combo boxes page's list combo box: a click opens its list, End chooses the last fruit,
    /// and a click on a fruit chooses it and closes the list.
    #[test]
    fn the_list_combo_box_chooses_a_fruit() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = crate::ruwel::fonts::runtime(App { section: COMBO_BOXES, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
        let settle = |rt: &mut Runtime<App>| for _ in 0..5 { rt.frame(1.0 / 60.0); };
        let click = |rt: &mut Runtime<App>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt);
        };
        settle(&mut rt);
        click(&mut rt, "sc_fruit");
        rt.key(KeyEvent { key: Key::End, mods: Mods::default() }); settle(&mut rt);
        assert_eq!((rt.state.fruit.selected, rt.state.fruit.open), (7, true));
        click(&mut rt, "sc_fruit_popup_2");
        assert_eq!((rt.state.fruit.selected, rt.state.fruit.open), (2, false));
    }

    /// The colours of the 40 dp rows at the top of the window: the title bar.
    fn title_bar_fills(rt: &Runtime<App>) -> Vec<Color> {
        rt.elements().into_iter().filter(|e| e.rect[1] == 0.0 && e.rect[3] == 40.0).map(|e| e.fill).collect()
    }

    /// The Speed search page's pixels, drawn headless at 2x, in each theme: the highlight colour
    /// (Jewel's search match background, yellow 7 in the light theme and yellow 5 in the dark one)
    /// lies only behind the matched parts of the names that match. For "gcu", `getCurrentUser`
    /// shows two runs of it, "g" and "Cu", over less than half the name, and `setCurrentUser`, which
    /// doesn't match, none. Without the matcher's spans there is no highlight at all.
    #[test]
    fn the_speed_search_page_draws_the_highlight_behind_the_matches_only() {
        use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
        let gpu = Gpu::headless();
        for (mode, shade) in [(Mode::Light, 7), (Mode::Dark, 5)] {
            let bg = theme(mode).palette.yellow(shade);
            let mut rt = crate::ruwel::fonts::runtime(App { section: 19, mode, ..App::default() }, view, (720.0, 600.0), Env::new(false, 2.0));
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let (w, h) = ((rt.viewport.0 * 2.0) as u32, (rt.viewport.1 * 2.0) as u32);
            let format = if rt.srgb_blend() { OFFSCREEN_FORMAT.remove_srgb_suffix() } else { OFFSCREEN_FORMAT };
            let mut renderer = Renderer::new(&gpu.device, format);
            renderer.set_srgb_blend(rt.srgb_blend());
            let target = Offscreen::with_format(&gpu.device, w, h, format);
            renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
            renderer.set_spatial_nodes(rt.spatial_nodes());
            renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (w, h));
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&mut enc, &target.view, rt.clear_color());
            target.copy(&mut enc);
            renderer.submit(&gpu.queue, enc);
            let px = target.read(&gpu.device);
            let want = { let h = bg.hex(); [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()) };
            let is_bg = |x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; (0..3).all(|c| px[i + c].abs_diff(want[c]) <= 2) };
            // The columns of a name's row where the highlight shows anywhere: the glyphs drawn over it
            // leave some of its pixels in each column it covers.
            let highlighted = |name: &str| -> (Vec<u32>, [f32; 4]) {
                let r = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(name)).unwrap_or_else(|| panic!("no {name}")).rect;
                let ys = ((r[1] - 2.0) * 2.0) as u32..((r[1] + r[3] + 2.0) * 2.0) as u32;
                ((((r[0] - 2.0) * 2.0) as u32..((r[0] + r[2] + 2.0) * 2.0) as u32).filter(|&x| ys.clone().any(|y| is_bg(x, y))).collect(), r)
            };
            let (cols, r) = highlighted("getCurrentUser");
            let runs = cols.windows(2).filter(|p| p[1] != p[0] + 1).count() + usize::from(!cols.is_empty());
            assert!(runs == 2, "{mode:?}: getCurrentUser shows {runs} runs of highlight");
            assert!((cols.len() as f32) < r[2] * 2.0 / 2.0, "{mode:?}: {} of {} columns highlighted", cols.len(), r[2] * 2.0);
            assert!(highlighted("setCurrentUser").0.is_empty(), "{mode:?}: a name that doesn't match has no highlight");
        }
    }

    /// The `layout` scenes and the tests below choose the Layout page by `LAYOUT`, so it must name
    /// that page, not the last one.
    #[test]
    fn layout_names_the_layout_page() { assert_eq!(SECTIONS[LAYOUT], "Layout") }

    /// The Speed search page draws each name that matches with Jewel's search match colours over
    /// the ranges the matcher returns, and the others dimmed.
    #[test]
    fn the_speed_search_page_highlights_the_matches() {
        use crate::ruwel::search::{MatchingCaseSensitivity, SpeedSearchMatcher};
        let m = SpeedSearchMatcher::pattern("gcu", false, MatchingCaseSensitivity::None, "");
        let n = SEARCH_NAMES.iter().filter(|name| m.matches(name).is_match()).count();
        assert!(n > 0 && n < SEARCH_NAMES.len(), "{n} names match");
        let mut rt = crate::ruwel::fonts::runtime(App { section: 19, ..App::default() }, view, (720.0, 600.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let caption = format!("{n} of {} names match; try gcu, CU or hreq", SEARCH_NAMES.len());
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some(caption.as_str())), "the caption counts {n}");
    }

    /// A name without a match is still there to read: it has the colour of an `InfoText`, not the one of disabled text.
    #[test]
    fn the_speed_search_page_keeps_names_without_a_match_readable() {
        for mode in [Mode::Light, Mode::Dark] {
            let mut rt = crate::ruwel::fonts::runtime(App { section: 19, mode, ..App::default() }, view, (720.0, 600.0), Env::new(false, 2.0));
            rt.frame(0.0);
            let name = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("setCurrentUser")).unwrap();
            let info = if mode == Mode::Dark { "#6f737aff" } else { "#818594ff" };
            assert_eq!(name.text_color.map(|c| c.hex()).as_deref(), Some(info), "{mode:?}");
        }
    }

    /// Jewel's title bar draws `inactiveBackground` while the window is not active.
    #[test]
    fn the_title_bar_uses_the_inactive_background_in_an_inactive_window() {
        for mode in [Mode::Light, Mode::LightHeader, Mode::Dark] {
            let c = theme(mode).title_bar.colors;
            let mut rt = crate::ruwel::fonts::runtime(App { mode, ..App::default() }, view, (720.0, 420.0), Env::new(false, 2.0));
            rt.frame(0.0);
            assert!(title_bar_fills(&rt).contains(&c.background), "{:?}", title_bar_fills(&rt));
            rt.window_focus(false);
            rt.frame(0.016);
            let fills = title_bar_fills(&rt);
            assert!(fills.contains(&c.inactive_background) && !fills.contains(&c.background), "{fills:?}");
            rt.window_focus(true);
            rt.frame(0.032);
            assert!(title_bar_fills(&rt).contains(&c.background));
        }
    }

    /// The `buttons-inactive*` scenes draw the inactive title bar, in each theme: the bar's fill
    /// and both ends of the gradient are `inactiveBackground`.
    #[test]
    fn the_inactive_scenes_draw_the_inactive_title_bar() {
        for (name, mode) in [("buttons-inactive", Mode::Light), ("buttons-inactive-lightheader", Mode::LightHeader), ("buttons-inactive-dark", Mode::Dark)] {
            let set = SCENES.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no scene {name}")).1;
            let mut app = App::default();
            set(&mut app);
            assert_eq!(app.mode, mode, "{name}");
            let c = theme(mode).title_bar.colors;
            let mut rt = crate::ruwel::fonts::runtime(app, view, (720.0, 420.0), Env::new(false, 2.0));
            rt.frame(0.0);
            let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("title_bar")).expect("title bar");
            assert_eq!(bar.fill, c.inactive_background, "{name}");
            assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Window inactive: only the title bar"))), "{name}");
        }
    }

    /// The Buttons page in an inactive window: the buttons keep their fills and OK keeps focus,
    /// as in Jewel, and the caption says that the window is inactive.
    #[test]
    fn buttons_look_the_same_in_an_inactive_window() {
        let fills = |rt: &Runtime<App>| -> Vec<Color> {
            ["ok", "cancel", "ok_off", "cancel_off"].iter().map(|k| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(*k)).unwrap().fill).collect()
        };
        let mut rt = crate::ruwel::fonts::runtime(App::default(), view, (720.0, 420.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("ok").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        rt.pointer_move(2.0, 200.0);
        for i in 1..10 { rt.frame(i as f64 / 60.0); }
        let active = fills(&rt);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("ok"));
        rt.window_focus(false);
        for i in 10..20 { rt.frame(i as f64 / 60.0); }
        assert_eq!(fills(&rt), active, "the same button fills in an inactive window");
        assert_eq!(rt.state.ix.focused.as_deref(), Some("ok"), "OK keeps focus");
        assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Window inactive"))));
    }

    /// As in Compose, a window that loses its focus keeps the hover of the control under the pointer
    /// (#2): Rune ends it, and Ruwel gives it back. The next pointer move hovers what is under the
    /// pointer again, and so does the window's return to active.
    #[test]
    fn an_inactive_window_keeps_the_hover_until_the_pointer_moves() {
        let mut rt = crate::ruwel::fonts::runtime(App::default(), view, (720.0, 420.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("ok").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for i in 1..10 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("ok"));
        rt.window_focus(false);
        for i in 10..20 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("ok"), "OK stays hovered in the inactive window");
        assert!(rt.state.ix.state("ok", true).hovered);
        let (cx, cy) = rt.find("cancel").unwrap();
        rt.pointer_move(cx, cy);
        for i in 20..30 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("cancel"), "a move hovers Cancel, still inactive");
        rt.window_focus(true);
        for i in 30..40 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("cancel"), "active again, Cancel stays hovered");

        // A move to no control ends the kept hover.
        rt.pointer_move(x, y);
        for i in 40..50 { rt.frame(i as f64 / 60.0); }
        rt.window_focus(false);
        for i in 50..60 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("ok"));
        rt.pointer_move(2.0, 200.0);
        for i in 60..70 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), None, "the move away ends OK's hover");
        assert!(!rt.state.ix.hover_kept);
    }

    /// A pointer that leaves the window while it keeps its focus ends the hover as before: only a
    /// leave in the commit of the window's blur is kept.
    #[test]
    fn a_pointer_that_leaves_the_window_ends_the_hover() {
        let mut rt = crate::ruwel::fonts::runtime(App::default(), view, (720.0, 420.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("ok").unwrap();
        rt.pointer_move(x, y);
        for i in 1..10 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("ok"));
        rt.pointer_leave();
        for i in 10..20 { rt.frame(i as f64 / 60.0); }
        rt.window_focus(false);
        for i in 20..30 { rt.frame(i as f64 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), None, "the leave came commits before the blur");
    }

    #[test]
    fn closing_a_tab_keeps_the_selected_tab() {
        // Five tabs left after the close, the third (index 2) selected before it.
        assert_eq!(selected_after_close(2, 0, 5), 1, "an earlier tab closes: the same tab stays selected");
        assert_eq!(selected_after_close(2, 4, 5), 2, "a later tab closes: nothing moves");
        assert_eq!(selected_after_close(2, 2, 5), 2, "the selected tab closes: the next one takes its place");
        assert_eq!(selected_after_close(5, 5, 5), 4, "the last tab closes while selected: the one before it");
        assert_eq!(selected_after_close(0, 0, 0), 0, "the last tab left closes");
    }

    fn settle(rt: &mut Runtime<App>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }

    /// Sets the app up for one case of a sweep.
    type Setup = Box<dyn Fn(&mut App) + Send + Sync>;

    /// Runs `check` on every case, on all cores, and returns the results in the order of the cases.
    /// Each case makes its own runtime, so they don't depend on each other. A case that panics
    /// doesn't stop the others, and the panic at the end names each one.
    fn on_all_cores<C: Sync, R: Send>(cases: &[(String, C)], check: impl Fn(&str, &C) -> R + Sync) -> Vec<R> {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            let mut done = vec![];
            while let Some((name, case)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let result = catch_unwind(AssertUnwindSafe(|| check(name, case))).map_err(|e| {
                    let message = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                    format!("{name}: {}", message.unwrap_or_default())
                });
                done.push((name, result));
            }
            done
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(cases.len());
        let done: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
        });
        let mut done: std::collections::HashMap<&String, _> = done.into_iter().collect();
        assert_eq!(done.len(), cases.len(), "each case has its own name, and ran");
        let (mut results, mut panics) = (vec![], vec![]);
        for (name, _) in cases {
            match done.remove(name).unwrap() { Ok(r) => results.push(r), Err(e) => panics.push(e) }
        }
        assert!(panics.is_empty(), "these cases panicked:\n{}", panics.join("\n"));
        results
    }

    /// Every case of a sweep runs once, its result comes back in its place, and a panic names its case.
    #[test]
    fn a_sweep_on_all_cores_runs_every_case_and_names_the_ones_that_panic() {
        let cases: Vec<_> = (0..100).map(|n| (format!("case {n}"), n)).collect();
        assert_eq!(on_all_cores(&cases, |_, n| n * 2), (0..100).map(|n| n * 2).collect::<Vec<_>>());
        let ran = std::sync::atomic::AtomicUsize::new(0);
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| on_all_cores(&cases, |_, n| {
            ran.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            assert!(n % 40 != 7, "broken {n}");
        }))).unwrap_err();
        let message = failed.downcast_ref::<String>().unwrap();
        assert!(message.contains("case 7: broken 7") && message.contains("case 47: broken 47") && message.contains("case 87: broken 87"), "{message}");
        assert_eq!(ran.into_inner(), 100, "a panic doesn't stop the other cases");
    }

    /// Every icon the showcase draws is in its own bundle or embedded from `icons.txt`, so the web
    /// build, which has no icons JAR, draws them all. Each scene, and every section in each theme,
    /// is drawn with those sources alone, so a new section is covered without a new scene.
    #[test]
    fn every_showcase_icon_is_embedded() {
        let sections = (0..SECTIONS.len()).flat_map(|section| [Mode::Light, Mode::LightHeader, Mode::Dark].map(|mode| (section, mode)));
        let scenes: Vec<(String, Setup)> = SCENES.iter().map(|&(name, set)| (name.to_string(), Box::new(set) as Setup))
            .chain(sections.map(|(section, mode)| (format!("{} ({mode:?})", SECTIONS[section]),
                Box::new(move |s: &mut App| { s.section = section; s.mode = mode }) as Setup)))
            .collect();
        let missing: Vec<String> = on_all_cores(&scenes, |name, set| {
            let icons = Icons::with_sources(std::sync::Arc::new(|| {}),
                vec![Box::new(crate::ruwel::icons::Bundle::new(icons::APP_ICONS)), Box::new(crate::ruwel::icons::Embedded)])
                .with_loader(icons::Ppm).blocking();
            let mut app = App::default();
            set(&mut app);
            app.icons = Some(icons);
            let mut rt = crate::ruwel::fonts::runtime(app, view, (720.0, 420.0), Env::new(false, 2.0));
            rt.frame(0.0);
            settle(&mut rt);
            rt.state.icons.as_ref().unwrap().missing().into_iter().map(|path| format!("{name}: {path}")).collect::<Vec<_>>()
        }).into_iter().flatten().collect();
        assert!(missing.is_empty(), "add these to rune-intui/icons.txt: {missing:#?}");
    }

    /// Each page follows the theme while it is shown (#21): from light to the light header, to dark and back to light, it looks as a page
    /// that always had that theme.
    #[test]
    fn each_page_follows_the_theme() {
        // What takes real time: an icon that a worker makes, and the times of the log's records.
        let deferred = icons::slow_icon();
        deferred.finish_now();
        let open = |section: usize, mode: Mode, logs: &LogPage| {
            let app = App { section, mode, deferred: deferred.clone(), log_page: logs.with_same_logs(), icons: Some(Icons::new(std::sync::Arc::new(|| {})).blocking()), ..App::default() };
            let mut rt = Box::new(crate::ruwel::fonts::runtime(app, view, (960.0, 1600.0), Env::new(false, 1.0)));
            rt.poll = Some(poll);
            run_as_window(&mut rt, 0.5, true);
            rt
        };
        let look = |rt: &mut Runtime<App>| ["title_bar", "nav", "content"].map(|k| rt.capture_subtree_pixels(k).unwrap().to_rgba().unwrap());
        let differences = |a: &[(u32, u32, Vec<u8>); 3], b: &[(u32, u32, Vec<u8>); 3]| {
            let mut found = vec![];
            for (part, (a, b)) in ["title bar", "list", "page"].iter().zip(a.iter().zip(b)) {
                let at: Vec<_> = a.2.as_chunks::<4>().0.iter().zip(b.2.as_chunks::<4>().0).enumerate().filter(|(_, (a, b))| a != b)
                    .map(|(n, (one, other))| (n % a.0 as usize, n / a.0 as usize, one, other)).collect();
                if let Some(first) = at.first() { found.push(format!("{part}: {} pixels differ, such as {first:?}", at.len())); }
                if (a.0, a.1) != (b.0, b.1) { found.push(format!("{part}: another size")); }
            }
            found
        };
        let check = |section: usize| {
            let (name, logs, mut wrong) = (SECTIONS[section], LogPage::default(), vec![]);
            let mut switched = open(section, Mode::Light, &logs);
            let mut fresh = [Mode::LightHeader, Mode::Dark, Mode::Light].map(|mode| (mode, open(section, mode, &logs)));
            for i in 0..3 {
                let mode = fresh[i].0;
                switched.update(|s, tx| { tx.instant(); s.mode = mode });
                for (_, rt) in &mut fresh { rt.update(|_, tx| tx.instant()); }
                // Pictures load on other threads, sooner in one window than in another, so windows that differ get more time.
                // They are also built again: another test of this process may just have recorded a trace, and the page about
                // tracing doesn't hear when that starts or ends.
                let mut differ = vec![];
                for _ in 0..40 {
                    run_as_window(&mut switched, 0.5, true);
                    // The others get the same time, as some pages move by themselves.
                    for (_, rt) in &mut fresh { run_as_window(rt, 0.5, true); }
                    differ = differences(&look(&mut switched), &look(&mut fresh[i].1));
                    if differ.is_empty() { break }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    for rt in std::iter::once(&mut switched).chain(fresh.iter_mut().map(|(_, rt)| rt)) { rt.update(|_, tx| tx.instant()); }
                }
                wrong.extend(differ.into_iter().map(|d| format!("{name}, {mode:?}, {d}")));
            }
            wrong
        };
        // The page about memory shows what this process uses, which changes all the time.
        let sections: Vec<usize> = (0..SECTIONS.len()).filter(|&section| section != USAGE).collect();
        let wrong: Vec<String> = std::thread::scope(|threads| {
            let check = &check;
            let parts: Vec<_> = sections.chunks(sections.len().div_ceil(4)).map(|part| threads.spawn(move || part.iter().flat_map(|&section| check(section)).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|part| part.join().unwrap()).collect()
        });
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Every scene, then the pointer across the navigation rows and a click on each, each state
    /// checked by the shadow bypass check: the memoized rows must look as a fresh build does.
    fn walk_with_shadow_checks() {
        let scenes: Vec<_> = SCENES.iter().map(|&(name, set)| (name.to_string(), set)).collect();
        on_all_cores(&scenes, |name, set| {
            let mut app = App::default();
            set(&mut app);
            let mut rt = crate::ruwel::fonts::runtime(app, view, (720.0, 420.0), Env::new(false, 2.0));
            rt.frame(0.0);
            let mut shadow = crate::ruwel::memo::Shadow::new();
            shadow.check(&mut rt).unwrap_or_else(|e| panic!("{name}: {e}"));
            if name != "buttons" && name != "buttons-dark" { return }
            for key in NAV_KEYS {
                let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
                rt.pointer_move(x, y);
                settle(&mut rt);
                shadow.check(&mut rt).unwrap_or_else(|e| panic!("{name}, {key} hovered: {e}"));
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                settle(&mut rt);
                shadow.check(&mut rt).unwrap_or_else(|e| panic!("{name}, {key} clicked: {e}"));
            }
            // A theme change reaches the memoized rows through the theme's generation.
            let (x, y) = rt.find("tb_theme").expect("theme button");
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
            settle(&mut rt);
            shadow.check(&mut rt).unwrap_or_else(|e| panic!("{name}, theme changed: {e}"));
        });
    }

    /// The memoized navigation rows match a fresh build in each state of the walk, and the walk
    /// prints no unexpected Rune warning. One walk, in a child process, checks both. The navigation
    /// rows' hover handlers give the known hover-rows warning, and `#[track_caller]` makes it name
    /// this file, not `interaction.rs`.
    #[test]
    fn the_showcase_walk_matches_a_fresh_build_and_prints_no_unexpected_warnings() {
        let report = crate::ruwel::perf_warn::check_in_child(
            "showcase::tests::the_showcase_walk_matches_a_fresh_build_and_prints_no_unexpected_warnings", walk_with_shadow_checks);
        if let Some(r) = report {
            // `file!()` names this file with the platform's separator, as the warning does.
            assert!(r.known.iter().any(|l| l.contains(file!())), "{:?}", r.known);
        }
    }

    /// A tree in a `frame` 200 points tall cuts its ninth row at a third of its height: every
    /// glyph is clipped to inside the border, so none paints over the bottom border (#243).
    #[test]
    fn a_framed_tree_clips_its_cut_row_inside_the_border() {
        use crate::ruwel::lazy_tree::{LazyTree, TreeAccess, lazy_tree};
        use crate::ruwel::tree::TreeItem;
        struct St { ix: crate::ruwel::Ix, tree: LazyTree, icons: Icons }
        impl crate::ruwel::HasIx for St { fn ix(&self) -> &crate::ruwel::Ix { &self.ix } fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix } }
        const A: TreeAccess<St> = TreeAccess::new(|s| &s.tree, |s| &mut s.tree, |_, _| {}, |_, _| {});
        fn view(s: &St, cx: &mut rune::Cx<St>) -> El {
            let scale = cx.env().scale;
            col().pt(10.0).child(frame(&Theme::light(), col().w(200.0).h(200.0).child(lazy_tree(s, &Theme::light(), &s.icons, scale, "tree", A))))
        }
        for scale in [1.0, 2.0, 2.21] {
            let roots = (0..20).map(|i| TreeItem::leaf(format!("l{i}"), format!("docs {i}"))).collect();
            let st = St { ix: Default::default(), tree: LazyTree::new(roots, &[]), icons: Icons::new(std::sync::Arc::new(|| {})).blocking() };
            let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 400.0), Env::new(false, scale));
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
            // The frame's border is the one box drawn with a border: its inner bottom edge.
            let drawn = crate::ruwel::layout_lint::window_instances(&rt);
            let border = drawn.iter().find(|i| i.params[0] > 0.0 && i.border[3] > 0.0).expect("the frame draws its border");
            let inner = border.rect[1] + border.rect[3] - border.params[0];
            let glyphs: Vec<_> = drawn.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).collect();
            assert!(glyphs.iter().any(|g| g.rect[1] + g.rect[3] > inner), "at {scale}x a row is cut at the bottom");
            for g in glyphs { assert!(g.clip[3] <= inner, "at {scale}x a glyph clips at {} past the border's inside {inner}", g.clip[3]) }
        }
    }

    #[test]
    fn scrolling_page_frames_clip_cut_rows_and_columns_inside_their_borders() {
        let scrolling = SECTIONS.iter().position(|&s| s == "Scrolling").expect("Scrolling section");
        for scale in [1.0, 2.0] {
            let app = App { section: scrolling, ..App::default() };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (960.0, 640.0), Env::new(false, scale));
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
            let els = rt.elements();
            for (key, vertical) in [("sc_always", true), ("sc_when", true), ("sc_system", true), ("sc_across", false)] {
                let c_pt = els.iter().find(|e| e.key.as_deref() == Some(key)).expect(key).rect;
                if vertical {
                    rt.wheel(c_pt[0] + 20.0, c_pt[1] + 20.0, -12.0);
                } else {
                    rt.update(|_, tx| {
                        tx.instant();
                        tx.scroll_to_x("sc_across_content", 66.0);
                    });
                }
                for _ in 0..10 { rt.frame(1.0 / 60.0); }
                let cr = c_pt.map(|v| v * scale);
                let drawn = crate::ruwel::layout_lint::window_instances(&rt);
                let border = drawn.iter()
                    .find(|i| i.params[0] > 0.0 && i.border[3] > 0.0
                        && i.rect[0] <= cr[0] + 0.5 && i.rect[1] <= cr[1] + 0.5
                        && i.rect[0] + i.rect[2] >= cr[0] + cr[2] - 0.5
                        && i.rect[1] + i.rect[3] >= cr[1] + cr[3] - 0.5
                        && i.rect[2] <= cr[2] + 4.0 * scale && i.rect[3] <= cr[3] + 4.0 * scale)
                    .unwrap_or_else(|| panic!("missing frame border around {key} at {scale}x"));
                let bw = border.params[0];
                let inner = [border.rect[0] + bw, border.rect[1] + bw, border.rect[0] + border.rect[2] - bw, border.rect[1] + border.rect[3] - bw];
                let glyphs: Vec<_> = drawn.iter()
                    .filter(|i| i.params[1] == rune::render::KIND_GLYPH
                        && i.rect[0] >= border.rect[0] && i.rect[0] < border.rect[0] + border.rect[2]
                        && i.rect[1] >= border.rect[1] && i.rect[1] < border.rect[1] + border.rect[3])
                    .collect();
                if vertical {
                    assert!(glyphs.iter().any(|g| g.rect[1] + g.rect[3] > inner[3]), "at {scale}x {key} cuts a row at the bottom");
                } else {
                    assert!(glyphs.iter().any(|g| g.rect[0] + g.rect[2] > inner[2]), "at {scale}x {key} cuts a column on the right");
                }
                for g in glyphs {
                    assert!(
                        g.clip[0] >= inner[0] - 0.01 && g.clip[1] >= inner[1] - 0.01
                            && g.clip[2] <= inner[2] + 0.01 && g.clip[3] <= inner[3] + 0.01,
                        "at {scale}x {key} glyph clip {:?} crosses frame inner box {:?}",
                        g.clip, inner
                    );
                }
            }
        }
    }

    /// Every showcase section (light, light-header and dark), every named showcase scene, and open
    /// showcase submenus, edge context menus, and tooltips pass `layout_lint` across window sizes
    /// and `1.0x`/`2.0x` display scales, or are recorded in `parity/allowed_lint.json` (#278, #315).
    #[test]
    fn every_showcase_page_passes_layout_lint() {
        use crate::ruwel::layout_lint::{LintLedger, Scope, lint_runtime, load_allowances};
        let allowed_path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/allowed_lint.json"));
        let entries = load_allowances(allowed_path).unwrap();
        let mut ledger = LintLedger::new(&entries, Scope::Showcase);
        let mut failures = Vec::new();
        // The colours of `KNOWN_CONTRASTS` that a page or a scene has.
        let mut known = std::collections::HashSet::new();
        let make_icons = || {
            Icons::with_sources(
                std::sync::Arc::new(|| {}),
                vec![Box::new(crate::ruwel::icons::Bundle::new(icons::APP_ICONS)), Box::new(crate::ruwel::icons::Embedded)],
            )
            .with_loader(icons::Ppm)
            .blocking()
        };
        struct Case { size: (f32, f32), scale: f32, setup: Setup }
        let mut cases: Vec<(String, Case)> = vec![];
        let mut add = |id: String, size: (f32, f32), scale: f32, setup: Setup| cases.push((id, Case { size, scale, setup }));
        // The problems of a case, and the known contrasts that it has.
        let check_case = |_: &str, &Case { size, scale, ref setup }: &Case| {
            let mut app = App::default();
            setup(&mut app);
            app.icons = Some(make_icons());
            let mut rt = crate::ruwel::fonts::runtime(app, view, size, Env::new(false, scale));
            rt.frame(0.0);
            for _ in 0..15 {
                rt.frame(1.0 / 60.0);
            }
            rt.settle_all();
            rt.frame(1.0 / 60.0);
            let mut problems = lint_runtime(&rt, size);
            let mut seen = vec![];
            if size == (720.0, 420.0) && scale == 2.0 {
                let (theirs, new): (Vec<_>, Vec<_>) = crate::ruwel::a11y_audit::low_contrasts(crate::ruwel::layout_lint::Tree::Window(rt.core()), &rt.elements()).into_iter().partition(|(_, known)| known.is_some());
                seen.extend(theirs.into_iter().filter_map(|(_, known)| known.map(|k| k.what)));
                // Another theme changes the contrast, but no name and no way of the Tab key, which take most of the time.
                if rt.state.mode == Mode::Light { problems.extend(crate::ruwel::a11y_audit::audit(&mut rt)) } else { problems.extend(new.into_iter().map(|(problem, _)| problem)) }
            }
            (problems, seen)
        };
        for size in [(720.0, 420.0), (720.0, 600.0), (960.0, 640.0)] {
            for (section, &section_name) in SECTIONS.iter().enumerate() {
                for mode in [Mode::Light, Mode::LightHeader, Mode::Dark] {
                    let id = format!("section:{section_name}/{mode:?}/{}x{}", size.0 as u32, size.1 as u32);
                    add(id, size, 2.0, Box::new(move |s| {
                        s.section = section;
                        s.mode = mode;
                    }));
                }
            }
        }
        for size in [(720.0, 420.0), (960.0, 640.0)] {
            for &(name, set) in SCENES {
                let id = format!("scene:{name}/{}x{}", size.0 as u32, size.1 as u32);
                add(id, size, 2.0, Box::new(set));
            }
        }
        // Check 1.0x display scale across every section/theme and every named scene at 720x420.
        for (section, &section_name) in SECTIONS.iter().enumerate() {
            for mode in [Mode::Light, Mode::LightHeader, Mode::Dark] {
                let id = format!("section:{section_name}/{mode:?}/720x420@1x");
                add(id, (720.0, 420.0), 1.0, Box::new(move |s| {
                    s.section = section;
                    s.mode = mode;
                }));
            }
        }
        for &(name, set) in SCENES {
            let id = format!("scene:{name}/720x420@1x");
            add(id, (720.0, 420.0), 1.0, Box::new(set));
        }
        // Check open showcase submenus, edge-flipped context menus, and all six tooltips in Light
        // and Dark at both 2.0x and 1.0x.
        for (scale, suffix) in [(2.0, ""), (1.0, "@1x")] {
            for mode in [Mode::Light, Mode::Dark] {
                add(format!("popup:menus-find-in/{mode:?}/720x420{suffix}"), (720.0, 420.0), scale, Box::new(move |s| {
                    s.section = MENUS;
                    s.mode = mode;
                    s.edit.open = true;
                    s.edit.menu.path = vec!["sc_edit_find".into(), "sc_edit_find_in".into()];
                    popup::opened(s, "sc_edit_menu");
                }));
                add(format!("popup:context-menus-edge/{mode:?}/720x420{suffix}"), (720.0, 420.0), scale, Box::new(move |s| {
                    s.section = CONTEXT_MENUS;
                    s.mode = mode;
                    s.ctx_at = Some((500.0, 270.0));
                    s.ctx_menu.path = vec!["sc_ctx_share".into()];
                    popup::opened(s, "sc_ctx_menu");
                }));
                for (i, tip) in TIPS.iter().enumerate() {
                    add(format!("popup:{}/{mode:?}/720x420{suffix}", tip.popup), (720.0, 420.0), scale, Box::new(move |s| {
                        s.section = TOOLTIPS;
                        s.mode = mode;
                        s.tips[i] = TooltipState::showing((12.0, 12.0));
                    }));
                }
            }
        }
        for ((scene_id, _), (problems, seen)) in cases.iter().zip(on_all_cores(&cases, check_case)) {
            known.extend(seen);
            for v in problems {
                if !ledger.judge(None, scene_id, &v).ok {
                    failures.push(format!(
                        "{scene_id} [{}] key={:?} display={} path={} ({:.1}pt): {}",
                        v.rule, v.element_key, v.key, v.path, v.overflow_pt, v.detail
                    ));
                }
            }
        }
        let bad_entries: Vec<String> = ledger
            .report()
            .into_iter()
            .filter(|r| r["ok"] != true)
            .map(|r| format!("{}: {}", r["id"].as_str().unwrap_or("?"), r["status"].as_str().unwrap_or("?")))
            .collect();
        let gone: Vec<&str> = crate::ruwel::a11y_audit::KNOWN_CONTRASTS.iter().map(|k| k.what).filter(|what| !known.contains(what)).collect();
        assert!(
            failures.is_empty() && bad_entries.is_empty() && gone.is_empty(),
            "showcase layout lint failed (no page has these KNOWN_CONTRASTS any more: {gone:?}):\nunallowed violations ({}):\n  {}\nbad allowed_lint.json showcase entries ({}):\n  {}",
            failures.len(),
            failures.join("\n  "),
            bad_entries.len(),
            bad_entries.join("\n  ")
        );
    }

    #[test]
    fn showcase_spec_enforces_linted_minimum_window_size() {
        let spec = showcase_spec();
        assert_eq!(spec.size, (720.0, 420.0));
        assert_eq!(spec.min_size, Some((720.0, 420.0)));
    }

    #[test]
    fn hovering_showcase_controls_keeps_layout_stable() {
        use crate::ruwel::layout_lint::lint_hover_stability;
        let make_icons = || {
            Icons::with_sources(
                std::sync::Arc::new(|| {}),
                vec![Box::new(crate::ruwel::icons::Bundle::new(icons::APP_ICONS)), Box::new(crate::ruwel::icons::Embedded)],
            )
            .with_loader(icons::Ppm)
            .blocking()
        };
        // The Icon animation page's deferred icon finishes on a worker after 1.5 s of wall-clock
        // time, not on the window's clock: on a slow machine it grew from its placeholder to its
        // result between the two looks. Every section gets the icon already finished.
        let deferred = icons::slow_icon();
        deferred.finish_now();
        assert!(deferred.is_done(), "a new deferred icon has its work");
        let mut failures = Vec::new();
        for (section, &section_name) in SECTIONS.iter().enumerate() {
            let app = App { section, icons: Some(make_icons()), deferred: deferred.clone(), ..App::default() };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (960.0, 640.0), Env::new(false, 2.0));
            // The window's animation clock stands still, so what moves by itself (the Layout page's
            // spinners and indeterminate bar) stays where it was between the two looks. Hover
            // changes still land: `settle_all` lands every track.
            rt.time_scale = 0.0;
            let settle = |rt: &mut Runtime<App>| {
                rt.frame(0.0);
                for _ in 0..4 {
                    rt.frame(1.0 / 60.0);
                }
                rt.settle_all();
                rt.frame(1.0 / 60.0);
            };
            rt.pointer_move(-100.0, -100.0);
            settle(&mut rt);
            let rest = rt.elements();
            // Skip sidebar navigation buttons after checking them on section 0 so we don't re-hover
            // the same 26 nav items on every section.
            let targets: Vec<(String, f32, f32)> = rest
                .iter()
                .filter(|e| {
                    !e.exiting
                        && !e.inert
                        && e.visible[2] > 2.0
                        && e.visible[3] > 2.0
                        && (section == 0 || !e.key.as_deref().is_some_and(|k| NAV_KEYS.contains(&k)))
                        && (matches!(
                            e.role,
                            "button"
                                | "toggle"
                                | "swatch"
                                | "sidebar-toggle"
                                | "checkbox"
                                | "switch"
                                | "radio"
                                | "segment"
                                | "combobox"
                                | "textbox"
                                | "searchbox"
                                | "slider"
                                | "spinbutton"
                                | "tab"
                                | "link"
                                | "menuitem"
                                | "option"
                                | "treeitem"
                        ) || (e.focusable && !e.scroll_axes[0] && !e.scroll_axes[1]))
                })
                .map(|e| {
                    let label = e.key.clone().unwrap_or_else(|| e.path.clone());
                    (label, e.visible[0] + e.visible[2] * 0.5, e.visible[1] + e.visible[3] * 0.5)
                })
                .collect();
            for (target, x, y) in targets {
                rt.pointer_move(x, y);
                settle(&mut rt);
                for v in lint_hover_stability(&rest, &rt.elements()) {
                    failures.push(format!("{section_name} hover {target} ({x:.1},{y:.1}): {} ({:.2}pt) {}", v.key, v.overflow_pt, v.detail));
                }
            }
        }
        assert!(failures.is_empty(), "hover layout shifts:\n  {}", failures.join("\n  "));
    }

    #[test]
    fn lists_and_speed_search_captions_stay_on_one_line_when_wide_enough() {
        let section_of = |title: &str| {
            SECTIONS.iter().position(|&s| s == title).unwrap_or_else(|| panic!("missing section {title:?}"))
        };
        for (title, needle) in [
            ("Lists", "500 rows; Shift and ⌘ (Ctrl) select many"),
            ("Speed search", "2 of 12 names match; try gcu, CU or hreq"),
            ("Speed search", "Press a row, then type: try set, vm or url"),
        ] {
            let app = App { section: section_of(title), ..App::default() };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (960.0, 640.0), Env::new(false, 2.0));
            for _ in 0..5 {
                rt.frame(1.0 / 60.0);
            }
            let cap = rt
                .elements()
                .into_iter()
                .find(|e| e.text.as_deref() == Some(needle))
                .unwrap_or_else(|| panic!("missing caption {needle:?}"));
            assert!(cap.rect[3] < 20.0, "at 960x640 {needle:?} should sit on one line, got rect {:?}", cap.rect);
        }
    }

    /// The names that a screen reader gets on two pages (#410): a field without a placeholder has a label, and an icon
    /// that only shows what the loader does is not there.
    #[test]
    fn fields_have_names_and_sample_icons_are_hidden() {
        fn node(v: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
            if v["key"] == key { return Some(v.clone()) }
            v["children"].as_array()?.iter().find_map(|c| node(c, key))
        }
        let page = |name: &str| {
            let section = SECTIONS.iter().position(|s| *s == name).unwrap();
            let mut rt = crate::ruwel::fonts::runtime(App { section, ..App::default() }, view, (960.0, 640.0), Env::new(false, 2.0));
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            rt
        };
        let fields = page("Text fields").accessibility_value();
        for (key, name) in [("tf_locked", "A disabled field"), ("tf_read_only", "A read-only field"), ("tf_warned", "A field with a warning")] {
            let field = node(&fields, key).unwrap_or_else(|| panic!("{key} is on the page"));
            assert!(field.to_string().contains(&format!("\"name\":\"{name}\"")), "{key}: {field}");
        }
        for (name, key) in [("Icons", "icons_bitmap_1x"), ("Icon keys", "icons_ppm_1x")] {
            let icons = page(name);
            assert!(icons.elements().iter().any(|e| e.key.as_deref() == Some(key)), "{key} is on the page");
            assert_eq!(node(&icons.accessibility_value(), key), None, "{key} is hidden");
        }
    }

    #[test]
    fn every_showcase_page_exposes_clean_accessibility_roles() {
        /// The text areas on the pages, by their keys: their input is multi-line on purpose.
        const TEXT_AREAS: [&str; 3] = ["tf_notes", "md_source", "bug_report.description"];
        fn check_node(case: &str, node: &serde_json::Value, bad: &mut Vec<String>) {
            if let Some(role) = node.get("role").and_then(|v| v.as_str()) {
                let key = node.get("key").and_then(|v| v.as_str()).unwrap_or("<unkeyed>");
                let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if matches!(role, "button" | "default-button") && name.trim().is_empty() {
                    bad.push(format!("{case}: unnamed {role} at {key}"));
                }
                if role == "multiline-text-input" && !TEXT_AREAS.contains(&key) {
                    bad.push(format!("{case}: multiline-text-input on single-line text_field at {key}"));
                }
            }
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for c in children { check_node(case, c, bad); }
            }
        }
        let sections = SECTIONS.iter().enumerate().map(|(section, name)| (format!("section:{name}"), Box::new(move |s: &mut App| s.section = section) as Setup));
        let cases: Vec<(String, Setup)> = sections.chain(SCENES.iter().map(|&(name, set)| (format!("scene:{name}"), Box::new(set) as Setup))).collect();
        let bad: Vec<String> = on_all_cores(&cases, |case, set| {
            let mut app = App::default();
            set(&mut app);
            let mut rt = crate::ruwel::fonts::runtime(app, view, (960.0, 640.0), Env::new(false, 2.0));
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let mut bad = vec![];
            check_node(case, &rt.accessibility_value(), &mut bad);
            bad
        }).into_iter().flatten().collect();
        assert!(bad.is_empty(), "showcase accessibility role issues:\n  {}", bad.join("\n  "));
    }

    /// The animated components of the showcase show in the inspector (#420).
    #[test]
    fn the_inspector_records_the_animated_components() {
        use crate::ruwel::inspector::{AnimatedProperty, Inspector};
        let recorded = |section: usize, click: Option<&str>| {
            let mut inspector = Inspector::enabled();
            inspector.open = true;
            let mut rt = crate::ruwel::fonts::runtime(App { section, inspector, ..App::default() }, view, (1180.0, 900.0), Env::new(false, 2.0));
            rt.poll = Some(poll);
            settle(&mut rt);
            let bridge = rt.state.inspector.bridge.clone();
            bridge.start_recording_animations();
            if let Some(key) = click { rt.click(key) }
            for _ in 0..50 {
                rt.frame(1.0 / 60.0);
                bridge.capture_if_changed(&rt, false);
            }
            bridge.stop_recording_animations().animations.clone()
        };
        let layout = recorded(LAYOUT, None);
        assert!(layout.iter().any(|a| a.repeats && a.property == AnimatedProperty::X), "the indeterminate progress bar");
        let section = recorded(ANIMATED_SECTION, Some("as_page_toggle"));
        let height = section.iter().find(|a| a.path.ends_with("as_page_advanced") && a.property == AnimatedProperty::Height).expect("the section grows");
        // The height is on whole pixels, and the tween starts and ends slowly.
        assert!((0.22..0.31).contains(&height.duration()), "{}", height.duration());
        // The boxes around it grow with it, and say nothing new.
        assert_eq!(section.iter().filter(|a| a.property == AnimatedProperty::Height).count(), 1);
    }

    #[test]
    fn ctrl_alt_click_on_showcase_opens_the_layout_inspector() {
        let app = App { inspector: crate::ruwel::inspector::Inspector::enabled(), ..App::default() };
        let mut rt = crate::ruwel::fonts::runtime(app, view, (1180.0, 680.0), Env::new(false, 2.0));
        settle(&mut rt);
        let (x, y) = rt.find("ok").expect("OK button mounted");
        crate::ruwel::inspector::ctrl_alt_click(&mut rt, x, y);
        settle(&mut rt);
        let snap = crate::ruwel::inspector::sync_runtime(&mut rt);
        settle(&mut rt);

        assert_eq!(rt.state.clicks, 0, "Ctrl+Alt+Click inspects without clicking OK");
        assert!(rt.state.inspector.open, "inspector docked panel opens");
        let sel = rt.state.inspector.resolve_selected(&snap).expect("selected node");
        assert_eq!(sel.info.key.as_deref(), Some("ok"));
        let meta = sel.meta.as_ref().expect("DefaultButton metadata");
        assert_eq!(meta.component, "DefaultButton");
        assert!(
            meta.caller.expect("caller location").file().replace('\\', "/").ends_with("showcase/mod.rs"),
            "#[track_caller] points at the showcase"
        );
        assert_eq!(snap.summary.lint_count, 0, "Buttons page reports 0 layout lint violations");

        // Parent container `box #content` stays visible directly above `DefaultButton #ok`,
        // and unrelated navigation rows (`tab #nav26`) are scrolled out of view.
        let content_path = snap.find("content").expect("content container").info.path.clone();
        let nav26_path = snap.find("nav26").expect("nav26 tab").info.path.clone();
        let content_key = crate::ruwel::inspector::tree_row_key(&content_path);
        let ok_key = crate::ruwel::inspector::tree_row_key(&sel.info.path);
        let nav26_key = crate::ruwel::inspector::tree_row_key(&nav26_path);
        let els = rt.elements();
        let content_row = els.iter().find(|e| e.key.as_deref() == Some(content_key.as_str())).unwrap();
        let ok_row = els.iter().find(|e| e.key.as_deref() == Some(ok_key.as_str())).unwrap();
        let nav26_row = els.iter().find(|e| e.key.as_deref() == Some(nav26_key.as_str())).unwrap();
        assert!(
            content_row.visible[3] >= 20.0 && content_row.rect[1] < ok_row.rect[1],
            "box #content must sit visible above DefaultButton #ok"
        );
        assert_eq!(nav26_row.visible[3], 0.0, "tab #nav26 must not appear above DefaultButton #ok");
    }

    #[test]
    #[ignore = "regenerates docs/img/inspector-spike-*.png on demand"]
    fn regenerate_inspector_spike_screenshots() {
        use crate::ruwel::icons::IconHints;
        use crate::ruwel::inspector::{DockMode, HasInspector, Inspector, wrap};
        use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
        use rune::{Key, KeyEvent, Mods, spacer};
        use std::path::Path;

        fn blocking_icons() -> Icons {
            Icons::with_sources(
                std::sync::Arc::new(|| {}),
                vec![
                    Box::new(crate::ruwel::icons::Bundle::new(icons::APP_ICONS)),
                    Box::new(crate::ruwel::icons::Embedded),
                ],
            )
            .with_loader(icons::Ppm)
            .blocking()
        }

        fn save_rt_png<S: 'static>(gpu: &Gpu, rt: &mut Runtime<S>, rel: &str) {
            let (w, h) = (
                (rt.viewport.0 * rt.env.scale).round() as u32,
                (rt.viewport.1 * rt.env.scale).round() as u32,
            );
            let format = if rt.srgb_blend() {
                OFFSCREEN_FORMAT.remove_srgb_suffix()
            } else {
                OFFSCREEN_FORMAT
            };
            let mut renderer = Renderer::new(&gpu.device, format);
            renderer.set_srgb_blend(rt.srgb_blend());
            let target = Offscreen::with_format(&gpu.device, w, h, format);
            renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
            renderer.set_spatial_nodes(rt.spatial_nodes());
            renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (w, h));
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&mut enc, &target.view, rt.clear_color());
            target.copy(&mut enc);
            renderer.submit(&gpu.queue, enc);
            let rgba = target.read(&gpu.device);
            let out_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
            write_png(&out_path, w, h, &rgba).expect("write screenshot png");
        }

        let gpu = Gpu::headless();

        // 1. Box model & guides on Showcase Buttons (Dark)
        {
            let app = App {
                mode: Mode::Dark,
                section: 0,
                icons: Some(blocking_icons()),
                inspector: Inspector::enabled(),
                ..App::default()
            };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (1180.0, 680.0), Env::new(false, 2.0));
            settle(&mut rt);
            let (x, y) = rt.find("ok").unwrap();
            crate::ruwel::inspector::ctrl_alt_click(&mut rt, x, y);
            settle(&mut rt);
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            settle(&mut rt);
            save_rt_png(&gpu, &mut rt, "docs/img/inspector-spike-box-dark.png");
        }

        // 2. State & Paint on Showcase Checkboxes (Light)
        {
            let mut insp = Inspector::enabled();
            insp.collapsed_groups.insert("layout");
            let app = App {
                mode: Mode::Light,
                section: 1,
                icons: Some(blocking_icons()),
                inspector: insp,
                ..App::default()
            };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (1180.0, 680.0), Env::new(false, 2.0));
            settle(&mut rt);
            let (x, y) = rt.find("cb_all").unwrap();
            crate::ruwel::inspector::ctrl_alt_click(&mut rt, x, y);
            settle(&mut rt);
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            settle(&mut rt);
            let (hx, hy) = rt.find("cb_all").unwrap();
            rt.pointer_move(hx, hy);
            settle(&mut rt);
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            settle(&mut rt);
            save_rt_png(&gpu, &mut rt, "docs/img/inspector-spike-state-light.png");
        }

        // 3. Open nested submenu preserved on Ctrl+Alt+Click (Dark)
        {
            let mut insp = Inspector::enabled();
            insp.collapsed_groups.insert("layout");
            let app = App {
                mode: Mode::Dark,
                section: MENUS,
                icons: Some(blocking_icons()),
                inspector: insp,
                ..App::default()
            };
            let mut rt = crate::ruwel::fonts::runtime(app, view, (1180.0, 680.0), Env::new(false, 2.0));
            settle(&mut rt);
            let (ox, oy) = rt.find("sc_edit_open").unwrap();
            rt.pointer_move(ox, oy);
            rt.pointer_down(ox, oy);
            rt.pointer_up(ox, oy);
            settle(&mut rt);
            let press_key = |rt: &mut Runtime<App>, k: Key| {
                rt.key(KeyEvent { key: k.clone(), mods: Mods::default() });
                rt.key_up(KeyEvent { key: k, mods: Mods::default() });
                settle(rt);
            };
            for _ in 0..4 {
                press_key(&mut rt, Key::Down);
            }
            press_key(&mut rt, Key::Right);
            press_key(&mut rt, Key::Down);
            let (fx, fy) = rt.find("sc_edit_find_text").unwrap();
            crate::ruwel::inspector::ctrl_alt_click(&mut rt, fx, fy);
            settle(&mut rt);
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            settle(&mut rt);
            let (hx, hy) = rt.find("sc_edit_find_text").unwrap();
            rt.pointer_move(hx, hy);
            settle(&mut rt);
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            settle(&mut rt);
            save_rt_png(&gpu, &mut rt, "docs/img/inspector-spike-popup-dark.png");
        }

        // 4. Bottom-docked `:lint` audit with separate error + warning severity counts (Dark)
        {
            struct LintScene {
                ix: Ix,
                insp: Inspector,
                project_name: TextEdit,
                auto_build: bool,
                icons: Icons,
            }
            impl HasIx for LintScene {
                fn ix(&self) -> &Ix {
                    &self.ix
                }
                fn ix_mut(&mut self) -> &mut Ix {
                    &mut self.ix
                }
            }
            impl HasInspector for LintScene {
                fn inspector(&self) -> &Inspector {
                    &self.insp
                }
                fn inspector_mut(&mut self) -> &mut Inspector {
                    &mut self.insp
                }
            }
            fn lint_view(s: &LintScene, cx: &mut Cx<LintScene>) -> El {
                let t = Theme::dark();
                let scale = cx.env().scale;
                let hints = IconHints::int_ui(true);
                wrap(s, cx, &t, |s, _| {
                    view_pass(|| {
                        let gear = s
                            .icons
                            .icon_themed("expui/general/settings.svg", &hints, 16.0, scale)
                            .size(16.0, 16.0);
                        col()
                            .key("settings_root")
                            .w_full()
                            .h_full()
                            .padding(28.0)
                            .gap(16.0)
                            .fill(t.global_colors.panel_background)
                            .child(
                                text("Project Settings")
                                    .font(H1)
                                    .rounded_lines().text_box_trim(rune::TextBoxTrim::Both)
                                    .color(t.content_color),
                            )
                            .child(
                                row()
                                    .gap(16.0)
                                    .center_y()
                                    .child(row().w(180.0).child(text_field::<LintScene>(
                                        s,
                                        &t,
                                        "tf_proj",
                                        &s.project_name,
                                        "Project name",
                                        true,
                                        |s| &mut s.project_name,
                                    )))
                                    .child(checkbox(
                                        s,
                                        &t,
                                        &s.icons,
                                        scale,
                                        "cb_auto",
                                        "Build automatically",
                                        s.auto_build,
                                        true,
                                        |s| s.auto_build = !s.auto_build,
                                    )),
                            )
                            .child(
                                col()
                                    .key("settings_card")
                                    .w(470.0)
                                    .padding(16.0)
                                    .gap(16.0)
                                    .radius(6.0)
                                    .border(1.0, t.global_colors.borders.normal)
                                    .child(
                                        row()
                                            .w_full()
                                            .center_y()
                                            .child(
                                                row()
                                                    .key("status_chip")
                                                    .w(84.0)
                                                    .h(20.0)
                                                    .center_y()
                                                    .child(
                                                        text("Indexing workspace dependencies...")
                                                            .key("overflow_label")
                                                            .font(t.body())
                                                            .rounded_lines().text_box_trim(rune::TextBoxTrim::Both)
                                                            .single_line()
                                                            .color(t.content_color),
                                                    ),
                                            )
                                            .child(spacer())
                                            .child(
                                                row()
                                                    .key("unnamed_icon_btn")
                                                    .role("button")
                                                    .focusable(true)
                                                    .size(24.0, 24.0)
                                                    .radius(4.0)
                                                    .border(1.0, t.global_colors.borders.normal)
                                                    .center()
                                                    .child(gear),
                                            ),
                                    )
                                    .child(
                                        row()
                                            .gap(8.0)
                                            .child(button(
                                                s,
                                                &t,
                                                "btn_apply",
                                                "Apply",
                                                ButtonKind::Default,
                                                true,
                                                |_| {},
                                            ))
                                            .child(button(
                                                s,
                                                &t,
                                                "btn_cancel",
                                                "Cancel",
                                                ButtonKind::Outlined,
                                                true,
                                                |_| {},
                                            )),
                                    ),
                            )
                    })
                })
            }

            let mut insp = Inspector::enabled();
            insp.open = true;
            insp.dock = DockMode::Bottom;
            insp.dock_size = 300.0;
            insp.filter = TextEdit::new(":lint");
            insp.selected_path = Some("overflow_label".to_owned());
            let state = LintScene {
                ix: Ix::tracking_activation(),
                insp,
                project_name: TextEdit::new("ruwel-intui"),
                auto_build: true,
                icons: blocking_icons(),
            };
            let mut rt =
                crate::ruwel::fonts::runtime(state, lint_view, (1180.0, 680.0), Env::new(false, 2.0));
            for _ in 0..8 {
                rt.frame(1.0 / 60.0);
            }
            let _ = crate::ruwel::inspector::sync_runtime(&mut rt);
            for _ in 0..5 {
                rt.frame(1.0 / 60.0);
            }
            save_rt_png(&gpu, &mut rt, "docs/img/inspector-spike-lint-dark.png");
        }
    }

    #[test]
    fn leaving_media_for_tooltips_or_got_it_pauses_playback() {
        let waker: rune::Waker = std::sync::Arc::new(|| {});
        let mut app = App {
            section: MEDIA,
            waker: Some(waker.clone()),
            media: Some(media::MediaState::new(waker)),
            ..App::default()
        };
        let mut tx = rune::Tx::default();
        // On platforms without a native desktop Player backend (Linux before #676 merges),
        // `video::unsupported::created` marks the player Failed immediately so `play()` is a no-op.
        if matches!(app.media.as_ref().unwrap().player.state(), rune::PlayerState::Failed(_)) {
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            panic!("expected native desktop video playback to open cleanly");
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            return;
        }
        for target in [TOOLTIPS, GOT_IT] {
            app.section = MEDIA;
            app.media.as_ref().unwrap().player.play();
            assert!(app.media.as_ref().unwrap().player.is_playing());
            app.section = target;
            let _ = poll(&mut app, 0.0, &mut tx);
            assert!(
                !app.media.as_ref().unwrap().player.is_playing(),
                "leaving Media for section {target} must pause playback"
            );
        }
    }
}

