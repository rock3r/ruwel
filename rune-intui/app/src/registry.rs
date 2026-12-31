//! A page with all flags of an app, as in IntelliJ IDEA's Registry dialog: search, change and reset them. See
//! `docs/feature-flags.md`.
use std::{io, mem, ops::Range};

use rune::{Cx, El, GrowthSpec, Key, KeyEvent, LiveRegion, Phase, TextEdit, Tx, col, el, row, text};
use ruwel::{
    BannerIcon, BannerKind, ButtonKind, HasIx, HasScrolls, IconHints, Icons, ListComboBoxProps, ListComboState, Orientation, ScrollKeys, SearchKeys, SearchTextField, Theme,
    button::button_tx,
    checkbox,
    dialog::{self, DialogSpec, dialog},
    divider, group_header,
    icons::AllIconsKeys,
    inline_banner, interaction, list_combo_box, list_combo_box_popup,
    list_selection::{self, Bindings, ListKey, ListRow, ListSelection, SelectionMode},
    scrollable_container::scrollbar_content_safe_padding,
    text_field::{Outline, TextField},
    theme::{AppTexts, TextStyle},
    vertically_scrollable_container,
    wrapping::wrapping_text,
};
use ruwel_app_core::flags::{Flags, Info, Kind, Source, State, Value};

use crate::texts::{fill, fill_count};

/// The key of the page. The other parts have keys that start with it.
pub const REGISTRY: &str = "registry";
/// The list of the flags.
pub const LIST: &str = "registry.list";
/// The control that changes the selected flag.
pub const EDITOR: &str = "registry.editor";
/// The button that resets the selected flag.
pub const RESET: &str = "registry.reset";
/// The button that opens the question about [`RESET_ALL_NOW`].
pub const RESET_ALL: &str = "registry.reset_all";
/// The button in the question that resets all flags.
pub const RESET_ALL_NOW: &str = "registry.question.reset";
const QUESTION: &str = "registry.question";
const CHOICES: &str = "registry.choices";
const SEARCH: SearchKeys = SearchKeys { field: "registry.search", clear: "registry.search.clear", history: "registry.search.search_history" };

/// The widths of the value and of its source in a row, and the space between them.
const VALUE: f32 = 130.0;
const SOURCE: f32 = 150.0;
const GAP: f32 = 12.0;
/// The height of the part that shows the selected flag.
const DETAILS: f32 = 170.0;

/// The key of a flag's row.
pub fn row_key(id: &str) -> String { format!("{LIST}.{id}") }
/// The key of the checkbox in the row of a flag that is on or off.
pub fn toggle_key(id: &str) -> String { format!("{LIST}.toggle.{id}") }

#[derive(Clone, Copy, PartialEq)]
enum Row { Group(&'static str), Flag(&'static str) }

/// What the app keeps for the page: the flags, and what the user does there. The app calls [`poll`](Self::poll) in its poll
/// hook, and draws the page with [`registry`]. A window can have one.
pub struct Registry {
    /// The app reads its flags here too.
    pub flags: Flags,
    search: TextEdit,
    /// The search that `rows` was made with.
    used: String,
    rows: Vec<Row>,
    selected: Option<&'static str>,
    visible: Range<usize>,
    focused: bool,
    /// The flag that the editor shows, and the value that it had then.
    shown: Option<(&'static str, Value)>,
    draft: TextEdit,
    choice: ListComboState,
    /// Why the last change is not in the file.
    not_saved: Option<String>,
    /// Whether a screen reader must still say it.
    to_tell: bool,
    hide_problems: bool,
    asking: bool,
}

impl Registry {
    pub fn new(flags: Flags) -> Self {
        let mut this = Self {
            flags, search: TextEdit::default(), used: String::new(), rows: Vec::new(), selected: None, visible: 0..0, focused: false, shown: None,
            draft: TextEdit::default(), choice: ListComboState::default(), not_saved: None, to_tell: false, hide_problems: false, asking: false,
        };
        this.find();
        this.refresh();
        this
    }

