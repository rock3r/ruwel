//! Shows the background tasks of an app: an indicator for its status bar, and a popup with the list. See
//! `docs/background-tasks.md`.
//!
//! IntelliJ is the reference, because Jewel has no such component: `InfoAndProgressPanel`, `InlineProgressIndicator` and
//! `ProcessPopup`. The metrics are theirs.
use rune::{Align, Cx, El, Key, ScrollSpec, Side, Tx, col, el, row, text};
use ruwel::{
    HasIx, IconButton, Icons, Orientation, Theme, UiKey, divider, horizontal_progress_bar, indeterminate_horizontal_progress_bar,
    icons::AllIconsKeys,
    popup::{PopupHandlers, PopupPlacement, PopupProperties, native_border, popup_view},
};
use ruwel_app_core::tasks::{Running, TaskId, Tasks};

use crate::texts::{fill, fill_count};

/// The key of the indicator, and the start of the keys of its parts.
pub const INDICATOR: &str = "tasks";
/// The button that shows and hides the popup.
pub const SHOW: &str = "tasks.show";
/// The button that cancels the task in the indicator.
pub const CANCEL: &str = "tasks.cancel";
pub const POPUP: &str = "tasks.popup";
/// The button in the popup that hides it.
pub const HIDE: &str = "tasks.popup.hide";
/// The key of the button in the popup that cancels this task.
pub fn cancel_key(id: TaskId) -> String { format!("{POPUP}.cancel.{}", id.0) }

const BAR: f32 = 104.0;
/// The most points of the text in the indicator.
const TEXT: f32 = 260.0;
const WIDTH: f32 = 360.0;
/// Then the list scrolls.
const MAX_LIST: f32 = 320.0;
const INSET: f32 = 13.0;
const ICON_BUTTON: f32 = 24.0;

/// The popup is not focusable in Compose's sense, so the user can go on to work in the window while it is open. A click outside it
/// leaves it open, as in IntelliJ. It takes the keys only while the focus is in it.
const PROPERTIES: PopupProperties = PopupProperties { dismiss_on_click_outside: false, ..PopupProperties::NOT_FOCUSABLE };

/// What the app keeps: its tasks, and whether the popup is open. The app connects `tasks` before it runs
/// ([`ruwel_app_core::tasks::connect`]) and calls [`poll`]. A window can have one.
pub struct TaskList<S: 'static> {
    pub tasks: Tasks<S>,
    open: bool,
    /// What had the focus when the popup opened.
    back: Option<UiKey>,
    /// The button in the popup that has the focus, and its place among them.
    focused: Option<(UiKey, usize)>,
}

impl<S> Default for TaskList<S> {
    fn default() -> Self { Self { tasks: Tasks::default(), open: false, back: None, focused: None } }
}

impl<S> TaskList<S> {
    /// The buttons of the popup, in the order of Tab. A task that is stopping can't be cancelled again.
    fn buttons(&self) -> Vec<UiKey> {
        [HIDE.into()].into_iter().chain(self.tasks.running().iter().filter(|task| !task.stopping()).map(|task| cancel_key(task.id()).into())).collect()
    }
}

/// Call it from the app's poll: it closes the popup after the last task, and gives the focus to another button of the popup when
/// the one that had it went with its task. It says whether to draw again.
pub fn poll<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut TaskList<S>) -> bool {
    let now = s.ix().focused.clone();
    let list = get_mut(s);
    if !list.open { return false }
    if list.tasks.running().is_empty() { close(s, tx, get_mut); return true }
    let buttons = list.buttons();
    let place = |key: &UiKey| buttons.iter().position(|button| button == key);
    if let Some(key) = now && let Some(at) = place(&key) { list.focused = Some((key, at)); return false }
    let Some((_, at)) = list.focused.take().filter(|(key, _)| place(key).is_none()) else { return false };
    tx.focus_when_shown(buttons[at.min(buttons.len() - 1)].clone(), false);
    true
}

fn toggle<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut TaskList<S>) {
    if get_mut(s).open { return close(s, tx, get_mut) }
    let back = s.ix().focused.clone();
    let list = get_mut(s);
    (list.open, list.back) = (true, back);
    tx.focus_when_shown(HIDE, false);
}

fn close<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut TaskList<S>) {
    let now = s.ix().focused.clone();
    let list = get_mut(s);
    list.open = false;
    let (back, inside) = (list.back.take(), list.focused.take().is_some());
    // Not when the user went on to work in the window.
    if let Some(back) = back && (inside || now.is_none()) { tx.focus(back, false) }
}

