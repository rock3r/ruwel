//! The balloons of the notifications, driven without a window. Rune's clock moves only with the frames of the tests.
use rune::{App, AppSpec, Color, Cx, El, Env, Key, KeyEvent, LiveRegion, Mods, PaintCommand, PointerButton, Runtime, ScrollSpec, TextEdit, col, el, row};
use ruwel::{AccessibilityValue, ButtonKind, HasIx, HasScrolls, Icons, Ix, Scrolls, TextField, Theme, button, icons::Embedded, popup::headless_host};
use ruwel::theme::{AppTexts, NotificationTexts, Plural, Texts};
use ruwel_app::notifications::{Balloons, MENU, MUTE, action_key, balloon_key, balloon_menu, balloons, close_key, focus, history, more_key, poll};
use ruwel_app_core::notifications::{Group, Kind, Muted, Notification, NotificationId, Notifications, Show};
use ruwel_test::{TestWindow, Ui, text};
use serde_json::Value;
use std::sync::Arc;

#[path = "notifications/panel.rs"]
mod panel;

struct State { ix: Ix, icons: Icons, list: Balloons<State>, field: TextEdit, clicks: Vec<&'static str>, saved: String, dark: bool, scrolls: Scrolls, panel: bool, texts: AppTexts }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}
type Rt = Runtime<State>;
type Note = Notification<State>;
const SIZE: (f32, f32) = (900.0, 700.0);
const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

/// With `run`, as the view of an app that is built with the `hot` feature needs.
fn view(s: &State, cx: &mut Cx<State>) -> El { ruwel::app_view::run(s, cx, shown_view) }

/// A text field and a button at the top, and at the bottom right a button as large as the place of a balloon, in a list that scrolls.
fn shown_view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let press = |key: &'static str| button(s, &t, key, key, ButtonKind::Outlined, true, move |s: &mut State| s.clicks.push(key));
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .child(row().gap(8.0).child(TextField::new("field").on_edit(|s: &mut State| &mut s.field).view(s, &t, &s.field).w(200.0)).child(press("other")))
        .child(col().key("list").grow(1.0).w_full().scroll(ScrollSpec { stick_bottom: false })
            .on_secondary_press(|s: &mut State, _, _| s.clicks.push("right")).on_middle_press(|s: &mut State| s.clicks.push("middle"))
            .child(el().h(480.0)).child(row().w_full().justify_end().child(press("beside")).child(press("under").w(400.0).h(160.0))).child(el().h(800.0)))
        .children(s.panel.then(|| el().pin(Some(0.0), Some(60.0), None, None).w(400.0).h(400.0).child(history(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list))))
        .children(balloons(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list))
        .children(balloon_menu(s, cx, &t, &s.icons, |s| &s.list, |s| &mut s.list))
}

fn start() -> Rt { start_in(SIZE) }
fn start_in(size: (f32, f32)) -> Rt { start_with(size, view) }
fn start_with(size: (f32, f32), view: fn(&State, &mut Cx<State>) -> El) -> Rt {
    let mut rt = app(size, view).headless_runtime(size, Env::new(false, 2.0));
    headless_host(&mut rt);
    settle(&mut rt);
    rt
}
/// A window with either popup host, for a test that opens a menu.
fn window() -> Ui<State> { TestWindow::new(SIZE.0, SIZE.1).open_app(app(SIZE, view)) }
fn app(size: (f32, f32), view: fn(&State, &mut Cx<State>) -> El) -> App<State> {
    let state = || {
        let groups = [Group::new("build", "Build", Show::Balloon), Group::new("sync", "Sync", Show::Sticky), Group::new("log", "Log", Show::HistoryOnly)];
        let list = Balloons::new(Notifications::new(groups, Muted::default()), |s: &mut State, _| s.saved = s.list.notifications.muted().to_string());
        State { ix: Ix::default(), icons: Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking(), list, field: TextEdit::default(), clicks: Vec::new(), saved: String::new(), dark: false, scrolls: Scrolls::default(), panel: false, texts: AppTexts::default() }
    };
    ruwel::fonts::app(AppSpec { poll: Some(|s: &mut State, _, tx| poll(s, tx, &s.texts.clone(), |s| &mut s.list)), ..AppSpec::new("Test", size, state, view) })
}