    /// Applies the search and what the user did in the editor. Returns whether to build the view again. The texts are those of the
    /// theme, for what a screen reader says.
    pub fn poll(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let mut changed = false;
        if self.used != self.search.text {
            self.used = self.search.text.clone();
            self.find();
            if let Some(id) = self.selected { tx.scroll_into_view_in(LIST, row_key(id)) }
            changed = true;
        }
        // The app changed the flag itself. This is first, so that the old value in the editor does not come back.
        changed |= self.refresh();
        // The user can go on with a text while its field has the focus.
        if !tx.focus_within(EDITOR) { changed |= self.apply_text() }
        if !self.choice.open && let Some((id, _)) = self.shown && let Some(Kind::Choice { choices, .. }) = self.info(id).map(|info| info.kind)
            && let Some(picked) = choices.get(self.choice.selected) { changed |= self.change(id, Value::Text((*picked).to_owned())) }
        if mem::take(&mut self.to_tell) && let Some(why) = &self.not_saved { tx.announce(not_saved_text(app, why), LiveRegion::Assertive) }
        changed
    }

    fn info(&self, id: &str) -> Option<&Info> { self.flags.state(id).map(State::info) }

    /// Makes the rows for the search. Each word must be in a text of the flag.
    fn find(&mut self) {
        let words: Vec<String> = self.used.split_whitespace().map(str::to_lowercase).collect();
        let found = self.flags.iter().map(State::info).filter(|info| {
            let texts = [info.id, info.title, info.description, info.group].map(str::to_lowercase);
            words.iter().all(|word| texts.iter().any(|text| text.contains(word)))
        });
        let mut groups: Vec<(&str, Vec<Row>)> = Vec::new();
        for info in found {
            match groups.iter_mut().find(|(group, _)| *group == info.group) {
                Some((_, rows)) => rows.push(Row::Flag(info.id)),
                None => groups.push((info.group, vec![Row::Flag(info.id)])),
            }
        }
        self.rows = groups.into_iter().flat_map(|(group, rows)| (!group.is_empty()).then_some(Row::Group(group)).into_iter().chain(rows)).collect();
        if !self.selected.is_some_and(|id| self.rows.contains(&Row::Flag(id))) {
            let first = self.rows.iter().find_map(|row| if let Row::Flag(id) = row { Some(*id) } else { None });
            self.select(first);
        }
    }

    fn select(&mut self, id: Option<&'static str>) {
        if id == self.selected { return }
        self.apply_text();
        self.selected = id;
        self.refresh();
    }

    /// Shows the value of the selected flag in the editor, if it is another flag or another value than the one there.
    fn refresh(&mut self) -> bool {
        let state = self.selected.and_then(|id| self.flags.state(id));
        let now = state.map(|state| (state.info().id, state.setting().clone()));
        if now == self.shown { return false }
        if let Some(state) = state {
            let value = state.setting().to_string();
            if let Kind::Choice { choices, .. } = state.info().kind { self.choice.selected = choices.iter().position(|choice| *choice == value).unwrap_or_default() }
            // The field of the same flag keeps the focus, which is a part of its `TextEdit`.
            if self.shown.as_ref().is_none_or(|(id, _)| *id != state.info().id) { self.draft = TextEdit::new(value) } else { self.draft.replace_text(value) }
        }
        self.choice.open = false;
        self.shown = now;
        true
    }

    /// The value in the text field, or what it must be. `None` when the user changed nothing there.
    fn typed(&self) -> Option<(&'static str, Result<Value, String>)> {
        let (id, value) = self.shown.as_ref()?;
        let kind = self.info(id)?.kind;
        (matches!(kind, Kind::Integer { .. } | Kind::Text(_)) && self.draft.text != value.to_string()).then(|| (*id, kind.parse(&self.draft.text)))
    }

    /// Changes the flag to the text in the field, if the flag can have it.
    fn apply_text(&mut self) -> bool {
        let Some((id, Ok(value))) = self.typed() else { return false };
        // Such as `08` for 8.
        if self.shown.as_ref().is_some_and(|(_, shown)| *shown == value) { self.draft.replace_text(value.to_string()); return true }
        self.change(id, value)
    }

    fn change(&mut self, id: &str, value: Value) -> bool {
        if self.flags.state(id).is_none_or(|state| *state.setting() == value) { return false }
        let saved = self.flags.set(id, value);
        self.saved(saved);
        true
    }

