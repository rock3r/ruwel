//! The history of the notifications as a panel, and the button of a toolbar that opens it.
//!
//! The reference is the "Timeline" of IntelliJ's Notifications tool window: `NotificationsPanel`, `NotificationsToolWindow` and
//! `IdeNotificationArea`. The metrics are theirs.
use super::{ACTION_GAP, Balloons, MENU, about, balloon_of, button_style, focused, kind_icon, kind_name, menu_entries, menu_props};
use crate::texts::{fill, fill_count};
use rune::{Cx, El, HourCycle, Key, KeyEvent, LocalTime, Mods, Tx, col, row, text};
use ruwel::{
    ChainHandlers, HasIx, HasScrolls, IconButton, IconButtonKind, IconHints, IconLayer, IconLayout, Icons, Theme,
    icons::AllIconsKeys,
    link::link_with_style,
    menu::{MenuState, menu_opener},
    popup,
    scrollable_container::{ScrollKeys, scrollbar_content_safe_padding},
    theme::{AppTexts, TextStyle},
    vertically_scrollable_container,
    wrapping::wrapping_text,
};
use rune_i18n::{DateSkeleton, LocaleFormats, TimeZone};
use ruwel_app_core::notifications::{Entry, Kind, NotificationId, Notifications, run};

/// The panel. The other parts have keys that start with it.
pub const HISTORY: &str = "notification_history";
/// The link that empties the history.
pub const CLEAR: &str = "notification_history.clear";
/// The button of a toolbar or a status bar: see [`history_button`].
pub const HISTORY_BUTTON: &str = "notification_history.button";
/// The item of an entry's menu that takes it out of the history.
pub const REMOVE: &str = "notifications.menu.remove";
const VIEW: &str = "notification_history.view";
pub fn entry_key(id: NotificationId) -> String { format!("{HISTORY}.{}", id.0) }
pub fn entry_more_key(id: NotificationId) -> String { format!("{HISTORY}.{}.more", id.0) }
/// `i` is the place in [`Entry::actions`].
pub fn entry_action_key(id: NotificationId, i: usize) -> String { format!("{HISTORY}.{}.action.{i}", id.0) }

const DAY: i64 = 24 * 60 * 60 * 1000;

