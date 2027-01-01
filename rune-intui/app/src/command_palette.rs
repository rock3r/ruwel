//! A popup in which the user finds an action by its name and runs it. See `docs/actions.md`.
use std::{cell::RefCell, rc::Rc};

use ruwel::ruwel::popup::{self, PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties};
use ruwel::ruwel::search::{MatchResult, MatchingCaseSensitivity, SpeedSearchMatcher, matched_text};
use ruwel::ruwel::{HasIx, HasScrolls, Icons, Orientation, ScrollKeys, SearchKeys, SearchTextField, Theme, checkbox, divider, text_field, vertically_scrollable_container};
use ruwel_app_core::{actions::{Action, Actions}, keymap::Keymap, palette::{RecentActions, find}};
use rune::{Cx, El, GrowthSpec, Key, KeyEvent, TextEdit, Tx, col, el, row, text};

use crate::pane::{self, Pane};

/// The key of the popup. The other parts have keys that start with it.
pub const PALETTE: &str = "command_palette";
const FIELD: SearchKeys = SearchKeys { field: "command_palette.search", clear: "command_palette.search.clear", history: "command_palette.search.search_history" };
const DISABLED: &str = "command_palette.disabled";
const ROWS: &str = "command_palette.rows";
const WIDTH: f32 = 480.0;
/// The rows that show at once.
const SHOWN: usize = 12;

/// What the palette knows. The app keeps it in its state.
///
/// The palette acts on the pane that had the focus when it opened. The popup takes the keyboard, and the pane's bindings
/// are out of reach from it. So the palette keeps what it knew of the pane, and gives the focus back before it runs the
/// action.
pub struct CommandPalette {
    /// The id of the action that opens it, which it doesn't list.
    opener: String,
    recent: RecentActions,
    pane: Rc<RefCell<Pane>>,
    open: bool,
    query: TextEdit,
    /// Lists the actions that can't run too.
    with_disabled: bool,
    /// The ids of the listed actions.
    found: Vec<String>,
    selected: usize,
}

impl CommandPalette {
    /// `opener` is the id of the action that opens the palette, and `recent` what the app saved.
    pub fn new(opener: impl Into<String>, recent: RecentActions) -> Self {
        Self { opener: opener.into(), recent, pane: Rc::default(), open: false, query: TextEdit::new(""), with_disabled: false, found: Vec::new(), selected: 0 }
    }

    /// The actions picked last, for the app to save.
    pub fn recent(&self) -> &RecentActions { &self.recent }

    fn matcher(&self) -> SpeedSearchMatcher { SpeedSearchMatcher::pattern(self.query.text.trim(), false, MatchingCaseSensitivity::None, "") }

    fn find(&self, actions: &Actions) -> Vec<String> {
        let pane = self.pane.borrow();
        let listed = actions.iter().filter(|a| a.id() != self.opener && (self.with_disabled || pane.can_run(a.id())));
        let found = if self.query.text.trim().is_empty() { self.recent.list(listed) } else {
            let matcher = self.matcher();
            find(listed, &self.query.text, |name| matcher.matches(name).is_match())
        };
        found.into_iter().map(|a| a.id().to_owned()).collect()
    }
}

/// An app with a command palette.
pub trait HasCommandPalette: HasIx + HasScrolls + Sized + 'static {
    fn command_palette(&self) -> &CommandPalette;
    fn command_palette_mut(&mut self) -> &mut CommandPalette;
    fn actions(&self) -> &Actions;
    fn keymap(&self) -> &Keymap;
}

/// Opens the palette for the pane that has the focus. Bind the action that opens it to this, on the window's root.
pub fn open<S: HasCommandPalette>(s: &mut S, tx: &mut Tx) {
    if s.command_palette().open { return }
    let focus = text_field::focused(tx).or_else(|| s.ix().focused.as_ref().map(|f| f.as_str().to_owned()));
    let pane = &s.command_palette().pane;
    pane.borrow_mut().note(focus.clone(), s.actions(), tx);
    pane::note_disabled::<S>(pane, tx);
    let palette = s.command_palette_mut();
    (palette.open, palette.query, palette.with_disabled) = (true, TextEdit::new(""), false);
    search(s, tx);
    popup::opened(s, PALETTE);
    // Also a text field, which `Ix` doesn't know.
    s.ix_mut().focused_behind = focus.map(Into::into);
    tx.focus(FIELD.field, false);
}

