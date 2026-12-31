//! Shows the records of an app's [`Logs`] as they come. See `docs/logs.md`.
use std::{
    collections::VecDeque,
    ops::Range,
    sync::Arc,
    time::UNIX_EPOCH,
};

use rune::{Cx, El, GrowthSpec, Key, KeyEvent, Phase, TextEdit, Tx, col, el, row, text};
use ruwel::{
    HasIx, HasScrolls, IconButton, Icons, ListComboBoxProps, ListComboState, Orientation, ScrollKeys, SearchKeys, SearchTextField, Theme, bottom_following_container,
    divider, interaction, list_combo_box, list_combo_box_popup, vertically_scrollable_container,
    icons::AllIconsKeys,
    list_selection::{self, Bindings, KeySet, ListKey, ListRow, ListSelection, Mods, SelectionMode},
    scrollable_container::scrollbar_content_safe_padding,
    wrapping::wrapping_text,
};
use crate::texts::fill_count;
use ruwel_app_core::logs::{Level, LevelFilter, Logs, Record, Watch};

/// The key of the list. The other parts have keys that start with it.
pub const LIST: &str = "log_viewer";
const ROWS: &str = "log_viewer.rows";
const LEVEL: &str = "log_viewer.level";
const LEVELS: &str = "log_viewer.levels";
const FILTER: SearchKeys = SearchKeys { field: "log_viewer.filter", clear: "log_viewer.filter.clear", history: "log_viewer.filter.search_history" };
const COPY: &str = "log_viewer.copy";

/// In the order of the choices in [`levels`].
const FILTERS: [LevelFilter; 5] = [LevelFilter::Trace, LevelFilter::Debug, LevelFilter::Info, LevelFilter::Warn, LevelFilter::Error];

/// The most characters of a message in its row. The part below the list shows all of it.
const ROW_CHARS: usize = 500;
/// The height of the part that shows the whole record.
const DETAILS: f32 = 120.0;

/// What the app keeps for one log viewer. The app calls [`set_waker`](Self::set_waker) in its setup and
/// [`poll`](Self::poll) in its poll hook, and draws it with [`log_viewer`]. A window can have one.
pub struct LogViewer {
    logs: Logs,
    watch: Option<Watch>,
    /// The number of the first record that is not read yet.
    next: u64,
    /// The records that pass the filters.
    shown: VecDeque<Arc<Record>>,
    /// Another number when a row that stays gets another place, so that Rune reads all keys again.
    order: u64,
    level: ListComboState,
    filter: TextEdit,
    /// The filters that `shown` was made with.
    used: (usize, String),
    /// The numbers of the selected records.
    selected: KeySet,
    /// The row that the keys start from, and the record that is shown whole.
    current: Option<u64>,
    visible: Range<usize>,
    focused: bool,
}

impl LogViewer {
    /// A viewer of these logs, with the records that are in memory.
    pub fn new(logs: Logs) -> Self {
        let mut this = Self {
            logs, watch: None, next: 0, shown: VecDeque::new(), order: 0, level: ListComboState::default(), filter: TextEdit::default(),
            used: Default::default(), selected: KeySet::default(), current: None, visible: 0..0, focused: false,
        };
        this.read();
        this
    }