    fn saved(&mut self, saved: io::Result<()>) {
        self.not_saved = saved.err().map(|error| error.to_string());
        self.to_tell = self.not_saved.is_some();
        self.refresh();
    }

    fn toggle(&mut self, id: &str) -> bool {
        let Some(&Value::Bool(on)) = self.flags.state(id).map(State::setting) else { return false };
        self.change(id, Value::Bool(!on))
    }

    fn reset(&mut self) -> bool {
        let Some(id) = self.selected.filter(|id| self.flags.state(id).is_some_and(State::is_changed)) else { return false };
        let saved = self.flags.reset(id);
        self.saved(saved);
        true
    }

    fn key(&mut self, k: &KeyEvent, tx: &mut Tx) -> bool {
        let key = match k.key {
            Key::Up => ListKey::Up, Key::Down => ListKey::Down, Key::Home => ListKey::Home, Key::End => ListKey::End,
            Key::PageUp => ListKey::PageUp, Key::PageDown => ListKey::PageDown,
            Key::Delete | Key::Backspace => return self.reset(),
            Key::Enter => { tx.focus(EDITOR, true); return true }
            Key::Text(ref typed) if typed == " " => return self.selected.is_some_and(|id| self.toggle(id)),
            _ => return false,
        };
        let id = |row: &Row| match *row { Row::Group(name) | Row::Flag(name) => name };
        let rows: Vec<ListRow> = self.rows.iter().map(|row| ListRow { key: id(row), selectable: matches!(row, Row::Flag(_)) }).collect();
        let mut selection = ListSelection { anchor: self.selected.and_then(|selected| self.rows.iter().position(|row| *row == Row::Flag(selected))), ..Default::default() };
        // With one row at a time, Ruwel's lists have no page keys. Here they go by a page, as in a table of IntelliJ IDEA.
        let page = self.visible.len().saturating_sub(1).max(1);
        let from = selection.anchor.unwrap_or_default();
        match key {
            ListKey::PageUp => list_selection::select_among(&rows, &mut selection, (0..=from.saturating_sub(page)).rev().chain(0..from)),
            ListKey::PageDown => list_selection::select_among(&rows, &mut selection, (from + page).min(rows.len().saturating_sub(1))..rows.len()),
            _ => { list_selection::key_down(&rows, &mut selection, SelectionMode::Single, Bindings::host(), key, list_selection::Mods::default(), page); }
        }
        if let Some(Row::Flag(id)) = selection.anchor.map(|i| self.rows[i]) {
            tx.instant();
            self.select(Some(id));
            tx.scroll_into_view_in(LIST, row_key(id));
        }
        true
    }
}

/// How the app gives its [`Registry`].
trait Get<S>: Fn(&S) -> &Registry + Copy + 'static {}
impl<S, F: Fn(&S) -> &Registry + Copy + 'static> Get<S> for F {}
trait GetMut<S>: Fn(&mut S) -> &mut Registry + Copy + 'static {}
impl<S, F: Fn(&mut S) -> &mut Registry + Copy + 'static> GetMut<S> for F {}

/// The page: a search, the flags with their values, and the selected flag with its description and its control. It fills the
/// space it is in.
///
/// Put [`registry_popup`] at the root of the window too.
pub fn registry<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &Registry + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Registry + Copy + 'static,
) -> El {
    let (page, scale, app) = (get(s), cx.env().scale, &t.texts.app);
    let texts = &app.registry;
    let nothing = page.rows.is_empty() && !page.used.is_empty();
    let search = SearchTextField::new(SEARCH).label(texts.search.clone()).placeholder(texts.search.clone()).decorated(true).error(nothing).on_edit(move |s: &mut S| &mut get_mut(s).search);
    let any = page.flags.iter().any(State::is_changed);
    let reset_all = button_tx(s, t, RESET_ALL, texts.reset_all.clone(), ButtonKind::Outlined, any, move |s: &mut S, _: &mut Tx| {
        get_mut(s).asking = true;
        dialog::opened(s, QUESTION);
    });
    let bar = row().w_full().gap(8.0).center_y()
        .child(search.view(s, t, icons, scale, &page.search).grow(1.0).min_w(0.0))
        .child(reset_all);
    let waiting = page.flags.iter().filter(|state| state.waits_for_restart()).count();
    let restart = (waiting > 0).then(|| wrapping_text(&t.default_text_style, scale, fill_count(app, &texts.restart, waiting as u64, &[]))
        .key("registry.restart").color(t.content_color));
    col().key(REGISTRY).w_full().h_full().gap(8.0)
        .child(bar)
        .children(not_saved(s, t, icons, scale, page))
        .children(problems(s, t, icons, scale, page, get_mut))
        .child(col().w_full().grow(1.0).min_h(0.0)
            .child(col().w_full().grow(1.0).min_h(0.0).child(list(s, cx, t, icons, scale, get, get_mut)))
            .child(divider(t, Orientation::Horizontal))
            .child(details(s, cx, t, icons, scale, get, get_mut)))
        .children(restart)
}

