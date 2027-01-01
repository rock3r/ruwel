//! The settings of an app in a dialog, as in IntelliJ IDEA: a tree of pages with a search, and one page at the right. What
//! the user changes waits for OK or Apply. See `docs/settings.md`.
use std::collections::{HashMap, HashSet};

use rune::{Cx, El, Key, KeyEvent, LiveRegion, Mods, TextEdit, Tx, col, el, row, text};
use ruwel::{
    BannerIcon, BannerKind, ButtonKind, HasIx, HasScrolls, IconHints, Icons, ListComboBoxProps, ListComboState, Orientation, Panes, ScrollKeys, SearchKeys, SearchTextField, SplitKeys, Theme,
    button::button_tx,
    checkbox_with,
    dialog::{self, DialogSpec, PADDING, dialog_popups, dialog_view},
    divider, horizontal_split_layout,
    icons::AllIconsKeys,
    inline_banner,
    link::link_with_style,
    list_combo_box, list_combo_box_popup,
    list_selection::{self, Bindings, ListKey, ListSelection, SelectionMode},
    scrollable_container::scrollbar_content_safe_padding,
    text_field::{Outline, TextField},
    theme::{AppTexts, SharedAppTexts, TextStyle},
    tree::{self, Click, ClickHolder, TreeKeyName, TreeRow},
    vertically_scrollable_container,
    wrapping::wrapping_text,
};
use ruwel_app_core::{
    flags::{Flags, Kind, State, Value},
    settings::{Draft, Found, Page, Pages},
};

use crate::{registry, texts::{fill, fill_count}};

/// The key of the dialog. The other parts have keys that start with it.
pub const SETTINGS: &str = "settings";
/// The search field.
pub const SEARCH: &str = "settings.search";
/// The tree of the pages.
pub const TREE: &str = "settings.tree";
/// The page at the right, without its title.
pub const PAGE: &str = "settings.page";
/// The link that takes back the changes on the page.
pub const RESET: &str = "settings.reset";
pub const CANCEL: &str = "settings.cancel";
pub const APPLY: &str = "settings.apply";
pub const OK: &str = "settings.ok";
const PROBLEM: &str = "settings.problem";

/// The size of the dialog's content, in a window that is large enough. IntelliJ IDEA starts with 900 by 700 too.
const SIZE: (f32, f32) = (900.0, 580.0);
const MIN_SIZE: (f32, f32) = (480.0, 200.0);
/// The part of the window's height that is for the title, the buttons and the space around the dialog.
const AROUND: f32 = 170.0;
/// The space for the labels before the fields, so that short ones have their fields in a line.
const LABELS: f32 = 120.0;
/// The width of the widest control, a field for a text.
const FIELD: f32 = 260.0;
/// The smallest widths of the tree and of the page.
const MIN_PANES: (f32, f32) = (150.0, 280.0);

/// The key of a page in the tree.
pub fn row_key(page: &str) -> String { format!("{TREE}.{page}") }
/// The key of the control of an option.
pub fn option_key(option: &str) -> String { format!("settings.option.{option}") }
/// The key of the list that the control of a choice opens.
pub fn choices_key(option: &str) -> String { format!("settings.choices.{option}") }
/// The key around an option, which has the frame when the search finds the option.
fn mark_key(option: &str) -> String { format!("settings.mark.{option}") }

/// What the app does for a page with state of its own, such as the keymap. The dialog draws such a page in all the space at
/// the right, without scrolling it.
pub struct OwnPage<S> {
    pub is_changed: fn(&S) -> bool,
    /// Saves the changes, or says why not, in the language of the app. After an error, the page must still have them.
    pub apply: fn(&mut S) -> Result<(), String>,
    /// Takes back the changes. It also runs when the dialog opens.
    pub reset: fn(&mut S),
}
impl<S> Clone for OwnPage<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for OwnPage<S> {}

/// What the app keeps for the dialog, open or closed. A window can have one.
pub struct Settings<S> {
    /// The app reads its settings here too.
    pub flags: Flags,
    pages: Pages,
    own: HashMap<String, OwnPage<S>>,
    open: bool,
    /// The changes in the text fields and checkboxes. [`draft`](Self::draft) has the choices too.
    typed: Draft,
    fields: HashMap<&'static str, TextEdit>,
    choices: HashMap<&'static str, ListComboState>,
    search: TextEdit,
    found: Option<Found>,
    /// The page at the right.
    page: String,
    /// The page to go back to when the search ends.
    chosen: String,
    /// The pages that show what is under them, when there is no search. A search opens all, except `closed`.
    opened: HashSet<String>,
    closed: HashSet<String>,
    tree_focused: bool,
    clicks: ClickHolder,
    /// How much of the width the tree has.
    split: f32,
    /// Why the last OK or Apply didn't work.
    problem: Option<Problem>,
    hide_warning: bool,
}

