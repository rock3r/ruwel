//! The driver gives the same answers for both ways to show a popup: Rune's patches, and Rune's own host (`ruwel::shared_popup`).
use rune::{Align, AppSpec, Color, Cx, El, Phase, Side, Tx, col, el};
use ruwel::dialog::{DialogSpec, closed, dialog_popups, dialog_view, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuButtonView, MenuEntry, MenuItem};
use ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
use ruwel::{ButtonKind, HasIx, Ix, ListComboBoxProps, ListComboState, TextField, Theme, TooltipState, button, button::button_tx};
use ruwel_test::{TestWindow, Ui, role, text};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Default)]
struct App {
    ix: Ix, open: Vec<&'static str>, name: rune::TextEdit, menu: MenuButtonState, log: Vec<String>, moved: f32, hovered: bool,
    /// A text too long for its place shows in the dialog.
    broken: bool,
    list: ListComboState, tip: TooltipState,
}
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const SIZE: (f32, f32) = (420.0, 320.0);

fn show(app: &mut App, dialog: &'static str) { app.open.push(dialog); opened(app, dialog) }
fn close(app: &mut App, tx: &mut Tx) { app.open.pop(); closed(app, tx) }

fn menu(app: &App, cx: &Cx<App>) -> MenuButtonView {
    let items = (0..3).map(|i| MenuEntry::Item(MenuItem::new(("item", i), format!("Item {i}"), move |app: &mut App| app.log.push(format!("item {i}"))))).collect();
    ruwel::interaction::in_popup_scope("one", || MenuButton::new("menu", "Menu", |app: &App| &app.menu, |app: &mut App| &mut app.menu).entries(items).view(app, cx, &Theme::light()))
}

fn body(app: &App, _: &Cx<App>) -> El {
    let t = &Theme::light();
    let pad = el().key("pad").label("Pad").size(60.0, 20.0).fill(t.global_colors.panel_background)
        .on_press(|app: &mut App, tx: &mut Tx| app.log.push(format!("click {}{}", tx.press_clicks(), if tx.mods().shift { " with shift" } else { "" })))
        .on_secondary_press(|app: &mut App, _, _: &mut Tx| app.log.push("right click".into()))
        .on_hover_change(|app: &mut App, over, _| app.hovered = over)
        .on_drag(|app: &mut App, drag, _| if drag.phase == Phase::Move { app.moved = drag.dx });
    let list = col().key("list").size(100.0, 40.0).scroll(rune::ScrollSpec { stick_bottom: false }).a11y_clip()
        .children((0..10).map(|i| button(app, t, ("row", i), format!("Row {i}"), ButtonKind::Outlined, true, move |app: &mut App| app.log.push(format!("row {i}")))));
    col().gap(8.0).child(TextField::new("name").label("Name").on_edit(|app: &mut App| &mut app.name).view(app, t, &app.name)).child(pad).child(list)
        .children(app.broken.then(|| el().key("tight").w(30.0).h(16.0).child(rune::text("Much too long for this"))))
}

fn view(app: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let mut root = col().w_full().h_full().child(button(app, t, "open", "Open", ButtonKind::Outlined, true, |app: &mut App| { app.log.push("open".into()); show(app, "one") }))
        .child(button(app, t, "behind", "Behind", ButtonKind::Outlined, true, |app: &mut App| app.log.push("behind".into())).absolute(180.0, 150.0));
    if app.open.contains(&"one") {
        root = root.child(dialog_view(app, cx, t, DialogSpec::new("one", "One", 300.0), close, body, |app, cx| vec![
            menu(app, cx).button,
            button_tx(app, &Theme::light(), "more", "Reset All", ButtonKind::Default, true, |app: &mut App, _: &mut Tx| show(app, "two"))]))
            .child(dialog_popups(cx, "one", || menu(app, cx).menu.into_iter().collect()));
    }
    if app.open.contains(&"two") {
        root = root.child(dialog_view(app, cx, t, DialogSpec::new("two", "Two", 200.0), close, |_, _| col(), |app, _| vec![button_tx(app, &Theme::light(), "more", "More", ButtonKind::Default, true, close).autofocus()]));
    }
    root
}

/// Runs `test` with the patches and then with Rune's host: the thread stays connected.
fn with_both_hosts(test: fn(Ui<App>)) { in_window(TestWindow::new(SIZE.0, SIZE.1), test) }

fn in_window(window: TestWindow, test: fn(Ui<App>)) {
    let app = || ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, App::default, view));
    test(window.clone().open_app(app()));
    test(window.open_app(ruwel::shared_popup::connect(app())));
}

/// What `run` says as it panics.
fn panics(run: impl FnOnce()) -> String {
    let why = catch_unwind(AssertUnwindSafe(run)).expect_err("it panics");
    why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap()
}