fn not_saved<S: HasIx + 'static>(s: &S, t: &Theme, icons: &Icons, scale: f32, page: &Registry) -> Option<El> {
    let problem = not_saved_text(&t.texts.app, page.not_saved.as_ref()?);
    Some(inline_banner::<S>(s, t, icons, scale, BannerKind::Error, None, problem, &[], None, &[]).key("registry.not_saved").w_full())
}

fn not_saved_text(app: &AppTexts, why: &str) -> String { fill(&app.registry.not_saved, &[("why", why)]) }

/// The values that can't be used. The first two are enough to find the file or the command that has them.
pub(crate) fn problem_text(app: &AppTexts, flags: &Flags) -> Option<String> {
    let all = flags.problems();
    if all.is_empty() { return None }
    let mut lines: Vec<String> = all.iter().take(2).map(|problem| fill(&app.flags.ignored, &[("problem", &problem.to_string())])).collect();
    if all.len() > 2 { lines.push(fill_count(app, &app.flags.more_ignored, all.len() as u64 - 2, &[])) }
    Some(lines.join("\n"))
}

fn problems<S: HasIx + 'static>(s: &S, t: &Theme, icons: &Icons, scale: f32, page: &Registry, get_mut: impl GetMut<S>) -> Option<El> {
    let text = problem_text(&t.texts.app, &page.flags).filter(|_| !page.hide_problems)?;
    let close = [BannerIcon::new("registry.problems.close", t.texts.app.flags.close_ignored.clone(), AllIconsKeys::General::Close, move |s: &mut S| get_mut(s).hide_problems = true)];
    Some(inline_banner(s, t, icons, scale, BannerKind::Warning, None, text, &[], None, &close).key("registry.problems").w_full())
}

/// The open list of choices, or the question before all flags are reset. `None` while both are closed.
pub fn registry_popup<S: HasIx + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &Registry + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Registry + Copy + 'static,
) -> Option<El> {
    let page = get(s);
    if page.choice.open { return Some(list_combo_box_popup(s, cx, t, choices(page, get, get_mut)?)) }
    if !page.asking { return None }
    let close = move |s: &mut S, tx: &mut Tx| { get_mut(s).asking = false; dialog::closed(s, tx) };
    let count = page.flags.iter().filter(|state| state.is_changed()).count();
    let texts = &t.texts.app.registry;
    let what = fill_count(&t.texts.app, &texts.changes_lost, count as u64, &[]);
    let body = || wrapping_text(&t.default_text_style, cx.env().scale, what).color(t.content_color);
    let buttons = || vec![
        button_tx(s, t, "registry.question.cancel", texts.cancel.clone(), ButtonKind::Outlined, true, close),
        button_tx(s, t, RESET_ALL_NOW, texts.reset_all_now.clone(), ButtonKind::Default, true, move |s: &mut S, tx: &mut Tx| {
            close(s, tx);
            let page = get_mut(s);
            let saved = page.flags.reset_all();
            page.saved(saved);
            // The button that opened the dialog is disabled now.
            tx.focus(LIST, false);
        }).autofocus().default_button(),
    ];
    Some(dialog(cx, t, DialogSpec::new(QUESTION, texts.question.clone(), 340.0), close, body, buttons))
}