/// The history, the newest notification at the top. It fills the space it is in, and draws no background.
///
/// All notifications become read when the panel goes away. So those that were new when it opened, or that came since then, keep their
/// mark as long as it shows. The balloons close when it opens, because it has their notifications.
///
/// It needs [`balloon_menu`](super::balloon_menu) at the root of the window for the menus of the entries.
pub fn history<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> El {
    let (scale, info) = (cx.env().scale, t.global_colors.text.info);
    let entries = get(s).notifications.history();
    let panel = col().key(HISTORY).w_full().h_full().gap(8.0).pt(8.0)
        .on_mount(move |s: &mut S, tx| {
            if focused(tx).as_deref().and_then(balloon_of).is_some() { tx.blur() }
            get_mut(s).notifications.hide_balloons();
        })
        .on_unmount(move |s: &mut S, tx| {
            let list = get_mut(s);
            list.notifications.mark_all_read();
            (list.current, list.pointed, list.in_history) = (None, None, false);
            if list.menu.take_if(|_| list.menu_in_history).is_some() { popup::closed(s, tx) }
        });
    if entries.is_empty() {
        let empty = wrapping_text(&t.default_text_style, scale, &*t.texts.app.notifications.empty).color(info);
        return panel.child(col().w_full().grow(1.0).center().px(8.0).child(empty));
    }
    let now = cx.unix_ms();
    // "Today" can be over at the next full hour. Not each day has 24 of them.
    let local = LocalTime::at(now);
    cx.wake_at_unix(now - now.rem_euclid(1000) + 1000 * i64::from(3600 - local.minute * 60 - local.second));

    let formats = formats(&t.texts.app, cx.system_hour_cycle());

    let clear = link_with_style(s, t, &t.link, scale, CLEAR, t.texts.app.notifications.clear_all.clone(), true, move |s: &mut S, _| get_mut(s).notifications.clear());
    let header = row().w_full().justify_between().pl(18.0).pr(20.0)
        .child(text(t.texts.app.notifications.title.clone()).font(small(t).to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(info).a11y_hidden()).child(clear);
    let bar = t.scrollbar.system_style(cx);
    let list = col().role("list").label(t.texts.app.notifications.title.clone()).w_full().gap(10.0).pl(8.0).pr(scrollbar_content_safe_padding(&bar).max(10.0)).pb(8.0)
        .children(entries.iter().rev().enumerate().map(|(i, one)| entry(s, cx, t, icons, (i, now, &formats), one, get, get_mut)));
    let keys = ScrollKeys { container: VIEW.into(), content: "notification_history.content".into(), scrollbar: "notification_history.scrollbar".into() };
    let list = vertically_scrollable_container(s, cx, t, scale, keys, &bar, list);
    panel.child(header).child(col().w_full().grow(1.0).min_h(0.0).child(list.w_full().h_full()))
}

/// IntelliJ's "medium" font of the new UI: one point smaller than the default one.
fn small(t: &Theme) -> TextStyle { let plain = &t.default_text_style; TextStyle { font_size: plain.font_size - 1.0, ..plain.clone() } }

/// `at` is the place in the list, the time now, and how a time looks.
#[allow(clippy::too_many_arguments)]
fn entry<S: HasIx + HasScrolls>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, at: (usize, i64, &LocaleFormats), entry: &Entry<S>,
    get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static,
) -> El {
    let (id, scale, list) = (entry.id(), cx.env().scale, get(s));
    let texts = &t.texts.app;
    let time = when(texts, at.2, entry.time(), at.1);
    // Tab goes to one entry and its links. The arrow keys go to the others.
    let stop = list.current.map_or(at.0 == 0, |current| current == id);
    let opens = list.menu_is(id, true);

    let plain = &t.default_text_style;
    let body = |style: &TextStyle, content: &str| wrapping_text(style, scale, content).color(t.content_color).selectable(true).trailing_space_on_double_click(false);
    let title = (!entry.title().is_empty()).then(|| body(&TextStyle { font_weight: 700.0, ..plain.clone() }, entry.title()));
    let words = (!entry.text().is_empty()).then(|| body(plain, entry.text()));
    let (first, below) = if title.is_some() { (title, words) } else { (words, None) };

    // The hover colour of the theme is the one of a new entry.
    let style = button_style(t, rune::color::hex(if t.is_dark { "#FFFFFF1A" } else { "#0000001A" }).expect("valid hex"));
    let more = IconButton::new(entry_more_key(id), fill(&texts.notifications.more, &[("notification", about(entry))])).style(&style).icon(AllIconsKeys::Actions::More).on_click_tx(move |s: &mut S, tx| {
        // A click on the button while its menu is open closes the menu.
        if get(s).menu.is_some() { return }
        let list = get_mut(s);
        (list.menu, list.menu_in_history, list.menu_state) = (Some(id), true, MenuState::default());
        popup::opened(s, MENU);
        s.ix_mut().focused_behind = focused(tx);
    }).view(s, t, icons, scale).focusable(stop);
    let more = menu_opener(more, entry_more_key(id), move |s: &S| get(s).menu_is(id, true), &menu_props(id, true, get, get_mut), menu_entries(list, texts, id, true, get_mut));
    // As in IntelliJ, it only shows where the user is.
    let more = more.opacity(if opens || list.pointed == Some(id) || list.in_history && stop { 1.0 } else { 0.0 });

    let head = row().w_full().gap(10.0)
        .child(row().grow(1.0).min_w(0.0).children(first))
        .child(more)
        .child(text(time.clone()).font(small(t).to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(t.global_colors.text.info));
    let actions = (!entry.actions().is_empty()).then(|| row().w_full().flex_wrap().gap(ACTION_GAP).children(entry.actions().iter().enumerate().map(|(i, action)| {
        link_with_style(s, t, &t.link, scale, entry_action_key(id, i), action.label().to_owned(), true, move |s: &mut S, tx| {
            // Its links go. Before the action, which can move the focus itself.
            if get_mut(s).notifications.get(id).is_some_and(|entry| entry.actions().get(i).is_some_and(|action| action.closes())) { tx.focus(entry_key(id), tx.focus_visible()) }
            run(s, tx, id, i, |s| &mut get_mut(s).notifications)
        }).focusable(stop)
    })));

    let label = [entry.title(), entry.text()].map(|part| part.trim_end_matches('.')).into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(". ");
    let label = fill(if entry.read() { &texts.notifications.entry } else { &texts.notifications.entry_unread }, &[("kind", kind_name(texts, entry.kind())), ("text", &label), ("time", &time)]);
    let icon = icons.icon_themed(kind_icon(entry.kind()), &IconHints::int_ui(t.is_dark), 16.0, scale).a11y_hidden();
    let card = row().key(entry_key(id)).role("listitem").label(label).position_in_set(at.0 + 1, list.notifications.history().len())
        .w_full().gap(7.0).padding(10.0).radius(6.0)
        .focusable(true).tab_index(if stop { 0 } else { -1 })
        .chain_on_hover_change(move |s: &mut S, inside, tx| {
            tx.instant();
            let pointed = &mut get_mut(s).pointed;
            if inside { *pointed = Some(id) } else if *pointed == Some(id) { *pointed = None }
        })
        .on_focus_within_change(move |s: &mut S, inside, tx| {
            tx.instant();
            let list = get_mut(s);
            if inside { (list.current, list.in_history) = (Some(id), true) } else if list.current == Some(id) { list.in_history = false }
        })
        .on_key(move |s: &mut S, key, tx| press(s, key, tx, id, get_mut))
        .child(icon)
        .child(col().grow(1.0).min_w(0.0).gap(8.0).child(head).children(below).children(actions));
    let card = if entry.read() { card } else { card.fill(if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) }) };
    // Inside the card: the view cuts what is outside.
    card.focus_ring(t.global_metrics.outline_width, -t.global_metrics.outline_width, t.global_colors.outlines.focused)
}