/// The oldest task, with its progress, a button to cancel it, and how many more there are: for the end of the status bar. `None`
/// while nothing runs. A click on the text opens the popup, which [`task_popup`] draws.
pub fn task_indicator<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &TaskList<S>, get_mut: impl Fn(&mut S) -> &mut TaskList<S> + Copy + 'static) -> Option<El> {
    let running = get(s).tasks.running();
    let task = running.first()?;
    let (id, more) = (task.id(), running.len() - 1);
    let (texts, title, progress) = (&t.texts.app.tasks, task.title(), task.progress().text.as_str());
    let shown = if task.stopping() { fill(&texts.stopping_task, &[("task", title)]) }
        else if title.is_empty() || progress.is_empty() { format!("{title}{progress}") }
        else { fill(&texts.progress, &[("task", title), ("progress", progress)]) };
    let label = if more > 0 { fill_count(&t.texts.app, &texts.indicator_more, more as u64, &[("task", &shown)]) } else { fill(&texts.indicator, &[("task", &shown)]) };
    let show = IconButton::new(SHOW, label)
        .content(|content| row().center_y().gap(4.0).px(4.0).shrink()
            .child(line(t, shown).color(content.color).truncate().shrink().max_w(TEXT))
            .children((more > 0).then(|| line(t, format!("+{more}")).color(t.global_colors.text.info))))
        .on_click_tx(move |s: &mut S, tx| toggle(s, tx, get_mut))
        .view(s, t, icons, cx.env().scale).shrink();
    // Where there is no room, the text gets shorter.
    Some(row().key(INDICATOR).center_y().shrink()
        .child(show)
        .child(bar(t, task, BAR, cx.env().scale).ml(4.0).mr(4.0))
        .child(cancel_button(s, cx, t, icons, CANCEL.into(), task, move |s: &mut S, _| get_mut(s).tasks.cancel(id))))
}

/// The list of all tasks, over the indicator. Attach it at the root of the window, after everything it covers. `None` while it is
/// closed.
pub fn task_popup<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &TaskList<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut TaskList<S> + Copy + 'static) -> Option<El> {
    if !get(s).open || get(s).tasks.running().is_empty() { return None }
    let handlers = PopupHandlers::dismiss(move |s: &mut S, tx| close(s, tx, get_mut)).key(move |s: &mut S, key, tx| {
        if key.key != Key::Tab { return false }
        let buttons = get_mut(s).buttons();
        let at = s.ix().focused.as_ref().and_then(|focused| buttons.iter().position(|button| button == focused)).unwrap_or(0);
        let next = if key.mods.shift { at + buttons.len() - 1 } else { at + 1 } % buttons.len();
        tx.focus(buttons[next].clone(), true);
        true
    });
    let placement = PopupPlacement::Anchored { anchor: INDICATOR.into(), side: Side::Top, align: Align::End, gap: 10.0 };
    let (t, icons) = (t.clone(), icons.clone());
    Some(popup_view(s, cx, POPUP, PROPERTIES, handlers, placement, move |s, cx| {
        let (t, icons, scale, running) = (&t, &icons, cx.env().scale, get(s).tasks.running());
        let (style, border, texts) = (&t.popup_container, native_border(t), &t.texts.app.tasks);
        let corner = style.metrics.corner_size.resolve(WIDTH, 0.0);
        let title = row().w_full().center_y().px(INSET)
            .child(line(t, texts.title.clone()).color(t.content_color).grow(1.0))
            .child(IconButton::new(HIDE, texts.hide.clone()).icon(AllIconsKeys::General::HideToolWindow).on_click_tx(move |s: &mut S, tx| close(s, tx, get_mut)).view(s, t, icons, scale));
        let rows = running.iter().enumerate().flat_map(|(i, task)| {
            let id = task.id();
            let below = if task.stopping() { &*texts.stopping } else { &task.progress().text };
            // The rows have keys, so that a button keeps the focus when a row above it goes.
            let above = (i > 0).then(|| divider(t, Orientation::Horizontal).mt(14.0).mb(10.0).key(format!("{POPUP}.divider.{}", id.0)));
            let row = col().key(format!("{POPUP}.task.{}", id.0)).w_full()
                .child(line(t, task.title()).color(t.content_color).truncate().w_full().px(INSET))
                .child(row().w_full().center_y().px(INSET).gap(10.0)
                    .child(bar(t, task, WIDTH - 2.0 * INSET - 10.0 - ICON_BUTTON, scale))
                    .child(cancel_button(s, cx, t, icons, cancel_key(id).into(), task, move |s: &mut S, _| get_mut(s).tasks.cancel(id))))
                .child(line(t, below).color(t.global_colors.text.info).truncate().w_full().px(INSET));
            above.into_iter().chain([row])
        });
        col().w(WIDTH).pt(10.0).pb(18.0).gap(8.0).role("group").label(texts.title.clone())
            .fill(style.colors.background).radius(corner)
            .child(title)
            .child(col().w_full().max_h(MAX_LIST).scroll(ScrollSpec { stick_bottom: false }).a11y_clip().children(rows))
            // Over the lines between the tasks, which are as wide as the popup.
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(corner).border(border.0, border.1).inert().a11y_hidden())
    }))
}

fn cancel_button<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, key: UiKey, task: &Running, cancel: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    IconButton::new(key, fill(&t.texts.app.tasks.cancel, &[("task", task.title())])).icon(AllIconsKeys::Process::Stop).enabled(!task.stopping()).on_click_tx(cancel).view(s, t, icons, cx.env().scale)
}

/// The bar of a task, with what a screen reader says about it.
fn bar(t: &Theme, task: &Running, width: f32, scale: f32) -> El {
    let fraction = task.progress().fraction;
    let bar = match fraction {
        Some(fraction) => horizontal_progress_bar(t, fraction).w(width),
        None => indeterminate_horizontal_progress_bar(t, width, scale),
    };
    let bar = bar.role("progressbar").label(task.title().to_owned());
    match fraction { Some(fraction) => bar.range_value((f64::from(fraction) * 100.0).round(), 0.0, 100.0), None => bar }
}

fn line(t: &Theme, content: impl Into<String>) -> El { text(content.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line() }
