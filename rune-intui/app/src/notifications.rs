//! Shows the notifications of an app as balloons in the corner of the window, and their history as a panel. See
//! `docs/notifications.md`.
//!
//! IntelliJ is the reference, because Jewel has no such component: `NotificationsManagerImpl`, `BalloonLayoutImpl`,
//! `BalloonLayoutConfiguration` and `NotificationBalloonActionProvider`. The metrics are theirs.
use crate::texts::fill;
use rune::{Color, Cx, El, Key, LiveRegion, ScrollSpec, Tx, col, el, row};
use ruwel::{
    BannerKind, ChainHandlers, HasIx, IconButton, IconHints, Icons, Theme, UiKey,
    icons::{AllIconsKeys, IconKey},
    link::link_with_style,
    menu::{MenuEntry, MenuItem, MenuProps, MenuState, menu_opener, menu_state, menu_state_mut, popup_menu},
    menu_position::HorizontalAlignment,
    note_press, popup,
    theme::{AppTexts, IconButtonColors, IconButtonMetrics, IconButtonStyle, LinkColors, LinkStyle, Padding, Size, TextStyle, UnderlineBehavior},
    wrapping::wrapping_text,
};
use ruwel_app_core::notifications::{Entry, Kind, NotificationId, Notifications, VISIBLE, run};
use std::rc::Rc;

mod panel;
pub use panel::{CLEAR, HISTORY, HISTORY_BUTTON, REMOVE, entry_action_key, entry_key, entry_more_key, history, history_button};

/// The start of the keys of all parts.
const BALLOONS: &str = "notifications";
/// The layout linter takes an element with such a name as a layer of its own, which can cover what is below.
const LAYER: &str = "notifications__layer";
pub const MENU: &str = "notifications.menu";
/// The item of the menu that mutes the notification.
pub const MUTE: &str = "notifications.menu.mute";
pub fn balloon_key(id: NotificationId) -> String { format!("{BALLOONS}.{}", id.0) }
pub fn close_key(id: NotificationId) -> String { format!("{BALLOONS}.{}.close", id.0) }
pub fn more_key(id: NotificationId) -> String { format!("{BALLOONS}.{}.more", id.0) }
/// `i` is the place in [`Entry::actions`].
pub fn action_key(id: NotificationId, i: usize) -> String { format!("{BALLOONS}.{}.action.{i}", id.0) }
fn text_key(id: NotificationId) -> String { format!("{BALLOONS}.{}.text", id.0) }

/// The balloon that has the element with this key.
fn balloon_of(key: &str) -> Option<NotificationId> {
    let rest = key.strip_prefix(BALLOONS)?.strip_prefix('.')?;
    rest.split('.').next()?.parse().ok().map(NotificationId)
}

/// What has the focus. In a text field, that is an element without a key, and the field around it takes the focus back.
fn focused(tx: &Tx) -> Option<UiKey> { tx.focused_path()?.rsplit('/').find(|part| !part.starts_with('#')).map(|key| key.to_owned().into()) }

const WIDTH: f32 = 360.0;
/// IntelliJ's shadow is this wide around each balloon.
const MARGIN: f32 = 5.0;
/// From the left of the balloon to its text.
const TEXT_AT: f32 = 38.0;
/// From its text to its right.
const AFTER_TEXT: f32 = 22.0;
const ACTION_GAP: f32 = 16.0;
/// The buttons at the top right, with 2 points around their icon.
const BUTTON: f32 = 20.0;
const BUTTONS_AT: f32 = 7.0;
const BUTTONS_GAP: f32 = 8.0;
/// Then the text scrolls.
const MAX_LINES: f32 = 10.0;