enum Problem {
    /// A setting can't have its value. The last text is the reason of [`Kind::parse`].
    Wrong(&'static str, Kind, String),
    NotSaved(String),
    /// The title of a page of the app, and why it refuses.
    Page(String, String),
}
impl Problem {
    fn text(&self, app: &AppTexts) -> String {
        let texts = &app.settings;
        match self {
            Self::Wrong(setting, kind, reason) => registry::must_be(app, &texts.setting_must_be, setting, kind, reason),
            Self::NotSaved(why) => fill(&texts.not_saved, &[("why", why)]),
            Self::Page(page, why) => fill(&texts.page_not_saved, &[("page", page), ("why", why)]),
        }
    }
}

type Get<S> = fn(&S) -> &Settings<S>;
type GetMut<S> = fn(&mut S) -> &mut Settings<S>;

impl<S> Settings<S> {
    /// The first page is the one that the dialog shows first. Later it shows the last page that the user was on.
    pub fn new(flags: Flags, pages: Pages) -> Self {
        let page = pages.iter().next().map(|page| page.id().to_owned()).unwrap_or_default();
        let opened = pages.under(None).map(|page| page.id().to_owned()).collect();
        let mut this = Self {
            flags, pages, own: HashMap::new(), open: false, typed: Draft::default(), fields: HashMap::new(), choices: HashMap::new(), search: TextEdit::default(), found: None,
            chosen: page.clone(), page, opened, closed: HashSet::new(), tree_focused: false, clicks: ClickHolder::default(), split: 0.27, problem: None, hide_warning: false,
        };
        this.fill(Draft::default());
        this
    }

    /// Says what the app does for one of the pages.
    ///
    /// # Panics
    /// When there is no page with the id, because the dialog would never save what the user changes there.
    pub fn own_page(mut self, id: impl Into<String>, page: OwnPage<S>) -> Self {
        let id = id.into();
        assert!(self.pages.get(&id).is_some(), "the settings have no page `{id}`");
        self.own.insert(id, page);
        self
    }

    pub fn is_open(&self) -> bool { self.open }

    /// The pages with a change that is not saved.
    fn changed_pages(&self, s: &S, draft: &Draft) -> HashSet<&str> {
        let is_changed = |page: &&Page| page.options().iter().any(|option| draft.is_changed(option.id())) || self.own.get(page.id()).is_some_and(|own| (own.is_changed)(s));
        self.pages.iter().filter(is_changed).map(Page::id).collect()
    }

    /// Forgets the changes that are not in `draft`, and shows it in the controls.
    fn fill(&mut self, draft: Draft) {
        for state in self.flags.iter() {
            let (id, text) = (state.info().id, draft.text(state));
            match state.info().kind {
                Kind::Bool(_) => {}
                Kind::Integer { .. } | Kind::Text(_) => {
                    let field = self.fields.entry(id).or_default();
                    // The caret stays in a field that has the text already.
                    if field.text != text { field.replace_text(text) }
                }
                Kind::Choice { choices, .. } => {
                    let combo = self.choices.entry(id).or_default();
                    (combo.open, combo.selected) = (false, choices.iter().position(|choice| *choice == text).unwrap_or_default());
                }
            }
        }
        self.typed = draft;
    }

    /// All changes. A combo box only keeps what is selected in it, so its change is not in `typed`.
    fn draft(&self) -> Draft {
        let mut draft = self.typed.clone();
        for (id, combo) in &self.choices {
            if let Some(Kind::Choice { choices, .. }) = self.flags.state(id).map(|state| state.info().kind) && let Some(choice) = choices.get(combo.selected) { draft.set(&self.flags, id, choice) }
        }
        draft
    }

    /// The options of a page that are flags.
    fn states<'a>(&'a self, page: &'a Page) -> impl Iterator<Item = &'a State> { page.options().iter().filter_map(|option| self.flags.state(option.id())) }

    fn reset(&mut self, page: &str) {
        let mut draft = self.draft();
        if let Some(page) = self.pages.get(page) { for option in page.options() { draft.reset(option.id()) } }
        self.fill(draft);
    }

    /// The pages that the tree shows now.
    fn rows(&self) -> Vec<TreeRow<'_>> {
        let mut rows: Vec<TreeRow> = Vec::new();
        // The depth of a closed page, while the pages are under it.
        let mut hidden = None;
        for page in self.pages.iter().filter(|page| self.found.as_ref().is_none_or(|found| found.shows(page.id()))) {
            let depth = self.pages.above(page.id()).count();
            if hidden.is_some_and(|above| depth > above) { continue }
            let node = self.pages.under(Some(page.id())).any(|page| self.found.as_ref().is_none_or(|found| found.shows(page.id())));
            let open = node && if self.found.is_some() { !self.closed.contains(page.id()) } else { self.opened.contains(page.id()) };
            hidden = (node && !open).then_some(depth);
            rows.push(TreeRow { key: page.id(), label: page.title(), depth, node, open });
        }
        rows
    }