#[test]
fn a_dialog_and_its_menu_are_found_at_the_same_place_and_read_the_same() {
    thread_local! { static FIRST: std::cell::RefCell<Option<(String, Vec<[f32; 4]>)>> = const { std::cell::RefCell::new(None) } }
    with_both_hosts(|mut ui| {
        ui.click("open");
        ui.click("name");
        ui.type_text("Ada");
        ui.click("menu");
        let field = ui.get(role("textbox", "Name"));
        assert_eq!((field.value.as_str(), field.is("focused")), ("Ada", false));
        assert!(ui.tree().contains("dialog \"One\" [modal]"), "{}", ui.tree());
        let now = (ui.tree(), ["one", "name", "menu", "menu.item_1", "more"].iter().filter(|k| ui.has(**k)).map(|k| ui.get(*k).bounds).collect::<Vec<_>>());
        ui.click(text("Item 1"));
        assert_eq!((ui.rt.state.log.last().map(String::as_str), ui.focused().as_deref()), (Some("item 1"), Some("menu")));
        FIRST.with_borrow_mut(|first| match first.take() {
            None => *first = Some(now),
            Some(patched) => { assert_eq!(now.0, patched.0); assert_eq!(now.1, patched.1) }
        });
    });
}

#[test]
fn the_pointer_does_in_a_dialog_what_it_does_in_the_window() {
    with_both_hosts(|mut ui| {
        ui.click("open");
        ui.rt.state.log.clear();
        ui.click("pad");
        ui.click("pad");
        ui.click_with("shift", "pad");
        ui.double_click("pad");
        ui.right_click("pad");
        assert_eq!(ui.rt.state.log, ["click 1", "click 1", "click 1 with shift", "click 1", "click 2", "right click"]);
        ui.drag("pad", 200.0, 0.0);
        assert_eq!(ui.rt.state.moved, 200.0, "the drag goes on out of the dialog");
        ui.hover("pad");
        assert!(ui.rt.state.hovered);
        ui.hover((2.0, 2.0));
        assert!(!ui.rt.state.hovered);
        assert!(panics(|| ui.click("row_9")).contains("out of view"));
        ui.wheel("list", 0.0, 1000.0);
        ui.click("row_9");
        assert_eq!(ui.rt.state.log.last().unwrap(), "row 9");
    });
}

#[test]
fn a_click_goes_to_what_is_on_top() {
    with_both_hosts(|mut ui| {
        ui.click("open");
        ui.click("behind");
        ui.click((20.0, 10.0));
        assert_eq!(ui.rt.state.log, ["open"], "the dialog covers one button, and keeps the clicks from the other");
    });
}

#[test]
fn a_click_elsewhere_in_a_dialog_closes_its_menu() {
    with_both_hosts(|mut ui| {
        ui.click("open");
        ui.click("menu");
        assert!(ui.rt.state.menu.open);
        ui.click("pad");
        assert!(!ui.rt.state.menu.open);
        assert_eq!(ui.rt.state.open, ["one"], "the dialog stays");
    });
}

#[test]
fn a_key_in_two_dialogs_is_an_error_that_says_where_they_are() {
    // The layout check finds the two keys as well, where both are in one tree.
    in_window(TestWindow::new(SIZE.0, SIZE.1).without_lint(), |mut ui| {
        ui.click("open");
        ui.click("more");
        let why = panics(|| ui.click("more"));
        assert!(why.contains("2 elements have key \"more\"") && why.contains("one/") && why.contains("two/"), "{why}");
        ui.click(ruwel_test::key("more").inside("two"));
        assert_eq!(ui.rt.state.open, ["one"]);
    });
}

#[test]
fn the_layout_of_a_dialog_is_checked() {
    with_both_hosts(|mut ui| {
        ui.click("open");
        let why = panics(|| ui.update(|app, _| app.broken = true));
        assert!(why.contains("the layout has problems") && why.contains("tight"), "{why}");
    });
}

/// A dialog with one problem for each rule of the accessibility check. The button behind it isn't a problem: it waits.
fn hard_to_use(app: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let root = col().w_full().h_full().fill(Color::WHITE).child(button_tx(app, t, "open", "Open", ButtonKind::Default, true, |app: &mut App, _: &mut Tx| show(app, "one")));
    if app.open.is_empty() { return root }
    root.child(dialog_view(app, cx, t, DialogSpec::new("one", "One", 300.0), |app: &mut App, _: &mut Tx| { app.open.clear() }, |_, _| {
        col().gap(8.0)
            .child(rune::text("Pale").key("pale").color(rune::color::hex("#8c8c8c").unwrap()))
            .child(col().key("save").role("button").label("Confirm").on_press(|_: &mut App| {}).child(rune::text("Save").color(Color::BLACK)))
            .child(col().key("grouped").on_press(|_: &mut App| {}).role("group").child(rune::text("Grouped").color(Color::BLACK)))
            .child(col().key("skipped").role("button").on_press(|_: &mut App| {}).focusable(true).tab_index(-1).child(rune::text("Skipped").color(Color::BLACK)))
    }, |app, _| vec![button_tx(app, &Theme::light(), "fine", "Fine", ButtonKind::Default, true, |_: &mut App, _: &mut Tx| {})]))
}