#[allow(clippy::type_complexity)]
fn choices<S: 'static, G: Get<S>, M: GetMut<S>>(
    page: &Registry, get: G, get_mut: M,
) -> Option<ListComboBoxProps<S, impl Fn(&S) -> &ListComboState + Copy + 'static, impl Fn(&mut S) -> &mut ListComboState + Copy + 'static>> {
    let Kind::Choice { choices, .. } = page.info(page.shown.as_ref()?.0)?.kind else { return None };
    let items = choices.iter().copied().collect();
    Some(ListComboBoxProps::keyed(EDITOR, CHOICES, true, items, move |s: &S| &get(s).choice, move |s: &mut S| &mut get_mut(s).choice))
}

fn list<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, get: impl Get<S>, get_mut: impl GetMut<S>) -> El {
    let theme = t.clone();
    // The rows are built later, without `icons`. A checkbox in a row never has the focus, so it has only these two pictures.
    let boxes = ["", "Selected"].map(|state| {
        let (path, size) = (t.checkbox.icons.checkbox.new_ui_path.replace(".svg", &format!("{state}.svg")), &t.checkbox.metrics.checkbox_size);
        row().size(size.width, size.height).child(icons.icon_themed(&path, &IconHints::int_ui(t.is_dark), size.width, scale))
    });
    let rows = col().key("registry.rows").role("presentation").w_full().growth(GrowthSpec::default())
        .virtual_rows(get(s).rows.len(), t.global_metrics.row_height,
            move |s: &S, i| match get(s).rows[i] { Row::Group(name) => format!("registry.group.{name}"), Row::Flag(id) => row_key(id) }.into(),
            move |s: &S, i| match get(s).rows[i] {
                Row::Group(name) => row().w_full().h(theme.global_metrics.row_height).px(8.0).center_y().child(group_header(&theme, name, true, None, None)),
                Row::Flag(id) => get(s).flags.state(id).map_or_else(el, |state| flag_row(&theme, &boxes, get(s), state, get_mut)),
            })
        .on_visible_rows(move |s: &mut S, visible| { get_mut(s).visible = visible; false });
    let keys = ScrollKeys { container: "registry.view".into(), content: "registry.content".into(), scrollbar: "registry.scrollbar".into() };
    let list = vertically_scrollable_container(s, cx, t, scale, keys, &t.scrollbar.system_style(cx), rows);
    // A press next to the rows doesn't take the focus, as in Ruwel's lists.
    let beside = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().keeps_text_selection().on_drag(|s: &mut S, d, _| interaction::note_press(s, d.phase));
    col().key(LIST).role("group").label(t.texts.app.registry.settings.clone()).w_full().h_full().focusable(true).no_focus_ring()
        .chain_on_focus_change(move |s: &mut S, focused, tx| { tx.instant(); get_mut(s).focused = focused; })
        .on_key(move |s: &mut S, k, tx| get_mut(s).key(k, tx))
        .child(beside)
        .child(list.w_full().h_full())
}

/// One line: the id, the value, and where it comes from if that is not the user or the default.
fn flag_row<S: HasIx + 'static>(t: &Theme, boxes: &[El; 2], page: &Registry, state: &State, get_mut: impl GetMut<S>) -> El {
    let (id, colors, metrics) = (state.info().id, &t.simple_list_item.colors, &t.simple_list_item.metrics);
    let (selected, height) = (page.selected == Some(id), t.global_metrics.row_height);
    let normal = colors.content_for(selected, page.focused).unwrap_or(t.content_color);
    // As in IntelliJ IDEA: a changed setting is bold, and blue when it is not selected.
    let style = if state.is_changed() { bold(t) } else { t.default_text_style.clone() }.to_rune();
    let name = if state.is_changed() && !selected { t.link.colors.content } else { normal };
    let part = |label: String, color| text(label).font(style).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(color);
    let is_bool = matches!(state.info().kind, Kind::Bool(_));
    let value = if is_bool { el() } else { part(shown(&t.texts.app, state.setting()), name) };
    let source = text(source_text(&t.texts.app, state)).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(if selected { normal } else { t.global_colors.text.info });
    let mut line = row().w_full().h_full().center_y().gap(GAP).pl(metrics.inner_padding.start).pr(metrics.inner_padding.end)
        .child(part(id.to_owned(), name).grow(1.0).min_w(0.0))
        .child(row().w(VALUE).child(value))
        .child(row().w(SOURCE).child(source));
    if let Some(fill) = colors.background_for(selected, page.focused) {
        let inner = height - metrics.outer_padding.top - metrics.outer_padding.bottom;
        line = line.fill(fill).radius(metrics.selection_background_corner_size.resolve(inner, inner));
    }
    let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().on_drag(move |s: &mut S, d, tx| {
        interaction::note_press(s, d.phase);
        if d.phase != Phase::Down { return }
        tx.instant();
        tx.focus(LIST, false);
        get_mut(s).select(Some(id));
    });
    let mut whole = row().w_full().h(height).pl(metrics.outer_padding.start).pr(metrics.outer_padding.end).pt(metrics.outer_padding.top).pb(metrics.outer_padding.bottom)
        .child(line)
        .child(press);
    if is_bool {
        // Over the part that takes the press. It is no Tab stop, as nothing in a row is: Space does the same.
        let on = *state.setting() == Value::Bool(true);
        let toggle = row().key(toggle_key(id)).role("checkbox").label(state.info().title).checked(on).child(boxes[usize::from(on)].clone())
            .on_press(move |s: &mut S, tx: &mut Tx| {
                tx.instant();
                tx.focus(LIST, false);
                let page = get_mut(s);
                page.select(Some(id));
                page.toggle(id);
            });
        // The picture has 4 points of space around the box, so that the box starts where the values of the other rows start.
        let end = metrics.outer_padding.end + metrics.inner_padding.end + SOURCE + GAP + 4.0;
        whole = whole.child(row().pin(None, Some(0.0), Some(end), Some(0.0)).w(VALUE).center_y().child(toggle));
    }
    whole
}