type Save<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// What the app keeps: its notifications, and what the user does with the balloons. The app calls [`poll`]. A window can have one.
pub struct Balloons<S: 'static> {
    pub notifications: Notifications<S>,
    hovered: Option<NotificationId>,
    /// The notification whose menu is open, and whether the menu is the one of its entry in the history, and not of its balloon.
    menu: Option<NotificationId>,
    menu_in_history: bool,
    menu_state: MenuState,
    /// What had the focus before a balloon got it.
    back: Option<UiKey>,
    /// The entry of the history that Tab goes to, and whether the focus is in it. `None` is the newest one.
    current: Option<NotificationId>,
    in_history: bool,
    /// The entry under the pointer.
    pointed: Option<NotificationId>,
    /// How many notifications there were at the last poll, those that are gone too.
    seen: u64,
    save: Save<S>,
}

impl<S> Balloons<S> {
    /// `save` runs after the user muted something: write `notifications.muted()` to a file there.
    pub fn new(notifications: Notifications<S>, save: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        Self {
            notifications, hovered: None, menu: None, menu_in_history: false, menu_state: MenuState::default(), back: None, current: None, in_history: false,
            pointed: None, seen: 0, save: Rc::new(save),
        }
    }
    fn menu_is(&self, id: NotificationId, in_history: bool) -> bool { self.menu == Some(id) && self.menu_in_history == in_history }
}

/// Call it from the app's poll: it closes the balloons whose time is over, and tells a screen reader about the new ones. `texts` are
/// those of the app's theme. It says whether to draw again.
pub fn poll<S: HasIx>(s: &mut S, tx: &mut Tx, texts: &AppTexts, get_mut: impl Fn(&mut S) -> &mut Balloons<S>) -> bool {
    let active = s.ix().window_active;
    let focused = focused(tx);
    let list = get_mut(s);
    for id in list.notifications.take_unsaid() {
        let Some(entry) = list.notifications.get(id) else { continue };
        let words = [kind_name(texts, entry.kind()), entry.title(), entry.text()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>();
        tx.announce(words.join(". "), if entry.kind() == Kind::Error { LiveRegion::Assertive } else { LiveRegion::Polite });
    }
    let inside = focused.as_deref().and_then(balloon_of);
    if inside.is_none() && list.menu.is_none() { list.back = focused }
    // Nobody says that the pointer left a balloon that is gone.
    let used = [list.menu.filter(|_| !list.menu_in_history), inside, list.hovered].into_iter().flatten().find(|id| list.notifications.shows(*id));
    let (changed, next) = list.notifications.poll(tx.clock(), used, active);
    if let Some(next) = next { tx.wake_at(next) }
    // The app closed the balloon under the menu.
    let gone = list.menu.take_if(|id| if list.menu_in_history { list.notifications.get(*id).is_none() } else { !list.notifications.shows(*id) }).is_some();
    hold(list, tx);
    if gone { popup::closed(s, tx) }
    if changed || gone { tx.instant() }
    changed || gone
}

fn kind_name(texts: &AppTexts, kind: Kind) -> &str {
    let texts = &texts.notifications;
    match kind { Kind::Info => &texts.information, Kind::Warning => &texts.warning, Kind::Error => &texts.error }
}

/// What names a notification in the name of its button.
fn about<S>(entry: &Entry<S>) -> &str { if entry.title().is_empty() { entry.text() } else { entry.title() } }

/// New notifications do not move the entry of the history that the user is at.
fn hold<S>(list: &mut Balloons<S>, tx: &mut Tx) {
    let entries = list.notifications.history();
    // The history is full, and the oldest one had the focus.
    if list.current.is_some_and(|id| list.notifications.get(id).is_none()) {
        list.current = entries.first().map(Entry::id);
        if let Some(id) = list.current.filter(|_| list.in_history) { tx.focus(entry_key(id), tx.focus_visible()) }
    }
    let seen = entries.last().map_or(0, |entry| entry.id().0 + 1);
    if seen > list.seen && let Some(id) = list.menu.filter(|_| list.menu_in_history).or(list.current.filter(|_| list.in_history)).or(list.pointed) { tx.keep_on_screen(entry_key(id)) }
    list.seen = seen;
}

/// Moves the keyboard focus to the newest balloon, for a shortcut of the app. Tab reaches the balloons too, but only after everything
/// before them. Does nothing without a balloon.
pub fn focus<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut Balloons<S>) {
    if let Some(entry) = get_mut(s).notifications.balloons().next_back() { tx.focus(balloon_key(entry.id()), true) }
}