fn search<S: HasCommandPalette>(s: &mut S, tx: &mut Tx) {
    let found = s.command_palette().find(s.actions());
    let palette = s.command_palette_mut();
    (palette.found, palette.selected) = (found, 0);
    reveal(palette, tx);
}

fn reveal(palette: &CommandPalette, tx: &mut Tx) {
    if let Some(id) = palette.found.get(palette.selected) { tx.scroll_into_view_in(PALETTE, row_key(id)); }
}

fn row_key(id: &str) -> String { format!("{PALETTE}.row.{id}") }

fn close<S: HasCommandPalette>(s: &mut S, tx: &mut Tx) {
    if !std::mem::take(&mut s.command_palette_mut().open) { return }
    pane::close_popup(s, Some(FIELD.field), tx)
}

fn pick<S: HasCommandPalette>(s: &mut S, id: &str, tx: &mut Tx) {
    let palette = s.command_palette_mut();
    let pane = palette.pane.clone();
    if !palette.open || !pane.borrow().can_run(id) { return }
    palette.recent.add(id);
    close(s, tx);
    pane::run_noted(&pane, id.to_owned(), tx)
}

fn key<S: HasCommandPalette>(s: &mut S, k: &KeyEvent, tx: &mut Tx) -> bool {
    let palette = s.command_palette_mut();
    if k.mods != rune::Mods::default() { return false }
    let last = palette.found.len().saturating_sub(1);
    let to = match k.key {
        Key::Up => palette.selected.saturating_sub(1),
        Key::Down => palette.selected + 1,
        Key::PageUp => palette.selected.saturating_sub(SHOWN - 1),
        Key::PageDown => palette.selected + SHOWN - 1,
        Key::Enter => {
            if let Some(id) = palette.found.get(palette.selected).cloned() { pick(s, &id, tx) }
            return true
        }
        _ => return false,
    };
    tx.instant();
    palette.selected = to.min(last);
    reveal(palette, tx);
    true
}

/// Tab goes from the last control to the first, and back with Shift. Rune moves the focus between the others.
fn tab<S>(_: &mut S, k: &KeyEvent, tx: &mut Tx) -> bool {
    if k.key != Key::Tab || k.mods.cmd || k.mods.ctrl || k.mods.alt { return false }
    let (last, first) = if k.mods.shift { (FIELD.field, DISABLED) } else { (DISABLED, FIELD.field) };
    let wraps = tx.focus_within(last);
    if wraps { tx.focus(first, true) }
    wraps
}

/// The palette while it is open. Put it at the window's root, after everything else.
pub fn view<S: HasCommandPalette>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> Option<El> {
    let palette = s.command_palette();
    if !palette.open { return None }
    let pane = palette.pane.clone();
    let place = PopupPlacement::Provider { anchor: popup::layer_key(PALETTE).into(), provider: Rc::new(NearTheTop) };
    let (t, icons) = (t.clone(), icons.clone());
    Some(popup::popup_view(s, cx, PALETTE, PopupProperties::FOCUSABLE, PopupHandlers::dismiss(close::<S>).preview_key(tab), place, move |s, cx| {
        let style = &t.popup_container;
        let (corner, border) = (style.metrics.corner_size.resolve(WIDTH, 0.0), popup::native_border(&t));
        col().w(WIDTH).fill(style.colors.background).radius(corner)
            .child(col().w_full().clip_rounded(corner).child(content(s, cx, &t, &icons)))
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(corner).border(border.0, border.1).inert().a11y_hidden())
    }).on_unmount(move |_: &mut S, tx| pane::run_next::<S>(&pane, tx)))
}