/// The keys of the entry that has the focus, or of a link in it.
fn press<S: 'static>(s: &mut S, key: &KeyEvent, tx: &mut Tx, id: NotificationId, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> bool {
    if key.mods != Mods::NONE { return false }
    // The newest one is the first.
    let ids: Vec<_> = get_mut(s).notifications.history().iter().rev().map(Entry::id).collect();
    let Some(at) = ids.iter().position(|other| *other == id) else { return false };
    let to = match key.key {
        Key::Up => at.saturating_sub(1),
        Key::Down => (at + 1).min(ids.len() - 1),
        Key::Home => 0,
        Key::End => ids.len() - 1,
        Key::PageUp | Key::PageDown => { page::<S>(tx, ids, at, key.key == Key::PageDown); return true }
        Key::Delete | Key::Backspace => { remove(s, tx, id, get_mut); return true }
        _ => return false,
    };
    // Then the key can scroll a long text.
    if to == at { return false }
    go(tx, ids[to]);
    true
}

/// Goes as far as the entry that has the focus stays in the view. When the view shows only a part of that one, it scrolls first.
fn page<S: 'static>(tx: &mut Tx, ids: Vec<NotificationId>, at: usize, down: bool) {
    tx.read_elements(move |_: &mut S, elements, tx| {
        // The top and the bottom.
        let place = |key: &str| elements.iter().find(|element| element.key.as_deref() == Some(key)).map(|element| (element.rect[1], element.rect[1] + element.rect[3]));
        let entry = |i: usize| place(&entry_key(ids[i])).unwrap_or_default();
        let (Some(view), now) = (place(VIEW), entry(at)) else { return };
        tx.instant();
        if if down { now.1 > view.1 + 1.0 } else { now.0 < view.0 - 1.0 } { return tx.scroll_page(entry_key(ids[at]), if down { 1 } else { -1 }) }
        let room = view.1 - view.0;
        let to = if down { (at + 1..ids.len()).take_while(|i| entry(*i).1 - now.0 <= room).last().unwrap_or((at + 1).min(ids.len() - 1)) }
            else { (0..at).rev().take_while(|i| now.1 - entry(*i).0 <= room).last().unwrap_or(at.saturating_sub(1)) };
        go(tx, ids[to]);
    });
}