    fn toggle(&mut self, page: &str, tx: &mut Tx) {
        let set = if self.found.is_some() { &mut self.closed } else { &mut self.opened };
        tree::toggle(set, page);
        // The current page always has a row.
        if !self.rows().iter().any(|row| row.key == self.page) && self.pages.above(&self.page).any(|above| above.id() == page) { self.choose(page, tx) }
    }

    /// The user goes to a page.
    fn choose(&mut self, page: &str, tx: &mut Tx) {
        self.chosen = page.to_owned();
        self.show(page, tx);
    }

    fn show(&mut self, page: &str, tx: &mut Tx) {
        tx.instant();
        self.place(page);
        tx.scroll_into_view_in(TREE, row_key(page));
        self.reveal(tx);
    }

    /// Makes the page the current one, and opens what is above it.
    fn place(&mut self, page: &str) {
        self.page = page.to_owned();
        for above in self.pages.above(page) {
            self.opened.insert(above.id().to_owned());
            self.closed.remove(above.id());
        }
    }

    /// Scrolls to the first option that the search found.
    fn reveal(&self, tx: &mut Tx) {
        let Some((page, found)) = self.pages.get(&self.page).zip(self.found.as_ref()) else { return };
        if let Some(option) = page.options().iter().find(|option| found.has_option(option.id())) { tx.scroll_center_unless_visible_in_instant(PAGE, mark_key(option.id())) }
    }

    /// Looks for what is in the search field. Returns the page to show then.
    fn look(&mut self) -> String {
        self.found = self.pages.find(&self.search.text);
        self.closed.clear();
        let Some(found) = &self.found else { return self.chosen.clone() };
        // The page of now stays when it is a match too.
        found.pages().iter().find(|page| **page == self.page).or(found.pages().first()).unwrap_or(&self.page).clone()
    }

    fn find(&mut self, app: &AppTexts, tx: &mut Tx) {
        let page = self.look();
        if let Some(found) = &self.found {
            tx.announce(match found.pages().len() { 0 => app.settings.no_settings.to_string(), count => fill_count(app, &app.settings.pages_found, count as u64, &[]) }, LiveRegion::Polite);
        }
        self.show(&page, tx);
    }

    fn end_search(&mut self, app: &AppTexts, tx: &mut Tx) {
        self.search.replace_text("");
        self.find(app, tx);
    }

    /// Moves in the tree.
    fn tree_key(&mut self, k: &KeyEvent, tx: &mut Tx) -> bool {
        if k.mods != Mods::NONE { return false }
        let name = match k.key {
            Key::Up => TreeKeyName::List(ListKey::Up), Key::Down => TreeKeyName::List(ListKey::Down), Key::Home => TreeKeyName::List(ListKey::Home), Key::End => TreeKeyName::List(ListKey::End),
            Key::Left => TreeKeyName::Left, Key::Right => TreeKeyName::Right,
            _ => return false,
        };
        let rows = self.rows();
        let mut open: HashSet<String> = rows.iter().filter(|row| row.open).map(|row| row.key.to_owned()).collect();
        let before = open.clone();
        let mut selection = ListSelection::of(&[&self.page], rows.iter().position(|row| row.key == self.page));
        tree::key_down(&rows, &mut open, &mut selection, SelectionMode::Single, Bindings::host(), name, list_selection::Mods::default(), 1);
        let to = selection.anchor.and_then(|i| rows.get(i)).map(|row| row.key.to_owned());
        let toggled = open.symmetric_difference(&before).next().cloned();
        match (toggled, to) { (Some(page), _) => { tx.instant(); self.toggle(&page, tx) } (_, Some(page)) => self.choose(&page, tx), _ => {} }
        true
    }

    fn fail(&mut self, problem: Problem, app: &AppTexts, tx: &mut Tx) {
        tx.announce(problem.text(app), LiveRegion::Assertive);
        self.problem = Some(problem);
    }

    /// Goes to the page with a problem, also when the search doesn't show it.
    fn go_to_problem(&mut self, page: &str, problem: Problem, app: &AppTexts, tx: &mut Tx) {
        if self.found.as_ref().is_some_and(|found| !found.shows(page)) { self.end_search(app, tx) }
        self.choose(page, tx);
        self.fail(problem, app, tx);
    }
}

