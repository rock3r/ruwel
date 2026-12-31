//! The page where the user changes the keymap. See `docs/actions.md`.
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use ruwel::ruwel::search::{MatchResult, MatchingCaseSensitivity, SpeedSearchMatcher, matched_text};
use ruwel::ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Orientation, ScrollKeys, SearchKeys, SearchTextField, Theme, button::button_tx, divider, vertically_scrollable_container};
use ruwel::ruwel::tooltip::{TooltipState, tooltip_area, tooltip_popup, tooltip_text};
use ruwel::ruwel::{icon_button::{IconButton, icon_action_tooltip_placement}, theme::{KeymapTexts, TextStyle, TooltipStyle}, icons::AllIconsKeys, interaction::interactive};
use ruwel_app_core::{actions::{Actions, Os, Shortcut}, keymap::{Binding, Conflict, Keymap, UserKeymap, UserKeymapError}, keymap_page::{Row, is_changed, rows}};
use rune::{Color, Cx, El, GrowthSpec, Key, KeyEvent, Mods, TextEdit, Tx, col, el, row, text};

use crate::{shortcut_field::ShortcutField, texts::fill, toolbar::poll_tooltips};

const SEARCH: SearchKeys = SearchKeys { field: "keymap_page.search", clear: "keymap_page.search.clear", history: "keymap_page.search.history" };
const PRESSED: &str = "keymap_page.pressed";
const RECORD: &str = "keymap_page.record";
const LIST: &str = "keymap_page.list";
const VIEWPORT: &str = "keymap_page.view";
/// The rows that Page Up and Page Down go past.
const PAGE: usize = 10;
/// How far an action is to the right of the name of its group.
const INDENT: f32 = 12.0;

/// What the page knows, with the user's changes. The app keeps it in its state.
pub struct KeymapPage {
    actions: Actions,
    user: UserKeymap,
    /// The lines of the saved keymap that can't be read.
    errors: Vec<UserKeymapError>,
    os: Os,
    keymap: Keymap,
    conflicts: Vec<Conflict>,
    query: TextEdit,
    /// Lists only the actions with these keys.
    pressed: ShortcutField,
    /// The id of the action that the lower part is about.
    selected: Option<String>,
    /// The shortcut to add to it.
    record: ShortcutField,
    found: RefCell<Option<Found>>,
    /// Those of the warning signs, by the place of the action in `actions`: `tooltip_area` takes only a closure that is `Copy`.
    tooltips: BTreeMap<usize, TooltipState>,
}

/// The rows, and the search that found them.
struct Found { query: String, pressed: Option<Shortcut>, rows: Rc<Vec<Row>> }

impl KeymapPage {
    /// `user` and `errors` are what [`UserKeymap::read`] gives, and `os` is the one of the app's keymap.
    pub fn new(actions: Actions, user: UserKeymap, errors: Vec<UserKeymapError>, os: Os) -> Self {
        let keymap = Keymap::new(&actions, &user, os);
        Self { conflicts: keymap.conflicts(), actions, user, errors, os, keymap, query: TextEdit::new(""), pressed: ShortcutField::new(PRESSED, os),
            selected: None, record: ShortcutField::new(RECORD, os), found: RefCell::default(), tooltips: BTreeMap::new() }
    }

    /// The user's changes, for the app to save.
    pub fn user(&self) -> &UserKeymap { &self.user }

    /// The keymap with the changes, for the app to use.
    pub fn keymap(&self) -> &Keymap { &self.keymap }

    /// Moves the tooltips of the warning signs on to `clock`. Call it from the app's poll, with `s.ix().presses`: it says
    /// whether to draw again, and when to call it next.
    pub fn poll(&mut self, style: &TooltipStyle, clock: f64, presses: u32) -> (bool, Option<f64>) { poll_tooltips(self.tooltips.values_mut(), style, clock, presses) }

    fn matcher(&self) -> SpeedSearchMatcher { SpeedSearchMatcher::pattern(self.query.text.trim(), false, MatchingCaseSensitivity::None, "") }