#[test]
fn the_accessibility_check_finds_the_same_problems_in_a_dialog() {
    let found = [false, true].map(|shared| {
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, App::default, hard_to_use));
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if shared { ruwel::shared_popup::connect(app) } else { app });
        ui.click("open");
        let why = panics(|| ui.check_accessibility());
        // The path of an element is another in a tree of its own.
        why.lines().skip(1).map(|line| format!("{}{}", line.trim().split(" (path").next().unwrap(), line.split("pt)").nth(1).unwrap())).collect::<Vec<_>>()
    });
    let rules: Vec<&str> = found[0].iter().map(|line| line.split(':').next().unwrap()).collect();
    assert_eq!(rules, ["label-in-name-mismatch", "pressable-group", "low-text-contrast", "unreachable-control"], "{found:#?}");
    assert_eq!(found[0], found[1]);
}

const LIST: ListComboBoxProps<App> = ListComboBoxProps::new("list", "list_popup", true, &["Red", "Green"], |app| &app.list, |app| &mut app.list);

/// A list and a tooltip, which leave the focus in the window.
fn without_the_focus(app: &App, cx: &mut Cx<App>) -> El {
    let (t, scale) = (&Theme::light(), cx.env().scale);
    col().w_full().h_full().padding(12.0).gap(8.0).fill(Color::WHITE)
        .child(button(app, t, "first", "First", ButtonKind::Outlined, true, |_: &mut App| {}))
        .child(ruwel::list_combo_box(app, t, None, scale, LIST).label("Colour").w(120.0))
        .child(ruwel::tooltip_area(&t.tooltip, |app: &mut App| &mut app.tip, el().key("tipped").size(60.0, 20.0)))
        .child(button(app, t, "last", "Last", ButtonKind::Outlined, true, |_: &mut App| {}))
        .children(app.list.open.then(|| ruwel::list_combo_box_popup(app, cx, t, LIST)))
        .children(ruwel::tooltip_popup(app, cx, &t.tooltip, &t.tooltip.metrics.placement, "tipped", "tip", &app.tip, || ruwel::tooltip_text(t, &t.tooltip, scale, "A tooltip")))
}

#[test]
fn tab_stays_in_the_window_while_a_list_or_a_tooltip_is_open() {
    for shared in [false, true] {
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", SIZE, App::default, without_the_focus));
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(if shared { ruwel::shared_popup::connect(app) } else { app });
        ui.update(|app, _| app.tip = TooltipState::showing((20.0, 90.0)));
        assert!(ui.has(text("A tooltip")), "shared={shared}: the tooltip shows");
        ui.check_accessibility();
        ui.click("list");
        assert!(ui.has(text("Green")), "shared={shared}: the list is open");
        ui.check_accessibility();
    }
}

#[test]
fn a_dialogs_field_uses_the_clipboard_of_the_test() {
    with_both_hosts(|mut ui| {
        ui.click("open");
        ui.click("name");
        ui.type_text("Ada");
        ui.press("mod+a");
        ui.press("mod+c");
        assert_eq!(ui.clipboard().as_deref(), Some("Ada"));
    });
}

/// Two popups that aren't focusable, over a button. The second one stays after a click outside.
fn with_hints(app: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let hint = |key: &'static str, at: f32, props| popup_view(app, cx, key, props, PopupHandlers::dismiss(move |app: &mut App, _| { app.open.retain(|open| *open != key); app.log.push(format!("{key} closed")) }),
        PopupPlacement::Anchored { anchor: "anchor".into(), side: Side::Bottom, align: Align::Start, gap: at },
        move |app: &App, _: &Cx<App>| button(app, &Theme::light(), format!("in_{key}"), "Apply", ButtonKind::Outlined, true, move |app: &mut App| app.log.push(format!("in {key}"))));
    let mut root = col().w_full().h_full().fill(Color::WHITE).child(el().key("anchor").size(60.0, 20.0))
        .child(button(app, t, "behind", "Behind", ButtonKind::Outlined, true, |app: &mut App| app.log.push("behind".into())).absolute(180.0, 150.0));
    if app.open.contains(&"hint") { root = root.child(hint("hint", 0.0, PopupProperties::NOT_FOCUSABLE)) }
    if app.open.contains(&"kept") { root = root.child(hint("kept", 100.0, PopupProperties { dismiss_on_click_outside: false, ..PopupProperties::NOT_FOCUSABLE })) }
    root
}

/// The popup is gone before the click gets to what it lands on. The patches have a test of their own (`ruwel::popup`).
#[test]
fn a_press_outside_closes_a_popup_that_is_not_focusable() {
    for (place, log) in [("behind", vec!["hint closed", "behind"]), ("in_kept", vec!["hint closed", "in kept"]), ("in_hint", vec!["in hint"])] {
        let app = ruwel::fonts::app(AppSpec::new("Test", SIZE, App::default, with_hints));
        let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_app(app);
        ui.update(|app, _| app.open = vec!["hint", "kept"]);
        ui.click(place);
        assert_eq!(ui.rt.state.log, log, "a click on {place}");
        assert!(ui.has("in_kept"), "a click on {place}");
    }
}