/// Opens the dialog, from the handler of a menu item or a button.
pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut Settings<S>) {
    if get_mut(s).open { return }
    for own in get_mut(s).own.values().copied().collect::<Vec<_>>() { (own.reset)(s) }
    let settings = get_mut(s);
    (settings.open, settings.problem) = (true, None);
    // The app can have changed its flags.
    settings.fill(Draft::default());
    dialog::opened(s, SETTINGS);
}

/// [`open`], with a text in the search, for a link to an option from another part of the app.
pub fn open_with_search<S: HasIx>(s: &mut S, search: &str, get_mut: impl Fn(&mut S) -> &mut Settings<S>) {
    open(s, &get_mut);
    let settings = get_mut(s);
    settings.search.replace_text(search);
    let page = settings.look();
    settings.place(&page);
}

fn close<S: HasIx>(s: &mut S, get_mut: GetMut<S>, tx: &mut Tx) {
    let settings = get_mut(s);
    (settings.open, settings.found) = (false, None);
    settings.search = TextEdit::default();
    settings.page = settings.chosen.clone();
    settings.fill(Draft::default());
    dialog::closed(s, tx)
}

/// Saves the changes of all pages. Returns whether there is nothing left to save.
fn apply<S>(s: &mut S, get_mut: GetMut<S>, app: &AppTexts, tx: &mut Tx) -> bool {
    let settings = get_mut(s);
    settings.problem = None;
    let mut draft = settings.draft();
    let wrong = settings.pages.iter().find_map(|page| {
        let (state, reason) = settings.states(page).find_map(|state| Some((state, draft.value(state).err()?)))?;
        Some((page.id().to_owned(), state.info().id, Problem::Wrong(state.info().title, state.info().kind, reason)))
    });
    if let Some((page, option, problem)) = wrong {
        settings.go_to_problem(&page, problem, app, tx);
        tx.focus_when_shown(option_key(option), true);
        return false;
    }
    if let Err(error) = draft.apply(&mut settings.flags) {
        settings.fail(Problem::NotSaved(error.to_string()), app, tx);
        return false;
    }
    settings.fill(draft);
    let own: Vec<(String, String, OwnPage<S>)> = settings.pages.iter().filter_map(|page| Some((page.id().to_owned(), page.title().to_owned(), *settings.own.get(page.id())?))).collect();
    for (id, title, page) in own {
        if !(page.is_changed)(s) { continue }
        if let Err(error) = (page.apply)(s) {
            get_mut(s).go_to_problem(&id, Problem::Page(title, error), app, tx);
            return false;
        }
    }
    true
}

/// The dialog, for the root of the window, or `None` while it is closed. `page` draws the page with the id that it gets:
/// [`PageUi::options`] draws all of its options. The dialog is a window of its own, so a control of the page is made from the
/// [`PageUi::state`] and the [`PageUi::cx`] of that moment. Put [`settings_popups`] after the dialog.
#[allow(clippy::too_many_arguments)]
pub fn settings_dialog<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: fn(&S) -> &Settings<S>, get_mut: fn(&mut S) -> &mut Settings<S>, page: impl Fn(&PageUi<S>, &str) -> El + 'static,
) -> Option<El> {
    let settings = get(s);
    if !settings.open { return None }
    let window = cx.window_size();
    let (width, height) = ((window.0 - 2.0 * PADDING).clamp(MIN_SIZE.0, SIZE.0), (window.1 - AROUND).clamp(MIN_SIZE.1, SIZE.1));
    // With the space around the options and the scrollbar.
    let page_width = (width * (1.0 - settings.split)).max(MIN_PANES.1);
    let stacked = page_width < LABELS + 8.0 + FIELD + 48.0;
    // A text field with the focus gives this key only to a preview.
    let keys = move |content: El| content.on_key_preview(move |_: &mut S, k, tx| {
        let search = k.is_command('f') && !k.mods.shift && !k.mods.alt;
        if search { tx.focus(SEARCH, true) }
        search
    });
    let texts = &t.texts.app.settings;
    let app = t.texts.app.clone();
    let leave = move |s: &mut S, tx: &mut Tx| {
        let settings = get_mut(s);
        if settings.search.text.is_empty() { close(s, get_mut, tx) } else { settings.end_search(&app, tx) }
    };
    let (for_body, for_buttons, icons) = (t.clone(), t.clone(), icons.clone());
    let buttons = move |s: &S, _: &Cx<S>| {
        let t = &for_buttons;
        let texts = &t.texts.app.settings;
        let (for_apply, for_ok) = (t.texts.app.clone(), t.texts.app.clone());
        let can_apply = !get(s).changed_pages(s, &get(s).draft()).is_empty();
        vec![
            button_tx(s, t, CANCEL, texts.cancel.clone(), ButtonKind::Outlined, true, move |s: &mut S, tx: &mut Tx| close(s, get_mut, tx)),
            button_tx(s, t, APPLY, texts.apply.clone(), ButtonKind::Outlined, can_apply, move |s: &mut S, tx: &mut Tx| {
                // The button is disabled now.
                if apply(s, get_mut, &for_apply, tx) { tx.focus(OK, tx.by_keys()) }
            }),
            button_tx(s, t, OK, texts.ok.clone(), ButtonKind::Default, true, move |s: &mut S, tx: &mut Tx| if apply(s, get_mut, &for_ok, tx) { close(s, get_mut, tx) }).default_button(),
        ]
    };
    let body = move |s: &S, cx: &Cx<S>| {
        let (t, settings) = (&for_body, get(s));
        let texts = &t.texts.app.settings;
        let ui = PageUi { s, cx, t, icons: &icons, scale: cx.env().scale, get, get_mut, draft: settings.draft(), stacked, app: t.texts.app.clone() };
        let changed = settings.changed_pages(s, &ui.draft);
        let panes = Panes { first: tree_side(&ui, cx, &changed), second: page_side(&ui, cx, &changed, &page), first_min: Some(MIN_PANES.0), second_min: Some(MIN_PANES.1) };
        let keys = SplitKeys { container: "settings.split", handle: "settings.split.handle", label: texts.resize_pages.clone() };
        let split = horizontal_split_layout(cx, t, ui.scale, keys, settings.split, move |s: &mut S, split| get_mut(s).split = split, panes);
        col().w_full().h(height).gap(8.0)
            .child(split.w_full().grow(1.0).border(1.0, t.global_colors.borders.normal))
            .children(ui.warning())
            .children(ui.problem())
    };
    Some(dialog_view(s, cx, t, DialogSpec::new(SETTINGS, texts.title.clone(), width).around(keys), leave, body, buttons))
}