    fn rows(&self) -> Rc<Vec<Row>> {
        let mut found = self.found.borrow_mut();
        if let Some(found) = found.as_ref().filter(|f| f.query == self.query.text && f.pressed.as_ref() == self.pressed.shortcut()) { return found.rows.clone() }
        let (matcher, all) = (self.matcher(), self.query.text.trim().is_empty());
        let rows = Rc::new(rows(&self.actions, &self.keymap, |name| all || matcher.matches(name).is_match(), self.pressed.shortcut()));
        *found = Some(Found { query: self.query.text.clone(), pressed: self.pressed.shortcut().cloned(), rows: rows.clone() });
        rows
    }

    fn change(&mut self, change: impl FnOnce(&mut UserKeymap)) {
        change(&mut self.user);
        self.keymap = Keymap::new(&self.actions, &self.user, self.os);
        self.conflicts = self.keymap.conflicts();
        self.found.take();
    }

    fn title(&self, id: &str) -> String { self.actions.get(id).map_or_else(String::new, |a| a.title().to_owned()) }

    /// For each of `conflicts` between this action and another, the title of the other one, and what happens.
    fn warnings(&self, texts: &KeymapTexts, conflicts: &[Conflict], id: &str) -> Vec<(String, String)> {
        let label = |s: &Shortcut| s.label(self.os);
        conflicts.iter().filter_map(|conflict| match conflict {
            // Whichever wins, the same action runs.
            Conflict::SameKeys(a, b) | Conflict::Hides { short: a, long: b } if a.action == b.action => None,
            Conflict::SameKeys(a, b) if a.action == id || b.action == id => {
                let other = self.title(if a.action == id { &b.action } else { &a.action });
                Some((other.clone(), fill(&texts.same_keys, &[("shortcut", &label(&a.shortcut)), ("action", &other)])))
            }
            Conflict::Hides { short, long } if short.action == id => {
                let other = self.title(&long.action);
                Some((other.clone(), fill(&texts.hides, &[("shortcut", &label(&short.shortcut)), ("hidden", &label(&long.shortcut)), ("action", &other)])))
            }
            Conflict::Hides { short, long } if long.action == id => {
                let other = self.title(&short.action);
                Some((other.clone(), fill(&texts.hidden, &[("shortcut", &label(&long.shortcut)), ("hidden_by", &label(&short.shortcut)), ("action", &other)])))
            }
            _ => None,
        }).collect()
    }

    /// Its warnings, and those that the recorded shortcut would bring.
    fn warnings_with_record(&self, texts: &KeymapTexts, id: &str) -> Vec<(String, String)> {
        let new = self.record.shortcut().map(|shortcut| self.keymap.conflicts_with(&Binding { action: id.to_owned(), shortcut: shortcut.clone() }));
        self.warnings(texts, &self.conflicts, id).into_iter().chain(self.warnings(texts, &new.unwrap_or_default(), id)).collect()
    }

    /// The tooltip of the warning sign under the pointer.
    fn tooltip<S: HasIx>(&self, s: &S, cx: &Cx<S>, t: &Theme) -> Option<El> {
        let (i, state) = self.tooltips.iter().find(|(_, tooltip)| tooltip.visible(s.ix().presses))?;
        let id = self.actions.iter().nth(*i)?.id();
        let lines = self.warnings(&t.texts.app.keymap_page, &self.conflicts, id).into_iter().map(|(_, warning)| tooltip_text(t, &t.tooltip, cx.env().scale, &warning));
        tooltip_popup(s, cx, &t.tooltip, &icon_action_tooltip_placement(), sign_key(id), "keymap_page.tooltip", state, || col().shrink().gap(4.0).children(lines))
    }
}

/// An app with a keymap page.
pub trait HasKeymapPage: HasIx + HasScrolls + Sized + 'static {
    fn keymap_page(&self) -> &KeymapPage;
    fn keymap_page_mut(&mut self) -> &mut KeymapPage;
    /// The user changed the keymap. The app saves [`KeymapPage::user`], and gives [`KeymapPage::keymap`] to its windows.
    fn keymap_changed(&mut self, tx: &mut Tx);
}

fn change<S: HasKeymapPage>(s: &mut S, tx: &mut Tx, focus: &str, change: impl FnOnce(&mut UserKeymap)) {
    s.keymap_page_mut().change(change);
    s.keymap_changed(tx);
    // The button may be gone or disabled now.
    tx.focus(focus, false);
}