fn settle(rt: &mut Rt) { for _ in 0..4 { rt.frame(0.001); } }
fn pass(rt: &mut Rt, seconds: f64) { rt.frame(seconds); settle(rt); }
fn note(group: &str, title: &str, text: &str) -> Note { Notification::new(group, Kind::Info, text).title(title) }
#[track_caller]
fn notify(rt: &mut Rt, note: Note) -> NotificationId {
    let mut id = None;
    rt.update(|s, tx| id = s.list.notifications.notify(note, tx));
    settle(rt);
    id.expect("not muted")
}
#[track_caller]
fn rect(rt: &Rt, key: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect }
fn click_at(rt: &mut Rt, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
#[track_caller]
fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    click_at(rt, x, y);
}
fn key(rt: &mut Rt, key: Key, mods: Mods) {
    rt.key(KeyEvent { key: key.clone(), mods });
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}
/// The key of what has the focus. In a text field, that is an element without a key inside it.
fn focused(rt: &Rt) -> String { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.path.rsplit('/').find(|part| !part.starts_with('#')).map(str::to_owned)).unwrap_or_default() }
/// The same, also in a popup.
fn focused_in(ui: &Ui<State>) -> String { ui.focused().unwrap_or_default() }
fn shows(rt: &Rt, id: NotificationId) -> bool { rt.find(&balloon_key(id)).is_some() }

/// The names of the nodes of the accessibility tree with this role.
fn names(rt: &Rt, role: &str) -> Vec<String> {
    fn walk(node: &Value, role: &str, found: &mut Vec<String>) {
        match node {
            Value::Object(fields) => {
                if fields.get("role").and_then(Value::as_str) == Some(role) { found.push(fields.get("name").and_then(Value::as_str).unwrap_or_default().to_owned()) }
                for child in fields.values() { walk(child, role, found) }
            }
            Value::Array(nodes) => for child in nodes { walk(child, role, found) },
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(&rt.accessibility_value(), role, &mut found);
    found
}

#[test]
fn a_balloon_goes_after_its_time_also_in_a_window_that_does_nothing() {
    let mut rt = start();
    pass(&mut rt, 100.0);
    let id = notify(&mut rt, note("build", "Build finished", "No errors."));
    let sticky = notify(&mut rt, note("sync", "Conflict", "Two files."));
    let wake = rt.next_wake().expect("the window wakes by itself").as_secs_f64();
    assert!(wake > 9.9 && wake <= 10.0, "{wake}");
    pass(&mut rt, 9.9);
    assert!(shows(&rt, id));
    pass(&mut rt, 0.1);
    assert!(!shows(&rt, id) && shows(&rt, sticky));
    pass(&mut rt, 1000.0);
    assert!(shows(&rt, sticky));
    assert_eq!(rt.state.list.notifications.unread(), 2);
}

#[test]
fn the_time_stops_while_the_pointer_is_on_a_balloon() {
    let mut rt = start();
    let id = notify(&mut rt, note("build", "Build finished", "No errors."));
    let [x, y, ..] = rect(&rt, &balloon_key(id));
    pass(&mut rt, 6.0);
    rt.pointer_move(x + 50.0, y + 5.0);
    settle(&mut rt);
    pass(&mut rt, 100.0);
    assert!(shows(&rt, id));
    rt.pointer_move(x - 50.0, y);
    settle(&mut rt);
    pass(&mut rt, 3.0);
    assert!(shows(&rt, id));
    pass(&mut rt, 1.0);
    assert!(!shows(&rt, id));
}

#[test]
fn the_time_stops_while_the_window_is_not_active() {
    let mut rt = start();
    let id = notify(&mut rt, note("build", "Build finished", "No errors."));
    rt.update(|s, _| s.ix.window_active = false);
    settle(&mut rt);
    pass(&mut rt, 100.0);
    assert!(shows(&rt, id));
    rt.update(|s, _| s.ix.window_active = true);
    settle(&mut rt);
    pass(&mut rt, 10.0);
    assert!(!shows(&rt, id));
}

#[test]
fn a_balloon_never_takes_the_focus_and_the_keyboard_reaches_it() {
    let mut rt = start();
    click(&mut rt, "field");
    let id = notify(&mut rt, note("build", "Build failed", "3 errors.").action("Show log", |s: &mut State, _| s.clicks.push("log")));
    assert_eq!(focused(&rt), "field");
    // Not on a click either: the user goes on to type.
    click(&mut rt, &action_key(id, 0));
    assert_eq!((focused(&rt).as_str(), &rt.state.clicks[..]), ("field", &["log"][..]));
    let [x, y, ..] = rect(&rt, &balloon_key(id));
    click_at(&mut rt, x + 5.0, y + 5.0);
    assert_eq!(focused(&rt), "field");
    rt.pointer_move(1.0, 300.0);
    settle(&mut rt);

    let path = [action_key(id, 0), more_key(id), close_key(id)];
    for stop in ["other", "beside", "under"] { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), stop); }
    for stop in &path { key(&mut rt, Key::Tab, Mods::NONE); assert_eq!(focused(&rt), *stop); }
    pass(&mut rt, 100.0);
    assert!(shows(&rt, id), "the time stops while the focus is in the balloon");
    key(&mut rt, Key::Tab, SHIFT);
    key(&mut rt, Key::Tab, SHIFT);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(rt.state.clicks, ["log", "log"]);
    assert!(shows(&rt, id));
    // Then the time goes on.
    key(&mut rt, Key::Tab, SHIFT);
    assert_eq!(focused(&rt), "under");
    pass(&mut rt, 10.0);
    assert!(!shows(&rt, id));
    assert_eq!(focused(&rt), "under");
}