/// The open lists of the dialog, for the root of the window after the dialog, or `None` while the dialog is closed. `own`
/// builds the popups of the pages that the app draws. Each popup is a native window.
pub fn settings_popups<S: HasIx + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, get: fn(&S) -> &Settings<S>, get_mut: fn(&mut S) -> &mut Settings<S>, own: impl FnOnce() -> Vec<El>,
) -> Option<El> {
    let settings = get(s);
    settings.open.then(|| dialog_popups(cx, SETTINGS, || {
        let open = settings.choices.iter().filter(|(_, combo)| combo.open);
        let lists = open.filter_map(|(id, _)| Some(list_combo_box_popup(s, cx, t, choices(settings.flags.state(id)?, get, get_mut)?)));
        lists.chain(own()).collect()
    }))
}

#[allow(clippy::type_complexity)]
fn choices<S: 'static>(
    state: &State, get: Get<S>, get_mut: GetMut<S>,
) -> Option<ListComboBoxProps<S, impl Fn(&S) -> &ListComboState + Copy + 'static, impl Fn(&mut S) -> &mut ListComboState + Copy + 'static>> {
    let Kind::Choice { choices, .. } = state.info().kind else { return None };
    let id = state.info().id;
    let items = choices.iter().copied().collect();
    Some(ListComboBoxProps::keyed(option_key(id), choices_key(id), true, items, move |s: &S| &get(s).choices[id], move |s: &mut S| get_mut(s).choices.entry(id).or_default()))
}

fn bold(t: &Theme) -> TextStyle { TextStyle { font_weight: 700.0, ..t.default_text_style.clone() } }