fn row_key(id: &str) -> String { format!("keymap_page.row.{id}") }
fn sign_key(id: &str) -> String { format!("keymap_page.sign.{id}") }

fn key<S: HasKeymapPage>(s: &mut S, k: &KeyEvent, tx: &mut Tx) -> bool {
    if k.mods != Mods::default() { return false }
    let page = s.keymap_page_mut();
    let rows = page.rows();
    let ids: Vec<&String> = rows.iter().filter_map(|row| if let Row::Action { id, .. } = row { Some(id) } else { None }).collect();
    let at = ids.iter().position(|id| Some(*id) == page.selected.as_ref());
    let to = match k.key {
        Key::Down => at.map_or(0, |i| i + 1),
        Key::Up => at.map_or(0, |i| i.saturating_sub(1)),
        Key::PageDown => at.map_or(0, |i| i + PAGE),
        Key::PageUp => at.map_or(0, |i| i.saturating_sub(PAGE)),
        Key::Home => 0,
        Key::End => ids.len(),
        _ => return false,
    };
    if let Some(id) = ids.get(to.min(ids.len().saturating_sub(1))) {
        tx.instant();
        tx.scroll_into_view_in(VIEWPORT, row_key(id));
        select(page, id);
    }
    true
}

fn select(page: &mut KeymapPage, id: &str) {
    if page.selected.as_deref() == Some(id) { return }
    page.selected = Some(id.to_owned());
    page.record.set(None);
}

/// What [`view`] makes: the page, and its open menus and tooltip. Put those where the popups of the window are.
pub struct KeymapPageView {
    pub page: El,
    pub popups: Vec<El>,
}

/// The page. It fills the width, and the list takes the height that the rest leaves.
pub fn view<S: HasKeymapPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> KeymapPageView {
    let (page, scale, texts) = (s.keymap_page(), cx.env().scale, &t.texts.app.keymap_page);
    let search = SearchTextField::new(SEARCH).label(texts.search_by_name.clone()).placeholder(texts.search_by_name.clone())
        .on_edit(|s: &mut S| &mut s.keymap_page_mut().query).view(s, t, icons, scale, &page.query);
    let pressed = page.pressed.view(s, cx, t, icons, &texts.search_by_shortcut, |s: &S| &s.keymap_page().pressed, |s: &mut S| &mut s.keymap_page_mut().pressed);
    let changed = page.user != { let mut user = page.user.clone(); user.reset_all(); user };
    let reset_all = button_tx(s, t, "keymap_page.reset_all", texts.reset_all.clone(), ButtonKind::Outlined, changed, |s: &mut S, tx| change(s, tx, LIST, UserKeymap::reset_all));
    let (details, menu) = details(s, cx, t, icons);
    let view = col().w_full().gap(8.0)
        .child(row().w_full().gap(8.0).center_y().child(search.grow(1.0)).child(pressed.field.w(180.0)).child(reset_all))
        .child(list(s, cx, t, icons).grow(1.0))
        .children(details)
        .children((!page.errors.is_empty()).then(|| errors(page, t)));
    KeymapPageView { page: view, popups: pressed.menu.into_iter().chain(menu).chain(page.tooltip(s, cx, t)).collect() }
}