/// Gives the focus back to where it was, when it is in this balloon, which goes now.
fn leave<S: 'static>(s: &mut S, tx: &mut Tx, id: NotificationId, get_mut: impl Fn(&mut S) -> &mut Balloons<S>) {
    if focused(tx).as_deref().and_then(balloon_of) != Some(id) { return }
    match get_mut(s).back.clone() { Some(back) => tx.focus(back, tx.focus_visible()), None => tx.blur() }
}

fn close<S: 'static>(s: &mut S, tx: &mut Tx, id: NotificationId, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy) {
    leave(s, tx, id, get_mut);
    get_mut(s).notifications.close(id);
}

/// The balloons, the oldest at the bottom. Attach it after everything it covers, in an element that fills the part of the window whose
/// bottom right corner they belong to. Around them, it takes no clicks. `None` without a balloon.
pub fn balloons<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> Option<El> {
    let shown: Vec<_> = get(s).notifications.balloons().rev().map(|entry| balloon(s, cx, t, icons, entry, get, get_mut)).collect();
    (!shown.is_empty()).then(|| col().key(LAYER).pin(None, None, Some(MARGIN), Some(MARGIN)).gap(2.0 * MARGIN).children(shown))
}

/// The menu of the button with the three dots. Attach it at the root of the window, after everything. `None` while it is closed.
pub fn balloon_menu<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> Option<El> {
    let id = get(s).menu?;
    let in_history = get(s).menu_in_history;
    Some(popup_menu(cx, s, t, icons, menu_props(id, in_history, get, get_mut), menu_entries(get(s), &t.texts.app, id, in_history, get_mut)))
}