/// The search and the tree.
fn tree_side<S: HasIx + HasScrolls + 'static>(ui: &PageUi<S>, cx: &Cx<S>, changed: &HashSet<&str>) -> El {
    let &PageUi { s, t, icons, scale, get, get_mut, .. } = ui;
    let (settings, texts) = (get(s), &t.texts.app.settings);
    let rows = settings.rows();
    let (for_search, for_typed) = (ui.app.clone(), ui.app.clone());
    let keys = SearchKeys { field: SEARCH, clear: "settings.search.clear", history: "settings.search.search_history" };
    let mut search = SearchTextField::new(keys).label(texts.search.clone()).placeholder(texts.placeholder.clone()).decorated(true).error(settings.found.as_ref().is_some_and(|found| found.pages().is_empty()))
        .on_edit(move |s: &mut S| &mut get_mut(s).search)
        .on_change(move |s: &mut S, _, tx| get_mut(s).find(&for_search, tx))
        .on_fallback_key(move |s: &mut S, k, tx| matches!(k.key, Key::Up | Key::Down) && get_mut(s).tree_key(k, tx));
    let current = rows.iter().any(|row| row.key == settings.page).then(|| row_key(&settings.page));
    if let Some(key) = &current { search = search.active_descendant(key.clone()) }
    let content = if rows.is_empty() {
        row().w_full().justify_center().pt(12.0).child(text(texts.no_settings.clone()).font(t.body()).color(t.global_colors.text.info))
    } else {
        col().w_full().children(rows.iter().map(|row| tree_row(ui, row, changed.contains(row.key))))
    };
    let bars = ScrollKeys { container: "settings.tree.view".into(), content: "settings.tree.content".into(), scrollbar: "settings.tree.scrollbar".into() };
    let mut tree = col().key(TREE).role("tree").label(texts.pages.clone()).w_full().grow(1.0).min_h(0.0).focusable(true).no_focus_ring()
        .chain_on_focus_change(move |s: &mut S, focused, tx| { tx.instant(); get_mut(s).tree_focused = focused; })
        .on_key(move |s: &mut S, k, tx| {
            // What the user types goes to the search, as in IntelliJ IDEA.
            let (Key::Text(typed), false) = (&k.key, k.mods.cmd || k.mods.ctrl || k.mods.alt) else { return get_mut(s).tree_key(k, tx) };
            if typed.trim().is_empty() { return false }
            let settings = get_mut(s);
            settings.search.insert(typed);
            settings.find(&for_typed, tx);
            tx.focus(SEARCH, true);
            true
        })
        .child(vertically_scrollable_container(s, cx, t, scale, bars, &t.scrollbar.system_style(cx), content).w_full().h_full());
    if let Some(key) = current { tree = tree.active_descendant(key) }
    col().w_full().h_full().min_h(0.0)
        .child(row().w_full().padding(6.0).child(search.view(s, t, icons, scale, &settings.search).grow(1.0).min_w(0.0)))
        .child(tree)
}

fn tree_row<S: HasIx + HasScrolls + 'static>(ui: &PageUi<S>, page: &TreeRow, changed: bool) -> El {
    let &PageUi { s, t, icons, scale, get, get_mut, .. } = ui;
    let (settings, style) = (get(s), &t.lazy_tree);
    let (metrics, item) = (&style.metrics, &style.metrics.simple_list_item_metrics);
    let selected = settings.page == page.key;
    let wrong = settings.pages.get(page.key).is_some_and(|page| settings.states(page).any(|state| ui.draft.value(state).is_err()));
    let color = match style.colors.content_for(selected, settings.tree_focused) {
        Some(color) if selected => color,
        _ if wrong => t.global_colors.text.error,
        // As in IntelliJ IDEA, the name of a page with changes is blue.
        _ if changed => t.link.colors.content,
        color => color.unwrap_or(t.content_color),
    };
    let font = if page.depth == 0 { bold(t).to_rune() } else { t.body() };
    // A page without others under it keeps the space of the arrow, so that the names are in a line.
    let mut arrow = el().size(16.0, 16.0);
    if page.node {
        let icon = if page.open { &style.icons.chevron_expanded } else { &style.icons.chevron_collapsed };
        let id = page.key.to_owned();
        arrow = arrow.key(format!("{}.arrow", row_key(page.key))).a11y_hidden().focusable(false).preserve_focus_on_press(true)
            .child(icons.icon_themed(icon.new_ui_path, &IconHints::int_ui(t.is_dark), 16.0, scale).size(16.0, 16.0))
            .on_press(move |s: &mut S, tx: &mut Tx| { tx.instant(); tx.focus(TREE, false); get_mut(s).toggle(&id, tx) });
    }
    let mut line = row().w_full().h_full().center_y().gap(metrics.chevron_content_gap)
        .pl(item.inner_padding.start + page.depth as f32 * metrics.indent_size).pr(item.inner_padding.end)
        .child(arrow)
        .child(text(page.label.to_owned()).font(font).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(color).min_w(0.0));
    if let Some(fill) = style.colors.background_for(selected, settings.tree_focused) {
        let inner = metrics.element_min_height - item.outer_padding.top - item.outer_padding.bottom;
        line = line.fill(fill).radius(item.selection_background_corner_size.resolve(inner, inner));
    }
    let (id, node) = (page.key.to_owned(), page.node);
    let mut whole = row().key(row_key(page.key)).role("treeitem").label(page.label.to_owned()).a11y_selected(selected).level(page.depth as u32 + 1)
        .w_full().h(metrics.element_min_height).pl(item.outer_padding.start).pr(item.outer_padding.end).pt(item.outer_padding.top).pb(item.outer_padding.bottom)
        .focusable(false).preserve_focus_on_press(true)
        .on_press(move |s: &mut S, tx: &mut Tx| {
            tx.focus(TREE, false);
            let settings = get_mut(s);
            settings.choose(&id, tx);
            if settings.clicks.click(&id, tx.clock()) == Click::Double && node { settings.toggle(&id, tx) }
        })
        .child(line);
    if page.node { whole = whole.expanded(page.open) }
    let texts = &t.texts.app.settings;
    if wrong { whole = whole.description(texts.wrong.clone()) } else if changed { whole = whole.description(texts.changed.clone()) }
    whole
}