fn bold(t: &Theme) -> TextStyle { TextStyle { font_weight: 700.0, ..t.default_text_style.clone() } }

fn source_text(app: &AppTexts, state: &State) -> String {
    let texts = &app.registry;
    let source = match state.source() {
        Source::CommandLine => Some(&texts.command_line),
        Source::Environment => Some(&texts.environment),
        Source::OverridesFile => Some(&texts.overrides_file),
        Source::User | Source::Default => None,
    };
    match source {
        _ if state.waits_for_restart() => texts.restart_needed.to_string(),
        // The user can change the value in the row, but this is the one that the app has.
        Some(source) if state.is_overridden() => fill(&texts.source, &[("source", source), ("value", &shown(app, state.value()))]),
        source => source.map(ToString::to_string).unwrap_or_default(),
    }
}

/// The selected flag: its title, its description, the control that changes it, and what the user must know about a change.
fn details<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, get: impl Get<S>, get_mut: impl GetMut<S>) -> El {
    let (page, app) = (get(s), &t.texts.app);
    let texts = &app.registry;
    let body = |label: String| wrapping_text(&t.default_text_style, scale, label);
    let info_color = t.global_colors.text.info;
    let bar = t.scrollbar.system_style(cx);
    let mut parts = col().w_full().gap(8.0).pl(8.0).pr(8.0 + scrollbar_content_safe_padding(&bar)).pt(8.0).pb(8.0);
    match page.selected.and_then(|id| page.flags.state(id)) {
        None => parts = parts.child(body(texts.no_settings.to_string()).color(info_color)),
        Some(state) => {
            let info = *state.info();
            let error = page.typed().and_then(|(_, typed)| Some(must_be(app, &app.flags.must_be, "", &info.kind, &typed.err()?)));
            parts = parts.key(format!("registry.details.{}", info.id)).child(wrapping_text(&bold(t), scale, info.title).color(t.content_color).selectable(true).trailing_space_on_double_click(false));
            if !info.description.is_empty() { parts = parts.child(body(info.description.to_owned()).color(t.content_color).selectable(true).trailing_space_on_double_click(false)) }
            let editor = match (info.kind, choices(page, get, get_mut)) {
                (Kind::Bool(_), _) => checkbox(s, t, icons, scale, EDITOR, texts.enabled.clone(), *state.setting() == Value::Bool(true), true, move |s: &mut S| { get_mut(s).toggle(info.id); }).label(fill(&texts.setting_enabled, &[("setting", info.title)])),
                (Kind::Choice { .. }, Some(choices)) => list_combo_box(s, t, Some(icons), scale, choices).label(info.title).w(200.0),
                _ => {
                    let width = if matches!(info.kind, Kind::Integer { .. }) { 120.0 } else { 320.0 };
                    TextField::new(EDITOR).label(info.title).outline(Outline::of(false, error.is_some())).on_edit(move |s: &mut S| &mut get_mut(s).draft)
                        .on_submit(move |s: &mut S, _| { get_mut(s).apply_text(); })
                        .on_key_preview(move |s: &mut S, k, _| {
                            let page = get_mut(s);
                            // Without a change, the key is for what is around the page, such as a dialog.
                            if k.key != Key::Escape || page.typed().is_none() { return false }
                            if let Some((_, value)) = &page.shown { page.draft.replace_text(value.to_string()) }
                            true
                        })
                        .view(s, t, &page.draft).w(width)
                }
            };
            let reset = button_tx(s, t, RESET, texts.reset.clone(), ButtonKind::Outlined, state.is_changed(), move |s: &mut S, tx: &mut Tx| {
                get_mut(s).reset();
                // The button is disabled now.
                tx.focus(LIST, false);
            });
            parts = parts.child(row().w_full().gap(12.0).center_y().justify_between().child(editor).child(reset));
            if let Some(error) = error { parts = parts.child(body(error).key("registry.error").color(t.global_colors.text.error)) }
            for (i, note) in notes(app, state).into_iter().enumerate() { parts = parts.child(body(note).key(format!("registry.note.{i}")).color(info_color)) }
        }
    }
    let keys = ScrollKeys { container: "registry.details".into(), content: "registry.details.content".into(), scrollbar: "registry.details.scrollbar".into() };
    vertically_scrollable_container(s, cx, t, scale, keys, &bar, parts).w_full().h(DETAILS)
}