#[test]
fn the_focus_goes_back_when_its_balloon_closes() {
    let mut rt = start();
    let closers: [fn(&mut Rt, NotificationId); 3] = [
        |rt, _| key(rt, Key::Escape, Mods::NONE),
        |rt, id| { rt.update(move |_, tx| tx.focus(close_key(id), true)); settle(rt); key(rt, Key::Text(" ".into()), Mods::NONE) },
        |rt, _| key(rt, Key::Enter, Mods::NONE),
    ];
    for close in closers {
        click(&mut rt, "field");
        notify(&mut rt, note("sync", "Old", "It stays."));
        let id = notify(&mut rt, note("sync", "Conflict", "Two files.").closing_action("Keep mine", |s: &mut State, _| s.clicks.push("keep")));
        rt.update(|s, tx| focus(s, tx, |s| &mut s.list));
        settle(&mut rt);
        assert_eq!(focused(&rt), action_key(id, 0), "the newest balloon gets the focus");
        close(&mut rt, id);
        assert!(!shows(&rt, id) && rt.state.list.notifications.balloons().count() == 1);
        assert_eq!(focused(&rt), "field");
        rt.update(|s, _| s.list.notifications.clear());
        settle(&mut rt);
    }
    assert_eq!(rt.state.clicks, ["keep"]);
}

#[test]
fn an_action_can_move_the_focus_as_it_closes_the_balloon() {
    let mut rt = start();
    click(&mut rt, "field");
    let id = notify(&mut rt, note("sync", "Conflict", "").closing_action("Go", |_: &mut State, tx| tx.focus("other", true)));
    rt.update(|s, tx| focus(s, tx, |s| &mut s.list));
    settle(&mut rt);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!((focused(&rt).as_str(), shows(&rt, id)), ("other", false));
}

#[test]
fn a_double_click_runs_a_closing_action_once() {
    let mut rt = start();
    let id = notify(&mut rt, note("sync", "Conflict", "Two files.").closing_action("Keep mine", |s: &mut State, _| s.clicks.push("keep")));
    let (x, y) = rt.find(&action_key(id, 0)).unwrap();
    for _ in 0..2 { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); }
    settle(&mut rt);
    assert_eq!(rt.state.clicks.iter().filter(|click| **click == "keep").count(), 1);
    assert!(!shows(&rt, id));
}