/// The title of the page, and the page.
fn page_side<S: HasIx + HasScrolls + 'static>(ui: &PageUi<S>, cx: &Cx<S>, changed: &HashSet<&str>, page: impl FnOnce(&PageUi<S>, &str) -> El) -> El {
    let &PageUi { s, t, scale, get, get_mut, .. } = ui;
    let (settings, texts) = (get(s), &t.texts.app.settings);
    let Some(now) = settings.pages.get(&settings.page) else { return el() };
    let title = settings.pages.above(now.id()).chain([now]).map(Page::title).collect::<Vec<_>>().join(" › ");
    let id = now.id().to_owned();
    let reset = changed.contains(now.id()).then(|| link_with_style(s, t, &t.link, scale, RESET, texts.reset.clone(), true, move |s: &mut S, tx: &mut Tx| {
        let settings = get_mut(s);
        settings.problem = None;
        settings.reset(&id);
        let own = settings.own.get(&id).copied();
        if let Some(own) = own { (own.reset)(s) }
        // The link is gone now.
        tx.focus(TREE, false);
    }).label(texts.reset_page.clone()));
    let title = row().w_full().gap(12.0).items_start().justify_between().pl(16.0).pr(16.0).pt(11.0).pb(10.0)
        .child(wrapping_text(&bold(t), scale, title).key("settings.title").role("heading").color(t.content_color).grow(1.0).min_w(0.0))
        .children(reset);
    let content = page(ui, now.id());
    let content = if settings.own.contains_key(now.id()) { col().key(PAGE).w_full().grow(1.0).min_h(0.0).child(content) } else {
        let bar = t.scrollbar.system_style(cx);
        // Each page has a place of its own to scroll to.
        let keys = ScrollKeys { container: format!("{PAGE}.view.{}", now.id()).into(), content: format!("{PAGE}.content.{}", now.id()).into(), scrollbar: format!("{PAGE}.scrollbar.{}", now.id()).into() };
        let content = col().key(format!("{PAGE}.options.{}", now.id())).on_mount(move |s: &mut S, tx| get_mut(s).reveal(tx)).w_full().pl(16.0).pr(16.0 + scrollbar_content_safe_padding(&bar)).pt(10.0).pb(16.0).child(content);
        col().key(PAGE).w_full().grow(1.0).min_h(0.0).child(vertically_scrollable_container(s, cx, t, scale, keys, &bar, content).w_full().h_full())
    };
    col().w_full().h_full().min_h(0.0).child(title).child(divider(t, Orientation::Horizontal).w_full()).child(content)
}

/// What draws the options of a page.
pub struct PageUi<'a, S: 'static> {
    s: &'a S,
    cx: &'a Cx<S>,
    t: &'a Theme,
    icons: &'a Icons,
    scale: f32,
    get: Get<S>,
    get_mut: GetMut<S>,
    draft: Draft,
    /// Whether the page is so narrow that a label is above its control.
    stacked: bool,
    /// For what a screen reader says after a key or a press.
    app: SharedAppTexts,
}

impl<S: HasIx + 'static> PageUi<'_, S> {
    /// The app's state, as it is when the page is drawn.
    pub fn state(&self) -> &S { self.s }

    /// The context of the dialog, which is a window of its own.
    pub fn cx(&self) -> &Cx<S> { self.cx }

    pub fn theme(&self) -> &Theme { self.t }

    /// All options of a page, in their order. For a page without options, links to the pages under it.
    pub fn options(&self, page: &str) -> El {
        let settings = (self.get)(self.s);
        let options = settings.pages.get(page).map(Page::options).unwrap_or_default();
        if !options.is_empty() { return col().w_full().gap(12.0).children(options.iter().map(|option| self.option(option.id()))) }
        col().w_full().gap(8.0).items_start().children(settings.pages.under(Some(page)).map(|under| {
            let (id, get_mut) = (under.id().to_owned(), self.get_mut);
            link_with_style(self.s, self.t, &self.t.link, self.scale, format!("settings.under.{id}"), under.title().to_owned(), true, move |s: &mut S, tx: &mut Tx| {
                get_mut(s).choose(&id, tx);
                // The link is gone now.
                tx.focus(TREE, false);
            })
        }))
    }