    /// `wake` must make the app call [`poll`](Self::poll) soon, from any thread, such as `AppHandle::wake` or the waker
    /// of `AppSpec::setup`. Without it, new records show when something else wakes the app.
    pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) { self.watch = Some(self.logs.watch(wake)); }

    /// Reads the new records and applies the filters. Returns whether to build the view again.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        if self.used.0 != self.level.selected || self.used.1 != self.filter.text {
            self.used = (self.level.selected, self.filter.text.clone());
            self.next = 0;
            self.shown.clear();
            self.order += 1;
            self.read();
            // What can't be seen must not be copied.
            self.deselect_missing();
            // A user who looked for a record wants to see what is around it.
            if let Some(number) = self.current { tx.scroll_key_to(format!("{ROWS}/{number}"), 72.0); }
            return true;
        }
        if self.watch.as_ref().is_some_and(|watch| !watch.take()) { return false }
        let changed = self.read() | self.forget_old();
        // With the usual motion, more new records than fit in the view leave it empty for a frame.
        if changed { tx.instant() }
        changed
    }

    /// Reads the records that it has not read, and returns whether it shows one of them.
    fn read(&mut self) -> bool {
        let new = self.logs.records_from(self.next);
        let Some(last) = new.last() else { return false };
        self.next = last.number + 1;
        let (before, level, text) = (self.shown.len(), FILTERS[self.used.0], self.used.1.to_lowercase());
        self.shown.extend(new.into_iter().filter(|record| {
            record.level <= level && (text.is_empty() || record.message.to_lowercase().contains(&text) || record.target.to_lowercase().contains(&text))
        }));
        self.shown.len() > before
    }

    /// Drops the rows whose records are not in memory any more, and returns whether there were any.
    ///
    /// Each time, Rune reads the keys of all rows, so this waits until a sixteenth of them can go.
    fn forget_old(&mut self) -> bool {
        let oldest = self.logs.oldest();
        let gone = self.shown.partition_point(|record| record.number < oldest);
        if gone == 0 || gone * 16 < self.shown.len() { return false }
        self.shown.drain(..gone);
        self.order += 1;
        self.deselect_missing();
        true
    }

    /// Deselects the records that have no row any more.
    fn deselect_missing(&mut self) {
        self.selected = self.selected.iter().filter(|key| key.parse().is_ok_and(|number| self.place(number).is_some())).cloned().collect();
        self.select(list_selection::reconcile_anchor);
    }

    fn place(&self, number: u64) -> Option<usize> { self.shown.binary_search_by_key(&number, |record| record.number).ok() }

    /// The selected records as they are in the log file, one after the other.
    pub fn selected_text(&self) -> String {
        let mut places: Vec<usize> = self.selected.iter().filter_map(|key| self.place(key.parse().ok()?)).collect();
        places.sort_unstable();
        let lines: Vec<String> = places.into_iter().map(|i| self.shown[i].to_string()).collect();
        lines.join("\n")
    }

    /// Changes the selection with the rules of Ruwel's lists.
    fn select<R>(&mut self, change: impl FnOnce(&[ListRow], &mut ListSelection) -> R) -> R {
        let keys: Vec<String> = self.shown.iter().map(|record| record.number.to_string()).collect();
        let rows: Vec<ListRow> = keys.iter().map(|key| ListRow { key, selectable: true }).collect();
        let mut selection = ListSelection { selected: self.selected.clone(), anchor: self.current.and_then(|number| self.place(number)) };
        let result = change(&rows, &mut selection);
        list_selection::sync_anchor(&rows, &self.selected, &mut selection);
        self.selected = selection.selected;
        self.current = selection.anchor.and_then(|i| self.shown.get(i)).map(|record| record.number);
        result
    }

    fn key(&mut self, k: &KeyEvent, tx: &mut Tx) -> bool {
        if k.is_command('c') { return self.copy(tx) }
        let Some(key) = list_key(k) else { return false };
        let mods = Mods { shift: k.mods.shift, ctrl: k.mods.ctrl, meta: k.mods.cmd };
        let (page, last) = (self.visible.len(), self.shown.len().checked_sub(1));
        let last_visible = self.visible.end.checked_sub(1).min(last);
        let step = matches!(key, ListKey::Up | ListKey::Down | ListKey::PageUp | ListKey::PageDown);
        let handled = match last_visible {
            // Ruwel's lists start at the first row, but here the newest records are in view.
            Some(i) if step && self.current.is_none() => { self.select(|rows, selection| list_selection::select_among(rows, selection, [i])); true }
            _ => self.select(|rows, selection| list_selection::key_down(rows, selection, SelectionMode::Multiple, Bindings::host(), key, mods, page)),
        };
        if handled && key != ListKey::A && let Some(number) = self.current {
            tx.instant();
            tx.scroll_into_view_in(LIST, number.to_string());
        }
        // The keys that scroll must not scroll what is around the list.
        handled || key != ListKey::A
    }

    fn copy(&self, tx: &mut Tx) -> bool {
        let any = !self.selected.is_empty();
        if any { tx.copy(self.selected_text()) }
        any
    }
}

fn list_key(k: &KeyEvent) -> Option<ListKey> {
    Some(match k.key {
        Key::Up => ListKey::Up, Key::Down => ListKey::Down, Key::Home => ListKey::Home, Key::End => ListKey::End,
        Key::PageUp => ListKey::PageUp, Key::PageDown => ListKey::PageDown,
        _ if k.is_command('a') => ListKey::A,
        _ => return None,
    })
}