fn plain(t: &Theme, s: impl Into<String>, color: Color) -> El { text(s.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(color) }
fn wrapped(t: &Theme, s: impl Into<String>, color: Color) -> El { text(s.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).wrap().color(color) }

fn list<S: HasKeymapPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> El {
    let page = s.keymap_page();
    let rows = page.rows();
    let content = if rows.is_empty() {
        col().w_full().h_full().center().child(plain(t, &*t.texts.app.keymap_page.no_actions, t.global_colors.text.info))
    } else {
        let (theme, scale, keys, built) = (t.clone(), cx.env().scale, rows.clone(), rows.clone());
        let warning = icons.icon_key(AllIconsKeys::General::BalloonWarning, t.is_dark, 16.0, scale);
        let list = col().w_full().growth(GrowthSpec::default()).virtual_rows(rows.len(), t.global_metrics.row_height,
            move |_: &S, i| match &keys[i] { Row::Group(name) => format!("keymap_page.group.{name}"), Row::Action { id, .. } => row_key(id) }.into(),
            move |s: &S, i| match &built[i] {
                Row::Group(name) => row().key(format!("keymap_page.group.{name}")).role("presentation").w_full().h(theme.global_metrics.row_height).center_y().pl(8.0)
                    .child(plain(&theme, name, theme.global_colors.text.info)),
                Row::Action { id, changed } => action_row(s, &theme, &warning, id, *changed),
            }.transition(rune::Transition::none())); // A row that the search hides goes at once.
        let keys = ScrollKeys { container: VIEWPORT.into(), content: "keymap_page.content".into(), scrollbar: "keymap_page.scrollbar".into() };
        vertically_scrollable_container(s, cx, t, scale, keys, &t.scrollbar.system_style(cx), list).w_full().h_full()
    };
    let focused = s.ix().state(LIST, true).focused;
    let border = if focused { t.global_colors.outlines.focused } else { t.global_colors.borders.normal };
    let list = interactive::<S>(col().key(LIST).focusable(true).no_focus_ring(), LIST, true).role("listbox").label(t.texts.app.keymap_page.actions.clone()).on_key(key::<S>)
        .w_full().radius(4.0).border(1.0, border).padding(1.0).clip_rounded(4.0).child(content);
    match &page.selected {
        Some(id) if rows.iter().any(|row| matches!(row, Row::Action { id: other, .. } if other == id)) => list.active_descendant(row_key(id)),
        _ => list,
    }
}

fn action_row<S: HasKeymapPage>(s: &S, t: &Theme, warning: &El, id: &str, changed: bool) -> El {
    let (page, texts) = (s.keymap_page(), &t.texts.app.keymap_page);
    let title = page.title(id);
    let selected = page.selected.as_deref() == Some(id);
    // As on the registry page: a changed action is bold, and blue when it is not selected.
    let mut t = t.clone();
    if changed { t.default_text_style = TextStyle { font_weight: 700.0, ..t.default_text_style } }
    if changed && !selected { t.content_color = t.link.colors.content }
    let (c, m) = (&t.simple_list_item.colors, &t.simple_list_item.metrics);
    let name = match page.matcher().matches(&title) {
        MatchResult::Match(ranges) => matched_text(&t, &title, &ranges),
        _ => plain(&t, title.as_str(), t.content_color),
    };
    let labels: Vec<_> = page.keymap.shortcuts(id).map(|s| s.label(page.os)).collect();
    let others: Vec<_> = page.warnings(texts, &page.conflicts, id).into_iter().map(|(other, _)| other).collect();
    let color = if changed { t.content_color } else { t.global_colors.text.info };
    let mut inner = row().w_full().h_full().center_y().gap(8.0).pl(m.inner_padding.start + INDENT).pr(m.inner_padding.end).child(name.shrink()).child(el().grow(1.0))
        .children((!others.is_empty()).then(|| sign::<S>(page, &t, warning, id).key(format!("keymap_page.sign_area.{id}"))))
        .children(labels.iter().map(|label| plain(&t, label.as_str(), color).key(format!("keymap_page.label.{id}.{label}"))));
    if let Some(background) = c.background_for(selected, s.ix().state(LIST, true).focused) {
        let height = t.global_metrics.row_height - m.outer_padding.top - m.outer_padding.bottom;
        inner = inner.fill(background).radius(m.selection_background_corner_size.resolve(height, height));
    }
    let conflict = (!others.is_empty()).then(|| fill(&texts.conflict, &[("actions", &others.join(", "))]));
    let name = std::iter::once(title).chain(labels).chain(changed.then(|| texts.changed.to_string())).chain(conflict).collect::<Vec<_>>().join(", ");
    let id = id.to_owned();
    row().key(row_key(&id)).role("option").label(name).a11y_selected(selected).focusable(false)
        .w_full().h(t.global_metrics.row_height).pl(m.outer_padding.start).pr(m.outer_padding.end).pt(m.outer_padding.top).pb(m.outer_padding.bottom)
        .on_press(move |s: &mut S, tx: &mut Tx| { select(s.keymap_page_mut(), &id); tx.focus(LIST, false) })
        .child(inner)
}

/// The warning sign of an action, with its tooltip. The tooltip's area takes the presses on what takes none.
fn sign<S: HasKeymapPage>(page: &KeymapPage, t: &Theme, warning: &El, id: &str) -> El {
    let i = page.actions.iter().position(|action| action.id() == id).expect("the page's action");
    let press = id.to_owned();
    let sign = row().key(sign_key(id)).focusable(false).a11y_hidden().child(warning.clone())
        .on_press(move |s: &mut S, tx: &mut Tx| {
            let page = s.keymap_page_mut();
            page.tooltips.clear();
            select(page, &press);
            tx.focus(LIST, false);
        });
    tooltip_area(&t.tooltip, move |s: &mut S| s.keymap_page_mut().tooltips.entry(i).or_default(), sign)
}

/// The shortcuts of the selected action, and the menu of the field while it is open.
fn details<S: HasKeymapPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> (Option<El>, Option<El>) {
    let (page, texts) = (s.keymap_page(), &t.texts.app.keymap_page);
    let Some(id) = page.selected.clone() else { return (None, None) };
    let title = page.title(&id);
    let shortcuts = page.keymap.shortcuts(&id).enumerate().map(|(i, shortcut)| {
        let (id, shortcut, label) = (id.clone(), shortcut.clone(), shortcut.label(page.os));
        let remove = IconButton::new(format!("keymap_page.remove.{i}"), fill(&texts.remove, &[("shortcut", &label)])).icon(AllIconsKeys::General::Close)
            .on_click_tx(move |s: &mut S, tx| change(s, tx, LIST, |user| user.hide(&id, shortcut.clone()))).view(s, t, icons, cx.env().scale);
        row().key(format!("keymap_page.shortcut.{i}")).center_y().gap(4.0).pr(8.0).child(plain(t, label, t.content_color)).child(remove)
    });
    let record = page.record.view(s, cx, t, icons, &fill(&texts.new_shortcut, &[("action", &title)]), |s: &S| &s.keymap_page().record, |s: &mut S| &mut s.keymap_page_mut().record);
    let (to, of) = (id.clone(), id.clone());
    let add = button_tx(s, t, "keymap_page.add", texts.add.clone(), ButtonKind::Outlined, page.record.shortcut().is_some(), move |s: &mut S, tx| {
        let record = &mut s.keymap_page_mut().record;
        let Some(shortcut) = record.shortcut().cloned() else { return };
        record.set(None);
        change(s, tx, RECORD, |user| user.add(&to, shortcut))
    });
    let changed = page.actions.get(&id).is_some_and(|action| is_changed(action, &page.keymap));
    let reset = button_tx(s, t, "keymap_page.reset", texts.reset.clone(), ButtonKind::Outlined, changed, move |s: &mut S, tx| change(s, tx, LIST, |user| user.reset(&of)));
    let details = col().key("keymap_page.details").w_full().gap(8.0).role("group").label(title.clone())
        // With the padding, 16 between two shortcuts and 8 between two lines.
        .child(row().w_full().flex_wrap().min_h(t.icon_button.metrics.min_size.height).gap(8.0).center_y().child(plain(t, title, t.content_color).pr(8.0)).children(shortcuts))
        .child(row().w_full().gap(8.0).center_y().child(record.field.w(180.0)).child(add).child(reset))
        .children(page.warnings_with_record(texts, &id).into_iter().enumerate().map(|(i, (_, warning))| wrapped(t, warning, t.global_colors.text.warning).key(format!("keymap_page.warning.{i}"))));
    (Some(details), record.menu)
}

fn errors(page: &KeymapPage, t: &Theme) -> El {
    col().key("keymap_page.errors").w_full().gap(4.0).child(divider(t, Orientation::Horizontal).w_full())
        .child(wrapped(t, &*t.texts.app.keymap_page.unreadable, t.content_color))
        .children(page.errors.iter().map(|error| wrapped(t, fill(&t.texts.app.keymap_page.unreadable_line, &[("line", &error.line().to_string()), ("why", &error.why())]), t.global_colors.text.warning)))
}