    /// The control for a flag, by its type: a checkbox, a text field, or a combo box, with the title and the description of
    /// the flag.
    pub fn option(&self, id: &str) -> El {
        let &Self { s, t, icons, scale, get, get_mut, ref draft, stacked, ref app, .. } = self;
        let settings = get(s);
        let body = |label: String| wrapping_text(&t.default_text_style, scale, label);
        let Some(state) = settings.flags.state(id) else { return body(format!("There is no setting `{id}`.")).color(t.global_colors.text.error) };
        let info = *state.info();
        let (id, value) = (info.id, draft.value(state));
        let field = |width: f32| TextField::new(option_key(id)).label(info.title).outline(Outline::of(false, value.is_err())).on_edit(move |s: &mut S| get_mut(s).fields.entry(id).or_default())
            .on_change(move |s: &mut S, text, _| { let settings = get_mut(s); settings.typed.set(&settings.flags, id, text) })
            .view(s, t, &settings.fields[id]).w(width).shrink();
        let labelled = |control: El| {
            let label = body(fill(&app.settings.label, &[("setting", info.title)])).color(t.content_color).a11y_hidden();
            if stacked { col().w_full().gap(4.0).child(label).child(row().w_full().child(control)) } else { row().w_full().gap(8.0).center_y().child(label.shrink().min_w(LABELS)).child(control) }
        };
        let control = match info.kind {
            Kind::Bool(_) => {
                let on = value == Ok(Value::Bool(true));
                let toggle = move |s: &mut S| { let settings = get_mut(s); settings.typed.set(&settings.flags, id, if on { "false" } else { "true" }) };
                checkbox_with(s, t, icons, scale, option_key(id), info.title, on, true, toggle, |content| body(info.title.to_owned()).color(content.color).shrink().min_w(0.0))
            }
            Kind::Integer { .. } => labelled(field(100.0)),
            Kind::Text(_) => labelled(field(FIELD)),
            Kind::Choice { .. } => labelled(choices(state, get, get_mut).map_or_else(el, |choices| list_combo_box(s, t, Some(icons), scale, choices).label(info.title).w(200.0).shrink())),
        };
        let mut all = col().w_full().gap(4.0).items_start().child(control);
        // Under the label of a checkbox, or under the field.
        let start = if matches!(info.kind, Kind::Bool(_)) { t.checkbox.metrics.checkbox_size.width + t.checkbox.metrics.icon_content_gap } else if stacked { 0.0 } else { LABELS + 8.0 };
        let below = |label: String, color| row().w_full().pl(start).child(body(label).color(color).grow(1.0).min_w(0.0));
        if let Err(error) = &value { all = all.child(below(registry::must_be(app, &app.flags.must_be, "", &info.kind, error), t.global_colors.text.error).key(format!("settings.error.{id}"))) }
        if !info.description.is_empty() { all = all.child(below(info.description.to_owned(), t.global_colors.text.info)) }
        for (i, note) in registry::value_notes(app, state).into_iter().enumerate() { all = all.child(below(note, t.global_colors.text.info).key(format!("settings.note.{id}.{i}"))) }
        self.mark(id, all)
    }

    /// Puts a frame around an option that the app draws itself, when the search finds it. The option must be on its [`Page`].
    pub fn mark(&self, id: &str, content: El) -> El {
        let around = col().key(mark_key(id)).w_full().child(content);
        if !(self.get)(self.s).found.as_ref().is_some_and(|found| found.has_option(id)) { return around }
        // The orange of IntelliJ IDEA's spotlight.
        around.radius(4.0).outline(2.0, 3.0, self.t.palette.orange(if self.t.is_dark { 4 } else { 6 }))
    }

    /// The values in the file that can't be used.
    fn warning(&self) -> Option<El> {
        let &Self { s, t, icons, scale, get, get_mut, .. } = self;
        let settings = get(s);
        let problems = registry::problem_text(&t.texts.app, &settings.flags).filter(|_| !settings.hide_warning)?;
        let close = [BannerIcon::new_tx("settings.warning.close", t.texts.app.flags.close_ignored.clone(), AllIconsKeys::General::Close, move |s: &mut S, tx: &mut Tx| { get_mut(s).hide_warning = true; tx.focus(TREE, false) })];
        Some(inline_banner(s, t, icons, scale, BannerKind::Warning, None, problems, &[], None, &close).key("settings.warning").w_full())
    }

    /// Why the last OK or Apply didn't work.
    fn problem(&self) -> Option<El> {
        let problem = (self.get)(self.s).problem.as_ref()?.text(&self.app);
        Some(inline_banner::<S>(self.s, self.t, self.icons, self.scale, BannerKind::Error, None, problem, &[], None, &[]).key(PROBLEM).w_full())
    }
}