#[test]
fn only_the_balloons_take_clicks() {
    let mut rt = start();
    let first = notify(&mut rt, note("sync", "First", "One."));
    let second = notify(&mut rt, note("sync", "Second", "Two."));
    let (old, new) = (rect(&rt, &balloon_key(first)), rect(&rt, &balloon_key(second)));
    // The oldest one is in the corner, and the next one is above it.
    assert_eq!((old[0] + old[2], old[1] + old[3]), (SIZE.0 - 5.0, SIZE.1 - 5.0));
    assert_eq!((new[0], new[1] + new[3]), (old[0], old[1] - 10.0));
    let under = rect(&rt, "under");
    assert!(under[1] < new[1] && under[1] + under[3] > new[1] + new[3] && under[0] < new[0]);

    // On the text of a balloon, and beside its text.
    for (dx, dy) in [(60.0, 20.0), (300.0, new[3] - 4.0)] { click_at(&mut rt, new[0] + dx, new[1] + dy) }
    let other_buttons = |rt: &mut Rt, x: f32| for button in [PointerButton::Secondary, PointerButton::Middle] {
        // Below the button that is behind the balloons.
        let y = old[1] + old[3] - 4.0;
        rt.pointer_move(x, y);
        rt.button_down(x, y, button);
        rt.button_up(x, y, button);
        settle(rt);
    };
    other_buttons(&mut rt, old[0] + 60.0);
    for (dx, dy) in [(60.0, 20.0), (300.0, new[3] - 4.0)] { rt.wheel(new[0] + dx, new[1] + dy, -100.0) }
    settle(&mut rt);
    assert_eq!((rt.state.clicks.len(), rect(&rt, "under")), (0, under), "nothing behind a balloon gets the pointer");
    // Left of the balloons, and between them.
    click_at(&mut rt, new[0] - 3.0, new[1] + 20.0);
    click_at(&mut rt, new[0] + 60.0, old[1] - 5.0);
    assert_eq!(rt.state.clicks, ["under", "under"]);
    other_buttons(&mut rt, old[0] - 3.0);
    assert_eq!(rt.state.clicks[2..], ["right", "middle"]);
    rt.wheel(new[0] - 3.0, new[1] + 20.0, -100.0);
    settle(&mut rt);
    assert_eq!(rect(&rt, "under")[1], under[1] - 100.0);
    assert!(shows(&rt, first) && shows(&rt, second));
}