/// The viewer: the filters, the records, and the whole text of the one that was selected last. It fills the space it is in.
///
/// Put [`log_viewer_popup`] at the root of the window too.
pub fn log_viewer<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32,
    get: impl Fn(&S) -> &LogViewer + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut LogViewer + Copy + 'static,
) -> El {
    let (viewer, texts) = (get(s), &t.texts.app.log_viewer);
    let nothing = viewer.shown.is_empty() && !viewer.used.1.is_empty();
    let filter = SearchTextField::new(FILTER).placeholder(texts.filter.clone()).decorated(true).error(nothing).on_edit(move |s: &mut S| &mut get_mut(s).filter);
    let copy = IconButton::new(COPY, texts.copy.clone()).icon(AllIconsKeys::Actions::Copy).enabled(!viewer.selected.is_empty())
        .on_click_tx(move |s: &mut S, tx| { get(s).copy(tx); });
    let bar = row().w_full().gap(8.0).center_y()
        .child(list_combo_box(s, t, Some(icons), scale, levels(t, get, get_mut)).w(170.0))
        .child(filter.view(s, t, icons, scale, &viewer.filter).grow(1.0).min_w(0.0))
        .child(copy.view(s, t, icons, scale));
    col().w_full().h_full().gap(8.0)
        .child(bar)
        .child(col().w_full().grow(1.0).min_h(0.0)
            .child(col().w_full().grow(1.0).min_h(0.0).child(records(s, cx, t, scale, get, get_mut)))
            .child(divider(t, Orientation::Horizontal))
            .child(details(s, cx, t, scale, viewer)))
}

/// The open list of levels. `None` while it is closed.
pub fn log_viewer_popup<S: HasIx + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &LogViewer + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut LogViewer + Copy + 'static,
) -> Option<El> {
    get(s).level.open.then(|| list_combo_box_popup(s, cx, t, levels(t, get, get_mut)))
}

fn levels<S: 'static, G: Fn(&S) -> &LogViewer + Copy + 'static, M: Fn(&mut S) -> &mut LogViewer + Copy + 'static>(
    t: &Theme, get: G, get_mut: M,
) -> ListComboBoxProps<S, impl Fn(&S) -> &ListComboState + Copy + 'static, impl Fn(&mut S) -> &mut ListComboState + Copy + 'static> {
    let texts = &t.texts.app.log_viewer;
    let items = [&texts.all_levels, &texts.debug_and_up, &texts.info_and_up, &texts.warnings_and_errors, &texts.errors].into_iter().cloned().collect();
    ListComboBoxProps::keyed(LEVEL, LEVELS, true, items, move |s: &S| &get(s).level, move |s: &mut S| &mut get_mut(s).level)
}

fn records<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, scale: f32, get: impl Fn(&S) -> &LogViewer + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut LogViewer + Copy + 'static,
) -> El {
    let (viewer, theme) = (get(s), t.clone());
    let rows = col().key(ROWS).role("presentation").w_full().growth(GrowthSpec::default())
        .virtual_rows_key_with(viewer.shown.len(), t.global_metrics.row_height,
            move |s: &S, i, key| key(&get(s).shown[i].number.to_string()),
            move |s: &S, i| record_row(&theme, get(s), &get(s).shown[i], get_mut))
        .virtual_rows_version(viewer.order).virtual_rows_append_only().virtual_overscan(0.5, 0.25)
        .on_visible_rows(move |s: &mut S, visible| { get_mut(s).visible = visible; false });
    let keys = ScrollKeys { container: "log_viewer.view".into(), content: "log_viewer.content".into(), scrollbar: "log_viewer.scrollbar".into() };
    let list = bottom_following_container(s, cx, t, scale, keys, &t.scrollbar.system_style(cx), rows);
    // A press next to the rows doesn't take the focus, as in Ruwel's lists.
    let beside = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().keeps_text_selection().on_drag(|s: &mut S, d, _| interaction::note_press(s, d.phase));
    col().key(LIST).role("group").label(t.texts.app.log_viewer.records.clone()).w_full().h_full().focusable(true).no_focus_ring()
        .chain_on_focus_change(move |s: &mut S, focused, tx| { tx.instant(); get_mut(s).focused = focused; })
        .on_key(move |s: &mut S, k, tx| get_mut(s).key(k, tx))
        .child(beside)
        .child(list.w_full().h_full())
}

