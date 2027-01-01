//! The driver itself, on a window with a bit of everything.
use rune::{AppSpec, Cx, El, Phase, TextEdit, Tx, col, el};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, text_field::TextField};
use ruwel_test::{TestWindow, Ui, role, text};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Default)]
struct App {
    ix: Ix, name: TextEdit, menu: MenuButtonState, log: Vec<String>,
    /// Where the box is that the pointer drags.
    at: f32, moves: usize,
    hovered: bool,
    /// The spinner shows.
    busy: bool,
    /// A text too long for its place shows.
    broken: bool,
    rang: bool,
}

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const SIZE: (f32, f32) = (340.0, 200.0);

fn view(app: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let log = |what: &'static str| move |app: &mut App| app.log.push(what.to_owned());
    // The menu opens at the bottom of the window, so most of it is below the window.
    let menu = MenuButton::new("menu", "Menu", |app: &App| &app.menu, |app: &mut App| &mut app.menu)
        .entries((0..6).map(|i| MenuEntry::Item(MenuItem::new(("item", i), format!("Item {i}"), move |app: &mut App| app.log.push(format!("item {i}"))))).collect())
        .view(app, cx, &t);
    let pad = el().key("pad").label("Pad").size(60.0, 20.0).absolute(app.at, 60.0).fill(t.global_colors.panel_background)
        .on_press(|app: &mut App, tx: &mut Tx| app.log.push(format!("click {}{}", tx.press_clicks(), if tx.mods().shift { " with shift" } else { "" })))
        .on_secondary_press(|app: &mut App, _, _: &mut Tx| app.log.push("right click".into()))
        .on_drag(|app: &mut App, drag, _| if drag.phase == Phase::Move { app.moves += 1; app.at = drag.dx });
    let list = col().key("list").size(100.0, 40.0).absolute(180.0, 60.0).scroll(rune::ScrollSpec { stick_bottom: false })
        .children((0..10).map(|i| button(app, &t, ("row", i), format!("Row {i}"), ButtonKind::Outlined, true, move |app: &mut App| app.log.push(format!("row {i}")))));
    col().w_full().h_full()
        .child(TextField::new("name").label("Name").on_edit(|app: &mut App| &mut app.name).view(app, &t, &app.name).w(100.0).absolute(8.0, 8.0))
        .child(button(app, &t, "one", "Same", ButtonKind::Outlined, true, log("one")).absolute(160.0, 8.0))
        .child(button(app, &t, "two", "Same", ButtonKind::Outlined, false, log("two")).absolute(245.0, 8.0))
        .child(pad).child(list)
        .child(col().absolute(8.0, 100.0).child(col().child(rune::text("In two boxes"))))
        .child(menu.button.absolute(8.0, 170.0))
        .child(el().key("spot").size(20.0, 20.0).absolute(100.0, 170.0).on_hover_change(|app: &mut App, over, _| app.hovered = over))
        .children(app.busy.then(|| ruwel::circular_progress_indicator(&t).key("spinner").absolute(140.0, 170.0)))
        .children(app.broken.then(|| el().key("tight").w(30.0).h(16.0).absolute(180.0, 170.0).child(rune::text("Much too long for this"))))
        .children(menu.menu)
}

fn open() -> Ui<App> { TestWindow::new(SIZE.0, SIZE.1).open(App::default(), view) }

/// What `run` says as it panics.
fn panics(run: impl FnOnce()) -> String {
    let why = catch_unwind(AssertUnwindSafe(run)).expect_err("it panics");
    why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap()
}

#[test]
fn an_element_that_is_missing_or_not_the_only_one_is_an_error_that_says_what_there_is() {
    let ui = open();
    let why = panics(|| { ui.get("nmae"); });
    assert!(why.contains("no element has key \"nmae\"") && why.contains("\n  name\n") && why.contains("\n  one\n"), "{why}");
    let why = panics(|| { ui.get(role("button", "Save")); });
    assert!(why.contains("button \"Same\"") && why.contains("\"Menu\""), "{why}");
    let why = panics(|| { ui.get(text("Sane")); });
    assert!(why.contains("\"Same\""), "{why}");
    let why = panics(|| { ui.get(role("button", "Same")); });
    assert!(why.contains("2 elements have") && why.contains("key \"one\"") && why.contains("key \"two\""), "{why}");
    let why = panics(|| { ui.get(text("Same").inside("no")); });
    assert!(why.contains("There is no \"no\""), "{why}");
    assert_eq!(ui.get(text("Same").inside("two")).text, "Same");
}