fn notes(app: &AppTexts, state: &State) -> Vec<String> {
    let mut notes = value_notes(app, state);
    if state.is_changed() { notes.push(fill(&app.registry.without_change, &[("value", &quoted(app, state.without_user()))])) }
    notes
}

/// Why the app has another value than the one that the user sees, or when a change acts.
pub(crate) fn value_notes(app: &AppTexts, state: &State) -> Vec<String> {
    let (texts, mut notes) = (&app.flags, Vec::new());
    let now = quoted(app, state.value());
    match state.source() {
        source @ (Source::CommandLine | Source::Environment) => {
            let command_line = source == Source::CommandLine;
            // Only an app in safe mode does not use these two at once.
            if state.waits_for_restart() {
                let text = if command_line { &texts.command_line_after_restart } else { &texts.environment_after_restart };
                return vec![fill(text, &[("next", &quoted(app, state.next())), ("value", &now)])];
            }
            notes.push(fill(if command_line { &texts.command_line } else { &texts.environment }, &[("value", &now)]));
        }
        Source::OverridesFile => notes.push(texts.overrides_file.to_string()),
        Source::User | Source::Default => {}
    }
    if state.waits_for_restart() {
        notes.push(fill(&texts.waits_for_restart, &[("value", &now)]));
    } else if state.info().restart {
        notes.push(texts.needs_restart.to_string());
    }
    notes
}

/// `text`, which is about a setting, with what its value must be. `reason` is the one of [`Kind::parse`].
pub(crate) fn must_be(app: &AppTexts, text: &str, setting: &str, kind: &Kind, reason: &str) -> String {
    let texts = &app.flags;
    let what = match kind {
        Kind::Integer { min: i64::MIN, max: i64::MAX, .. } => texts.whole_number.to_string(),
        Kind::Integer { min, max, .. } => fill(&texts.whole_number_between, &[("min", &min.to_string()), ("max", &max.to_string())]),
        Kind::Text(_) => texts.one_line.to_string(),
        // Their controls have no wrong value.
        Kind::Bool(_) | Kind::Choice { .. } => reason.to_owned(),
    };
    fill(text, &[("setting", setting), ("what", &what)])
}

/// A value as a word of the app's language. A number is as the user types it.
fn shown(app: &AppTexts, value: &Value) -> String {
    match value { Value::Bool(true) => app.flags.on.to_string(), Value::Bool(false) => app.flags.off.to_string(), value => value.to_string() }
}

/// The same in a sentence.
fn quoted(app: &AppTexts, value: &Value) -> String { match value { Value::Text(text) => fill(&app.flags.quoted, &[("text", text)]), value => shown(app, value) } }