fn content<S: HasCommandPalette>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> El {
    let (palette, scale, texts) = (s.command_palette(), cx.env().scale, &t.texts.app.command_palette);
    let mut field = SearchTextField::new(FIELD).label(texts.search.clone()).placeholder(texts.placeholder.clone())
        .on_edit(|s: &mut S| &mut s.command_palette_mut().query).on_change(|s: &mut S, _, tx| search(s, tx)).on_fallback_key(key::<S>);
    if let Some(id) = palette.found.get(palette.selected) { field = field.active_descendant(row_key(id)) }
    let list = if palette.found.is_empty() {
        col().w_full().h_full().center().child(text(texts.no_actions.clone()).font(t.body()).color(t.global_colors.text.info))
    } else {
        let theme = t.clone();
        // The checkbox has no `Tx` to scroll with. So each of its states has a list of its own, which scrolls when it comes.
        let rows = col().key(format!("{ROWS}.{}", palette.with_disabled)).on_mount(|s: &mut S, tx| reveal(s.command_palette(), tx)).role("listbox").label(texts.actions.clone()).w_full().growth(GrowthSpec::default())
            .virtual_rows(palette.found.len(), t.global_metrics.row_height,
                |s: &S, i| row_key(&s.command_palette().found[i]).into(),
                move |s: &S, i| action_row(s, &theme, i));
        let keys = ScrollKeys { container: "command_palette.view".into(), content: "command_palette.content".into(), scrollbar: "command_palette.scrollbar".into() };
        vertically_scrollable_container(s, cx, t, scale, keys, &t.scrollbar.system_style(cx), rows).w_full().h_full()
    };
    col().w_full()
        .child(row().w_full().pl(8.0).pr(8.0).pt(6.0).pb(6.0).child(field.view(s, t, icons, scale, &palette.query).grow(1.0)))
        .child(divider(t, Orientation::Horizontal).w_full())
        .child(col().w_full().h(SHOWN as f32 * t.global_metrics.row_height).child(list))
        .child(divider(t, Orientation::Horizontal).w_full())
        .child(row().w_full().pl(8.0).pr(8.0).pt(6.0).pb(6.0).child(checkbox(s, t, icons, scale, DISABLED, texts.with_disabled.clone(), palette.with_disabled, true, |s: &mut S| {
            s.command_palette_mut().with_disabled ^= true;
            let found = s.command_palette().find(s.actions());
            let palette = s.command_palette_mut();
            (palette.found, palette.selected) = (found, 0);
        })))
}

fn action_row<S: HasCommandPalette>(s: &S, t: &Theme, i: usize) -> El {
    let palette = s.command_palette();
    let id = palette.found[i].clone();
    let (title, group) = s.actions().get(&id).map_or(("", None), |a: &Action| (a.title(), a.group()));
    let (selected, enabled) = (i == palette.selected, palette.pane.borrow().can_run(&id));
    let (c, m) = (&t.simple_list_item.colors, &t.simple_list_item.metrics);
    let plain = |s: &str, color| text(s.to_owned()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(color);
    let hint = if enabled { t.global_colors.text.info } else { t.global_colors.text.disabled };
    let name = match palette.matcher().matches(title) {
        MatchResult::Match(ranges) if enabled => matched_text(t, title, &ranges),
        _ => plain(title, if enabled { t.content_color } else { hint }),
    };
    let shortcut = s.keymap().label(&id);
    let mut inner = row().w_full().h_full().center_y().gap(8.0).pl(m.inner_padding.start).pr(m.inner_padding.end)
        .child(name.shrink()).children(group.map(|group| plain(group, hint))).child(el().grow(1.0)).children(shortcut.as_deref().map(|label| plain(label, hint)));
    if let Some(background) = c.background_for(selected, true) {
        let height = t.global_metrics.row_height - m.outer_padding.top - m.outer_padding.bottom;
        inner = inner.fill(background).radius(m.selection_background_corner_size.resolve(height, height));
    }
    let name = [Some(title), group, shortcut.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    row().key(row_key(&id)).role("option").label(name).a11y_selected(selected).focusable(false).disabled(!enabled).preserve_focus_on_press(true)
        .w_full().h(t.global_metrics.row_height).pl(m.outer_padding.start).pr(m.outer_padding.end).pt(m.outer_padding.top).pb(m.outer_padding.bottom)
        .on_press(move |s: &mut S, tx: &mut Tx| pick(s, &id, tx))
        .child(inner)
}

/// In the middle of the window's width, and near its top, as IntelliJ's Find Action.
struct NearTheTop;

impl PopupPositionProvider for NearTheTop {
    fn calculate_position(&self, window: [f32; 4], _: (f32, f32), _: bool, palette: (f32, f32)) -> (f32, f32) {
        (window[0] + (window[2] - palette.0) / 2.0, window[1] + window[3] / 8.0)
    }
}