#[test]
fn the_layout_linter_accepts_a_balloon_over_the_controls_of_the_window() {
    let mut rt = start();
    let id = notify(&mut rt, note("sync", "Synced", "All files are there.").action("Open", |_: &mut State, _| {}));
    let (balloon, under) = (rect(&rt, &balloon_key(id)), rect(&rt, "under"));
    assert!(balloon[0] < under[0] + under[2] && balloon[1] < under[1] + under[3], "{balloon:?} {under:?}");
    let found: Vec<_> = ruwel::layout_lint::lint_runtime(&rt, SIZE).into_iter().filter(|v| v.rule.ends_with("-overlap")).collect();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_close_button_closes_its_own_balloon() {
    let mut rt = start();
    let first = notify(&mut rt, note("sync", "First", "One."));
    let second = notify(&mut rt, note("sync", "Second", "Two."));
    let place = rect(&rt, &balloon_key(first));
    click(&mut rt, &close_key(first));
    assert!(!shows(&rt, first) && shows(&rt, second));
    assert_eq!(rect(&rt, &balloon_key(second)), place, "the other one moves down");
    let read: Vec<_> = rt.state.list.notifications.history().iter().map(|entry| entry.read()).collect();
    assert_eq!(read, [true, false]);
}

#[test]
fn the_menu_mutes_a_notification() {
    let mut ui = window();
    let slow = || Notification::new("build", Kind::Warning, "It took 4 minutes.").mute_as("build.slow", "Slow builds");
    // With the pointer, while the user types in the field.
    ui.click("field");
    let id = notify(&mut ui.rt, slow());
    ui.click(more_key(id));
    ui.hover((1.0, 300.0));
    ui.advance(100.0);
    assert!(ui.has(MENU) && shows(&ui.rt, id), "the time stops while the menu is open");
    ui.click(more_key(id));
    assert!(!ui.has(MENU) && shows(&ui.rt, id));
    assert_eq!(focused_in(&ui), "field");
    ui.click(more_key(id));
    ui.click(MUTE);
    assert!(!ui.has(MENU) && !shows(&ui.rt, id));
    assert_eq!((ui.rt.state.saved.as_str(), focused_in(&ui).as_str()), ("mute build.slow Slow builds\n", "field"));

    // With the keyboard.
    ui.update(|s, _| s.list.notifications.muted_mut().remove("build.slow"));
    ui.rt.state.saved.clear();
    let id = notify(&mut ui.rt, slow());
    ui.update(|s, tx| focus(s, tx, |s| &mut s.list));
    assert_eq!(focused_in(&ui), more_key(id));
    ui.press("enter");
    ui.press("escape");
    assert!(!ui.has(MENU) && shows(&ui.rt, id), "Escape closes only the menu");
    assert_eq!(focused_in(&ui), more_key(id));
    ui.press("enter");
    ui.press("down");
    ui.press("enter");
    assert!(!ui.has(MENU) && !shows(&ui.rt, id));
    assert_eq!((ui.rt.state.saved.as_str(), focused_in(&ui).as_str()), ("mute build.slow Slow builds\n", "field"));
}

#[test]
fn muting_closes_the_other_balloon_too_and_gives_its_focus_back() {
    let mut ui = window();
    ui.click("field");
    let [first, second] = [0, 1].map(|_| notify(&mut ui.rt, note("sync", "Conflict", "Two files.")));
    ui.update(|s, tx| focus(s, tx, |s| &mut s.list));
    assert_eq!(focused_in(&ui), more_key(second));
    ui.click(more_key(first));
    ui.click(MUTE);
    assert!(!shows(&ui.rt, first) && !shows(&ui.rt, second));
    assert_eq!(focused_in(&ui), "field");
}

#[test]
fn the_menu_goes_with_its_balloon() {
    let mut ui = window();
    let id = notify(&mut ui.rt, note("sync", "Conflict", "Two files."));
    ui.click(more_key(id));
    assert!(ui.has(MENU));
    ui.update(|s, _| s.list.notifications.clear());
    assert!(!ui.has(MENU));
    assert_eq!(ui.rt.state.ix.popup, None);
}

#[test]
fn a_screen_reader_says_the_balloon_and_the_names_of_its_buttons() {
    let mut rt = start();
    let mut said = |note: Note| { notify(&mut rt, note); rt.take_announcements() };
    let error = Notification::new("build", Kind::Error, "3 errors.").title("Build failed").action("Show log", |_: &mut State, _| {});
    assert_eq!(said(error), [("Error. Build failed. 3 errors.".to_owned(), LiveRegion::Assertive)]);
    assert_eq!(said(Notification::new("sync", Kind::Info, "All files are here.")), [("Notification. All files are here.".to_owned(), LiveRegion::Polite)]);
    assert_eq!(said(note("log", "Checked", "Nothing new.")), [], "it has no balloon");
    let groups: Vec<_> = names(&rt, "group").into_iter().filter(|name| !name.is_empty()).collect();
    assert_eq!(groups, ["Notification: All files are here.", "Error: Build failed"], "{}", rt.accessibility_value());
    assert_eq!(names(&rt, "button")[3..], ["More about All files are here.", "Close All files are here.", "Show log", "More about Build failed", "Close Build failed"]);
}

#[test]
fn two_long_notifications_fit_in_a_small_window() {
    let mut rt = start_in((500.0, 400.0));
    let long = "A long line that says what happened, and what to do now. ".repeat(20);
    let long = || Notification::new("sync", Kind::Error, long.clone()).title("Conflict").action("Show log", |_: &mut State, _| {});
    let (first, second) = (notify(&mut rt, long()), notify(&mut rt, long()));
    let (old, new) = (rect(&rt, &balloon_key(first)), rect(&rt, &balloon_key(second)));
    assert!(new[1] >= 5.0 && new[1] + new[3] <= old[1] && old[1] + old[3] <= 395.0, "{new:?} {old:?}");
    let text = format!("{}.text", balloon_key(second));
    assert!(rect(&rt, &text)[3] > 30.0);
    let top = |rt: &Rt| rt.elements().into_iter().find(|e| e.text.as_ref().is_some_and(|text| text.starts_with("A long"))).expect("the text").rect[1];
    let before = top(&rt);
    rt.wheel(new[0] + 100.0, new[1] + 50.0, -40.0);
    pass(&mut rt, 1.0);
    assert_eq!(top(&rt), before - 40.0);
    rt.update(|s, tx| focus(s, tx, |s| &mut s.list));
    settle(&mut rt);
    key(&mut rt, Key::PageDown, Mods::NONE);
    pass(&mut rt, 1.0);
    assert!(top(&rt) < before - 60.0, "{} {before}", top(&rt));
}

/// As in the browser of a phone.
#[test]
fn a_notification_fits_in_a_narrow_window() {
    let mut rt = start_in((320.0, 600.0));
    let text = "A long line that says what happened, and what to do now.";
    let action = |note: Note, label: &str| note.action(label, |_: &mut State, _| {});
    let titled = action(action(action(note("sync", "Two versions of the same long note", text), "Keep Mine"), "Keep Theirs"), "Show Both");
    let ids = [notify(&mut rt, titled), notify(&mut rt, note("sync", "", text))];
    for id in ids {
        let [left, _, width, _] = rect(&rt, &balloon_key(id));
        assert_eq!((left, width), (5.0, 310.0));
        let inside: Vec<_> = rt.elements().into_iter().filter(|e| e.path.contains(&balloon_key(id))).collect();
        assert!(inside.len() > 5);
        for part in inside { assert!(part.rect[0] >= left && part.rect[0] + part.rect[2] <= left + width, "{}: {:?}", part.path, part.rect) }
    }
}

/// Red, green, blue and opacity from 0 to 255, as on the screen.
type Rgba = [u8; 4];
type Shapes = Vec<([f32; 4], Rgba)>;
type Letters = Vec<([f32; 2], Rgba)>;
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// The filled shapes, the borders and rings, and the letters without the spaces that the last frame drew: where they are, and their colours.
fn drawing(rt: &mut Rt) -> (Shapes, Shapes, Letters) {
    let (mut fills, mut lines, mut letters, mut layers) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let at = |layers: &[[f32; 2]], x: f32, y: f32| [x + layers.iter().map(|l| l[0]).sum::<f32>(), y + layers.iter().map(|l| l[1]).sum::<f32>()];
    rt.invalidate();
    for command in rt.frame_snapshot(0.0).snapshot.commands {
        match command {
            PaintCommand::PushTransform(m) => layers.push([m[4], m[5]]),
            PaintCommand::PushClip(_) | PaintCommand::PushOpacityGroup(_) => layers.push([0.0; 2]),
            PaintCommand::Pop => { layers.pop(); }
            PaintCommand::Fill { shape, color, .. } => { let [x, y] = at(&layers, shape.rect[0], shape.rect[1]); fills.push(([x, y, shape.rect[2], shape.rect[3]], colour(color))) }
            PaintCommand::Border { shape, color, .. } => { let [x, y] = at(&layers, shape.rect[0], shape.rect[1]); lines.push(([x, y, shape.rect[2], shape.rect[3]], colour(color))) }
            // An outline is outside its shape.
            PaintCommand::Outline { shape, color, width, offset, .. } => {
                let ([x, y], out) = (at(&layers, shape.rect[0], shape.rect[1]), width + offset);
                lines.push(([x - out, y - out, shape.rect[2] + 2.0 * out, shape.rect[3] + 2.0 * out], colour(color)))
            }
            PaintCommand::Text(run) => letters.extend(run.display[run.bytes].chars().filter(|c| *c != ' ').map(|_| (at(&layers, run.baseline_origin[0], run.baseline_origin[1]), colour(run.color)))),
            _ => {}
        }
    }
    (fills, lines, letters)
}

#[test]
fn a_balloon_is_drawn_in_the_colours_of_the_theme() {
    for dark in [false, true] {
        let mut rt = start();
        rt.update(|s, _| s.dark = dark);
        let id = notify(&mut rt, note("sync", "Conflict", "Two files.").action("Show", |_: &mut State, _| {}));
        let p = theme(dark).palette;
        let (background, border, link) = if dark { (p.gray(3), p.gray(4), p.blue(9)) } else { (p.gray(2), p.gray(2), p.blue(8)) };
        let balloon = rect(&rt, &balloon_key(id));
        let inside = |[x, y]: [f32; 2]| x >= balloon[0] && y >= balloon[1] && x <= balloon[0] + balloon[2] && y <= balloon[1] + balloon[3];
        let within = |shapes: Shapes| shapes.into_iter().filter(|(r, _)| inside([r[0], r[1]]) && r[2] <= balloon[2]).map(|(r, c)| ([r[2], r[3]], c)).collect::<Vec<_>>();

        let (fills, lines, letters) = drawing(&mut rt);
        assert_eq!(within(fills), [([360.0, balloon[3]], colour(background))], "dark: {dark}");
        assert_eq!(within(lines), [([360.0, balloon[3]], colour(border))], "dark: {dark}");
        let count = |letters: &Letters, c: Color| letters.iter().filter(|(at, drawn)| inside(*at) && *drawn == colour(c)).count();
        assert_eq!((count(&letters, p.gray(13)), count(&letters, link)), (8 + 9, 4), "dark: {dark}");

        // The pointer on a button.
        let (x, y) = rt.find(&close_key(id)).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(within(drawing(&mut rt).0)[1..], [([20.0, 20.0], [255, 255, 255, 26])], "dark: {dark}");
        rt.pointer_move(1.0, 300.0);
        settle(&mut rt);

        // The focus by a real Tab: Ruwel's ring, and not one of Rune's over it.
        click(&mut rt, "other");
        for _ in 0..2 { key(&mut rt, Key::Tab, Mods::NONE); }
        let ring = colour(theme(dark).global_colors.outlines.focused);
        for (part, size) in [(action_key(id, 0), None), (more_key(id), Some([20.0, 20.0])), (close_key(id), Some([20.0, 20.0]))] {
            key(&mut rt, Key::Tab, Mods::NONE);
            assert_eq!(focused(&rt), part);
            let rings: Vec<_> = within(drawing(&mut rt).1).split_off(1);
            assert_eq!(rings.len(), 1, "dark: {dark}, {part}: {rings:?}");
            assert_eq!(rings[0].1, ring, "dark: {dark}, {part}");
            if let Some(size) = size { assert_eq!(rings[0].0, size) }
        }
    }
}

/// Each is other than in English, so that a text that nobody translates shows.
fn italian() -> AppTexts {
    AppTexts {
        language: "it".into(),
        notifications: NotificationTexts {
            title: "Notifiche".into(), title_unread: Plural { one: Some("Notifiche, una da leggere".into()), ..Plural::new("Notifiche, {count} da leggere") },
            empty: "Niente di nuovo".into(), clear_all: "Cancella tutto".into(), mute: "Non mostrare più".into(), remove: "Rimuovi".into(),
            more: "Altro su {notification}".into(), close: "Chiudi {notification}".into(), information: "Notifica".into(), warning: "Avviso".into(), error: "Errore".into(),
            balloon: "{notification} ({kind})".into(), entry: "{time}, {kind}: {text}".into(), entry_unread: "Da leggere: {time}, {kind}: {text}".into(), yesterday: "Ieri alle {time}".into(),
        },
        ..AppTexts::default()
    }
}

#[test]
fn the_app_translates_a_balloon_and_its_menu() {
    let mut ui = window();
    ui.rt.state.texts = italian();
    let id = notify(&mut ui.rt, Notification::new("build", Kind::Error, "3 errori.").title("{kind} non riuscita"));
    assert_eq!(ui.rt.take_announcements(), [("Errore. {kind} non riuscita. 3 errori.".to_owned(), LiveRegion::Assertive)]);
    assert!(names(&ui.rt, "group").contains(&"{kind} non riuscita (Errore)".to_owned()), "{:?}", names(&ui.rt, "group"));
    assert_eq!(names(&ui.rt, "button")[3..], ["Altro su {kind} non riuscita", "Chiudi {kind} non riuscita"]);
    ui.click(more_key(id));
    assert!(ui.has(text("Non mostrare più")));
}

#[test]
fn a_screen_reader_says_a_notification_that_has_no_place_too() {
    let mut rt = start();
    rt.update(|s, tx| for title in ["A", "B", "C"] { s.list.notifications.notify(note("sync", title, "Text."), tx); });
    settle(&mut rt);
    let said: Vec<_> = rt.take_announcements().into_iter().map(|(said, _)| said).collect();
    assert_eq!(said, ["Notification. A. Text.", "Notification. B. Text.", "Notification. C. Text."]);
}