#[test]
fn an_element_has_its_name_role_states_and_place() {
    let mut ui = open();
    let two = ui.get("two");
    assert_eq!((two.key.as_str(), two.role.as_str(), two.name.as_str()), ("two", "button", "Same"));
    assert_eq!((two.bounds[0], two.bounds[1]), (245.0, 8.0));
    assert!(two.is("disabled") && !two.is("enabled") && ui.get("one").is("enabled"));
    assert!(panics(|| { two.is("dsiabled"); }).contains("there is no state"));
    ui.click("name");
    ui.type_text("Ada");
    assert_eq!((ui.get(role("textbox", "Name")).value.as_str(), ui.focused().as_deref()), ("Ada", Some("name")));
}

/// The accessibility tree has no place for a row that is scrolled out of view, and only a part of the place for one at the edge.
#[test]
fn a_row_out_of_view_has_its_states_too() {
    fn rows(_: &App, _: &mut Cx<App>) -> El {
        let row = |i: usize| el().key(format!("row{i}")).size(100.0, 30.0).role("checkbox").label(format!("Row {i}")).checked(i != 0);
        col().child(col().key("rows").size(100.0, 40.0).scroll(rune::ScrollSpec { stick_bottom: false }).a11y_clip().children((0..10).map(row)))
    }
    let ui = TestWindow::new(SIZE.0, SIZE.1).open(App::default(), rows);
    let checked = |i: usize| ui.get(format!("row{i}").as_str()).is("checked");
    assert_eq!([0, 1, 9].map(checked), [false, true, true]);
}

#[test]
fn clicks_carry_their_button_modifiers_and_count() {
    let mut ui = open();
    ui.click("pad");
    ui.click("pad");
    ui.click_with("shift", "pad");
    ui.double_click("pad");
    ui.click((20.0, 70.0));
    ui.right_click("pad");
    assert_eq!(ui.rt.state.log, ["click 1", "click 1", "click 1 with shift", "click 1", "click 2", "click 1", "right click"]);
}

#[test]
fn a_popup_is_found_clicked_and_read_also_below_the_window() {
    let app = || ruwel::fonts::app(AppSpec::new("Test", SIZE, App::default, view));
    for mut ui in [open(), TestWindow::new(SIZE.0, SIZE.1).open_app(app())] {
        ui.click("menu");
        assert!(ruwel::shared_popup::id(&ui.rt.state, "menu.menu").is_some(), "Rune's own host shows the menu");
        let last = ui.get(text("Item 5"));
        assert!(last.bounds[1] > SIZE.1, "it is out of the window: {:?}", last.bounds);
        ui.click(text("Item 5"));
        assert_eq!(ui.rt.state.log, ["item 5"]);
        assert!(!ui.has("menu.menu"));
    }
}

/// Rune dithers gradients by default since 58ba90da. Compose does not, and a title bar's gradient was then
/// off Jewel's in three pixels of four.
#[test]
fn gradients_are_not_dithered() {
    let app = || ruwel::fonts::app(AppSpec::new("Test", SIZE, App::default, view));
    for ui in [open(), TestWindow::new(SIZE.0, SIZE.1).open_app(app())] { assert!(!ui.rt.dither()) }
}

#[test]
fn the_pointer_does_not_reach_what_is_scrolled_away() {
    let mut ui = open();
    let why = panics(|| ui.click(role("button", "Row 9")));
    assert!(why.contains("out of view") && why.contains("Row 9"), "{why}");
    ui.wheel("list", 0.0, 1000.0);
    ui.click(role("button", "Row 9"));
    assert_eq!(ui.rt.state.log, ["row 9"]);
}