fn go(tx: &mut Tx, id: NotificationId) {
    tx.instant();
    tx.focus(entry_key(id), true);
    // Without it, the view glides there.
    tx.scroll_into_view_in(VIEW, entry_key(id));
}

/// Takes the entry out of the history. The focus goes to the one below it.
fn remove<S: 'static>(s: &mut S, tx: &mut Tx, id: NotificationId, get_mut: impl Fn(&mut S) -> &mut Balloons<S>) {
    tx.instant();
    let list = get_mut(s);
    let next = after(&list.notifications, id);
    list.notifications.remove(id);
    list.current = next;
    match next { Some(next) => tx.focus(entry_key(next), tx.focus_visible()), None => tx.blur() }
}

/// The entry that takes the place of this one when it goes.
pub(super) fn after<S>(list: &Notifications<S>, id: NotificationId) -> Option<NotificationId> {
    let at = list.history().iter().position(|entry| entry.id() == id)?;
    list.history().get(at.checked_sub(1).unwrap_or(at + 1)).map(Entry::id)
}

/// How a time looks in the language of the texts. The clock is the one that the user chose in the system.
fn formats(texts: &AppTexts, cycle: HourCycle) -> LocaleFormats {
    let clock = if cycle.is_24_hour() { "h23" } else { "h12" };
    let tag = match texts.language.split_once("-u-") {
        Some((language, more)) => format!("{language}-u-hc-{clock}-{more}"),
        None => format!("{}-u-hc-{clock}", texts.language),
    };
    LocaleFormats::new(&tag)
}

/// The time today, or the day and the time.
fn when(texts: &AppTexts, formats: &LocaleFormats, time: i64, now: i64) -> String {
    let hour = || formats.time(time, DateSkeleton::Jm, TimeZone::Local);
    let day = |time: i64| (time + 1000 * i64::from(LocalTime::at(time).offset)).div_euclid(DAY);
    match day(now) - day(time) {
        0 => hour(),
        1 => fill(&texts.notifications.yesterday, &[("time", &hour())]),
        _ => formats.date_time(time, DateSkeleton::YMMMdJm, TimeZone::Local),
    }
}

/// A button with a bell, for a toolbar or a status bar. The bell has a dot while there are notifications that are not read: red when one
/// of them is an error, and blue otherwise. `open` says whether the panel shows. `on_click` opens and closes it.
#[allow(clippy::too_many_arguments)]
pub fn history_button<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, notifications: &Notifications<S>, open: bool, on_click: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    let label = match notifications.unread() {
        0 => t.texts.app.notifications.title.to_string(),
        unread => fill_count(&t.texts.app, &t.texts.app.notifications.title_unread, unread as u64, &[]),
    };
    let error = notifications.history().iter().any(|entry| !entry.read() && entry.kind() == Kind::Error);
    // IntelliJ's `IconBadge.errorBackground` and `IconBadge.infoBackground`.
    let dot = match (error, t.is_dark) { (true, false) => [0xE5, 0x57, 0x65, 0xFF], (true, true) => [0xDB, 0x5C, 0x5C, 0xFF], (false, false) => [0x58, 0x8C, 0xF3, 0xFF], (false, true) => [0x54, 0x8A, 0xF7, 0xFF] };
    let bell = AllIconsKeys::Toolwindows::Notifications;
    IconButton::new(HISTORY_BUTTON, label).kind(IconButtonKind::Toggleable(open)).content(|content| {
        if notifications.unread() == 0 { return IconButton::<S>::slot_icon_selectable(content, icons, bell, 16.0, cx.env().scale) }
        // White while the button is on, as `slot_icon_selectable` draws it.
        let on = t.icon_button.colors.selectable_foreground_for(content.state).is_some();
        let layout = if on { IconLayout::new().stroke([0xFF; 4]) } else { IconLayout::new() };
        // The blue one does not show on the blue button.
        let dot = if on && !error { [0xFF; 4] } else { dot };
        icons.icon_layered(&[IconLayer::key(bell, layout), IconLayer::default_badge(dot)], t.is_dark, None, cx.env().scale).role("image")
    }).on_click_tx(on_click).view(s, t, icons, cx.env().scale)
}