fn menu_entries<S: HasIx>(list: &Balloons<S>, texts: &AppTexts, id: NotificationId, in_history: bool, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> Vec<MenuEntry<S>> {
    let muted = list.notifications.get(id).is_some_and(|entry| list.notifications.is_muted(entry));
    let mute = MenuItem::with_tx(MUTE, texts.notifications.mute.clone(), move |s: &mut S, tx| {
        let list = get_mut(s);
        list.notifications.mute(id);
        let (back, save) = (list.back.clone(), list.save.clone());
        // The menu gives the focus back to a button in a balloon, which can be gone now.
        let behind = s.ix().focused_behind.as_deref().and_then(balloon_of);
        if behind.is_some_and(|id| !get_mut(s).notifications.shows(id)) { s.ix_mut().focused_behind = back }
        save(s, tx);
    }).enabled(!muted);
    let remove = in_history.then(|| MenuItem::with_tx(REMOVE, texts.notifications.remove.clone(), move |s: &mut S, _| {
        let list = get_mut(s);
        list.current = panel::after(&list.notifications, id);
        list.notifications.remove(id);
        // Its button is gone too.
        let next = list.current.map(|id| entry_key(id).into());
        s.ix_mut().focused_behind = next;
    }));
    remove.into_iter().chain([mute]).map(MenuEntry::Item).collect()
}

fn menu_props<S: HasIx>(id: NotificationId, in_history: bool, get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> MenuProps<S, impl Fn(&S) -> &MenuState + Copy + 'static, impl Fn(&mut S) -> &mut MenuState + Copy + 'static> {
    MenuProps {
        key: MENU.into(), anchor: if in_history { entry_more_key(id) } else { more_key(id) }.into(), alignment: HorizontalAlignment::END, focus_anchor_on_close: false, container_key: None,
        state: menu_state(move |s: &S| &get(s).menu_state), state_mut: menu_state_mut(move |s: &mut S| &mut get_mut(s).menu_state),
        on_dismiss: Rc::new(move |s: &mut S, _, tx: &mut Tx| if get_mut(s).menu.take().is_some() { popup::closed(s, tx) }),
    }
}

fn balloon<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, entry: &Entry<S>, get: impl Fn(&S) -> &Balloons<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Balloons<S> + Copy + 'static) -> El {
    let (id, scale, look) = (entry.id(), cx.env().scale, Look::new(t));
    let (title, actions) = (entry.title(), entry.actions());
    let texts = &t.texts.app;
    // The screen reader says which balloon a button belongs to.
    let about = [("notification", about(entry)), ("kind", kind_name(texts, entry.kind()))];
    let window = cx.window_size();
    // A narrow window, such as the browser of a phone, has less room.
    let width = WIDTH.min(window.0 - 2.0 * MARGIN).max(TEXT_AT + 100.0);
    let text_width = width - TEXT_AT - AFTER_TEXT;

    // The three-line form of IntelliJ has less space around it.
    let tight = !title.is_empty() && !entry.text().is_empty() && !actions.is_empty();
    let (top, below_title, above_actions, bottom) = if tight { (11.0, 3.0, 7.0, 14.0) } else { (15.0, 5.0, 5.0, 20.0) };
    let plain = &t.default_text_style;
    let bold = TextStyle { font_weight: 700.0, ..plain.clone() };
    // Beside the buttons there is less room.
    let beside = width - TEXT_AT - BUTTONS_AT - 2.0 * BUTTON - 2.0 * BUTTONS_GAP;
    // So that all balloons fit in the window.
    let line = plain.compose_lines(scale).map_or(t.body().line_height, |lines| lines.middle / scale);
    let room = (window.1 / VISIBLE as f32 - 100.0).clamp(2.0 * line, MAX_LINES * line);

    let words = col().pl(TEXT_AT).pt(top).pb(bottom)
        .children((!title.is_empty()).then(|| wrapping_text(&bold, scale, title).max_lines(2).color(look.text).w(beside)))
        .children((!entry.text().is_empty()).then(|| {
            let text = wrapping_text(plain, scale, entry.text()).color(look.text).w(if title.is_empty() { beside } else { text_width });
            col().key(text_key(id)).max_h(room).scroll(ScrollSpec { stick_bottom: false }).a11y_clip().mt(if title.is_empty() { 0.0 } else { below_title }).child(text)
        }))
        .children((!actions.is_empty()).then(|| row().flex_wrap().gap(ACTION_GAP).w(text_width).mt(above_actions).children(actions.iter().enumerate().map(|(i, action)| {
            link_with_style(s, t, &look.link, scale, action_key(id, i), action.label().to_owned(), true, move |s: &mut S, tx| {
                // Before the action, which can move the focus itself.
                if get_mut(s).notifications.get(id).is_some_and(|entry| entry.actions().get(i).is_some_and(|action| action.closes())) { leave(s, tx, id, get_mut) }
                run(s, tx, id, i, |s| &mut get_mut(s).notifications)
            }).preserve_focus_on_press(true)
        }))));

    let button = |key: String, name: String, icon: IconKey| IconButton::new(key, name).style(&look.button)
        .content(move |_| icons.icon_themed(icon.new_ui_path(), &IconHints::int_ui(true), 16.0, scale).role("image"));
    let open = get(s).menu_is(id, false);
    let more = button(more_key(id), fill(&texts.notifications.more, &about), AllIconsKeys::Actions::More).on_click_tx(move |s: &mut S, tx| {
        // A click on the button while its menu is open closes the menu.
        if get(s).menu.is_some() { return }
        let list = get_mut(s);
        (list.menu, list.menu_in_history, list.menu_state) = (Some(id), false, MenuState::default());
        popup::opened(s, MENU);
        // `Ix` does not know a text field.
        s.ix_mut().focused_behind = focused(tx);
    }).view(s, t, icons, scale).preserve_focus_on_press(true);
    let more = if open { more.fill(look.hover) } else { more };
    let more = menu_opener(more, more_key(id), move |s: &S| get(s).menu_is(id, false), &menu_props(id, false, get, get_mut), menu_entries(get(s), texts, id, false, get_mut));
    let close_button = button(close_key(id), fill(&texts.notifications.close, &about), AllIconsKeys::Ide::Notification::Close)
        .on_click_tx(move |s: &mut S, tx| close(s, tx, id, get_mut)).view(s, t, icons, scale).preserve_focus_on_press(true);

    // Under the text and the buttons: what is behind the balloon gets nothing of the pointer.
    let body = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden().preserve_focus_on_press(true)
        .on_drag(|s: &mut S, drag, _| note_press(s, drag.phase));
    el().key(balloon_key(id)).role("group").label(fill(&texts.notifications.balloon, &about)).w(width)
        .fill(look.background).radius(6.0).border(1.0, look.border)
        .chain_on_hover_change(move |s: &mut S, inside, tx| {
            tx.instant();
            let hovered = &mut get_mut(s).hovered;
            if inside { *hovered = Some(id) } else if *hovered == Some(id) { *hovered = None }
        })
        .on_key(move |s: &mut S, key, tx| {
            match key.key {
                Key::Escape => { tx.instant(); close(s, tx, id, get_mut) }
                Key::PageUp => tx.scroll_page(text_key(id), -1),
                Key::PageDown => tx.scroll_page(text_key(id), 1),
                _ => return false,
            }
            true
        })
        .child(body)
        .child(icons.icon_themed(kind_icon(entry.kind()), &IconHints::int_ui(true), 16.0, scale).pin(Some(14.0), Some(top), None, None).a11y_hidden())
        .child(words)
        .child(row().pin(None, Some(BUTTONS_AT), Some(BUTTONS_AT), None).gap(BUTTONS_GAP).child(more).child(close_button))
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind { Kind::Info => BannerKind::Information, Kind::Warning => BannerKind::Warning, Kind::Error => BannerKind::Error }.icon().new_ui_path()
}

/// The colours, which are the theme's `Notification.*` of IntelliJ. A balloon is dark in the light theme too.
struct Look { background: Color, border: Color, text: Color, hover: Color, link: LinkStyle, button: IconButtonStyle }

impl Look {
    fn new(t: &Theme) -> Self {
        let p = t.palette;
        let (background, border, link) = if t.is_dark { (p.gray(3), p.gray(4), p.blue(9)) } else { (p.gray(2), p.gray(2), p.blue(8)) };
        let hover = rune::color::hex("#FFFFFF1A").expect("valid hex");
        Self {
            background, border, text: p.gray(13), hover,
            link: LinkStyle {
                colors: LinkColors { content: link, content_disabled: link, content_focused: link, content_pressed: link, content_hovered: link, content_visited: link },
                underline_behavior: UnderlineBehavior::ShowOnHover, ..t.link.clone()
            },
            button: button_style(t, hover),
        }
    }
}

fn button_style(t: &Theme, hover: Color) -> IconButtonStyle {
    IconButtonStyle {
        colors: IconButtonColors {
            background_hovered: Some(hover), background_pressed: Some(hover), background_focused: None, border_focused: Some(t.global_colors.outlines.focused),
            border: None, border_hovered: None, border_pressed: None, ..t.icon_button.colors.clone()
        },
        metrics: IconButtonMetrics { corner_size: 4.0, border_width: t.global_metrics.outline_width, padding: Padding::hv(2.0, 2.0), min_size: Size::new(BUTTON, BUTTON) },
    }
}