#[test]
fn a_drag_moves_in_steps_and_a_hover_stays() {
    let mut ui = open();
    ui.drag("pad", 40.0, 0.0);
    assert_eq!((ui.rt.state.at, ui.get("pad").bounds[0]), (40.0, 40.0));
    assert!(ui.rt.state.moves > 1, "{} moves", ui.rt.state.moves);
    ui.hover("spot");
    assert!(ui.rt.state.hovered);
    ui.hover("one");
    assert!(!ui.rt.state.hovered);
}

#[test]
fn keys_have_the_names_of_shortcuts() {
    let mut ui = open();
    ui.press("tab");
    ui.type_text("Ada L");
    ui.press("mod+a");
    ui.press("mod+c");
    assert_eq!(ui.clipboard().as_deref(), Some("Ada L"));
    ui.press("home");
    ui.press("shift+right");
    ui.press("delete");
    ui.press("shift+b");
    ui.press("i");
    assert_eq!(ui.get(role("textbox", "Name")).value, "Bida L");
    ui.press("tab");
    assert_eq!(ui.focused().as_deref(), Some("one"), "after the field, and before the disabled button");
    ui.press("shift+tab");
    assert_eq!(ui.focused().as_deref(), Some("name"));
    assert!(panics(|| ui.press("entre")).contains("entre"));
}

#[test]
fn a_motion_without_an_end_is_an_error_unless_the_test_allows_it() {
    let mut ui = open();
    let why = panics(|| ui.update(|app, _| app.busy = true));
    assert!(why.contains("not at rest") && why.contains("allow_endless_motion"), "{why}");
    ui.allow_endless_motion(true);
    let start = ui.rt.clock();
    ui.click("one");
    assert_eq!(ui.rt.state.log, ["one"]);
    assert!(ui.rt.clock() - start < 1.0);
    ui.update(|app, _| app.busy = false);
    ui.allow_endless_motion(false);
    ui.settle();
}

/// As an app's `AppSpec::poll` does.
#[test]
fn a_timer_ends_when_the_clock_gets_there_and_not_before() {
    let ring = |app: &mut App, now: f64, tx: &mut Tx| {
        if now >= 5.0 { return !std::mem::replace(&mut app.rang, true) }
        tx.wake_after(std::time::Duration::from_secs_f64(5.0 - now));
        false
    };
    let mut ui = TestWindow::new(SIZE.0, SIZE.1).open_with(App::default(), view, |mut rt| { rt.poll = Some(ring); rt });
    ui.advance(4.9 - ui.rt.clock());
    assert!(!ui.rt.state.rang);
    ui.advance(0.2);
    assert!(ui.rt.state.rang);
    ui.advance(0.001);
    assert!((ui.rt.clock() - 5.101).abs() < 1e-6, "{}", ui.rt.clock());
}

#[test]
fn a_problem_in_the_layout_is_an_error_unless_the_app_allows_it() {
    let broken = || App { broken: true, ..App::default() };
    let window = || TestWindow::new(SIZE.0, SIZE.1);
    let why = panics(|| { window().open(broken(), view); });
    assert!(why.contains("the layout has problems") && why.contains("Much too long"), "{why}");
    let mut ui = open();
    assert!(panics(|| ui.update(|app, _| app.broken = true)).contains("the layout has problems"), "after an action too");
    window().without_lint().open(broken(), view);
    window().allowed_lint("tests/allowed_lint.json").open(broken(), view);
}

#[test]
fn each_window_starts_at_the_same_time_with_an_empty_clipboard() {
    let start = || { let ui = open(); (ui.rt.clock(), ui.rt.wall_time(), ui.clipboard()) };
    let first = start();
    assert_eq!((first, None), (start(), start().2));
}

#[test]
fn the_window_has_the_size_scale_and_theme_that_the_test_asks_for() {
    let ui = TestWindow::new(320.0, 240.0).scale(1.5).dark().open(App::default(), view);
    assert_eq!((ui.rt.viewport(), ui.rt.env().scale, ui.rt.env().system_dark), ((320.0, 240.0), 1.5, true));
}

#[test]
fn a_snapshot_has_a_line_for_each_element_and_none_for_plain_boxes() {
    let mut ui = open();
    ui.click("menu");
    ui.assert_snapshot("open_menu");
}