/// One line: the time, the level, the target, and the start of the message.
fn record_row<S: HasIx + 'static>(t: &Theme, viewer: &LogViewer, record: &Record, get_mut: impl Fn(&mut S) -> &mut LogViewer + Copy + 'static) -> El {
    let (number, colors, metrics) = (record.number, &t.simple_list_item.colors, &t.simple_list_item.metrics);
    let (selected, height) = (viewer.selected.contains(&number.to_string()), t.global_metrics.row_height);
    let normal = colors.content_for(selected, viewer.focused).unwrap_or(t.content_color);
    // Gray is hard to read on the fill of a selected row.
    let (gray, style) = (if selected { normal } else { t.global_colors.text.info }, t.editor_text_style.to_rune());
    let part = |label: String, color| text(label).font(style).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(color);
    // JetBrains Mono, like most fonts for code, has characters 0.6 em wide.
    let chars = |count: f32| (count * style.size * 0.6).ceil();
    let level = match record.level {
        // As hard to read as gray on that fill.
        Level::Error => if selected { normal } else { t.global_colors.text.error },
        // The theme's colour for the text of a warning is the one of normal text. The darkest yellow of the light palette is hard to read
        // on a selected row.
        Level::Warn => if t.is_dark { t.palette.yellow(7) } else { rune::color::hex("#8C5703").expect("valid hex") },
        Level::Info => normal,
        Level::Debug | Level::Trace => gray,
    };
    let more = record.message.trim_end().matches('\n').count();
    let mut line = row().w_full().h_full().center_y().gap(chars(1.0)).pl(metrics.inner_padding.start).pr(metrics.inner_padding.end)
        .child(part(time(record), gray).w(chars(12.0)))
        .child(part(record.level.to_string(), level).w(chars(5.0)))
        .child(part(record.target.clone(), gray).truncate().w(chars(18.0)))
        .child(part(first_line(&record.message), normal).truncate().grow(1.0).min_w(0.0));
    if more > 0 { line = line.child(part(fill_count(&t.texts.app, &t.texts.app.log_viewer.more_lines, more as u64, &[]), gray)) }
    if let Some(fill) = colors.background_for(selected, viewer.focused) {
        let inner = height - metrics.outer_padding.top - metrics.outer_padding.bottom;
        line = line.fill(fill).radius(metrics.selection_background_corner_size.resolve(inner, inner));
    }
    let press = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().on_drag(move |s: &mut S, d, tx| {
        interaction::note_press(s, d.phase);
        if d.phase != Phase::Down { return }
        tx.instant();
        tx.focus(LIST, false);
        let mods = Mods { shift: tx.mods().shift, ctrl: tx.mods().ctrl, meta: tx.mods().cmd };
        get_mut(s).select(|rows, selection| list_selection::press(rows, selection, SelectionMode::Multiple, Bindings::host(), mods, &number.to_string()));
    });
    row().w_full().h(height).pl(metrics.outer_padding.start).pr(metrics.outer_padding.end).pt(metrics.outer_padding.top).pb(metrics.outer_padding.bottom)
        .child(line)
        .child(press)
}

fn details<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, scale: f32, viewer: &LogViewer) -> El {
    let record = viewer.current.filter(|number| viewer.selected.contains(&number.to_string())).and_then(|number| viewer.place(number)).map(|i| &viewer.shown[i]);
    let bar = t.scrollbar.system_style(cx);
    let shown = match record {
        // The tabs are only for the file.
        Some(record) => wrapping_text(&t.editor_text_style, scale, record.to_string().replace("\n\t", "\n")).color(t.content_color).selectable(true).trailing_space_on_double_click(false),
        None => wrapping_text(&t.default_text_style, scale, &*t.texts.app.log_viewer.select_record).color(t.global_colors.text.info),
    };
    let keys = ScrollKeys { container: "log_viewer.details".into(), content: "log_viewer.details.content".into(), scrollbar: "log_viewer.details.scrollbar".into() };
    let padded = col().w_full().pl(8.0).pr(8.0 + scrollbar_content_safe_padding(&bar)).pt(8.0).pb(8.0).child(shown);
    vertically_scrollable_container(s, cx, t, scale, keys, &bar, padded).w_full().h(DETAILS)
}

/// `08:15:02.123`, in UTC as in the file.
fn time(record: &Record) -> String {
    let since = record.time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let second = since.as_secs() % 86_400;
    format!("{:02}:{:02}:{:02}.{:03}", second / 3600, second / 60 % 60, second % 60, since.subsec_millis())
}

fn first_line(message: &str) -> String {
    message.lines().next().unwrap_or_default().chars().take(ROW_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect()
}
